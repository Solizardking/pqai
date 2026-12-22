# falcon-round3: Falcon-512 round-3 verifier

A small pure-Python **verifier** for Falcon as submitted to round 3 of NIST's process
(registry v1 scheme `0x0201`). It exists so this format can't be confused with the
FN-DSA draft format that [`molt`](../molt) checks (Clawd scheme `0x0001`).

- Accepts the first three official round-3 known answers, whose public keys and first
  signature match the pins in `vectors/solana-pq-key-registry-v1/fn_dsa_r3.json`.
- Rejects the draft vector, and `molt` rejects all three round-3 vectors.
- `vectors/falcon/profiles.json` assigns every Falcon entry in `vectors/` to one profile.
- No signing or key generation. Variable-time, unaudited, and not FIPS 206.

```sh
python3 -m unittest discover -s integrations/falcon-round3/tests -v
```
