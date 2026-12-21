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
        let mut b = [0u8; 114];
        c.pack(&mut a).unwrap();
        {
            let p = prog::Registry::from_bytes_mut(&mut b).unwrap();
            p.account_version = c.account_version;
            p.bump = c.bump;
            p.wallet = c.wallet;
            p.root = Hash::new_from_array(c.root);
            p.lock_nonce = c.lock_nonce;
            p.lock = Hash::new_from_array(c.lock);
        }
        assert_eq!(a, b);
        let p = prog::Registry::from_bytes(&a).unwrap();
        assert_eq!(p.account_version, prog::ACCOUNT_VERSION);
        assert_eq!(p.lock.to_bytes(), c.lock);
    }
}

#[test]
fn program_decodes_what_the_client_encodes() {
    use compat::instruction::RegistryInstruction as C;
    let h = Hash::new_from_array;
    for s in 0..16u8 {
        let (r, u, n, l) = (bytes::<32>(s), bytes::<32>(s + 1), bytes::<16>(s + 2), bytes::<32>(s + 3));
        let create = C::Create { root: r, lock_nonce: n, lock: l }.pack();
        assert_eq!(wincode::deserialize::<prog::RegistryInstruction>(&create[..1]).unwrap(), prog::RegistryInstruction::Create);
        let d = prog::CreateData::from_bytes(&create[1..]).unwrap();
        assert_eq!((d.root, d.lock_nonce, d.lock), (h(r), n, h(l)));

        let update = C::Update { new_root: r, unlock: u, next_lock_nonce: n, next_lock: l }.pack();
        assert_eq!(wincode::deserialize::<prog::RegistryInstruction>(&update[..1]).unwrap(), prog::RegistryInstruction::Update);
        let d = prog::UpdateData::from_bytes(&update[1..]).unwrap();
        assert_eq!((d.new_root, d.unlock, d.next_lock_nonce, d.next_lock), (h(r), h(u), n, h(l)));

        let close = C::Close { unlock: u }.pack();
        assert_eq!(wincode::deserialize::<prog::RegistryInstruction>(&close[..1]).unwrap(), prog::RegistryInstruction::Close);
        assert_eq!(prog::CloseData::from_bytes(&close[1..]).unwrap().unlock, h(u));
    }
}
