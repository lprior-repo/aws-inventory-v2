# CMDB UI state machines: TLA+ models

Three small UI state machines from `crates/cmdb-ui`, modelled in TLA+ and checked with TLC (2026.12.06 build, JDK 21). The historical failure configurations are retained as regression models; they do not all describe current Rust behavior.

| Spec | Source | Configs | Result |
|---|---|---|---|
| `OperationsPanel.tla` | `crates/cmdb-ui/src/operations.rs` | `OperationsPanel.cfg` (historical refusal), `OperationsPanel_norefusal.cfg`, `OperationsPanel_fixed.cfg` | Current deferral model passes; historical refusal is reproduced by `Fixed = FALSE` |
| `InvestigationPanel.tla` | `crates/cmdb-ui/src/investigate.rs`, `investigate/worker.rs` | `InvestigationPanel_healthy.cfg`, `_gen0.cfg`, `_silent.cfg`, `_startup.cfg` | Current startup-failure model passes; `_gen0` and `_silent` preserve pre-fix failure traces |
| `EstateState.tla` | `crates/cmdb-ui/src/dag/estate/mod.rs`, `app/workspace.rs`, `data/mod.rs`, `worker/queries.rs` | `EstateState.cfg`, `EstateState_observation.cfg` | Safety and liveness hold. One UI observation fails by design (Finding 3) |

Run from this directory (`tlc` and `sany` are on PATH via Git Bash):

```
sany OperationsPanel.tla
tlc OperationsPanel.tla OperationsPanel_fixed.cfg
tlc OperationsPanel.tla OperationsPanel.cfg          # expected: NoRefusal violated
tlc OperationsPanel.tla OperationsPanel_norefusal.cfg
tlc InvestigationPanel.tla InvestigationPanel_healthy.cfg
tlc InvestigationPanel.tla InvestigationPanel_startup.cfg # current startup-failure handling
tlc InvestigationPanel.tla InvestigationPanel_gen0.cfg    # historical: LiveLoading violated
tlc InvestigationPanel.tla InvestigationPanel_silent.cfg  # historical: LiveLoading violated
tlc EstateState.tla EstateState.cfg
tlc EstateState.tla EstateState_observation.cfg          # expected: NoFailedWhileLoading violated
```

All configs set `CHECK_DEADLOCK FALSE`. The bounded models legitimately stop once the user-event budget is spent and the pipeline is drained, and that is not a deadlock.

SANY parses all three specs with no errors.

## Current source check (2026-12-12)

The two failure findings below describe earlier implementations and are fixed
in the current source. `OperationsPanel.refresh` (`crates/cmdb-ui/src/operations.rs`) records
a deferred refresh when the one-slot command channel is full; `drain_worker`
retries it when a result arrives, and retries coalesced work after a worker
disconnect. The `Fixed = TRUE` model is the current behavior. `Fixed = FALSE`
and `NoRefusal` counterexamples remain useful regression history.

Investigation reader startup now returns an error to `request_read`, which
sets the panel to Failed. A Tokio runtime failure publishes a `Stopped` event;
`poll` handles it regardless of generation, clears the reader, and surfaces
the failure. A disconnected event channel is also detected. A later request
can start a new reader. `InvestigationPanel_startup.cfg` models this behavior;
the `gen0` and `silent` modes are historical fault cases and are not reachable
through the current startup API.

The Estate finding below remains a separate presentation question: the estate
error may stay visible while the estate view is reloading with no nodes.

The panel DSL and small presentation helpers now live in
`crates/cmdb-ui/src/operations/ui.rs`, `crates/cmdb-ui/src/investigate/ui.rs`, and
`crates/cmdb-ui/src/investigate/presentation.rs`. Integration interaction tests are in
`crates/cmdb-ui/src/app/integration_tests/interaction.rs`; the existing lifecycle and table
test modules remain unchanged. The behavior models continue to point at the
Rust state and worker modules; DSL and tests are outside their state spaces.

The TLC counterexamples and review notes below are historical results from the
earlier implementation unless explicitly marked current. They remain useful
as regression checks for the failing model variants.

---

## 1. OperationsPanel (`OperationsPanel.tla`)

### States

`OperationsState` (operations.rs): `Unconfigured`, `Loading`, `Ready`, `Error`. The model also has a ghost flag `stopped` for `Drop`, and a `refused` flag set when the queue-full branch is taken.

Other panel fields that drive the logic: `database_target`, `active`, `loaded`, `loading`, `next_request`, `in_flight`, `refresh_after_current`, `queue_view`, `report`. Worker side: a command buffer slot (`sync_channel(1)`, operations.rs), the running command, and a one-slot results channel (`sync_channel(1)`, operations.rs).

### Transitions

| From | To | Trigger | Source |
|---|---|---|---|
| any | Unconfigured | `set_database(Some(url))`, then `refresh` if active | operations.rs, 554-556 |
| any | Error("Database URL is not configured") | `set_database(None)` | operations.rs |
| any | Loading | `refresh()` sends a request (non-loading, target set, id not saturated, queue not full). Triggers: activate (560-565), Refresh button (620-623), `set_view` (662-668), `set_database` while active (554-556) | operations.rs |
| Loading | Loading (no new request) | `refresh()` while loading: sets `refresh_after_current`, the running result will be discarded | operations.rs |
| any | Error | `refresh()` with no target | operations.rs |
| any | Error("sequence exhausted") | `checked_add` saturates | operations.rs |
| any | Error("already queued") | `try_send` returns `Full` (mapped at 479-482): refresh refused, `loaded = true` | operations.rs (Err arm 606-609) |
| Loading | Ready | `apply_result`: id == `in_flight`, no pending refresh, Ok | operations.rs |
| Loading | Error | `apply_result`: id == `in_flight`, no pending refresh, Err | operations.rs |
| Loading | Loading (new request) | `apply_result`: id == `in_flight` but `refresh_after_current` set: result discarded, new load starts | operations.rs |
| Loading / Ready / Error | unchanged | `apply_result`: stale id (not `in_flight`) ignored | operations.rs |
| Loading | Error("worker stopped") | `drain_worker` sees `Disconnected` | operations.rs |
| any | stopped (no further transitions) | `Drop` for `OperationsWorker` sends `Stop`, drops results | operations.rs |

Worker side (not a panel transition): `WorkerTake` takes the buffered command only after the previous load has returned (the worker is inside `block_on`, operations.rs, until then). `WorkerFinish` sends the result with `events.send` (459), which blocks while the one-slot results channel is full.

### Invariants and properties

- `TypeOK`.
- `LoadingTracksRequest`: `loading <=> in_flight != None`.
- `LoadingState`: `state = Loading` implies `loading`.
- `InFlightTracked`: an in-flight id of a live panel is somewhere in the pipeline (running, buffered, or results). Not checked after `Stop`: `Drop` discards the result on purpose.
- `ReadyIsNewest`: `Ready` implies the report came from the newest id issued. A stale response never overwrites a newer result.
- `ReadyMatchesCurrent`: `Ready` implies the report matches the current target and queue view.
- `NoRefusal` (ghost): the queue-full refusal never happens. Expected to fail as written, see Findings 1.
- `StopFrozen` (action property): after `Stop`, panel state never changes.
- `LiveLoading` (under weak fairness of the worker and of `apply`): a `Loading` panel eventually leaves `Loading`, or the app stops.

### TLC results

| Config | Result | Distinct states |
|---|---|---|
| `OperationsPanel.cfg` (as written, MaxReq=3, MaxUser=4) | **Invariant `NoRefusal` violated.** Shortest counterexample is 4 steps (see below) | 35 seen before stop (47 generated) |
| `OperationsPanel_norefusal.cfg` (as written, same bounds, no `NoRefusal`) | No error. All other invariants, `StopFrozen`, `LiveLoading` hold | 7,148 (depth 16) |
| `OperationsPanel_fixed.cfg` (`Fixed = TRUE`, same bounds) | **No error.** All invariants and both properties hold | 5,826 (depth 16) |
| Ad hoc: as written minus `NoRefusal`, MaxReq=4, MaxUser=5 | No error | 23,392 |
| Ad hoc: `Fixed = TRUE`, MaxReq=4, MaxUser=5 | No error | 14,100 |

Counterexample to `NoRefusal` (shortest, checked in TLC):

1. Init: target None.
2. `activate()`: target None, so state becomes `Error`, `loaded = true`.
3. `set_database(A)`: request 1 for A is sent and buffered; state `Loading`.
4. `set_database(B)` before the worker has taken request 1 from the buffer: `try_send` returns `Full`. State becomes `Error` ("already queued"), `refused = true`.

A realistic version (checked in TLC with a scratch invariant) needs a load already running: `activate()`, `set_database(A)` (request 1 sent), worker takes request 1 (`WorkerTake`), `set_database(B)` (request 2 buffered), `set_database(A)` (`try_send` returns `Full`, state `Error`, `loaded = true`).

### Historical findings (December 8 source)

**1. Potential bug: a refresh can be refused and the panel is left in a misleading Error.** operations.rs (Full mapped at 479-482).
- The command channel is `sync_channel(1)`. The worker takes a command out of the buffer only when it returns from its current load (operations.rs, after `block_on` at 449-453). A command the worker is still running does not occupy the buffer, but a second one does.
- `set_database` resets `loading = false` and `in_flight = None` (operations.rs) without cancelling the running load. So a target change during a slow load is not coalesced and calls `try_send` directly. The second target change while the first is still buffered returns `Full`.
- The refused refresh is for the current target. The buffered command is for an earlier target, so its result will be discarded by the id check (correct). Nothing else is queued.
- The panel shows `Error("Operations data unavailable · An operations refresh is already queued")`.
- `loaded` is set to true, so `activate()` (operations.rs) does not retry when the tab is re-entered. Any later refresh path does recover (Refresh button 621-623, `set_view` 667, `set_database` 555, search change 624-631), so the user can recover without a restart, but not by re-entering the tab.
- Realistic trigger: the worker is busy with a slow report (`REPORT_TIMEOUT` is 20 s, operations.rs), the user switches target to B (buffered), then back to A. The second switch (the first being the initial target) is refused.
- Suggested fixes: on `Full`, defer the latest refresh without replacing the queued command, and retry it when any result is drained. This is what `Fixed = TRUE` now models; `loading` still means an accepted request, not a deferred refresh.
- `Fixed = TRUE` passes the same invariants.

**2. Verified as designed.** A stale response is ignored by id (`ReadyIsNewest`, `InFlightTracked`), `loading` and `in_flight` stay in sync, coalescing keeps only the newest view, and nothing changes after `Drop` (`StopFrozen`). A `Loading` panel always resolves under fairness (`LiveLoading`).

### Simplifications

- Target values are abstract (`A`, `B`, `none`). Views are abstract (`V1`, `V2`); the search needle is folded into the view.
- Results are delivered through a one-slot channel (the set `results` holds at most one element), as in the code (operations.rs). Earlier versions of this model treated the result channel as unbounded; that was wrong.
- Command channel capacity 1 is modelled exactly, because that is where the refusal comes from.
- Error strings are abstract; only the state tag is modelled.
- Request ids saturate at `MaxReq` (operations.rs `checked_add`).
- Worker cancellation: `set_database` does not cancel the running request, it just discards its result. This matches the code.
- The worker finishing its current job after `Drop` is modelled as a worker step; its result is discarded because the receiver is gone (operations.rs, 459).

---

### PR #259 Operations model (cdc4e05)

The fixed model preserves the buffered command and request sequence on Full.
The deferred flag sets the UI state to Loading without marking a request
in flight. Dequeue alone does not issue the refresh: a drained result triggers
a retry before checking whether that result is stale. A retry may encounter a
still-full slot and defer again. `PreserveQueued` checks channel integrity,
while `DeferredHasNoId` and `LoadingState` distinguish the UI state from
an accepted request.

With MaxReq=3 and MaxUser=4, TLC revision ee917f6 checked 5,826 distinct
states with no error. `OperationsPanel_no_retry.cfg` keeps the same Full
behavior but disables completion-triggered retry; it fails `LiveLoading`
on 5,848 distinct states. This is a bounded check of normal worker
completion, not a native UI build or a guarantee about spawn failures or
worker disconnect/panic, which are not modeled.

## 2. InvestigationPanel (`InvestigationPanel.tla`)

PR #259 startup outcomes are modeled by `InvestigationPanel_startup.cfg`
(MaxGen=3). A new reader can start, fail synchronously, or stop before
taking a request. Only a stopped current reader can publish the unversioned
terminal event. Poll clears that reader and its pending work; the selected
node determines whether the panel stays Empty or shows Failed. A subsequent
reload may start a new reader. TLC revision ee917f6 found no violation in
2,639 distinct states. Historical healthy (201), gen0 (40) and silent (14)
retain their previous pass/fail outcomes. Unexpected failure after startup
and native Makepad compile/smoke are outside the check.


### States

`PanelState` (investigate.rs): `Empty`, `Loading`, `Ready`, `Missing`, `Oversized`, `Failed`. Also held: `record` (present in `Ready` and `Oversized`), `generation`, `node`, `database_url`.

Reader side: a watch channel (latest request wins), a worker job, and an event channel drained by `poll`. Reader lifecycle: not started, failing (will publish `Failed{gen 0}`), alive, dead.

### Transitions

| From | To | Trigger | Source |
|---|---|---|---|
| any | Loading | `reload` with a node: generation bumps, request sent | investigate.rs (reload at 160-182, Loading at 175, request_read at 336); via `set_resource` (142-144), `set_source` (116-134) |
| any | Empty | `reload` with no node | investigate.rs |
| Loading | Ready | `Loaded` for current generation, value present | investigate.rs |
| Loading | Oversized | `Loaded` for current generation, value too large | investigate.rs (`value.is_some()` at 445) |
| Loading | Missing | `Missing` for current generation | investigate.rs |
| Loading | Failed | `Failed` for current generation | investigate.rs |
| Loading / any | Empty | `Cleared` for current generation (no node in the request) | investigate.rs |
| any | unchanged | event with a stale generation is ignored | investigate.rs (guard at 191-193; branches 195-227) |
| Loading | Loading (forever) | reader fails at start with `Failed{generation: 0}`; the generation never matches, so it is ignored | worker.rs:192-200 publishes; investigate.rs ignores |
| Loading | Loading (forever) | thread spawn fails (`spawn(...)?`, worker.rs:64-67), nothing runs and no event is sent | investigate.rs never restarts the reader |

### Invariants and properties

- `TypeOK`.
- `RecordMatchesSelection`: a record is shown only for the current node.
- `RecordIffShown`: a record is held exactly in `Ready` and `Oversized`.
- `ReadyHasValue`, `OversizedHasNoValue`: value flags match the state.
- `EmptyOnlyWithoutNode`, `NodeWhenNonEmpty`: node and state agree.
- `CurrentEventsMatchNode`: events for the current generation describe the current node.
- `LiveLoading` (weak fairness of take, complete and poll): a `Loading` panel eventually leaves `Loading`. Expected to fail when the reader dies.

### TLC results

| Config | Result | Distinct states |
|---|---|---|
| `InvestigationPanel_healthy.cfg` (MaxGen=2) | No error. All invariants and `LiveLoading` hold | 201 (depth 8) |
| Ad hoc: `healthy`, MaxGen=3 | No error | 2,573 |
| `InvestigationPanel_gen0.cfg` | **`LiveLoading` violated.** Safety invariants hold | 40 (depth 5) |
| `InvestigationPanel_silent.cfg` | **`LiveLoading` violated.** Safety invariants hold | 14 (depth 3) |

Counterexample for `gen0`: `SetResource(n)`: generation 1, Loading, reader starts as `failing`. Runtime fails and publishes `Failed{gen 0}`. `poll` drops it as stale. Loading forever. The URL is not needed for the failure. TLC's lasso trace also contains a `SetUrl` step, which is incidental.

### Historical findings (December 8 source)

**2. Potential bug: a reader that fails to start leaves the panel in Loading indefinitely.** investigate.rs (request_read at 336-360), worker.rs:64-67 and 192-200.
- Runtime build failure (worker.rs:192-200) publishes `Failed{generation: 0}`. The UI only accepts the current generation, and generation is at least 1 once a reader exists (`request_read` runs only from `reload`, which bumps the generation first, investigate.rs, 336), so the event is dropped silently.
- Thread spawn failure (worker.rs:64-67, `?`) gives no event at all. The closure, and with it the events sender, is dropped.
- In both cases the reader is never restarted (`ensure_reader` only creates it when `None`, investigate.rs; the field is never reset), and later requests go to a watch channel nobody reads. The panel stays in `Loading` with the status "Loading the resource record from PostgreSQL…" (investigate.rs) until the app restarts.
- Likelihood is low (tokio runtime build and OS thread creation rarely fail), but the failure is silent.
- Suggested fixes: make reader-level failures a distinct event that sets `Failed` regardless of generation, and restart the reader when its thread is finished (`JoinHandle::is_finished`) or when `join` is `None`.

**3. Verified as designed.** Stale generations are ignored (`CurrentEventsMatchNode`, `RecordMatchesSelection`). Latest-request-wins with `select!` cancellation never shows a superseded record. With a healthy reader, `Loading` always resolves.

### Simplifications

- Two URLs and two nodes. Record contents are abstracted to the node id plus a value-present flag. Field labels, the field-name catalog and `FieldLoad::Retry` are not modelled.
- Generation wrapping (`wrapping_add`, investigate.rs) is not modelled. Generations are bounded by `MaxGen`.
- The watch channel is a single slot. `Complete` may fire after a newer request was posted (`tokio::select!` can pick either branch), which the model allows.
- Events are a set (any order). The real channel is FIFO, which is strictly less adversarial.
- The reader thread panicking mid-run is not modelled. It would hit the same silent-Loading class as Finding 2.
- `DeathMode` covers two start-up failure modes, not a general crash.

---

## 3. EstateState (`EstateState.tla`)

### States

The map state (`EstateState`, dag/estate/mod.rs:41-46) is derived in `sync_estate_map` (app/workspace.rs:322-341) from `loaded` (`estate_loaded`), `hasNodes`, `estErr` (the estate error: a connection-read failure, or the catalog being unavailable, worker/estate.rs:194-196), `invErr` (inventory error, hidden while loading or paging), and `loading`:

- `Failed` if an error is visible and there are no nodes (workspace.rs:337).
- `Ready` if an error is visible and there are nodes (workspace.rs:338), or if loaded with no error (339).
- `Loading` otherwise (340).

### Transitions

Events and the derived effect. The state is a function of the variables, so these are the transitions that matter.

| From | To | Trigger | Source |
|---|---|---|---|
| Loading | Failed | `Snapshot{error}` with no estate event (no nodes, error visible) | worker/queries.rs:55-58 (`database_error`), table/state.rs:37-55, data/mod.rs:232-238, workspace.rs:337 |
| Loading | Ready (empty map message) | `Snapshot{ok}` + `Estate{no nodes}` | worker/queries.rs:46-50, 60-71; data/mod.rs:120-124; dag/estate/mod.rs:145-146 |
| Loading | Ready | `Snapshot{ok}` + `Estate{nodes}` | worker/queries.rs:46-50; workspace.rs:339 |
| Loading | Ready with an estate-error status | `Estate{nodes, error}` (connection read failure, worker/estate.rs:209-237) | worker/queries.rs:126-138; workspace.rs:338 |
| Ready | Ready | refresh that reloads without a new estate (`Reloaded`) | worker/queries.rs:51-54 (no estate event) |
| Ready / Failed | Failed | a stored estate error appears while there are no nodes | workspace.rs:335-337 |
| Loading / any | Loading (no visible change) | refresh start: `set_loading(true)`, `set_error(None)` (filter path) | table/state.rs:9-13 via app/requests.rs:32-60 |
| Loading / any | Failed or Ready with error | refresh enqueue fails: `set_loading(false)`, `set_error(Some)` | table/state.rs:15-19 |
| Loading | Loading (initial) | worker start: `set_loading(true)`, initial refresh pending | app/actions.rs:216-219; worker/runner.rs:155-164 |
| Ready | Ready / Failed | paging: `begin_more` (no loading, has a cursor) sets `more_pending`; `apply_more` error sets the inventory error, success clears it | data/mod.rs:172-205 |

### Invariants and properties

Several of these follow from the definition of `Shown` and are kept as regression guards. The content is in `NodesImplyLoaded`, `LoadingImpliesPending`, `HasMoreImpliesLoaded`, `LoadedMonotone` and `LiveLoading`.

- `TypeOK`.
- `NodesImplyLoaded`: nodes only come from an applied estate, which also sets `loaded`.
- `LoadedNotLoadingState` (invariant, definitional): once loaded, the map never shows `Loading`.
- `EmptyReadyOnlyWhenLoaded` (invariant, definitional): the "No deployed resources" message only appears when loaded with no error.
- `FailedHasError` (invariant, definitional): a visible `Failed` always has a visible error.
- `LoadingImpliesPending`: a loading flag always has a delivery outstanding, so `Loading` can resolve.
- `HasMoreImpliesLoaded`: a continuation cursor only exists after an applied snapshot.
- `LoadedMonotone` (action property): `loaded` never goes back to false.
- `LiveLoading` (weak fairness of worker deliveries and of the page answer): `Loading` eventually resolves.

### TLC results

| Config | Result | Distinct states |
|---|---|---|
| `EstateState.cfg` (MaxLoads=3) | No error. All invariants and properties hold | 167 (depth 6) |
| `EstateState_observation.cfg` | **`NoFailedWhileLoading` violated** (expected; see Findings 3) | 30 before stop (43 generated; the count varies with worker scheduling) |

### Findings

**3. UI observation (not a safety bug): a stored estate error keeps the map on `Failed` during a reload.** workspace.rs:335-337 and data/mod.rs:232-238.
- `inventory_error()` hides a stored error while `loading` (or paging), but `estate_error` is not gated. With no nodes, a refresh that starts after an estate failure still shows `Failed` with the old error, and the `Loading estate…` message never appears.
- The estate error is not only a connection failure. When the catalog is missing or unreadable, the classification returns no nodes and an error (worker/estate.rs:194-196, NO_CATALOG and UNREADABLE_CATALOG, lines 34-37). That is the more common path to this state.
- Sequence (from the counterexample): `Snapshot{ok}` + `Estate{no nodes, error}` (map `Failed`), then a refresh starts (`Failed` still shown).
- Impact: cosmetic, and only when there are zero nodes and a stored estate error. No data is shown incorrectly.
- If the intent is "hide errors while reloading", gate `estate_error` on `loading` as well. If the intent is "keep the last known error until the new result lands", nothing needs to change.

### Simplifications

- Nodes and errors are booleans. Estate contents, edge counts, and the `edges_truncated` flag are not modelled.
- A reclassification can publish the revisioned `Snapshot` before the separate, unversioned `Estate` (runner.rs:139–151). The UI can drain a snapshot first; superseding its revision does not discard the Estate. Pending Estate results are coalesced to one representative, mirroring the last observed estate returned by `current_events` (protocol.rs:79–106); exact channel capacity, drain-batch timing and session replacement are not modeled.
- Revision-mismatch at `accept_refresh` (runner.rs:139–141) drops the entire unaccepted result. Later revision changes can discard only the accepted result’s snapshot (protocol.rs:53–66); its same-session Estate remains deliverable.
- Enqueue failures do not bump the revision (worker.rs:215-226), so an earlier pending delivery remains valid. Modelled.
- Paging is modelled: `more_pending` and `has_more` are booleans. A `PageMore` answer is applied only when no newer refresh is pending (protocol.rs:53-66 drops stale revisions). The rare interleaving where a page answer is sent after a refresh was enqueued but before it is delivered is abstracted away; it only changes transient display.
- The filter path (table/state.rs:8-17) and its `set_filter` are reduced to the loading and error effects.
- `Reloaded` is guarded by the worker-local `classified` flag, not UI `loaded`. `Deployed::is_stale` is true when there is no prior worker revision (worker/estate.rs:57–59); accepting a reclassification records one (worker/queries.rs:46–49). An already rendered Estate remains visible while its replacement is pending.

---

## Historical issues found in the December 8 review

1. **Operations queue-full refusal** (operations.rs): a second target change during a slow load can refuse the current refresh and show a misleading "already queued" error. It does not recover on re-entering the tab (`activate()` sees `loaded = true`), but any later refresh (button, filter, search, target change) recovers it. Medium. Reproduces in TLC with a 4-step trace.
2. **Investigation reader start failure** (investigate.rs request_read at 336-360; worker.rs:64-67, 192-200): a reader that fails to start leaves the panel in Loading forever, because the generation-0 failure is dropped and the reader is never restarted. Low likelihood, silent. Reproduces with `DeathMode` gen0 or silent.
3. **Estate map shows Failed during reload** (workspace.rs:335-337): cosmetic. Only with zero nodes and a stored estate error.

---

## Review

Reviewed 2026-12-08 by an independent reviewer, who checked every action against the Rust source and re-ran every config.

**Checked against source.** Every citation in the three specs and this README was opened. Operations: `refresh()` (570-612), `set_database` (539-558), `activate` (560-565), `apply_result` (689-709), `Drop` (498-508), and the worker channels (434-435, 438-462). Investigation: `poll` and `reload` (160-233), `request_read` (336-360), and all of `worker.rs`. Estate: `sync_estate_map` (app/workspace.rs:322-341), `data/mod.rs` (111-124, 172-238), `worker/queries.rs`, `worker/runner.rs`, `worker/protocol.rs`, `table/state.rs`, `app/requests.rs`, `app.rs`.

**Changed.**
- `OperationsPanel.tla`: the results channel is `sync_channel(1)` in the code (operations.rs), but the model treated it as an unbounded set. `WorkerFinish` now blocks while the one slot is full (or fails at once after `Stop`). `InFlightTracked` is scoped to a live panel (`~stopped`), since `Drop` discards the result. Header comment updated.
- `EstateState.tla`: added the missing transitions. Enqueue failure (`UserLoadFail`, table/state.rs:15-19). Paging (`BeginMore`, `PageMoreDeliver`, `morePending`, `hasMore`, data/mod.rs:172-205), with `Invisible` now also hidden while paging. A refresh start clears the inventory error (table/state.rs:11). Deliveries are tied to the latest refresh (`pending`) rather than to `loading`, matching revision gating. Citations corrected. `LoadedNotLoadingState` moved from PROPERTIES to INVARIANTS in `EstateState.cfg` (it is a state predicate). Added `LoadingImpliesPending` and, under the then-atomic model, `HasMoreImpliesLoaded` (superseded by the split-delivery review below).
- `InvestigationPanel.tla`: header citations only (worker.rs:62-72, 74-84, 90-92, 400-409). No logic change.
- This README: wrong or drifted citations fixed throughout (for example, `Full` mapping at 479-482 and the Err arm at 606-609; `spawn(...)?` at worker.rs:64-67; `apply_snapshot` is `apply_snapshot_data` at table/state.rs:37-55; "refresh start" is the filter path at table/state.rs:9-13, while actions.rs:217 is worker start; `EstateState` enum at dag/estate/mod.rs:41-46; file `app/workspace.rs`, not `crates/cmdb-ui/src/workspace.rs`). Corrected claims: the estate error is not only a connections error (catalog-unavailable too); "only the Refresh button recovers" was wrong; the gen0 counterexample does not need `SetUrl`; the Investigation status text is "Loading the resource record from PostgreSQL…".

**Verified and confirmed.**
- Operations (1.8): `refresh` Err arm sets `Error` and `loaded = true` (606-609). `activate()` skips retry when `loaded` (562). The worker drains commands only after its current load returns (438, 449-453), so a second command sits in the one-slot buffer during a load. `set_database` resets `loading`/`in_flight` without cancelling the running load, so a second target change reaches `try_send` and gets `Full`. A realistic trace (activate, set A, worker takes it, set B, set A) reproduces `Error` in TLC.
- Investigation (1.9): `run()` publishes `Failed{generation: 0}` on runtime build failure and returns (worker.rs:192-200). `poll` ignores it, since the generation is at least 1 once a reader exists (investigate.rs, 336, 221-227). `spawn(...)?` (worker.rs:64-67) sends nothing. `request_read` (336-360) creates a reader only when `None`, and nothing resets it.
- Workspace (O17): `app/workspace.rs:335-339`. The error is `inventory.or(connections)` (335). `Failed` when nodes are empty (337), `Ready` with an error (338), `Ready` when loaded (339). `inventory_error()` is hidden while loading (data/mod.rs:232-238), but `estate_error()` is not gated. The cosmetic Finding 3 is confirmed. The file path in the task (`crates/cmdb-ui/src/workspace.rs`) does not exist; the file is `crates/cmdb-ui/src/app/workspace.rs`.

**Retracted.** The README's "only the Refresh button recovers" (Operations Finding 1). Any later refresh path recovers, and only tab re-entry (`activate()`) is blocked.

**Final TLC results (after fixes).**

| Config | Result | Distinct states |
|---|---|---|
| `OperationsPanel.cfg` | `Error: Invariant NoRefusal is violated` (depth 4) | 35 before stop (47 generated) |
| `OperationsPanel_norefusal.cfg` | `Model checking completed. No error has been found.` | 7,148 (depth 16) |
| `OperationsPanel_fixed.cfg` | `Model checking completed. No error has been found.` | 5,826 (depth 16) |
| `InvestigationPanel_healthy.cfg` | `Model checking completed. No error has been found.` | 201 (depth 8) |
| `InvestigationPanel_gen0.cfg` | `Error: Temporal property LiveLoading was violated` | 40 (depth 5) |
| `InvestigationPanel_silent.cfg` | `Error: Temporal property LiveLoading was violated` | 14 (depth 3) |
| `EstateState.cfg` | `Model checking completed. No error has been found.` | 167 (depth 6) |
| `EstateState_observation.cfg` | `Error: Invariant NoFailedWhileLoading is violated` | 30 before stop (43 generated) |

SANY parses all three specs with no errors. Ad hoc bounds re-run: Operations as written minus `NoRefusal` at MaxReq=4, MaxUser=5: 23,392 distinct, no error. The previous, hypothetical queue-replacement model passed at the same bounds (14,100 distinct); PR #259 instead defers. Investigation healthy at MaxGen=3: 2,573 distinct, no error.

Before the review, the Operations model reported 267 (default cfg), 11,022 (norefusal) and 8,588 (fixed). The change to the results channel reduced these. The state counts in the earlier version were not wrong for the model they described, but the model did not match the code.

**Confidence.** High for OperationsPanel and InvestigationPanel: every action was checked against its cited line, the traces were reproduced, and the specs now match the channel capacities. At that point EstateState still abstracted the paging interleaving and incorrectly assumed `Reloaded` was guarded by UI `loaded`; the follow-up below corrects the latter.

### Split-delivery follow-up

The previous model coupled the current page and the estate too tightly. A page
cursor requires an accepted worker classification, not an already rendered
estate. In a single database session, a filter switch may discard the
classification's snapshot while retaining its estate. Neither behavior is a
Rust defect; the worker comments document the intended scope.

| Configuration | Result on this model (MaxLoads=3) |
|---|---|
| `EstateState.cfg` | Safety and liveness pass, 504 distinct states |
| `EstateState_observation.cfg` | Expected `NoFailedWhileLoading` violation, 27 states seen |
| `EstateState_split.cfg` | Expected `NoCursorBeforeFirstEstate` violation, 13 states seen |
| `EstateState_superseded.cfg` | Expected `NoFirstEstateAfterSupersession` violation, 26 states seen |

The last diagnostic requires no previously applied Estate and requires the
paired page result to be superseded; a previously
loaded map merely remaining visible does not satisfy it. The results are bounded
model checks, not a proof over real queue sizes or UI frame scheduling.
