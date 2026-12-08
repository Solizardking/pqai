# Contribute to Solana PQai

Help make cryptographic migration proposals understandable, testable and reviewable.
You do not need to be a cryptographer to make a useful first contribution.

This collaboration builds on the solana-os-pq registry, host signature library
and Lean model, with local policy/verifier research and pinned source modules.
See [the integration guide](docs/integrations.md) for what each component enforces.

## Pick a starting point

| Your interest | A useful first contribution |
|---|---|
| Clear explanations | Improve a confusing paragraph or add a worked example. |
| Research and sources | Check a claim against a primary source, with a date and exact version. |
| Solana development | Reproduce a transaction-format constraint and document the runtime/version used. |
| Testing | Add a boundary case or a failing example to the wire-budget tool. |
| Cryptography | Review assumptions, parameter choices, signature semantics or state-management requirements. |
| AI-assisted work | Help produce reproducible checks and explain their limits; a human reviews the output. |

Read the [design](docs/design.md) and [roadmap](docs/roadmap.md), then open an issue
or choose an existing one. A small pull request is welcome without a prior issue
when the change is easy to assess. For a new primitive, wire format or recovery
rule, start a research proposal first.

## Run the starter tools

Python 3.10 or newer is sufficient. No external Python packages are required.
From the repository root:

```sh
python3 src/pqai_budget.py
python3 src/bitsol_vm.py demo
python3 -m unittest discover -s tests -v
```

The budget tool models **legacy transaction serialization** under its documented
inputs. A successful calculation does not establish runtime acceptance, verifier
cost, cryptographic security or support for another transaction format.

## Make a reviewable pull request

1. Fork the repository and create a branch for one focused change.
2. Explain the problem or question in ordinary language.
3. Include sources, a reproduction command or tests appropriate to the change.
4. State what your result establishes and what it leaves open.
5. Open the pull request using the template. Address review comments in the same branch.

For measurements, include the toolchain, dependency revisions, transaction format,
inputs, machine/runtime assumptions, commands and raw output. Do not present
estimated costs as measured results. Tests should catch a meaningful failure,
not merely repeat the implementation.

## Research standards

- Prefer primary specifications, papers, source code and reproducible experiments.
- Distinguish proposals, implementation claims, proofs and observed execution.
- Cite the exact revision for evolving drafts. Record unresolved source questions.
- Identify whether a scheme is post-quantum, classical or a combination, and spell
  out whether combined authorization requires both signatures or either one.
- Do not claim that a named researcher, project or standards body endorses this
  repository unless there is explicit, verifiable authorization.
- Disclose material AI assistance: what it produced and how a human checked it.
  Contributors remain responsible for sources, code and claims.
- Never include private keys, recovery seeds, credentials or real customer data.
  See [SECURITY.md](SECURITY.md) for sensitive findings.

Reviewers should challenge ideas with evidence and treat people respectfully.
Small corrections and well-supported disagreements are contributions.
