# work_queue lease protocol: TLA+ model

Spec: `WorkQueueLease.tla`. Configs: `WorkQueueLease.cfg` (safety, synchronized clocks),
`WorkQueueLease_skew.cfg` (safety, one worker clock 1 tick ahead),
`WorkQueueLease_live.cfg` (liveness under fairness).

Run with `tlc WorkQueueLease.tla <cfg>` from this directory. `sany WorkQueueLease.tla` parses cleanly.

## Runtime clock parity (finding 1.1)

The PostgreSQL change samples `statement_timestamp()` in the claim statement
for both expiration and the new deadline, and in the resume locking query
for expiration. Set `UseDbClock = TRUE` to model that policy. The model step
is atomic and does not include statement runtime, lock waits, clock steps, or
the interval before the client receives the lease. Renew already uses DB time.
Worker observations, local beliefs, commit/finish validation, and deadlines
written by `PageContinue` still depend on the worker clock or cached lease.
The combined patch retains the caller observation and proposed bound, but PostgreSQL persists the greater of the existing and proposed deadline and returns that stored value on continuation. References below to an unconditional overwrite describe the historical implementation.

| Config | Meaning | Expected result |
|---|---|---|
| `WorkQueueLease.cfg` | DB claim and resume, synchronized | Pass server-live claim/resume and existing safety checks |
| `WorkQueueLease_live.cfg` | DB claim under original fair progress bounds | Pass liveness |
| `WorkQueueLease_dbclock_skew.cfg` | DB claim/resume, one worker +1 tick | Pass both server-clock checks and modeled local-belief check |
| `WorkQueueLease_skew.cfg` | Historical caller-clock claim/resume, one worker +1 tick | Expected local-belief counterexample |
| `WorkQueueLease_historical_replacement.cfg` | Historical policy, independent action check | Expected server-live replacement counterexample |
| `WorkQueueLease_historical_resume.cfg` | Historical policy, independent action check | Expected server-live resume-reset counterexample |

A pass is limited to the configured model: two scopes, two workers, a finite
clock and one positive-skew worker. The server-live properties are stronger
than merely keeping database writes fenced, but do not make client belief or
real-time progress guarantees outside these bounds.

The sections below preserve the original worker-clock findings and review
history. Their descriptions of Claim and Resume refer to the historical
`UseDbClock = FALSE` mode unless otherwise noted.

## Source files read

Paths are under `crates/engine/src/inventory/` unless noted.

- `postgres/lease.rs`: claim CTE (line 14), `claim_rows` (151-175), `deadline` (194-200), `decode` (202-216), `validate` (251-268, SQL 256).
- `postgres/work.rs`: `seed_works` (14-62), `finish` (65-80, SQL 76), `now()` (82-88).
- `postgres/work/seed.rs` (insert SQL 39-53, state CASE at 42), `work/resume.rs` (`resume_sweep` 15-39, `check_leases` 42-66, reset SQL 34), `work/manifest.rs`, `postgres/accounts.rs`.
- `postgres/schema/claim_plans.rs` and `claim_plans/dense.rs` (plan tests only).
- `postgres/summary.rs`: `renew_lease` (30-50, SQL 33-37), `release_lease` (51-68, SQL 56).
- `postgres/schema/shared.rs:27` (work_queue DDL: `state bigint NOT NULL`, no CHECK on state; codes 0/1/2 are by convention).
- `crates/engine/src/inventory/work.rs`: `keep_interval` (244-249), `kept_until` (251-253), `kept_until_from` (255-268).
- Commit side: `postgres/commit.rs` (`commit_page_keeping` 41-48, `advance` 329-347), `commit/queue.rs` (ADVANCE, SQL line 10), `commit/queue/terminal.rs` (ADVANCE 12-24), `commit/queue/terminal/pages.rs` (ADVANCE 8-17), `commit/validation.rs` (LEASE, line 7), `commit/batching.rs` (`validate_leases` 73-97), `commit/batching/input.rs` (`prepare`, 64-80), `commit/batching/leases.rs` (VALIDATE, line 9), `commit/memory_replay.rs` (`admit` 378-401, `publish_memory_shadow` lock at 145), `commit/memory_replay/claims.rs` (CLAIM 9-23, `validate_continuity` 60-97).
- Clock sources of the callers (crates/sweep/src/execution/): `draining.rs:297-303` (`now_ms` = `SystemTime::now()`), `draining/admission.rs:7-21` (`claim_some`), `draining.rs:138` (renew closure), `page.rs:478-493` (`page_commit`, `observed_at_ms: now_ms()?`).
- Fleet (`postgres/fleet/state.rs:14`, `:93`; `fleet/coordinate.rs`): fleet lease uses `clock_timestamp()`.

## State encoding

`work_queue.state` takes codes 0, 1, 2 (verified: no other state literal is written by the engine):

| code | name    | meaning                                                                 | evidence |
|------|---------|-------------------------------------------------------------------------|----------|
| 0    | Pending | claimable when unleased                                                 | `lease.rs:14` claim eligibility `state=0`; `summary.rs:56` release sets 0; `seed.rs:42` inserts 0 |
| 1    | Leased  | claimed; `lease_until` is the deadline                                  | `lease.rs:14` `state=1 AND lease_until<=$2`; `lease.rs:14` SET state=1 |
| 2    | Done    | terminal; `lease_until=0`; token cleared on a page done, kept on finish  | `postgres/work.rs:76`, `commit/queue.rs:10`, `commit/queue/terminal/pages.rs:15-16`, `commit/queue/terminal.rs:20` |

Other variables: `generation`, `authority_generation`, `lease_until`, `token` (0 = NULL), the
worker's in-memory lease copy (`hl`: its generation, token, the `lease_until` it was handed, and
its observed time), the database clock, and a history variable `cgen` (generation at completion).

## Transitions

Guards describe the SQL `WHERE` or the Rust check. Effects describe the stored change.

| From -> To | Action | Trigger / guard | Effect | Source |
|---|---|---|---|---|
| 0 -> 1 or 1 -> 1 (expired) | `Claim(w,i)` | state 0, or state 1 with `lease_until <= now`, where `now` is the claimer's clock; worker holds nothing | gen+1, agen=gen, lease_until=now+lease, token kept | `lease.rs:14` CLAIM; `lease.rs:92,121` deadline; `lease.rs:151-175`; `lease.rs:202-216` |
| 1 (held) | `Observe(w)` | worker holds lease | records observed_at from worker clock | `page.rs:478-493` (`observed_at_ms` at commit build); checked at `commit/validation.rs:7`, `commit/batching/leases.rs:9` |
| 1 -> 1 | `Renew(w)` | fence (state 1, gen, token) and `lease_until > DB now`; the worker copy is not updated | lease_until = GREATEST(lease_until, DB now + lease) | `summary.rs:30-50` (SQL 33-37) |
| 1 -> 1 | `PageContinue(w)` | commit validation; non-terminal page with keep bound | token+1, lease_until = `KeptUntil(w)` = max(obs+lease, W+1), W = the worker's copy of lease_until; the stored value overwrites the DB value | `postgres/commit.rs:329-347`; `commit/queue.rs:10` (SET lease_until = COALESCE($8,0)); `inventory/work.rs:251-253` reads `page.lease.lease_until_ms` |
| 1 -> 0 | `PageRequeue(w)` | commit validation; non-terminal page, no keep bound | state 0, token = next token (abstracted as +1), lease_until=0 | `commit/queue.rs:10` (`CASE WHEN $8 IS NULL THEN 0`) |
| 1 -> 2 | `PageDone(w)` | commit validation; page done, or continuation digest repeated | state 2, token NULL, lease_until 0 | `commit/queue.rs:10` (`repeated OR $5`); `pages.rs:15-16`; `terminal.rs:20`. Outcome is `partial` on a repeated digest (not modelled) |
| 1 -> 2 | `Finish(w)` | `lease::validate` (state IN(1,2), gen, agen, `lease_until > observed_at`, token) | state 2, lease_until 0, token retained | `postgres/work.rs:76`; `commit/batching.rs:86-91` |
| 1 -> 0 | `Release(w)` | fence (state 1, gen, token); no deadline check; authority_generation not written | state 0, gen+1, lease_until 0 | `summary.rs:51-68` (SQL 56) |
| (worker-local) | `Abandon(w)` | fence broken, or DB deadline passed | worker drops its copy; no SQL | modelling choice (worker gives up on StaleLease) |
| any leased -> 0 | `ResumeAll` | every state-1 row has `lease_until <= r` and gen < cap, where r is the resumer's clock; at least one state 0/1 row | all state-1 rows: state 0, gen+1, lease_until 0 | `work/resume.rs:15-39`; `check_leases` 42-66; the check runs at `resume.rs:33` with `now()` = the resumer's `SystemTime` (`postgres/work.rs:82-88`) |
| clock | `Tick` | clock < MaxTime | clock+1 | model only |

Seed (`work/seed.rs:24-66`) is modelled as `Init` (all rows state 0, gen 0, lease_until 0, token
NULL). Seeding also happens mid-sweep for children (`commit/queue.rs` `children` calls
`seed::insert`), which the fixed item set does not model. The region-unavailable branch that seeds
state 2 is not modelled.

Fence predicate used by renew, release, commit and finish (`FenceOK`): state 1, generation equal,
authority_generation equal to generation, token equal (`lease.rs:256`, `commit/validation.rs:7`,
`commit/batching/leases.rs:9`, `summary.rs:33-37`; release at `summary.rs:56` omits the agen
check, which is implied while state is 1). Commit additionally requires `lease_until > observed_at`
(`commit/validation.rs:7`).

Verified equivalence: the Rust fences test `state IN(1,2)` (`lease.rs:256`,
`commit/validation.rs:7`, `commit/batching/leases.rs:9`), while the model tests state 1. This is
the same thing because a Done row always has `lease_until = 0` and every such check requires
`lease_until > t` with `t >= 0`. Finish observations are rejected if negative
(`commit/batching/input.rs:74` calls `ScopeFinish::validate`, `batch/work.rs:23`), and page
observations are rejected too (`page_admission.rs:31`; I did not trace every page-commit entry point to it).

Memory replay (`commit/memory_replay/claims.rs:9-23`) is not modelled as an action. It runs only
inside `publish_memory_shadow`, which takes the exclusive advisory lock 14 (`memory_replay.rs:145`)
and then `admit`, which requires the sweep and account to be fresh, with no existing rows
(`memory_replay.rs:378-401`). Its state-1 branch does not compare the generation (`claims.rs:20-21`).
That is safe only because no other worker can exist during the transaction. The model excludes it
for that reason.

## Invariants and properties checked

Invariants: `TypeOK`, `AuthorityFenced` (state 1 implies agen = gen), `HeldConsistent` (a
worker never holds a generation the row has not reached), `DoneFinal` (a Done scope keeps the
generation that completed it), `AtMostOneFencedHolder` (at most one worker passes the DB fence
on a scope), `NoTwoBelievedLiveLeases` (no two workers both believe they hold an unexpired
lease on one scope, each judged by its own clock).

Properties (temporal): `TerminalAbsorbing` (state 2 and its generation never change),
`GenerationMonotone`, and liveness `EventuallyAllDone` (every scope eventually reaches state 2)
under weak fairness of Claim, Observe, WorkerCommit and Abandon for every worker.

Non-vacuity (scratch probes, not kept in this directory):

- `AtMostOneFencedHolder`: a negated probe ("never two workers pass the fence at once") is violated
  at depth 4, so its antecedent is reachable. Removing the generation test from `FenceOK` (a mutant)
  violates `AtMostOneFencedHolder` at depth 6, so the generation fence is what enforces it.
- `NoTwoBelievedLiveLeases`: violated under skew (see the finding below).
- `DoneFinal`, `TerminalAbsorbing`: Done is reached, since `EventuallyAllDone` holds in the live run.
- `AuthorityFenced`, `HeldConsistent`: their antecedents are reached in every run.

## TLC results

All runs use `TLC_WORKERS=2` on the final spec. Only comment lines changed after the larger run
(see the Review section).

| Config | Constants | Result | Distinct states | Generated | Depth |
|---|---|---|---|---|---|
| `WorkQueueLease.cfg` (safety, clocks agree) | Items {1,2}, Workers {1,2}, Lease 2, MaxTime 3, MaxGen 2, MaxTok 1 | **PASS** (all invariants and properties) | 237,804 | 956,216 | 20 |
| same constants, MaxTime 4, MaxGen 3, MaxTok 2 (scratch cfg) | larger bound | **PASS** | 9,745,699 | 41,177,881 | 29 |
| `WorkQueueLease_skew.cfg` (SkewAmt 1) | as base, worker 2 clock +1 | **FAIL: `NoTwoBelievedLiveLeases`**; shortest counterexample 4 states (the earlier 9-state trace was not the shortest) | (stopped at first violation) | 115 (this run) | 5 |
| `WorkQueueLease_skew.cfg` with `INVARIANTS` = `AtMostOneFencedHolder` only (scratch cfg) | as skew | **PASS** | 203,622 | 877,576 | 20 |
| `WorkQueueLease_live.cfg` (liveness, MaxGen 4, no Release/Resume) | as base, MaxGen 4 | **PASS** `EventuallyAllDone` | 241,520 | 881,200 | 21 |

Runtimes: base about 10 s, larger run 10 min 25 s, skew under 2 s, live about 45 s.

## Finding: lease exclusion depends on synchronized clocks

Confirmed. The claim's reclaim test and new deadline use the claimer's wall clock, not the
database clock, while renew uses the database clock.

Counterexample (SkewAmt 1, worker 2 ahead by one tick), 4 states:

1. Clock 0. Worker 1 claims item 1: gen 1, lease_until 2.
2. Clock advances to 1. The DB still shows the lease live (2 > 1).
3. Worker 2 claims item 1 with its own clock at 2: `lease_until (2) <= now (2)` passes, so gen 2,
   lease_until 4.
4. Worker 1 believes it holds a live lease (2 > its clock 1). Worker 2 believes it holds one (4 > its clock 2).

Code evidence:

- Eligibility and deadline use the caller's `now_ms`: `lease.rs:14` (`lease_until<=$2`), `lease.rs:92,121` (`deadline(now_ms, lease_ms)`).
- Where `$2` comes from: `claim_some` (`crates/sweep/src/execution/draining/admission.rs:14`) calls `now_ms()` (`draining.rs:297-303`), which is `SystemTime::now()` since the Unix epoch. It is not read from the database. The store wrappers pass `now_ms` through unchanged (`crates/inventory-writer/src/wrapper.rs:53-81`, `inventory/store_api.rs:44-71`, `postgres/projection_api.rs:65-94`).
- Renew uses the database clock (`summary.rs:33-37`, `clock_timestamp()`), so the same row is tested against two clocks.
- Commit validation compares the stored deadline with the holder's `observed_at_ms` (`commit/validation.rs:7`, `commit/batching/leases.rs:9`), which is also the holder's `SystemTime` (`page.rs:478-493`).
- The deadlines themselves come from three clocks: claims (claimer's `SystemTime`), renew (DB clock), and continuation (holder's `SystemTime` through `kept_until`, `queue.rs:10`). The fleet lease uses the DB clock (`fleet/state.rs:14`).

Other guards, checked:

- The row lock (`FOR UPDATE SKIP LOCKED`, `lease.rs:14`) only serializes concurrent transactions. A committed live lease is an ordinary row to the next claim.
- The fleet guard (`lease.rs:135-149` via `authorize`; `fleet/state.rs:14`, `:93`) uses the DB clock, but it fences one account coordinator, not the scope claims of workers under that coordinator. The unguarded paths (`lease.rs:42`, `:52`, `:110`) do not check the fleet at all.
- The generation fence stops two holders from committing or renewing. It does not stop two holders from working in parallel until one of them renews or commits.

So the reclaim is not prevented, and the finding is confirmed. The impact is a window of duplicate work, not a DB safety violation: `AtMostOneFencedHolder` holds under skew (see the Invariants section). The reclaiming claimer's clock is what matters. The holder's own clock does not gate the reclaim.

The same mismatch applies to resume. `resume.rs:33` checks `lease_until > now()`, where `now()` is the resumer's `SystemTime` (`postgres/work.rs:82-88`). A resumer whose clock runs fast can reset (state 0, gen+1) leases that are still live by DB time. The earlier README said resume used the DB clock. That was wrong. The model now lets `ResumeAll` use either clock.

Second finding (new, model-checked): a continuation can shorten a deadline that a renew just extended. `PageContinue` stores `max(obs+lease, W+1)`, where W is the worker's copy of lease_until, not the renewed DB value (`queue.rs:10` overwrites with `$8`). Trace at SkewAmt 0 and Lease 2 (probe): tick to 1, claim at clock 1 (until 3), tick to 2, observe at 2, renew at 2 (DB 4), tick to 3, renew at 3 (DB 5), continue with obs 2 gives max(2+2, 3+1) = 4, so the DB value drops from 5 to 4. The generation is unchanged and no invariant is violated. It is a deadline shortening, not a duplicate-holder bug. The probe also shows it at Lease 3.

Suggested mitigation, checked in the model only: take the claim's eligibility test and deadline from the DB clock (`clock` in `Claim`). In a mutant of the spec, `NoTwoBelievedLiveLeases` then passes at SkewAmt 1, and all other invariants and properties pass too (1,095,536 generated, 246,506 distinct, depth 21). The Rust change is not implemented or tested. A DB-clock claim would touch `lease.rs:14` (candidate predicate) and the deadline at `lease.rs:92,121`. The resume path (`resume.rs:33`) and the holder's commit comparison (`commit/validation.rs:7`) would need the same treatment, and the model does not cover them. The fleet already uses `clock_timestamp()` (`fleet/state.rs:14`), so the DB clock is an existing convention here.

## Non-violations reviewed

- Commit validation uses the observation time, not the commit time (`commit/validation.rs:7`). A holder
  observed before `lease_until` can still commit after the deadline, provided no one has
  reclaimed the row. The generation fence keeps this safe. The model reproduces this behaviour.
- Generation saturation: at `i64::MAX`, the claim SET uses `+0` (`lease.rs:14`), so generation
  would not advance. `decode` (`lease.rs:202-205`) rejects `previous_generation = MAX` before the
  transaction commits, so the claim rolls back. Release's `checked_add` (`summary.rs:52-55`) and
  `check_leases` (`resume.rs:57-59`) fail the same way. Safe, and unreachable in practice. The model
  caps generation at `MaxGen` as a stand-in.
- Done is absorbing. Claim requires state 0 or 1, renew and release require state 1, and resume
  touches only state 1. So `TerminalAbsorbing` and `DoneFinal` follow from the code.

## Simplifications and abstractions

- One lease per worker. The real `claim_batch` can hold several leases at once.
- Each claim, renew, commit and release is atomic. This matches one SQL statement or one
  transaction holding `FOR UPDATE`. Interleavings of distinct workers and clock ticks are explicit.
- Token is a small integer (0 = NULL) and `MaxTok` bounds continuations. The real token is a digest,
  and `PageRequeue` abstracts the new token as +1.
- `PageContinue`, `PageRequeue` and `PageDone` are enabled on any commit. The code chooses between
  them by `page.done`, the keep bound, and the repeated digest (`queue.rs:10`). The model is a superset.
- `authority_complete`, `last_complete` (scheduling order), `scope_outcomes`, and sweep completion
  accounting (`completion/authorities.rs`) are not modelled. Completeness of the sweep is not verified.
- Fleet and account guards (`fleet/*`, `accounts.rs`) are omitted. Their clock is the DB clock, and they
  do not exclude workers under one coordinator from each other.
- Memory replay (see the Transitions section) is excluded because of its exclusive, fresh-sweep precondition.
- The region-unavailable seed (state 2 at insert) and children seeded mid-sweep are not modelled;
  all items exist from `Init`.
- Worker crash is modelled as stalling. Liveness uses fair workers, so it does not cover crashes.
- Release and Resume are excluded from the liveness variant. They let an adversary drive
  generation to the finite cap, which would falsify liveness for a modelling reason only.
- Clock skew is one-sided and applies to one worker. `ResumeAll` takes its clock from the database
  or from the skewed clock, which stands in for a resumer on a skewed host.
- Non-vacuity is checked by the probes listed in the Invariants section, not by a systematic mutation study.

## Review (2026-12-08)

Reviewer pass on this model against the Rust source. I read every `.tla`, `.cfg` and this README,
then the Rust SQL and callers listed under Source files, and re-checked each action's guard and
effect against the cited line.

What I verified:

- Citations. Most line numbers were right. Corrected in this file: `summary.rs:51` to 56 (release SQL),
  `postgres/work.rs` does not contain `kept_until` (it is in `crates/engine/src/inventory/work.rs`),
  `pages.rs:15-20` to 15-16, `seed.rs:41-52` to 24-66 (state CASE at 42), `commit.rs:329-345` to 329-347,
  `work.rs:251-267` to `inventory/work.rs:251-268`, and `batching.rs:87` to `batching.rs:86-91`
  (with the finish validate in `input.rs:74`). Observation timestamps come from `page.rs:478-493`, not from the check.
- Guards and effects of Claim, Renew, Release, Finish, PageRequeue, PageDone and ResumeAll match the SQL,
  except as corrected below.
- Config constants and fairness match the README. `CHECK_DEADLOCK FALSE` is set on every cfg, which is needed
  because the spec stops at MaxTime.

What I changed in the model (`WorkQueueLease.tla`):

1. `PageContinue` now uses `KeptUntil(w)`, which reads the worker's copy `hl[w].until`, as
   `inventory/work.rs:251-252` does. The previous version read the DB value, which is wrong. The stored
   value overwrites lease_until, so it can shorten a renewed deadline (see the second finding). No TLC
   state count changed at Lease 2: the DB-based formula gives the same counts on the base and skew configs
   (956,216 / 237,804 and 877,576 / 203,622). I did not establish why the counts match.
2. `ResumeAll` checks `lease_until <= r` for r in {DB clock, skewed clock} (`resume.rs:33` uses the
   resumer's `SystemTime`). The previous version used only the DB clock. Reverting this one change
   restores the earlier skew-only count (744,134 / 196,556). The counts therefore change because of this fix.
3. Comments on `ClockOf`, `KeptUntil` and `ResumeAt` now name their sources.

The skew counterexample is now the 4-state trace. The earlier 9-state trace was not the shortest.

Final TLC results per config (on the final spec):

- `WorkQueueLease.cfg`: PASS. 956,216 generated, 237,804 distinct, depth 20 (matches the earlier run).
- Larger scratch cfg (MaxTime 4, MaxGen 3, MaxTok 2): PASS. 41,177,881 generated, 9,745,699 distinct, depth 29.
  This run was on the spec before the comment-only edits; the semantics were the same, and I did not re-run it.
- `WorkQueueLease_skew.cfg`: FAIL `NoTwoBelievedLiveLeases`. Counterexample of 4 states.
- Skew with `AtMostOneFencedHolder` only (scratch cfg): PASS. 877,576 generated, 203,622 distinct, depth 20
  (was 744,134 / 196,556 before the resume-clock fix).
- `WorkQueueLease_live.cfg`: PASS `EventuallyAllDone`. 881,200 generated, 241,520 distinct, depth 21.
- `sany WorkQueueLease.tla`: parses cleanly.

## Notes

- `TerminalAbsorbing` and `GenerationMonotone` are checked as temporal PROPERTIES, so their
  checking is slower than the state invariants.
- TLC trace files written by the failing skew runs were removed from this directory.
- Probe copies and scratch cfgs were kept outside this directory.
