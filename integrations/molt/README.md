# molt: FN-DSA-512 verifier (PQai research scaffold)

An original, from-source Falcon-512 / FN-DSA-512 **verifier** in pure Python,
written for PQai by reading `fn-dsa` 0.4.0 (`fn-dsa-comm`, `fn-dsa-vrfy`). It is
not the upstream project of any similar name and shares no code with one.

- Verification only. No signing, no key generation.
- Cross-checked: accepts the `fn-dsa-512` entry in `vectors/pq-signatures-v1.json`
  and reproduces intermediate values (`mu`, hashed point, `s1`) printed by
  the Rust crate. Rejects tampered message, key, nonce, body, padding, context.
- Profile is the fn-dsa 0.4.0 **draft** encoding (LSB-first packing, NTT-domain
  key values, `mu` pre-hash). It is not claimed to equal the Falcon submission
  or the final FIPS 206.
- Variable-time, slow, unaudited. No production, on-chain or security claim.
  A host verifier is not an on-chain verifier.

```sh
python3 -m unittest discover -s integrations/molt/tests -v
```
