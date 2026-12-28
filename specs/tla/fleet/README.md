# Fleet coordination and account orchestration

These checks separate service jobs from per-account coordination and execution.
They model the protocol, not the Rust implementation or PostgreSQL internals.

## Service jobs

Run `TLC_WORKERS=1 scripts/verify-tla.sh specs/tla/fleet/FleetService*.cfg`.
The three service models meet at **claim**, **return a result or abandon the
attempt**, and **stop**. Each checks a different ordering question without
multiplying the states of the others.

| Model | Question | Runtime boundary |
|---|---|---|
| `FleetService` | Can an old or expired worker change the durable result? | `crates/control/src/store/lease.rs` acquisition and recovery; `jobs.rs` submit, claim, cancel and finish |
| `FleetServiceExecution` | Can an attempt publish before the writer flushes and its monitor joins? | `crates/fleet/src/service/execution.rs` and `service/monitor.rs` |
| `FleetServiceShutdown` | Can the service release ownership before its tasks finish? | `crates/fleet/src/service.rs` and `service/monitor.rs` |

A lease is the database's time-limited permission to act as the service owner.
`FleetService.cfg` has one job, two possible owners, two attempts and up to two
ticks left on a lease. `Tick` counts down to expiry; `Renew` resets a live
lease. Draining stops submissions and claims, not a running job's return.
Release or expiry does not finish the job. The next acquisition recovers it:
cancel if requested, fail if out of attempts, otherwise queue it again.
The smoke configuration uses one tick and one attempt.

Each claim saves the owner, generation and attempt as a ticket. A late result
can present **any** previously issued ticket, including one from the same
owner before a restart. Only equality matters for generations: acquisition
reuses a label from four that is neither current nor held on any issued ticket.
This preserves distinguishability without a clock horizon or an epoch limit
that would eventually disable takeover. Absolute timestamps, counter overflow,
and the ordering of multiple jobs are outside this check.

The normal run checks types, no admission without an owner, no stale result,
one terminal write, cancellation precedence and the attempt limit. With weak
fairness for continuously enabled acquisition, claim and return, running work
must finish or be recovered, and queued work must settle if admission remains
live and open. No assumption forces an external client to submit or cancel.
The five database controls separately allow an old ticket, an expired ticket,
a duplicate write, loss of cancellation, or a retry after exhaustion. Each
must fail the named invariant in `witnesses.tsv`, not merely exit nonzero.

`FleetServiceExecution.cfg` follows one claimed attempt. API work can return
a complete or partial report, or fail. A report encoding error is grouped with
execution failure. A cancellation poll may already be in flight when the writer
flushes and the job signals done. The monitor checks done before abort on the
next poll, but an outstanding query can still fail. Only a successful flush and
monitor join permit a finish request; either failure hands the job back for
recovery. The database can still apply a late cancellation at commit. A failed
finish denotes no accepted write, not a committed write with a lost reply.
With weak fairness for execution, pending poll replies and monitor stop, the
attempt must publish the appropriate outcome or return for recovery. Separate
controls allow finishing despite a failed flush or failed monitor.

`FleetServiceShutdown.cfg` follows one owner, its server and heartbeat, and at
most one active job. Failed binding releases directly with no tasks. Drain
prevents new jobs and lets active work return. Abort or a task failure can
interrupt a drain. The job's return includes joining its own monitor. Both
service tasks must be reaped, even after an error, **before attempting** to
release ownership. Release success is not assumed. Weak fairness applies to
binding, job return, stop, task exit, join and release, not to requesting
shutdown or crashing. A stop must end in release or process death. The
early-release control allows release after just one join.

The service checks enable deadlock detection and use no state constraints or
symmetry reductions. They do not check every cross-product interleaving. For
example, shutdown treats a job as a single in-flight operation, and durable
recovery does not depend on which local task failed. The database check accepts
a possible return at any time during a claim; the execution check separately
restricts when a real attempt may send it. These are not a proof of equivalence
to a combined model.

## Account coordination and execution

### Rust correspondence

| Model | Runtime path |
|---|---|
| `FleetCoordination.TryAcquire`, `RetrySameOwner`, `Busy`, `ExternalTakeover`, `Renew`, `ReleaseCoordinator` | `crates/fleet/src/runner.rs::run_account` and `claim_account_run`; renewal and release run in `crates/fleet/src/runner/lease.rs::{maintain,finish}` for a single execution worker, and in `crates/fleet/src/runner/lease/independent.rs::maintain` (re-exported as `maintain_scoped`) with the independently polled renewal task in `crates/fleet/src/runner/lease/renewal.rs` when `account_execution_workers > 1`; durable operations in `crates/engine/src/inventory/postgres/fleet/coordinate.rs::{claim_fleet,renew_fleet,release_fleet}`. Coordinator ownership, epoch, and deadline are the persisted `FleetLease` fence. |
| `ClaimWork`, `RenewWorkLease`, `TakeWorkLease`, `ReleaseWorkLease` | `crates/engine/src/inventory/postgres/fleet/wrapper.rs` delegates to guarded store operations; claim and page lease generations/deadlines are in `crates/engine/src/inventory/postgres/lease.rs`. |
| `StartPage`, `CommitPage`, `CommitStalePage`, `AbortStalePage` | `crates/sweep/src/execution/draining.rs::{claim,run_worker}` and `draining/admission.rs` stage/settle page work; `execution/page.rs::commit_page` commits it through the guarded fleet store. The normal page path checks coordinator identity and live work lease before durable writes. |
| `ReserveQuota`, `RetainQuota`, `ReturnReservedQuota`, `EvictQuota` | `crates/fleet/src/runner/quota.rs::States` and `crates/sweep/src/execution/quota.rs::AccountQuotaState` reuse per-account API admission state; capacity and retained key permits are implemented in `crates/engine/src/limiter/retained.rs` and `limiter/registry.rs`. |
| `AcquireAttempt`, `ApiResponse`, `AdmitRefresh`, `FinishRefresh` | The bounded attempt and credential refresh lifetimes around a running account map to `crates/engine/src/limiter/` and `crates/fleet/src/admission.rs` / `runner/credentials.rs`. |
| `FleetOrchestration.Admit`, cancellation/deadline drain, `StartEffect`, `Finish*`, `RecordOutcome` | `crates/fleet/src/orchestration.rs::{run,execute,drain}`; account deadlines are independently observed by `orchestration/deadline.rs`. The fleet collector is `crates/fleet/src/runner.rs::PgRunner` and `crates/sweep/src/execution/shared.rs::SharedSweep`. |

### State, bounds, and checked behavior

`FleetCoordination.cfg` checks two account workers plus one external owner,
one retained quota key with capacity one, one concurrent API attempt, one page,
one-tick coordinator and work leases, clock horizon 2, and coordinator/work
epochs bounded at 2. Its `Safety` invariant includes type correctness, unique
coordinator ownership, fenced work admission, stale page-write rejection,
quota conservation/capacity, attempt and refresh permit accounting, and no
transient permits after a worker finishes. `DrainEventuallyFinishes` checks
that a draining worker reaches finalization/finished under the model fairness
assumptions.

`FleetOrchestration.cfg` checks two selected accounts, one active slot, timeout
2 ticks, shutdown grace 1 tick, clock horizon 4, and report bound 4. Its
`Safety` invariant checks the active-account limit, no effects started after
cancellation, no effects remaining after settlement, exactly one report per
account, accurate outcome totals, and agreement between settled accounts and
recorded reports. Temporal properties check that every selected account is
eventually reported and that parent shutdown eventually reports all accounts.

Both specs are `Init /\ [][Next]_vars` behaviors. `Next` includes an explicit
`UNCHANGED vars` stutter step; the outer TLA+ action box also permits stuttering.
Both configs enable deadlock checks. Fairness is weak and action-specific. The
coordination run assumes time can advance, cancellation can be requested and
observed, admitted API/page operations settle or time out, and leases/permits
can be released. Orchestration fairness assumes enabled admission, drain, and
report steps eventually run. Neither fairness clause proves actual AWS,
PostgreSQL, Tokio scheduler, or operating-system progress. Clock/epoch/page and
account counts are finite bounds, and page contents, request payloads, retry
timing, credentials, and database transaction internals are abstracted.

### TLC evidence

Run the target lane with `scripts/verify-tla.sh specs/tla/fleet` (the directory
also contains the credentials and deadline models). TLC 1.8.0 logs are in
`target/tla/fleet/`; the focused run summary is recorded in
`.local/runs/ship-check/fleet-fix.log`. The credentials harness is checked in
two instantiations: `FleetCredentialsHarness.cfg` keeps `RolesEnabled = FALSE`,
and `FleetCredentialsHarnessRoles.cfg` enables `RolesEnabled = TRUE` so
`RoleSucceeded`, `RoleFailed`, and `CancelRoleLoad` are exercised against
`Safety` and `EveryStartedTargetSettles`;
`FleetCredentialsHarness.evict-loading.expect-violation.cfg` remains the
cache-eviction witness with roles disabled.

| Config | Result |
|---|---|
| `FleetCoordination.cfg` | Pass; 347,046 distinct states, 2,405,120 generated, depth 25. |
| `FleetCoordination.coordinator-fence.expect-violation.cfg` | Expected `Safety` violation; stale epoch worker admits work after a different worker takes over. 561 generated / 271 distinct states, depth 6. |
| `FleetCoordination.quota-leak.expect-violation.cfg` | Expected `Safety` violation; returning a reserved quota key leaks its permit. 136 generated / 74 distinct states, depth 4. |
| `FleetCoordination.work-lease-fence.expect-violation.cfg` | Expected `Safety` violation; a page commits after its work lease expires. 7,627 generated / 2,507 distinct states, depth 7. |
| `FleetOrchestration.cfg` | Pass; 33,550 distinct states, 107,598 generated, depth 17. |
| `FleetOrchestration.cancellation-start.expect-violation.cfg` | Expected `Safety` violation; the mutant starts an effect after parent cancellation and entry to `Draining`. 99 generated / 70 distinct states, depth 5. |
| `FleetOrchestration.duplicate-outcome.expect-violation.cfg` | Expected `Safety` violation; an account is counted twice. 218 generated / 131 distinct states, depth 5. |

The coordinator-fence counterexample is: `w1` acquires epoch 1; time advances
past its deadline; `w2` takes over at epoch 2; stale `w1` then claims work and
increments `badAdmissions`. The work-lease counterexample is narrower: `w1`
claims and starts a page, time advances past the work lease, and the injected
unfenced commit writes it. It does not model a replacement owner before that
commit. The database regression
`given_expired_generation_when_page_commits_then_stale_writer_cannot_mutate_data`
in `crates/engine/tests/postgres_page/transactions.rs` reclaims the expired
generation first and verifies the old commit returns `StaleLease` without
mutating resources. `postgres_work_given_two_regions_when_claimed_then_fenced`
in `crates/engine/tests/postgres_work.rs` separately verifies that an old
claim cannot finish after reclaim.

The coordinator acquisition regression
`independent_account_runs_wait_for_retained_lease` in
`crates/fleet/src/runner/tests.rs` checks idempotent same-owner retry, Busy for a
competing invocation on the same account, independent acquisition for another
account, and a new epoch after release. Orchestration regressions include
`account_admission_is_bounded_and_each_target_completes_once`,
`deadline_cancels_and_drains_every_account`, and
`parent_cancellation_and_expired_deadline_ready_before_repoll_reports_cancelled`
in `crates/fleet/tests/orchestration.rs`.

The cancellation-start mutation is restricted to `Draining`; its witness
explicitly records parent cancellation and begins that account's drain before
the invalid effect start. The model abstracts one effect per account and does
not distinguish cancellation arriving during a synchronous pre-call section
from cancellation observed at the next asynchronous boundary.

`BrokenCoordinatorFence` and `BrokenWorkFence` are isolated fault switches;
the matching `.expect-violation.cfg` files are mutation witnesses, not claims
about production Rust. The models do not establish coverage of every DB
transaction boundary or every error/timeout ordering. In particular, normal
`FleetCoordination` properties are bounded by the constants above, while
account scheduling and per-account deadline receipt classification are also
covered by `FleetParallel.tla` and `FleetAccountSettlement.tla` in neighboring
areas.
