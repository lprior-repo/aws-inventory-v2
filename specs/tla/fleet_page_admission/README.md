# Fleet shared page admission and account cancellation

This finite model composes the two fleet properties that cross account
boundaries: page permits come from one shared semaphore, while cancellation
belongs to one account's executor. `StartPage` and `FinishPage` abstract a page
holding and releasing its `OwnedSemaphorePermit`; `CancelTarget` abstracts one
account's `ApiExecutor::cancel` and is intentionally independent of shared slot
availability.

Runtime mapping:

| Model | Rust path |
|---|---|
| `Capacity` and `SharedCapacityBound` | `crates/sweep/src/execution/shared.rs`: `SharedSweep::new` creates one `PageSlots`; its `Semaphore` is cloned into every account runtime and `reserve` acquires permits before store claims. |
| `held` / `StartPage` / `FinishPage` | `held` is a set of permit tokens `[account |-> a, slot |-> s]`; `crates/sweep/src/execution/shared.rs::reserve_batch` merges up to `CLAIM_BATCH` permits for one account and `draining.rs::claim` splits one reserved permit per admitted lease, so a single account can hold several tokens at once; `crates/sweep/src/execution/draining/admission.rs::settle` carries each through page work and releases it on settlement/drop. |
| `cancelled[account]` / `CancelTarget` | `crates/sweep/src/execution/shared.rs::run_with_quota_mode` creates account runtime with that run's cancellation token and quota executor; fleet `crates/fleet/src/orchestration.rs::execute` creates a child token per target. |

The positive config uses two accounts, two shared slots, and no fault switches,
so one account can hold multiple permits at the same time.
The model tracks the available permit separately from the held permit tokens, so
`SharedCapacityBound` (`available + Cardinality(held) = Capacity`) proves permit
conservation across acquire, normal finish, and cancellation drain. After the target account is cancelled, `DrainAccount`
returns any permit it held and marks it drained; this allows the other account
to acquire, finish, and reacquire the shared slot while remaining uncancelled.
`DrainedAccountHasNoPermit` checks cleanup, and `DrainRequiresCancellation`
prevents the cleanup action from being used as an ordinary release.
The two `*.expect-violation.cfg` files inject independent regressions: permit
admission that ignores the fleet semaphore, and cancellation that fans out to
every account. Each checks only its corresponding semantic invariant. The
model abstracts page contents, AWS calls, durable work leases, timeouts, quota
feedback, and account scheduling; it does not establish end-to-end Rust
refinement or liveness. The executable regression in `shared.rs` verifies that
two account-local executors can share the single page permit without sharing
cancellation.

Run TLC from this directory with the module on the classpath, for example:

```sh
java -cp "$TLA2TOOLS_JAR" tlc2.TLC -workers 1 -config SharedPageAdmission.cfg SharedPageAdmission.tla
```
