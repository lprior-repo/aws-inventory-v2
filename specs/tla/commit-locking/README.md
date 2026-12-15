# commit-locking TLA+ models

Scope: `crates/engine/src/inventory/postgres/commit/locking.rs` (+ `locking/discovery.rs`, `locking/group.rs`), `commit/lifecycle.rs`, `commit/memory_replay/claims.rs`, the orchestration loop in `commit.rs:190-232`, and `schema.rs` (concurrent bootstrap). Excluded: `commit/queue*`, `commit/batching/leases.rs`, `completion*`, `fleet/*`.

Runner: `JAVA_TOOL_OPTIONS='-Xmx3g' TLC_WORKERS=2 scripts/verify-tla.sh specs/tla/commit-locking` (logs in `target/tla/commit-locking/`).

## Files

| File | Kind | Purpose |
|---|---|---|
| `ReferenceWorkspace.tla` + `.cfg` | pass | Reuse a PostgreSQL session across commits and rollbacks and compare two staged page replacements with direct edge and endpoint updates. |
| `ReferenceWorkspace.stale.expect-violation.cfg` | witness | Omit the between-page cleanup and retain an edge after its source removes it. |
| `CommitGate.tla` + `.cfg` | pass | 3 committers, 2 group locks, lock(14,2) shared/exclusive, drain settle |
| `CommitGate.bug_lock_order.expect-violation.cfg` | witness | UNSORTED group order, no detector: deadlock |
| `CommitGate.bug_no_settle_recheck.expect-violation.cfg` | witness | SETTLE_RECHECK=FALSE: lost drain |
| `CommitGate.detector_reachable.expect-violation.cfg` | witness | UNSORTED + detector: `Abort` (40P01 path) is reachable |
| `ReplayClaims.tla` + `.cfg` | pass | 2 replay holders, one work_queue row, CLAIM/renew/resume |
| `ReplayClaims.bug_unfenced_renew.expect-violation.cfg` | witness | CHECK_GEN=FALSE (code as written): two holders own one row |
| `SchemaBootstrap.tla` + `.cfg` | pass | 3 initializers, catalog Absent/Incomplete/Ready, no crash |
| `SchemaBootstrap.crash.cfg` | pass | same with process crash/restart (CRASH=TRUE) |
| `SchemaBootstrap.bug_fresh_overwrite.expect-violation.cfg` | witness | CHECK_FRESH=FALSE: digest disagreement |
| `SchemaBootstrap.bug_publish_early.expect-violation.cfg` | witness | PUBLISH_EARLY=TRUE: Ready before objects exist |

## State machines found

| # | Rust (path:line) | States / transitions | Explicit? | Model |
|---|---|---|---|---|
| 1 | `commit/locking.rs:16` `enum Mode` | `Shared` / `Exclusive`; one-way `fallback()` (`locking.rs:89`) | explicit | CommitGate `Mode` constant per committer; fallback **not modeled** (gap) |
| 2 | `commit/locking.rs` `Plan` (`base`, `held`, `mode`) + `acquire` (`:97`) | `Option<Held>`: `None` = rollback + retry | implicit (Option + mutable Plan) | CommitGate `pc` + `got`/`owner` |
| 3 | `commit/locking.rs:129` `gate()` | shared `pg_advisory_xact_lock_shared(14,2)` / exclusive `lease::references(tx,true)` = `pg_advisory_xact_lock(14,2)` (`lease.rs:275`) | implicit (match on Mode) | CommitGate `S14` / `X14` |
| 4 | `commit/locking.rs:141` `concurrent()` | discovery read, `group::lock`, reread (READ COMMITTED), `held.len() > MAX_GROUPS` fallback | implicit | CommitGate `groups`→`work` |
| 5 | `commit/locking/discovery.rs:20` `required()` | returns `None` (=fallback) or required group set | implicit (Option) | folded into AcquireGroup |
| 6 | `commit/lifecycle.rs:151` `enum Lifecycle` | `Decided` / `Deferred` / `Contended` | explicit | CommitGate `Settle` guarded by drain verdict |
| 7 | `commit/lifecycle.rs:190` `terminal()` | per-input `Vec<bool>` done flags, frozen then reread | implicit (Vec<bool>) | CommitGate `decided` / `triggered` |
| 8 | `commit/lifecycle.rs:139` `settle()` | defer settle until drain recheck; false → fallback + rollback | implicit (bool result) | CommitGate `Settle` |
| 9 | commit per-txn `pc` (orchestration) | `idle`→`groups`→`work`→`committed`→`settled`; `failed` via Abort | implicit (loop + bool) | CommitGate `pc` |
| 10 | `work_queue.state` SQL int (`claims.rs:9-23`) | 0 free, 1 leased, 2 terminal; transitions: claim 0→1 (gen+1), renew 1→1, resume 1→0 (`work/resume.rs`, out of slice), complete 1→2 (`work.rs:76`, out of slice) | implicit (SQL status column) | ReplayClaims `st` |
| 11 | replay holder (`claims.rs` `acquire`, `:132`) | RAM `phase` `idle`/`claiming`; `hg`/`hu` holder view | implicit | ReplayClaims `phase`, `hg`, `hu` |
| 12 | `schema.rs:24` `enum SchemaState` | `Absent` / `Incomplete` / `Ready` (derived from DB in `state()` `:54`) | explicit | SchemaBootstrap `DbState` |
| 13 | `schema.rs:31` `enum Plan` | `Fresh` / `Resume` (`plan()` `:36`) | explicit | SchemaBootstrap `fresh`/`resume` pcs |
| 14 | `schema.rs:82` `initialize` / `:125` `initialize_shared` / `:106` `populate` / `:114` `publish` | per-process pc `start`→`fresh`/`resume`→`pop`→`ext`→`publish`→`done`/`failed` | implicit (sequence of awaits) | SchemaBootstrap `pc` |
| 15 | catalog identity `schema_version` / `catalog_digest` metadata | committed digest; `ON CONFLICT DO NOTHING` publish | implicit | SchemaBootstrap `digest`, `ready`, `created`, `done`, `extDone` |

Excluded state-like items (not machines): `Group` key (`commit/locking/group.rs:9`, a key type, not `Mode`; the assignment's "group.rs (Mode enum)" pointer was wrong, `Mode` is in `locking.rs:16`); `claims::window_len` (`claims.rs:29`, pure); `MAX_ATTEMPTS` counter (`locking.rs:13`, bounded loop, modeled as retry in CommitGate only implicitly); schema `Plan::Fresh`/`Resume` already explicit; `schema/extensions.rs` CIC try-lock spin (`:109-160`, outside the named slice, reported below).

## Refinement map (TLA action -> Rust / SQL)

| TLA action | Rust | SQL / lock |
|---|---|---|
| `StartShared(p)` | `Plan::gate` shared arm `locking.rs:131` | `SELECT pg_advisory_xact_lock_shared(14,2)` |
| `StartExcl(p)` | `Plan::gate` exclusive arm via `lease::references(tx,true)` | `SELECT pg_advisory_xact_lock(14,2)` (`lease.rs:275`) |
| `AcquireGroup(p)` | `group::lock` in `concurrent()` / exclusive path | sorted `pg_advisory_xact_lock` per group (BTreeSet order) |
| `Blocked(p)` / `Abort(p)` | lock wait / Postgres deadlock detector | 40P01 surfaces as `StoreError` (see Findings) |
| `Commit(p)` | `persist_and_drain` + `pending.flush` before COMMIT | write statements in tx |
| `Settle(p)` | `Deferred::settle` (`lifecycle.rs:139`) | recheck of drain verdict |
| claim `Fresh(h)` | CLAIM SQL state=0 branch (`claims.rs:9-23`) | one UPDATE, `generation+1` |
| claim `Renew(h)` | CLAIM SQL state=1 branch | one UPDATE, `GREATEST(lease_until,...)` |
| `Miss(h)` | `StaleLease` (`claims.rs:149`) | rows != work |
| `Resume` | `work/resume.rs` (out of slice, exact lines not re-verified) | `UPDATE state=0, generation+1` |
| `Complete` | `work.rs:76` (out of slice) | `UPDATE state=2` |
| schema `CreateSchema` | `initialize_shared` `CREATE SCHEMA inventory` in tx | 2nd concurrent creator blocks then fails 23505 |
| schema `Publish` | `publish` (`schema.rs:114`) | `INSERT metadata schema_version '14' ON CONFLICT DO NOTHING` |

## Constants and bounds

- CommitGate: `Txns = {p1,p2,p3}`, groups `{g1,g2}`, `p3` exclusive, `p2` reverses order only when `UNSORTED`. `DETECTOR`, `SETTLE_RECHECK`, `UNSORTED` booleans.
- ReplayClaims: `Holders = {r1,r2}`, `MaxGen=3`, `Ttl=2`, `MaxTime=3`, `CHECK_GEN`.
- SchemaBootstrap: `Procs = {p1,p2,p3}`, `Odd={p2}`, `NB=2` batches, `CRASH`, `CHECK_FRESH`, `PUBLISH_EARLY`.

`CHECK_DEADLOCK TRUE` on all configs. Termination is modeled as stutter (`TermStutter` / `Quiescent`), so a deadlock is a real stall, not a finished run.

## Invariants and properties

- CommitGate: `TypeOK`, `MutualExclusion` (no shared holder with an exclusive one), `NoLostDrain` (a settled committer implies the drain was triggered); `LiveSettled` (`<>` all settled, WF per committer). Witness probe: `NoAbortReached`.
- ReplayClaims: `TypeOK`, `MutualOwnership` (at most one live holder per row generation); `TerminalStable` (state 2 is absorbing); `ClaimReturns` (`claiming ~> idle`, WF).
- SchemaBootstrap: `TypeOK`, `ReadyComplete` (ready implies created, all batches done, extensions done), `DigestAgreement` (every initializer's digest equals the expected one), `DoneImpliesReady`; `ReadyStable`, `Terminates` (WF), `Published`.

## Runner output (exact, final run 2026-12-08 17:09)

```
ok   specs/tla/commit-locking/CommitGate.bug_lock_order.expect-violation.cfg (violation found as expected)
ok   specs/tla/commit-locking/CommitGate.bug_no_settle_recheck.expect-violation.cfg (violation found as expected)
ok   specs/tla/commit-locking/CommitGate.cfg (129 distinct states found)
ok   specs/tla/commit-locking/CommitGate.detector_reachable.expect-violation.cfg (violation found as expected)
ok   specs/tla/commit-locking/ReplayClaims.bug_unfenced_renew.expect-violation.cfg (violation found as expected)
ok   specs/tla/commit-locking/ReplayClaims.cfg (13002 distinct states found)
ok   specs/tla/commit-locking/SchemaBootstrap.bug_fresh_overwrite.expect-violation.cfg (violation found as expected)
ok   specs/tla/commit-locking/SchemaBootstrap.bug_publish_early.expect-violation.cfg (violation found as expected)
ok   specs/tla/commit-locking/SchemaBootstrap.cfg (493 distinct states found)
ok   specs/tla/commit-locking/SchemaBootstrap.crash.cfg (2997 distinct states found)
exit=0
```

Per-log detail (TLC `target/tla/commit-locking/*.log`):
- CommitGate.cfg: 182 generated / 129 distinct, temporal `LiveSettled` checked, no violation.
- CommitGate.bug_lock_order: `Error: Deadlock reached.` (55 distinct before deadlock).
- CommitGate.bug_no_settle_recheck: `Invariant NoLostDrain is violated.` (123 distinct).
- CommitGate.detector_reachable: `Invariant NoAbortReached is violated.` (85 distinct): proves `Abort` (40P01 path) fires under UNSORTED.
- ReplayClaims.cfg: 34791 generated / 13002 distinct; temporal checked over 26004 total.
- ReplayClaims.bug_unfenced_renew: `Invariant MutualOwnership is violated.` (120 distinct).
- SchemaBootstrap.cfg: 974 generated / 493 distinct; temporal over 1972 total.
- SchemaBootstrap.crash.cfg: 10895 generated / 2997 distinct.
- SchemaBootstrap.bug_fresh_overwrite: `Invariant DigestAgreement is violated.` (15 distinct).
- SchemaBootstrap.bug_publish_early: `Invariant ReadyComplete is violated.` (7 distinct).

TLC caveat on every passing run: `two distinct states had the same fingerprint` (64-bit fingerprint collision warning). Counts above are TLC's own; the collision probability is negligible at these sizes but the warning is reported, not suppressed.

## Vacuity witnesses

Each passing module has a witness that flips one constant to the known-bad behavior and makes TLC report a violation (the runner accepts only `is violated` or `Deadlock reached`):
- CommitGate: UNSORTED (deadlock), SETTLE_RECHECK=FALSE (lost drain), UNSORTED+DETECTOR (Abort reachable).
- ReplayClaims: CHECK_GEN=FALSE (double holder).
- SchemaBootstrap: CHECK_FRESH=FALSE (digest overwrite), PUBLISH_EARLY=TRUE (ready before objects).

## Findings

1. **Renew fence missing (design decision, reported, not fixed).** `claims.rs:9-23` CLAIM renew branch is authorized by row identity (`scope`, `token`, `bindings`, `context`) and `lease_until`; it takes no caller generation. The `ReplayClaims.cfg` pass therefore assumes `CHECK_GEN=TRUE`, a fence the code does not have (the spec header says so). Code as written violates `MutualOwnership` (witness `bug_unfenced_renew`). `commit/memory_replay/claims/tests.rs:23-43` states "RAM generation is never the PostgreSQL fence", a documented design choice. Fixing it reverses a documented decision, so it is reported, not changed. The passing ReplayClaims result is conditional on the fence or on an external single-replayer-per-sweep guarantee (not in this slice).
2. **Completion is unfenced (outside slice).** `work.rs:76` `UPDATE state=2` has no generation/owner check, so a stale holder can terminal another holder's row. Reported to the owner of `work.rs`; not changed.
3. **Concurrent schema bootstrap fails closed, not retried.** Two `Absent` initializers: the second `CREATE SCHEMA` blocks, then fails with 23505 (`initialize_shared`, `schema.rs:125`). This is fail-closed (no corruption; `DigestAgreement` and `ReadyComplete` hold in the passing model). It is an operator-visible failure, not a retried one, by design (`create_fresh` is also refused unless `Absent`).
4. **40P01 deadlock is not retried.** Grep: no `40P01`/deadlock handling in `crates/engine/src`. `commit.rs:196` retries only `None` from `acquire` (MAX_ATTEMPTS=4, final attempt forces `fallback()`); an SQL error from `acquire` propagates through `?` and is returned to the caller. Sorted group order (`locking.rs:56` comment, BTreeSet) makes the 2-cycle impossible, so the passing model never reaches `Abort`; the detector witness proves the path is reachable when order is unsorted. Not a live bug under the current sorted-order invariant; a defense-in-depth gap.
5. **Shared-lock key namespace not fully modeled.** `lifecycle` uses `lease::lock`/`lock_shared` on the single-argument key `(14)` (`lease.rs:219/226`), distinct from the two-argument `(14,2)` used by the commit gate (`lease.rs:275`, `locking.rs:131`). CommitGate models only the `(14,2)` family. The interaction of `(14)` with `(14,2)` is out of the model: a gap.
6. **Mode fallback not modeled.** `fallback()` (`locking.rs:89`) is one-way Shared→Exclusive, also triggered by `Contended` and by discovery overflow. CommitGate fixes `Mode` per committer, so the transition itself is unverified: a gap.
7. **Out-of-slice, noted only.** `schema/extensions.rs:109-160` CIC uses a try-lock spin loop; not modeled (outside the named slice).
8. **commit.rs orchestration partially reviewed.** Only the retry loop (`:190-232`) and the rollback/continue shape were checked; `persist_and_drain` and `outbox` are not modeled.

## No Rust changes

No Rust was edited, so no `cargo check` or Postgres tests were run. The only changed files are under `specs/tla/commit-locking/`.

## Reference workspace

The additional model covers `references/selection.rs`, `references/write.rs`
and the transaction boundary in `commit.rs`. It assumes the existing reference
fence and a private session. Each of two sources can own one edge to a shared
target. A transaction can apply one or two page replacements before a commit
or rollback. The model checks the resulting edge set and pending endpoints
against a direct replacement after each page. It assumes atomic PostgreSQL
commit and rollback. The PostgreSQL tests in
`crates/engine/tests/postgres_references/staging.rs` check actual transaction
reuse, rollback and pagination across 1,024 sources.
