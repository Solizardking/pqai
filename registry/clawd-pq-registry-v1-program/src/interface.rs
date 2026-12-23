//! The `no_std` part of the v1 interface the program needs: error codes,
//! update lock, account layout and instruction decoding.
//!
//! Adapted from the official `solana-pq-key-registry-interface` crate
//! (`interface/src/{error,lock,state,instruction,merkle,lib}.rs` at a1fb25a,
//! solana-program/pq-key-registry, Apache-2.0). Only the parts the program
//! uses are kept; the logic and every constant are unchanged. As upstream,
//! hashes are `solana_hash::Hash` and the account and instruction fields are
//! wincode zero-copy structs; the `tag`/`len`/`offset` tables are kept here
//! for the tests. Off-chain code
//! (instruction builders, PDA lookup, key sets, Merkle proofs) lives in
//! `clawd-pq-registry-v1-compat`, and `tests/interface_parity.rs` checks that
//! this module and that crate agree byte for byte.

use {solana_hash::Hash, solana_sha256_hasher::hashv};
use wincode::{SchemaRead, SchemaWrite};

/// A SHA-256 output: `solana_hash::Hash`, a transparent `[u8; 32]`, as
/// upstream since ef69988 (#59). Kept as an alias for this crate's tests.
pub type Hash32 = Hash;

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

/// The lock that `unlock` opens: `SHA256(tag(LOCK_TAG) ‖ unlock)`. Takes raw
/// bytes, as upstream, so clients can keep unlocks in zeroizing buffers.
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

/// Byte ranges of the account fields (documentation and tests; the program
/// reads the account zero-copy through [`Registry`]).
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
/// Read and written zero-copy with wincode, as upstream since 23c9451 (#61).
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

// Every field is a byte or byte array (`Hash` is a transparent `[u8; 32]`),
// so the in-memory layout is exactly the account layout.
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

/// The instruction discriminator: a `u8` tag, as upstream since 23c9451
/// (#61). The fields follow it as [`CreateData`], [`UpdateData`] or
/// [`CloseData`].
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
#[derive(Clone, Debug, PartialEq, Eq, SchemaWrite, SchemaRead)]
#[wincode(assert_zero_copy)]
pub struct CreateData {
    pub root: Hash,
    pub lock_nonce: LockNonce,
    pub lock: Hash,
}

#[repr(C)]
#[derive(Clone, Debug, PartialEq, Eq, SchemaWrite, SchemaRead)]
#[wincode(assert_zero_copy)]
pub struct UpdateData {
    pub new_root: Hash,
    pub unlock: Hash,
    pub next_lock_nonce: LockNonce,
    pub next_lock: Hash,
}

#[repr(C)]
#[derive(Clone, Debug, PartialEq, Eq, SchemaWrite, SchemaRead)]
#[wincode(assert_zero_copy)]
pub struct CloseData {
    pub unlock: Hash,
}

const _: () = assert!(1 + core::mem::size_of::<CreateData>() == len::CREATE);
const _: () = assert!(1 + core::mem::size_of::<UpdateData>() == len::UPDATE);
const _: () = assert!(1 + core::mem::size_of::<CloseData>() == len::CLOSE);

/// Clawd adaptation: the fields after the discriminator, refused unless they
/// are exactly `size_of::<T>()` bytes. Upstream (23c9451) reads them with
/// `wincode::ZeroCopy::from_bytes`, which only checks there are enough
/// bytes and ignores any that follow; PROTOCOL.md says data of the wrong
/// length is `InvalidInstructionData`, which this keeps.
pub fn exact<T>(rest: &[u8]) -> Option<&[u8]> {
    (rest.len() == core::mem::size_of::<T>()).then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn h(b: u8) -> Hash {
        Hash::new_from_array([b; 32])
    }

    #[test]
    fn account_layout() {
        use wincode::ZeroCopy;
        let r = Registry {
            account_version: ACCOUNT_VERSION,
            bump: 254,
            wallet: [1; 32],
            root: h(2),
            lock_nonce: [3; 16],
            lock: h(4),
        };
        let buf = wincode::serialize(&r).unwrap();
        assert_eq!(buf.len(), ACCOUNT_LEN);
        assert_eq!((buf[0], buf[1]), (ACCOUNT_VERSION, 254));
        assert_eq!(&buf[offset::WALLET], &[1; 32]);
        assert_eq!(&buf[offset::ROOT], &[2; 32]);
        assert_eq!(&buf[offset::LOCK_NONCE], &[3; 16]);
        assert_eq!(&buf[offset::LOCK], &[4; 32]);
        let mut buf2 = buf.clone();
        assert_eq!(Registry::from_bytes_mut(&mut buf2).unwrap(), &r);
        assert!(Registry::from_bytes(&buf[..ACCOUNT_LEN - 1]).is_err());
    }

    #[test]
    fn instruction_layout_and_lengths() {
        use wincode::ZeroCopy;
        for (i, ix) in [
            RegistryInstruction::Create,
            RegistryInstruction::Update,
            RegistryInstruction::Close,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(wincode::serialize(&ix).unwrap(), [i as u8]);
            assert_eq!(wincode::deserialize::<RegistryInstruction>(&[i as u8]).unwrap(), ix);
        }
        assert!(wincode::deserialize::<RegistryInstruction>(&[3]).is_err());
        let c = CreateData { root: h(9), lock_nonce: [1; 16], lock: h(2) };
        let d = wincode::serialize(&c).unwrap();
        assert_eq!((d.len(), d[0], d[32], d[48]), (len::CREATE - 1, 9, 1, 2));
        assert_eq!(CreateData::from_bytes(&d).unwrap(), &c);
        let u = UpdateData { new_root: h(8), unlock: h(3), next_lock_nonce: [4; 16], next_lock: h(5) };
        let d = wincode::serialize(&u).unwrap();
        assert_eq!((d.len(), d[0], d[32], d[64], d[80]), (len::UPDATE - 1, 8, 3, 4, 5));
        assert_eq!(UpdateData::from_bytes(&d).unwrap(), &u);
        let cl = CloseData { unlock: h(6) };
        assert_eq!(wincode::serialize(&cl).unwrap(), [6; 32]);
        // Exact lengths only.
        assert!(exact::<CreateData>(&[0; 80]).is_some());
        assert!(exact::<CreateData>(&[0; 79]).is_none());
        assert!(exact::<CreateData>(&[0; 81]).is_none());
        assert!(exact::<CloseData>(&[0; 33]).is_none());
    }
}
