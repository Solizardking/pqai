//! PROTOCOL.md conformance beyond the ported official tests: each error code
//! 0-9 hit by name (and all ten hit), prefund-style `Create` inside a real
//! transaction, the update lock across several updates, and compute units.
//! Every instruction is built by `clawd-pq-registry-v1-compat`.

mod common;

use {
    clawd_pq_registry_v1_compat::{
        instruction,
        lock::{lock_of, LockNonce},
        state::{find_registry_address, Registry, ACCOUNT_LEN, RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT},
    },
    common::{custom, system_account, RegistryError, CPI_CALLER_SO, SOL, SYSTEM_PROGRAM_ID},
    mollusk_svm::{
        program::{create_program_account_loader_v3, keyed_account_for_system_program},
        result::{types::TransactionProgramResult, ProgramResult},
        Mollusk,
    },
    solana_account::Account,
    solana_instruction::{AccountMeta, Instruction},
    solana_program_error::ProgramError,
    solana_pubkey::Pubkey,
    std::collections::BTreeSet,
};

const NONCE_0: LockNonce = [0x22; 16];
const UNLOCK_0: [u8; 32] = [0x11; 32];
const NONCE_1: LockNonce = [0x44; 16];
const UNLOCK_1: [u8; 32] = [0x33; 32];
const NONCE_2: LockNonce = [0x66; 16];
const UNLOCK_2: [u8; 32] = [0x55; 32];

struct Env {
    mollusk: Mollusk,
    program_id: Pubkey,
    wallet: Pubkey,
    registry: Pubkey,
}

fn setup() -> Env {
    let program_id = Pubkey::new_unique();
    let mollusk = common::mollusk(&program_id);
    let wallet = Pubkey::new_unique();
    let registry = find_registry_address(&program_id, &wallet).0;
    Env {
        mollusk,
        program_id,
        wallet,
        registry,
    }
}

impl Env {
    fn rent(&self) -> u64 {
        self.mollusk.sysvars().rent.minimum_balance(ACCOUNT_LEN)
    }

    fn create_ix(&self, root: [u8; 32], lock: [u8; 32]) -> Instruction {
        instruction::create(&self.program_id, &self.wallet, root, NONCE_0, lock)
    }

    fn update_ix(&self, root: [u8; 32], unlock: [u8; 32], nonce: LockNonce, lock: [u8; 32]) -> Instruction {
        instruction::update(&self.program_id, &self.wallet, root, unlock, nonce, lock)
    }

    fn create_accounts(&self, registry: Account) -> Vec<(Pubkey, Account)> {
        vec![
            (self.wallet, system_account(SOL)),
            (self.registry, registry),
            keyed_account_for_system_program(),
        ]
    }

    fn registered(&self) -> Account {
        let r = self.mollusk.process_instruction(
            &self.create_ix([7; 32], lock_of(&UNLOCK_0)),
            &self.create_accounts(system_account(self.rent())),
        );
        assert_eq!(r.program_result, ProgramResult::Success);
        r.get_account(&self.registry).unwrap().clone()
    }

    fn update(&self, acct: &Account, ix: &Instruction) -> (ProgramResult, Account) {
        let r = self.mollusk.process_instruction(
            ix,
            &[(self.wallet, system_account(SOL)), (self.registry, acct.clone())],
        );
        let a = r.get_account(&self.registry).unwrap().clone();
        (r.program_result, a)
    }
}

/// One scenario per PROTOCOL.md error code, and a check that all ten codes
/// (and only those) were produced.
#[test]
fn every_error_code_0_to_9() {
    let env = setup();
    let mut hit = BTreeSet::new();
    let mut expect = |r: ProgramResult, e: RegistryError| {
        assert_eq!(r, custom(e), "{e:?}");
        hit.insert(e as u32);
    };
    let acct = env.registered();
    let dest = Pubkey::new_unique();
    let other = Pubkey::new_unique();

    // 0 InvalidRegistryAddress: Create at the PDA of another wallet.
    let mut ix = instruction::create(&env.program_id, &other, [7; 32], NONCE_0, lock_of(&UNLOCK_0));
    ix.accounts[1].pubkey = env.registry;
    let r = env.mollusk.process_instruction(
        &ix,
        &[
            (other, system_account(SOL)),
            (env.registry, system_account(env.rent())),
            keyed_account_for_system_program(),
        ],
    );
    expect(r.program_result, RegistryError::InvalidRegistryAddress);

    // 1 AlreadyInitialized: Create on a registered wallet.
    let r = env.mollusk.process_instruction(
        &env.create_ix([9; 32], lock_of(&UNLOCK_1)),
        &env.create_accounts(acct.clone()),
    );
    expect(r.program_result, RegistryError::AlreadyInitialized);

    // 2 Uninitialized: Close on a wallet with no registry.
    let r = env.mollusk.process_instruction(
        &instruction::close(&env.program_id, &env.wallet, &dest, UNLOCK_0),
        &[
            (env.wallet, system_account(SOL)),
            (env.registry, Account::default()),
            (dest, system_account(0)),
        ],
    );
    expect(r.program_result, RegistryError::Uninitialized);

    // 3 ZeroRoot: on Create and on Update.
    let r = env.mollusk.process_instruction(
        &env.create_ix([0; 32], lock_of(&UNLOCK_0)),
        &env.create_accounts(system_account(env.rent())),
    );
    expect(r.program_result, RegistryError::ZeroRoot);
    let (r, _) = env.update(&acct, &env.update_ix([0; 32], UNLOCK_0, NONCE_1, lock_of(&UNLOCK_1)));
    expect(r, RegistryError::ZeroRoot);

    // 4 WalletMismatch: another signer pointed at this registry.
    let mut ix = instruction::close(&env.program_id, &other, &dest, UNLOCK_0);
    ix.accounts[1].pubkey = env.registry;
    let r = env.mollusk.process_instruction(
        &ix,
        &[
            (other, system_account(SOL)),
            (env.registry, acct.clone()),
            (dest, system_account(0)),
        ],
    );
    expect(r.program_result, RegistryError::WalletMismatch);

    // 5 InvalidDestination: Close into the registry itself.
    let r = env.mollusk.process_instruction(
        &instruction::close(&env.program_id, &env.wallet, &env.registry, UNLOCK_0),
        &[(env.wallet, system_account(SOL)), (env.registry, acct.clone())],
    );
    expect(r.program_result, RegistryError::InvalidDestination);

    // 6 WrongUnlock.
    let (r, _) = env.update(&acct, &env.update_ix([8; 32], [0x99; 32], NONCE_1, lock_of(&UNLOCK_1)));
    expect(r, RegistryError::WrongUnlock);

    // 7 ZeroLock: on Create and on Update.
    let r = env.mollusk.process_instruction(
        &env.create_ix([7; 32], [0; 32]),
        &env.create_accounts(system_account(env.rent())),
    );
    expect(r.program_result, RegistryError::ZeroLock);
    let (r, _) = env.update(&acct, &env.update_ix([8; 32], UNLOCK_0, NONCE_1, [0; 32]));
    expect(r, RegistryError::ZeroLock);

    // 8 LockReused: Update storing the lock it opens (any nonce).
    let (r, _) = env.update(&acct, &env.update_ix([8; 32], UNLOCK_0, NONCE_1, lock_of(&UNLOCK_0)));
    expect(r, RegistryError::LockReused);

    // 9 NotTopLevel: Create sent through a CPI caller with the wallet's signature.
    let mut mollusk = common::mollusk(&env.program_id);
    let caller = Pubkey::new_unique();
    mollusk.add_program(&caller, CPI_CALLER_SO);
    let ix = env.create_ix([7; 32], lock_of(&UNLOCK_0));
    let mut accounts = ix.accounts.clone();
    accounts.push(AccountMeta::new_readonly(env.program_id, false));
    let r = mollusk.process_instruction(
        &Instruction {
            program_id: caller,
            accounts,
            data: ix.data,
        },
        &[
            (env.wallet, system_account(SOL)),
            (env.registry, system_account(env.rent())),
            keyed_account_for_system_program(),
            (env.program_id, create_program_account_loader_v3(&env.program_id)),
        ],
    );
    expect(r.program_result, RegistryError::NotTopLevel);

    assert_eq!(hit, (0..10).collect::<BTreeSet<u32>>());
    for code in 0..10 {
        assert_eq!(RegistryError::from_u32(code).map(|e| e as u32), Some(code));
    }
}

/// The documented flow: `Transfer payer → PDA` then `Create`, in one
/// transaction, built by the compat client's `create_with_deposit`. The
/// program moves no lamports itself; the wallet pays nothing.
#[test]
fn prefund_create_in_one_transaction() {
    let env = setup();
    assert_eq!(env.rent(), RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT);
    let payer = Pubkey::new_unique();
    let ixs = instruction::create_with_deposit(
        &env.program_id,
        &payer,
        &env.wallet,
        env.rent(),
        [7; 32],
        NONCE_0,
        lock_of(&UNLOCK_0),
    );
    let r = env.mollusk.process_transaction_instructions(
        &ixs,
        &[
            (payer, system_account(SOL)),
            (env.wallet, system_account(SOL)),
            (env.registry, Account::default()),
            keyed_account_for_system_program(),
        ],
        None,
    );
    assert_eq!(r.program_result, TransactionProgramResult::Success);
    let reg = r.get_account(&env.registry).unwrap();
    assert_eq!(reg.owner, env.program_id);
    assert_eq!(reg.lamports, env.rent());
    assert_eq!(reg.data.len(), ACCOUNT_LEN);
    assert_eq!(r.get_account(&payer).unwrap().lamports, SOL - env.rent());
    assert_eq!(r.get_account(&env.wallet).unwrap().lamports, SOL);
}

/// Lamports a third party sent to the PDA beforehand count toward the
/// deposit, so pre-funding cannot block registration.
#[test]
fn prefunded_pda_cannot_block_create() {
    let env = setup();
    let payer = Pubkey::new_unique();

    // Griefed with 1 lamport: the client tops up the rest in the same transaction.
    let ixs = instruction::create_with_deposit(
        &env.program_id,
        &payer,
        &env.wallet,
        env.rent() - 1,
        [7; 32],
        NONCE_0,
        lock_of(&UNLOCK_0),
    );
    let r = env.mollusk.process_transaction_instructions(
        &ixs,
        &[
            (payer, system_account(SOL)),
            (env.wallet, system_account(SOL)),
            (env.registry, system_account(1)),
            keyed_account_for_system_program(),
        ],
        None,
    );
    assert_eq!(r.program_result, TransactionProgramResult::Success);
    assert_eq!(r.get_account(&env.registry).unwrap().lamports, env.rent());

    // Already holding far more than the minimum: Create alone succeeds and
    // keeps every lamport.
    let r = env.mollusk.process_instruction(
        &env.create_ix([7; 32], lock_of(&UNLOCK_0)),
        &env.create_accounts(system_account(3 * env.rent())),
    );
    assert_eq!(r.program_result, ProgramResult::Success);
    assert_eq!(r.get_account(&env.registry).unwrap().lamports, 3 * env.rent());

    // A deposit one lamport short fails the whole transaction.
    let ixs = instruction::create_with_deposit(
        &env.program_id,
        &payer,
        &env.wallet,
        env.rent() - 1,
        [7; 32],
        NONCE_0,
        lock_of(&UNLOCK_0),
    );
    let r = env.mollusk.process_transaction_instructions(
        &ixs,
        &[
            (payer, system_account(SOL)),
            (env.wallet, system_account(SOL)),
            (env.registry, Account::default()),
            keyed_account_for_system_program(),
        ],
        None,
    );
    assert_eq!(
        r.program_result,
        TransactionProgramResult::Failure(1, ProgramError::AccountNotRentExempt)
    );

    // Something other than an empty system account at the PDA.
    let mut not_empty = system_account(env.rent());
    not_empty.data = vec![0; 1];
    let r = env.mollusk.process_instruction(
        &env.create_ix([7; 32], lock_of(&UNLOCK_0)),
        &env.create_accounts(not_empty),
    );
    assert_eq!(r.program_result, custom(RegistryError::AlreadyInitialized));
}

/// The update lock over a chain of updates: each `Update` reveals the unlock
/// it opens, every earlier unlock stops working on both `Update` and `Close`,
/// and only the immediate reuse of the opened lock is refused on chain
/// (PROTOCOL.md: the program refuses only the zero lock and that one).
#[test]
fn update_lock_chain() {
    let env = setup();
    let acct0 = env.registered();

    let (r, acct1) = env.update(&acct0, &env.update_ix([8; 32], UNLOCK_0, NONCE_1, lock_of(&UNLOCK_1)));
    assert_eq!(r, ProgramResult::Success);
    let reg = Registry::unpack_initialized(&acct1.data).unwrap();
    assert_eq!((reg.root, reg.lock_nonce, reg.lock), ([8; 32], NONCE_1, lock_of(&UNLOCK_1)));

    // The revealed UNLOCK_0 opens nothing now.
    let (r, after) = env.update(&acct1, &env.update_ix([9; 32], UNLOCK_0, NONCE_2, lock_of(&UNLOCK_2)));
    assert_eq!(r, custom(RegistryError::WrongUnlock));
    assert_eq!(after, acct1);
    // Reusing the lock being opened.
    let (r, _) = env.update(&acct1, &env.update_ix([9; 32], UNLOCK_1, NONCE_2, lock_of(&UNLOCK_1)));
    assert_eq!(r, custom(RegistryError::LockReused));

    let (r, acct2) = env.update(&acct1, &env.update_ix([9; 32], UNLOCK_1, NONCE_2, lock_of(&UNLOCK_2)));
    assert_eq!(r, ProgramResult::Success);
    // Update keeps the header and the lamports.
    assert_eq!(acct2.lamports, acct0.lamports);
    assert_eq!(acct2.data[..34], acct0.data[..34]);

    let dest = Pubkey::new_unique();
    for stale in [UNLOCK_0, UNLOCK_1] {
        let r = env.mollusk.process_instruction(
            &instruction::close(&env.program_id, &env.wallet, &dest, stale),
            &[
                (env.wallet, system_account(SOL)),
                (env.registry, acct2.clone()),
                (dest, system_account(0)),
            ],
        );
        assert_eq!(r.program_result, custom(RegistryError::WrongUnlock));
    }
    let r = env.mollusk.process_instruction(
        &instruction::close(&env.program_id, &env.wallet, &dest, UNLOCK_2),
        &[
            (env.wallet, system_account(SOL)),
            (env.registry, acct2),
            (dest, system_account(0)),
        ],
    );
    assert_eq!(r.program_result, ProgramResult::Success);
    assert_eq!(r.get_account(&dest).unwrap().lamports, env.rent());
    let closed = r.get_account(&env.registry).unwrap();
    assert_eq!((closed.lamports, closed.data.len(), closed.owner), (0, 0, SYSTEM_PROGRAM_ID));
}

/// Data that is not exactly one of the three encodings is refused before any
/// account is read.
#[test]
fn malformed_instruction_data() {
    let env = setup();
    let acct = env.registered();
    for data in [vec![], vec![3], vec![2; 32], vec![2; 34], vec![0; 80], vec![1; 114]] {
        let r = env.mollusk.process_instruction(
            &Instruction::new_with_bytes(
                env.program_id,
                &data,
                vec![
                    AccountMeta::new_readonly(env.wallet, true),
                    AccountMeta::new(env.registry, false),
                ],
            ),
            &[(env.wallet, system_account(SOL)), (env.registry, acct.clone())],
        );
        assert_eq!(
            r.program_result,
            ProgramResult::Failure(ProgramError::InvalidInstructionData),
            "{data:?}"
        );
    }
}

/// Compute units under Mollusk, for the report. PROTOCOL.md (upstream
/// a20a394, #49) quotes `Create` 1,924 + 332 × (255 − bump), `Update` 592,
/// `Close` 596 for the official program; before 23c9451 (#61) it was about
/// 6,200 / 970 / 840. Only sanity-bounded here; see `compute_units_by_bump`.
#[test]
fn compute_units() {
    let env = setup();
    let r = env.mollusk.process_instruction(
        &env.create_ix([7; 32], lock_of(&UNLOCK_0)),
        &env.create_accounts(system_account(env.rent())),
    );
    assert_eq!(r.program_result, ProgramResult::Success);
    let create = r.compute_units_consumed;
    let acct = r.get_account(&env.registry).unwrap().clone();
    let r = env.mollusk.process_instruction(
        &env.update_ix([8; 32], UNLOCK_0, NONCE_1, lock_of(&UNLOCK_1)),
        &[(env.wallet, system_account(SOL)), (env.registry, acct)],
    );
    let update = r.compute_units_consumed;
    let acct = r.get_account(&env.registry).unwrap().clone();
    let dest = Pubkey::new_unique();
    let r = env.mollusk.process_instruction(
        &instruction::close(&env.program_id, &env.wallet, &dest, UNLOCK_1),
        &[
            (env.wallet, system_account(SOL)),
            (env.registry, acct),
            (dest, system_account(0)),
        ],
    );
    let close = r.compute_units_consumed;
    println!("compute units: create={create} update={update} close={close}");
    assert!(create < 20_000 && update < 5_000 && close < 5_000);
}

/// `Create` cost by PDA bump, as upstream's `program/benches/compute_units.rs`
/// measures it (bumps 255, 254, 253, 249). Prints the numbers for the report
/// and checks they follow upstream's shape: a constant step per bump below
/// 255, since `derive_program_address` pays one address derivation per
/// candidate.
#[test]
fn compute_units_by_bump() {
    let program_id = Pubkey::new_unique();
    let mollusk = common::mollusk(&program_id);
    let rent = mollusk.sysvars().rent.minimum_balance(ACCOUNT_LEN);
    let mut cus = Vec::new();
    for want in [255u8, 254, 253, 249] {
        let wallet = (0..)
            .map(|_| Pubkey::new_unique())
            .find(|w| find_registry_address(&program_id, w).1 == want)
            .unwrap();
        let registry = find_registry_address(&program_id, &wallet).0;
        let r = mollusk.process_instruction(
            &instruction::create(&program_id, &wallet, [7; 32], NONCE_0, lock_of(&UNLOCK_0)),
            &[
                (wallet, system_account(SOL)),
                (registry, system_account(rent)),
                keyed_account_for_system_program(),
            ],
        );
        assert_eq!(r.program_result, ProgramResult::Success);
        println!("create (bump {want}): {} CU", r.compute_units_consumed);
        cus.push(r.compute_units_consumed);
    }
    let step = cus[1] - cus[0];
    assert_eq!(cus[2] - cus[1], step);
    assert_eq!(cus[3] - cus[0], 6 * step);
    assert!(cus[0] < 2_500 && cus[3] < 4_500, "{cus:?}");
}
