//! Keypairs and verification for each enabled scheme.

// Partial feature sets leave some bindings and arms unused.
#![cfg_attr(
    not(all(feature = "falcon", feature = "slh-dsa", feature = "ml-dsa")),
    allow(
        unused_mut,
        unused_variables,
        unreachable_code,
        clippy::vec_init_then_push
    )
)]

use crate::{derive::derive_seed, PqError, PqSigner, SchemeId};

/// Schemes compiled into this build.
pub fn enabled_schemes() -> Vec<SchemeId> {
    let mut v = Vec::new();
    #[cfg(feature = "falcon")]
    v.push(SchemeId::FN_DSA_512);
    #[cfg(feature = "slh-dsa")]
    {
        v.push(SchemeId::SLH_DSA_SHA2_128S);
        v.push(SchemeId::SLH_DSA_SHAKE_128S);
    }
    #[cfg(feature = "ml-dsa")]
    v.push(SchemeId::ML_DSA_44);
    v
}

#[allow(dead_code)]
fn os_random<const N: usize>() -> Result<[u8; N], PqError> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|_| PqError::Randomness)?;
    Ok(b)
}

enum Inner {
    #[cfg(feature = "falcon")]
    Falcon(falcon::Keys),
    #[cfg(feature = "slh-dsa")]
    SlhSha2(Box<slh_dsa::SigningKey<slh_dsa::Sha2_128s>>),
    #[cfg(feature = "slh-dsa")]
    SlhShake(Box<slh_dsa::SigningKey<slh_dsa::Shake128s>>),
    #[cfg(feature = "ml-dsa")]
    MlDsa44(Box<ml_dsa::SigningKey<ml_dsa::MlDsa44>>),
    /// Uninhabited; keeps matches valid in a build with no scheme features.
    #[cfg(not(any(feature = "falcon", feature = "slh-dsa", feature = "ml-dsa")))]
    #[allow(dead_code)]
    NoSchemes(core::convert::Infallible),
}

/// A PQ keypair derived from an Ed25519 seed. Secret material is zeroized
/// on drop by the underlying crates.
pub struct PqKeypair {
    scheme: SchemeId,
    index: u32,
    inner: Inner,
}

impl core::fmt::Debug for PqKeypair {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PqKeypair")
            .field("scheme", &self.scheme.name())
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl PqKeypair {
    /// Derives the keypair for `scheme` at `index` from an Ed25519 seed.
    pub fn derive(ed25519_seed: &[u8; 32], scheme: SchemeId, index: u32) -> Result<Self, PqError> {
        #[allow(unused_variables)]
        let okm = derive_seed(ed25519_seed, scheme, index);
        let inner = match scheme {
            #[cfg(feature = "falcon")]
            SchemeId::FN_DSA_512 => {
                Inner::Falcon(falcon::Keys::from_seed(okm.0[..32].try_into().unwrap()))
            }
            #[cfg(feature = "slh-dsa")]
            SchemeId::SLH_DSA_SHA2_128S => {
                Inner::SlhSha2(Box::new(slh_dsa::SigningKey::slh_keygen_internal(
                    &okm.0[0..16],
                    &okm.0[16..32],
                    &okm.0[32..48],
                )))
            }
            #[cfg(feature = "slh-dsa")]
            SchemeId::SLH_DSA_SHAKE_128S => {
                Inner::SlhShake(Box::new(slh_dsa::SigningKey::slh_keygen_internal(
                    &okm.0[0..16],
                    &okm.0[16..32],
                    &okm.0[32..48],
                )))
            }
            #[cfg(feature = "ml-dsa")]
            SchemeId::ML_DSA_44 => {
                let mut xi = [0u8; 32];
                xi.copy_from_slice(&okm.0[..32]);
                let seed = ml_dsa::Seed::from(xi);
                zeroize::Zeroize::zeroize(&mut xi);
                Inner::MlDsa44(Box::new(ml_dsa::SigningKey::from_seed(&seed)))
            }
            other => return Err(PqError::UnsupportedScheme(other.0)),
        };
        Ok(Self {
            scheme,
            index,
            inner,
        })
    }

    /// Derivation index.
    pub fn index(&self) -> u32 {
        self.index
    }

    /// Deterministic signature (same key + message -> same bytes).
    ///
    /// * SLH-DSA: FIPS 205 deterministic variant (`opt_rand = pk_seed`).
    /// * ML-DSA: FIPS 204 deterministic variant (`rnd = 0^32`).
    /// * Falcon: Falcon signing is always randomized; here the RNG is a
    ///   SHAKE256 stream seeded from the signing key and message. Use this
    ///   only for reproducible test vectors.
    pub fn sign_deterministic(&self, message: &[u8]) -> Result<Vec<u8>, PqError> {
        match &self.inner {
            #[cfg(feature = "falcon")]
            Inner::Falcon(k) => k.sign(message, &[]),
            #[cfg(feature = "slh-dsa")]
            Inner::SlhSha2(sk) => sk
                .try_sign_with_context(message, &[], None)
                .map(|s| s.to_vec())
                .map_err(|_| PqError::SigningFailed),
            #[cfg(feature = "slh-dsa")]
            Inner::SlhShake(sk) => sk
                .try_sign_with_context(message, &[], None)
                .map(|s| s.to_vec())
                .map_err(|_| PqError::SigningFailed),
            #[cfg(feature = "ml-dsa")]
            Inner::MlDsa44(sk) => sk
                .expanded_key()
                .sign_deterministic(message, &[])
                .map(|s| s.encode().to_vec())
                .map_err(|_| PqError::SigningFailed),
            #[cfg(not(any(feature = "falcon", feature = "slh-dsa", feature = "ml-dsa")))]
            Inner::NoSchemes(never) => match *never {},
        }
    }
}

impl PqSigner for PqKeypair {
    fn scheme(&self) -> SchemeId {
        self.scheme
    }

    fn public_key(&self) -> Vec<u8> {
        match &self.inner {
            #[cfg(feature = "falcon")]
            Inner::Falcon(k) => k.vk.clone(),
            #[cfg(feature = "slh-dsa")]
            Inner::SlhSha2(sk) => AsRef::<slh_dsa::VerifyingKey<_>>::as_ref(sk.as_ref()).to_vec(),
            #[cfg(feature = "slh-dsa")]
            Inner::SlhShake(sk) => AsRef::<slh_dsa::VerifyingKey<_>>::as_ref(sk.as_ref()).to_vec(),
            #[cfg(feature = "ml-dsa")]
            Inner::MlDsa44(sk) => sk.expanded_key().verifying_key().encode().to_vec(),
            #[cfg(not(any(feature = "falcon", feature = "slh-dsa", feature = "ml-dsa")))]
            Inner::NoSchemes(never) => match *never {},
        }
    }

    /// Hedged signing where the scheme supports it through a public API:
    /// SLH-DSA mixes 16 fresh OS-random bytes (`opt_rand`), Falcon mixes 32
    /// fresh OS-random bytes into its RNG seed. ML-DSA uses the FIPS 204
    /// deterministic variant (the crate's hedged entry point needs a newer
    /// `rand_core` than this workspace pins).
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, PqError> {
        match &self.inner {
            #[cfg(feature = "falcon")]
            Inner::Falcon(k) => k.sign(message, &os_random::<32>()?),
            #[cfg(feature = "slh-dsa")]
            Inner::SlhSha2(sk) => sk
                .try_sign_with_context(message, &[], Some(&os_random::<16>()?))
                .map(|s| s.to_vec())
                .map_err(|_| PqError::SigningFailed),
            #[cfg(feature = "slh-dsa")]
            Inner::SlhShake(sk) => sk
                .try_sign_with_context(message, &[], Some(&os_random::<16>()?))
                .map(|s| s.to_vec())
                .map_err(|_| PqError::SigningFailed),
            #[cfg(feature = "ml-dsa")]
            Inner::MlDsa44(_) => self.sign_deterministic(message),
            #[cfg(not(any(feature = "falcon", feature = "slh-dsa", feature = "ml-dsa")))]
            Inner::NoSchemes(never) => match *never {},
        }
    }
}

/// Verifies `signature` over `message` (pure mode, empty context) under
/// `public_key` for `scheme`.
#[allow(unused_variables)]
pub fn verify(
    scheme: SchemeId,
    public_key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<(), PqError> {
    match scheme {
        #[cfg(feature = "falcon")]
        SchemeId::FN_DSA_512 => falcon::verify(public_key, message, signature),
        #[cfg(feature = "slh-dsa")]
        SchemeId::SLH_DSA_SHA2_128S => {
            slh_verify::<slh_dsa::Sha2_128s>(public_key, message, signature)
        }
        #[cfg(feature = "slh-dsa")]
        SchemeId::SLH_DSA_SHAKE_128S => {
            slh_verify::<slh_dsa::Shake128s>(public_key, message, signature)
        }
        #[cfg(feature = "ml-dsa")]
        SchemeId::ML_DSA_44 => {
            use ml_dsa::{EncodedSignature, EncodedVerifyingKey, MlDsa44, Signature, VerifyingKey};
            let enc_vk = EncodedVerifyingKey::<MlDsa44>::try_from(public_key)
                .map_err(|_| PqError::BadPublicKey)?;
            let vk = VerifyingKey::<MlDsa44>::decode(&enc_vk);
            let enc_sig = EncodedSignature::<MlDsa44>::try_from(signature)
                .map_err(|_| PqError::BadSignature)?;
            let sig = Signature::<MlDsa44>::decode(&enc_sig).ok_or(PqError::BadSignature)?;
            if vk.verify_with_context(message, &[], &sig) {
                Ok(())
            } else {
                Err(PqError::VerificationFailed)
            }
        }
        other => Err(PqError::UnsupportedScheme(other.0)),
    }
}

#[cfg(feature = "slh-dsa")]
fn slh_verify<P: slh_dsa::ParameterSet>(
    public_key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<(), PqError> {
    let vk = slh_dsa::VerifyingKey::<P>::try_from(public_key).map_err(|_| PqError::BadPublicKey)?;
    let sig = slh_dsa::Signature::<P>::try_from(signature).map_err(|_| PqError::BadSignature)?;
    vk.try_verify_with_context(message, &[], &sig)
        .map_err(|_| PqError::VerificationFailed)
}

#[cfg(feature = "falcon")]
mod falcon {
    //! Falcon-512 through `fn-dsa`, with a SHAKE256 stream as RNG.
    use {
        crate::PqError,
        fn_dsa::{
            sign_key_size, signature_size, vrfy_key_size, CryptoRng, KeyPairGenerator,
            KeyPairGenerator512, RngCore, RngError, SigningKey, SigningKeyStandard, VerifyingKey,
            VerifyingKeyStandard, DOMAIN_NONE, FN_DSA_LOGN_512, HASH_ID_RAW,
        },
        sha3::{
            digest::{ExtendableOutput, Update, XofReader},
            Shake256, Shake256Reader,
        },
        zeroize::Zeroizing,
    };

    const KEYGEN_TAG: &[u8] = b"clawd-pq-falcon512-keygen-v1";
    const SIGN_TAG: &[u8] = b"clawd-pq-falcon512-sign-v1";

    /// SHAKE256 output stream used as a CSPRNG.
    pub(super) struct ShakeRng(Shake256Reader);

    impl ShakeRng {
        fn new(parts: &[&[u8]]) -> Self {
            let mut h = Shake256::default();
            for p in parts {
                h.update(&(p.len() as u64).to_le_bytes());
                h.update(p);
            }
            Self(h.finalize_xof())
        }
    }

    impl RngCore for ShakeRng {
        fn next_u32(&mut self) -> u32 {
            let mut b = [0u8; 4];
            self.0.read(&mut b);
            u32::from_le_bytes(b)
        }
        fn next_u64(&mut self) -> u64 {
            let mut b = [0u8; 8];
            self.0.read(&mut b);
            u64::from_le_bytes(b)
        }
        fn fill_bytes(&mut self, dest: &mut [u8]) {
            self.0.read(dest);
        }
        fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), RngError> {
            self.0.read(dest);
            Ok(())
        }
    }

    impl CryptoRng for ShakeRng {}

    pub(super) struct Keys {
        sk: Zeroizing<Vec<u8>>,
        pub(super) vk: Vec<u8>,
    }

    impl Keys {
        pub(super) fn from_seed(seed: &[u8; 32]) -> Self {
            let mut rng = ShakeRng::new(&[KEYGEN_TAG, seed]);
            let mut sk = Zeroizing::new(vec![0u8; sign_key_size(FN_DSA_LOGN_512)]);
            let mut vk = vec![0u8; vrfy_key_size(FN_DSA_LOGN_512)];
            KeyPairGenerator512::default().keygen(FN_DSA_LOGN_512, &mut rng, &mut sk, &mut vk);
            Self { sk, vk }
        }

        /// Signs with an RNG seeded from (sk, message, extra). `extra` empty
        /// gives deterministic output; fresh random bytes give hedged output.
        pub(super) fn sign(&self, message: &[u8], extra: &[u8]) -> Result<Vec<u8>, PqError> {
            let mut sk = SigningKeyStandard::decode(&self.sk).ok_or(PqError::SigningFailed)?;
            let mut rng = ShakeRng::new(&[SIGN_TAG, &self.sk, message, extra]);
            let mut sig = vec![0u8; signature_size(FN_DSA_LOGN_512)];
            sk.sign(&mut rng, &DOMAIN_NONE, &HASH_ID_RAW, message, &mut sig);
            Ok(sig)
        }
    }

    pub(super) fn verify(
        public_key: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> Result<(), PqError> {
        if public_key.len() != vrfy_key_size(FN_DSA_LOGN_512) {
            return Err(PqError::BadPublicKey);
        }
        if signature.len() != signature_size(FN_DSA_LOGN_512) {
            return Err(PqError::BadSignature);
        }
        let vk = VerifyingKeyStandard::decode(public_key).ok_or(PqError::BadPublicKey)?;
        if vk.verify(signature, &DOMAIN_NONE, &HASH_ID_RAW, message) {
            Ok(())
        } else {
            Err(PqError::VerificationFailed)
        }
    }
}
