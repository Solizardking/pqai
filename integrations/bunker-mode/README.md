# bunker-mode: vault policy model (PQai research scaffold)

Original code written for PQai; not the upstream project of any similar name.
A small, testable **model** of rules relevant to PQ migration: policy modes
(PQ-only, hybrid *both required*, transition *either*), an attester-quorum check
with an injected verifier, a timelocked recovery state machine, and a hash-chain
receipt log.

Boundaries: it verifies no signatures itself. The quorum counts classical
attestations via a callback and does **not** verify PQ signatures; an on-chain
program trusting it inherits the attesters' trust. A receipt chain is
tamper-evident only if its head hash is stored elsewhere. Unaudited.

```sh
python3 -m unittest discover -s integrations/bunker-mode/tests -v
```
