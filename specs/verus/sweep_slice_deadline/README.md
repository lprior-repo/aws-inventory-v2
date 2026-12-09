# Sweep slice deadline cutoff

`crates/sweep/src/execution/slice.rs::SliceBudget::exhausted` now uses
an explicit match so the executable predicate can be checked by Verus
without assuming a specification for `Option::is_some_and`.

`slice_deadline.rs` uses the same executable predicate body, with a
contract stated on unbounded deadlines and mathematical integer
distance from a present deadline. An unbounded slice never expires;
a bounded slice expires at the deadline itself as well as afterward.
The verification checks this one method without assuming anything
about current clock value or constructing the deadline.

With [Verus 0.2026.12.06.d8ac11a](https://github.com/verus-lang/verus/releases/tag/release/0.2026.12.06.d8ac11a),
Linux x86-64 archive SHA-256 `48b15010f46aa5a8f9bf3452dd8729643db2b99bd536dc74367310e15a156d0e`
and Rust 1.100.1, run:

    verus specs/verus/sweep_slice_deadline/slice_deadline.rs

The tool reports two verified functions because it also checks the
empty executable entry point. As a negative control, replace only
the body comparison `now_ms >= deadline` with `now_ms > deadline`;
verification fails on the postcondition at the inclusive boundary.

Rust 1.100.0 ran the five original unit tests against both bodies and
510 additional boundary comparisons against the original
`is_some_and` implementation. This is not proof of time construction,
clock or cancellation behavior, concurrent latch behavior, or the
whole sweep. The cited verification is not yet a hosted CI gate.
