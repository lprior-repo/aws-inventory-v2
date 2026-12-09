# Sweep account-worker quiescence: TLA+ model

Model of the parallel account-worker termination protocol in
`crates/sweep/src/execution/draining/parallel/activity.rs` (`Activity`), driven by
`draining.rs` (`run_worker`) and `draining/parallel.rs` (`run_active`).

Files:
- `SweepWorkerQuiescence.tla`: the spec.
- `SweepWorkerQuiescence.cfg`: 2 workers, Q0=2, S0=2, no cancellation (main config).
- `SweepWorkerQuiescence_3w.cfg`: 3 workers, same bounds.
- `SweepWorkerQuiescence_cancel.cfg`: 3 workers, S0=1, cancellation enabled (safety plus `Termination`).

Source paths below are relative to the repo root.

## Shared state

| Variable | Meaning | Source |
|---|---|---|
| `active` | workers that have not left the current pass | `activity.rs:6`, init `:20` |
| `done` | set when the last worker leaves; absorbing | `activity.rs:7`, `:71` |
| `capacity` | `Capacity == Cardinality(Workers)` | `activity.rs:13`, `:24` |
| `q` | pages in the shared queue | store, claimed by `scheduler.rs:44-93` |
| `kids` | children produced by a page in flight | `page.rs:486-520` |
| `reg[w]` | worker's `Notified` is registered and not completed | `activity.rs:37-39`, `:47-51` |
| `notif[w]` | worker's `Notified` was woken and not yet consumed | `tokio::sync::Notify` |
| `cancelled` | executor cancellation | `engine/src/limiter/execution.rs:16`, `:26` |
| `spawns` | child pages still allowed to be created (bounds the state space) | model only |

Per-worker `pc` values: `Start`, `PreReg` (mutant path only), `Lookup`, `Process`,
`Commit`, `Notify`, `Leave`, `Sleep`, `Reenter`, `Exit`.

## Transitions

| From | To | Trigger | File:line |
|---|---|---|---|
| Start | Lookup | `settle` begins; `Notified` created and `enable()`d before the work future runs | `activity.rs:37-39` |
| Lookup | Process | scheduler claim returns a page; `may_claim` false when cancelled or budget exhausted | `scheduler.rs:56-60`, `:79-89`; `draining.rs:163-176` |
| Lookup | Leave | empty claim (queue empty or cancelled); scheduler breaks when in-flight is empty | `scheduler.rs:86`, `:121-123` |
| Process | Commit | page processing finishes with 0 or 1 child | `page.rs:486-520` (`commit_page` at `:496`) |
| Commit | Notify | commit produced children (`work_available`) | `page.rs:38`, `:516`; `draining.rs:126-133` |
| Commit | Lookup | commit produced no children; scheduler loops and claims again | `scheduler.rs:109-130` |
| Notify | Lookup | `page_committed()` calls `notify_waiters()` | `activity.rs:28-30`; `draining.rs:132` |
| Leave | Exit | `leave()` returns done (active hit 0); notify_waiters on the done path | `activity.rs:43-46`, `:62-73` |
| Leave | Sleep | `leave()` not done; enter biased select | `activity.rs:43`, `:47-51` |
| Sleep | Exit | executor cancelled (checked first, biased); returns Err, no re-decrement | `activity.rs:47-49`; `execution.rs:26` |
| Sleep | Reenter | `changed` completes | `activity.rs:50` |
| Reenter | Exit | `reenter()` sees done, returns `Ok(false)` | `activity.rs:80-82` |
| Reenter | Start | `reenter()` not done: `active++` (checked against capacity), loop runs `settle` again | `activity.rs:83-88`; `parallel.rs:227-237` |
| (any) | cancelled | `ApiExecutor::cancel()` (environment, unfair) | `engine/src/limiter/execution.rs:16` |
| Start | PreReg / PreReg to Leave | **mutant only** (`RegisterEarly=FALSE`): registration after the final empty lookup | not in code |

The `Notify`-to-`Lookup` edge is the only producer of wakeups. The
`Leave`-to-`Exit` edge with `NotifyOnDone` is the only wakeup for parked workers on
normal completion.

## Notify semantics modelled

Modelled on tokio 1.54.1 (`Cargo.lock`) `Notify::notify_waiters`:
- It wakes exactly the waiters registered when it is called. A waiter is registered from `enable()` (or first poll) until its `Notified` completes.
- It stores no permit. A waiter registered after the call is not woken.
- `Notified` created but neither polled nor enabled is not registered.

Therefore `activity.rs:39` (`enable()`) makes a waiter registered across the whole work pass, including the final queue lookup.

## Invariants (safety)

- `TypeOK`: type correctness.
- `Bounds`: `0 <= active <= capacity` (`activity.rs:70` checked_sub, `:85-87` filter).
- `CountConsistent`: `active` equals the number of workers that have not left the pass.
- `DoneImpliesQuiet`: `done` implies every worker is parked, exited, or in `Reenter`.
- `DoneNoStranded`: `done` implies `cancelled \/ q = 0`. No queued page is left behind at quiescence unless cancellation intervened.
- `NoMissedWakeup`: if work is queued, no producer is between commit and notify, and not cancelled, then every parked worker already has a pending wake. This is the lost-wakeup detector for the window the comment at `activity.rs:40-41` describes.

Temporal safety: `DoneAbsorbing == [][done => done']_vars`.

## Liveness (under weak fairness on each worker's own steps)

- `Termination == <>Terminated`: every worker eventually exits.
- `WorkNotStranded`: a parked worker with queued work eventually stops being parked.
- `QueueDrains == [](q > 0 => <>(q = 0))`.
- `QuiescentExit == [](q = 0 /\ active = 0 => <>Terminated)`.

Cancellation is an environment action and is not fair. `QueueDrains` and `WorkNotStranded` are not checked in the cancel config, because cancellation legitimately strands work.

## TLC results

Command shape: `export TLC_WORKERS=2; tlc SweepWorkerQuiescence.tla <cfg>`. SANY parses the module with no errors.

| Config | Result | Distinct states | Generated | Depth |
|---|---|---|---|---|
| `SweepWorkerQuiescence.cfg` (2 workers, Q0=2, S0=2) | No error has been found. 5 temporal branches checked | 594 | 1181 | 25 |
| `SweepWorkerQuiescence_3w.cfg` (3 workers, Q0=2, S0=2) | No error has been found. 6 temporal branches checked | 7027 | 20497 | 28 |
| `SweepWorkerQuiescence_cancel.cfg` (3 workers, S0=1, cancel on) | No error has been found | 8587 | 26368 | 27 |

Non-vacuity (scratch copy, deleted afterwards):

| Mutant | Config change | Result |
|---|---|---|
| M1: register after the final lookup, the order the comment warns against | `RegisterEarly = FALSE` | `Invariant NoMissedWakeup is violated` at 195 distinct / 359 generated. Other safety and liveness properties still hold. |
| M2: drop the notify on the done path | `NotifyOnDone = FALSE` | With deadlock checking: `Deadlock reached` (273 distinct). With deadlock checking off: `Termination` and `QuiescentExit` violated (610 distinct). |

## Findings

1. No violation of the modelled code. Queued work is never stranded at quiescence, done is absorbing, and no worker sleeps forever. The code's ordering (`activity.rs:37-39` before the work) passes `NoMissedWakeup`.
2. The comment's lost-wakeup risk is real as a missed notification, but not as a hang. M1 produces a concrete missed wakeup: worker 2 takes an empty lookup; worker 1 commits a child and notifies with nobody registered; worker 2 registers and leaves; worker 1 then claims the child itself. Termination still holds, because a producer re-claims its own children before it can leave (`scheduler.rs:109-130`, equality guard at `:86`). The practical effect of the wrong order is a parked sibling not picking up queued work, so less parallelism, not a deadlock. The ordering is still required for `NoMissedWakeup`, which is the property that matters for parallel throughput.
3. The notify on the done path (`activity.rs:44`) is the only wake for parked workers on normal completion, and it is load-bearing. M2 deadlocks. Removing it is detected as a deadlock and as a `Termination` violation.
4. Not modelled, but relied on: `work.await?` at `activity.rs:42` returns without `leave()`, so the active count is not decremented on error. This is safe only because every error path cancels the executor (`draining.rs:154-156`; `parallel.rs:91-93` and `:168-170`), and parked workers wake on cancellation (`activity.rs:47-49`). Error and panic paths are outside this model.
5. Not modelled: work that becomes claimable without a commit (lease expiry, deferred claims). `Paged::committed` derives `work_available` only from commits (`page.rs:38`). Under the model's assumptions this cannot strand work, because a live worker always drains its own in-flight pages before leaving. A crashed worker's leases are released after join (`parallel.rs:42-46`). Not verified beyond the model.

No potential bug found in the current code. Nothing needs a trace kept as a bug report.

## Simplifications

- One page in flight per worker (scheduler width 1). Multi-page in-flight per worker is not modelled; the `in_flight.len() == before` guard at `scheduler.rs:86` is not exercised.
- A commit spawns 0 or 1 child. Continuation pages (`next` kept by the same worker, `page.rs:38`, `admission.rs:133-163`) are modelled as children, which is conservative for notify.
- Queue items are atomic and immediately claimable. No lease expiry, no deferred claims, no page-slot semaphore (`draining.rs:120`).
- No slice budget (`may_claim` budget path, `draining.rs:163-176`), no errors, no panics. Cancellation is a separate environment action.
- `Workers` is an integer set; `Q0` and `S0` are small to keep the state space finite.
- The `RegisterEarly` and `NotifyOnDone` constants exist only so the mutants can be produced. In the main configs they are TRUE, matching the code.
