//! Runs the built SBF program in LiteSVM. The binary comes from
//! `cargo-build-sbf --manifest-path clawd-pq-key-registry-program/Cargo.toml`
//! (run automatically if `target/deploy/*.so` is missing). Rebuild after
//! changing the program: a stale `.so` is not detected.

use {
    clawd_pq_key_registry_interface::RegistryError,
    clawd_pq_key_registry_interface::{
        find_record_address, instruction as ri,
        processor::{apply, Context, Effect},
        state::RegistryRecord,
        SchemeId, PROGRAM_ID,
    },
    clawd_pq_key_registry_program::processor::error_code,
    litesvm::LiteSVM,
    sv_account::Account,
    solana_address::Address,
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

/// Builds the SBF binary with `cargo-build-sbf` if it is missing, so that
/// `cargo test --workspace` works from a clean checkout.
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

fn setup() -> (LiteSVM, Keypair) {
    ensure_built();
    let mut svm = LiteSVM::new();
    svm.add_program_from_file(a(PROGRAM_ID), SO)
        .expect("build the program with cargo-build-sbf first");
    let user = Keypair::new();
    svm.airdrop(&user.pubkey(), 10_000_000_000).unwrap();
    (svm, user)
}

fn send(
    svm: &mut LiteSVM,
    ix: Instruction,
    payer: &Keypair,
    signers: &[&Keypair],
) -> Result<(), TransactionError> {
    svm.expire_blockhash();
    let tx = Transaction::new_signed_with_payer(
        &[ix],
        Some(&payer.pubkey()),
        signers,
        svm.latest_blockhash(),
    );
    svm.send_transaction(tx).map(|_| ()).map_err(|e| e.err)
}

fn custom(e: RegistryError) -> TransactionError {
    TransactionError::InstructionError(0, InstructionError::Custom(error_code(&e)))
}

fn record_pda(user: &Address) -> Address {
    a(find_record_address(&i(user)).0)
}

fn register(user: &Address, c: u8, s: Vec<SchemeId>) -> Instruction {
    conv(ri::register(&i(user), [c; 32], s).unwrap())
}
fn replace(user: &Address, c: u8, s: Vec<SchemeId>) -> Instruction {
    conv(ri::replace(&i(user), [c; 32], s).unwrap())
}
fn remove(user: &Address) -> Instruction {
    conv(ri::remove(&i(user)))
}

#[test]
fn lifecycle_matches_reference_model() {
    let (mut svm, user) = setup();
    let pda = record_pda(&user.pubkey());
    let deposit = svm.minimum_balance_for_rent_exemption(RegistryRecord::LEN);
    svm.warp_to_slot(100);

    send(
        &mut svm,
        register(&user.pubkey(), 3, vec![SchemeId::SLH_DSA_SHA2_128S]),
        &user,
        &[&user],
    )
    .unwrap();
    let acct = svm.get_account(&pda).unwrap();
    assert_eq!(acct.owner, a(PROGRAM_ID));
    assert_eq!(acct.lamports, deposit);
    let rec = RegistryRecord::unpack(&acct.data).unwrap();
    let ctx = Context {
        authority: i(&user.pubkey()),
        authority_signed: true,
        record_address: i(&pda),
        record: None,
        required_deposit: deposit,
        record_lamports: 0,
        authority_lamports: u64::MAX,
        slot: 100,
    };
    let reg_ix = ri::RegistryInstruction::Register {
        commitment: [3; 32],
        schemes: vec![SchemeId::SLH_DSA_SHA2_128S],
    };
    let Effect::Created {
        record: expected, ..
    } = apply(&reg_ix, &ctx).unwrap()
    else {
        panic!()
    };
    assert_eq!(rec, expected);

    // second Register fails
    assert_eq!(
        send(
            &mut svm,
            register(&user.pubkey(), 4, vec![SchemeId::FN_DSA_512]),
            &user,
            &[&user]
        ),
        Err(custom(RegistryError::AlreadyRegistered))
    );

    svm.warp_to_slot(200);
    let schemes = vec![SchemeId::FN_DSA_512, SchemeId::SLH_DSA_SHA2_128S];
    send(
        &mut svm,
        replace(&user.pubkey(), 4, schemes.clone()),
        &user,
        &[&user],
    )
    .unwrap();
    let rec2 = RegistryRecord::unpack(&svm.get_account(&pda).unwrap().data).unwrap();
    assert_eq!((rec2.registered_slot, rec2.updated_slot), (100, 200));
    assert_eq!((rec2.commitment, rec2.schemes.clone()), ([4; 32], schemes));

    let before = svm.get_balance(&user.pubkey()).unwrap();
    send(&mut svm, remove(&user.pubkey()), &user, &[&user]).unwrap();
    let after = svm.get_balance(&user.pubkey()).unwrap();
    assert_eq!(after, before + deposit - 5000);
    assert!(svm
        .get_account(&pda)
        .is_none_or(|x| x.lamports == 0 && x.data.is_empty()));

    // can register again after remove
    send(
        &mut svm,
        register(&user.pubkey(), 5, vec![SchemeId::ML_DSA_44]),
        &user,
        &[&user],
    )
    .unwrap();
}

#[test]
fn unauthorized_attempts_fail() {
    let (mut svm, victim) = setup();
    let attacker = Keypair::new();
    svm.airdrop(&attacker.pubkey(), 10_000_000_000).unwrap();
    send(
        &mut svm,
        register(&victim.pubkey(), 1, vec![SchemeId::FN_DSA_512]),
        &victim,
        &[&victim],
    )
    .unwrap();
    let pda = record_pda(&victim.pubkey());
    let snapshot = svm.get_account(&pda).unwrap();

    // Victim listed as authority but not signing.
    for mut ix in [
        replace(&victim.pubkey(), 9, vec![SchemeId::FN_DSA_512]),
        remove(&victim.pubkey()),
    ] {
        ix.accounts[0].is_signer = false;
        assert_eq!(
            send(&mut svm, ix, &attacker, &[&attacker]),
            Err(custom(RegistryError::MissingAuthoritySignature))
        );
    }
    // Attacker signs as authority but points at the victim's record.
    for mut ix in [
        replace(&attacker.pubkey(), 9, vec![SchemeId::FN_DSA_512]),
        remove(&attacker.pubkey()),
        register(&attacker.pubkey(), 9, vec![SchemeId::FN_DSA_512]),
    ] {
        ix.accounts[1].pubkey = pda;
        assert_eq!(
            send(&mut svm, ix, &attacker, &[&attacker]),
            Err(custom(RegistryError::WrongRecordAddress))
        );
    }
    // A record owned by the program but bound to someone else (forged
    // account at the attacker's PDA) is rejected.
    let apda = record_pda(&attacker.pubkey());
    svm.set_account(
        apda,
        Account {
            owner: a(PROGRAM_ID),
            ..snapshot.clone()
        },
    )
    .unwrap();
    assert_eq!(
        send(
            &mut svm,
            remove(&attacker.pubkey()),
            &attacker,
            &[&attacker]
        ),
        Err(custom(RegistryError::AuthorityMismatch))
    );

    assert_eq!(svm.get_account(&pda).unwrap(), snapshot);
}

#[test]
fn edge_cases() {
    let (mut svm, user) = setup();
    // Replace/Remove before Register.
    assert_eq!(
        send(
            &mut svm,
            replace(&user.pubkey(), 1, vec![SchemeId::FN_DSA_512]),
            &user,
            &[&user]
        ),
        Err(custom(RegistryError::NotRegistered))
    );
    assert_eq!(
        send(&mut svm, remove(&user.pubkey()), &user, &[&user]),
        Err(custom(RegistryError::NotRegistered))
    );
    // Bad data: reserved scheme (Ax).
    let mut ix = register(&user.pubkey(), 1, vec![SchemeId::FN_DSA_512]);
    ix.data[34] = 0x40;
    assert_eq!(
        send(&mut svm, ix, &user, &[&user]),
        Err(custom(RegistryError::UnknownScheme(0x40)))
    );
    // Bad data: unknown tag.
    let mut ix = remove(&user.pubkey());
    ix.data = vec![3];
    assert_eq!(
        send(&mut svm, ix, &user, &[&user]),
        Err(custom(RegistryError::InvalidInstructionData))
    );
    // Wrong system program id.
    let mut ix = register(&user.pubkey(), 1, vec![SchemeId::FN_DSA_512]);
    ix.accounts[2].pubkey = a(PROGRAM_ID);
    assert_eq!(
        send(&mut svm, ix, &user, &[&user]),
        Err(TransactionError::InstructionError(
            0,
            InstructionError::IncorrectProgramId
        ))
    );
    // Pre-funded PDA (griefing attempt) still registers.
    let pda = record_pda(&user.pubkey());
    svm.set_account(
        pda,
        Account {
            lamports: 1,
            owner: SYSTEM,
            ..Default::default()
        },
    )
    .unwrap();
    send(
        &mut svm,
        register(&user.pubkey(), 1, vec![SchemeId::FN_DSA_512]),
        &user,
        &[&user],
    )
    .unwrap();
    let acct = svm.get_account(&pda).unwrap();
    assert_eq!(
        acct.lamports,
        svm.minimum_balance_for_rent_exemption(RegistryRecord::LEN)
    );
    assert_eq!(acct.owner, a(PROGRAM_ID));
}
