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

| Run | Config | Result | Distinct states | Depth | Time |
|---|---|---|---|---|---|
| Parse | - | `sany` parses and lints cleanly | - | - | - |
| Safety | `MemoryQueue.cfg` | No error (all invariants and action properties hold) | 5,266,676 (25,302,550 generated) | 25 | ~10 s |
| Liveness | `MemoryQueue_live.cfg` | No error (`Eventually` holds) | 2,171 (4,342 in the complete graph check) | 9 | < 1 s |
| Mutation check | `MemoryQueue.cfg`, generation check removed from `Live` in a scratch copy | `AtMostOneLive` violated | - | - | - |

The mutation check shows the safety config catches a broken generation fence, so
the passing result is not vacuous.

No violation of the Rust behaviour was found. No potential bug was confirmed by
this model.

## Scope and constants

- `Scopes = {s1, s2}`, `Workers = {w1, w2}`
- `MaxTime = 3` (safety), `MaxTime = 0` (liveness; clock fixed)
- `LEASE = 2`, `MaxGen = 3`, `LastTok = 1` (two pages per scope: token 0, then done at token 1)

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
observation time, `clock < deadline` (memory_queue.rs:445).

## Transitions

| From | To | Trigger (model action) | Guard | Source |
|---|---|---|---|---|
| (init) | Ready | `Init` (seed, all scopes) | - | memory_queue.rs:71-76 (`seed`), :124-131 (`insert_seeds`) |
| Ready or expired Leased | Leased (gen+1, new deadline) | `Claim(w)` | holder has no copy; gen < MaxGen; if clock regressed (`clock < highWater`) an expired entry needs deadline <= clock | memory_queue.rs:136-240 (`claim`); :155 regression; :157-192 selection; :204-236 lease assignment; store.rs:31-44 |
| Leased (deadline passed) | Leased (promoted to `expiredSet`) | sub-step of `Claim(w)` | deadline <= clock | memory_queue.rs:156-171 |
| Leased | Leased (deadline extended) | `Renew(w)` | live and `clock < deadline`; deadline = max(deadline, clock+LEASE); removed from `expiredSet` | memory_queue.rs:360-381; memory_sweep/store.rs:125-134 |
| Leased | Leased (token+1, deadline extended, same gen) | `Advance(w,d,r,k)` with `k=TRUE`, not terminal | live at observation time | memory_queue.rs:242-319, :303-305; memory_sweep.rs:175-186 |
| Leased | Ready (token+1, lease cleared) | `Advance(w,d,r,k)` with `k=FALSE`, not terminal | live at observation time | memory_queue.rs:307-313 |
| Leased | Done (outcome Complete) | `Advance(w,TRUE,FALSE,_)` | live at observation time | memory_queue.rs:263-301 (`done`), :296-300 |
| Leased | Done (outcome Partial) | `Advance(w,FALSE,TRUE,_)` (repeated digest) | live at observation time | memory_queue.rs:263-265, :296-300 (`repeated`) |
| Leased | Done (any outcome) | `Finish(w,oc)`, oc != Parked | live at observation time | memory_queue.rs:321-338; store.rs:85-123 |
| Leased | Parked | `Finish(w,Parked)` | live at observation time | memory_queue.rs:331-335 |
| Leased | Ready (gen = lease.gen+1) | `Release(w)` | live, no clock check | memory_queue.rs:340-358 (gen at :354); store.rs:136-138 |
| Leased (copy stale) | (copy dropped) | `DropStale(w)` | copy not live | caller behaviour on `StaleLease` |
| Leased | (copy lost, entry unchanged) | `Abandon(w)` | copy exists | caller crash or abandon (environment) |
| (any) | (clock moves) | `Tick`, `Regress` | - | claim `now` input, memory_queue.rs:155 |

Expiry itself has no transition. An expired lease stays `Leased` until a claim
promotes it (memory_queue.rs:156-171). `Live` for `Advance`, `Finish`, `Renew`
fails once the clock reaches the deadline, so a stale holder can no longer write.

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
  `Claim(w)`, of `Advance(w,*)`, and of `Finish(w,*)` for each worker.

## Findings

No potential bug was confirmed. Items below are observations on the Rust code
that the model does not cover, and that a reviewer may want to check:

1. **Regressed clock can strand an expired lease until the clock catches up.**
   During a regression (`now < high water`), only expired leases whose deadline
   is <= now are eligible (memory_queue.rs:173-183). An entry promoted earlier
   stays in `expired` until the clock passes its deadline again. It remains
   fenced and eventually claimable, so this is a delay, not a safety issue.
   Covered by the model's `Regress` action; no counterexample.

2. **`Unobserved` with `REGION_UNAVAILABLE_DETAIL` parks the scope.** The scope
   is not returned to `ready`, has no outcome, and is not counted in
   `summary()` (memory_queue.rs:331-335, :398-419). This looks intentional (the
   region has no endpoint), but a finish with that detail on a scope the
   caller did not mark region-unavailable also silently removes it from the
   count. The model shows `Parked` is terminal and never re-claimed.

3. **Keep with an old observation shortens the lease.** `advance` with
   `lease_ms` computes the new deadline from the worker's `observed_at_ms`
   (work.rs:255-267: max(observed + LEASE, current + 1)). A worker that reports
   an observation far behind the clock gets only a one-millisecond extension,
   so the lease expires and is reclaimed (generation bumps, old holder fenced).
   The model does not represent observation staleness (observation = clock).

4. **`release` does not check the clock** (memory_queue.rs:345 `live(lease,
   None)`), so a holder whose lease expired but was not yet reclaimed can
   still release it. This is modelled. Benign in the model.

## Simplifications

- **Priority order abstracted.** MD5 scope priority and typed batch order are
  replaced by nondeterministic choice among eligible candidates. This is a
  superset of Rust's deterministic choice, so safety results carry over.
- **Single-lease workers.** Each worker holds at most one lease. Rust allows
  batches (`claim` with `limit > 1`) and `claim_batch_with_depth`.
- **Limit 1 claims.** `claim` is modelled with `limit = 1`.
- **Children (seeds) not modelled.** `advance` can add child scopes
  (memory_queue.rs:289, `prepared_seeds`), with dedupe and byte/token/work
  limits. Omitted.
- **Byte, token and work limits not modelled.** `max_work`, `max_tokens`, `max_bytes`
  (memory_queue.rs:98, :278, :495) are not represented.
- **Repeated digest is nondeterministic.** `Advance(w,FALSE,TRUE,_)` can fire at
  any non-done page. Rust decides from history. Superset, so safe for safety
  properties.
- **Clock is global and exact.** Each operation uses the current clock as both
  `now` and the observation time. Worker staleness is not modelled (see finding 3).
- **Seeded `Parked` scopes not modelled.** Region-unavailable work is seeded as
  not ready (memory_queue.rs:126). Only the finish path to `Parked` is modelled.
- **Generation and clock bounded.** `Claim` and `Release` are disabled at
  `MaxGen`. `Tick` is disabled at `MaxTime`. The safety run is bounded to these
  values.
- **Liveness excludes clock movement, release and abandon.** Clock-driven expiry
  and voluntary release each bump generation. With a generation cap, expiry
  cycles would produce spurious stalls. So `Eventually` is checked with a fixed
  clock and no release. Expiry recovery is covered only by the safety run (fences
  hold under `Tick`/`Regress`), not by a liveness property.
- **Deadlock checking off for the liveness run.** The all-`Done` state is
  terminal (the spec allows stuttering), so `CHECK_DEADLOCK FALSE` is set in
  `MemoryQueue_live.cfg` and `MemoryQueue.cfg`.
- **Rejected operations are disabled actions.** A stale call returns an error in
  Rust. In the model it is not enabled, so no separate state change is
  needed. `DropStale` models the caller discarding the copy.
