# harness TLA+ models

Three modules, each with a passing config and at least one `expect-violation` witness.
Run: `JAVA_TOOL_OPTIONS='-Xmx3g' TLC_WORKERS=2 scripts/verify-tla.sh specs/tla/harness`.

## State machines found

| # | Rust path:line | Machine | States | Implicit? | Model |
|---|---|---|---|---|---|
| 1 | `postgres/worker.rs:6` `CreateOutcome` | Fixture create result | Created, NotCreated, Unconfirmed | explicit | FixtureDatabase (`creation` action) |
| 2 | `postgres/worker.rs` run loop + keep/remove channel | Fixture worker lifecycle | fresh, ready, rejected, unconfirmed, removing, finished | implicit (channel + match) | FixtureDatabase `wstate` |
| 3 | `postgres/worker.rs` keep channel | Keep signal | pending, retained, released (dropped sender = released) | implicit (oneshot recv Ok/Err) | FixtureDatabase `keep` |
| 4 | `postgres/database.rs:264` `DropMode` | Drop strength | Forced, Unused | explicit (added this slice) | FixtureDatabase `PRUNE_FORCE` |
| 5 | `postgres/prune.rs` in-use check | Prune skip on SQLSTATE 55006 | skip / drop | implicit (error-code match) | FixtureDatabase `Prune` |
| 6 | `proxy/owner.rs:27` `ListenerState` | Intake | Accepting, Refusing(Manual / Until) | explicit | ProxyLifecycle `intake` |
| 7 | `proxy/owner.rs:23` `ResumePolicy` | Refusal resume | Manual, Until(deadline) | explicit | ProxyLifecycle `Timer`/`Resume` |
| 8 | `proxy/owner.rs` drive/stop | Owner phase | serving, draining, done | implicit (run/drain/stop sequence) | ProxyLifecycle `phase` |
| 9 | `proxy/owner.rs:16` `Event` | Owner event select | Cancel, Command, Joined, Accepted, Resume | explicit | ProxyLifecycle `Cancel`/`Refuse`/`Accept`/`Resume`/`Tick` |
| 10 | `proxy/session.rs:43` `Outcome` | Session end | Completed, Cancelled, Failed | explicit | ProxyLifecycle `Complete` / `Cancel` |
| 11 | `proxy` per-session task | Session task | idle, running, done, aborted | implicit (JoinSet + permit) | ProxyLifecycle `sess` |
| 12 | `proxy/lifecycle.rs:30` `Control` | Control command | Refuse, RefuseFor, Resume | explicit | ProxyLifecycle `Refuse`/`RefuseFor`/`Resume` |
| 13 | `install/graph/download.rs:157-185` `publish` | Downloader publication | run, linked, ok, err (O_TMPFILE inode: none, partial, full) | implicit | Publication `dph`, `tmp` |
| 14 | `install/graph/receipt.rs:173` `PublicationPhase` | Receipt write observation | Before, After | explicit (test hook) | not modeled separately (folded into Publication `iph`) |
| 15 | `install/graph/receipt.rs:131-203` receipt write/link | Installer publication | idle, locked, staged, committed, failed, released | implicit (ownership claim + NOREPLACE link) | Publication `iph`, `receipt`, `holding` |
| 16 | `install/graph/receipt.rs:17` `PublicationError` | Uncommitted vs Committed error | Uncommitted, Committed | explicit | Publication `iph` committed/failed |

## Refinement map

| TLA action | Rust |
|---|---|
| FixtureDatabase `Create*` | `postgres/creation.rs` CREATE DATABASE + `worker.rs` `CreateOutcome` |
| FixtureDatabase `ConnLost` | unconfirmed settlement path in `worker.rs` |
| FixtureDatabase `Keep` / `Drop(keep sender)` | `worker.rs` keep oneshot send / recv Err |
| FixtureDatabase `Remove` | `database.rs` `drop_database(.., DropMode::Forced)` (creation.rs:52) |
| FixtureDatabase `Prune` | `prune.rs` `drop_database(.., DropMode::Unused)`; SQLSTATE 55006 skip |
| ProxyLifecycle `Accept` | `owner.rs` `admit()` permit + `accept()` + spawn |
| ProxyLifecycle `Complete` / `Cancel` | `session.rs` Outcome; `owner.rs` JoinSet join |
| ProxyLifecycle `Refuse*` / `Resume` / `Timer` | `owner.rs` `ListenerState` transitions, `lifecycle.rs` `Control` |
| ProxyLifecycle `Fault` | `owner.rs` owner-fatal return (rebind / accept io error) |
| ProxyLifecycle `StopOnCancel` / `Abort` | `owner.rs` stop(); `tasks.abort_all()` after DRAIN_TIMEOUT |
| Publication `Dl*` | `download.rs` publish: sync_all, linkat(NOREPLACE), EEXIST->require_existing, parent sync |
| Publication `Inst*` | `receipt.rs` write_receipt_observed: sync_all, linkat, store fsync(parent) |
| Publication `PowerLoss` | crash of the whole model; unsynced content/links are lost |

## Constants and bounds

- FixtureDatabase: `Names = {d1, d2}`, `MaxConns = 1`, `PRUNE_FORCE` FALSE (passing) / TRUE (witness).
- ProxyLifecycle: `MaxConn = 2`, `MaxAccepts = 3` (2 for noabort witness); `BUG_BIASED`, `BUG_NO_ABORT` witnesses.
- Publication: `DProcs = {d1, d2}`, `IProcs = {i1, i2}`, `CRASH = TRUE` for passing; `BUG_LINK_BEFORE_SYNC`, `BUG_NO_LOCK`, `BUG_RECEIPT_OVERWRITE` witnesses.
- `CHECK_DEADLOCK TRUE` in every cfg. `Terminated` (phase = done) is an UNCHANGED terminal state, so it is not reported as a deadlock; any other stuck state is.

## Invariants and properties

- FixtureDatabase: TypeOK, ConnsOnlyWhileExists, NoPruneKillsConnected; PROPERTY ReleasedIsRemoved (WF on Remove).
- ProxyLifecycle: TypeOK, NoLateSpawn, PermitsBounded, ClosedWhenDone (done => no running session), Conservation, AbortOnlyAfterTimeout; PROPERTY ShutdownCompletes (cancelled ~> done).
- Publication: TypeOK, NoTornName, NoTornReceipt, MutualExclusion (one installer holds the lock), DownloadOkHasGood, ReceiptOfCommitted; PROPERTIES GoodStable, ReceiptStable.

## Runner output (exact, from `/tmp/harness-tla-run.txt`, EXIT=0)

```
ok   specs/tla/harness/FixtureDatabase.cfg (625 distinct states found)
ok   specs/tla/harness/FixtureDatabase.forceprune.expect-violation.cfg (violation found as expected)
ok   specs/tla/harness/ProxyLifecycle.biased.expect-violation.cfg (violation found as expected)
ok   specs/tla/harness/ProxyLifecycle.cfg (742 distinct states found)
ok   specs/tla/harness/ProxyLifecycle.noabort.expect-violation.cfg (violation found as expected)
ok   specs/tla/harness/Publication.cfg (2366 distinct states found)
ok   specs/tla/harness/Publication.linkbeforesync.expect-violation.cfg (violation found as expected)
ok   specs/tla/harness/Publication.nolock.expect-violation.cfg (violation found as expected)
ok   specs/tla/harness/Publication.overwrite.expect-violation.cfg (violation found as expected)
EXIT=0
```

## Vacuity witnesses

- `FixtureDatabase.forceprune.expect-violation.cfg`: `PRUNE_FORCE = TRUE` (prune uses WITH (FORCE)) violates NoPruneKillsConnected. This is the pre-fix behavior.
- `ProxyLifecycle.biased.expect-violation.cfg`: `BUG_BIASED` (accept may win over a pending cancel) violates NoLateSpawn.
- `ProxyLifecycle.noabort.expect-violation.cfg`: `BUG_NO_ABORT` (drain timeout never aborts sessions) leaves a draining owner with a hung session and no enabled action; TLC reports this as a deadlock (CHECK_DEADLOCK TRUE).
- `Publication.linkbeforesync.expect-violation.cfg`: link before content sync violates NoTornName / NoTornReceipt after PowerLoss.
- `Publication.nolock.expect-violation.cfg`: no ownership lock violates MutualExclusion.
- `Publication.overwrite.expect-violation.cfg`: receipt overwrite violates ReceiptStable.

## Real bug fixed (Rust)

- **Prune killed other processes' fixture databases.** `postgres/prune.rs` dropped aged `inv_t_*` databases with `DROP DATABASE ... WITH (FORCE)`, which terminates live backends of another test process. Fixed: `database.rs` `DropMode { Forced, Unused }`; prune uses `Unused` and treats SQLSTATE 55006 (object_in_use) as "skip". Owner-initiated removal (`creation.rs:52`) keeps `Forced`.
- Regression test: `postgres/database/tests.rs::prune_drop_refuses_database_with_live_session_and_leaves_it_intact` (Postgres fixture run: PASSED; see Rust checks below).
- Model: FixtureDatabase `PRUNE_FORCE = FALSE` passes; `TRUE` is the witness.

## Findings reported, not fixed

1. **Owner-fatal errors take the whole proxy down (`proxy/owner.rs`).** A rebind failure on `Event::Resume` (e.g. EADDRINUSE) and an io error on `Accepted` return from `drive()`. `stop()` then cancels all sessions and the listener stays unavailable; no restart path. Modeled as `Fault` in ProxyLifecycle. Design decision (retry vs. fail closed); owner is in-slice but the policy is a design call, so left as is.
2. **Age-only prune can drop an idle but live fixture (`postgres/prune.rs`).** A database older than the age threshold whose owner is between connections (zero backends) is dropped by `Unused`. Model: FixtureDatabase `Prune` is allowed when `conns = 0`. The owner then fails its next connect. Mitigation would need a lease/heartbeat table; design decision, not changed.
3. **EEXIST publication path does not fsync the parent (`install/graph/download.rs:180`).** When `linkat` returns EEXIST, `require_existing` checks the digest and returns Ok without `parent.sync_all()`. The winning link may not be durable after a power loss, so this process can report success for a name that disappears. Modeled as a comment in Publication (`dph` err/ok branch) but not as a violated invariant (no durability invariant is checked for the EEXIST branch). Low severity; the fix is one fsync on that branch, reported rather than applied because it changes durability semantics outside the tested path.

## Not made explicit

- `PublicationPhase` (receipt.rs:173) is a test-observation hook, not a runtime state; it is folded into the publication model.
- Download byte-budget and retry bookkeeping (`download.rs:37-90`) are pure arithmetic; not state machines for concurrency.

## Excluded state-like enums

- `PublicationError` (receipt.rs:17): error classification only, modeled through `iph`.
- Display/log filter enums (pure transformations) and `proxy/state.rs` counters, `proxy/message.rs` `Status` (Informational/Bodyless/Body, response-length classification, pure function of the status code), `Framing`, `Metadata`: no concurrent transitions.

## Rust checks

- `cargo check --locked -p inventory-harness --all-targets`: CHECK_EXIT=0.
- Fixture regression: `cargo run --locked -p inventory-harness --bin inventory-harness -- postgres fixture -- cargo test --locked -p inventory-harness prune_drop_refuses_database_with_live_session_and_leaves_it_intact`: PASSED (PG_EXIT=0).
- Broader `postgres_` prune filter run: queued behind a cargo artifact-directory lock held by another agent; result pending at time of writing.
