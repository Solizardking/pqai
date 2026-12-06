# Verification spec: clawd-pq-key-registry-program

Plain-English properties for formal verification (Harmonic Aristotle). Each
names the Rust items a reader can audit. The Lean model in `formal/` states the
same properties (`docs/FORMAL-VERIFICATION.md`).

## Scope

* In scope: `src/processor.rs` (`process`, `load`, `error_code`) and the
  interface crate it calls: `RegistryInstruction::unpack` / `pack`
  (`instruction.rs`), `RegistryRecord::pack` / `unpack` (`state.rs`),
  `validate_scheme_list` (`commitment.rs`), `SchemeId` (`scheme.rs`).
* Target: `target_os = "solana"`, entrypoint `entrypoint::process_instruction`.
* Out of scope: the system program (CPI callee), the runtime's PDA derivation
  beyond Aristotle's model, `commitment.rs` Merkle/inclusion code (off-chain
  only, never called by the program), compute-unit limits, the deployed bytes.

## External contracts (assumptions)

1. `Rent::get()` and `Clock::get()` return the cluster sysvars; `Clock::slot`
   never decreases between transactions.
2. System-program `create_account`, `transfer`, `allocate`, `assign` behave as
   documented (they move lamports / set size / owner, or fail).
3. A PDA (`find_program_address`) is never the address of an Ed25519 signer.
4. Only the owning program can debit or write a program-owned account; any
   account may receive lamports from anyone.

## Properties

Accounts: `0` authority, `1` record, `2` system program (Register only).
"Record PDA of A" = `find_program_address(["pq-key-registry", A], program_id)`.

P1. **Signature required.** If account 0 is not a signer, `process` returns an
    error for every instruction (after successful `unpack`) and modifies no account.
P2. **PDA binding.** If account 1 is not the record PDA of account 0, `process`
    returns `Custom(12)` (`WrongRecordAddress`) and modifies no account.
P3. **Only the owner.** On success, the only record account written is the
    record PDA of the signing account 0, and the only lamport balances that
    change are those of accounts 0 and 1.
P4. **Register creates.** On successful `Register{commitment, schemes}`, account 1
    is owned by `program_id`, has exactly 120 bytes of data equal to
    `RegistryRecord{authority: account0, commitment, schemes,
    deposit_lamports: Rent.minimum_balance(120), registered_slot: slot,
    updated_slot: slot}.pack()`, and holds at least `Rent.minimum_balance(120)`
    lamports.
P5. **Register not repeatable.** If account 1 is owned by `program_id` or has
    non-empty data, `Register` returns `Custom(8)` (`AlreadyRegistered`) and
    modifies no account.
P6. **Register funding.** `Register` succeeds only if account 0 had at least
    `deposit` lamports (record PDA balance 0) or `deposit - balance` (pre-funded
    PDA); otherwise `Custom(13)` (`InsufficientDeposit`).
P7. **Replace preserves.** On successful `Replace`, account 1's record keeps
    `authority`, `deposit_lamports` and `registered_slot`, sets `commitment`
    and `schemes` from the instruction and `updated_slot` to the current slot;
    no lamports move. With assumption 1, `updated_slot` never decreases.
P8. **Remove deletes and refunds (full-balance close).** On successful `Remove`,
    account 1 ends with 0 lamports, 0 data bytes and owner = system program, and
    Remove transfers the record account's entire balance to the owner (account 0
    gains exactly account 1's prior balance), which is >= the stored
    `deposit_lamports`. The balance can exceed the deposit because anyone may
    send lamports to the record account; closing with the full balance is
    intended. Corollary: if that balance equalled the stored deposit, the
    refund equals the deposit exactly.
P9. **Owner check on stored records.** `Replace` / `Remove` on a record whose
    stored `authority` differs from account 0 returns `Custom(11)`
    (`AuthorityMismatch`); on an account not owned by `program_id`, `Custom(9)`
    (`NotRegistered`).
P10. **Record encoding.** For every `RegistryRecord` with a valid scheme list,
    `unpack(pack(r)) == Ok(r)`; for every 120-byte `b`, if `unpack(b) == Ok(r)`
    then `pack(r) == Ok(b)`. `unpack` rejects every input whose length is not 120.
P11. **Instruction encoding.** `RegistryInstruction::unpack(ix.pack()?) == Ok(ix)`;
    `unpack` rejects trailing bytes, unknown tags and invalid scheme lists.
P12. **No panics / UB.** `process` never panics and has no undefined
    behaviour for any instruction data and any account list.

The program stores commitments only. It does **not** verify post-quantum
signatures or that `commitment` is a Merkle root over valid keys; no property
claims it does.
