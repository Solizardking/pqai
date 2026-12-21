//! Ported from solana-program/pq-key-registry `program/tests/common/mod.rs`
//! at a1fb25a (Apache-2.0; see NOTICE). Unchanged apart from: the program is
//! loaded as `clawd_pq_registry_v1_program` from `SBF_OUT_DIR` (default
//! `<crate>/target/deploy`), and the interface crate is replaced by the
//! [`iface`] shim over this repo's compat client and program interface.
//!
//! Runs the compiled program under Mollusk, which finds
//! `solana_pq_key_registry_program.so` in `SBF_OUT_DIR` (`target/deploy`, set
//! in `.cargo/config.toml`). Build it first: `cargo build-sbf --manifest-path
//! program/Cargo.toml`, and for the CPI test `cargo build-sbf --manifest-path
//! program/tests/fixtures/cpi-caller/Cargo.toml`.

#![allow(dead_code)]

use {
    mollusk_svm::{
        program::keyed_account_for_system_program,
        result::{types::TransactionResult, ProgramResult},
        Mollusk,
    },
    solana_account::Account,
    solana_address::Address,
    solana_hash::Hash,
    solana_instruction::{AccountMeta, Instruction},
    iface::{
        error::RegistryError,
        find_registry_address, instruction,
        lock::{lock_of, LockNonce},
        state::ACCOUNT_LEN,
    },
    solana_program_error::ProgramError,
};

pub const SOL: u64 = 1_000_000_000;

/// The lock `Create` sets in these tests, and the unlock that opens it.
pub const NONCE_0: LockNonce = [0x22; 16];
pub const UNLOCK_0: Hash = h(0x11);
/// The lock `Update` sets in these tests, and the unlock that opens it.
pub const NONCE_1: LockNonce = [0x44; 16];
pub const UNLOCK_1: Hash = h(0x33);

/// The hash whose 32 bytes are all `b`.
pub const fn h(b: u8) -> Hash {
    Hash::new_from_array([b; 32])
}

pub struct Env {
    pub mollusk: Mollusk,
    pub program_id: Address,
    pub wallet: Address,
    pub registry: Address,
    pub bump: u8,
}

pub fn setup() -> Env {
    let program_id = Address::new_unique();
    let mollusk = {
        if std::env::var_os("SBF_OUT_DIR").is_none() {
            std::env::set_var("SBF_OUT_DIR", concat!(env!("CARGO_MANIFEST_DIR"), "/target/deploy"));
        }
        Mollusk::new(&program_id, "clawd_pq_registry_v1_program")
    };
    let wallet = Address::new_unique();
    let (registry, bump) = find_registry_address(&program_id, &wallet);
    Env {
        mollusk,
        program_id,
        wallet,
        registry,
        bump,
    }
}

pub fn system_account(lamports: u64) -> Account {
    Account::empty(lamports, &solana_system_interface::program::id())
}

pub fn custom(e: RegistryError) -> ProgramResult {
    ProgramResult::Failure(ProgramError::Custom(e as u32))
}

impl Env {
    pub fn rent(&self) -> u64 {
        self.mollusk.sysvars().rent.minimum_balance(ACCOUNT_LEN)
    }

    /// `Create` with the lock opened by [`UNLOCK_0`].
    pub fn create_ix(&self, wallet: Address, root: Hash) -> Instruction {
        instruction::create(
            &self.program_id,
            &wallet,
            root,
            NONCE_0,
            lock_of(UNLOCK_0.as_bytes()),
        )
    }

    /// `Update` with `unlock`, setting the lock opened by [`UNLOCK_1`].
    pub fn update_ix(&self, wallet: Address, new_root: Hash, unlock: Hash) -> Instruction {
        instruction::update(
            &self.program_id,
            &wallet,
            new_root,
            unlock,
            NONCE_1,
            lock_of(UNLOCK_1.as_bytes()),
        )
    }

    pub fn close_ix(&self, wallet: Address, destination: Address, unlock: Hash) -> Instruction {
        instruction::close(&self.program_id, &wallet, &destination, unlock)
    }

    /// Runs `Create` against a registry account in state `registry_account`
    /// and returns the result and the resulting registry account.
    pub fn create(&self, registry_account: Account, root: Hash) -> (ProgramResult, Account) {
        let r = self.mollusk.process_instruction(
            &self.create_ix(self.wallet, root),
            &[
                (self.wallet, system_account(SOL)),
                (self.registry, registry_account),
                keyed_account_for_system_program(),
            ],
        );
        let acct = r.get_account(&self.registry).unwrap().clone();
        (r.program_result, acct)
    }

    /// The registry PDA funded with the rent-exempt minimum, as the client's
    /// transfer before `Create` leaves it.
    pub fn funded(&self) -> Account {
        system_account(self.rent())
    }

    /// A registry account as `Create` leaves it.
    pub fn registered(&self, root: Hash) -> Account {
        let (r, acct) = self.create(self.funded(), root);
        assert_eq!(r, ProgramResult::Success);
        acct
    }

    /// Runs `Update` and `Close` (to a fresh destination) with [`UNLOCK_0`]
    /// against a registry account in state `registry_account`, with the
    /// registry's account meta changed by `meta`, and returns both results.
    pub fn update_and_close(
        &self,
        registry: Address,
        registry_account: &Account,
        meta: impl Fn(&mut AccountMeta),
    ) -> [ProgramResult; 2] {
        let dest = Address::new_unique();
        let mut update = self.update_ix(self.wallet, h(8), UNLOCK_0);
        let mut close = self.close_ix(self.wallet, dest, UNLOCK_0);
        for ix in [&mut update, &mut close] {
            ix.accounts[1].pubkey = registry;
            meta(&mut ix.accounts[1]);
        }
        [
            self.mollusk
                .process_instruction(
                    &update,
                    &[
                        (self.wallet, system_account(SOL)),
                        (registry, registry_account.clone()),
                    ],
                )
                .program_result,
            self.mollusk
                .process_instruction(
                    &close,
                    &[
                        (self.wallet, system_account(SOL)),
                        (registry, registry_account.clone()),
                        (dest, system_account(5)),
                    ],
                )
                .program_result,
        ]
    }

    /// Runs `instructions` as one transaction.
    pub fn transaction(
        &self,
        instructions: &[Instruction],
        accounts: &[(Address, Account)],
    ) -> TransactionResult {
        self.mollusk
            .process_transaction_instructions(instructions, accounts, None)
    }
}

/// The parts of `solana_pq_key_registry_interface` (a1fb25a) the upstream
/// tests use, backed by this repo's compat client (instruction builders, PDA)
/// and this crate's `interface` module (errors, account layout, lock).
pub mod iface {
    pub mod error {
        pub use clawd_pq_registry_v1_program::interface::RegistryError;
    }
    pub mod lock {
        pub use clawd_pq_registry_v1_program::interface::{lock_of, LockNonce};
    }
    pub mod state {
        #[allow(unused_imports)]
        pub use clawd_pq_registry_v1_program::interface::{Registry, ACCOUNT_LEN, ACCOUNT_VERSION};
    }
    pub use clawd_pq_registry_v1_compat::state::find_registry_address;
    pub mod instruction {
        use {
            super::lock::LockNonce, clawd_pq_registry_v1_compat::instruction as c,
            solana_address::Address, solana_hash::Hash, solana_instruction::Instruction,
        };
        pub fn create(program_id: &Address, wallet: &Address, root: Hash, lock_nonce: LockNonce, lock: Hash) -> Instruction {
            c::create(program_id, wallet, root.to_bytes(), lock_nonce, lock.to_bytes())
        }
        pub fn create_with_deposit(
            program_id: &Address, payer: &Address, wallet: &Address, deposit: u64,
            root: Hash, lock_nonce: LockNonce, lock: Hash,
        ) -> [Instruction; 2] {
            c::create_with_deposit(program_id, payer, wallet, deposit, root.to_bytes(), lock_nonce, lock.to_bytes())
        }
        pub fn update(
            program_id: &Address, wallet: &Address, new_root: Hash, unlock: Hash,
            next_lock_nonce: LockNonce, next_lock: Hash,
        ) -> Instruction {
            c::update(program_id, wallet, new_root.to_bytes(), unlock.to_bytes(), next_lock_nonce, next_lock.to_bytes())
        }
        pub fn close(program_id: &Address, wallet: &Address, destination: &Address, unlock: Hash) -> Instruction {
            c::close(program_id, wallet, destination, unlock.to_bytes())
        }
    }
}
