# Sweep execution model

`SweepExecution.tla` models bounded page admission, batched claims, leases, child scopes, worker activity accounting, cancellation, crash/restart, and settlement. Its positive config has two workers, two roots plus one child, page capacity 3, per-worker width 2, generation bound 2, lease duration 2, and shutdown grace 2. `Safety` checks permit conservation, lease ownership, no lost or double-settled scopes, stale-write fencing, accurate worker activity, complete normal return, resume preservation, and no local effects after return. The stale-write config disables only `FenceEnabled` to witness the unsafe path.

## Generation cap and claim failure

The positive deadlock trace reached a resumed, expired lease on a scope whose generation was already at `GenerationLimit`. `ClaimBatch` excluded it, while `ClaimEmpty` still treated its expired lease as eligible; the worker retained reserved page permits, so neither reuse nor retirement could progress. The matching Rust edge is `crates/engine/src/inventory/postgres/lease.rs`: the claim SQL selects the expired row and saturates its generation, then `decode` rejects `previous_generation.checked_add(1)` with `LeaseGenerationOverflow`. The transaction drops on that error, and the sweep scheduler handles the store error by cancelling and draining. `ClaimGenerationOverflow` models that error-to-cancellation path while keeping the work row and lease unchanged; it does not count a capped scope as complete.

## Runtime bridge and limits

The modeled worker activity protocol corresponds to `crates/sweep/src/execution/draining/parallel/activity.rs`; page admission, claims, and cancellation settlement map to `draining.rs`, `draining/parallel.rs`, `draining/settlement.rs`, and `scheduler.rs`. Fairness is weak fairness over continuously enabled worker, claim, settlement, and shutdown actions. This assumes async calls and shutdown steps eventually return; TLC does not establish their wall-clock bounds. The model abstracts API/page contents, store transaction timing, signals, and lease time as discrete transitions. Its two-worker, three-scope, short-generation bounds are diagnostic coverage, not a proof for arbitrary pool sizes or lease values.

Relevant executable Rust regressions include `full_admission_never_claims_then_one_free_slot_refills_once_and_cancel_drains` and `cancellation_stops_new_claims` in scheduler tests, plus `idle_workers_rejoin_when_one_parent_releases_children` in parallel activity tests. These names identify existing tests; no test run is claimed here. The generation-overflow-to-cancellation edge would benefit from a focused store/scheduler regression asserting the claim error is surfaced, owned leases are released, and the capped scope remains resumable rather than terminal.

## Metrics and progress

`MetricsControl.tla` follows `crates/sweep/src/metrics.rs` and
`crates/sweep/src/control.rs`. The unrecorded timestamp is a distinct
sentinel (−1 here and `u64::MAX` in Rust). A zero-millisecond observation
is valid. The first request takes the minimum, and later responses and
commits take the maximum. A successful commit can increment the count
before its time is recorded. Exit requires that all successful commit
samples have been reflected in the final timestamp. The request in
`call.rs::send_attempt` precedes the response, and the awaited drain in
`execution/collection.rs` precedes the exit sample. The model allows the
last response and the final successful commit in either order. It checks
their reported times against exit, including a negative control that
publishes an earlier exit timestamp. The per-scope totals
share a mutex and have no separate atomic call count.

Three small configurations use the actions of the combined specification.
They check individual observations of a full behavior as follows.

* `MetricsControl.clock.cfg` retains collection start, the phase slots,
  sample sets and store commit count. Progress and unrelated counter
  updates leave these unchanged. It adds 0 to the full clock domain.
* `MetricsControl.counter.cfg` retains collection start, the other atomic
  counters and mutex totals. Erasing exit leaves those counters enabled
  longer, so this includes every counter history up to exit. Erased steps
  leave the retained values unchanged.
* `MetricsControl.progress.cfg` retains collection start, sender, queue,
  drops, finish state and snapshots. Timing and counter updates stutter
  on these fields. The finish send and readback guards depend only on
  the retained fields, so their weak fairness is inherited. No fairness
  for unrelated updates is needed for a started finish to return.

Each conjunct of `Safety`, including each field bound of `TypeOK`, belongs
to one of these projections. This argument is manual. The individual
checks do not exhaust the combined state graph or establish that all Rust
interleavings refine the model. Keep `MetricsControl.cfg` for the combined
check. The Rust prefix properties in `metrics/tests.rs` exercise reordered
timestamps and saturating addition over the machine integer range.
