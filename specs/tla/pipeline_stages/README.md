# Pipeline stage models (TLA+)

Three TLA+ models of staged-pipeline state machines in `aws-inventory-v2`, checked with TLC 2026.12.06.
Run each from this directory: `tlc <Spec>.tla <Spec>.cfg` (`sany <Spec>.tla` parses).

| Spec | Machine | TLC result |
|---|---|---|
| `HarnessWorkflow.tla` / `.cfg` | E2E stage workflow (Baseline, Seed, Sweep, Counts, Resweep) | No error. 111 generated, 59 distinct, depth 12. |
| `DatabaseScenario.tla` / `.cfg` | cmdb-bench database case: Phase {Insert, TagUpdate, Replay}, State {Loaded, Analyzed, Vacuumed} | No error. 423 generated, 252 distinct, depth 7. |
| `ChildSupervision.tla` / `.cfg` | cmdb-bench child worker supervision (ChildOutcome, spawn, timeout, kill, reap) | No error. 188 generated, 146 distinct, depth 8. |

No TLC invariant or property was violated, so no potential bug was found by model checking. Section 4 lists code observations that the models do not flag as violations.

Each spec was also mutation-checked in a scratch copy (not in this directory). Removing the recorded-failure guard from Counts (`HarnessWorkflow`, `Stage4Ok`) makes `ResweepNeedsCleanCounts` fail, and changing the classification to return `Passed` for a non-zero exit makes `PassedIsWitnessed` fail. The invariants therefore reject bad behaviour and are not vacuous.

---

## 1. HarnessWorkflow (`HarnessWorkflow.tla`)

Source: `crates/harness/src/e2e/workflow.rs`, `crates/harness/src/e2e.rs`, `crates/harness/src/e2e/collector.rs`, `crates/harness/src/e2e/outcome.rs`.

### States

- `phase`: `ready`, `running`, `ok`, `failed`, `interrupted`, `closed`
- `cur`: index of the current stage (1 to 5), or 6 when all stages have returned Ok
- `ran`: sequence of stage names started so far
- `failed`: `Run.failed` is set (a soft failure was recorded)
- `baseline`: `Run.baseline` is captured
- `verdict`: `none`, `pass`, `fail`, set by cleanup

### Transitions

| From | To | Trigger | Source |
|---|---|---|---|
| ready | running | `Start`: fold starts stage `cur` | workflow.rs:55-73 |
| running (Baseline) | ready | Ok, or soft failure (sets `failed`), both set `baseline` | workflow.rs:55-73; e2e.rs:91-98, 125-144 |
| running (Baseline) | failed | hard Err | workflow.rs:64-68 |
| running (Seed) | ready / failed | Ok / Err | workflow.rs:55-73; e2e/seed.rs |
| running (Sweep) | ready | Ok, or soft failure (sets `failed`) | e2e.rs:125-144 (first_failure at :141) |
| running (Sweep) | failed | collector exit not accepted, or Err | e2e/collector.rs:128-130; e2e/outcome.rs:30-44 |
| running (Counts) | ready | only if `baseline` and not `failed` | e2e.rs:100-123 (ok_or at :103; reject_recorded_failure at :122) |
| running (Counts) | failed | Err (baseline missing, recorded failure, or mismatch) | e2e.rs:100-123, 155-163 |
| running (Resweep) | ok | Ok (failed==0 and resource_writes==0) | e2e.rs:136-138 |
| running (Resweep) | failed | Err | e2e.rs:136-138 |
| ready / running | interrupted | ctrl-c arm of select wins; stage future dropped | workflow.rs:35-42 |
| ok / failed / interrupted | closed | `Finish`: stack and database cleanup; cleanup error turns ok into fail | workflow.rs:44-51; e2e.rs:71-87 |

### Invariants

- `TypeOK`
- `StageOrder`: `ran` is always a prefix of `<<baseline, seed, sweep, verify-counts, resweep>>` (workflow.rs:55-73)
- `CountsNeedsBaseline`: Counts started implies baseline captured (e2e.rs:101-103)
- `ResweepNeedsCleanCounts`: Resweep started implies no recorded failure (e2e.rs:122)
- `NoFalsePass`: verdict `pass` implies all stages Ok, no recorded failure, baseline captured
- `CleanupAlwaysRuns`: closed if and only if a verdict exists (workflow.rs:44 runs on every path)
- `StopAfterFailure` (action property): once failed or interrupted, no stage is started
- `EventuallyClosed` (liveness, weak fairness on `Next`)

### TLC result

Pass. 59 distinct states, depth 12, no deadlock (`Terminated` stutters in the closed state).

### Findings

- No model violation.
- Baseline and Sweep soft failures do not stop the workflow. Seed still runs after a Baseline soft failure. The run is rejected only at Counts. This is intended by the code, but it means a failing baseline costs a full seed before the error surfaces.
- `drive_until` (workflow.rs:44-51) always runs `finish` once the stage fold ends, so cleanup runs on error and interrupt paths. Confirmed by the model.

### Simplifications

- Stage outcomes are nondeterministic. The contents of the verify summary are not modelled.
- `keep` mode in `Run::finish` (e2e.rs:72-83), which waits for ctrl-c, is not modelled. Only the `finish` result is.
- The interrupt is modelled as one atomic step. The real select drops the stage future.

---

## 2. DatabaseScenario (`DatabaseScenario.tla`)

Sources: `crates/cmdb-bench/src/suite/database/types.rs`, `write.rs`, `read.rs`, `fixture.rs`, `overlap.rs` (not modelled separately), `crates/cmdb-bench/src/suite/database.rs`, `crates/cmdb-bench/src/pipeline.rs`.

### States

- `kind`: `insert`, `tagupdate`, `replay`, `read`, `export`, `ready` (fixed at Init)
- `rstate`: `loaded`, `analyzed`, `vacuumed` (fixed at Init; `ready` always analyzes, read.rs:330-331)
- `pc`: index into the plan for this kind
- `status`: `running`, `ok`, `failed`, `closed`
- `dbOpen`, `autovacOn`, `stats` (`none`, `analyzed`, `vacuumed`), `inserted`, `tagged`, `replayed`

Plans (step names):

- insert: `Insert`
- tagupdate: `Insert`, `TagUpdate`
- replay: `Insert`, `TagUpdate`, `Replay`
- read / export / ready: `Insert`, `State`, `Query`

### Transitions

| From | To | Trigger | Source |
|---|---|---|---|
| (init) | running | database created; autovacuum disabled for read/export | database.rs:28-41; fixture.rs:77-79 |
| running | running | `StepOk` Insert (`pc++`, `inserted`) | write.rs:83-100; pipeline.rs:275-300 |
| running | running | `StepOk` TagUpdate (needs `inserted`) | write.rs:64-80; types.rs:330-334 |
| running | running | `StepOk` Replay (needs `tagged`) | write.rs:73-80; pipeline.rs:228-233 |
| running | running | `StepOk` State (needs `inserted`): ANALYZE / VACUUM ANALYZE / none | read.rs:19-20, 249-250, 330-331; fixture.rs:107-118 |
| running | running | `StepOk` Query (needs `inserted`; needs autovacuum off for read/export) | read.rs:12-20, 243-252; fixture.rs:77-79 |
| running | failed | `StepFail` at any step (pipeline stops at first Err) | pipeline.rs:228-233 |
| running | ok | plan finished | write.rs:64-80 |
| running | running | `AutoAnalyze` (only while autovacuum enabled) | fixture.rs:77-79 (model abstraction) |
| ok / failed | closed | `Close`: database finish always runs | database.rs:43-51, 54-72 |

### Invariants

- `TypeOK`
- `PhaseOrder`: `tagged` implies `inserted`; `replayed` implies `tagged` (pipeline.rs:228-233; write.rs:73-80)
- `PlanOrder`: `pc` stays within the plan for each kind
- `ReadsSeeNoAutovacuum`: a live read/export DB has autovacuum disabled (fixture.rs:77-79)
- `StatsPinned`: for read/export with a non-loaded state, `stats` equals the requested state after the State step
- `DbLifecycle`: closed if and only if the database is not open
- `NoSuccessWithoutPlan`: status `ok` implies the plan is complete
- `StopAfterFailure` (action property): after failure, the only step is `Close`
- `EventuallyClosed` (liveness)

### TLC result

Pass. 252 distinct states, depth 7, deadlock check on.

### Findings

- No model violation.
- `StatsPinned` and `ReadsSeeNoAutovacuum` hold only because `fixture.rs:77-79` disables autovacuum before the State step. The model does not cover tables outside the list `resources`, `tags`, `resource_scopes`, and the DynamoDB table (fixture.rs:129). Tables written by seeding, such as the sweep manifest and works tables, keep autovacuum enabled. I did not check whether any read path touches them, so this is an open question, not a confirmed issue.
- `pipeline.rs:251-273` (`validate_phase_totals`) and `write.rs:419-431` require `changed == 0` and `deleted == 0` for every phase, including TagUpdate. This is not checked here. The model treats step success as opaque.

### Simplifications

- The case kind and state are chosen once at Init. The real driver runs one case per fresh database.
- Each step is a single nondeterministic ok/fail choice. Oracle checks and totals are not modelled.
- The shape is assumed non-empty.
- The autovacuum action is abstracted as one ANALYZE-like action enabled only while `autovacOn`.
- Store and pool close ordering (`fixture.rs:83-89`, with `Arc::try_unwrap`) is not modelled.

---

## 3. ChildSupervision (`ChildSupervision.tla`)

Source: `crates/cmdb-bench/src/suite/process.rs` (execute 187-248, spawn 250-273, wait 281-296, child_result 298-329, worker 394-429).

### States

- `phase`: `idle`, `waiting`, `killing`, `classify`, `cleanup`, `validate`, `done`
- `child`: `none`, `alive` (not reaped by the supervisor), `reaped`
- `pending`: `TimedOut` or `Cancelled` (the trigger), `killSent`
- `outcome`: `Exited`, `TimedOut`, `Cancelled`, `Unconfirmed`
- `exitSuccess`, `response` (`absent`/`ok`), `workerPassed`
- `result`: `Passed`, `Failed`, `TimedOut`, `Cancelled`
- `cleanup`: `notrun`, `ok`, `failed`, `deferred`
- `dbWorkload` (boolean, fixed at Init)

### Transitions

| From | To | Trigger | Source |
|---|---|---|---|
| idle | waiting | `Spawn`: child spawned, `kill_on_drop(true)` | process.rs:206, 250-273 |
| waiting | classify | `ExitOwn`: child exits on its own, reaped by `child.wait()` | process.rs:281-288 |
| waiting | killing | `Trigger`: deadline (TimedOut) or cancel (Cancelled) | process.rs:286-290 |
| killing | classify | `KillSignalErr`: `start_kill()?` fails, outcome Unconfirmed, no kill sent | process.rs:291 |
| killing (sent) | killing | `KillSignalled`: `start_kill()` Ok | process.rs:291 |
| killing (sent) | classify | `KillReaped`: reaped within 15s, outcome = trigger | process.rs:292-295 |
| killing (sent) | classify | `KillTimeout`: 15s elapsed, outcome Unconfirmed, child not reaped | process.rs:292-294 |
| classify | cleanup | `Classify`: `child_result` mapping | process.rs:298-329 |
| cleanup | validate | `Cleanup`: DB cleanup, deferred when outcome Unconfirmed, cleanup Err gives Failed | process.rs:215-241 |
| validate | done | `Validate`: `validate_worker_result` may demote Passed to Failed | process.rs:242-244, 331-348 |

### Invariants

- `TypeOK`
- `KilledAndReapedOnTimeout`: outcome TimedOut or Cancelled implies `killSent` and reaped (process.rs:291-295)
- `ReapedUnlessUnconfirmed`: any non-Unconfirmed outcome implies reaped
- `CleanupOnlyAfterReap`: DB cleanup ran only after the child was reaped (process.rs:215-230)
- `DeferredOnlyWhenUnconfirmed`: deferred cleanup happens only for an Unconfirmed DB workload
- `PassedIsWitnessed`: Passed implies an Exited outcome, exit success, worker Passed, and a response file (process.rs:314-320)
- `PassedNeedsCleanup`: a final Passed on a DB workload has cleanup ok (process.rs:235-241)
- `ResultAfterClassify`, `ResultIffDone`
- `EventuallyDone` and `KillEventuallyResolves` (liveness, weak fairness)

### TLC result

Pass. 146 distinct states, depth 8, deadlock check on.

### Findings

- No model violation. The timeout and cancel paths reap the child before reporting TimedOut or Cancelled, as the code intends.
- `process.rs:291`: if `start_kill()` returns Err, `wait()` returns Err and the worker is not sent a kill from this function. The worker is only signalled if the `Child` is dropped with `kill_on_drop(true)`. The result is Failed, and DB cleanup is deferred. I did not verify tokio's `start_kill` error behaviour, so this is a code observation and not a confirmed leak.
- `process.rs:215-230`: when the kill wait is unconfirmed on a DB workload, the database is left registered. The code comment says this is intended.
- `crates/harness/src/e2e/collector.rs:138-143` (not in this spec): on timeout, `child.kill().await?` replaces the "exceeded" error with the kill error if the kill fails. This is cosmetic. The collector wait is not modelled.

### Simplifications

- `kill_on_drop` is not modelled as reaping.
- The worker's exit status, response, and internal status are independent nondeterministic booleans.
- Cleanup and validation failures are nondeterministic.
- Only one worker per model run. The `execute_all` loop is not modelled, nor is cancellation after a previous case.

---

## 4. Not modelled or unverified

- `overlap.rs` and `retirement.rs` reuse the same fixture and phase machinery. They are not modelled separately.
- The pipeline `native::consume_and_check` graph step, run after each phase in `run_phase` (pipeline.rs:275-300 region), is not modelled.
- Harness `verify.rs` count checks are summarised as one stage outcome.
