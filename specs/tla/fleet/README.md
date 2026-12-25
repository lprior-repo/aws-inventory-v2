# Fleet coordination and account orchestration

These models cover two related but separate runtime boundaries: durable
per-account coordination and work admission (`FleetCoordination`), then bounded
account execution, cancellation/deadline drain, and report settlement
(`FleetOrchestration`). They are finite TLA+ abstractions of current Rust
control flow, not proofs of Rust or PostgreSQL implementation behavior.

## Rust correspondence

| Model | Runtime path |
|---|---|
| `FleetCoordination.TryAcquire`, `RetrySameOwner`, `Busy`, `ExternalTakeover`, `Renew`, `ReleaseCoordinator` | `crates/fleet/src/runner.rs::run_account` and `claim_account_run`; renewal and release run in `crates/fleet/src/runner/lease.rs::{maintain,finish}` for a single execution worker, and in `crates/fleet/src/runner/lease/independent.rs::maintain` (re-exported as `maintain_scoped`) with the independently polled renewal task in `crates/fleet/src/runner/lease/renewal.rs` when `account_execution_workers > 1`; durable operations in `crates/engine/src/inventory/postgres/fleet/coordinate.rs::{claim_fleet,renew_fleet,release_fleet}`. Coordinator ownership, epoch, and deadline are the persisted `FleetLease` fence. |
| `ClaimWork`, `RenewWorkLease`, `TakeWorkLease`, `ReleaseWorkLease` | `crates/engine/src/inventory/postgres/fleet/wrapper.rs` delegates to guarded store operations; claim and page lease generations/deadlines are in `crates/engine/src/inventory/postgres/lease.rs`. |
| `StartPage`, `CommitPage`, `CommitStalePage`, `AbortStalePage` | `crates/sweep/src/execution/draining.rs::{claim,run_worker}` and `draining/admission.rs` stage/settle page work; `execution/page.rs::commit_page` commits it through the guarded fleet store. The normal page path checks coordinator identity and live work lease before durable writes. |
| `ReserveQuota`, `RetainQuota`, `ReturnReservedQuota`, `EvictQuota` | `crates/fleet/src/runner/quota.rs::States` and `crates/sweep/src/execution/quota.rs::AccountQuotaState` reuse per-account API admission state; capacity and retained key permits are implemented in `crates/engine/src/limiter/retained.rs` and `limiter/registry.rs`. |
| `AcquireAttempt`, `ApiResponse`, `AdmitRefresh`, `FinishRefresh` | The bounded attempt and credential refresh lifetimes around a running account map to `crates/engine/src/limiter/` and `crates/fleet/src/admission.rs` / `runner/credentials.rs`. |
| `FleetOrchestration.Admit`, cancellation/deadline drain, `StartEffect`, `Finish*`, `RecordOutcome` | `crates/fleet/src/orchestration.rs::{run,execute,drain}`; account deadlines are independently observed by `orchestration/deadline.rs`. The fleet collector is `crates/fleet/src/runner.rs::PgRunner` and `crates/sweep/src/execution/shared.rs::SharedSweep`. |

## State, bounds, and checked behavior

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

## TLC evidence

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

The cancellation-start mutation is now restricted to `Draining`; its witness
explicitly records parent cancellation and begins that account's drain before
the invalid effect start. The coordinator-fence witness uses a targeted
`scripts/verify-tla.sh` run of the changed config; the earlier full fleet lane
was interrupted after the FleetCoordination and FleetOrchestration configs
passed, when it began FleetService. The model still abstracts one effect per
account and does not distinguish cancellation arriving during a synchronous
pre-call section from cancellation observed at the next asynchronous boundary.

`BrokenCoordinatorFence` and `BrokenWorkFence` are isolated fault switches;
the matching `.expect-violation.cfg` files are mutation witnesses, not claims
about production Rust. The models do not establish coverage of every DB
transaction boundary or every error/timeout ordering. In particular, normal
`FleetCoordination` properties are bounded by the constants above, while
account scheduling and per-account deadline receipt classification are also
covered by `FleetParallel.tla` and `FleetAccountSettlement.tla` in neighboring
areas.
