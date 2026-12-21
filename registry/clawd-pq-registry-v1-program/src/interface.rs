//! The `no_std` part of the v1 interface the program needs: error codes,
//! update lock, account layout and instruction decoding.
//!
//! Adapted from the official `solana-pq-key-registry-interface` crate
//! (`interface/src/{error,lock,state,instruction,merkle,lib}.rs`,
//! solana-program/pq-key-registry, Apache-2.0). Only the parts the program
//! uses are kept; the logic and every constant are unchanged. As upstream,
//! the account and the instruction payloads are zero-copy `wincode` types
//! over `solana_hash::Hash`. Off-chain code (instruction builders, PDA
//! lookup, key sets, Merkle proofs) lives in `clawd-pq-registry-v1-compat`,
//! and `tests/interface_parity.rs` checks that this module and that crate
//! agree byte for byte.

use {
    solana_hash::Hash,
    solana_sha256_hasher::hashv,
    wincode::{SchemaRead, SchemaWrite},
};

/// The nonce an unlock is derived from.
pub type LockNonce = [u8; 16];

/// The all-zero root, which `Create` and `Update` refuse to store.
pub const ZERO_ROOT: Hash = Hash::new_from_array([0u8; 32]);

/// The all-zero lock, which `Create` and `Update` refuse to store.
pub const ZERO_LOCK: Hash = Hash::new_from_array([0u8; 32]);

/// Seed prefix for registry PDAs: `[REGISTRY_SEED, wallet_address]`.
pub const REGISTRY_SEED: &[u8] = b"registry";

pub const LOCK_TAG: &[u8] = b"solana-pq-key-registry/v1/lock";

/// The length prefix of a domain tag: `len(tag):u8 ‖ tag`.
pub const fn tag_len(tag: &[u8]) -> [u8; 1] {
    assert!(tag.len() <= u8::MAX as usize, "domain tag too long");
    [tag.len() as u8]
}

/// The lock that `unlock` opens: `SHA256(tag(LOCK_TAG) ‖ unlock)`.
///
/// Takes a raw byte array to allow for proper zeroizing from clients.
pub fn lock_of(unlock: &[u8; 32]) -> Hash {
    hashv(&[&tag_len(LOCK_TAG), LOCK_TAG, unlock])
}

/// Program error codes, surfaced as `ProgramError::Custom(code)`. Codes 0-9
/// exactly as PROTOCOL.md "Errors".
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistryError {
    /// The registry account does not match `[REGISTRY_SEED, wallet]`.
    InvalidRegistryAddress = 0,
    /// The registry account is already initialized.
    AlreadyInitialized = 1,
    /// The registry account is not initialized.
    Uninitialized = 2,
    /// The root is the zero root.
    ZeroRoot = 3,
    /// The signing wallet is not the one the registry belongs to.
    WalletMismatch = 4,
    /// `Close` was asked to send the lamports to the registry itself.
    InvalidDestination = 5,
    /// The unlock does not hash to the registry's stored lock.
    WrongUnlock = 6,
    /// The lock to store is the zero lock.
    ZeroLock = 7,
    /// `Update` would store the lock it opens, whose unlock it reveals.
    LockReused = 8,
    /// The instruction was invoked through CPI, not as an instruction of the
    /// transaction itself.
    NotTopLevel = 9,
}

impl RegistryError {
    pub const ALL: [RegistryError; 10] = [
        RegistryError::InvalidRegistryAddress,
        RegistryError::AlreadyInitialized,
        RegistryError::Uninitialized,
        RegistryError::ZeroRoot,
        RegistryError::WalletMismatch,
        RegistryError::InvalidDestination,
        RegistryError::WrongUnlock,
        RegistryError::ZeroLock,
        RegistryError::LockReused,
        RegistryError::NotTopLevel,
    ];

    /// The error for a `ProgramError::Custom` code, if it is one of ours.
    pub fn from_u32(code: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|e| *e as u32 == code)
    }
}

impl From<RegistryError> for u32 {
    fn from(e: RegistryError) -> Self {
        e as u32
    }
}

pub const ACCOUNT_VERSION: u8 = 1;
pub const ACCOUNT_LEN: usize = 114;

/// Byte ranges of the account fields.
pub mod offset {
    use core::ops::Range;
    pub const ACCOUNT_VERSION: usize = 0;
    pub const BUMP: usize = 1;
    pub const WALLET: Range<usize> = 2..34;
    pub const ROOT: Range<usize> = 34..66;
    pub const LOCK_NONCE: Range<usize> = 66..82;
    pub const LOCK: Range<usize> = 82..114;
}

/// The 114-byte registry account:
///
/// ```text
/// off  size  field
///   0     1  account_version  (= ACCOUNT_VERSION; 0 = uninitialized)
///   1     1  bump
///   2    32  wallet
///  34    32  root
///  66    16  lock_nonce
///  82    32  lock
/// ```
///
/// Every field is a byte or byte array (`Hash` is a transparent `[u8; 32]`),
/// so the in-memory layout is exactly the account layout.
#[repr(C)]
#[derive(Clone, Debug, PartialEq, Eq, SchemaWrite, SchemaRead)]
#[wincode(assert_zero_copy)]
pub struct Registry {
    pub account_version: u8,
    pub bump: u8,
    pub wallet: [u8; 32],
    pub root: Hash,
    pub lock_nonce: LockNonce,
    pub lock: Hash,
}

const _: () = assert!(core::mem::size_of::<Registry>() == ACCOUNT_LEN);

/// Instruction discriminators.
pub mod tag {
    pub const CREATE: u8 = 0;
    pub const UPDATE: u8 = 1;
    pub const CLOSE: u8 = 2;
}

/// Encoded instruction lengths, discriminator included.
pub mod len {
    pub const CREATE: usize = 1 + 32 + 16 + 32;
    pub const UPDATE: usize = 1 + 32 + 32 + 16 + 32;
    pub const CLOSE: usize = 1 + 32;
}

/// The one-byte discriminator. The fixed-layout payload that follows is
/// [`CreateData`], [`UpdateData`] or [`CloseData`].
#[repr(u8)]
#[derive(Clone, Debug, PartialEq, Eq, SchemaWrite, SchemaRead)]
#[wincode(tag_encoding = "u8")]
pub enum RegistryInstruction {
    /// `[0, root:[32], lock_nonce:[16], lock:[32]]`.
    /// Accounts: `[s] wallet`, `[w] registry`, `[] system_program`.
    Create,
    /// `[1, new_root:[32], unlock:[32], next_lock_nonce:[16], next_lock:[32]]`.
    /// Accounts: `[s] wallet`, `[w] registry`.
    Update,
    /// `[2, unlock:[32]]`.
    /// Accounts: `[s] wallet`, `[w] registry`, `[w] destination`.
    Close,
}

#[repr(C)]
#[derive(SchemaWrite, SchemaRead)]
#[wincode(assert_zero_copy)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct CreateData {
    pub root: Hash,
    pub lock_nonce: LockNonce,
    pub lock: Hash,
}

#[repr(C)]
#[derive(SchemaWrite, SchemaRead)]
#[wincode(assert_zero_copy)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct UpdateData {
    pub new_root: Hash,
    pub unlock: Hash,
    pub next_lock_nonce: LockNonce,
    pub next_lock: Hash,
}

#[repr(C)]
#[derive(SchemaWrite, SchemaRead)]
#[wincode(assert_zero_copy)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct CloseData {
    pub unlock: Hash,
}

#[cfg(test)]
mod tests {
    use {super::*, wincode::ZeroCopy};

    #[test]
    fn error_codes_are_0_to_9() {
        for (i, e) in RegistryError::ALL.into_iter().enumerate() {
            assert_eq!(e as u32, i as u32);
            assert_eq!(RegistryError::from_u32(e as u32), Some(e));
        }
        assert_eq!(RegistryError::from_u32(10), None);
    }

    /// The official interface's lock vector (computed with Python's hashlib).
    #[test]
    fn lock_vector() {
        let mut unlock = [0u8; 32];
        hex::decode_to_slice(
            "619cbffa15038e72694654973437a7a7c70a428bcf0da992e1b81b8db4c5563b",
            &mut unlock,
        )
        .unwrap();
        assert_eq!(
            hex::encode(lock_of(&unlock)),
            "9a08104f66c8bfdc4b2ef92710cdcaa9ceaeb68ecaf6e0bdb402f21cf4df69ae"
        );
    }

    #[test]
    fn account_layout() {
        let mut buf = [0xffu8; ACCOUNT_LEN];
        {
            let r = Registry::from_bytes_mut(&mut buf).unwrap();
            r.account_version = ACCOUNT_VERSION;
            r.bump = 254;
            r.wallet = [1; 32];
            r.root = Hash::new_from_array([2; 32]);
            r.lock_nonce = [3; 16];
            r.lock = Hash::new_from_array([4; 32]);
        }
        assert_eq!((buf[offset::ACCOUNT_VERSION], buf[offset::BUMP]), (ACCOUNT_VERSION, 254));
        assert_eq!(&buf[offset::WALLET], &[1; 32]);
        assert_eq!(&buf[offset::ROOT], &[2; 32]);
        assert_eq!(&buf[offset::LOCK_NONCE], &[3; 16]);
        assert_eq!(&buf[offset::LOCK], &[4; 32]);
        assert!(Registry::from_bytes(&buf[..ACCOUNT_LEN - 1]).is_err());
    }

    #[test]
    fn payload_sizes_and_tags() {
        // `from_bytes` reads a prefix; the program checks the exact length.
        assert_eq!(core::mem::size_of::<CreateData>(), len::CREATE - 1);
        assert_eq!(core::mem::size_of::<UpdateData>(), len::UPDATE - 1);
        assert_eq!(core::mem::size_of::<CloseData>(), len::CLOSE - 1);
        let d = [0u8; 200];
        assert!(CreateData::from_bytes(&d[..len::CREATE - 2]).is_err());
        assert!(UpdateData::from_bytes(&d[..len::UPDATE - 2]).is_err());
        assert!(CloseData::from_bytes(&d[..len::CLOSE - 2]).is_err());
        for (t, want) in [
            (tag::CREATE, RegistryInstruction::Create),
            (tag::UPDATE, RegistryInstruction::Update),
            (tag::CLOSE, RegistryInstruction::Close),
        ] {
            assert_eq!(wincode::deserialize::<RegistryInstruction>(&[t]).unwrap(), want);
        }
        assert!(wincode::deserialize::<RegistryInstruction>(&[3]).is_err());
        assert!(wincode::deserialize::<RegistryInstruction>(&[]).is_err());
    }
}
