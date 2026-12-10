# Source-to-TLA+ bridge: loaded TSV byte cap

This checks one production decision, not the complete UI state machine. The
frozen dispatch runs from the saved panel's `export_loaded` button through
`WorkflowAction::ExportLoadedRows` to `App::copy_inventory_rows`, which calls
`export_loaded_tsv_bounded`. The workspace test for exporting no loaded rows
exercises the button action. The exporter calls `tsv_budget::exceeds` on the
two UTF-8 byte lengths before appending a complete row. The guard uses the
original saturating-add comparison, including accepting any sum at
`usize::MAX` cap. Verus and 64-bit Flux check the same guard body with no
precondition, trusting their standard-library `usize::saturating_add` specs.
Both must reject the inclusive comparison mutation; exact fill must be accepted.

The native fixture compiles the complete exporter with a small row adapter,
checks short and exact-fit UTF-8 output, and compares the pure guard with
eight reached decisions from the two TLC profiles. The runtime mutant must
disagree on exactly the accepted exact fills. TLC agreement is bounded
evidence, not proof of the UI, row acquisition, or OS clipboard delivery.
The cap applies to row appends; the exporter always returns the header even
if the supplied cap is smaller than the header.

## Diagnostics and signed handoff

`moon run :formal-tsv-byte-guard` diagnoses this slice; `moon run :verification-dag`
diagnoses both slices. Moon builds from the candidate checkout and cannot be
used as the source of approval evidence. The tasks require the independently
reviewed `VERIFICATION_POLICY_SHA256`, `TLA2TOOLS_JAR`, `VERUS_BIN`, and
`VERUS_RUSTUP_HOME` for the pinned tools. TSV also requires the Flux support
bundle (`FLUX_SYSROOT`, default `$HOME/.flux`), Rust `nightly-2025-11-25`
for Linux x86-64, and the pinned `fixpoint` and `z3` on `PATH`. The gate runs
the driver with that explicit Rust sysroot and checks both bundles before and
after the lanes; the Flux launcher is not part of the gate.

For signoff, build the locked gate from an independently reviewed source
snapshot outside the candidate checkout. Install it as a protected executable
and pin its digest, policy digest, tool environment, and signer roster in the
runner configuration, not in candidate-controlled settings. Use three distinct
Ed25519 public keys in an OpenSSH allowed-signers file, one per principal:
`runner`, `reviewer`, and `maintainer`. Do not expose signing keys to the
candidate or to verifier subprocesses. The runner attests only a successful
check's manifest from its own protected output directory, never an uploaded
manifest. `gate` below stands for the protected executable, not `cargo run`.

```sh
gate --root "$candidate" map
gate --root "$candidate" check --out "$packet"
ssh-keygen -Y sign -f "$runner_key" -n aws-inventory-verification-machine-v1 "$packet/evidence.json"
# Independent reviewer verifies the runner signature and checks the packet.
ssh-keygen -Y sign -f "$reviewer_key" -n aws-inventory-verification-review-v1 "$packet/review.json"
gate --root "$candidate" review "$packet" --authorities "$roster"
ssh-keygen -Y sign -f "$maintainer_key" -n aws-inventory-verification-signoff-v1 "$packet/approval.txt"
gate --root "$candidate" accept "$packet" --authorities "$roster" --out "$accepted"
```

The reviewer statement names `evidence_sha256`, `production_call_path`,
`invariant_and_negative_controls`, `trust_ledger`, and `findings` (an array of
`{lane, diagnostic}` objects). A nonempty findings array routes the work back
to the named lane; it does not produce an approval. Acceptance copies the
signed packet into runner-owned scratch, checks it there, and publishes that
snapshot in a new directory under a protected parent after rerunning all lanes.
The acceptance rerun is transient: its logs are discarded, and the accepted
snapshot retains the original runner-signed evidence, not a second signed run.
Approval is scoped to the two obligations; it is not repository CI or a release.
