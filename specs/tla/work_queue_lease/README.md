# work_queue lease protocol: TLA+ model

Spec: `WorkQueueLease.tla`. Configs: `WorkQueueLease.cfg` (safety, synchronized clocks),
`WorkQueueLease_skew.cfg` (safety, one worker clock 1 tick ahead),
`WorkQueueLease_live.cfg` (liveness under fairness).

Run with `tlc WorkQueueLease.tla <cfg>` from this directory. `sany WorkQueueLease.tla` parses cleanly.

## Source files read

- `crates/engine/src/inventory/postgres/lease.rs` (claim CTE, validate, decode, `active`)
- `crates/engine/src/inventory/postgres/work.rs` (`finish`, `kept_until`, `keep_interval`)
- `crates/engine/src/inventory/postgres/work/seed.rs`, `work/resume.rs`, `work/manifest.rs`
- `crates/engine/src/inventory/postgres/schema/claim_plans.rs` and `claim_plans/dense.rs` (plan tests only; no semantics beyond CLAIM)
- `crates/engine/src/inventory/postgres/accounts.rs`, `summary.rs` (renew, release)
- `crates/engine/src/inventory/postgres/schema/shared.rs:27` (work_queue DDL)
- Also read for commit-side transitions: `commit.rs` (advance/finish), `commit/queue.rs`,
  `commit/queue/terminal.rs`, `commit/queue/terminal/pages.rs`, `commit/validation.rs`,
  `commit/batching/leases.rs`, `commit/batching.rs`, `commit/memory_replay/claims.rs`,
  `completion/authorities.rs`, `memory_sweep/store.rs`.

## State encoding

`work_queue.state` takes codes 0, 1, 2 (the SQL literals are used directly):

| code | name    | meaning                                                                 | evidence |
|------|---------|-------------------------------------------------------------------------|----------|
| 0    | Pending | claimable when unleased                                                 | `lease.rs:14` claim eligibility `state=0`; `summary.rs:51` release sets 0; `seed.rs:41` inserts 0 |
| 1    | Leased  | claimed; `lease_until` is the deadline                                  | `lease.rs:14` `state=1 AND lease_until<=...`; `lease.rs:14` SET state=1 |
| 2    | Done    | terminal; `lease_until=0`, token cleared on a done page                 | `work.rs:76`, `commit/queue.rs:10`, `commit/queue/terminal/pages.rs:15`, `commit/queue/terminal.rs:20` |

Other variables: `generation`, `authority_generation`, `lease_until`, `token` (0 = NULL),
the worker's in-memory lease copy (`hl`, including its observed time), the database clock,
and a history variable `cgen` (generation at completion).

## Transitions

Guards describe the SQL `WHERE` or the Rust check. Effects describe the stored change.

| From -> To | Action | Trigger / guard | Effect | Source |
|---|---|---|---|---|
| 0 -> 1 or 1 -> 1 (expired) | `Claim(w,i)` | state 0, or state 1 with `lease_until <= worker now`; worker holds nothing | gen+1, agen=gen, lease_until=now+lease, token kept | `lease.rs:14` CLAIM; `lease.rs:151-175` claim_rows; `lease.rs:202-216` decode |
| 1 (held) | `Observe(w)` | worker holds lease | records observed_at from worker clock | `commit/validation.rs:7`, `batching/leases.rs:9` (observed_at is the check time) |
| 1 -> 1 | `Renew(w)` | fence (state 1, gen, token) and `lease_until > DB now` | lease_until = GREATEST(lease_until, DB now + lease) | `summary.rs:30-50` (SQL at 33-37) |
| 1 -> 1 | `PageContinue(w)` | commit validation; non-terminal page with keep bound | token+1, lease_until = max(obs+lease, current+1) | `commit.rs:329-345`; `commit/queue.rs:10`; `work.rs:251-267` kept_until |
| 1 -> 0 | `PageRequeue(w)` | commit validation; non-terminal page, no keep bound | state 0, token+1, lease_until=0 | `commit/queue.rs:10` (CASE WHEN $8 IS NULL THEN 0) |
| 1 -> 2 | `PageDone(w)` | commit validation; terminal page | state 2, token NULL, lease_until 0, complete outcome | `commit/queue.rs:10` done branch; `commit/queue/terminal/pages.rs:15-20`; `commit/queue/terminal.rs:20` |
| 1 -> 2 | `Finish(w)` | lease::validate on Item::Finish | state 2, lease_until 0, token retained | `work.rs:76`; `commit/batching.rs:87` |
| 1 -> 0 | `Release(w)` | fence (state 1, gen, token); no deadline check | state 0, gen+1, lease_until 0 | `summary.rs:51-68` (SQL at 56) |
| (worker-local) | `Abandon(w)` | fence broken, or DB deadline passed | worker drops its copy; no SQL | modelling choice (worker gives up on StaleLease) |
| any leased -> 0 | `ResumeAll` | every state-1 row has `lease_until <= now`; at least one state 0/1 row | all state-1 rows: state 0, gen+1, lease_until 0 | `work/resume.rs:15-39`; `check_leases` at `resume.rs:42-66` |
| clock | `Tick` | clock < MaxTime | clock+1 | model only |

Seed (`work/seed.rs:41-52`) is modelled as `Init` (all rows state 0, gen 0). The region-unavailable
branch that seeds state 2 is not modelled.

Fence predicate used by renew, release, commit and finish (`FenceOK`): state 1, generation equal,
authority_generation equal to generation, token equal (`lease.rs:256`, `validation.rs:7`,
`batching/leases.rs:9`, `summary.rs:33-37`, `summary.rs:56`). Commit additionally requires
`lease_until > observed_at` (`validation.rs:7`).

## Invariants and properties checked

Invariants: `TypeOK`, `AuthorityFenced` (state 1 implies agen = gen), `HeldConsistent` (a
worker never holds a generation the row has not reached), `DoneFinal` (a Done scope keeps the
generation that completed it), `AtMostOneFencedHolder` (at most one worker passes the DB fence
on a scope), `NoTwoBelievedLiveLeases` (no two workers both believe they hold an unexpired
lease on one scope, each judged by its own clock).

Properties (temporal): `TerminalAbsorbing` (state 2 and its generation never change),
`GenerationMonotone`, and liveness `EventuallyAllDone` (every scope eventually reaches state 2)
under weak fairness of Claim, Observe, WorkerCommit and Abandon for every worker.

## TLC results

| Config | Constants | Result | Distinct states | Generated | Depth |
|---|---|---|---|---|---|
| `WorkQueueLease.cfg` (safety, clocks agree) | Items {1,2}, Workers {1,2}, Lease 2, MaxTime 3, MaxGen 2, MaxTok 1 | **PASS** (all invariants and properties) | 237,804 | 956,216 | 20 |
| same constants, MaxTime 4, MaxGen 3, MaxTok 2 | larger bound | **PASS** | 9,745,699 | 41,177,881 | 29 |
| `WorkQueueLease_skew.cfg` (SkewAmt 1) | as base, worker 2 clock +1 | **FAIL: `NoTwoBelievedLiveLeases`** (depth 9) | (stopped early) | 1,085 | 9 |
| `WorkQueueLease_skew.cfg`, invariants `AtMostOneFencedHolder` only | as skew | **PASS** | 196,556 | 744,134 | 20 |
| `WorkQueueLease_live.cfg` (liveness, MaxGen 4, no Release/Resume) | as base, MaxGen 4 | **PASS** `EventuallyAllDone` | 241,520 | 881,200 | 21 |

The skew run runs in 2 seconds. The larger base run runs in about 40 seconds. The liveness
run runs in about 15 seconds.

## Finding: lease exclusion depends on synchronized worker clocks

Counterexample (SkewAmt 1, worker 2 ahead by one tick), 9 states:

1. Clock 0, nothing leased. Clock advances to 2.
2. Worker 1 claims item 1 at DB clock 2: gen 1, lease_until 4.
3. Clock advances to 3. The DB still shows the lease live (4 > 3).
4. Worker 2 claims item 1 with its own clock at 4. `CLAIM` tests `lease_until <= now` with the
   caller's `now_ms`, so 4 <= 4 passes: gen 2, lease_until 6.
5. Worker 1 believes it holds a live lease (4 > its clock 3). Worker 2 believes it holds one (6 > its clock 4).

Why this is in the code: the claim eligibility test and the new deadline use the caller-supplied
`now_ms` (`lease.rs:92,121`, `lease.rs:14`). The Postgres renew uses the database clock
(`summary.rs:33-37`, `clock_timestamp()`). Commit validation compares `lease_until` against the
caller's `observed_at_ms` (`validation.rs:7`). Resume uses the resumer's `now()` (`resume.rs:33`).
The in-memory `renew_lease` also uses `SystemTime` (`memory_sweep/store.rs:125-132`). So the lease
deadlines are written with one clock and tested against another.

Impact as modelled: safety of the DB state is preserved. `AtMostOneFencedHolder` holds under
skew, because the stale holder's renew, release, commit and finish fail on the generation check.
The cost is a window of duplicate work: a worker that still holds a live lease by DB time can
be superseded and continues external work until its next renew or commit fails. The required skew
is only the gap between worker clocks, so this is plausible without NTP discipline across hosts.

Suggested mitigation (not verified against the codebase): take the claim and renew timestamp from
one clock source, for example `clock_timestamp()` inside the claim CTE, or ensure all lease
arithmetic uses the database clock.

## Non-violations reviewed

- Commit validation uses the observation time, not the commit time (`validation.rs:7`). A holder
  observed before `lease_until` can still commit after the deadline, provided no one has
  reclaimed the row. The generation fence keeps this safe. The model reproduces this behaviour.
- Generation saturation: at `i64::MAX`, the claim SET uses `+0` (`lease.rs:14`), so generation
  would not advance. `decode` (`lease.rs:202-205`) rejects `previous_generation = MAX` before the
  transaction commits, so the claim rolls back. Safe, and unreachable in practice. The model caps
  generation at `MaxGen` as a stand-in.

## Simplifications and abstractions

- One lease per worker. The real `claim_batch` can hold several leases at once.
- Each claim, renew, commit and release is atomic. This matches one SQL statement or one
  transaction holding `FOR UPDATE`. Interleavings of distinct workers and clock ticks are explicit.
- Token is a small integer (0 = NULL) and `MaxTok` bounds continuations.
- `authority_complete`, `scope_outcomes.detail`, and sweep completion accounting
  (`completion/authorities.rs`) are not modelled. Completeness of the sweep is not verified.
- Fleet and account guards (`fleet/*`, `accounts.rs`) are omitted. The guarded claim path
  additionally takes an advisory lock and validates the fleet lease.
- The memory-replay re-claim path (`memory_replay/claims.rs:9-23`), which re-takes a retained
  lease at the same generation, is not modelled as a separate action.
- Worker crash is modelled as stalling. Liveness uses fair workers, so it does not cover crashes.
- Release and Resume are excluded from the liveness variant. They let an adversary drive
  generation to the finite cap, which would falsify liveness for a modelling reason only.
- Resume uses the database clock rather than the resumer's clock.
- No mutation testing was run to confirm each invariant can fail. The skew counterexample shows
  `NoTwoBelievedLiveLeases` is not vacuous.

## Notes

- `TerminalAbsorbing` and `GenerationMonotone` are checked as temporal PROPERTIES, so their
  checking is slower than the state invariants.
- TLC trace files produced during the skew run were removed from this directory.
