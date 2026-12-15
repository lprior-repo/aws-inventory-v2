# Sweep scheduler refill loop

The model checks one worker in [the Rust scheduler](../../../crates/sweep/src/execution/scheduler.rs).
A store claim can finish after a page fails. The scheduler must reject the
returned batch in that case, drain the work it already started and preserve
the first error. The production caller records ownership before returning
the claim result. Dropping the returned permits and releasing outstanding
leases are separate actions.

## Mapping to the implementation

| Model | Rust behavior |
|---|---|
| `C` | One fleet worker’s share of the configured page budget. The standalone model ignores `C` |
| `TryClaim`, `before`, `want` | `scheduler::try_claim` checks `ScheduleState::can_claim`, available slots and the slice budget before requesting up to 256 leases |
| `grant` | Standalone workers request the full batch without permits. With fleet slots, `shared::reserve` can grant a positive prefix of the request |
| `ClaimOk` | `draining::claim` checks the store returned at most the reservation. `Owned::admit_batch` records each lease in order. The model accepts `min(grant, Q)` results |
| `ClaimReleased` | `Ok(_) if state.failed()` drops the batch before it can start. `draining::settle_batch` handles cleanup |
| `ClaimErr`, `errSet` | The first failure sets `ScheduleOutcome::Failed` and prevents new claims |
| `qEmpty` | `ClaimAvailability::Empty` requires an empty claim with no simultaneous completion. Every observed page makes another lookup possible |
| `SelectComplete`, `AwaitComplete`, `DrainComplete` | Poll a page while a claim is pending, await a page, or drain immediately ready results |
| `PageAcquire`, `PageCommitOk`, `PageCommitErr` | The shared writer section in the `scheduler/writer_handoff.rs` test. A successful commit can add child work |
| `Exhaust` | `draining/slice_latch.rs` stops further claims. Already admitted work can finish |

## Reproduction and results

Run from the repository root.

```sh
TLC_WORKERS=1 bash scripts/verify-tla.sh specs/tla/sweep_scheduler
```

All three configurations check `SweepScheduler.tla` with `C=2`, `Q0=3`, and
`MaxEnq=2`. At most five leases can be admitted. The specification assumes
weak fairness of `Next`. The terminal state permits stuttering.

* `SweepScheduler.standalone.cfg` sets `Standalone=TRUE`. It checks that every
  claim requests a 256-item batch regardless of in-flight count. The finite
  model has at most five leases. TLC explored 76,113 distinct states.
  The Rust test `standalone_admits_all_ready_work_across_claim_batches`
  uses 4,097 ready leases to cross the previous connection ceiling.
* `SweepScheduler.cfg` enables `RejectAfterError` and deadlock checking.
  TLC generated 7,656 states, found 3,380 distinct states and exhausted
  the queue at depth 40. All six invariants passed. These are `TypeOK`,
  `InflightBound`, `AllAdmittedDoneAtExit`, `NoEarlyExit`, `NoStaleEmptyFlag`
  and `NoAdmitAfterError`. The four temporal checks `ErrorSticky`,
  `NoIssueAfterError`, `Termination` and `ClaimNotStuck` passed.
* `SweepScheduler_admit_after_error.cfg` disables `RejectAfterError` and
  checks only `NoAdmitAfterError` with deadlock checking off. The expected
  violation appeared at depth 7 after 68 generated and 52 distinct states.
  The trace is in `target/tla/sweep_scheduler/SweepScheduler_admit_after_error.log`.

The negative control starts with a request for two leases. Only one is
granted. The scheduler requests another lease, then observes the first
page failing while the second claim is pending. Without the guard, it
starts the second page after recording the error.
[The Rust regression test](../../../crates/sweep/src/execution/scheduler/ready.rs)
covers both the partial reservation and a full initial batch.

## Scope of the check

The abstract queue size is `Q = Q0 + enq - n`. It assumes a positive
reservation can obtain visible work and that at most one child is enqueued
per successful commit. A claim resolves in one step when the modeled writer
is free. Page identities follow admission order. Changing which root runs
first leaves the count model unchanged.

The model abstracts away permit wait times, PostgreSQL row locks, request
latencies, token contents, cleanup failures and retries. Each page represents
a whole lease, including any retained continuations. Separate Rust tests in
`execution/tests/page_loop.rs` cover one-slot sequential advancement and
two-slot overlap. Tests in `draining/parallel/activity.rs` cover idle workers
rejoining after a sibling publishes child work. TLC makes no throughput
claim and does not establish fairness among different workers.
