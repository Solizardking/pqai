//! The `no_std` part of the v1 interface the program needs: error codes,
//! update lock, account layout and instruction decoding.
//!
//! Adapted from the official `solana-pq-key-registry-interface` crate
//! (`interface/src/{error,lock,state,instruction,merkle,lib}.rs`,
//! solana-program/pq-key-registry, Apache-2.0). Only the parts the program
//! uses are kept; the logic and every constant are unchanged. Off-chain code
//! (instruction builders, PDA lookup, key sets, Merkle proofs) lives in
//! `clawd-pq-registry-v1-compat`, and `tests/interface_parity.rs` checks that
//! this module and that crate agree byte for byte.

use solana_sha256_hasher::hashv;

/// A SHA-256 output.
pub type Hash32 = [u8; 32];

/// The nonce an unlock is derived from.
pub type LockNonce = [u8; 16];

/// The all-zero root, which `Create` and `Update` refuse to store.
pub const ZERO_ROOT: Hash32 = [0u8; 32];

/// The all-zero lock, which `Create` and `Update` refuse to store.
pub const ZERO_LOCK: Hash32 = [0u8; 32];

/// Seed prefix for registry PDAs: `[REGISTRY_SEED, wallet_address]`.
pub const REGISTRY_SEED: &[u8] = b"registry";

pub const LOCK_TAG: &[u8] = b"solana-pq-key-registry/v1/lock";

/// The length prefix of a domain tag: `len(tag):u8 ‖ tag`.
pub const fn tag_len(tag: &[u8]) -> [u8; 1] {
    assert!(tag.len() <= u8::MAX as usize, "domain tag too long");
    [tag.len() as u8]
}

/// The lock that `unlock` opens: `SHA256(tag(LOCK_TAG) ‖ unlock)`.
pub fn lock_of(unlock: &Hash32) -> Hash32 {
    hashv(&[&tag_len(LOCK_TAG), LOCK_TAG, unlock]).to_bytes()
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

const _: () = assert!(core::mem::size_of::<Registry>() == ACCOUNT_LEN);

impl Registry {
    /// Unpacks exactly [`ACCOUNT_LEN`] bytes, at any version.
    pub fn unpack(data: &[u8]) -> Option<Self> {
        let d: &[u8; ACCOUNT_LEN] = data.try_into().ok()?;
        Some(Self {
            account_version: d[offset::ACCOUNT_VERSION],
            bump: d[offset::BUMP],
            wallet: d[offset::WALLET].try_into().ok()?,
            root: d[offset::ROOT].try_into().ok()?,
            lock_nonce: d[offset::LOCK_NONCE].try_into().ok()?,
            lock: d[offset::LOCK].try_into().ok()?,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryInstruction {
    /// `[0, root:[32], lock_nonce:[16], lock:[32]]`.
    /// Accounts: `[s] wallet`, `[w] registry`, `[] system_program`.
    Create {
        root: Hash32,
        lock_nonce: LockNonce,
        lock: Hash32,
    },
    /// `[1, new_root:[32], unlock:[32], next_lock_nonce:[16], next_lock:[32]]`.
    /// Accounts: `[s] wallet`, `[w] registry`.
    Update {
        new_root: Hash32,
        unlock: Hash32,
        next_lock_nonce: LockNonce,
        next_lock: Hash32,
    },
    /// `[2, unlock:[32]]`.
    /// Accounts: `[s] wallet`, `[w] registry`, `[w] destination`.
    Close { unlock: Hash32 },
}

/// Splits fixed-size fields off the front of instruction data.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    /// `Some(())` if every byte was consumed.
    fn finish(self) -> Option<()> {
        self.0.is_empty().then_some(())
    }
}

impl RegistryInstruction {
    /// Decodes instruction data; `None` for an unknown discriminator or a
    /// wrong length.
    pub fn unpack(data: &[u8]) -> Option<Self> {
        let (&t, rest) = data.split_first()?;
        let mut r = Reader(rest);
        let ix = match t {
            tag::CREATE => Self::Create {
                root: r.take()?,
                lock_nonce: r.take()?,
                lock: r.take()?,
            },
            tag::UPDATE => Self::Update {
                new_root: r.take()?,
                unlock: r.take()?,
                next_lock_nonce: r.take()?,
                next_lock: r.take()?,
            },
            tag::CLOSE => Self::Close { unlock: r.take()? },
            _ => return None,
        };
        r.finish()?;
        Some(ix)
    }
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

    #[test]
    fn account_roundtrip() {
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
        assert_eq!(Registry::unpack_initialized(&buf), Some(r));
        assert_eq!((buf[0], buf[1]), (ACCOUNT_VERSION, 254));
        assert_eq!(&buf[2..34], &[1; 32]);
        assert_eq!(&buf[34..66], &[2; 32]);
        assert_eq!(&buf[66..82], &[3; 16]);
        assert_eq!(&buf[82..114], &[4; 32]);
        assert_eq!(Registry::unpack(&buf[..ACCOUNT_LEN - 1]), None);
        assert!(Registry::pack(&Registry::unpack(&buf).unwrap(), &mut [0u8; 115]).is_none());
        buf[0] = 0;
        assert!(Registry::unpack(&buf).is_some());
        assert_eq!(Registry::unpack_initialized(&buf), None);
    }

    #[test]
    fn unpack_rejects_wrong_lengths_and_tags() {
        for (t, n) in [
            (tag::CREATE, len::CREATE),
            (tag::UPDATE, len::UPDATE),
            (tag::CLOSE, len::CLOSE),
        ] {
            let mut d = [0u8; 200];
            d[0] = t;
            assert!(RegistryInstruction::unpack(&d[..n]).is_some());
            assert!(RegistryInstruction::unpack(&d[..n - 1]).is_none());
            assert!(RegistryInstruction::unpack(&d[..n + 1]).is_none());
        }
        assert!(RegistryInstruction::unpack(&[3]).is_none());
        assert!(RegistryInstruction::unpack(&[]).is_none());
    }
}
