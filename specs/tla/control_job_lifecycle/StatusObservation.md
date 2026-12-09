# Control status after owner release or expiry

This is the read boundary omitted by the existing `ControlJobLifecycle`
abstraction (see its README's explicit exclusion of read-only status). It
extends that module and leaves every write transition unchanged. D5 is an
observable distinction: `status.running` counts persisted jobs in state 1,
not currently executing workers. A released service can report one running
row with zero remaining lease and not accepting. A successful subsequent
acquisition reconciles the row atomically with the owner's new epoch.

Source pinned at `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`:

| Model transition | Exact source boundary |
| --- | --- |
| `ReadStatus` (§26–37) | `crates/control/src/store/reads.rs:7–22` (`c362f28f663f3fd0f2fc231a45e75f2394d6da2c`): one SELECT supplies the epoch, lease remaining, and counts filtered by persisted job state; Rust clamps remaining to zero and reports accepting only for positive remaining. The observer never changes the store. |
| `CommitLifecycle` (§18–21), explicit released owner | Inherits `Release`: `crates/control/src/store/lease.rs:58–65` (`53636f144d0be9758c3ba85f4fd365bee3f39c24`) clears the service owner, deadline, and accepting flag only; `lastRelease` records this for the witness. |
| `CommitLifecycle`, natural expiry | Inherits `Expire`: time passes without any row clearing, so a persisted owner can be present although its deadline has elapsed. The same `reads.rs:8,16–19` status projection still counts the running job. |
| `CommitLifecycle`, new owner | Inherits `Acquire`: `lease.rs:9–29,92–118` locks the service, checks database time, bumps epoch, then reconciles the running row before committing; recovery cancels, fails at exhausted attempts, or queues. The observable recovery witness selects only the retryable branch. |

`owned`, `liveAtRead`, `persistedRunning`, and release bookkeeping are
ghost values, not API fields. `positive` represents only the sign of the
reported lease remaining; a live lease can round to zero. The timestamp and
rows are represented by one observation of a committed state, not a
PostgreSQL clock or MVCC proof. The Ping dispatch calls the same store method
(`crates/control/src/server.rs:168–175`); a store read witness does **not**
promise that any Ping endpoint remains reachable during the ownerless gap.

Official TLC 1.8.0, one worker with a 192 MiB Java heap, two actors, one job,
two owner epochs, maximum two attempts. Run in this directory with the
unchanged `ControlJobLifecycle.tla`:

```sh
java -Xmx192m -cp "$TLA2TOOLS" tlc2.TLC -workers 1 -config StatusPositive.cfg ControlStatusObservation
```

| Config | Result | Distinct states visited |
| --- | --- | ---: |
| `StatusPositive.cfg` | Exhaustive bounded pass, 33,896 generated | 8,955 |
| `StatusHideRunning.cfg` | Suppressing running when owner is null breaks persisted-row parity | 280 |
| `StatusReleasedReach.cfg` | Deliberate reachability control finds released + running=1, accepting=false | 280 |
| `StatusExpiryReach.cfg` | Deliberate reachability control finds owned but expired + running=1, accepting=false | 277 |
| `StatusRecoveryReach.cfg` | Deliberate reachability control finds old released snapshot then new accepted epoch with running=0, queued=1 | 1,827 |

No Rust change, data recovery policy change, actual SQL execution, endpoint
availability, or liveness claim.
