# Sweep per-page cancellation receipts

At AWS Inventory main `81e736a3376f11e06fa77967969cee9bdac4772c`,
`crates/sweep/src/execution/page/settlement.rs:20–23,70–75` attempts exactly
one release when it receives an API cancellation. A successful release
preserves cancellation. A stale lease also preserves cancellation, without
an acknowledgement that this caller requeued the lease. Any other store
error is returned unchanged instead of the original cancellation.

The existing `SweepPage.ReleaseStage` assumes a successful release, and
`SweepReleaseReceipt` concerns draining batches, not this caller. This
companion model checks the selected arm only. The checker hashes and
extracts the original arm and helper and runs them in a Rust fixture with a
scripted store that replies immediately. The receipt is (store reply, caller
outcome, positive release acknowledgement). The TLA+ name `requeued`
means a positive acknowledgement, not an inspection of durable queue state.
The fixture independently verifies one release invocation. TLC explores all
four distinct replies (success, stale, two distinct hard errors), and the
compiled Verus adapter must produce identical receipts. The native control
drops `?` to demonstrate hard-error loss; TLC and Verus also reject a
model/adapter that treats stale as a successful release acknowledgement.

No claim about real queue contents, transaction outcomes after a failing
reply, timer/cancellation races, or other settlement branches. Native
inputs use fixtures, not database or AWS I/O. Verus proves the bounded
adapter, and does not directly verify asynchronous production Rust.
No production source or existing model changes required.

From repo root after adding this directory as
`specs/verus/sweep_page_cancel_receipts`, use the pinned official TLC jar,
Verus executable, its isolated 1.100.1 Rustup home, and native Rust 1.100:

```sh
TLA2TOOLS_JAR=/abs/tla.jar VERUS_BIN=/abs/verus \
VERUS_RUSTUP_HOME=/abs/verus-rustup \
python3 specs/verus/sweep_page_cancel_receipts/check.py
```
