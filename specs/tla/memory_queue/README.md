# TLA+ model: in-memory work queue

Model of `crates/engine/src/inventory/memory_queue.rs` (the `Queue` used by the
non-Postgres `MemorySweep` backend), with the `InventoryStore` entry points from
`memory_sweep/store.rs` and the page path from `memory_sweep.rs`.

Files:
- `MemoryQueue.tla`: the model.
- `MemoryQueue.cfg`: safety config (invariants and action properties).
- `MemoryQueue_live.cfg`: liveness config (`LiveSpec`, property `Eventually`).

Run from this directory:

```
sany MemoryQueue.tla
tlc MemoryQueue.tla MemoryQueue.cfg -workers auto
tlc MemoryQueue.tla MemoryQueue_live.cfg -workers auto
```

## Results

| Run | Config | Result | Distinct states | Depth | Time (2 workers) |
|---|---|---|---|---|---|
| Parse | - | `sany` parses and lints cleanly | - | - | - |
| Safety | `MemoryQueue.cfg` | No error (all invariants and action properties hold) | 5,397,024 (31,431,417 generated) | 25 | ~3 min |
| Liveness | `MemoryQueue_live.cfg` | No error (`Eventually` holds) | 2,171 (4,342 in the complete graph check) | 9 | < 2 s |
| Mutation check | `MemoryQueue.cfg`, generation check removed from `Live` in a scratch copy | `AtMostOneLive` violated | - | - | < 1 s |

The mutation check shows the safety config catches a broken generation fence, so
the passing result is not vacuous.

The safety count changed during review: the model without the `Poll` action
(see Review) gave 5,266,676 distinct (25,302,550 generated). The liveness count
did not change.

No violation of the Rust behaviour was found. No potential bug was confirmed by
this model.

## Scope and constants

- `Scopes = {s1, s2}`, `Workers = {w1, w2}`
- `MaxTime = 3` (safety), `MaxTime = 0` (liveness; clock fixed)
- `LEASE = 2`, `MaxGen = 3`, `LastTok = 1` (the model bounds each scope to two pages: token 0, then a terminal page at token 1)

## Entry states

| State | Meaning in Rust |
|---|---|
| `Ready` | in `ready`, no lease |
| `Leased` | in `leased` with a deadline; `expiredSet` marks entries promoted by a claim after their deadline (`expired`) |
| `Done` | terminal; `entry.outcome = Some(_)` |
| `Parked` | `Unobserved` finish with `REGION_UNAVAILABLE_DETAIL`; neither ready nor leased, no outcome recorded (memory_queue.rs:331-335) |

Worker lease copies are modelled by `hs`, `hg`, `ht` (scope, generation, token).
A copy is live iff the entry is `Leased`, the generation matches, the token
matches (memory_queue.rs:429-450, `live`), and, for operations that take an
observation time, `clock < deadline` (memory_queue.rs:445). The Rust `live` also
compares `bindings` and `context`; the model omits them (one scope has one
binding set).

## Transitions

| From | To | Trigger (model action) | Guard | Source |
|---|---|---|---|---|
| (init) | Ready | `Init` (seed, all scopes) | - | memory_queue.rs:71-76 (`seed`), :124-131 (`insert_seeds`) |
| Ready or expired Leased | Leased (gen+1, new deadline) | `Claim(w)` | holder has no copy; a candidate exists; gen < MaxGen; if clock regressed (`clock < highWater`) an expired entry needs deadline <= clock | memory_queue.rs:136-240 (`claim`); :155 regression; :157-186 selection; :204-236 lease assignment; store.rs:31-44 |
| (any) | (high water raised) | `Poll` | - | memory_queue.rs:155-156 (every claim call, including one with no candidate) |
| Leased (deadline passed) | Leased (promoted to `expiredSet`) | sub-step of `Claim(w)` | deadline <= clock | memory_queue.rs:156-171 |
| Leased | Leased (deadline extended) | `Renew(w)` | live and `clock < deadline`; deadline = max(deadline, clock+LEASE); removed from `expiredSet` | memory_queue.rs:360-381; memory_queue.rs:379 (`set_lease`); memory_sweep/store.rs:125-134 |
| Leased | Leased (token+1, deadline extended, same gen) | `Advance(w,d,r,k)` with `k=TRUE`, not terminal | live at observation time | memory_queue.rs:242-319, :303-305; work.rs:255-267; memory_sweep.rs:170-186 and store.rs:73-83 (page commit with keep) |
| Leased | Ready (token+1, lease cleared) | `Advance(w,d,r,k)` with `k=FALSE`, not terminal | live at observation time | memory_queue.rs:307-313; memory_sweep.rs:170-186; store.rs:73-83 |
| Leased | Done (outcome Complete) | `Advance(w,TRUE,FALSE,_)` | live at observation time | memory_queue.rs:263-301 (`done`), :295-300 |
| Leased | Done (outcome Partial) | `Advance(w,FALSE,TRUE,_)` (repeated digest) | live at observation time | memory_queue.rs:263-265, :295-300 (`repeated`) |
| Leased | Done (any outcome) | `Finish(w,oc)`, oc != Parked | live at observation time | memory_queue.rs:321-338; store.rs:85-123 (permission check for Complete at :92-94, modelled as passing) |
| Leased | Parked | `Finish(w,Parked)` | live at observation time | memory_queue.rs:331-335 |
| Leased | Ready (gen = lease.gen+1) | `Release(w)` | live, no clock check | memory_queue.rs:340-358 (gen at :354); store.rs:136-138 |
| Leased (copy stale) | (copy dropped) | `DropStale(w)` | copy not live | caller behaviour on `StaleLease` |
| Leased | (copy lost, entry unchanged) | `Abandon(w)` | copy exists | caller crash or abandon (environment) |
| (any) | (clock moves) | `Tick`, `Regress` | - | claim `now` input, memory_queue.rs:155 |

Expiry itself has no transition. An expired lease stays `Leased` until a claim
promotes it (memory_queue.rs:156-171). `Live` for `Advance`, `Finish`, `Renew`
fails once the clock reaches the deadline, so a stale holder can no longer write.

Read-only queue methods (`summary`, `current_lease`, `check_fence`,
`discover_active_sweep`, `freeze`) have no transition. `current_lease` and
`check_fence` apply the same `live` fence as the modelled actions.

## Invariants and properties

State invariants (`MemoryQueue.cfg`):
- `TypeOK`: domains of all variables.
- `AtMostOneLive`: no two workers hold a live copy of the same scope. Generation
  and token fencing make a second live holder impossible.
- `OutcomeIffDone`: an outcome is recorded exactly when the scope is `Done`. This
  covers the `Parked` case (no outcome).
- `ExpiredIsLeased`: `expiredSet` contains only leased entries.
- `LiveImpliesLeased`: a live copy always points at a leased entry.
- `GenBounded`, `TokBounded`: model bounds.

Action properties (`MemoryQueue.cfg`):
- `DoneAbsorbing`: a `Done` scope never reopens. Matches `live` rejecting
  everything for non-leased entries.
- `ParkedAbsorbing`: a `Parked` scope never reopens.
- `GenMonotone`: generation never decreases.
- `TokMonotone`: token never decreases.

Liveness (`MemoryQueue_live.cfg`):
- `Eventually`: every scope reaches `Done` or `Parked`, under weak fairness of
  `Claim(w)`, of `Advance(w,*)`, and of `Finish(w,*)` for each worker. Without
  that fairness `Eventually` is violated (checked in a scratch copy), so the
  fairness assumption is load-bearing.

Non-vacuity probes (scratch copies, negated invariants, all reached with a
counterexample): clock regression occurs; an expired entry is promoted; a scope
reaches `Parked`; a lease is kept to token 1; an expired-set member has a
deadline after the clock.

## Findings

No potential bug was confirmed. Items below are observations on the Rust code
that the model does not cover, and that a reviewer may want to check:

1. **Regressed clock can strand an expired lease until the clock catches up.**
   During a regression (`now < high water`), only expired leases whose deadline
   is <= now are eligible (memory_queue.rs:173-186). An entry promoted earlier
   stays in `expired` and is not claimable until the clock reaches its deadline
   again. Its holder stays live until the deadline (`clock < deadline`), so
   nothing is lost in the meantime. This is a delay, not a safety issue. The
   model records high water on every claim call (`Poll`), so the regression rule
   is modelled exactly; the `Regress` action covers it (`tests.rs:255-285` is the
   Rust regression test).

2. **`Unobserved` with `REGION_UNAVAILABLE_DETAIL` parks the scope.** The scope
   is not returned to `ready`, has no outcome, and is not counted in
   `summary()` (memory_queue.rs:331-335, :398-419). The queue itself only checks
   the detail string (`finish`, memory_queue.rs:331-333); it does not check that
   the scope was flagged at seed. The guarantee is therefore a caller contract.
   Callers use one predicate: seeding marks scopes with `availability::mark`
   (sweep/src/execution/draining/seeding.rs:51, page.rs:431), and the page path
   finalizes an excluded, leased scope with this detail (sweep/src/execution/page.rs:117-124).
   Seed-flagged scopes (memory_queue.rs:126) are never leased, so they are never
   finished. They are excluded from `pending()` and `summary()`, so
   `discover_active_sweep` and `freeze` treat them as complete. The model shows
   `Parked` is terminal and never re-claimed; seed-flagged scopes are not modelled
   (see Simplifications).

3. **Keep with an old observation does not extend the lease.** `advance` with
   `lease_ms` computes the new deadline from the worker's `observed_at_ms`
   (work.rs:255-267, `kept_until_from`: max(observed + LEASE, current + 1)). A worker
   that reports an observation far behind the clock gets a deadline of only one
   millisecond past the current one, so the lease expires soon and is reclaimed
   (generation bumps, old holder fenced). The model does not represent observation
   staleness (observation = clock), so this path is covered only with observed =
   clock.

4. **`release` does not check the clock** (memory_queue.rs:345 `live(lease,
   None)`), so a holder whose lease expired but was not yet reclaimed can
   still release it. This is modelled. Benign in the model.

## Simplifications

- **Priority order abstracted.** MD5 scope priority and typed batch order are
  replaced by nondeterministic choice among eligible candidates. This is a
  superset of Rust's deterministic choice, so safety results carry over.
- **One lease per worker id.** Each worker holds at most one copy, and `Claim(w)`
  is disabled while `w` holds one. A Rust caller holding several copies is
  modelled by several worker ids. Rust allows batches (`claim` with `limit > 1`)
  and `claim_batch_with_depth`; those are modelled as single claims.
- **Limit 1 claims.** `claim` is modelled with `limit = 1`.
- **Seeding happens at Init.** All scopes exist and are `Ready` at the start. Rust
  also admits work between claims (`seed_works`, memory_sweep.rs `seed`). Such late
  seeding is a projection of an Init trace: a scope that has not been claimed is
  indistinguishable from one that was seeded later, so safety results carry over.
- **Seeded `Parked` scopes not modelled.** Region-flagged work is seeded as
  not ready (memory_queue.rs:126). It is never leased, so it is never claimable
  and never reaches `Done`. The model does not represent it, so `Eventually` does
  not cover that path. Only the finish path to `Parked` is modelled.
- **Children (seeds) not modelled.** `advance` can add child scopes
  (memory_queue.rs:289, `prepared_seeds`), with dedupe and byte/token/work
  limits. Omitted.
- **Byte, token and work limits not modelled.** `max_work`, `max_tokens`, `max_bytes`
  (memory_queue.rs:98, :278, :495) are not represented.
- **Page chain bounded by `LastTok`.** `Advance` with a new digest and not
  terminal is enabled only while `tok < LastTok`, so a scope has at most
  `LastTok + 1` pages. Rust only bounds the token size (`MAX_TOKEN_BYTES`,
  memory_queue.rs:249). Repeated digests are always allowed as terminal (below).
- **Repeated digest is nondeterministic.** `Advance(w,FALSE,TRUE,_)` can fire at
  any non-done page, without checking history. Rust decides from history
  (memory_queue.rs:263). Superset, so safe for safety properties.
- **Outcome variants collapsed.** `ScopeOutcome` has six values. The model uses
  Complete, Partial, Failed, Unobserved and Parked. Inaccessible and Unsupported
  behave like Failed: `finish` special-cases only Unobserved with the region detail.
- **Complete permission check modelled as passing.** `finish_scope` rejects some
  Complete finishes through `validate_completion` (store.rs:92-94). A rejected
  finish is a disabled action, so the model is a superset.
- **Token on terminal.** Rust sets the token to `None` on a terminal page
  (memory_queue.rs:294). The model leaves `tok` unchanged. No guard reads it on a
  `Done` entry, so the difference is not observable.
- **Clock is global and exact.** Each operation uses the current clock as both
  `now` and the observation time. Worker staleness is not modelled (see finding 3).
- **Generation and clock bounded.** `Claim` and `Release` are disabled at
  `MaxGen`. `Tick` is disabled at `MaxTime`. The safety run is bounded to these
  values.
- **Liveness excludes clock movement, release and abandon.** Clock-driven expiry
  and voluntary release each bump generation. With a generation cap, expiry
  cycles would produce spurious stalls. So `Eventually` is checked with a fixed
  clock and no release. `Poll` is also excluded there: with the clock fixed at 0
  it cannot change any state. Expiry recovery is covered only by the safety run
  (fences hold under `Tick`/`Regress`), not by a liveness property.
- **Deadlock checking.** `CHECK_DEADLOCK FALSE` is needed in
  `MemoryQueue_live.cfg`: with the clock fixed at 0 and all scopes terminal,
  no action is enabled, which TLC reports as a deadlock. In `MemoryQueue.cfg` the
  setting is not needed. `Tick` is enabled while `clock < MaxTime`, and `Regress`
  is enabled while `clock > 0`, so some action is always enabled. The flag is
  kept there as a harmless default.
- **Rejected operations are disabled actions.** A stale call returns an error in
  Rust. In the model it is not enabled, so no separate state change is
  needed. `DropStale` models the caller discarding the copy.

## Review

Reviewed 2026-12-08 by an independent reviewer against the Rust sources
(memory_queue.rs, memory_queue/tests.rs, memory_sweep.rs, memory_sweep/store.rs,
work.rs, plus the sweep callers in sweep/src/execution/{page.rs,availability.rs,
draining/seeding.rs} and validation.rs).

What was verified:
- Every cited line range in the spec and this README, against the Rust. Drifted
  citations were corrected (Claim selection 157-186, page commit store.rs:73-83 and
  memory_sweep.rs:170-186, regression test tests.rs:255-285).
- Each action's guard, changed variables and UNCHANGED set against the Rust code
  path. Every variable is either changed as in Rust or intentionally abstracted
  (see Simplifications).
- Each invariant and property states what the README claims. Non-vacuity probes
  and the fairness check are listed under Invariants and properties.
- Both configs were re-run after the change (results below).

What changed:
- **Model bug fixed: `Poll` action added** (MemoryQueue.tla). Rust raises
  `high_water_now` on every claim call, including a call that finds no candidate
  (memory_queue.rs:155-156 runs before selection). The model updated `highWater`
  only inside `Claim`, which requires a candidate, so the regression state could
  diverge from Rust. The change does not affect the Rust code. The safety state
  count rose from 5,266,676 to 5,397,024; liveness is unchanged.
- Citations corrected in MemoryQueue.tla: claim selection lines, the page-commit
  path (memory_sweep.rs:170-186, store.rs:73-83), and the regression test
  (tests.rs:255-285).
- Comments added in MemoryQueue.tla on the Complete permission check (store.rs:92-94)
  and the token reset on terminal pages.
- README: safety run time corrected (was "~10 s"; measured about 3 minutes with 2 workers);
  transitions table gained the `Poll` row and corrected citations; Finding 1
  corrected (the stall lasts until the clock reaches the deadline again); Finding 2
  rewritten (the queue checks only the detail string; the guarantee is a caller
  contract); Finding 3 corrected (keep does not shorten the lease; it extends it to
  current + 1 ms); Simplifications gained late seeding, the `LastTok` chain bound,
  the one-lease-per-worker convention, outcome collapse, the permission check, and
  the token reset; the deadlock justification was corrected (needed only for
  liveness).
- The mutation check was re-run (generation fence removed from `Live`): AtMostOneLive
  is violated after 850 distinct states.

Claimed findings after review:
- Finding 1: stands (reworded as above).
- Finding 2: stands as an observation; reworded. The queue does not enforce the
  flag/detail consistency; callers do. No bug.
- Finding 3: corrected. The lease is not shortened; it is extended by 1 ms past its
  current deadline.
- Finding 4: stands.

Final TLC results after the review (2 workers):
- `sany MemoryQueue.tla`: parses and lints cleanly.
- `MemoryQueue.cfg` (safety): "Model checking completed. No error has been found."
  "31431417 states generated, 5397024 distinct states found, 0 states left on queue."
  Depth 25.
- `MemoryQueue_live.cfg` (liveness): "Model checking completed. No error has been found."
  "6697 states generated, 2171 distinct states found, 0 states left on queue."
  Complete graph check: 4,342 distinct states, depth 9.
