# Security reporting

Solana PQai is a research scaffold. The starter tool calculates wire budgets; it
is not an audited wallet, custody system or post-quantum verifier.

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
currently offers no bug bounty or guaranteed response time.
