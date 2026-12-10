# Fleet monitor join receipts

Rust source at `81e736a3376f11e06fa77967969cee9bdac4772c`:
`crates/fleet/src/service/monitor.rs:43–51` (the checker pins the exact
`join_all` function bytes). The daemon cleanup spec treats this join result
as opaque. Here, each model Step advances over one completed JoinSet receipt;
a successful task preserves the previous result, a returned error replaces
it, and a failed join is normalized to `Error::Task`. Finish is enabled only
once all modeled tasks have been consumed. The independent model oracle picks
the final nonzero event index or success. In the bounded native run, real
Tokio task handles settle one at a time, including an aborted task. The
unmodified function then drains the actual JoinSet; remaining task count is
checked in the receipt rather than inferred from the response code.

The input census is every ordered sequence of length zero through three over
success, Deadline, Draining, and cancelled join (85 receipts). TLC reachable
terminal receipts and the executable results must agree both directions.
Verus proves a finite projection against rightmost error selection and exact
consumption count; it does not verify Tokio or Rust's async runtime. The
early-return mutant is rejected by the drain invariant, native omitted
siblings/wrong failure receipt, and a Verus postcondition.

No scheduler or timing proof, OS task liveness, Abort-vs-Panic distinction,
database I/O or fleet-wide graceful shutdown claim. The native fixture uses
normalized local error types; there is no claim about opaque error payloads.

Run `moon run :formal-fleet-monitor-join` with native Rust 1.100.0, TLC 1.8.0
(`TLA2TOOLS_JAR`), pinned Verus 0.2026.12.06.d8ac11a (`VERUS_BIN`) and its
separate Rust 1.100.1 home (`VERUS_RUSTUP_HOME`).
