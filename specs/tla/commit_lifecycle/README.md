# Commit lifecycle (group-commit writer) — TLA+ model

Model of the Postgres group-commit writer in `crates/engine/src/inventory/postgres/commit*`:
lease claim, Shared/Exclusive lifecycle acquisition, the settle latch for Deferred commits,
lease validation, queue advance to terminal (`work_queue.state = 2`), batching leases, and
sweep drain (`completion::drain`).

## Files

| File | Purpose |
|---|---|
| `CommitLifecycle.tla` | The spec. `Topo`/`MaxGen` are constants. |
| `CommitLifecycle.cfg` | Main run: `Topo = 1` (race + reclaim), `MaxGen = 2`. Safety invariants + liveness. |
| `CommitLifecycle_batch.cfg` | Batch run: `Topo = 2` (c1 batch over both items), `MaxGen = 2`. Safety only. |
| `run_main2.txt` | TLC output, main config. |
| `run_batch2.txt` | TLC output, batch config. |

Topologies:
- `Topo = 1`: c1 commits i1, c2 commits i2 (the Deferred/settle race on the sweep drain), c3 also wants i1, so it can reclaim c1's lease after expiry (generation fencing).
- `Topo = 2`: c1 holds a batch lease over {i1, i2} and commits both in one transaction, racing single-item c2 on i2.

## Modelling approach

- One sweep, two work items. Each committer claims its leases (all-or-nothing batch claim, `lease.rs:14`), then runs commit transactions until it holds nothing (`Finished`) or a validation fails (`Stale`).
- A DB transaction is a sequence of atomic steps. Lock acquisitions are guards (`pg_advisory_xact_lock` shared/exclusive on key 14, the reference gate on (14,2), the settle latch on (14,4), FOR UPDATE row locks). Queue effects are buffered and applied at COMMIT. Reads in a step see committed state plus the transaction's own buffered effects (READ COMMITTED semantics, one fresh snapshot per statement).
- Lease expiry is an environment action (`Expire`), not fair. Claims are fair per committer (`WF_vars(Step(c))`).
- Terminal detection uses a work-token digest history (`wtok`). A continuation whose digest is already recorded is a "repeated" token, which is terminal partial (`queue.rs:10` ADVANCE, `repeated` CASE).

## States

Queue row (committed): `qst` in {0 pending, 1 leased, 2 terminal}, `qgen` (fencing generation), `qlive` (lease_until > now), `qtok` (continuation token), `wtok` (digest history), `termCnt` (ghost), `swDone` (sweep drained), `zombie` (ghost).

Committer phase `ph`:

| Phase | Meaning |
|---|---|
| Unclaimed | Has not claimed its leases yet |
| Idle | Holds leases, no transaction open |
| Gate | Transaction open; takes the reference gate (Shared or Exclusive) |
| Pre | Gate held; pre-check whether any held lease is terminal or repeated |
| LifeWait | Waits for lifecycle lock 14 (shared or exclusive) |
| LifeDecide | Lifecycle lock held; fresh terminal flags and DRAINS prediction |
| Validate | Lifecycle decided; FOR UPDATE + lease validation |
| Persist | Leases validated; queue effects buffered |
| Settle | Deferred only: takes latch (14,4) and rechecks DRAINS |
| Commit | Buffered effects applied, locks released |
| Finished / Stale | Terminal for the committer |

## Transitions

| From -> To | Trigger | Source |
|---|---|---|
| Unclaimed -> Idle | `Claim`: all-or-nothing batch claim; generation +1; requires row unlocked and (pending or expired) | `commit/memory_replay/claims.rs:9-23` (shared claim shape), `lease.rs:14` (claim_query; `generation+1`) |
| Idle -> Gate | `Start`: choose per-held-lease outcome (D, C1, K1); begin READ COMMITTED tx | `commit.rs:188-205` |
| Gate -> Pre (Shared) | gate sh (14,2); no exclusive gate holder | `commit/locking.rs:129-139` (`Shared` arm) |
| Gate -> Pre (Excl) | gate ex (14,2), requires no shared holders | `commit/locking.rs:129-139` (`Exclusive` arm), `lease.rs:270-281` |
| Pre -> LifeWait | some held lease is terminal (done) or its digest is repeated | `commit/lifecycle.rs:162-171` (definite / TERMINAL) |
| Pre -> Validate (Decided empty) | no terminal input: no lifecycle lock taken | `commit/lifecycle.rs:169-171` |
| LifeWait -> LifeDecide (Shared) | `lease::lock_shared(14)`; no exclusive holder | `commit/lifecycle.rs:172-176`, `lease.rs:225-230` |
| LifeWait -> LifeDecide (Excl) | `lease::lock(14)`; no holders | `commit/lifecycle.rs:172-173`, `lease.rs:218-223` |
| LifeDecide (Excl) -> Validate | Decided(drains); drains = DRAINS prediction with batch flags | `commit/lifecycle.rs:177-182`, DRAINS at `:29-39` |
| LifeDecide (Shared, drainable) -> Gate | Contended: fallback to Exclusive, rollback, retry | `commit/lifecycle.rs:183-187`, `commit/locking.rs:107-110`, `commit.rs:206-209` |
| LifeDecide (Shared, not drainable) -> Validate | Deferred: settle after persist | `commit/lifecycle.rs:183-185` |
| Validate -> Persist | FOR UPDATE on each lease row; state in {1,2}, generation, live deadline, token match | `commit/batching/leases.rs:192-233` (batch), `commit/validation.rs:240-258` (single), `commit/locking.rs:125` |
| Validate -> Stale | StaleLease error: rollback, leases abandoned | `commit/batching/leases.rs:229-231`, `commit/validation.rs:254-256` |
| Persist -> Settle (Deferred) | persist_batch done | `commit.rs:269-327`, `commit.rs:228-229` |
| Persist -> Commit (Decided) | persist_batch done | `commit.rs:224-235` |
| Settle -> Commit | `lease::settle` = lock(14,4); recheck DRAINS on fresh snapshot is empty | `commit/lifecycle.rs:139-148`, `lease.rs:232-236` |
| Settle -> Gate (retry Excl) | settle recheck finds drainable sweep: fallback, rollback | `commit/lifecycle.rs:139-148`, `commit.rs:228-234` |
| Commit -> Idle (kept lease, K1) | ADVANCE: non-terminal, `keep_until` set, state 1, token = next digest | `commit/queue.rs:10-33`, `commit/queue/terminal.rs:62-74`, `commit.rs:335-341` (kept deadline) |
| Commit -> Idle (released, C1) | ADVANCE: non-terminal, no keep, state 0, token = next digest | `commit/queue.rs:10` (`WHEN $8 IS NULL THEN 0`) |
| Commit -> Finished (D or repeated C1/K1) | ADVANCE: done or repeated digest -> state 2, token NULL, lease_until 0, outcome complete/partial | `commit/queue.rs:10`, `commit/queue/terminal/pages.rs:149-158`, `commit/queue/terminal.rs:62-74` |
| Commit (drain) -> swDone | Decided path: `completion::drain` after persist; marks sweep complete | `commit.rs:245-267`, `completion.rs:33-61`, `completion.rs:91-103` (`has_pending_work`) |
| Validate/any -> lapsed | `Expire`: clock passes lease_until (environment, not fair) | `lease_until` checks: `batching/leases.rs:192`, `validation.rs:240` |

Not modelled (feature-gated / out of scope): memory replay claims (`commit/memory_replay.rs:161-242`, `memory_replay/claims.rs`, claim renewal semantics), group locks and `concurrent()`/`covers()` discovery (`commit/locking.rs:141-187`, `commit/locking/group.rs`, `commit/locking/discovery.rs`), child admission (`commit/lifecycle.rs` DRAINS children clause, `commit/queue.rs:35-50`), keep-deadline arithmetic (`work::kept_until`), authority generation, ScopeFinish tag handling, resource/facet writes.

## Invariants (checked)

Safety (`CommitLifecycle.cfg`, `CommitLifecycle_batch.cfg`):
- `TypeOK`
- `NoPrematureDrain`: `swDone => all rows terminal` (a fenced drain never runs on a non-drainable sweep)
- `TermOnce`: an item is committed terminal at most once (`termCnt <= 1`)
- `NoDeadLeaseWrite` (`~zombie`): no commit passed validation with a dead lease. `zombie` is a ghost flag set in `ValidatePass` when any held lease is not live.
- `TerminalDead`: terminal rows are never live
- `NoDoubleLease`: at most one non-abandoned committer holds a live lease for an item (fencing)
- `FencedWrite`: a committer past validation writes only under its own row lock, with the current generation and token
- `LockExclusion`: an exclusive gate or lifecycle lock excludes all shared holders; the latch is held only by a committer

Liveness (main config only):
- `EventuallyDrained`: `[](AllTerminal => <>swDone)`. Once every row is committed terminal, the sweep is eventually drained. Deferred last commits must be retried Exclusive by settle, which then drains.
- `NoLivelock`: each committer leaves the Busy commit phases (lock waits and retries terminate).

## TLC results

| Config | Result | States |
|---|---|---|
| `CommitLifecycle.cfg` (Topo 1, MaxGen 2, intents {D,C1,K1}) | **PASS**: "Model checking completed. No error has been found." Safety invariants and both liveness properties (`EventuallyDrained`, `NoLivelock`) hold on the complete state graph (`run_main2.txt`). | 2,320,090 generated, 657,212 distinct, depth 48 (5m13s) |
| `CommitLifecycle_batch.cfg` (Topo 2, MaxGen 2, intents {D,C1,K1}) | **PASS**: "Model checking completed. No error has been found." Safety only (`run_batch2.txt`). | 130,369 generated, 50,048 distinct, depth 41 (1s) |

Both runs use the final spec. The reduced intent set is explained under Simplifications.

Mutation checks (confirm the checks bite):
- Remove lease validation (`ValidatePass` accepts a dead lease): `NoDeadLeaseWrite` violated ("Error: Invariant NoDeadLeaseWrite is violated"). The counterexample is a commit that passed validation after expiry. Run safety-only against the final spec.
- Remove the settle recheck (`SettleOK` without `~Drained`): expected to break `EventuallyDrained` (a Deferred last commit is never retried, so the sweep is never drained). **Not run** against the final spec; the liveness check was too slow in this environment.
- An earlier mutant (no validation) that predated `zombie` and `Topo` showed no violation. That was a gap in the invariants, which motivated `NoDeadLeaseWrite`.

## Findings and potential issues

No safety violation was found in the modelled protocol. The following are observations from reading the code against the model. They are not TLC counterexamples.

1. **Global locks are taken before lease validation.** `Plan::acquire` takes the reference gate (`locking.rs:102`) and the lifecycle lock (`locking.rs:104`, `lifecycle.rs:172-182`) before `validate_leases` (`locking.rs:125`). A committer whose lease has already expired can therefore take the exclusive fence and run DRAINS before its `StaleLease` error. Safety holds (no write happens). The cost is serialization: an exclusive fence held by a stale commit blocks all shared committers until it rolls back. This is an availability issue, not a correctness bug. The model mirrors this ordering.
2. **Terminal fencing depends on `lease_until = 0`, not only on state.** Validation accepts `state IN (1,2)` (`batching/leases.rs:192`, `validation.rs:240`). A terminal row can match a stale lease's state and generation, so the only reason it is rejected is that every terminal path sets `lease_until = 0` (`queue/terminal/pages.rs:156`, `queue/terminal.rs:70-73`, `work.rs:76`) and the lease deadline check (`lease_until > observed_at`) fails. Correct today, but fragile: a future terminal path that keeps `lease_until` would reopen stale writes. The `TerminalDead` and `NoDeadLeaseWrite` invariants encode this dependency.
3. **Deferred decision uses flags computed before validation.** `Deferred.settle` reuses the `Transitions` built at lifecycle time (`lifecycle.rs:139-148`), not a recomputed terminal set. This is safe because validation (after lifecycle, `locking.rs:125`) pins each row with FOR UPDATE and rejects any concurrent change to state or token. The safety of settle therefore depends on that ordering.
4. **Retry budget.** Every retry trigger calls `Plan::fallback()`, so a commit runs at most two attempts (Shared, then Exclusive). `MAX_ATTEMPTS` (`locking.rs:13`) only matters for the `persist` -> `covers()` path (not modelled).
5. **Stale committers strand leases.** A committer that goes `Stale` leaves its item in state 1 with no live lease. The sweep drains only after some other committer reclaims and completes that item. In the model this is an environment dependency (`Expire` is not fair and no committer retries), so `EventuallyDrained` is vacuous in those runs. This is expected design (reclaim is the recovery path), not a bug.

## Simplifications

- Two items and at most three committers. `F` (ScopeFinish) and digest `d2` are dropped from the intent set. `F` has the same queue effect as `D` (`work.rs:65-80` sets state 2 and lease_until 0 like the page path), and `d2` is symmetric to `d1`. The `Intents` set is `{D, C1, K1}`.
- Lock state is abstract: group locks, `concurrent()`/`covers()` discovery and `MAX_GROUPS` fallback are not modelled. Row-lock waits are modelled as a single guard over all rows in a batch (the SQL takes them in ordinal order).
- Time is abstract: `lease_until > observed_at` is a boolean `qlive`, set by `Claim`/`Commit` and cleared by `Expire`.
- Page effects (resources, facets, tags, edges, grants, scope members) are not modelled; only the queue, sweep drain and lock state are.
- Each committer's workload is fixed. `Want` is `c1 -> {i1}` (or `{i1,i2}` in Topo 2), `c2 -> {i2}`, `c3 -> {i1}`.
- Memory-replay claims (feature-gated) are not modelled.
- Digest tokens are abstract (`d1`, `d2`); repeated-token detection is set membership over the work-token table.

## Environment note

While these runs were in progress, several TLC JVMs from earlier runs were still alive and consuming CPU and memory. `TaskStop` ended the wrapper tasks but not the JVMs, and an attempt to kill them was denied. Those processes are not part of this spec and are left for the owner to clean up. A stale MaxGen=2, full-intent run (`run_main.txt`) was overwritten by the reduced run and is not a result of this spec.
