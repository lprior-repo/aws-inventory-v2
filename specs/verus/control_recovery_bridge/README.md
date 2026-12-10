# Controller recovery: TLA+, native Rust, and Verus

`ControlJobLifecycle.Acquire` uses the state from `RecoveryDecision`. TLC
also evaluates its complete (state, event, error code) result for both
cancellation values, attempts 1–10, and current retry budgets 1–10. The
table deliberately includes attempt greater than current budget: the
persisted job may have been claimed before a restart with a lower budget.
Attempt zero is not a production Running output.

The checker extracts the actual return classifier inside
`crates/control/src/store/lease.rs::recover`. An isolated native Rust driver
adapts the options accessor and names the three enum variants, preserving
the actual event and error strings. It compares every exact output and the
full input domain in both directions against TLC. Verus proves the extracted
branch structure's three outcome tags for all i16/u8 inputs. The adapter
requires exact literal triples before projecting them; Verus does not prove
Rust string representation or production enum database codes.

Three negative controls independently change Rust to use a strict threshold,
test equality instead of exhaustion, or let exhaustion beat cancellation.
Each must disagree with the unchanged TLC table on its named case and also
fail a Verus postcondition.

Run locally using Moon 2.6.6 and native rustc, with official TLC 1.8.0 and
Verus 0.2026.12.06.d8ac11a installed. Pass absolute environment paths:

```sh
TLA2TOOLS_JAR=/abs/tla2tools.jar VERUS_BIN=/abs/verus \
  moon run aws-inventory:formal-control-recovery
```

This bridge starts after a Running row and budget were read. It does not
prove that the bounded fixed-budget lifecycle reaches all inputs, that
acquisition supplies the right row and budget, queued-job retirement, or
that SQL durably writes and returns the state/event/error as one visible
receipt. Run the lifecycle safety and liveness configurations separately.
