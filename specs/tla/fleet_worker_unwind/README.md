# A later fleet worker unwinds before ordered join can observe it

The concrete fixture has two scoped workers, one admitted account per worker,
and a third pending target. It does not depend on which worker initially
draws which target. The later ordinal waits until the earlier ordinal is
inside the runner, then panics. No caller token is cancelled, and the test
finishes before the production account deadline.

| Model action | Exact boundary on the audited source |
| --- | --- |
| EnterEarlier / RaiseLater | The actual runner runs via `orchestration.rs:151–164`; fixture controls which reaches the critical section first. |
| DropGuard | `parallel.rs:103–119,236–245`: unwinding drops the armed guard, which cancels the fleet child token; successful worker return disarms it. |
| ObserveEarlier | Child-token observation in the earlier fixture runner, while that runner is still alive and its ordered join cannot have completed. |
| FixtureAbandonsWait | Bounded harness-only wait fallback after failed broadcast; not a production transition. |
| NextAccountSample | `parallel.rs:166–179` draws another target, but the `orchestration.rs:124–135,153–159` sampled cancellation guards prevent its runner from starting. Pulling a target is not starting it. |
| JoinEarlier, JoinLater, Return | `parallel.rs:132–149` joins ordinal 0 before ordinal 1 and then returns the first fatal result. Guard cancellation is earlier than this later join error. |

The TLC model explores one forced panic schedule, not arbitrary interleavings.
Production reaches 9 distinct states. Disabling broadcast fails the early
observation and no-additional-runner invariants at depths 5 and 6. The two
terminal witnesses reach depth 9 and exactly match native
`(saw in runner before ordered join, extra runner started, returned Panicked)`
receipts `(true,false,true)` and `(false,true,true)`.

The guarded runner check is a sample, not an atomic check-to-call guarantee.
This does not cover process abort, panic hooks blocking forever, scheduling
fairness, elapsed-time liveness, an unrelated third-worker fault, AWS, or
durable account transaction effects. The Verus adapter verifies projection
and causal-order arithmetic, not Tokio's token implementation or OS joins.

To rerun, use `moon run :formal-fleet-worker-unwind` with pinned Rust and
`TLA2TOOLS_JAR` (TLC 1.8.0), `VERUS_BIN` (release
0.2026.12.06.d8ac11a configured for its required toolchain), and owner-lock
Cargo packages available offline. The fixture compiles byte-identical
`parallel.rs`, `orchestration.rs`, `orchestration/deadline.rs` and actual
fleet-core source. Only unrelated report/limit adapters are stubbed; success
report construction is outside the path. Mutation happens in temporary files.

The compiled Verus adapter must emit the same two receipt tuples as the exact native Rust schedule and TLC.
