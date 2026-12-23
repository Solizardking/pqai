# boundary: Bunker Mode and Clawd Wallet

The only door from Crust or PQai to Bunker Mode and Clawd Wallet. **Neither is connected
yet**; this fixes the rules first.

| It can | It can't |
|---|---|
| Read devnet, or a named local test chain, with nine read-only calls | Send, simulate, fund or deploy |
| Show a person one plain-text request and record their answer | Sign anything or hold a secret key |
| Accept a signature from a test key that a person listed | Accept any other key (none are listed by default) |
| Check the cluster before every read | Work on mainnet or testnet |

Each request is signed in the person's own wallet as a Solana off-chain message, so the
signature can't be reused as a transaction. It names the target, action, payload hash,
key, cluster and expiry slot, and it can be answered once. The answer still says
`authorization: false`: it records agreement, and nothing acts on it.

```sh
solana sign-offchain-message "<the request text>" --keypair <your test key>
python3 -m unittest discover -s integrations/boundary/tests -v
```

Limits: whoever writes the calling code can bypass a Python module, so this is a
contract for honest callers, not a sandbox. The cluster check trusts the RPC it reads.
Open requests live in memory and are lost on restart. Unaudited.
