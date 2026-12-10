# Lowering the control-job retry budget on restart

The fixed-budget lifecycle model does not describe an already queued job whose
persisted attempt meets a *new*, lower budget. The retry limit is a local
`ControlStore` option, not part of the same-service contract: the daemon reads
options separately from the plan/catalog/shard contract and passes both to
`ControlStore::open` (`src/fleet_command/enabled/daemon.rs:42–55`). The store
keeps the new options and checks the persisted service contract separately
(`crates/control/src/store.rs:75–80,134–145`); valid limits are 1 through 10
(`crates/control/src/options.rs:40–63`).

| Model action or property | Exact behavior represented |
|---|---|
| `Init` | Two existing same-service queued jobs in sequence order, neither attempted. Preflight queue admission and idempotency are separate boundaries. |
| `LoseOwner`, `Acquire` | The previous owner loses liveness; the next successfully fenced owner increments epoch and recovers the one running row in the same committed transaction (`crates/control/src/store/lease.rs:7–34,92–118`). Recovery prioritizes cancellation, otherwise fails if persisted attempt meets the restarting store's limit, or requeues below the limit. It does not increment attempt. `RecoverWithNewBudget` checks the disposition and event across this transition. |
| `RequestCancel`, `Settle` | For a running job without a prior cancellation request, one fenced transaction records the cancellation flag and appends `cancel_requested` at the unchanged attempt (`crates/control/src/store/jobs.rs:210–246`). `RunningCancelHasEvent` checks that the committed flag and latest event agree while still running. The later terminal transaction preserves cancellation precedence (`jobs.rs:175–207`); `settled` abstracts the distinct terminal events (`jobs.rs:268–275`). Queued cancellation, duplicate requests, and event payloads are out of scope. |
| `Poll`, retirement arm | Given a live, accepting lease and no running row, the transaction retires the earliest queued exhausted row by sequence, without increasing its attempt. It appends `recovery_exhausted`, commits, and returns `Ok(None)`; the fresh job is not claimed in that poll (`crates/control/src/store/jobs.rs:88–108,134–149`). `RetireSeparately` checks all of that together; `retired` is a witness variable distinguishing this arm from recovery on acquire. |
| `Poll`, claim arm | With no queued exhausted row, claim advances the oldest queued row by one attempt, appends `started`, commits, and returns the claim; an empty queue returns `None` (`crates/control/src/store/jobs.rs:109–131`). `ClaimWithinBudget` checks every attempt advance against the active bound. |
| Next polling opportunity | `Ok(None)` waits for notification or the poll interval and checks cancellation/draining before another attempt (`crates/fleet/src/service/execution.rs:35–53`). The progress witness demonstrates a permitted second poll, not eventual execution or a latency bound. |

## Bounded receipts

TLC 1.8.0, two queued IDs, old budget 3, lowered budget 1, maximum epoch 4.
Run each config separately with e.g. `java -cp tla2tools.jar tlc2.TLC -workers 1
-config Source.cfg ControlRetryRestart.tla`.

| Config | Expected result | Observed distinct states |
|---|---|---:|
| `Source` | Type, running cancellation receipt, and action properties pass | 1,550 |
| `SkipRetire` | Reject claiming an exhausted queued job (`ClaimWithinBudget`) | 102 |
| `ClaimWithRetire` | Reject draining an exhausted row and claiming a fresh row in the same poll (`RetireSeparately`) | 102 |
| `StaleRecovery` | Reject running-row recovery under the previous higher budget (`RecoverWithNewBudget`) | 13 |
| `ReachQueued` | Intentional witness: old-budget recovery requeues, then a later lower-budget owner sees a queued exhausted row | 55 |
| `ReachProgress` | Intentional witness: after a retirement-only poll, a subsequent poll may claim the other job | 178 |
| `DropCancelEvent` | Reject setting the cancellation flag without updating the latest event (`RunningCancelHasEvent`) | 7 |
| `ReachRunningCancel` | Intentional witness: a job can still be running with a committed cancellation request (`NoRunningCancel`) | 7 |

This is a bounded, hand-mapped abstraction of successful committed actions,
not a Rust refinement or PostgreSQL run. It models one same-contract service,
a stable limit or a decrease at acquire, in-sequence pre-existing jobs, and
the latest event per job. Acquire and poll are atomic, without SQL rollback,
timed expiry, retries of failed database transactions, publishing a stale
claim, event-history retention, fairness, or service drain. A separate native
regression should reopen the same service after recovery has queued a job
under the old limit, lower the limit, verify the first claim call returns
`None` with a persisted exhausted event and unchanged attempt, and verify
the next poll claims the remaining eligible job.
