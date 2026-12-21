//! The program's `no_std` interface module against the compat client crate:
//! the same constants, the same lock hash, the same account layout, and the
//! program decodes exactly what the client encodes. Host-only; no SBF build
//! needed.

use {
    clawd_pq_registry_v1_compat as compat,
    clawd_pq_registry_v1_program::interface as prog,
    solana_hash::Hash,
    wincode::ZeroCopy,
};

fn h(b: [u8; 32]) -> Hash {
    Hash::new_from_array(b)
}

fn bytes<const N: usize>(seed: u8) -> [u8; N] {
    core::array::from_fn(|i| seed.wrapping_mul(31).wrapping_add(i as u8 * 7))
}

#[test]
fn constants_match() {
    assert_eq!(prog::REGISTRY_SEED, compat::state::REGISTRY_SEED);
    assert_eq!(prog::REGISTRY_SEED, b"registry");
    assert_eq!(prog::ACCOUNT_LEN, compat::state::ACCOUNT_LEN);
    assert_eq!(prog::ACCOUNT_LEN, 114);
    assert_eq!(prog::ACCOUNT_VERSION, compat::state::ACCOUNT_VERSION);
    assert_eq!(prog::LOCK_TAG, compat::lock::LOCK_TAG);
    assert_eq!(prog::ZERO_LOCK.to_bytes(), compat::lock::ZERO_LOCK);
    assert_eq!(prog::ZERO_ROOT.to_bytes(), compat::merkle::ZERO_ROOT);
    assert_eq!(
        (prog::tag::CREATE, prog::tag::UPDATE, prog::tag::CLOSE),
        (
            compat::instruction::tag::CREATE,
            compat::instruction::tag::UPDATE,
            compat::instruction::tag::CLOSE
        )
    );
    assert_eq!(
        (prog::len::CREATE, prog::len::UPDATE, prog::len::CLOSE),
        (
            compat::instruction::len::CREATE,
            compat::instruction::len::UPDATE,
            compat::instruction::len::CLOSE
        )
    );
    assert_eq!((prog::len::CREATE, prog::len::UPDATE, prog::len::CLOSE), (81, 113, 33));
}

#[test]
fn lock_matches() {
    for s in 0..64u8 {
        let unlock: [u8; 32] = bytes(s);
        assert_eq!(prog::lock_of(&unlock).to_bytes(), compat::lock::lock_of(&unlock));
    }
}

#[test]
fn account_layout_matches() {
    for s in 0..16u8 {
        let c = compat::state::Registry {
            account_version: compat::state::ACCOUNT_VERSION,
            bump: s,
            wallet: bytes(s),
            root: bytes(s + 1),
            lock_nonce: bytes(s + 2),
            lock: bytes(s + 3),
        };
        let mut a = [0u8; 114];
        c.pack(&mut a).unwrap();
        let p = prog::Registry {
            account_version: c.account_version,
            bump: c.bump,
            wallet: c.wallet,
            root: h(c.root),
            lock_nonce: c.lock_nonce,
            lock: h(c.lock),
        };
        let b = wincode::serialize(&p).unwrap();
        assert_eq!(&a[..], &b[..]);
        let mut a2 = a;
        assert_eq!(prog::Registry::from_bytes_mut(&mut a2).unwrap(), &p);
    }
}

/// The program's decoding path (discriminator via wincode, exact-length
/// fields via zero-copy) recovers exactly what the compat client encodes.
#[test]
fn program_decodes_what_the_client_encodes() {
    use compat::instruction::RegistryInstruction as C;
    use prog::RegistryInstruction as P;
    for s in 0..16u8 {
        let (r, u, n, l) = (bytes::<32>(s), bytes::<32>(s + 1), bytes::<16>(s + 2), bytes::<32>(s + 3));
        for c in [
            C::Create { root: r, lock_nonce: n, lock: l },
            C::Update { new_root: r, unlock: u, next_lock_nonce: n, next_lock: l },
            C::Close { unlock: u },
        ] {
            let data = c.pack();
            let (d, rest) = data.split_first().unwrap();
            let tag: P = wincode::deserialize(&[*d]).unwrap();
            match (&c, tag) {
                (C::Create { .. }, P::Create) => {
                    let x = prog::CreateData::from_bytes(prog::exact::<prog::CreateData>(rest).unwrap()).unwrap();
                    assert_eq!((x.root.to_bytes(), x.lock_nonce, x.lock.to_bytes()), (r, n, l));
                }
                (C::Update { .. }, P::Update) => {
                    let x = prog::UpdateData::from_bytes(prog::exact::<prog::UpdateData>(rest).unwrap()).unwrap();
                    assert_eq!(
                        (x.new_root.to_bytes(), x.unlock.to_bytes(), x.next_lock_nonce, x.next_lock.to_bytes()),
                        (r, u, n, l)
                    );
                }
                (C::Close { .. }, P::Close) => {
                    let x = prog::CloseData::from_bytes(prog::exact::<prog::CloseData>(rest).unwrap()).unwrap();
                    assert_eq!(x.unlock.to_bytes(), u);
                }
                (c, p) => panic!("{c:?} decoded as {p:?}"),
            }
            assert_eq!(C::unpack(&data), Some(c.clone()));
            // One byte more or less is not an instruction.
            let mut longer = data.clone();
            longer.push(0);
            assert!(prog::exact::<prog::CreateData>(&longer[1..]).is_none());
            assert!(prog::exact::<prog::UpdateData>(&longer[1..]).is_none());
            assert!(prog::exact::<prog::CloseData>(&longer[1..]).is_none());
            assert!(prog::exact::<prog::UpdateData>(&rest[..rest.len() - 1]).is_none());
        }
    }
}
