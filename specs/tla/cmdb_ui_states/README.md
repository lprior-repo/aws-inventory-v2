# CMDB UI state machines: TLA+ models

Three small UI state machines from `crates/cmdb-ui`, modelled in TLA+ and checked with TLC (2026.12.06 build, JDK 21). Each spec cites the Rust source line for every action.

| Spec | Source | Configs | Result |
|---|---|---|---|
| `OperationsPanel.tla` | `crates/cmdb-ui/src/operations.rs` | `OperationsPanel.cfg` (as written), `OperationsPanel_norefusal.cfg`, `OperationsPanel_fixed.cfg` | Safety and liveness hold, except the queue-full refusal (see Findings 1) |
| `InvestigationPanel.tla` | `crates/cmdb-ui/src/investigate.rs`, `investigate/worker.rs` | `InvestigationPanel_healthy.cfg`, `_gen0.cfg`, `_silent.cfg` | Safety holds. Liveness fails when the reader dies (Finding 2) |
| `EstateState.tla` | `crates/cmdb-ui/src/dag/estate/mod.rs`, `app/workspace.rs`, `data/mod.rs`, `worker/queries.rs` | `EstateState.cfg`, `EstateState_observation.cfg` | Safety and liveness hold. One UI observation fails by design (Finding 3) |

Run from this directory (`tlc` and `sany` are on PATH via Git Bash):

```
sany OperationsPanel.tla
tlc OperationsPanel.tla OperationsPanel_fixed.cfg
tlc OperationsPanel.tla OperationsPanel.cfg          # expected: NoRefusal violated
tlc OperationsPanel.tla OperationsPanel_norefusal.cfg
tlc InvestigationPanel.tla InvestigationPanel_healthy.cfg
tlc InvestigationPanel.tla InvestigationPanel_gen0.cfg   # expected: LiveLoading violated
tlc InvestigationPanel.tla InvestigationPanel_silent.cfg # expected: LiveLoading violated
tlc EstateState.tla EstateState.cfg
tlc EstateState.tla EstateState_observation.cfg          # expected: NoFailedWhileLoading violated
```

All configs set `CHECK_DEADLOCK FALSE`. The bounded models legitimately stop once the user-event budget is spent and the pipeline is drained, and that is not a deadlock.

SANY parses all three specs with no errors.

---

## 1. OperationsPanel (`OperationsPanel.tla`)

### States

`OperationsState` (operations.rs:404-410): `Unconfigured`, `Loading`, `Ready`, `Error`. The model also has a ghost flag `stopped` for `Drop`, and a `refused` flag set when the queue-full branch is taken.

Other panel fields that drive the logic: `database_target`, `active`, `loaded`, `loading`, `next_request`, `in_flight`, `refresh_after_current`, `queue_view`, `report`. Worker side: a command buffer slot (`sync_channel(1)`, operations.rs:434), the running command, and a result set.

### Transitions

| From | To | Trigger | Source |
|---|---|---|---|
| any | Unconfigured | `set_database(Some(url))`, then `refresh` if active | operations.rs:549-550, 554-556 |
| any | Error("Database URL is not configured") | `set_database(None)` | operations.rs:552 |
| any | Loading | `refresh()` sends a request (non-loading, target set, id not saturated, queue not full). Triggers: activate (560-565), Refresh button (620-623), `set_view` (662-668), `set_database` while active (554-556) | operations.rs:590-605 |
| Loading | Loading (no new request) | `refresh()` while loading: sets `refresh_after_current`, the running result will be discarded | operations.rs:578-582 |
| any | Error | `refresh()` with no target | operations.rs:571-577 |
| any | Error("sequence exhausted") | `checked_add` saturates | operations.rs:584-588 |
| any | Error("already queued") | `try_send` returns `Full`: refresh refused, `loaded = true` | operations.rs:600-611 (`Full` at 606-608) |
| Loading | Ready | `apply_result`: id == `in_flight`, no pending refresh, Ok | operations.rs:689-705 |
| Loading | Error | `apply_result`: id == `in_flight`, no pending refresh, Err | operations.rs:706 |
| Loading | Loading (new request) | `apply_result`: id == `in_flight` but `refresh_after_current` set: result discarded, new load starts | operations.rs:696-699 |
| Loading / Ready / Error | unchanged | `apply_result`: stale id (not `in_flight`) ignored | operations.rs:690-692 |
| Loading | Error("worker stopped") | `drain_worker` sees `Disconnected` | operations.rs:675-682 |
| any | stopped (no further transitions) | `Drop` for `OperationsWorker` sends `Stop`, drops results | operations.rs:498-508 |

### Invariants and properties

- `TypeOK`.
- `LoadingTracksRequest`: `loading <=> in_flight != None`.
- `LoadingState`: `state = Loading` implies `loading`.
- `InFlightTracked`: an in-flight id is somewhere in the pipeline (running, buffered, or results).
- `ReadyIsNewest`: `Ready` implies the report came from the newest id issued. A stale response never overwrites a newer result.
- `ReadyMatchesCurrent`: `Ready` implies the report matches the current target and queue view.
- `NoRefusal` (ghost): the queue-full refusal never happens. Expected to fail as written, see Findings 1.
- `StopFrozen` (action property): after `Stop`, panel state never changes.
- `LiveLoading` (under weak fairness of the worker and of `apply`): a `Loading` panel eventually leaves `Loading`, or the app stops.

### TLC results

| Config | Result | Distinct states |
|---|---|---|
| `OperationsPanel.cfg` (as written, MaxReq=3, MaxUser=4) | **Invariant `NoRefusal` violated.** Shortest counterexample is 4 steps (see below) | 267 seen before stop (depth 9) |
| `OperationsPanel_norefusal.cfg` (as written, same bounds, no `NoRefusal`) | No error. All other invariants, `StopFrozen`, `LiveLoading` hold | 11,022 (depth 16) |
| `OperationsPanel_fixed.cfg` (`Fixed = TRUE`, same bounds) | **No error.** All invariants and both properties hold | 8,588 (depth 16) |
| Ad hoc: as written minus `NoRefusal`, MaxReq=4, MaxUser=5 | No error | 61,702 |
| Ad hoc: `Fixed = TRUE`, MaxReq=4, MaxUser=5 | No error | 41,136 |

Counterexample to `NoRefusal` (shortest; a realistic version needs one slow load in progress, see Findings 1):

1. Init: target None.
2. `activate()`: target None, so state becomes `Error`, `loaded = true`.
3. `set_database(A)`: request 1 for A is sent and buffered; state `Loading`.
4. `set_database(B)` before the worker has taken request 1 from the buffer: `try_send` returns `Full`. State becomes `Error` ("already queued"), `refused = true`.

### Findings

**1. Potential bug: a refresh can be refused and the panel is left in a misleading Error.** operations.rs:597-611.
- The command channel is `sync_channel(1)`. A command the worker is still running does not occupy the buffer, but a second command does. If a load is in progress and the user changes target twice more, `try_send` returns `Full`.
- The refused refresh is for the current target. The buffered command is for an earlier target, so its result will be discarded by the id check (correct). Nothing else is queued.
- The panel shows `Error("Operations data unavailable · An operations refresh is already queued")`.
- `loaded` is set to true, so `activate()` (operations.rs:562) does not retry. Only the Refresh button recovers.
- Realistic trigger: the worker is busy with a slow report (`REPORT_TIMEOUT` is 20 s, operations.rs:15), the user switches target to B (buffered), then back to A. The third switch is refused.
- Suggested fixes: on `Full`, replace the buffered command with the newest one (what `Fixed = TRUE` models), or coalesce in the UI layer and keep `loading` tied to the buffered request. Either way, do not set `loaded = true` on refusal.
- `Fixed = TRUE` passes the same invariants.

**2. Verified as designed.** A stale response is ignored by id (`ReadyIsNewest`, `InFlightTracked`), `loading` and `in_flight` stay in sync, coalescing keeps only the newest view, and nothing changes after `Drop` (`StopFrozen`). A `Loading` panel always resolves under fairness (`LiveLoading`).

### Simplifications

- Target values are abstract (`A`, `B`, `none`). Views are abstract (`V1`, `V2`); the search needle is folded into the view.
- Results are delivered in any order (a set). The real channel is FIFO, so this is more general. The id guard is what makes the spec safe.
- Result channel capacity is not bounded (bounded by `MaxReq` instead). Command channel capacity 1 is modelled exactly, because that is where the refusal comes from.
- Error strings are abstract; only the state tag is modelled.
- Request ids saturate at `MaxReq` (operations.rs:584-588 `checked_add`).
- Worker cancellation: `set_database` does not cancel the running request, it just discards its result. This matches the code.
- The worker finishing its current job after `Drop` is modelled as a worker step the UI never observes.

---

## 2. InvestigationPanel (`InvestigationPanel.tla`)

### States

`PanelState` (investigate.rs:329-338): `Empty`, `Loading`, `Ready`, `Missing`, `Oversized`, `Failed`. Also held: `record` (present in `Ready` and `Oversized`), `generation`, `node`, `database_url`.

Reader side: a watch channel (latest request wins), a worker job, and an event channel drained by `poll`. Reader lifecycle: not started, failing (will publish `Failed{gen 0}`), alive, dead.

### Transitions

| From | To | Trigger | Source |
|---|---|---|---|
| any | Loading | `reload` with a node: generation bumps, request sent | investigate.rs:408-430 (Loading at 422-426, request 427); via `set_resource` (396-406), `set_database_url` (383-394) |
| any | Empty | `reload` with no node | investigate.rs:422-426 |
| Loading | Ready | `Loaded` for current generation, value present | investigate.rs:444-451 |
| Loading | Oversized | `Loaded` for current generation, value too large | investigate.rs:444-451 (`value.is_some()` at 445) |
| Loading | Missing | `Missing` for current generation | investigate.rs:464-471 |
| Loading | Failed | `Failed` for current generation | investigate.rs:472-480 |
| Loading / any | Empty | `Cleared` for current generation (no node in the request) | investigate.rs:440-443 |
| any | unchanged | event with a stale generation is ignored | investigate.rs:481 (guards 440, 444, 464, 472) |
| Loading | Loading (forever) | reader fails at start with `Failed{generation: 0}`; the generation never matches, so it is ignored | worker.rs:155-163 publishes; investigate.rs:472 ignores |
| Loading | Loading (forever) | thread spawn fails (`spawn(...).ok()`), nothing runs | worker.rs:50-52; investigate.rs:530-534 never restarts the reader |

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
| Ad hoc: `healthy`, MaxGen=3 | No error | 2,573 (depth 12) |
| `InvestigationPanel_gen0.cfg` | **`LiveLoading` violated.** Safety invariants hold | 40 |
| `InvestigationPanel_silent.cfg` | **`LiveLoading` violated.** Safety invariants hold | 14 |

Counterexample for `gen0` (shortest, 5 steps): `SetResource(n2)`: generation 1, Loading, reader starts as `failing`. `SetUrl(u1)`: generation 2. Runtime fails and publishes `Failed{gen 0}`. `poll` drops it as stale. Loading forever.

### Findings

**2. Potential bug: a reader that fails to start leaves the panel in Loading indefinitely.** investigate.rs:472 and 530-534, worker.rs:155-163 and 50-52.
- Runtime build failure (worker.rs:155-163) publishes `Failed{generation: 0}`. The UI only accepts the current generation, and generation is at least 1 once a reader exists, so the event is dropped silently.
- Thread spawn failure (worker.rs:50-52, `.ok()`) gives no event at all.
- In both cases the reader is never restarted (`ensure_reader` only creates it when `None`, investigate.rs:531), and later requests go nowhere. The panel stays in `Loading` with the "Loading the resource record…" message until the app restarts.
- Likelihood is low (tokio runtime build and OS thread creation rarely fail), but the failure is silent.
- Suggested fixes: make reader-level failures a distinct event that sets `Failed` regardless of generation, and restart the reader when its thread is finished (`JoinHandle::is_finished`) or when `join` is `None`.

**3. Verified as designed.** Stale generations are ignored (`CurrentEventsMatchNode`, `RecordMatchesSelection`). Latest-request-wins with `select!` cancellation never shows a superseded record. With a healthy reader, `Loading` always resolves.

### Simplifications

- Two URLs and two nodes. Record contents are abstracted to the node id plus a value-present flag. Field labels, the field-name catalog and `FieldLoad::Retry` are not modelled.
- Generation wrapping (`wrapping_add`, investigate.rs:409) is not modelled. Generations are bounded by `MaxGen`.
- The watch channel is a single slot. `Complete` may fire after a newer request was posted (`tokio::select!` can pick either branch), which the model allows.
- Events are a set (any order). The real channel is FIFO, which is strictly less adversarial.
- The reader thread panicking mid-run is not modelled. It would hit the same silent-Loading class as Finding 2.
- `DeathMode` covers two start-up failure modes, not a general crash.

---

## 3. EstateState (`EstateState.tla`)

### States

The map state (`EstateState`, dag/estate/mod.rs:40-46) is derived in `sync_estate_map` (app/workspace.rs:322-341) from `loaded` (`estate_loaded`), `hasNodes`, `estErr` (estate connections error), `invErr` (inventory error, hidden while loading), and `loading`:

- `Failed` if an error is visible and there are no nodes (workspace.rs:337).
- `Ready` if an error is visible and there are nodes (workspace.rs:338), or if loaded with no error (339).
- `Loading` otherwise (340).

### Transitions

Events and the derived effect. The state is a function of the variables, so these are the transitions that matter.

| From | To | Trigger | Source |
|---|---|---|---|
| Loading | Failed | `Snapshot{error}` with no estate event (no nodes, error visible) | worker/queries.rs:43-46 (`database_error`), table/state.rs:40-46, data/mod.rs:232-238, workspace.rs:337 |
| Loading | Ready (empty map message) | `Snapshot{ok}` + `Estate{no nodes}` | worker/queries.rs:47-49, 62-70; data/mod.rs:120-124; dag/estate/mod.rs:145-146 |
| Loading | Ready | `Snapshot{ok}` + `Estate{nodes}` | worker/queries.rs:47-49; workspace.rs:339 |
| Loading | Ready with a connections-error status | `Estate{nodes, connections error}` | worker/queries.rs:129-137; workspace.rs:338 |
| Ready | Ready | refresh that reloads without a new estate (`Reloaded`) | worker/queries.rs:48-50 (no estate event) |
| Ready / Failed | Failed | a stored connections error appears while there are no nodes | workspace.rs:335-337 |
| any | Loading (no visible change) | refresh start: `set_loading(true)` hides the inventory error only | app/actions.rs:217; table/state.rs:12; data/mod.rs:232-238 |

### Invariants and properties

- `TypeOK`.
- `NodesImplyLoaded`: nodes only come from an applied estate, which also sets `loaded`.
- `LoadedNotLoadingState`: once loaded, the map never shows `Loading`.
- `EmptyReadyOnlyWhenLoaded`: the "No deployed resources" message only appears when loaded with no error.
- `FailedHasError`: a visible `Failed` always has a visible error.
- `LoadedMonotone` (action property): `loaded` never goes back to false.
- `LiveLoading` (weak fairness of worker deliveries): `Loading` eventually resolves.

### TLC results

| Config | Result | Distinct states |
|---|---|---|
| `EstateState.cfg` (MaxLoads=3) | No error. All invariants and properties hold | 59 (depth 7) |
| `EstateState_observation.cfg` | **`NoFailedWhileLoading` violated** (expected; see Findings 3) | 54 seen before stop |

### Findings

**3. UI observation (not a safety bug): a stored connections error keeps the map on `Failed` during a reload.** workspace.rs:335-337 and data/mod.rs:232-238.
- `inventory_error()` hides a stored error while `loading`, but `estate_error` is not gated. With no nodes, a refresh that starts after a connections-only failure still shows `Failed` with the old error, and the `Loading estate…` message never appears.
- Sequence (from the counterexample): `BeginLoad`, `Snapshot{ok}` + `Estate{no nodes, connections error}` (map `Failed`), `BeginLoad` (still `Failed`).
- Impact: cosmetic, and only when there are zero nodes and a connections error. No data is shown incorrectly.
- If the intent is "hide errors while reloading", gate `estate_error` on `loading` as well. If the intent is "keep the last known error until the new result lands", nothing needs to change.

### Simplifications

- Nodes and errors are booleans. Estate contents, edge counts, and the `edges_truncated` flag are not modelled.
- Each worker delivery is one atomic batch (`Snapshot` then `Estate`, coalesced by `protocol.rs`). Intermediate frames are not modelled.
- Revision-mismatch drops (`accept_refresh`, runner.rs:129-141) are not modelled. The newer refresh that caused the mismatch supplies the delivery.
- Paging (`more_pending`) is treated as false. The filter path (table/state.rs:8-17, which clears the error on filter apply) is not modelled.
- `Reloaded` is guarded by `loaded`. This is an assumption: `Deployed::is_stale` is true when there is no prior revision (estate.rs:57-59), so the first successful load always reclassifies.

---

## Summary of potential bugs

1. **Operations queue-full refusal** (operations.rs:597-611): a second target change during a slow load can refuse the current refresh, show a misleading "already queued" error, and not recover without a manual Refresh. Medium. Reproduces in TLC with a 4-step trace.
2. **Investigation reader start failure** (investigate.rs:472, 530-534; worker.rs:50-52, 155-163): a reader that fails to start leaves the panel in Loading forever, because the generation-0 failure is dropped and the reader is never restarted. Low likelihood, silent. Reproduces with `DeathMode` gen0 or silent.
3. **Estate map shows Failed during reload** (workspace.rs:335-337): cosmetic. Only with zero nodes and a connections error.
