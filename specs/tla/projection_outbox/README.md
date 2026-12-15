# Projection outbox delivery (Postgres -> graph store) TLA+ model

## Current acknowledgement contract

Resource entries from one drain are normally delivered serially under advisory
lock 14,3. When the entire bounded batch is eligible, the runner may instead
read all candidate resources in one earlier PostgreSQL snapshot and atomically
create the group if every graph key is absent. A commit may interleave between
that snapshot and graph creation. The receipt still carries the drained
revisions, so the later SQL acknowledgement removes only current exact
`(key, revision)` rows under lock 14,1. A concurrent newer row remains pending
for replay. If any graph key exists, the fast path falls back to ordered
single-entry reconciliation. A graph error in the group call produces no
receipt and acknowledges no member of that group. Tags and edges are abstracted
as absent. A crash before the ACK commit replays all uncommitted entries; after
it, only rows still present are replayed. Rebuild acknowledgement remains
separate and stores destination identity with the marker update when the exact
sentinel revision matches.


Files:
- `ProjectionOutbox.tla` - the spec (source references in the header comment and on each action)
- `ProjectionOutbox.cfg` - default TLC config (2 keys, 3 writes, 1 rebuild request, 2 crashes, no destination change)
- `ProjectionOutboxDest.cfg` - destination-change config (2 writes, 1 rebuild request, 2 crashes, 1 destination change); exercises `mark_projection_rebuild_required` and identity persistence

Source scope: `crates/engine/src/inventory/postgres/{outbox,projection_api,projection_delivery,projection_state,projection_read}.rs`,
`crates/engine/src/inventory/projection/runner.rs` and `runner/rebuild.rs` (deliverer), `postgres/schema/shared.rs:30` (table),
`graph-store/src/fence.rs` (graph ownership fence, assumed; see Simplifications).

## State

| Variable | Meaning | Rust origin |
|---|---|---|
| `db[k] = [ver, live]` | resource record; `ver` = revision of last commit touching k | `resources` table (no revision column; abstraction) |
| `rs` | last issued revision | `inventory.projection_revision_seq` |
| `ob[j] = [rev, del]` for `j in Keys + {RB}` | outbox row; `rev = 0` means no row | `projection_outbox` (PK `resource_key`) |
| `graph[k] = [ver, live]` | graph node record only (existence and revision). Tags and edges are not modelled | graph store |
| `batch`, `sent`, `stage` | drained entries, successful serial prefix length, and whether delivery, group creation, or batch ack is next | deliverer in-memory state |
| `group` | isolated-create snapshot, fallback/receipt status, plus a negative-witness ghost | optional fresh-node fast path; model only |
| `acked[k]`, `ackedDel[k]` | history: highest acked revision / delete revision per key (per destination) | ack history (model only) |
| `dest` | current destination (endpoint + graph name), a counter | runner config (`graph.target_identity()`) |
| `ident` | stored projection identity; `dest` is the value it must equal | metadata `projection_identity` (`runner.rs:109`, written `runner.rs:252-265`) |
| `marker` | metadata `projection_rebuild` marker: 1 = rebuild required | metadata `projection_rebuild` (`projection_state.rs:35-39`; cleared `outbox.rs:112-115`) |
| `pendingPersist` | RB ack committed, `persist_identity` not yet run (same run) | `runner.rs:95` after `runner.rs:90-95` |
| `staleDelta` | ghost: a key entry was applied while `ident # dest` (must stay FALSE) | model only |
| `writes`, `resets`, `crashes`, `errors` | finite exploration budgets; graph errors are bounded to retain liveness checks | model only |

`RB` is the full-rebuild sentinel row (`resource_key = 0x00`). Resource keys are length-prefixed
(`work/transitions.rs:107-118`: four length-prefixed text fields, so a key is never the single byte `0x00`).

## Transitions

| Action | From -> To | Trigger | Guard / effect | Source |
|---|---|---|---|---|
| `Commit(k, del)` | any -> any | writer transaction commits a change to k | no RB row: upsert row k with `rev = rs+1`. RB row present: delete all key rows, bump RB row to `rs+1` (key row not written) | `Pending::flush`, `Pending::enqueue`, `INSERT` decision in `postgres/outbox.rs`; commit transaction in `postgres/commit.rs` |
| `RequestRebuild` | any -> any | `request_rebuild` | delete all rows, insert RB row with `rev = rs+1`. Uses `lock_revision`; may happen while an RB rebuild is in flight | `request_rebuild`, `reset_outbox`, `lock_revision` in `postgres/outbox.rs` |
| `Drain` | idle -> batch loaded | batch empty, rows exist, not (`ident # dest` and no RB row), not `pendingPersist` | batch = RB row alone if present, else key rows by revision ascending | `drain` in `postgres/outbox.rs`; `deliver_batch` and `destination_needs_rebuild` in `projection/runner.rs` |
| `DeliverHead` (RB) | send -> send or ack | next item is RB | graph := snapshot of DB (clear then copy, one step); last successful item advances to ack | `rebuild_graph` in `projection/runner/rebuild.rs` |
| `DeliverHead` (delete/upsert) | send -> send or ack | next item is a resource entry | serial delivery; delete skips DB read, upsert reads snapshot; final item advances to ack | `deliver_entries`, `deliver_entry`, `deliver_resource` in `projection/runner.rs`; `begin_projection_snapshot` in `postgres/projection_read.rs` |
| `SnapshotGroup` | send -> group-create | the whole two-key modeled batch is live and DB-present | take one DB snapshot for the contiguous group; a concurrent writer may change rows before graph creation | `deliver_groups` and `try_create_group` in `projection/runner.rs`; `isolated` in `postgres/projection_read/resources.rs` |
| `CreateGroup` | group-create -> ack | every graph key is absent | one atomic graph operation creates all nodes from the earlier snapshot and produces a receipt for all drained revisions | `FalkorDb::try_create_isolated` and `create_new` in `graph-store/src/falkor.rs` and `falkor/isolated.rs`; `verify_created` requires a bijection |
| `FallbackGroup` | group-create -> send | at least one graph key exists | fast path returns false; reconcile entries one by one in drain order | `try_create_group` and `deliver_groups` in `projection/runner.rs` |
| `GroupError` | group-create -> ack | atomic graph group operation errors | no group receipt; normal model acknowledges zero group rows, so all remain replayable | `deliver_groups` propagates the graph error; caller submits only accumulated receipts to `ack_projection_batch` |
| `GraphError` | send -> ack | graph operation fails on next entry | stop this drain; preserve sent prefix and exclude failed item and suffix | `deliver_entries` in `projection/runner.rs` |
| `AckBatch` | ack -> idle | resource drain completes or graph error ends it; for RB, singleton rebuild succeeds | resource case: one `ack_batch` transaction removes exact `(key, revision)` prefix pairs. RB case models `ack` by exact sentinel revision, clearing marker and persisting identity atomically. Mismatches change neither; failed entry and suffix stay durable | `ack_batch`, `ack`, and `lock_revision` in `postgres/outbox.rs`; `deliver_entries` and `rebuild_graph` in projection runner |
| `MarkRebuild` | idle -> marked | `run_owned_projection` finds `ident # dest` with no RB row at the head | `marker := 1`; no batch, no `pendingPersist`, `marker = 0` | `runner.rs:83-85` (mark :84), `runner.rs:104-118`, `projection_state.rs:35-39` (single autocommit INSERT, no lock) |
| `PersistIdent` | ack -> idle | `persist_identity` after the run's batch | `ident := dest` | `runner.rs:95`, `runner.rs:252-265` |
| `Crash` | any non-idle -> idle | deliverer process dies before the ACK commit | batch dropped; graph and durable rows kept, so all uncommitted batch entries replay | delivery lock `14,3` in `postgres/projection_delivery.rs` |
| `ChangeDest` | any -> any | operator changes endpoint/graph name and restarts | `dest := dest+1`; in-memory batch and `pendingPersist` dropped; graph unchanged or empty (nondeterministic); per-destination ack history reset | operator action; runner config (`runner.rs:60-63`) |

Fairness: `WF` on the deliverer steps (`Drain`, `DeliverHead`, `GraphError`, `AckBatch`, `MarkRebuild`, `PersistIdent`). Graph errors are bounded by `MaxErrors`, so repeated errors cannot defeat finite-model liveness forever. Writers, rebuild requests, destination changes, crashes, and errors are bounded by budgets. The operator
is not assumed to request a rebuild after a destination change.

Not modelled as transitions: the RB clear+snapshot is one step (the paged graph clear, `graph-store/src/falkor.rs:251-253`,
and the paged node/edge passes are not observable); the batch limit (`batch_limit`) is "all rows";
`MAX_REBUILD_PAGES` incomplete rebuilds (`rebuild.rs:96-97`, `Ok(None)`) and offline returns (`runner.rs:134`, `:162`)
behave like `Crash` (batch dropped, rows kept).

## Invariants and properties

Safety (`INVARIANTS` in the cfgs):
- `TypeOK` - type correctness and budget bounds.
- `NoRowCoexistence` - an RB row excludes all key rows (`outbox.rs:11` decision logic). True by construction of `Commit`/`RequestRebuild`; checked anyway.
- `RowMatchesDB` - a key row mirrors the latest commit to that key (rev and deleted flag). True by construction; checked anyway.
- `RBIsLatest` - the RB row's revision is the latest issued revision.
- `NoStaleGraphAtRest` - when the destination is reconciled (`ident = dest`) and no outbox rows exist, the graph equals the DB for every key. A row is removed only on a matching revision, and the graph is written from a snapshot taken after the drain.
- `GraphNotOlderThanAcked` - when reconciled, `graph[k].ver >= acked[k]`.
- `NoResurrection` - when reconciled, a live graph node has a revision newer than any acknowledged delete for that key.
- `NoStaleDelta` (ghost) - no key entry is ever applied while `ident # dest`: the `destination_needs_rebuild` gate (`runner.rs:104-118`) is encoded in `Drain`.
- `MarkerImpliesStale` - `marker = 1 => ident # dest`.
- `BatchNoRebuildWithKeys` - the rebuild sentinel is never mixed into a resource batch.
- `NoUnsentGroupAck` - no candidate group row is acknowledged unless atomic graph creation returned the full receipt.

Liveness (`PROPERTIES` in the cfgs):
- `EveryRowEventuallyAcked` - `(ob[j].rev # 0) ~> (ob[j].rev = 0)` for every outbox row, including RB (default cfg only; not claimed after a destination change without an operator rebuild). Graph errors are bounded by `MaxErrors`.
- `EventualConvergence` - `<>[](no rows, batch empty, graph = DB)` (default cfg only).
- `StaleEventuallyFlagged` - `(ident # dest) ~> (marker = 1 \/ ident = dest)` (dest cfg).
- `RebuildPersisted` - `(RB row present) ~> (RB row absent and ident = dest)` (dest cfg).

## TLC results

Run from this directory with `export TLC_WORKERS=2` (shared CPU), or `scripts/verify-tla.sh specs/tla/projection_outbox` from the repository root. `MaxErrors = 1` permits a graph error and retry while preserving finite liveness bounds.

Default config (`ProjectionOutbox.cfg`: Keys={k1,k2}, MaxWrites=3, MaxResets=1, MaxCrashes=2, MaxErrors=1, MaxDests=0):
- **PASS.** `Model checking completed. No error has been found.`
- 255,044 states generated, 109,848 distinct, depth 22. Temporal checks on 439,392 distinct states.

Destination config (`ProjectionOutboxDest.cfg`: Keys={k1,k2}, MaxWrites=2, MaxResets=1, MaxCrashes=2, MaxErrors=1, MaxDests=1):
- **PASS.** No error was found; all safety invariants and both temporal properties pass.
- 73,349 states generated, 25,772 distinct, depth 19. Temporal checks cover 51,544 distinct states.

Mutation checks:
- `ProjectionOutboxGroupAck.expect-violation.cfg`: the mutant acknowledges after a failed group operation without a receipt; expected `NoUnsentGroupAck` witness. The trace has 280 generated, 203 distinct states, depth 7.
- `ProjectionOutboxDest_mut_split_ack.cfg`: splitting rebuild marker ack from identity persistence (`AtomicRebuildAck = FALSE`) **violates `RebuildPersisted`**, as expected. 74,551 states generated, 26,306 distinct, depth 20. This retains the historical counterexample for the prior two-commit behavior.

The resource batch model checks the combined prefix-ack transition and the split-ack rebuild mutation. Earlier key-row revision-guard and mark-rebuild scratch mutations are historical checks and were not rerun for this batch change.

Run commands: `sany ProjectionOutbox.tla`, then `tlc ProjectionOutbox.tla ProjectionOutbox.cfg` and `tlc ProjectionOutbox.tla ProjectionOutboxDest.cfg` from this directory.

## Findings

The production-model configurations pass the listed safety and liveness checks. The batch extension verifies that only the successfully delivered prefix is committed, using current exact revisions.

Verified by the model (from `ProjectionOutbox.cfg`):
- The key-row ack guard (`outbox.rs:106`, `AND revision=$2`) is essential. Without it, a late ack removes a newer row and the graph stays stale.
- Deleted entries are applied without reading the DB (`runner.rs:181-182`). This is safe only because a later commit rewrites the same key row, so the stale delete is never the last word (`NoResurrection`, `NoStaleGraphAtRest`).
- Commits while an RB row is pending do not write key rows; they bump the RB revision (`outbox.rs:11`). A rebuild ack for the older revision then fails (`rev` mismatch), which forces another rebuild. The rebuild snapshot is therefore safe.

### Answer to the rebuild-marker question

Question: does `mark_rebuild` serialize with the RB ack, and can a rebuild request made during an in-flight rebuild be lost?

- **`mark_rebuild` takes no lock.** `projection_state.rs:35-39` is a single autocommit `INSERT INTO metadata ... projection_rebuild = 0x01`. It does not use `pg_advisory_xact_lock(14,1)` (`outbox.rs:128-133`) and is not in a transaction. The RB ack takes lock 14,1 (`outbox.rs:104`).
- **The ack's marker write is conditional.** `outbox.rs:112-115` writes `projection_rebuild = 0x00` only when `affected == 1`, i.e. the RB row matched the revision. The earlier note ("unconditionally") was wrong.
- **Serialization is by the deliverer lock, not by the marker lock.** Both `mark_projection_rebuild_required` (`runner.rs:84`) and the RB ack (`runner/rebuild.rs:101`, via `rebuild_graph` in `runner.rs:131`) run only inside `run_owned_projection`, which holds the single-deliverer advisory lock `14,3` (`projection_delivery.rs:28`, acquired `runner.rs:66-70`). No other production caller of either exists (grep: `ack_projection` only at `runner.rs:187` and `runner/rebuild.rs:101`; `mark_projection_rebuild_required` only at `runner.rs:84`). So a mark cannot interleave with a rebuild ack in one process.
- **A mark cannot start during an in-flight rebuild.** The mark happens at run start only when the head is not RB (`runner.rs:116-118`, `destination_needs_rebuild`), and only when there is no batch. A rebuild in flight holds an RB row and a batch. The model confirms this by guard (`MarkRebuild` requires no RB row and no batch); the scratch copy that drops the RB-row guard shows no safety violation either.
- **A marker set before a rebuild is cleared by that rebuild, which is correct.** Operator request after a mark leaves `marker = 1` with an RB row; the RB ack clears it, and that rebuild's snapshot postdates the mark. The marker is only read for reporting (`state()`, `projection_state.rs:5-13`, feeding `rebuild_required`). Destination gating reads `ident` and the RB head, not the marker (`runner.rs:104-118`). So a lost marker cannot produce a stale graph.
- **Rebuild requests during an in-flight rebuild are not lost.** `request_rebuild` takes lock 14,1 (`outbox.rs:122`), deletes all rows, and inserts a new RB row with a new revision (`reset_outbox`, `outbox.rs:135-142`). The older rebuild's ack then matches no row: `affected == 0`, no marker write, `rebuild_graph` returns `Ok(Some(0))` (`runner/rebuild.rs:99-103` with `:101`), no identity persist (`runner.rs:94`). The newer RB row stays and the next run rebuilds. The `RequestRebuild` action is unguarded in the model, and the RB-revision-guard mutant shows that the revision check is what prevents the loss.
- **Residual risk (not modelled):** a deliverer whose DB connection dies may keep running while Postgres releases lock 14,3. Its metadata writes are then not fenced (only the graph is fenced, `graph-store/src/fence.rs:55-91`). Its RB ack is still revision-checked, so the effect is limited to the marker, which is report-only.

### Historical split-ack witness (`AtomicRebuildAck = FALSE`)

The mutation config preserves the prior counterexample: destination change, RB request, RB rebuild, RB ack commits and removes the marker, **crash before a separate `persist_identity`**, then no RB row remains and `ident` stays stale. The current production model combines matching sentinel acknowledgement, marker clear, and identity write atomically, so `RebuildPersisted` passes.

- This was a stuck, over-reported rebuild flag rather than stale graph content. The current atomic acknowledgement closes the modeled crash window; no live PostgreSQL test is claimed here.

Not modelled, flagged for code review (not verified as bugs):
- Overflow path (`Pending::enqueue`, `MAX_PROJECTION_ROWS`, `outbox.rs:30-37`). Under overflow a commit becomes a rebuild with the key rows cleared (`outbox.rs:11`, `rebuild = ... OR a.count > $3`). The model's `Commit` only covers the RB-present and RB-absent (no overflow) cases.

## Simplifications

- Two keys, bounded revisions (one revision per commit and per reset) and bounded budgets. Liveness is checked under finite budgets.
- Each commit touches one key. A multi-key transaction gets one revision per row (`nextval` per row in `outbox.rs:11`) and commits atomically, so it is equivalent to consecutive single-key commits for the drain (drain reads only committed rows).
- Each commit is atomic (resource write plus outbox write). The advisory lock (`14,1`) is implied by atomic steps; interleavings inside a transaction are not modelled.
- Graph state is the node record only (existence and revision). `deliver_resource` also clears and rewrites tags and incident edges (`runner.rs:208-210`, `:215-250`); those are folded into the node step. "Graph equals DB" therefore means node records, not tags or edges. Edge and tag consistency is not checked.
- Each graph delivery, and the RB rebuild, is one atomic step. The real code makes several graph calls; partial-node and partial-rebuild states are not observable. A crash between calls is approximated by `Crash` after the graph write.
- `ver` abstracts the content version of the DB record. The Rust `resources` table has no revision column.
- Single deliverer and crash semantics only. Graph fencing (`graph-store/src/fence.rs:4-15`, `:55-91`: WATCH on the owner token before each write) is assumed to reject stale in-flight writes; stale writes are not modelled.
- Batch limit is "all rows" (the Rust limit is a parameter, 1..=1000 rows; `runner.rs:21`).
- `metadata.projection_identity` is a single value (`dest`); the identity comparison is `ident # dest`. The `identity.differs` details are not modelled.
- Reference-edge and deletion-completion enqueue sites (`references/write.rs:181`, `completion/deletion/projection.rs:47`) are folded into `Commit`.

## Historical review (2026-12-08)

This records the earlier single-entry ACK model and the split rebuild-identity write. The current batch-model mapping and verification results follow it.

Reviewer pass against the Rust source, independent of the original author.

Verified:
- Every citation in the spec header and README. Drifted or wrong citations were fixed: `projection_delivery.rs:303-327` and `:309-327` (the file has 39 lines; the lock is `:21-38`), `projection_state.rs:362-366` (mark is `:35-39`), `runner.rs:116-125` (drain is `:125`, deliver_batch `:120-142`), `runner/outbox.rs` (the drain is `postgres/outbox.rs:69-79`), `runner.rs:192-213` snapshot/absent/upsert sub-ranges, `rebuild.rs` ack at `:101`.
- Guards and effects of every action against `outbox.rs`, `runner.rs`, `runner/rebuild.rs`, `projection_read.rs`, `projection_state.rs`, `projection_delivery.rs`, `graph-store/src/fence.rs`.
- Found and modelled the two actions the original spec lacked: `mark_projection_rebuild_required` (with the rebuild marker and destination identity) and `persist_identity`.
- Found the README's "unconditional" marker write was conditional on `affected == 1` (`outbox.rs:112-115`).

## Current batch-model update (2026-12-12)

- `ProjectionOutbox.tla` now represents serial graph delivery with `sent` as the successful prefix, `GraphError` before the failed item, and one `AckBatch` transition that commits only matching exact revisions. Crash before that transition leaves the whole batch durable; after it, only remaining rows are replayed. The same transition models the singleton RB acknowledgement with atomic identity persistence. `BatchNoRebuildWithKeys` checks the sentinel remains separate.
- The optional group path models two contiguous live keys: `SnapshotGroup` saves an earlier DB snapshot, then `CreateGroup` atomically creates both nodes only if both graph keys are absent. Concurrent commits can occur between these steps; their newer revisions survive the exact receipt transaction. An existing graph node uses ordered single-entry fallback. `GroupError` has no receipt, and `NoUnsentGroupAck` plus `ProjectionOutboxGroupAck.expect-violation.cfg` checks this fence.
- Configs include `MaxErrors = 1` so graph failure and retry are explored without unbounded errors defeating liveness.
- The README maps these transitions to `deliver_entries`, `ack_batch`, `ack`, `request_rebuild`, `reset_outbox`, and `lock_revision`.
