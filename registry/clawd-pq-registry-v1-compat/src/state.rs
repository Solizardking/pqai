//! Vendored from the official `interface/src/state.rs` (Apache-2.0); see PROTOCOL.md.
//!
//! Registry account layout.
//!
//! One registry account per wallet, at PDA `[REGISTRY_SEED, wallet]`. The
//! account exists only while the wallet has a registered root: closing it
//! removes the registration and refunds the rent.
//!
//! ```text
//! off  size  field
//!   0     1  account_version  (= ACCOUNT_VERSION; 0 = uninitialized)
//!   1     1  bump
//!   2    32  wallet
//!  34    32  root
//!  66    16  lock_nonce
//!  82    32  lock
//! ```
//!
//! `lock_nonce` and `lock` are the [update lock](crate::lock).
//!
//! Every field is a byte or byte array, so there is no alignment padding.

use crate::{lock::LockNonce, merkle::Hash32};

/// Seed prefix for registry PDAs: `[REGISTRY_SEED, wallet_address]`.
pub const REGISTRY_SEED: &[u8] = b"registry";

/// The System Program's ID.
pub const SYSTEM_PROGRAM_ID: solana_pubkey::Pubkey = solana_pubkey::Pubkey::new_from_array([0; 32]);

/// The registry PDA of `wallet`, and its bump: `[REGISTRY_SEED, wallet]`
/// under `program_id`.
pub fn find_registry_address(
    program_id: &solana_pubkey::Pubkey,
    wallet: &solana_pubkey::Pubkey,
) -> (solana_pubkey::Pubkey, u8) {
    solana_pubkey::Pubkey::find_program_address(&[REGISTRY_SEED, wallet.as_ref()], program_id)
}

/// Rent-exempt minimum for [`ACCOUNT_LEN`] bytes under Agave's built-in
/// `Rent::default()` (`(128 + 114) × 6960 = 1,684,320`), which Mollusk and a
/// fresh test validator use. Not the live network value: PROTOCOL.md (since
/// upstream 456fd02, #52) says clients must read the deposit from the Rent
/// sysvar or `getMinimumBalanceForRentExemption`, never hard-code it.
pub const RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT: u64 = (128 + ACCOUNT_LEN as u64) * 6960;

/// Old name of [`RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT`].
#[deprecated(note = "the Agave default rent, not the network's: read the Rent sysvar")]
pub const RENT_EXEMPT_MINIMUM_DEFAULT: u64 = RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT;

/// The deposit PROTOCOL.md quotes for mainnet and devnet on 2026-12-11:
/// `(128 + 114) × 2,575 = 623,150` lamports. Informational only: the rate
/// can change, so read the Rent sysvar.
pub const DEPOSIT_MAINNET_2026_12_11: u64 = (128 + ACCOUNT_LEN as u64) * 2575;

/// The rent-exempt minimum for the registry account at `lamports_per_byte`
/// (the Rent sysvar's rate): `(128 + ACCOUNT_LEN) × lamports_per_byte`.
pub const fn deposit_at(lamports_per_byte: u64) -> u64 {
    (128 + ACCOUNT_LEN as u64) * lamports_per_byte
}

pub const ACCOUNT_VERSION: u8 = 1;
pub const ACCOUNT_LEN: usize = 114;

#[repr(C)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registry {
    pub account_version: u8,
    pub bump: u8,
    pub wallet: [u8; 32],
    pub root: Hash32,
    pub lock_nonce: LockNonce,
    pub lock: Hash32,
}

// Every field is a byte or byte array, so the in-memory layout is exactly
// the account layout.
const _: () = assert!(core::mem::size_of::<Registry>() == ACCOUNT_LEN);

/// Field offsets, as in the table above.
mod offset {
    use core::ops::Range;

    pub const ACCOUNT_VERSION: usize = 0;
    pub const BUMP: usize = 1;
    pub const WALLET: Range<usize> = 2..34;
    pub const ROOT: Range<usize> = 34..66;
    pub const LOCK_NONCE: Range<usize> = 66..82;
    pub const LOCK: Range<usize> = 82..super::ACCOUNT_LEN;
}

impl Registry {
    pub fn unpack(data: &[u8]) -> Option<Self> {
        let d: &[u8; ACCOUNT_LEN] = data.try_into().ok()?;
        Some(Self {
            account_version: d[offset::ACCOUNT_VERSION],
            bump: d[offset::BUMP],
            wallet: d[offset::WALLET].try_into().unwrap(),
            root: d[offset::ROOT].try_into().unwrap(),
            lock_nonce: d[offset::LOCK_NONCE].try_into().unwrap(),
            lock: d[offset::LOCK].try_into().unwrap(),
        })
    }

    /// Writes the account into `data`, which must be exactly
    /// [`ACCOUNT_LEN`] bytes.
    pub fn pack(&self, data: &mut [u8]) -> Option<()> {
        let d: &mut [u8; ACCOUNT_LEN] = data.try_into().ok()?;
        d[offset::ACCOUNT_VERSION] = self.account_version;
        d[offset::BUMP] = self.bump;
        d[offset::WALLET].copy_from_slice(&self.wallet);
        d[offset::ROOT].copy_from_slice(&self.root);
        d[offset::LOCK_NONCE].copy_from_slice(&self.lock_nonce);
        d[offset::LOCK].copy_from_slice(&self.lock);
        Some(())
    }

    /// Unpacks a registry that `Create` initialized: exactly
    /// [`ACCOUNT_LEN`] bytes at [`ACCOUNT_VERSION`].
    pub fn unpack_initialized(data: &[u8]) -> Option<Self> {
        Self::unpack(data).filter(|r| r.account_version == ACCOUNT_VERSION)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deposits() {
        assert_eq!(RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT, 1_684_320);
        assert_eq!(DEPOSIT_MAINNET_2026_12_11, 623_150);
        assert_eq!(deposit_at(2575), 623_150);
    }

    #[test]
    fn roundtrip() {
        let r = Registry {
            account_version: ACCOUNT_VERSION,
            bump: 254,
            wallet: [1; 32],
            root: [2; 32],
            lock_nonce: [3; 16],
            lock: [4; 32],
        };
        let mut buf = [0xffu8; ACCOUNT_LEN];
        r.pack(&mut buf).unwrap();
        assert_eq!(Registry::unpack(&buf), Some(r.clone()));
        assert_eq!(Registry::unpack_initialized(&buf), Some(r));
        // Each field at its documented offset.
        assert_eq!((buf[0], buf[1]), (ACCOUNT_VERSION, 254));
        assert_eq!(&buf[2..34], &[1; 32]);
        assert_eq!(&buf[34..66], &[2; 32]);
        assert_eq!(&buf[66..82], &[3; 16]);
        assert_eq!(&buf[82..114], &[4; 32]);
        assert_eq!(Registry::unpack(&buf[..ACCOUNT_LEN - 1]), None);
        buf[0] = 0;
        assert!(Registry::unpack(&buf).is_some());
        assert_eq!(Registry::unpack_initialized(&buf), None);
    }
}
