use crate::scheme::SchemeId;

/// Errors of the v1 compatibility layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A known-answer test failed: the backend does not reproduce v1 keygen.
    KnownAnswer(String),
    /// The scheme backend failed.
    Backend(String),
    /// The key set is not canonical.
    InvalidKeySet(String),
    /// A key failed the self-check (length, or sign/verify).
    SelfCheckFailed { scheme: SchemeId, key_index: u16 },
    /// An imported key is inconsistent with the key set or the wallet.
    InconsistentImportedKey(String),
    /// A key file is malformed or does not match its root.
    InvalidKeyFile(String),
    /// A Clawd scheme ID has no v1 equivalent.
    NoV1Equivalent(u16),
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::KnownAnswer(m) => write!(f, "known-answer test failed: {m}"),
            Self::Backend(m) => write!(f, "signature backend: {m}"),
            Self::InvalidKeySet(m) => write!(f, "invalid key set: {m}"),
            Self::SelfCheckFailed { scheme, key_index } => {
                write!(f, "self-check failed for {} key {key_index}", scheme.name())
            }
            Self::InconsistentImportedKey(m) => write!(f, "imported key: {m}"),
            Self::InvalidKeyFile(m) => write!(f, "invalid key file: {m}"),
            Self::NoV1Equivalent(id) => {
                write!(f, "Clawd scheme 0x{id:04x} has no v1 scheme ID")
            }
        }
    }
}

impl std::error::Error for Error {}
