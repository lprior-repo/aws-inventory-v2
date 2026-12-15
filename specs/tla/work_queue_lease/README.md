# work_queue lease protocol: TLA+ model

Spec: `WorkQueueLease.tla`. Configs: `WorkQueueLease.cfg` (safety, synchronized clocks),
`WorkQueueLease_skew.cfg` (safety, one worker clock 1 tick ahead),
`WorkQueueLease_live.cfg` (liveness under fairness).

Run with `tlc WorkQueueLease.tla <cfg>` from this directory. `sany WorkQueueLease.tla` parses cleanly.

## Runtime clock parity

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

- `postgres/lease.rs` contains the claim statement, `claim_rows`, `decode` and `validate`.
- `postgres/work.rs`: `seed_works` (14-62), `finish` (65-80, SQL 76), `now()` (82-88).
- `postgres/work/seed.rs` (insert SQL 39-53, state CASE at 42), `work/resume.rs` (`resume_sweep` 15-39, `check_leases` 42-66, reset SQL 34), `work/manifest.rs`, `postgres/accounts.rs`.
- `postgres/schema/claim_plans.rs`, `claim_plans/dense.rs` and `claim_plans/property.rs` exercise actual claim plans and row selection.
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
| 0    | Pending | claimable when unleased                                                 | `lease.rs` claim eligibility `state=0`; `summary.rs:56` release sets 0; `seed.rs:42` inserts 0 |
| 1    | Leased  | claimed; `lease_until` is the deadline                                  | `lease.rs` `state=1 AND lease_until <= statement time`; `lease.rs` SET state=1 |
| 2    | Done    | terminal; `lease_until=0`; token cleared on a page done, kept on finish  | `postgres/work.rs:76`, `commit/queue.rs:10`, `commit/queue/terminal/pages.rs:15-16`, `commit/queue/terminal.rs:20` |

Other variables: `generation`, `authority_generation`, `lease_until`, `token` (0 = NULL), the
worker's in-memory lease copy (`hl`: its generation, token, the `lease_until` it was handed, and
its observed time), the database clock, and a history variable `cgen` (generation at completion).

## Transitions

Guards describe the SQL `WHERE` or the Rust check. Effects describe the stored change.

| From -> To | Action | Trigger / guard | Effect | Source |
|---|---|---|---|---|
| 0 -> 1 or 1 -> 1 (expired) | `Claim(w,i)` | `ClaimCandidate(w,i)` and worker holds nothing, generation below cap | gen+1, agen=gen, lease_until=statement time+lease, token kept | `lease.rs` claim_query! and decode |
| 1 (held) | `Observe(w)` | worker holds lease | records observed_at from worker clock | `page.rs:478-493` (`observed_at_ms` at commit build); checked at `commit/validation.rs:7`, `commit/batching/leases.rs:9` |
| 1 -> 1 | `Renew(w)` | fence (state 1, gen, token) and `lease_until > DB now`; the worker copy is not updated | lease_until = GREATEST(lease_until, DB now + lease) | `summary.rs:30-50` (SQL 33-37) |
| 1 -> 1 | `PageContinue(w)` | commit validated with a continuation bound | token+1, store and return `PersistedUntil(w)`, the maximum of the existing and proposed deadlines | `commit/queue.rs` ADVANCE |
| 1 -> 0 | `PageRequeue(w)` | commit validation; non-terminal page, no keep bound | state 0, token = next token (abstracted as +1), lease_until=0 | `commit/queue.rs:10` (`CASE WHEN $8 IS NULL THEN 0`) |
| 1 -> 2 | `PageDone(w)` | commit validation; page done, or continuation digest repeated | state 2, token NULL, lease_until 0 | `commit/queue.rs:10` (`repeated OR $5`); `pages.rs:15-16`; `terminal.rs:20`. Outcome is `partial` on a repeated digest (not modelled) |
| 1 -> 2 | `Finish(w)` | `lease::validate` (state IN(1,2), gen, agen, `lease_until > observed_at`, token) | state 2, lease_until 0, token retained | `postgres/work.rs:76`; `commit/batching.rs:86-91` |
| 1 -> 0 | `Release(w)` | fence (state 1, gen, token); no deadline check; authority_generation not written | state 0, gen+1, lease_until 0 | `summary.rs:51-68` (SQL 56) |
| (worker-local) | `Abandon(w)` | fence broken, or DB deadline passed | worker drops its copy; no SQL | modelling choice (worker gives up on StaleLease) |
| any leased -> 0 | `ResumeAll` | pending or leased work exists, every lease has expired by statement time and can advance generation | all leased rows become pending at gen+1 with deadline 0 | `work/resume.rs` check_leases |
| clock | `Tick` | clock < MaxTime | clock+1 | model only |

Seed (`work/seed.rs:24-66`) is modelled as `Init` (all rows state 0, gen 0, lease_until 0, token
NULL). Seeding also happens mid-sweep for children (`commit/queue.rs` `children` calls
`seed::insert`), which the fixed item set does not model. The region-unavailable branch that seeds
state 2 is not modelled.

Fence predicate used by renew, release, commit and finish (`FenceOK`): state 1, generation equal,
authority_generation equal to generation, token equal (`lease.rs validate`, `commit/validation.rs:7`,
`commit/batching/leases.rs:9`, `summary.rs:33-37`; release at `summary.rs:56` omits the agen
check, which is implied while state is 1). Commit additionally requires `lease_until > observed_at`
(`commit/validation.rs:7`).

Verified equivalence: the Rust fences test `state IN(1,2)` (`lease.rs validate`,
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

## Candidate selection and verification

The claim statement in `postgres/lease.rs` considers pending and expired
rows together. It orders by last completion, key digest and full key
and skips rows locked by another transaction. The server clock provides
one expiration boundary for all candidates.

`ClaimSetExact` characterizes the excluded items independently as done
rows and leases whose deadlines are strictly in the future. The strict
expiry mutant misses a lease at the exact deadline. The model abstracts
SQL ordering and locks. PostgreSQL tests exercise priority, dense and
sparse queues, mixed states and independently locked rows.

Run `scripts/verify-tla.sh specs/tla/work_queue_lease`. With the supplied
bounds, the base and DB-clock skew configurations each explored 237,804
distinct states, continuation skew explored 203,622 and fair progress
explored 241,520. The strict-expiry mutant and all three historical
clock configurations produced the registered violations.

## Historical clock counterexample

With `UseDbClock = FALSE`, worker 1 claims an item at tick 0 until tick 2.
At database tick 1, a worker whose clock is one tick ahead sees the item
as expired and reclaims it. Both workers then believe they hold a live
lease. The historical replacement and resume configurations isolate
these two ways a client clock can displace a server-live lease.

The current collector uses the database clock for claim and resume.
Observations still use the worker clock. On continuation, PostgreSQL
takes the greater of the existing deadline and the worker proposal,
and returns the persisted deadline. A stale worker copy therefore cannot
shorten a concurrent renewal.

## Non-violations reviewed

- Commit validation uses the observation time, not the commit time (`commit/validation.rs:7`). A holder
  observed before `lease_until` can still commit after the deadline, provided no one has
  reclaimed the row. The generation fence keeps this safe. The model reproduces this behaviour.
- Generation saturation: at `i64::MAX`, the claim SET uses `+0` (`lease.rs`), so generation
  would not advance. `decode` (`lease.rs decode`) rejects `previous_generation = MAX` before the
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

## Historical review (2026-12-08)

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
