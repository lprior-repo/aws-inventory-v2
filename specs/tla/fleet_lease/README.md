# FleetLease: fleet account-coordinator lease model

## Current runtime proof boundary for coordinator-fenced commits

Guarded work claims now carry the coordinator with the work lease. Direct
and grouped page or scope-finish operations check the coordinator inside the
common PostgreSQL transaction. They hold coordinator shared-row locks through
commit. A transaction admitted earlier can still finish after the lease's
wall-clock deadline while takeover waits for its lock. A later transaction
cannot publish a guarded page under a superseded coordinator. The abstract
DrainFenced configuration models post-takeover write exclusion, not the
transaction lock timings, coordinator heartbeat delay, or individual
work-lease renewal and release. The bounded `Live` test is before admission or
claim, not a rule requiring a previously admitted transaction to finish before
wall-clock expiry. The [Verus/TLC guard bridge](../../verus/fleet_lease_live_bridge/README.md)
checks that strict comparison only, not the PostgreSQL lock or receipt.

Fresh DrainFenced TLC run: 769,159 distinct states. The reduced exact-source
writer PostgreSQL integration suite covers 19 cases, including retired-owner
direct and grouped rejection and live same-owner settlement. Its PG fixture
is not a full native CLI or live AWS run.


TLA+ model of one state machine: the per-account coordinator lease used by fleet
hosts. It covers claim (fence/epoch issue), renewal, renewal loss, shutdown grace
(drain), release, and fencing. Two hosts, one account, one DB clock.

Files:
- `FleetLease.tla`: the spec (parses with `sany`, model-checked with `tlc`).
- `FleetLease.cfg`: abstract fenced-write configuration; expected PASS.
- `FleetLease_control.cfg`: historical unfenced-write control, grace <= cadence; expected PASS.
- `FleetLease_overlap.cfg`: historical unfenced-write control, grace > cadence; expected FAIL (`AtMostOneWriter`).
- `FleetLease_reclaim.cfg`: historical unfenced-write control, same-owner re-claim, grace = cadence; expected FAIL (`AtMostOneWriter`).
- `FleetLease_retained.cfg`: same-owner re-claim of a retained live lease; expected FAIL (`RetainedRespected`).
- `run_*.log`: raw TLC output for each config (2 workers).

Run from this directory: `tlc FleetLease.tla FleetLease.cfg` (or one of the other `.cfg` files).

## State

Database (`inventory.fleet_accounts`, one row per account):

| var | meaning | source |
|---|---|---|
| `now` | DB clock (ticks) | `crates/engine/src/inventory/postgres/fleet/state.rs:11-15,34-66` (`clock_timestamp` CTE) |
| `dbOwner`, `dbEpoch` | owner UUID and fence token | `coordinate.rs:97-135`, `state.rs:100-117` (write) |
| `dbUntil` | `lease_until`; 0 after release | `coordinate.rs:51-53` |

Per host `h` (process-local lease handle and task state):

| var | meaning | source |
|---|---|---|
| `hState[h]` | `Idle` / `Held` (work running, renewal healthy) / `Draining` (renewal lost, grace running) | `crates/fleet/src/runner.rs:337-389`, `runner/lease.rs:28-56`, `runner/lease/renewal.rs:97-127`, `runner/lease/independent.rs:25-44` |
| `he[h]` | epoch of the handle the host holds (`FleetLease.epoch`) | `engine/.../fleet/types.rs:32-39` |
| `pend[h]`, `pDL[h]` | a renewal is in flight, and its cadence timeout tick | `runner/lease.rs:32-41`, `renewal.rs:112-125` |
| `hDue[h]` | next interval tick at which renewal starts | `runner/lease.rs:32`, `renewal.rs:104-110` |
| `dDL[h]` | shutdown-grace deadline tick | `runner.rs:349-350`, `runner/lease.rs:42` |
| `retEp[h]` | ghost: epoch of a live lease left unreleased by a stopped host (-1 = none) | `runner/lease.rs:42-48`, `independent.rs:34-36`, `runner/lease.rs:43,79-88` |

Derived predicates:
- `Live == dbUntil > now`; `Match(h) == dbOwner = h /\ he[h] = dbEpoch`.
- `FencedWriter(h) == Held /\ Match /\ Live` (`state.rs:89-98` `live()`). Used only for the coordinator-guarded operations (claim, resume, claim_batch, manifest, seed).
- `CanWrite(h)`: page commits accepted. `(Held \/ (Draining /\ now < dDL[h])) /\ (~DrainFenced \/ (Match /\ Live))`. With `DrainFenced=TRUE` this abstracts when a new guarded operation may be admitted; it is not a transaction completion clock.

## Transitions

Constants: `L` = lease ticks, `C = L/3` cadence (`runner/lease.rs:59-65`), `G` = grace ticks (`runner.rs:350`).
Tick mapping for the defaults: lease 120 s, cadence 40 s, grace 60 s (`budget.rs:38,41`), so `L:C:G = 6:2:3` with one tick = 20 s. The main cfg therefore uses the default ratios.

Paths below are under `crates/`.

| action | from -> to | trigger / guard | effect | source |
|---|---|---|---|---|
| `ClaimFresh(h)` | Idle -> Held | DB not live (`lease_until <= now`) | `epoch+1`, owner = h, `lease_until = now+L`, `hDue = now+C` | `engine/.../fleet/coordinate.rs:10-30` (`claim_fleet`), fresh branch `coordinate.rs:124-134`, live test `coordinate.rs:113-115` |
| `ClaimExisting(h)` | Idle -> Held | DB live and owner = h (same UUID); `SameOwnerReclaim` | epoch unchanged, expiry **not** extended, `hDue = now+C` | `coordinate.rs:113-123` (doc `coordinate.rs:7-9`) |
| (no action) | - | DB live, owner != h | claim returns `None` | `coordinate.rs:116-118` |
| `RenewStart(h)` | Held -> Held | `now = hDue[h]`, no renewal in flight | renewal in flight, `pDL = now+C` | `runner/lease.rs:32-33`, `runner/lease/renewal.rs:112-115` |
| `RenewOK(h)` | Held -> Held | in flight, `now < pDL`, Match /\ Live; reply delivered | `lease_until = max(lease_until, now+L)`; next start `hDue = pDL` | `coordinate.rs:82-95` (`renew`), `state.rs:75-98` (`require`/`live`), `state.rs:100` (`write`) |
| `RenewCommitLost(h)` | Held -> Held | in flight, `now < pDL`, Match /\ Live; commit happens, reply not seen | DB extended; host learns nothing until `pDL` | `runner/lease.rs:33-40`, `renewal.rs:115-125` (cadence timeout) |
| `RenewRejected(h)` | Held -> Draining | in flight, `now < pDL`, not (Match /\ Live) | `dDL = now+G`; immediate failure, cancel work | `state.rs:89-98`, `coordinate.rs:89`, `runner/lease.rs:40-41`, `renewal.rs:119-121` |
| `RenewErrorLost(h)` | Held -> Draining | in flight, `now < pDL`; transport/store error, DB not committed | `dDL = now+G`; immediate failure, cancel work | `runner/lease.rs:40-41` (any non-`Ok(Ok)` reply), `renewal.rs:123-125` |
| `RenewErrorCommitted(h)` | Held -> Draining | as above, Match /\ Live; DB committed before the error | `lease_until = max(lease_until, now+L)`; `dDL = now+G`; cancel work | as above |
| `RenewTimeout(h)` | Held -> Draining | in flight, `now = pDL` | `dDL = now+G`; cancel work | `runner/lease.rs:33,40-41`, `renewal.rs:115,123-125`, `independent.rs:34` |
| `DrainComplete(h)` | Draining -> Idle | `now < dDL`, work returns complete | `release_fleet`: if Match, `lease_until := 0` | `runner/lease.rs:74-94` (`finish`), `coordinate.rs:44-57` (`release_fleet`) |
| `DrainTimeout(h)` | Draining -> Idle | `now = dDL` | work dropped; lease **not** released; `retEp = dbEpoch` if live and Match | `runner/lease.rs:45-48` (`shutdown_deadline_leases_may_remain`), `independent.rs:34-36` |
| `DrainIncomplete(h)` | Draining -> Idle | `now < dDL`, work returns an incomplete-cleanup error | not released; `retEp` as `DrainTimeout` | `runner/lease.rs:43` (`Ok(Err(e)) if incomplete => return Err(e)`), `independent.rs:43` |
| `WorkDone(h)` | Held -> Idle | work completes normally | renewal joined, then `release_fleet` if Match | `runner/lease.rs:89-93`, `independent.rs:39-41`, `coordinate.rs:44-57` |
| `WorkIncomplete(h)` | Held -> Idle | work returns an incomplete-cleanup error (external cancel, or writer flush failure `runner.rs:367`) | not released; `retEp` as `DrainTimeout` | `runner/lease.rs:56,79-88`, `independent.rs:43`, `runner.rs:367` |
| `Tick` | time +1 | no urgent deadline passed (`hDue`, `pDL`, `dDL`) | `now := now+1` | urgency models the interval, timeout and grace timers in `runner/lease.rs:32-48`, `renewal.rs:104-125` |
| `Terminal` | - | `now = MaxT` | stutter | bounds the model |

## Historical writes and fencing before #271

**Pre-fix findings only.** This section and the historical counterexamples below describe the older unfenced runtime, not current main. #271 added coordinator admission checks and same-transaction locks to guarded page and scope writes; the unfenced configurations remain as controls. The current independent warm runs also obtain fresh owners (#263), unlike the historical retained-owner scenario.

Coordinator-guarded operations (`FencedWriter`): claim, resume, claim_batch(_with_depth), claim_with_depth, manifest creation, seed. Source: `engine/.../fleet/wrapper.rs:38-72` and `130-144` pass `Some(&self.lease)`; `state.rs:89-98` checks the fence; `work.rs:29`, `work/manifest.rs:25`, `work/resume.rs:23` call `fleet::validate`.

Unfenced operations (not a `FleetLease` parameter anywhere on the path): `commit_page`, `commit_page_keeping`, `finish_scope`, `renew_lease` (work-item heartbeat). Source: `engine/.../fleet/wrapper.rs:85-87,89-95,97-111` delegate to `PgStore::commit_page` (`engine/.../postgres/commit.rs:37-60`), whose batch types (`BatchCommit`, `WorkCommit`) carry no coordinator fence. The writer path is also unfenced: `crates/inventory-writer/src/wrapper.rs` (`BufferedFleetStore::commit_page`) forwards to the producer without a fence. The only check on a page commit is the work-item lease (`engine/src/inventory/postgres/commit/validation.rs:7`, `commit/batching.rs:85`): token equal, `state IN(1,2)`, `lease_until > observed_at_ms`. `observed_at_ms` is the host clock (`crates/sweep/src/execution/page.rs:492`, `draining.rs:297`), not the DB clock.

Before the repair, either host phase could submit page writes without a coordinator check. `DrainFenced = FALSE` preserves that historical counterexample; current guarded admission maps to the fenced abstraction.

## Invariants

| name | statement | cfg |
|---|---|---|
| `TypeOK` | variable domains | all |
| `SingleFencedWriter` | at most one host is `FencedWriter` (coordinator-guarded operations) | main |
| `AtMostOneWriter` | at most one host `CanWrite` (page commits accepted: Held hosts plus Draining hosts in grace) | main, overlap, control, reclaim |
| `NoStaleWrite` | every `CanWrite` host holds the current DB epoch | main, overlap, control, reclaim |
| `EpochMonotonic` (PROPERTY) | `[][dbEpoch' >= dbEpoch]_vars` | main |
| `RetainedRespected` | no Held host holds an epoch that a stopped host left live and unreleased, while that lease is still live (intent: `runner/lease.rs:45-48` "retain ownership until expiry", `coordinate.rs:42-43`) | retained |

Liveness ("if a host is alive, someone eventually holds the lease") is not checked; see simplifications.

## TLC results

Run with `TLC_WORKERS=2` on 2026-12-08 (TLC2 2026.12.06). Each PASS run is deterministic in its counts. FAIL runs stop at the first error, and the states counted before the stop vary between runs with multiple workers (the same FAIL config gave 6026/4194, 6935/4804, 6966/4833 and 6208/4321 generated/distinct across four runs of `overlap`; `reclaim` gave 11274/7643, 9462/6416 and 6716/4639). The error depth is also run-dependent for `retained` (5 or 6).

| config | knobs | result | distinct states (generated) | depth |
|---|---|---|---|---|
| `FleetLease.cfg` | L=6 C=2 G=3, DrainFenced=TRUE (abstract), reclaim on | **PASS**, no error | 769159 (2023778) | 28 |
| `FleetLease_control.cfg` | L=6 C=2 G=2, DrainFenced=FALSE, reclaim off | **PASS**, no error | 79897 (164740) | 23 |
| `FleetLease_overlap.cfg` | L=6 C=2 G=3, DrainFenced=FALSE, reclaim off | **FAIL** `AtMostOneWriter` (first error) | 4321 (6208), stopped at first error | 12 |
| `FleetLease_reclaim.cfg` | L=6 C=2 G=2, DrainFenced=FALSE, reclaim on | **FAIL** `AtMostOneWriter` (first error) | 4639 (6716), stopped at first error | 11 |
| `FleetLease_retained.cfg` | L=6 C=2 G=1, DrainFenced=TRUE, reclaim on | **FAIL** `RetainedRespected` (first error) | 43 (47), stopped at first error | 5 |

The state counts grew from the previous version of this model (main 18781 -> 769159 distinct) because the review added the immediate renewal-error, incomplete-return and unfenced-Held transitions.

Counterexample (overlap, condensed; host 1 = A, host 2 = B; grace path):
1. t=1: A `ClaimFresh`, epoch 1, `lease_until` 7.
2. t=3: A `RenewStart`, cadence timeout at t=5. The DB never receives the renewal.
3. t=5: A `RenewTimeout` -> Draining, grace until t=8.
4. t=7: lease expired (7 <= now). B `ClaimFresh`, epoch 2.
5. t=7: A is still Draining (7 < 8), `DrainFenced=FALSE`, so A `CanWrite` with stale epoch 1 while B holds epoch 2 and is `FencedWriter`. Both can write.

Counterexample (reclaim, condensed; no grace overlap, G = C = 2; the violation is Held-phase, not drain):
1. t=0: A `ClaimFresh`, epoch 1, `lease_until` 6.
2. t=2: A's work returns an incomplete-cleanup error (`WorkIncomplete`): lease not released, A Idle.
3. t=5: A `ClaimExisting` (same UUID): Held, epoch 1, expiry still 6, first renewal due at t=7.
4. t=6: lease expired. B `ClaimFresh`, epoch 2, `lease_until` 12.
5. t=6: A is Held (its renewal is not due until t=7) and page commits are unfenced, so A `CanWrite` with epoch 1 while B is `FencedWriter`. Both can write.

Counterexample (retained): A `ClaimFresh` at t=0 (epoch 1, lease 6); A `WorkIncomplete` at t=0 (retEp = 1, Idle, not released); A `ClaimExisting` at t=0 gets Held epoch 1 without extension. `RetainedRespected` fails. The original version of this model also found the grace-expiry path (`DrainTimeout` at t=6 with `lease_until` 7 still live, then `ClaimExisting`).

## Historical findings (pre-#271; see the current boundary above)

1. **Drain window overlaps a new owner; the coordinator does not fence drain-phase commits.**
   - Confirmed in code. A failed renewal (cadence timeout, or a transport error) cancels the work and then waits up to `shutdown_grace` (`runner/lease.rs:40-47`, `independent.rs:34-36`). Page commits during that wait are not coordinator-fenced (`wrapper.rs:85-87`, see "Writes and fencing").
   - Overlap with a new owner is at most `G - C` ticks when timers fire on time (cadence timeout or transport error). Let `s` be the start of the failing renewal. The last committed renewal started at `s - C` at the latest, so the lease expires at `>= s + 2C`. The drain ends at `s + C + G` (timeout) or earlier (error). The overlap is therefore `<= G - C`. The rejection path (DB says the lease is already gone) lets a host drain for `G` after expiry, so overlap can reach `G`. The model does not reach that path without a host stall or a reclaim.
   - Defaults (`budget.rs:38,41`: `shutdown_grace_seconds` 60, `lease_seconds` 120; cadence = 40 s by `lease.rs:59-65`) give `G - C = 20 s`. Validation (`budget.rs:162-166`) bounds each value separately, with no `grace < lease - cadence` check. Allowed values reach `grace` 600 s with `lease` 30 s, i.e. overlap of about 590 s.
   - Mitigation (verified): the per-scope work-item lease (`validation.rs:7`, `lease.rs` CLAIM `state=0 OR lease_until<=now`, token rotates on claim) blocks a new owner from claiming a scope that the old owner still holds, and blocks the old owner's commit after rotation. So same-scope double-writes are prevented without the coordinator. The work-item lease budget is `sweep/src/execution.rs:359-380` = `(attempt_timeout + MAX_RETRY_AFTER 300 s + 1 s) x attempts + backoff + 30 s`. With the limiter defaults (`engine/src/limiter/policy.rs:16-17`: 5 attempts, 30 s) that is roughly 28 minutes, far longer than the 120 s coordinator lease. The production executor config was not checked.
   - Not verified: harm from account-wide, non-scope-keyed state written by a draining owner. I found no concrete data-corruption path.
   - Verdict: **confirmed as a coordinator-fence gap with a bounded overlap, mitigated per scope by work-item leases**. Severity: medium. Not a proven data-corruption bug.

2. **Same-owner reclaim of a retained live lease.** Confirmed.
   - `PgRunner::new` is the only construction site (`fleet/src/service.rs:74`). It generates the owner UUID once (`runner.rs:113`). `service/execution.rs:35-64` loops over jobs and calls `run_parallel(... runner ...)` for each, so one owner UUID serves the whole process.
   - `decide` returns the live fence unchanged for the same owner, with no extension and no contract check beyond equality (`coordinate.rs:113-123`). Retained leases (`shutdown_deadline_leases_may_remain`, `runner/lease.rs:45-48`) are only mapped to codes (`orchestration.rs:215,237`). No consumer blocks the next job. `resume` and `claim_batch` then pass `require` (`fleet.rs:38-41`) because the same owner and epoch are live.
   - Consequence (new, verified in the model): a reclaim near expiry gives a `Held` host an expired lease. Its page commits are unfenced, so it writes alongside a new owner. The `FleetLease_reclaim.cfg` run fails with G = C. This is worse than the original README stated: the violation needs no drain overlap.
   - Limit: same-scope writes are still protected by work-item leases (finding 1). The model treats any concurrent commit as a violation, which is conservative.

3. **Held-phase commits are also unfenced (correction to the old finding 3).** The old text said only the drain path lacks a check and that fenced writes are safe. That is wrong: page commits in `Held` also have no coordinator check (`wrapper.rs:85-87`). Claims are fenced, so a host cannot start new scopes after expiry, but in-flight scopes keep committing until the next renewal rejects (at most `C` after expiry in the model). In production this also follows a host stall, which the model does not represent. `DrainFenced = TRUE` (the hypothetical fix) removes this window.

Verified (no violation) under the abstract fenced configuration `FleetLease.cfg`: `SingleFencedWriter`, `NoStaleWrite`, `EpochMonotonic`, `AtMostOneWriter`, `TypeOK`. Under the historical unfenced controls, `AtMostOneWriter` holds with grace <= cadence and no reclaim (`control`), and fails in the two configs above.

## Simplifications

- Discrete ticks, one DB clock. Host timers are exact tick deadlines (cadence, grace). No clock skew, scheduling jitter, missed-tick behaviour (`MissedTickBehavior::Delay`, `runner/lease/renewal.rs:105`), or host stalls. Stalls are the realistic cause of a rejected renewal; without them, `RenewRejected` is reachable only through same-owner reclaim near expiry (a committed renewal always extends the lease past the next renewal start).
- A renewal is a window `[start, pDL)`. Within it the DB may commit, and the reply may be ok, lost, errored, or rejected. A timeout at `pDL` ends it.
- One account, one contract hash (contract-mismatch branches `coordinate.rs:105-112` and `119-121` are omitted), one work item. Work-item leases are abstracted; `DrainFenced` stands in for the question of whether page commits check the coordinator. Per-scope work-item exclusion is not modelled, so an overlap reported here is an upper bound on harm.
- Fenced claims in the Draining phase (the code allows them while the fence is live) are not modelled; `FencedWriter` requires Held.
- Two hosts. A host crash is equivalent to stopping, which expiry covers.
- Epochs bounded by `MaxEpoch` (ClaimFresh disabled at the bound). Time bounded by `MaxT`.
- `SameOwnerReclaim` toggles `ClaimExisting`, modelling the per-runner owner UUID (`runner.rs:113`, `service.rs:74`).
- Liveness not checked. Time is bounded and the run terminates by stuttering, so "eventually held" is not meaningful here. To check it, use an unbounded fair clock with `WF_vars(Tick)` and `WF_vars(ClaimFresh)`.

## Historical review

Date: 2026-12-08. Reviewer pass over the spec, every cfg, this README, and the Rust source it cites.

Verified:
- Every citation against the cited file. Several line numbers had drifted or pointed to nonexistent lines (`state.rs:146-158`, `state.rs:162-165`, `state.rs:229-238`, `wrapper.rs:108-131`, `coordinate.rs:86-91`, `lease.rs:59-60`, `state.rs:21-24`). Fixed in the README and spec comments.
- Each action against `coordinate.rs`, `state.rs`, `wrapper.rs`, `runner/lease.rs`, `renewal.rs`, `independent.rs`, `runner.rs`, `service.rs`, `budget.rs`, `commit/validation.rs`. Missing code transitions were added: `RenewErrorLost`, `RenewErrorCommitted` (immediate transport/store error before cadence), `DrainIncomplete`, `WorkIncomplete` (incomplete-cleanup return without release).
- Defaults: `lease_seconds` 120, `shutdown_grace_seconds` 60 (`budget.rs:38,41`), so cadence 40 s and the main cfg's 6:2:3 ratio is the default.

Changed:
- `CanWrite` now covers Held-phase page commits. The old definition only covered Draining, which is inconsistent with the code (commits are unfenced in every phase). Under `DrainFenced = TRUE` it equals the old definition; the main-config results were unchanged in kind.
- Main cfg comment: `DrainFenced = TRUE` is a hypothetical fix, not current behaviour. The old README said "all writes fenced", which is not what the code does.
- The `FleetLease_retained.cfg` violation now shows the `WorkIncomplete` path; the grace path is still a violation in the original model.
- Added `FleetLease_reclaim.cfg` (reclaim plus unfenced commits, G = C) to test finding 2's consequence. It fails.
- Corrected finding 3 (Held-phase commits are unfenced too), and clarified that finding 1's bound `G - C` applies to the timer paths only.
- Regenerated all logs with `TLC_WORKERS=2`; removed TLC trace scratch files.

Final TLC results (2 workers):
- `FleetLease.cfg`: PASS, 769159 distinct (2023778 generated), depth 28.
- `FleetLease_control.cfg`: PASS, 79897 distinct (164740 generated), depth 23.
- `FleetLease_overlap.cfg`: FAIL `AtMostOneWriter`, first error at depth 12 (run-dependent counts; 4321 distinct / 6208 generated in the final log).
- `FleetLease_reclaim.cfg`: FAIL `AtMostOneWriter`, first error at depth 11 (run-dependent; 4639 distinct / 6716 generated in the final log).
- `FleetLease_retained.cfg`: FAIL `RetainedRespected`, first error at depth 5 (run-dependent; 43 distinct / 47 generated in the final log).
- `sany FleetLease.tla`: parses with no errors.
