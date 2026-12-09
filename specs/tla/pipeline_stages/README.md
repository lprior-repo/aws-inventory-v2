# Pipeline stage models (TLA+)

Three TLA+ models of staged-pipeline state machines in `aws-inventory-v2`, checked with TLC 2026.12.06.
Run each from this directory: `tlc <Spec>.tla <Spec>.cfg` (`sany <Spec>.tla` parses).

| Spec | Machine | TLC result |
|---|---|---|
| `HarnessWorkflow.tla` / `.cfg` | E2E stage workflow (Baseline, Seed, Sweep, Counts, Resweep) | No error. 111 generated, 59 distinct, depth 12. |
| `DatabaseScenario.tla` / `.cfg` | cmdb-bench database case: Phase {Insert, TagUpdate, Replay}, State {Loaded, Analyzed, Vacuumed} | No error. 534 generated, 279 distinct, depth 7. |
| `ChildSupervision.tla` / `.cfg` | cmdb-bench child worker supervision (ChildOutcome, spawn, timeout, kill, reap) | No error. 202 generated, 156 distinct, depth 8. |

No TLC invariant or property was violated, so no potential bug was found by model checking. Section 4 lists code observations that the models do not flag as violations.

Key invariants were checked in the 2026-12-08 review by mutation probes in a scratch copy (not in this directory), and the mutants that should fail do fail. Structurally implied invariants (for example `TypeOK`, `StageOrder`) were not probed separately. Examples: removing the `~failed` guard from Counts (`HarnessWorkflow`, `Stage4Ok`) makes `ResweepNeedsCleanCounts` fail; making `ClassifyResult` ignore the exit status (`ChildSupervision`) makes `PassedIsWitnessed` fail. See the `## Review` section at the end for the full list and the corrections made in that review.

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
| running (Sweep) | failed | collector exit not accepted, or Err | e2e/collector.rs:128; e2e/outcome.rs:30-44 |
| running (Counts) | ready | only if `baseline` and not `failed` | e2e.rs:100-123 (ok_or_else at :104; reject_recorded_failure at :122) |
| running (Counts) | failed | Err (baseline missing, recorded failure, or mismatch) | e2e.rs:100-123, 155-163 |
| running (Resweep) | ok | Ok (failed==0 and resource_writes==0) | e2e.rs:136-138 |
| running (Resweep) | failed | Err | e2e.rs:136-138 |
| ready / running | interrupted | ctrl-c arm of select wins; stage future dropped | workflow.rs:35-42 |
| ok / failed / interrupted | closed | `Finish`: stack and database cleanup; cleanup error turns ok into fail | workflow.rs:44-51; e2e.rs:71-87 |

### Invariants

- `TypeOK`
- `StageOrder`: `ran` is always a prefix of `<<baseline, seed, sweep, verify-counts, resweep>>` (workflow.rs:55-73)
- `CountsNeedsBaseline`: Counts started implies baseline captured (e2e.rs:101-104)
- `ResweepNeedsCleanCounts`: Resweep started implies no recorded failure (e2e.rs:122)
- `NoFalsePass`: verdict `pass` implies all stages Ok, no recorded failure, baseline captured
- `CleanupAlwaysRuns`: closed if and only if a verdict exists (workflow.rs:44 runs on every path)
- `StopAfterFailure` (action property): once failed or interrupted, no stage is started
- `EventuallyClosed` (liveness, weak fairness on `Next`)

### TLC result

Pass. 111 generated, 59 distinct states, depth 12, no deadlock (`Terminated` stutters in the closed state).

### Findings

- No model violation.
- Baseline and Sweep soft failures do not stop the workflow. Seed still runs after a Baseline soft failure. The run is rejected only at Counts. This is intended by the code, but it means a failing baseline costs a full seed before the error surfaces. Re-checked in the review: `Run::baseline` (e2e.rs:91-98) calls `sweep` and only propagates a hard error, so the capture still runs after a soft failure.
- `drive_until` (workflow.rs:35-53) always runs `finish` once the stage fold ends, so cleanup runs on error and interrupt paths. Confirmed by the model.

### Simplifications

- Stage outcomes are nondeterministic. The contents of the verify summary are not modelled.
- `keep` mode in `Run::finish` (e2e.rs:72-83), which waits for ctrl-c, is not modelled. Only the `finish` result is.
- The interrupt is modelled as one atomic step. The real select drops the stage future.

---

## 2. DatabaseScenario (`DatabaseScenario.tla`)

Sources: `crates/cmdb-bench/src/suite/database/types.rs`, `write.rs`, `read.rs`, `fixture.rs`, `crates/cmdb-bench/src/suite/database.rs`. The `pipeline.rs` file is cited only for the shared `Phase` enum: the database case does not run through `pipeline::run` or `run_phase` (those belong to the separate `pipeline` command, `main.rs:223`). `overlap.rs` and `retirement.rs` are not modelled (section 4).

### States

- `kind`: `insert`, `tagupdate`, `replay`, `read`, `export`, `ready` (fixed at Init)
- `rstate`: `loaded`, `analyzed`, `vacuumed` (fixed at Init; `ready` always analyzes, read.rs:330-331)
- `pc`: index into the plan for this kind
- `status`: `running`, `ok`, `failed`, `closed`
- `verdict`: `none`, `pass`, `fail` (set at close)
- `dbOpen`, `autovacOn`, `stats` (`none`, `analyzed`, `vacuumed`), `inserted`, `tagged`, `replayed`

Plans (step names):

- insert: `Insert`
- tagupdate: `Insert`, `TagUpdate`
- replay: `Insert`, `TagUpdate`, `Replay`
- read / export / ready: `Insert`, `State`, `Query`

### Transitions

| From | To | Trigger | Source |
|---|---|---|---|
| (init) | running | database created; autovacuum disabled for read/export on the fixture tables | database.rs:28-41; fixture.rs:65-81, 77-79 |
| running | running | `StepOk` Insert (`pc++`, `inserted`); also the seed for non-Insert kinds | write.rs:70-72, 83-100, 144-162 |
| running | running | `StepOk` TagUpdate (needs `inserted`) | write.rs:73-80; types.rs:330-334 |
| running | running | `StepOk` Replay (needs `tagged`) | write.rs:73-80 |
| running | running | `StepOk` State (needs `inserted`): ANALYZE / VACUUM ANALYZE / none | read.rs:19-20, 249-250, 330-331; fixture.rs:107-118 |
| running | running | `StepOk` Query (needs `inserted`; needs autovacuum off for read/export) | read.rs:13-25 (measure), 243-255 (export); fixture.rs:77-79 |
| running | failed | `StepFail` at any step (the `?` at each step stops the case) | write.rs:64-80; read.rs:19-20 |
| running | ok | plan finished | write.rs:64-80 |
| running | running | `AutoAnalyze` (only while autovacuum enabled) | model abstraction of autovacuum; fixture.rs:77-79 |
| ok / failed | closed, verdict | `Close`: cleanup always runs; a cleanup Err turns `ok` into `fail` | database.rs:43-51, 54-72 (fixture.close Err at :66-67) |

### Invariants

- `TypeOK`
- `PhaseOrder`: `tagged` implies `inserted`; `replayed` implies `tagged` (write.rs:73-80). Enforced by the plan order and by the StepOk guards.
- `PlanOrder`: `pc` stays within the plan for each kind
- `ReadsSeeNoAutovacuum`: a live read/export DB has autovacuum disabled (fixture.rs:77-79). See Findings.
- `StatsPinned`: for read/export with a non-loaded state, `stats` equals the requested state after the State step
- `DbLifecycle`: closed if and only if the database is not open
- `VerdictIffClosed`: a verdict exists exactly when the run is closed
- `PassNeedsPlan`: verdict `pass` implies the plan was complete
- `NoSuccessWithoutPlan`: status `ok` implies the plan is complete
- `StopAfterFailure` (action property): after failure, the only step is `Close`
- `EventuallyClosed` (liveness)

### TLC result

Pass. 534 generated, 279 distinct states, depth 7, deadlock check on (initial states: 18, 6 kinds x 3 rstates).

### Findings

- No model violation.
- Cleanup verdict: the review added the transition that `database.rs:43-51` and `66-67` need. A cleanup Err turns an `ok` run into a failure. The earlier model set the closed state without a verdict. `PassNeedsPlan` and `VerdictIffClosed` are new.
- Autovacuum (open question from the first version, partly resolved in the review). `fixture.rs:129` disables autovacuum only on four tables: `resources`, `tags`, `resource_scopes`, and the DynamoDB table. The read path also joins `inventory.tag_observations`: the keyset resource page in `crates/inventory-read/src/pg/queries.rs:95-118` uses `METADATA_JOINS` (queries.rs:10, 116), which left-joins that table, and the metadata queries at queries.rs:137-163 use the same builder. The seed writes it (`crates/engine/src/inventory/postgres/commit/tags.rs:15, 65`). So autovacuum stays enabled on `tag_observations` during read and export cases, and the model's single `autovacOn` flag over-approximates the disabled set. I did not trace every reader query, so other reads may exist. The model does not show whether an autovacuum ANALYZE of `tag_observations` changes read results or timings. This is an unmodelled path, not a verified defect.
- `ReadsSeeNoAutovacuum` and `StatsPinned` hold because `autovacOn` is assigned only at Init. They are not vacuous: setting `autovacOn = TRUE` for read kinds in Init makes `ReadsSeeNoAutovacuum` fail, and letting `AutoAnalyze` fire on read kinds makes `StatsPinned` fail (both probed). What they check is the setup assumption, not a transition.
- `PhaseOrder` is enforced redundantly. Reordering `Plan(tagupdate)` alone does not violate it, because the `inserted` guard on TagUpdate blocks the step and the run fails. Removing that guard and reordering the plan does violate it.
- `validate_totals` (write.rs:419-436) requires `changed == 0` and `deleted == 0` for every phase, including TagUpdate and Replay. This is not checked here. The model treats step success as opaque. The `pipeline.rs:251-273` `validate_phase_totals` applies to the separate `pipeline` command, not to this case.

### Simplifications

- The case kind and state are chosen once at Init. The real driver runs one case per fresh database.
- Each step is a single nondeterministic ok/fail choice. Oracle checks and totals are not modelled.
- The shape is assumed non-empty.
- The autovacuum action is abstracted as one ANALYZE-like action enabled only while `autovacOn`, with one flag for the four listed tables (see Findings).
- Store and pool close ordering (`fixture.rs:83-89`, with `Arc::try_unwrap`) is not modelled. The cleanup error is one nondeterministic bit covering both `fixture.close` and `database.finish`.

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
| idle | done | `SpawnErr`: a pre-spawn `?` fails (scratch dir, request write, spawn, PID). execute returns Err; execute_all records Failed; no DB cleanup | process.rs:194-213, 133-142 |
| waiting | classify | `ExitOwn`: child exits on its own, reaped by `child.wait()` | process.rs:281-288 |
| waiting | classify | `ExitErr`: `child.wait()` returns Err (`status?`); outcome Unconfirmed; child not reaped | process.rs:287 |
| waiting | killing | `Trigger`: deadline (TimedOut) or cancel (Cancelled) | process.rs:286-290 |
| killing | classify | `KillSignalErr`: `start_kill()?` fails, outcome Unconfirmed, no kill sent | process.rs:291 |
| killing (sent) | killing | `KillSignalled`: `start_kill()` Ok | process.rs:291 |
| killing (sent) | classify | `KillReaped`: reaped within 15s, outcome = trigger | process.rs:292-295 |
| killing (sent) | classify | `KillTimeout`: 15s elapsed (map_err) or child.wait() Err (`??`); outcome Unconfirmed, child not reaped | process.rs:292-294 |
| classify | cleanup | `Classify`: `child_result` mapping | process.rs:298-329 |
| cleanup | validate | `Cleanup`: DB cleanup, deferred when outcome Unconfirmed, cleanup Err gives Failed | process.rs:215-241 |
| validate | done | `Validate`: `validate_worker_result` may demote Passed to Failed | process.rs:242-244, 331-348 |

### Invariants

- `TypeOK`
- `KilledAndReapedOnTimeout`: outcome TimedOut or Cancelled implies `killSent` and reaped (process.rs:291-295)
- `KillReapedReportsTrigger`: after a successful kill-and-reap the outcome is the trigger (process.rs:292-295). Added in the review.
- `ReapedUnlessUnconfirmed`: any non-Unconfirmed outcome implies reaped
- `CleanupOnlyAfterReap`: DB cleanup ran only after the child was reaped (process.rs:215-230)
- `DeferredOnlyWhenUnconfirmed`: deferred cleanup happens only for an Unconfirmed DB workload
- `PassedIsWitnessed`: Passed implies an Exited outcome, exit success, worker Passed, and a response file (process.rs:314-320)
- `PassedNeedsCleanup`: a final Passed on a DB workload has cleanup ok (process.rs:235-241)
- `ResultAfterClassify`, `ResultIffDone`
- `EventuallyDone` and `KillEventuallyResolves` (liveness, weak fairness)

### TLC result

Pass. 202 generated, 156 distinct states, depth 8, deadlock check on (two initial states, one per `dbWorkload` value).

### Findings

- No model violation. The timeout and cancel paths reap the child before reporting TimedOut or Cancelled, as the code intends.
- The review added `SpawnErr` and `ExitErr`, and extended the `KillTimeout` note to the `child.wait()` io error at process.rs:294. The earlier model had no transition for these error returns.
- `KillReapedReportsTrigger` is new. Before it, nothing checked that a successful kill reports the trigger outcome (process.rs:292-295 returns `outcome`). A probe that made `KillReaped` report `Unconfirmed` passed all earlier invariants and now fails this one.
- `process.rs:291` (confirmed by code reading): if `start_kill()` returns Err, `wait()` returns Err and this function sends no kill. `execute()` then sees `outcome` as Err, which gives Failed and deferred DB cleanup (process.rs:215-217, 231-233). The `Child` is dropped at the end of `execute()` with `kill_on_drop(true)` (process.rs:268), which is the only remaining signal path. Whether tokio's `start_kill` error leaves the process running is not verified here (no tokio source in the local cargo registry). The leak claim therefore stays a code observation, not a confirmed leak.
- `process.rs:215-230` (confirmed as intended): when the wait is unconfirmed on a DB workload, the database is left registered. The code comment at process.rs:216-217 says so ("database cleanup deferred, retain its registration ledger").
- `crates/harness/src/e2e/collector.rs:138-143` (confirmed, not in this spec): on timeout, `child.kill().await?` at :139 returns the kill error, and the "collector exceeded ..." error at :140-142 is not returned when the kill fails. This only changes which error is reported. The collector wait is not modelled.
- The worker writes only `Passed` or `Failed` (process.rs:405-417), so the two-valued worker status in the model is complete. The identity check in `validate_worker_result` can change only the reason text for a non-Passed result, not its status.

### Simplifications

- `kill_on_drop` is not modelled as reaping.
- The worker's exit status, response, and internal status are independent nondeterministic booleans.
- Cleanup and validation failures are nondeterministic.
- Only one worker per model run. The `execute_all` loop is not modelled, nor is cancellation after a previous case.

---

## 4. Not modelled or unverified

- `overlap.rs` and `retirement.rs` reuse the same fixture and phase machinery. They are not modelled separately.
- The `pipeline` command's `native::consume_and_check` graph step, run after each phase in `pipeline.rs` `run_phase` (pipeline.rs:275-300), is not modelled. That is a separate command from the database case.
- Harness `verify.rs` count checks are summarised as one stage outcome.
- Tables read by the reader but not disabled by the fixture (for example `inventory.tag_observations`) are not separately modelled (section 2, Findings).

---

## Review (2026-12-08)

Reviewer: independent second pass over all three specs, their `.cfg` files, this README, and the Rust sources they cite (`crates/harness/src/e2e.rs`, `e2e/workflow.rs`, `e2e/collector.rs`, `e2e/outcome.rs`, `e2e/seed.rs`, `e2e/verify.rs`, `crates/cmdb-bench/src/suite/database.rs`, `suite/database/{types,write,read,fixture}.rs`, `pipeline.rs`, `suite/process.rs`, `suite/report.rs`).

What was verified:

- Every action's citation and guard, against the cited Rust lines. Each spec's Rust path was checked line by line.
- Every invariant and property was checked as listed in its `.cfg`. Key ones have a mutation probe (below). The rest are structurally implied by the transition guards and were not probed separately.
- Reachability: each key Rust outcome was confirmed reached in TLC (for example a TimedOut result, a deferred cleanup, a pass verdict, and an interrupted close). A probe for the unreached "soft failure then pass" case confirmed that it is correctly unreached.
- Liveness settings: `WF_vars(Next)` is in each spec, and the `EventuallyClosed`, `EventuallyDone`, `KillEventuallyResolves` checks pass.

What was changed:

- `HarnessWorkflow.tla` header: `crates/harness/src/e2e/e2e.rs:61-69` corrected to `crates/harness/src/e2e.rs:61-69`; `workflow.rs:31-53` split into drive (31-33) and drive_until (35-53). No model change.
- This README, HarnessWorkflow section: `e2e.rs:100-123` note corrected from `ok_or` at :103 to `ok_or_else` at :104. The Baseline soft-failure claim was re-checked and stands.
- `DatabaseScenario.tla` / `.cfg`: the database case's sequencing was cited to `pipeline.rs:228-233` and `275-300`, which belong to the separate `pipeline` command. Corrected to `write.rs:64-80`, `144-162`, `419-436`. Added the cleanup-verdict transition (`Close` now sets `verdict`; a cleanup Err turns ok into fail, database.rs:43-51, 66-67), plus invariants `VerdictIffClosed` and `PassNeedsPlan`. The `verdict` variable is added to every UNCHANGED list.
- `DatabaseScenario` README: sources, transitions, invariants and findings updated. The open autovacuum question is resolved in part: the read path joins `tag_observations`, which `fixture.rs:129` does not disable. The README now says so and states the model's over-approximation.
- `ChildSupervision.tla` / `.cfg`: added `SpawnErr` (pre-spawn `?` failures, process.rs:194-213) and `ExitErr` (`child.wait()` io error, process.rs:287). `KillTimeout` now covers the io error at process.rs:294 (`??`). Added invariant `KillReapedReportsTrigger` (process.rs:292-295).
- `ChildSupervision` README: transitions, invariants, and results updated. The collector.rs:138-143 and process.rs:291 observations were checked against the code. Both are supported as observations; the tokio `start_kill` error behaviour is still unverified.

Mutation probes run in a scratch copy (outside the model dir, since deleted). Each is listed as "expected violation" and "observed":

- H1: drop `~failed` from Counts Stage4Ok: ResweepNeedsCleanCounts violated.
- H2: Stage1Ok sets baseline FALSE: CountsNeedsBaseline violated.
- H3: Finish verdict pass ignoring phase: NoFalsePass violated.
- H4: Start allowed from failed: StageOrder violated.
- H5: Finish removed: deadlock reached.
- C1: ClassifyResult ignores exit status: PassedIsWitnessed violated.
- C2: Cleanup never defers: CleanupOnlyAfterReap violated.
- C3b: KillReaped reports Unconfirmed: KillReapedReportsTrigger violated.
- C5: failed cleanup no longer demotes Passed: PassedNeedsCleanup violated.
- D1: autovacOn TRUE for read kinds at Init: ReadsSeeNoAutovacuum violated at the initial state.
- D5: AutoAnalyze can fire on read kinds: StatsPinned violated.
- V1: Close verdict pass for failed status: PassNeedsPlan violated.
- V2: Close verdict never set: VerdictIffClosed violated.
- Not detected by any invariant: `KillReaped` removed (C6), and `Plan(tagupdate)` reordered with the TagUpdate guard still in place (D4). Both are reachability or guard-redundancy cases, not invariant gaps; see the Findings above.

Final TLC results after the changes (`TLC_WORKERS=2`, `sany` parses all three):

- `HarnessWorkflow.cfg`: No error. 111 generated, 59 distinct, depth 12 (unchanged).
- `DatabaseScenario.cfg`: No error. 534 generated, 279 distinct, depth 7 (was 423 / 252 / 7; the verdict variable adds states).
- `ChildSupervision.cfg`: No error. 202 generated, 156 distinct, depth 8 (was 188 / 146 / 8; the two new transitions add states).

Confidence: high for HarnessWorkflow and the citations in all three specs; medium for DatabaseScenario, because the autovacuum model is a deliberate over-approximation of the reader's table set and the read path was not traced exhaustively; medium-high for ChildSupervision, because the tokio `start_kill` semantics are not verified.
