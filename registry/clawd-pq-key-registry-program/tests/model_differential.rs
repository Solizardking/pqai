//! LiteSVM differential harness: Lean `Model.step` vs the real runtime.
//!
//! The Lean model (`formal/PqRegistry/Model.lean`) abstracts the system
//! program CPIs (`create_account`, `transfer`, `allocate`, `assign`) by
//! their lamport effect, assumes the record PDA's data is empty and
//! system-owned whenever no record exists, uses `Nat` lamports, and takes
//! an already-decoded instruction. This harness transliterates
//! `Model.step` (plus `Instruction.unpack` / `Scheme.validateSchemes`)
//! into Rust, drives the built SBF program in LiteSVM with the same
//! scenarios, and compares outcomes: success/error, record fields, and
//! exact authority/PDA lamports.
//!
//! Scenarios the model is expected to predict are asserted to MATCH.
//! Scenarios outside the model's stated abstractions are asserted to
//! DIVERGE in a specific, named way (see REPORT.md, divergence ids D1..).
//! A divergence assertion fails if the runtime ever starts agreeing with
//! the model, so the table cannot silently go stale.
//!
//! Fee isolation: a third-party payer pays transaction fees in every
//! scenario except the explicit fee-abstraction ones, so authority/PDA
//! lamport deltas are comparable to the (fee-free) model exactly.
//!
//! Run: cargo-build-sbf --manifest-path registry/clawd-pq-key-registry-program/Cargo.toml
//!      cargo test -p clawd-pq-key-registry-program --test model_differential -- --nocapture

use {
    clawd_pq_key_registry_interface::{
        find_record_address, instruction as ri, state::RegistryRecord, SchemeId, PROGRAM_ID,
    },
    litesvm::LiteSVM,
    solana_address::Address,
    sv_account::Account,
    sv_instruction::{AccountMeta, Instruction},
    sv_instruction_error::InstructionError,
    sv_keypair::Keypair,
    sv_signer::Signer,
    sv_transaction::Transaction,
    sv_transaction_error::TransactionError,
};

const SO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/deploy/clawd_pq_key_registry_program.so"
);
const SYSTEM: Address = Address::new_from_array([0; 32]);
const VECTORS: &str = include_str!("../../../vectors/pq-key-registry-v1.json");

// ---------------------------------------------------------------------------
// Transliteration of formal/PqRegistry/{Scheme,Instruction,Model}.lean
// Lamports are u128 (Lean `Nat`); no u64 overflow, no fees, no CPI failure.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MErr {
    NoKeys,
    TooManyKeys,
    DuplicateScheme,
    SchemesNotSorted,
    UnknownScheme,
    InvalidInstructionData,
    InvalidAccountData,
    AlreadyRegistered,
    NotRegistered,
    MissingAuthoritySignature,
    AuthorityMismatch,
    WrongRecordAddress,
    InsufficientDeposit,
    IncorrectProgramId,
}

impl MErr {
    fn name(self) -> &'static str {
        // `Err.name` in Scheme.lean
        match self {
            MErr::NoKeys => "NoKeys",
            MErr::TooManyKeys => "TooManyKeys",
            MErr::DuplicateScheme => "DuplicateScheme",
            MErr::SchemesNotSorted => "SchemesNotSorted",
            MErr::UnknownScheme => "UnknownScheme",
            MErr::InvalidInstructionData => "InvalidInstructionData",
            MErr::InvalidAccountData => "InvalidAccountData",
            MErr::AlreadyRegistered => "AlreadyRegistered",
            MErr::NotRegistered => "NotRegistered",
            MErr::MissingAuthoritySignature => "MissingAuthoritySignature",
            MErr::AuthorityMismatch => "AuthorityMismatch",
            MErr::WrongRecordAddress => "WrongRecordAddress",
            MErr::InsufficientDeposit => "InsufficientDeposit",
            MErr::IncorrectProgramId => "IncorrectProgramId",
        }
    }
}

/// `Scheme.registrable`: publicKeyLen is Some only for these ids.
fn registrable(s: u16) -> bool {
    matches!(s, 0x0001 | 0x0010 | 0x0011 | 0x0020)
}

/// `Scheme.validateSchemes`, same check order.
fn validate_schemes(l: &[u16]) -> Result<(), MErr> {
    if l.is_empty() {
        return Err(MErr::NoKeys);
    }
    if l.len() > 8 {
        return Err(MErr::TooManyKeys);
    }
    if l.iter().any(|s| !registrable(*s)) {
        return Err(MErr::UnknownScheme);
    }
    for w in l.windows(2) {
        if w[0] == w[1] {
            return Err(MErr::DuplicateScheme);
        }
        if w[0] > w[1] {
            return Err(MErr::SchemesNotSorted);
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MIx {
    Register {
        commitment: [u8; 32],
        schemes: Vec<u16>,
    },
    Replace {
        commitment: [u8; 32],
        schemes: Vec<u16>,
    },
    Remove,
}

/// `Instruction.unpack`.
fn m_unpack(d: &[u8]) -> Result<MIx, MErr> {
    let (&tag, rest) = d.split_first().ok_or(MErr::InvalidInstructionData)?;
    if tag == 2 {
        if rest.is_empty() {
            return Ok(MIx::Remove);
        }
        return Err(MErr::InvalidInstructionData);
    }
    if tag == 0 || tag == 1 {
        if rest.len() < 33 {
            return Err(MErr::InvalidInstructionData);
        }
        let mut commitment = [0u8; 32];
        commitment.copy_from_slice(&rest[..32]);
        let n = rest[32] as usize;
        let ids = &rest[33..];
        if ids.len() != 2 * n {
            return Err(MErr::InvalidInstructionData);
        }
        let schemes: Vec<u16> = ids
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        validate_schemes(&schemes)?;
        return Ok(if tag == 0 {
            MIx::Register {
                commitment,
                schemes,
            }
        } else {
            MIx::Replace {
                commitment,
                schemes,
            }
        });
    }
    Err(MErr::InvalidInstructionData)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MRecord {
    authority: [u8; 32],
    commitment: [u8; 32],
    schemes: Vec<u16>,
    deposit: u128,
    registered_slot: u64,
    updated_slot: u64,
}

/// Single-authority projection of `Model.State`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct MState {
    record: Option<MRecord>,
    authority_lamports: u128,
    pda_lamports: u128,
}

/// `Model.Call` (recordAddr compared against `Env.derive authority`).
#[derive(Clone, Copy)]
struct MCall {
    authority_signed: bool,
    authority_writable: bool,
    record_addr_is_pda: bool,
    record_writable: bool,
    system_program: bool,
}

impl Default for MCall {
    fn default() -> Self {
        MCall {
            authority_signed: true,
            authority_writable: true,
            record_addr_is_pda: true,
            record_writable: true,
            system_program: true,
        }
    }
}

fn m_load(s: &MState, authority: [u8; 32]) -> Result<MRecord, MErr> {
    match &s.record {
        None => Err(MErr::NotRegistered),
        Some(r) => {
            if r.authority == authority {
                Ok(r.clone())
            } else {
                Err(MErr::AuthorityMismatch)
            }
        }
    }
}

/// `Model.step`. `rent_min` is `Env.rentMin RECORD_LEN`, `slot` is `Env.slot`.
fn m_step(
    rent_min: u128,
    slot: u64,
    authority: [u8; 32],
    s: &MState,
    c: MCall,
    ix: &MIx,
) -> Result<MState, MErr> {
    if !c.authority_signed {
        return Err(MErr::MissingAuthoritySignature);
    }
    if !c.record_addr_is_pda {
        return Err(MErr::WrongRecordAddress);
    }
    if !c.record_writable {
        return Err(MErr::InvalidAccountData);
    }
    match ix {
        MIx::Register {
            commitment,
            schemes,
        } => {
            // stepRegister, in Lean check order.
            if !c.system_program {
                return Err(MErr::IncorrectProgramId);
            }
            if s.record.is_some() {
                return Err(MErr::AlreadyRegistered);
            }
            if !c.authority_writable {
                return Err(MErr::InvalidAccountData);
            }
            validate_schemes(schemes)?;
            let deposit = rent_min;
            let bal = s.pda_lamports;
            // Nat subtraction truncates: deposit - bal = 0 when bal > deposit.
            let top_up = if bal == 0 {
                deposit
            } else {
                deposit.saturating_sub(bal)
            };
            if s.authority_lamports < top_up {
                return Err(MErr::InsufficientDeposit);
            }
            Ok(MState {
                record: Some(MRecord {
                    authority,
                    commitment: *commitment,
                    schemes: schemes.clone(),
                    deposit,
                    registered_slot: slot,
                    updated_slot: slot,
                }),
                authority_lamports: s.authority_lamports - top_up,
                pda_lamports: s.pda_lamports + top_up,
            })
        }
        MIx::Replace {
            commitment,
            schemes,
        } => {
            let r = m_load(s, authority)?;
            validate_schemes(schemes)?;
            Ok(MState {
                record: Some(MRecord {
                    commitment: *commitment,
                    schemes: schemes.clone(),
                    updated_slot: slot,
                    ..r
                }),
                ..s.clone()
            })
        }
        MIx::Remove => {
            m_load(s, authority)?;
            if !c.authority_writable {
                return Err(MErr::InvalidAccountData);
            }
            Ok(MState {
                record: None,
                authority_lamports: s.authority_lamports + s.pda_lamports,
                pda_lamports: 0,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Runtime side
// ---------------------------------------------------------------------------

fn a(x: impl AsRef<[u8]>) -> Address {
    Address::new_from_array(x.as_ref().try_into().unwrap())
}
fn i(x: &Address) -> solana_address::Address {
    x.to_bytes().into()
}

fn conv(ix: solana_instruction::Instruction) -> Instruction {
    Instruction {
        program_id: a(ix.program_id),
        accounts: ix
            .accounts
            .iter()
            .map(|m| AccountMeta {
                pubkey: a(m.pubkey),
                is_signer: m.is_signer,
                is_writable: m.is_writable,
            })
            .collect(),
        data: ix.data,
    }
}

fn ensure_built() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if std::path::Path::new(SO).exists() {
            return;
        }
        let status = std::process::Command::new("cargo-build-sbf")
            .arg("--manifest-path")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
            .status()
            .expect("cargo-build-sbf not found; install the Agave/Solana CLI tools");
        assert!(status.success(), "cargo-build-sbf failed");
    });
}

struct Harness {
    svm: LiteSVM,
    payer: Keypair,
    user: Keypair,
    pda: Address,
    deposit: u64,
}

impl Harness {
    fn new() -> Self {
        ensure_built();
        let mut svm = LiteSVM::new();
        svm.add_program_from_file(a(PROGRAM_ID), SO)
            .expect("build the program with cargo-build-sbf first");
        let payer = Keypair::new();
        svm.airdrop(&payer.pubkey(), 100_000_000_000).unwrap();
        let user = Keypair::new();
        let pda = a(find_record_address(&i(&user.pubkey())).0);
        let deposit = svm.minimum_balance_for_rent_exemption(RegistryRecord::LEN);
        Harness {
            svm,
            payer,
            user,
            pda,
            deposit,
        }
    }

    fn set_authority(&mut self, lamports: u64) {
        self.svm
            .set_account(
                self.user.pubkey(),
                Account {
                    lamports,
                    owner: SYSTEM,
                    ..Default::default()
                },
            )
            .unwrap();
    }

    fn set_pda(&mut self, lamports: u64, owner: Address, data: Vec<u8>) {
        self.svm
            .set_account(
                self.pda,
                Account {
                    lamports,
                    owner,
                    data,
                    ..Default::default()
                },
            )
            .unwrap();
    }

    /// Send a transaction. The third-party payer pays fees unless
    /// `payer_is_user`; `sign_user`/`sign_payer` add the harness
    /// keypairs to the signer set alongside any `extra` signers.
    fn send(
        &mut self,
        ixs: &[Instruction],
        extra: &[&Keypair],
        sign_user: bool,
        sign_payer: bool,
        payer_is_user: bool,
    ) -> Result<(), TransactionError> {
        self.svm.expire_blockhash();
        let payer_pubkey = if payer_is_user {
            self.user.pubkey()
        } else {
            self.payer.pubkey()
        };
        let blockhash = self.svm.latest_blockhash();
        let tx = {
            let mut signers: Vec<&Keypair> = extra.to_vec();
            if sign_user {
                signers.push(&self.user);
            }
            if sign_payer {
                signers.push(&self.payer);
            }
            Transaction::new_signed_with_payer(ixs, Some(&payer_pubkey), &signers, blockhash)
        };
        self.svm.send_transaction(tx).map(|_| ()).map_err(|e| e.err)
    }

    fn send_user(&mut self, ix: Instruction) -> Result<(), TransactionError> {
        self.send(&[ix], &[], true, true, false)
    }

    fn auth_lamports(&self) -> u64 {
        self.svm.get_balance(&self.user.pubkey()).unwrap_or(0)
    }
    fn pda_account(&self) -> Option<Account> {
        self.svm.get_account(&self.pda)
    }
    fn pda_lamports(&self) -> u64 {
        self.pda_account().map(|x| x.lamports).unwrap_or(0)
    }
    fn runtime_record(&self) -> Option<MRecord> {
        let acct = self.pda_account()?;
        if acct.owner != a(PROGRAM_ID) {
            return None;
        }
        let r = RegistryRecord::unpack(&acct.data).ok()?;
        Some(MRecord {
            authority: r.authority,
            commitment: r.commitment,
            schemes: r.schemes.iter().map(|s| s.0).collect(),
            deposit: r.deposit_lamports as u128,
            registered_slot: r.registered_slot,
            updated_slot: r.updated_slot,
        })
    }
    fn snapshot(&self) -> MState {
        MState {
            record: self.runtime_record(),
            authority_lamports: self.auth_lamports() as u128,
            pda_lamports: self.pda_lamports() as u128,
        }
    }
}

fn register_ix(user: &Address, c: u8, s: Vec<SchemeId>) -> Instruction {
    conv(ri::register(&i(user), [c; 32], s).unwrap())
}
fn replace_ix(user: &Address, c: u8, s: Vec<SchemeId>) -> Instruction {
    conv(ri::replace(&i(user), [c; 32], s).unwrap())
}
fn remove_ix(user: &Address) -> Instruction {
    conv(ri::remove(&i(user)))
}
fn raw_ix(user: &Address, pda: Address, data: Vec<u8>) -> Instruction {
    Instruction {
        program_id: a(PROGRAM_ID),
        accounts: vec![
            AccountMeta::new(*user, true),
            AccountMeta::new(pda, false),
            AccountMeta::new_readonly(SYSTEM, false),
        ],
        data,
    }
}

/// Normalize a runtime error to the model's error name where one exists;
/// otherwise keep the full Debug form so divergences stay explicit.
fn err_name(e: &TransactionError) -> String {
    // processor::error_code inverse.
    const NAMES: [&str; 14] = [
        "NoKeys",
        "TooManyKeys",
        "DuplicateScheme",
        "SchemesNotSorted",
        "UnknownScheme",
        "BadKeyLength",
        "InvalidInstructionData",
        "InvalidAccountData",
        "AlreadyRegistered",
        "NotRegistered",
        "MissingAuthoritySignature",
        "AuthorityMismatch",
        "WrongRecordAddress",
        "InsufficientDeposit",
    ];
    match e {
        TransactionError::InstructionError(_, InstructionError::Custom(code))
            if (*code as usize) < NAMES.len() =>
        {
            format!("Custom({code})={}", NAMES[*code as usize])
        }
        TransactionError::InstructionError(_, InstructionError::IncorrectProgramId) => {
            "IncorrectProgramId".to_string()
        }
        other => format!("{other:?}"),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Ok(MState),
    Err(String),
}

fn model_outcome(r: Result<MState, MErr>) -> Outcome {
    match r {
        Ok(s) => Outcome::Ok(s),
        Err(e) => Outcome::Err(e.name().to_string()),
    }
}

fn runtime_outcome(h: &Harness, r: &Result<(), TransactionError>) -> Outcome {
    match r {
        Ok(()) => Outcome::Ok(h.snapshot()),
        Err(e) => {
            let n = err_name(e);
            // Strip the Custom(n)= prefix for comparison with model names,
            // but keep non-custom errors (e.g. bare InvalidAccountData)
            // visibly distinct: that distinction is divergence D6.
            Outcome::Err(n.split('=').nth(1).map(str::to_string).unwrap_or(n))
        }
    }
}

/// The comparator. Returns true iff model and runtime agree exactly:
/// same error name, or same record + same authority/PDA lamports.
/// Note: a runtime `Custom(7)=InvalidAccountData` normalizes to the model
/// name, while a bare `InstructionError::InvalidAccountData` does not;
/// callers asserting D6 check the raw error separately.
fn agrees(model: &Outcome, runtime: &Outcome) -> bool {
    model == runtime
}

fn assert_match(name: &str, model: &Outcome, runtime: &Outcome) {
    println!("MATCH    {name}: model={model:?} runtime={runtime:?}");
    assert!(
        agrees(model, runtime),
        "{name}: expected MATCH\n model={model:?}\n runtime={runtime:?}"
    );
}

fn assert_diverges(name: &str, id: &str, model: &Outcome, runtime: &Outcome) {
    println!("DIVERGE  {name} [{id}]: model={model:?} runtime={runtime:?}");
    assert!(
        !agrees(model, runtime),
        "{name} [{id}]: expected DIVERGENCE but outcomes agree: {model:?}"
    );
}

fn hex_decode(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|k| u8::from_str_radix(&s[k..k + 2], 16).unwrap())
        .collect()
}

fn m_register(c: u8, schemes: &[u16]) -> MIx {
    MIx::Register {
        commitment: [c; 32],
        schemes: schemes.to_vec(),
    }
}

// ---------------------------------------------------------------------------
// Shared vectors: vectors/pq-key-registry-v1.json
// The vector authority (0x11.. / 0x22..) has no known secret key, so the
// exact instruction-data bytes are sent signed by a synthetic authority.
// Instruction data does not embed the authority; the record must then
// match the vector in commitment/schemes/deposit, with authority/slots
// taken from the synthetic signer and the warped clock.
// ---------------------------------------------------------------------------

#[test]
fn vectors_register_replace_remove_match_model() {
    let v: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    assert_eq!(v["record_len"].as_u64().unwrap(), 120);
    for case in v["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        let vector_deposit = case["record"]["deposit_lamports"].as_u64().unwrap();
        // D8: the vector's deposit is Rent::default() at vector-generation
        // time (1_726_080 = 248 * 6960). The LiteSVM/Agave 4.x rent
        // sysvar charges less per byte, so the program (which reads the
        // sysvar) stores a smaller deposit. Model.Env.rentMin is
        // abstract, so the model matches once rentMin is the cluster
        // value; the vector's concrete number does not reproduce.
        println!(
            "DIVERGE  vector/{name}/deposit [D8]: vector={vector_deposit} litesvm_rent_min_120={}",
            h.deposit
        );
        assert_ne!(
            h.deposit, vector_deposit,
            "{name}: D8 rent divergence disappeared"
        );
        let reg_slot = case["record"]["registered_slot"].as_u64().unwrap();
        let upd_slot = case["record"]["updated_slot"].as_u64().unwrap();
        let authority = h.user.pubkey().to_bytes();

        // Register with the exact vector bytes at the vector's slot.
        h.svm.warp_to_slot(reg_slot);
        let data = hex_decode(case["register_data_hex"].as_str().unwrap());
        let mix = m_unpack(&data).unwrap();
        let before = h.snapshot();
        let model = model_outcome(m_step(
            h.deposit as u128,
            reg_slot,
            authority,
            &before,
            MCall::default(),
            &mix,
        ));
        let r = h.send_user(raw_ix(&h.user.pubkey(), h.pda, data));
        assert_match(
            &format!("vector/{name}/register"),
            &model,
            &runtime_outcome(&h, &r),
        );
        let rec = h.runtime_record().unwrap();
        assert_eq!(
            hex_decode(case["commitment_hex"].as_str().unwrap()),
            rec.commitment
        );
        let want_schemes: Vec<u16> = case["keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["scheme_id"].as_u64().unwrap() as u16)
            .collect();
        assert_eq!(rec.schemes, want_schemes, "{name} schemes");
        assert_eq!(
            rec.deposit, h.deposit as u128,
            "stored deposit is cluster rentMin, not the vector number (D8)"
        );

        // Replace with the exact vector bytes at the vector's updated slot.
        h.svm.warp_to_slot(upd_slot);
        let data = hex_decode(case["replace_data_hex"].as_str().unwrap());
        let mix = m_unpack(&data).unwrap();
        let before = h.snapshot();
        let model = model_outcome(m_step(
            h.deposit as u128,
            upd_slot,
            authority,
            &before,
            MCall::default(),
            &mix,
        ));
        let r = h.send_user(raw_ix(&h.user.pubkey(), h.pda, data));
        assert_match(
            &format!("vector/{name}/replace"),
            &model,
            &runtime_outcome(&h, &r),
        );

        // Remove with the exact vector bytes: full-balance refund.
        let data = hex_decode(case["remove_data_hex"].as_str().unwrap());
        let mix = m_unpack(&data).unwrap();
        let before = h.snapshot();
        let model = model_outcome(m_step(
            h.deposit as u128,
            upd_slot,
            authority,
            &before,
            MCall::default(),
            &mix,
        ));
        let r = h.send_user(raw_ix(&h.user.pubkey(), h.pda, data));
        assert_match(
            &format!("vector/{name}/remove"),
            &model,
            &runtime_outcome(&h, &r),
        );
        let acct = h.pda_account();
        assert!(acct.is_none_or(|x| x.lamports == 0 && x.data.is_empty() && x.owner == SYSTEM));
    }
}

#[test]
fn vectors_invalid_instruction_data_match_model_unpack() {
    let v: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    for case in v["invalid_instruction_data_hex"].as_array().unwrap() {
        let why = case["why"].as_str().unwrap();
        let data = hex_decode(case["hex"].as_str().unwrap());
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        let model = match m_unpack(&data) {
            Ok(ix) => panic!("{why}: model unpack unexpectedly accepted {ix:?}"),
            Err(e) => Outcome::Err(e.name().to_string()),
        };
        let r = h.send_user(raw_ix(&h.user.pubkey(), h.pda, data));
        assert_match(
            &format!("vector/invalid/{why}"),
            &model,
            &runtime_outcome(&h, &r),
        );
    }
}

// ---------------------------------------------------------------------------
// System-program CPI assumptions: create_account / transfer / allocate /
// assign paths through Register.
// ---------------------------------------------------------------------------

#[test]
fn prefunded_pda_matrix_matches_model() {
    // bal = 0 takes create_account; bal > 0 takes transfer+allocate+assign.
    let probe = Harness::new();
    let d = probe.deposit;
    drop(probe);
    for (label, prefund) in [
        ("1-lamport", 1u64),
        ("deposit-minus-1", d - 1),
        ("exactly-deposit", d),
        ("deposit-plus-69", d + 69),
        ("5-sol", 5_000_000_000),
    ] {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        h.set_pda(prefund, SYSTEM, vec![]);
        h.svm.warp_to_slot(42);
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        assert_eq!(before.pda_lamports, prefund as u128);
        let model = model_outcome(m_step(
            h.deposit as u128,
            42,
            authority,
            &before,
            MCall::default(),
            &m_register(3, &[0x0010]),
        ));
        let r = h.send_user(register_ix(
            &h.user.pubkey(),
            3,
            vec![SchemeId::SLH_DSA_SHA2_128S],
        ));
        assert_match(
            &format!("prefunded/{label}"),
            &model,
            &runtime_outcome(&h, &r),
        );
        let acct = h.pda_account().unwrap();
        assert_eq!(acct.owner, a(PROGRAM_ID));
        assert_eq!(acct.data.len(), 120);
        // Stored deposit is rentMin even when the balance exceeds it.
        assert_eq!(h.runtime_record().unwrap().deposit, h.deposit as u128);
    }
}

#[test]
fn insufficient_funds_matrix_matches_model() {
    // (prefund, authority lamports, label); third-party payer throughout.
    let d = Harness::new().deposit;
    for (prefund, auth, label) in [
        (0, d - 1, "empty-pda-one-short"),
        (0, d, "empty-pda-exact"),
        (1_000_000, d - 1_000_000 - 1, "prefunded-one-short-of-topup"),
        (1_000_000, d - 1_000_000, "prefunded-exact-topup"),
        (d, 0, "prefunded-full-zero-authority"),
        (d + 69, 0, "prefunded-over-zero-authority"),
        (1, 0, "prefunded-1-zero-authority"),
    ] {
        let mut h = Harness::new();
        h.set_authority(auth);
        if prefund > 0 {
            h.set_pda(prefund, SYSTEM, vec![]);
        }
        h.svm.warp_to_slot(7);
        let authority = h.user.pubkey().to_bytes();
        let before = MState {
            record: None,
            authority_lamports: auth as u128,
            pda_lamports: prefund as u128,
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            7,
            authority,
            &before,
            MCall::default(),
            &m_register(3, &[0x0010]),
        ));
        let r = h.send_user(register_ix(
            &h.user.pubkey(),
            3,
            vec![SchemeId::SLH_DSA_SHA2_128S],
        ));
        assert_match(
            &format!("insufficient/{label}"),
            &model,
            &runtime_outcome(&h, &r),
        );
    }
}

#[test]
fn already_allocated_and_foreign_owned_pda_diverge() {
    // D1: model assumes records=None implies empty system-owned PDA.
    // Runtime Register rejects any non-system owner or non-empty data
    // with AlreadyRegistered. These states are forged with set_account;
    // see REPORT.md for reachability analysis.
    let d = Harness::new().deposit;
    let foreign = Address::new_from_array([0x77; 32]);
    for (label, lamports, owner, data) in [
        ("system-owned-120-zero-bytes", d, SYSTEM, vec![0u8; 120]),
        ("system-owned-1-byte", d, SYSTEM, vec![0u8; 1]),
        ("foreign-owned-empty", d, foreign, vec![]),
        ("foreign-owned-with-data", d, foreign, vec![9u8; 120]),
        (
            "program-owned-garbage-120",
            d,
            a(PROGRAM_ID),
            vec![9u8; 120],
        ),
    ] {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        h.set_pda(lamports, owner, data);
        let authority = h.user.pubkey().to_bytes();
        // Model abstraction: no decodable record => records = None.
        let before = MState {
            record: None,
            authority_lamports: 10_000_000_000,
            pda_lamports: lamports as u128,
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            MCall::default(),
            &m_register(3, &[0x0010]),
        ));
        let r = h.send_user(register_ix(
            &h.user.pubkey(),
            3,
            vec![SchemeId::SLH_DSA_SHA2_128S],
        ));
        let runtime = runtime_outcome(&h, &r);
        assert_diverges(
            &format!("allocated/{label}/register"),
            "D1",
            &model,
            &runtime,
        );
        assert_eq!(
            runtime,
            Outcome::Err("AlreadyRegistered".to_string()),
            "{label}"
        );
    }

    // Program-owned garbage under Replace/Remove: runtime load() fails
    // unpack with Custom(7)=InvalidAccountData; model load() sees
    // records=None and predicts NotRegistered.
    for (label, _ix, mix) in [
        (
            "replace",
            replace_ix(
                &Address::new_from_array([0; 32]),
                4,
                vec![SchemeId::FN_DSA_512],
            ),
            MIx::Replace {
                commitment: [4; 32],
                schemes: vec![0x0001],
            },
        ),
        (
            "remove",
            remove_ix(&Address::new_from_array([0; 32])),
            MIx::Remove,
        ),
    ] {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        h.set_pda(d, a(PROGRAM_ID), vec![9u8; 120]);
        let authority = h.user.pubkey().to_bytes();
        let before = MState {
            record: None,
            authority_lamports: 10_000_000_000,
            pda_lamports: d as u128,
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            MCall::default(),
            &mix,
        ));
        // Rebuild the ix for the real user (placeholder above only for typing).
        let ix = match label {
            "replace" => replace_ix(&h.user.pubkey(), 4, vec![SchemeId::FN_DSA_512]),
            _ => remove_ix(&h.user.pubkey()),
        };
        let r = h.send_user(ix);
        let runtime = runtime_outcome(&h, &r);
        assert_diverges(
            &format!("allocated/program-garbage/{label}"),
            "D1",
            &model,
            &runtime,
        );
        assert_eq!(
            runtime,
            Outcome::Err("InvalidAccountData".to_string()),
            "{label}"
        );
    }
}

#[test]
fn forged_record_authority_mismatch_matches_model() {
    // A valid record at the attacker's PDA naming someone else:
    // model load() and runtime load() both reject; Register sees
    // records=Some / program-owned and both reject AlreadyRegistered.
    let mut h = Harness::new();
    h.set_authority(10_000_000_000);
    let victim_record = RegistryRecord {
        authority: [0x55; 32],
        commitment: [1; 32],
        schemes: vec![SchemeId::FN_DSA_512],
        deposit_lamports: h.deposit,
        registered_slot: 5,
        updated_slot: 5,
    };
    h.set_pda(
        h.deposit,
        a(PROGRAM_ID),
        victim_record.pack().unwrap().to_vec(),
    );
    let authority = h.user.pubkey().to_bytes();
    let before = h.snapshot();
    assert!(before.record.is_some());
    for (label, ix, mix) in [
        (
            "replace",
            replace_ix(&h.user.pubkey(), 4, vec![SchemeId::FN_DSA_512]),
            MIx::Replace {
                commitment: [4; 32],
                schemes: vec![0x0001],
            },
        ),
        ("remove", remove_ix(&h.user.pubkey()), MIx::Remove),
        (
            "register",
            register_ix(&h.user.pubkey(), 4, vec![SchemeId::FN_DSA_512]),
            m_register(4, &[0x0001]),
        ),
    ] {
        let model = model_outcome(m_step(
            h.deposit as u128,
            9,
            authority,
            &before,
            MCall::default(),
            &mix,
        ));
        let r = h.send_user(ix);
        assert_match(
            &format!("forged-mismatch/{label}"),
            &model,
            &runtime_outcome(&h, &r),
        );
    }
}

// ---------------------------------------------------------------------------
// Same-transaction composition
// ---------------------------------------------------------------------------

#[test]
fn remove_then_register_same_transaction() {
    let mut h = Harness::new();
    h.set_authority(10_000_000_000);
    h.svm.warp_to_slot(100);
    h.send_user(register_ix(
        &h.user.pubkey(),
        3,
        vec![SchemeId::SLH_DSA_SHA2_128S],
    ))
    .unwrap();
    h.svm.warp_to_slot(200);
    let authority = h.user.pubkey().to_bytes();
    let before = h.snapshot();
    // Model composition: step Remove, then step Register on the result.
    let mid = m_step(
        h.deposit as u128,
        200,
        authority,
        &before,
        MCall::default(),
        &MIx::Remove,
    )
    .unwrap();
    let model = model_outcome(m_step(
        h.deposit as u128,
        200,
        authority,
        &mid,
        MCall::default(),
        &m_register(8, &[0x0020]),
    ));
    let r = h.send(
        &[
            remove_ix(&h.user.pubkey()),
            register_ix(&h.user.pubkey(), 8, vec![SchemeId::ML_DSA_44]),
        ],
        &[],
        true,
        true,
        false,
    );
    assert_match(
        "same-tx/remove-then-register",
        &model,
        &runtime_outcome(&h, &r),
    );
    let rec = h.runtime_record().unwrap();
    assert_eq!((rec.registered_slot, rec.updated_slot), (200, 200));
}

#[test]
fn register_remove_register_same_transaction() {
    let mut h = Harness::new();
    h.set_authority(10_000_000_000);
    h.svm.warp_to_slot(300);
    let authority = h.user.pubkey().to_bytes();
    let s0 = h.snapshot();
    let s1 = m_step(
        h.deposit as u128,
        300,
        authority,
        &s0,
        MCall::default(),
        &m_register(3, &[0x0010]),
    )
    .unwrap();
    let s2 = m_step(
        h.deposit as u128,
        300,
        authority,
        &s1,
        MCall::default(),
        &MIx::Remove,
    )
    .unwrap();
    let model = model_outcome(m_step(
        h.deposit as u128,
        300,
        authority,
        &s2,
        MCall::default(),
        &m_register(9, &[0x0001]),
    ));
    let r = h.send(
        &[
            register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]),
            remove_ix(&h.user.pubkey()),
            register_ix(&h.user.pubkey(), 9, vec![SchemeId::FN_DSA_512]),
        ],
        &[],
        true,
        true,
        false,
    );
    assert_match(
        "same-tx/register-remove-register",
        &model,
        &runtime_outcome(&h, &r),
    );
}

#[test]
fn same_transaction_atomicity_diverges_from_naive_composition() {
    // D2: Model.step has no transaction atomicity. Composing two steps
    // where the second fails keeps the first step's effect in the model;
    // the runtime rolls the whole transaction back.
    for (label, setup_registered, ixs, mixes) in [
        (
            "register-register",
            false,
            vec![
                register_ix(
                    &Address::new_from_array([0; 32]),
                    3,
                    vec![SchemeId::SLH_DSA_SHA2_128S],
                ),
                register_ix(
                    &Address::new_from_array([0; 32]),
                    4,
                    vec![SchemeId::FN_DSA_512],
                ),
            ],
            vec![m_register(3, &[0x0010]), m_register(4, &[0x0001])],
        ),
        (
            "remove-remove",
            true,
            vec![
                remove_ix(&Address::new_from_array([0; 32])),
                remove_ix(&Address::new_from_array([0; 32])),
            ],
            vec![MIx::Remove, MIx::Remove],
        ),
    ] {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        h.svm.warp_to_slot(50);
        if setup_registered {
            h.send_user(register_ix(
                &h.user.pubkey(),
                3,
                vec![SchemeId::SLH_DSA_SHA2_128S],
            ))
            .unwrap();
        }
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        // Naive composition keeps step 1, then step 2 errors.
        let mid = m_step(
            h.deposit as u128,
            50,
            authority,
            &before,
            MCall::default(),
            &mixes[0],
        )
        .unwrap();
        let model_err = m_step(
            h.deposit as u128,
            50,
            authority,
            &mid,
            MCall::default(),
            &mixes[1],
        )
        .unwrap_err();
        let model = Outcome::Ok(mid); // state naive composition would leave behind
        let real_ixs: Vec<Instruction> = ixs
            .iter()
            .map(|ix| {
                let mut ix = ix.clone();
                ix.accounts[0].pubkey = h.user.pubkey();
                ix.accounts[1].pubkey = h.pda;
                ix
            })
            .collect();
        let r = h.send(&real_ixs, &[], true, true, false);
        assert!(r.is_err(), "{label}: second instruction must fail");
        assert_eq!(
            err_name(&r.unwrap_err()),
            format!(
                "Custom({})={}",
                match model_err {
                    MErr::AlreadyRegistered => 8,
                    MErr::NotRegistered => 9,
                    _ => 99,
                },
                model_err.name()
            )
        );
        // Runtime state is the pre-transaction state, not the mid state.
        let runtime = Outcome::Ok(h.snapshot());
        assert_eq!(runtime, Outcome::Ok(before), "{label}: atomic rollback");
        assert_diverges(
            &format!("same-tx/{label}-atomicity"),
            "D2",
            &model,
            &runtime,
        );
    }
}

// ---------------------------------------------------------------------------
// Account flags, account list, error precedence, fees, overflow
// ---------------------------------------------------------------------------

#[test]
fn writable_flags_and_account_list() {
    // Record readonly: model Err.invalidAccountData; runtime returns the
    // bare ProgramError::InvalidAccountData, NOT Custom(7). D6 (encoding).
    {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        let mut ix = register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]);
        ix.accounts[1].is_writable = false;
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        let call = MCall {
            record_writable: false,
            ..MCall::default()
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            call,
            &m_register(3, &[0x0010]),
        ));
        let r = h.send_user(ix);
        let raw = err_name(&r.clone().unwrap_err());
        println!("DIVERGE  flags/record-readonly [D6]: model={model:?} runtime_raw={raw}");
        assert_eq!(model, Outcome::Err("InvalidAccountData".to_string()));
        assert!(
            raw.contains("InvalidAccountData") && !raw.starts_with("Custom"),
            "expected bare InvalidAccountData, got {raw}"
        );
    }
    // Authority readonly on Register / Remove: same D6 encoding split.
    for label in ["register", "remove"] {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        if label == "remove" {
            h.send_user(register_ix(
                &h.user.pubkey(),
                3,
                vec![SchemeId::SLH_DSA_SHA2_128S],
            ))
            .unwrap();
        }
        let mut ix = if label == "register" {
            register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S])
        } else {
            remove_ix(&h.user.pubkey())
        };
        ix.accounts[0].is_writable = false;
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        let call = MCall {
            authority_writable: false,
            ..MCall::default()
        };
        let mix = if label == "register" {
            m_register(3, &[0x0010])
        } else {
            MIx::Remove
        };
        let model = model_outcome(m_step(h.deposit as u128, 1, authority, &before, call, &mix));
        let r = h.send_user(ix);
        let raw = err_name(&r.clone().unwrap_err());
        println!(
            "DIVERGE  flags/authority-readonly-{label} [D6]: model={model:?} runtime_raw={raw}"
        );
        assert_eq!(model, Outcome::Err("InvalidAccountData".to_string()));
        assert!(
            raw.contains("InvalidAccountData") && !raw.starts_with("Custom"),
            "{label}: expected bare InvalidAccountData, got {raw}"
        );
    }
    // Authority readonly on Replace succeeds in both (builder default).
    {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        h.svm.warp_to_slot(10);
        h.send_user(register_ix(
            &h.user.pubkey(),
            3,
            vec![SchemeId::SLH_DSA_SHA2_128S],
        ))
        .unwrap();
        h.svm.warp_to_slot(20);
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        let call = MCall {
            authority_writable: false,
            ..MCall::default()
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            20,
            authority,
            &before,
            call,
            &MIx::Replace {
                commitment: [4; 32],
                schemes: vec![0x0001],
            },
        ));
        let r = h.send_user(replace_ix(&h.user.pubkey(), 4, vec![SchemeId::FN_DSA_512]));
        assert_match(
            "flags/authority-readonly-replace",
            &model,
            &runtime_outcome(&h, &r),
        );
    }
    // Wrong system program: both IncorrectProgramId.
    {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        let mut ix = register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]);
        ix.accounts[2].pubkey = a(PROGRAM_ID);
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        let call = MCall {
            system_program: false,
            ..MCall::default()
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            call,
            &m_register(3, &[0x0010]),
        ));
        let r = h.send_user(ix);
        assert_match(
            "accounts/wrong-system-program",
            &model,
            &runtime_outcome(&h, &r),
        );
    }
    // D3: missing system-program account. Model.Call.systemProgram is a
    // Bool and cannot express "absent"; runtime returns
    // NotEnoughAccountKeys. Same for a missing record account.
    for label in ["missing-system", "missing-record"] {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        let mut ix = register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]);
        if label == "missing-system" {
            ix.accounts.truncate(2);
        } else {
            ix.accounts.truncate(1);
        }
        let r = h.send_user(ix);
        let raw = err_name(&r.unwrap_err());
        println!("DIVERGE  accounts/{label} [D3]: model=<inexpressible> runtime_raw={raw}");
        assert!(raw.contains("NotEnoughAccountKeys"), "{label}: got {raw}");
    }
    // Extra trailing accounts are ignored by both (model has no list).
    {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        h.svm.warp_to_slot(33);
        let mut ix = register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]);
        ix.accounts
            .push(AccountMeta::new_readonly(h.payer.pubkey(), false));
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        let model = model_outcome(m_step(
            h.deposit as u128,
            33,
            authority,
            &before,
            MCall::default(),
            &m_register(3, &[0x0010]),
        ));
        let r = h.send_user(ix);
        assert_match(
            "accounts/extra-trailing-ignored",
            &model,
            &runtime_outcome(&h, &r),
        );
    }
    // Unsigned authority / wrong PDA match the model.
    {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        let mut ix = register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]);
        ix.accounts[0].is_signer = false;
        let call = MCall {
            authority_signed: false,
            ..MCall::default()
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            call,
            &m_register(3, &[0x0010]),
        ));
        let r = h.send(&[ix], &[], false, true, false);
        assert_match("flags/unsigned-authority", &model, &runtime_outcome(&h, &r));

        let mut ix = register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]);
        ix.accounts[1].pubkey = h.payer.pubkey();
        let call = MCall {
            record_addr_is_pda: false,
            ..MCall::default()
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            call,
            &m_register(3, &[0x0010]),
        ));
        let r = h.send_user(ix);
        assert_match(
            "flags/wrong-record-address",
            &model,
            &runtime_outcome(&h, &r),
        );
    }
}

#[test]
fn error_precedence_unpack_first_diverges() {
    // D4: runtime unpacks (and validates schemes) BEFORE signer/PDA/
    // load checks; Model.step takes a decoded Ix, so its first errors
    // are MissingAuthoritySignature / NotRegistered. Documented in
    // docs/FORMAL-VERIFICATION.md ("Not modelled"), pinned here.
    // Invalid scheme (reserved Ax 0x0040) + unsigned authority.
    {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        let mut data = vec![0u8];
        data.extend_from_slice(&[3u8; 32]);
        data.extend_from_slice(&[1, 0x40, 0x00]);
        let mut ix = raw_ix(&h.user.pubkey(), h.pda, data);
        ix.accounts[0].is_signer = false;
        let r = h.send(&[ix], &[], false, true, false);
        let runtime = runtime_outcome(&h, &r);
        let model = Outcome::Err("MissingAuthoritySignature".to_string());
        assert_diverges("precedence/invalid-scheme+unsigned", "D4", &model, &runtime);
        assert_eq!(runtime, Outcome::Err("UnknownScheme".to_string()));
    }
    // Invalid scheme Replace on an unregistered PDA.
    {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        let mut data = vec![1u8];
        data.extend_from_slice(&[3u8; 32]);
        data.extend_from_slice(&[1, 0x40, 0x00]);
        let r = h.send_user(raw_ix(&h.user.pubkey(), h.pda, data));
        let runtime = runtime_outcome(&h, &r);
        let model = Outcome::Err("NotRegistered".to_string());
        assert_diverges(
            "precedence/invalid-scheme-replace-unregistered",
            "D4",
            &model,
            &runtime,
        );
        assert_eq!(runtime, Outcome::Err("UnknownScheme".to_string()));
    }
    // Control: already-registered + wrong system program agrees
    // (system check first in both).
    {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        h.send_user(register_ix(
            &h.user.pubkey(),
            3,
            vec![SchemeId::SLH_DSA_SHA2_128S],
        ))
        .unwrap();
        let mut ix = register_ix(&h.user.pubkey(), 4, vec![SchemeId::FN_DSA_512]);
        ix.accounts[2].pubkey = a(PROGRAM_ID);
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        let call = MCall {
            system_program: false,
            ..MCall::default()
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            call,
            &m_register(4, &[0x0001]),
        ));
        let r = h.send_user(ix);
        assert_match(
            "precedence/already+wrong-system",
            &model,
            &runtime_outcome(&h, &r),
        );
    }
}

#[test]
fn fee_abstraction_diverges_when_authority_pays() {
    // D5: model has no transaction fee. With the authority as payer and
    // exactly `deposit` lamports, the 5000-lamport fee is taken first and
    // Register fails InsufficientDeposit; the model predicts success.
    let d = Harness::new().deposit;
    for (auth, label) in [(d, "exact-deposit"), (d + 4_999, "deposit+4999")] {
        let mut h = Harness::new();
        h.set_authority(auth);
        let authority = h.user.pubkey().to_bytes();
        let before = MState {
            record: None,
            authority_lamports: auth as u128,
            pda_lamports: 0,
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            MCall::default(),
            &m_register(3, &[0x0010]),
        ));
        let ix = register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]);
        let r = h.send(&[ix], &[], true, false, true);
        let runtime = runtime_outcome(&h, &r);
        assert_diverges(
            &format!("fee/authority-payer/{label}"),
            "D5",
            &model,
            &runtime,
        );
        assert_eq!(
            runtime,
            Outcome::Err("InsufficientDeposit".to_string()),
            "{label}"
        );
    }
    // Control: deposit + fee succeeds and leaves the authority at 0,
    // which the fee-free model predicts as 5000 remaining.
    let mut h = Harness::new();
    h.set_authority(d + 5_000);
    let ix = register_ix(&h.user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]);
    h.send(&[ix], &[], true, false, true).unwrap();
    println!(
        "DIVERGE  fee/authority-payer/deposit+5000 [D5]: model authority=5000 runtime authority={}",
        h.auth_lamports()
    );
    assert_eq!(h.auth_lamports(), 0);
    assert_eq!(h.pda_lamports(), d);
}

#[test]
fn rent_dust_authority_diverges() {
    // D9: the model only checks authority >= top_up. The runtime also
    // requires every writable account to end the transaction either at
    // zero or rent-exempt; an authority left with dust (non-zero, below
    // the 0-byte rent-exempt minimum) fails the whole transaction with
    // InsufficientFundsForRent even though the program succeeded.
    let d = Harness::new().deposit;
    for (label, prefund, auth) in [
        ("empty-pda-dust-100", 0u64, d + 100),
        ("prefunded-dust-100", 1_000_000, d - 1_000_000 + 100),
    ] {
        let mut h = Harness::new();
        h.set_authority(auth);
        if prefund > 0 {
            h.set_pda(prefund, SYSTEM, vec![]);
        }
        let authority = h.user.pubkey().to_bytes();
        let before = MState {
            record: None,
            authority_lamports: auth as u128,
            pda_lamports: prefund as u128,
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            MCall::default(),
            &m_register(3, &[0x0010]),
        ));
        assert!(
            matches!(model, Outcome::Ok(_)),
            "{label}: model predicts success"
        );
        let r = h.send_user(register_ix(
            &h.user.pubkey(),
            3,
            vec![SchemeId::SLH_DSA_SHA2_128S],
        ));
        let runtime = runtime_outcome(&h, &r);
        assert_diverges(&format!("rent-dust/{label}"), "D9", &model, &runtime);
        assert!(
            format!("{runtime:?}").contains("InsufficientFundsForRent"),
            "{label}: {runtime:?}"
        );
        // Rolled back: no record was created.
        assert!(h.runtime_record().is_none(), "{label}");
    }
    // Controls: ending at exactly zero, or at/above the 0-byte
    // rent-exempt minimum, both succeed and match the model.
    let zero_rent_min = {
        let h = Harness::new();
        h.svm.minimum_balance_for_rent_exemption(0)
    };
    println!("rent: deposit_120={d} rent_exempt_0_bytes={zero_rent_min}");
    for (label, auth) in [("ends-zero", d), ("ends-rent-exempt", d + zero_rent_min)] {
        let mut h = Harness::new();
        h.set_authority(auth);
        h.svm.warp_to_slot(1);
        let authority = h.user.pubkey().to_bytes();
        let before = MState {
            record: None,
            authority_lamports: auth as u128,
            pda_lamports: 0,
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            MCall::default(),
            &m_register(3, &[0x0010]),
        ));
        let r = h.send_user(register_ix(
            &h.user.pubkey(),
            3,
            vec![SchemeId::SLH_DSA_SHA2_128S],
        ));
        assert_match(
            &format!("rent-dust/{label}"),
            &model,
            &runtime_outcome(&h, &r),
        );
    }
}

#[test]
fn remove_full_balance_and_overflow() {
    // Extra lamports sent after Register are refunded in full: MATCH.
    {
        let mut h = Harness::new();
        h.set_authority(10_000_000_000);
        h.svm.warp_to_slot(10);
        h.send_user(register_ix(
            &h.user.pubkey(),
            3,
            vec![SchemeId::SLH_DSA_SHA2_128S],
        ))
        .unwrap();
        let mut acct = h.pda_account().unwrap();
        acct.lamports += 69;
        h.svm.set_account(h.pda, acct).unwrap();
        let authority = h.user.pubkey().to_bytes();
        let before = h.snapshot();
        let model = model_outcome(m_step(
            h.deposit as u128,
            10,
            authority,
            &before,
            MCall::default(),
            &MIx::Remove,
        ));
        let r = h.send_user(remove_ix(&h.user.pubkey()));
        assert_match(
            "remove/full-balance-plus-69",
            &model,
            &runtime_outcome(&h, &r),
        );
    }
    // D7: u64 overflow. Model lamports are Nat; runtime checked_add
    // fails ArithmeticOverflow. Forged balances (total supply makes this
    // unreachable with real lamports; pinned as a model boundary).
    {
        let mut h = Harness::new();
        h.set_authority(u64::MAX - 10);
        let rec = RegistryRecord {
            authority: h.user.pubkey().to_bytes(),
            commitment: [3; 32],
            schemes: vec![SchemeId::SLH_DSA_SHA2_128S],
            deposit_lamports: h.deposit,
            registered_slot: 1,
            updated_slot: 1,
        };
        h.set_pda(h.deposit, a(PROGRAM_ID), rec.pack().unwrap().to_vec());
        let authority = h.user.pubkey().to_bytes();
        let before = MState {
            record: h.runtime_record(),
            authority_lamports: (u64::MAX - 10) as u128,
            pda_lamports: h.deposit as u128,
        };
        let model = model_outcome(m_step(
            h.deposit as u128,
            1,
            authority,
            &before,
            MCall::default(),
            &MIx::Remove,
        ));
        assert!(
            matches!(model, Outcome::Ok(_)),
            "Nat model predicts success: {model:?}"
        );
        let r = h.send_user(remove_ix(&h.user.pubkey()));
        let runtime = runtime_outcome(&h, &r);
        assert_diverges("remove/refund-overflow", "D7", &model, &runtime);
        assert!(
            format!("{runtime:?}").contains("ArithmeticOverflow"),
            "{runtime:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Direct system-program failure modes (the CPI callee's own checks).
// Hand-encoded system instruction data (bincode enum):
// CreateAccount=0, Assign=1, Transfer=2, Allocate=8.
// ---------------------------------------------------------------------------

fn system_ix(accounts: Vec<AccountMeta>, data: Vec<u8>) -> Instruction {
    Instruction {
        program_id: SYSTEM,
        accounts,
        data,
    }
}
fn sys_create(
    from: Address,
    to: Address,
    lamports: u64,
    space: u64,
    owner: Address,
) -> Instruction {
    let mut data = 0u32.to_le_bytes().to_vec();
    data.extend_from_slice(&lamports.to_le_bytes());
    data.extend_from_slice(&space.to_le_bytes());
    data.extend_from_slice(&owner.to_bytes());
    system_ix(
        vec![AccountMeta::new(from, true), AccountMeta::new(to, true)],
        data,
    )
}
fn sys_transfer(from: Address, to: Address, lamports: u64) -> Instruction {
    let mut data = 2u32.to_le_bytes().to_vec();
    data.extend_from_slice(&lamports.to_le_bytes());
    system_ix(
        vec![AccountMeta::new(from, true), AccountMeta::new(to, false)],
        data,
    )
}
fn sys_allocate(acct: Address, space: u64) -> Instruction {
    let mut data = 8u32.to_le_bytes().to_vec();
    data.extend_from_slice(&space.to_le_bytes());
    system_ix(vec![AccountMeta::new(acct, true)], data)
}
fn sys_assign(acct: Address, owner: Address) -> Instruction {
    let mut data = 1u32.to_le_bytes().to_vec();
    data.extend_from_slice(&owner.to_bytes());
    system_ix(vec![AccountMeta::new(acct, true)], data)
}

#[test]
fn system_program_failure_modes_direct() {
    let mut h = Harness::new();
    let deposit = h.deposit;
    let alice = Keypair::new();
    let bob = Keypair::new();
    h.svm.airdrop(&alice.pubkey(), 10_000_000_000).unwrap();
    let send = |h: &mut Harness, ix: Instruction, signers: &[&Keypair]| {
        h.send(&[ix], signers, false, true, false)
    };

    // Control: create_account on a fresh account succeeds.
    let fresh = Keypair::new();
    let r = send(
        &mut h,
        sys_create(alice.pubkey(), fresh.pubkey(), deposit, 120, a(PROGRAM_ID)),
        &[&alice, &fresh],
    );
    println!("system/create_account fresh: {r:?}");
    assert!(r.is_ok());

    // create_account on an already-funded account fails: this is why
    // Register branches on `have == 0` instead of always creating.
    h.svm
        .set_account(
            bob.pubkey(),
            Account {
                lamports: 1,
                owner: SYSTEM,
                ..Default::default()
            },
        )
        .unwrap();
    let r = send(
        &mut h,
        sys_create(alice.pubkey(), bob.pubkey(), deposit, 120, a(PROGRAM_ID)),
        &[&alice, &bob],
    );
    println!("system/create_account prefunded: {:?}", r.as_ref().err());
    assert!(r.is_err(), "create_account on funded account must fail");

    // allocate on an already-allocated account fails.
    let carol = Keypair::new();
    h.svm.airdrop(&carol.pubkey(), deposit).unwrap();
    let r = send(&mut h, sys_allocate(carol.pubkey(), 120), &[&carol]);
    println!("system/allocate fresh: {r:?}");
    assert!(r.is_ok());
    let r = send(&mut h, sys_allocate(carol.pubkey(), 120), &[&carol]);
    println!("system/allocate already-allocated: {:?}", r.as_ref().err());
    assert!(r.is_err(), "second allocate must fail");

    // assign on an account with data: older system-program docs say
    // this fails; the Agave 4.x system program in LiteSVM 0.18.3
    // accepts it (owner changes, data is kept). Pinned as observed;
    // the registry's allocate-then-assign order does not rely on it.
    let r = send(&mut h, sys_assign(carol.pubkey(), a(PROGRAM_ID)), &[&carol]);
    println!("system/assign with-data: {r:?}");
    assert!(
        r.is_ok(),
        "assign with data observed to succeed in this runtime"
    );
    let acct = h.svm.get_account(&carol.pubkey()).unwrap();
    assert_eq!(acct.owner, a(PROGRAM_ID));
    assert_eq!(acct.data.len(), 120);

    // transfer exceeding the balance fails.
    let poor = Keypair::new();
    h.svm
        .set_account(
            poor.pubkey(),
            Account {
                lamports: 100,
                owner: SYSTEM,
                ..Default::default()
            },
        )
        .unwrap();
    let r = send(
        &mut h,
        sys_transfer(poor.pubkey(), alice.pubkey(), 101),
        &[&poor],
    );
    println!("system/transfer insufficient: {:?}", r.as_ref().err());
    assert!(r.is_err(), "over-balance transfer must fail");

    // Control: exact-balance transfer succeeds.
    let r = send(
        &mut h,
        sys_transfer(poor.pubkey(), alice.pubkey(), 100),
        &[&poor],
    );
    println!("system/transfer exact: {r:?}");
    assert!(r.is_ok());
}

// ---------------------------------------------------------------------------
// Negative controls: the comparator must catch wrong predictions.
// ---------------------------------------------------------------------------

#[test]
fn negative_controls() {
    let base = MState {
        record: None,
        authority_lamports: 100,
        pda_lamports: 50,
    };
    // Wrong lamports, wrong error, and Ok-vs-Err are all detected.
    assert!(!agrees(
        &Outcome::Ok(base.clone()),
        &Outcome::Ok(MState {
            authority_lamports: 99,
            ..base.clone()
        })
    ));
    assert!(!agrees(
        &Outcome::Err("NotRegistered".into()),
        &Outcome::Err("AlreadyRegistered".into())
    ));
    assert!(!agrees(
        &Outcome::Ok(base.clone()),
        &Outcome::Err("NotRegistered".into())
    ));
    assert!(agrees(&Outcome::Ok(base.clone()), &Outcome::Ok(base)));

    // A tampered vector commitment must not match the runtime record.
    let v: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    let case = &v["cases"][0];
    let mut h = Harness::new();
    h.set_authority(10_000_000_000);
    let data = hex_decode(case["register_data_hex"].as_str().unwrap());
    h.send_user(raw_ix(&h.user.pubkey(), h.pda, data)).unwrap();
    let mut tampered = hex_decode(case["commitment_hex"].as_str().unwrap());
    tampered[0] ^= 1;
    assert_ne!(
        tampered,
        h.runtime_record().unwrap().commitment,
        "tampered commitment must be detected"
    );

    // Model-only arithmetic control: top-up truncation above deposit.
    let s = MState {
        record: None,
        authority_lamports: 0,
        pda_lamports: 2_000_000,
    };
    let out = m_step(
        1_259_840,
        1,
        [1; 32],
        &s,
        MCall::default(),
        &m_register(3, &[0x0010]),
    )
    .unwrap();
    assert_eq!(out.pda_lamports, 2_000_000);
    assert_eq!(out.authority_lamports, 0);
    println!("negative controls: comparator rejects wrong lamports/error/outcome; tampered vector detected");
}
