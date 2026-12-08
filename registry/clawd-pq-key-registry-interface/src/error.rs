//! Errors.

/// Errors returned by encoding, decoding and the reference processor.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RegistryError {
    #[error("no keys supplied")]
    NoKeys,
    #[error("more than {max} keys", max = crate::MAX_KEYS)]
    TooManyKeys,
    #[error("duplicate scheme id {0:#06x}")]
    DuplicateScheme(u16),
    #[error("scheme ids must be strictly ascending")]
    SchemesNotSorted,
    #[error("unknown or reserved scheme id {0:#06x}")]
    UnknownScheme(u16),
    #[error("public key length {got} does not match scheme (expected {expected})")]
    BadKeyLength { expected: usize, got: usize },
    #[error("invalid instruction data")]
    InvalidInstructionData,
    #[error("invalid account data")]
    InvalidAccountData,
    #[error("record already exists")]
    AlreadyRegistered,
    #[error("record does not exist")]
    NotRegistered,
    #[error("missing required signature from the authority")]
    MissingAuthoritySignature,
    #[error("record authority does not match signer")]
    AuthorityMismatch,
    #[error("record address does not match the authority's PDA")]
    WrongRecordAddress,
    #[error("insufficient lamports for the deposit")]
    InsufficientDeposit,
}
