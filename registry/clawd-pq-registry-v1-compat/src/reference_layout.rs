//! Read-only compatibility metadata gate. It never parses key/root fields, builds
//! instructions, authorizes writes, or treats length alone as trust.
//! Reference: solana-program/pq-key-registry c9fedb9979a0d928b78c2cc9db03fadb90734958
//! (interface/src/state.rs). The historical a1fb25a format has the same version
//! byte but a different length. Do not mix it with the Clawd-native registry.

pub const HISTORICAL_PIN: &str = "a1fb25a";
pub const REVIEWED_UPSTREAM_PIN: &str = "c9fedb9979a0d928b78c2cc9db03fadb90734958";
pub const HISTORICAL_LEN: usize = 114;
pub const REVIEWED_UPSTREAM_LEN: usize = 74;
pub const ACCOUNT_VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceLayout {
    Historical,
    ReviewedUpstream,
}

/// Classifies metadata only after the caller explicitly selects a known
/// reference. An unknown pin, wrong version or wrong length is unsupported.
/// This is not authentication, a record decoder, or proof of compatibility.
pub fn classify_metadata(pin: &str, version: u8, length: usize) -> Option<ReferenceLayout> {
    if version != ACCOUNT_VERSION { return None; }
    match (pin, length) {
        (HISTORICAL_PIN, HISTORICAL_LEN) => Some(ReferenceLayout::Historical),
        (REVIEWED_UPSTREAM_PIN, REVIEWED_UPSTREAM_LEN) => Some(ReferenceLayout::ReviewedUpstream),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_metadata() {
        assert_eq!(classify_metadata(HISTORICAL_PIN, 1, 114), Some(ReferenceLayout::Historical));
        assert_eq!(classify_metadata(REVIEWED_UPSTREAM_PIN, 1, 74), Some(ReferenceLayout::ReviewedUpstream));
    }
    #[test]
    fn distinguish_formats() {
        assert_eq!(classify_metadata(HISTORICAL_PIN, 1, 74), None);
        assert_eq!(classify_metadata(REVIEWED_UPSTREAM_PIN, 1, 114), None);
        assert_eq!(classify_metadata(REVIEWED_UPSTREAM_PIN, 1, 82), None);
    }
    #[test]
    fn unsupported_metadata() {
        for version in [0, 2, 255] {
            assert_eq!(classify_metadata(REVIEWED_UPSTREAM_PIN, version, 74), None);
        }
        assert_eq!(classify_metadata("unknown", 1, 74), None);
        assert_eq!(classify_metadata(REVIEWED_UPSTREAM_PIN, 1, 120), None);
    }
}
