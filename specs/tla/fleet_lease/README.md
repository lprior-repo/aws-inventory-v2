# FleetLease: fleet account-coordinator lease model

TLA+ model of one state machine: the per-account coordinator lease used by fleet
hosts. It covers claim (fence/epoch issue), renewal, renewal loss, shutdown grace
(drain), release, and fencing of writes. Two hosts, one account, one DB clock.

Files:
- `FleetLease.tla`: the spec (parses with `sany`, model-checked with `tlc`).
- `FleetLease.cfg`: main run (safety, all writes fenced).
- `FleetLease_overlap.cfg`: potential bug, grace window outlives lease expiry (expected FAIL).
- `FleetLease_control.cfg`: same as overlap with grace <= cadence (expected PASS).
- `FleetLease_retained.cfg`: potential bug, retained lease re-claimed by the same owner (expected FAIL).
- `run_*.log`: raw TLC output for each run.

Run from this directory: `tlc FleetLease.tla FleetLease.cfg` (or one of the other `.cfg` files).

## State

Database (`inventory.fleet_accounts`, one row per account):

| var | meaning | source |
|---|---|---|
| `now` | DB clock (ticks) | `crates/engine/src/inventory/postgres/fleet/state.rs:146-158` (`clock_timestamp`) |
| `dbOwner`, `dbEpoch` | owner UUID and fence token | `coordinate.rs:97-135`, `state.rs:162-165` |
| `dbUntil` | `lease_until`; 0 after release | `coordinate.rs:51-53` |

Per host `h` (process-local lease handle and task state):

| var | meaning | source |
|---|---|---|
| `hState[h]` | `Idle` / `Held` (work running, renewal healthy) / `Draining` (renewal lost, grace running) | `crates/fleet/src/runner.rs:337-389`, `runner/lease.rs:28-56`, `runner/lease/renewal.rs:97-127`, `runner/lease/independent.rs:25-44` |
| `he[h]` | epoch of the handle the host holds (`FleetLease.epoch`) | `engine/.../fleet/types.rs:32-39` |
| `pend[h]`, `pDL[h]` | a renewal is in flight, and its cadence timeout tick | `runner/lease.rs:32-41`, `renewal.rs:97-127` |
| `hDue[h]` | next interval tick at which renewal starts | `runner/lease.rs:32`, `renewal.rs:101-110` |
| `dDL[h]` | shutdown-grace deadline tick | `runner.rs:349-350`, `runner/lease.rs:42` |
| `retEp[h]` | ghost: epoch retained after grace expiry (-1 = none) | `runner/lease.rs:45-47` |

Derived predicates:
- `Live == dbUntil > now`; `Match(h) == dbOwner = h /\ he[h] = dbEpoch`.
- `FencedWriter(h) == Held /\ Match /\ Live` (`state.rs:89-98` `live()`).
- `CanWrite(h)`: `FencedWriter(h)`, or `Draining` with `now < dDL[h]` and (`~DrainFenced` or `Match /\ Live`).

## Transitions

Constants: `L` = lease ticks, `C = L/3` cadence (`runner/lease.rs:59-60`), `G` = grace ticks (`runner.rs:350`).

Paths below are under `crates/`.

| action | from -> to | trigger / guard | effect | source |
|---|---|---|---|---|
| `ClaimFresh(h)` | Idle -> Held | DB not live (`lease_until <= now`) | `epoch+1`, owner = h, `lease_until = now+L`, `hDue = now+C` | `engine/.../fleet/coordinate.rs:10-30` (`claim_fleet`), fresh branch `coordinate.rs:124-134`, live test `coordinate.rs:113-115` |
| `ClaimExisting(h)` | Idle -> Held | DB live and owner = h (same UUID) | epoch unchanged, expiry **not** extended, `hDue = now+C` | `coordinate.rs:113-123` (doc `coordinate.rs:7-9`); toggled by `SameOwnerReclaim` |
| (no action) | - | DB live, owner != h | claim returns `None` | `coordinate.rs:113-117` |
| `RenewStart(h)` | Held -> Held | `now = hDue[h]`, no renewal in flight | renewal in flight, `pDL = now+C` | `runner/lease.rs:32-33`, `runner/lease/renewal.rs:101-110` |
| `RenewOK(h)` | Held -> Held | in flight, `now < pDL`, Match /\ Live; reply delivered | `lease_until = max(lease_until, now+L)`; next start `hDue = pDL` | `coordinate.rs:82-95` (`renew`), `state.rs:75-98` (`require`/`live`), `state.rs:100` (`write`) |
| `RenewCommitLost(h)` | Held -> Held | in flight, `now < pDL`, Match /\ Live; reply lost | DB extended; host learns nothing until `pDL` | as `RenewOK`; reply path `runner/lease.rs:33-40`, `renewal.rs:115-125` |
| `RenewRejected(h)` | Held -> Draining | in flight, `now < pDL`, not (Match /\ Live) | `dDL = now+G`; renewal failure, cancel work | `engine/.../fleet/state.rs:89-98` (`FleetLeaseLost`), `runner/lease.rs:40-41`, `renewal.rs:119-121` |
| `RenewTimeout(h)` | Held -> Draining | in flight, `now = pDL` | `dDL = now+G`; cancel work | `runner/lease.rs:33,40-41`, `renewal.rs:115,123-125`, `independent.rs:34` |
| `DrainComplete(h)` | Draining -> Idle | `now < dDL`, work returns | `release_fleet`: if Match, `lease_until := 0` | `runner/lease.rs:43,74-94` (`finish`), `coordinate.rs:44-57` (`release_fleet`) |
| `DrainTimeout(h)` | Draining -> Idle | `now = dDL` | work dropped; lease **not** released; `retEp = dbEpoch` if live and Match | `runner/lease.rs:42-48` (`shutdown_deadline_leases_may_remain`), `independent.rs:34-36` |
| `WorkDone(h)` | Held -> Idle | work completes normally | renewal joined, then `release_fleet` if Match | `runner/lease.rs:89-93`, `independent.rs:39-41`, `coordinate.rs:44-57` |
| `Tick` | time +1 | no urgent deadline passed (`hDue`, `pDL`, `dDL`) | `now := now+1` | urgency models the interval, timeout and grace timers in `runner/lease.rs:32-48`, `renewal.rs:101-125` |
| `Terminal` | - | `now = MaxT` | stutter | bounds the model |

Writes are not separate transitions; they are guards on the state predicates:
- Fenced writes (claim, resume, claim_batch through `PgFleetStore`): accepted only while `FencedWriter`. Source `engine/.../fleet/wrapper.rs:38` (guarded `claim`; the other fenced variants follow it) and `state.rs:89-98`.
- Drain-phase page commits: `engine/.../fleet/wrapper.rs:85-87` (`commit_page`) passes no coordinator fence. They are checked only against the work-item lease (`engine/src/inventory/postgres/commit/validation.rs:7`: token and `lease_until` on `work_queue`). Modelled by `DrainFenced`.

## Invariants

| name | statement | cfg |
|---|---|---|
| `TypeOK` | variable domains | all |
| `SingleFencedWriter` | at most one host is `FencedWriter` | main |
| `AtMostOneWriter` | at most one host `CanWrite` (fenced writers plus draining hosts in grace) | main, overlap, control |
| `NoStaleWrite` | every `CanWrite` host holds the current DB epoch | main, overlap, control |
| `EpochMonotonic` (PROPERTY) | `[][dbEpoch' >= dbEpoch]_vars` | main |
| `RetainedRespected` | no Held host holds the epoch retained after its grace expiry while that lease is still live (intent: `runner/lease.rs:45-46`, `coordinate.rs:42-43`) | retained |

Liveness ("if a host is alive, someone eventually holds the lease") is not checked; see simplifications.

## TLC results

| config | knobs | result | distinct states (generated) | depth |
|---|---|---|---|---|
| `FleetLease.cfg` | L=6 C=2 G=3, DrainFenced=TRUE, reclaim on | **PASS**, no error | 18781 (39822) | 21 |
| `FleetLease_control.cfg` | L=6 C=2 G=2, DrainFenced=FALSE, reclaim off | **PASS**, no error | 18547 (39056) | 21 |
| `FleetLease_overlap.cfg` | L=6 C=2 G=3, DrainFenced=FALSE, reclaim off | **FAIL** `AtMostOneWriter` (first error) | 2481 (3806), stopped at first error | 15 |
| `FleetLease_retained.cfg` | L=6 C=2 G=1, DrainFenced=TRUE, reclaim on | **FAIL** `RetainedRespected` (first error) | 2558 (3766), stopped at first error | 15 |

Tool: TLC2 2026.12.06 (`tlc`); `sany` parse with no errors. Each run takes about one second.

Counterexample (overlap, condensed; host 1 = A, host 2 = B):
1. t=1: A `ClaimFresh`, epoch 1, `lease_until` 7.
2. t=3: A `RenewStart`, cadence timeout at t=5. The DB never receives the renewal.
3. t=5: A `RenewTimeout` -> Draining, grace until t=8.
4. t=7: lease expired (7 <= now). B `ClaimFresh`, epoch 2.
5. t=7: A is still Draining (7 < 8), `DrainFenced=FALSE`, so A `CanWrite` with stale epoch 1 while B holds epoch 2 and is `FencedWriter`. Both can write.

Counterexample (retained): A drains to `DrainTimeout` at t=6 while `lease_until` 7 is still live, so `retEp = 1`. A is Idle. A `ClaimExisting` at t=6 gets Held epoch 1 without extension. The invariant fails.

## Findings (potential bugs; not confirmed against a running system)

1. **Grace window can outlive the coordinator lease (drain writes not coordinator-fenced).**
   - A cadence timeout means a host notices renewal loss up to `2C` after its last renewal start, then drains for `G`. The lease expires `L = 3C` after the last successful commit. Overlap is `max(0, G - C)` ticks.
   - Defaults (`crates/fleet-core/src/budget.rs:38,41`: `shutdown_grace_seconds` 60, `lease_seconds` 120, so cadence 40 s) give a 20 s window where a draining host and a new owner coexist. Validation (`budget.rs:162-166`) bounds each value separately and does not require `grace <= lease - cadence`.
   - Mitigation not verified here: drain commits go through `commit/validation.rs:7`, which checks the per-item `work_queue` token and `lease_until`. That item fence probably prevents double-processing of the same item, but it does not bound the coordinator window. Check the work-item lease expiry against the coordinator lease before calling this a data bug.
   - Suggested check: require `shutdown_grace < lease - cadence` in budget validation, or stop drain writes once `last renewal start + lease` passes.

2. **Retained lease can be re-claimed by the same process (same owner UUID).**
   - The owner UUID is generated once per `PgRunner` (`crates/fleet/src/runner.rs:113`). The warm service keeps one runner across jobs (`crates/fleet/src/service.rs:74`). `decide` returns the live fence unchanged for the same owner (`coordinate.rs:113-123`).
   - So after `shutdown_deadline_leases_may_remain` (`runner/lease.rs:42-48`), a following job for the same account in the same process claims immediately with the old epoch. This defeats the "retain ownership until expiry" intent (`runner/lease.rs:45-46`, `coordinate.rs:42-43`). The re-claimed lease's first renewal is at +C with no extension, so it can be rejected at expiry and start a drain that overlaps a new owner (finding 1).
   - The `FleetOwner` doc says a new independent run should use a new UUID (`engine/.../fleet/types.rs:4-5`, `coordinate.rs:7-9`). A per-runner UUID does not match that.
   - Scope: same process, within one lease window after a shutdown deadline. Not verified how the warm service schedules the same account.

3. **No local expiry check in the work path.** The work task never compares its own deadline with the lease. A stopped host therefore keeps working until renewal failure is detected plus grace. Fenced writes stay safe because `state.rs:89-98` checks the DB clock. Only the drain path (finding 1) lacks that check.

Verified (no violation): `SingleFencedWriter`, `NoStaleWrite` under `DrainFenced=TRUE`, epoch monotonicity, and `AtMostOneWriter` with `DrainFenced=TRUE`, all in the main run.

## Simplifications

- Discrete ticks, one DB clock. Host timers are exact tick deadlines (cadence, grace). No clock skew, scheduling jitter, or missed-tick behaviour (`MissedTickBehavior::Delay`, `runner/lease/renewal.rs:105`).
- A renewal is a window `[start, pDL)`. Within it the DB may commit, and the reply may be ok, lost, or rejected. A timeout at `pDL` ends it.
- One account, one contract hash (contract-mismatch branches `coordinate.rs:105-112` and `119-121` are omitted), one work item. Work-item leases and commit validation are abstracted by `DrainFenced`.
- Two hosts. A host crash is equivalent to stopping, which expiry covers.
- Epochs bounded by `MaxEpoch` (ClaimFresh disabled at the bound). Time bounded by `MaxT`.
- `SameOwnerReclaim` toggles `ClaimExisting`, modelling the per-runner owner UUID.
- Liveness not checked. Time is bounded and the run terminates by stuttering, so "eventually held" is not meaningful here. To check it, use an unbounded fair clock with `WF_vars(Tick)` and `WF_vars(ClaimFresh)`.
