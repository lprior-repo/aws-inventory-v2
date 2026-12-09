# SQL reader watchdog (backlog #29)

Source pin: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This covers the engine's
bounded direct SQL reader, not the inventory-read native snapshot API or the
Makepad investigation worker. The model tracks one call's decision to await
backend cleanup or request it on drop; it does not model SQL evaluation,
backend identity internals or transport internals.

| Model transition | Source correspondence |
|---|---|
| `Connect`, `BeforeGuardExit` | `crates/engine/src/sql/run.rs:16–25`: validate and establish a checked connection before constructing the armed guard. `reader.rs:95–100` bounds the connection step. Before guard construction no Drop cleanup is available. |
| `Begin`, `QueryOK`, `Rollback` | `run.rs:78–93`: separate begin, query and rollback budgets; success from the outer runner is not yet published. |
| `CloseOK`, `CloseFailure`, `OtherFailure` | `run.rs:42–45` disarms before propagating other errors or awaiting close; `reader.rs:170–174` bounds close. Normal success requires rollback and successful close. The unarmed error/cancellation exit does not assert absence of cleanup by the PostgreSQL client or connection drop. |
| `Expire`, `FinishTimeout` | `run.rs:37–40` awaits backend cleanup while guard is armed; the original watchdog Timeout result is propagated only upon successful cleanup. `reader.rs:142–151,155–167` describes the bounded follow-up and success/failure handling. A failed cleanup can itself return the same public Timeout type; the model distinguishes the internal branch, not the error text. |
| `DropArmed`, `RerouteCleanup`, `FinishDetached`, `DetachedUnconfirmed` | `run.rs:38–39,55–66`: caller drop while awaiting explicit termination still sees the armed guard and schedules a detached attempt. Explicit termination failure also returns through the armed guard. No join is awaited; failure is logged, and runtime shutdown can leave no confirmation. |

`confirmed` means the cleanup routine completed successfully, including the
already-absent case; it is not a model of remote process state. The affirmative
invariant is scoped to the original timeout being propagated after successful
explicit cleanup, not all Timeout values. No claims about failure frequency,
whether a particular backend survives, PID reuse, SQLx cancellation internals,
real-time limits or unbounded liveness. A detached unconfirmed state is not
proof of a backend leak or exploitation.

| TLC configuration | Expected and observed |
|---|---|
| `normal.cfg` | Success/timeout safety invariants pass; 17 distinct states. |
| `no_rollback.cfg` | Mutant skips rollback and violates success invariant at 19 distinct states. |
| `no_retry_reachable.cfg` | Inverted diagnostic proves armed cleanup rerouting reachable at 10 distinct states. |
| `no_cleanup_guarantee.cfg` | Unconditional cleanup confirmation liveness fails at 17 distinct states, even with abstract weak progress. |

Positive and expected-negative runs used TLC v1.8.0 JAR SHA-256
`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`,
one worker. Existing watchdog tests exercise successful cleanup in a live
runtime; this change added no PostgreSQL/runtime test and no Rust change.
