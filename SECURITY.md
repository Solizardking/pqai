# Security reporting

Solana PQai contains an experimental registry, host signature/verifier code and
policy models. Its combined wallet/authorization layer is open research. See
[the integration guide](docs/integrations.md) for the classical authority and
attester boundaries that remain in the referenced prototypes.

For ordinary documentation mistakes, arithmetic bugs and non-sensitive
reproductions, open a bug or reproduction issue. Include the relevant revision,
command, expected result and actual result.

For a sensitive vulnerability affecting a wallet, deployed integration, key
material or another project's code:

1. Check this repository's **Security** tab for **Report a vulnerability**. Use
   private vulnerability reporting if the owner has enabled it.
2. If that feature is unavailable, ask Solizardking for a private reporting
   channel. A public issue requesting private contact should omit exploit details,
   secrets and affected users' information.
3. For findings in an upstream project, follow that project's security policy.
   Do not assume this repository can coordinate its disclosure.

Never upload private keys, seed phrases, access tokens or unredacted customer
data. Use synthetic inputs and redact logs before sharing them. The repository
currently offers no bug bounty or guaranteed response time for vulnerability reports.

Separately, formal-verification and independent-replay bounties for the PQ key
registry and the bitSOL VM run on the Crust bounty board. See
[the open issues](https://github.com/Solizardking/Crust/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22+Bounty)
(#294 to #298) and [BOUNTIES.md](https://github.com/Solizardking/Crust/blob/main/BOUNTIES.md).
Those pay for proofs and reproductions, not for vulnerability reports, are
sponsor-paid with no escrow, and need a maintainer's activation before work
starts. Report vulnerabilities privately as described above, never in a bounty issue.
