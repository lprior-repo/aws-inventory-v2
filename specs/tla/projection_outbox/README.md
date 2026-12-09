# Projection outbox delivery (Postgres -> graph store) TLA+ model

Files:
- `ProjectionOutbox.tla` - the spec (source references in the header comment and on each action)
- `ProjectionOutbox.cfg` - TLC config (2 keys, 3 writes, 1 rebuild request, 2 crashes)

Source scope: `crates/engine/src/inventory/postgres/{outbox,projection_api,projection_delivery,projection_state,projection_read}.rs`,
`crates/engine/src/inventory/projection/runner.rs` and `runner/rebuild.rs` (deliverer), `postgres/schema/shared.rs:30` (table).

## State

| Variable | Meaning | Rust origin |
|---|---|---|
| `db[k] = [ver, live]` | resource record; `ver` = revision of last commit touching k | `resources` table (no revision column; abstraction) |
| `rs` | last issued revision | `inventory.projection_revision_seq` |
| `ob[j] = [rev, del]` for `j in Keys + {RB}` | outbox row; `rev = 0` means no row | `projection_outbox` (PK `resource_key`) |
| `graph[k] = [ver, live]` | graph node state | graph store |
| `batch`, `stage` | drained batch (head entry) and whether head is applied to graph | deliverer in-memory state |
| `acked[k]`, `ackedDel[k]` | history: highest acked revision / delete revision per key | ack history (model only) |
| `writes`, `resets`, `crashes` | budgets | model only |

`RB` is the full-rebuild sentinel row (`resource_key = 0x00`). Resource keys are length-prefixed
(`work/transitions.rs:107-117`), so they can never equal the sentinel.

## Transitions

| Action | From -> To | Trigger | Guard / effect | Source |
|---|---|---|---|---|
| `Commit(k, del)` | any -> any | writer transaction commits a change to k | no RB row: upsert row k with `rev = rs+1`. RB row present: delete all key rows, bump RB row to `rs+1` (key row not written) | `commit.rs:210-224`, `commit.rs:371`, `outbox.rs:45-66` (flush), `outbox.rs:11` (INSERT decision), `outbox.rs:22-43` (enqueue) |
| `RequestRebuild` | any -> any | `request_graph_rebuild` / `request_rebuild` | delete all rows, insert RB row with `rev = rs+1` | `outbox.rs:120-126`, `outbox.rs:135-142`, production callers `src/graph_rebuild.rs:29`, `src/sweep_command/enabled.rs:25` |
| `Drain` | idle -> batch loaded | deliverer has no batch and rows exist | batch = RB row alone if present, else key rows by revision ascending | `outbox.rs:69-79` (ORDER BY at :76), `runner.rs:116-125` |
| `DeliverHead` (RB) | send -> ack | head is RB | graph := snapshot of DB (clear then copy, one step) | `runner/rebuild.rs:80-104` (clear :86, snapshot :87) |
| `DeliverHead` (delete) | send -> ack | head is deleted entry | graph node k := absent at `rev`; DB is not read | `runner.rs:181-182` |
| `DeliverHead` (upsert) | send -> ack | head is live entry | graph := DB state at this moment (absent -> delete) | `runner.rs:192-207`, `projection_read.rs:17-26` (REPEATABLE READ snapshot) |
| `AckHead` | ack -> send (pop) | `ack_projection` | row removed only if `ob[k].rev = entry.rev`; `acked`/`ackedDel` updated on removal | `outbox.rs:98-118` (DELETE with `revision=$2` at :106), `runner.rs:186-189` |
| `Crash` | any non-idle -> idle | deliverer process dies (before send or between send and ack) | batch dropped; graph and outbox kept | `projection_delivery.rs:303-327` (tx-scoped lock released on drop) |

Fairness: `WF` on the deliverer steps (`Drain`, `DeliverHead`, `AckHead`). Writers, rebuild
requests and crashes are unfair but bounded by budgets.

## Invariants

Safety (`INVARIANTS` in cfg):
- `TypeOK` - type correctness and budget bounds.
- `NoRowCoexistence` - an RB row excludes all key rows (`outbox.rs:11` decision logic).
- `RowMatchesDB` - a key row mirrors the latest commit to that key (rev and deleted flag).
- `RBIsLatest` - the RB row's revision is the latest issued revision.
- `NoStaleGraphAtRest` - when no outbox rows exist, the graph equals the DB for every key. A row is removed only on a matching revision, and the graph is written from a snapshot taken after the drain.
- `GraphNotOlderThanAcked` - `graph[k].ver >= acked[k]`: the graph never holds an older revision than one already acknowledged.
- `NoResurrection` - a live graph node has a revision newer than any acknowledged delete for that key.

Liveness (`PROPERTIES`):
- `EveryRowEventuallyAcked` - `(ob[j].rev # 0) ~> (ob[j].rev = 0)` for every outbox row, including RB.
- `EventualConvergence` - `<>[](no rows, batch empty, graph = DB)`.

## TLC results

Default config (`ProjectionOutbox.cfg`: Keys={k1,k2}, MaxWrites=3, MaxResets=1, MaxCrashes=2):
- **PASS.** `Model checking completed. No error has been found.`
- 82,219 states generated, 39,505 distinct, depth 21. Temporal checks on 158,020 states.

Larger bounds (MaxWrites=4, MaxResets=2, MaxCrashes=3), run in a scratch copy:
- **PASS.** 2,953,460 generated, 1,185,565 distinct. About 1m45s.

Mutation check (scratch copy): `AckHead` with the `revision=$2` guard removed (`ack` deletes any row for the key).
- **Violated:** `NoStaleGraphAtRest`, after 1,243 distinct states. The invariant catches the bug the guard exists to prevent.

Run commands: `sany ProjectionOutbox.tla`, then `tlc ProjectionOutbox.tla ProjectionOutbox.cfg -workers auto` from this directory.

## Findings

No real violation found. Nothing reported as a potential bug from this model.

Items verified by the model that are worth keeping in mind when the Rust changes:
- The ack guard (`outbox.rs:106`, `AND revision=$2`) is essential. Without it, a late ack removes a newer row and the graph stays stale.
- Deleted entries are applied without reading the DB (`runner.rs:181-182`). This is safe only because a later commit rewrites the same key row, so the stale delete is never the last word. The model checks this (`NoResurrection`, `NoStaleGraphAtRest`).
- Commits while an RB row is pending do not write key rows; they bump the RB revision (`outbox.rs:11`). A rebuild ack for the older revision then fails (`rev` mismatch), which forces another rebuild. This is what makes the rebuild snapshot safe.

Not modelled, flagged for code review (not verified as bugs):
- `ack_projection` for RB unconditionally writes metadata `projection_rebuild = 0x00` (`outbox.rs:112-115`). If `mark_projection_rebuild_required` (`projection_state.rs:362-366`, called from `runner.rs:84`) runs during an in-flight rebuild, the rebuild ack could clear a marker that was set after the rebuild's snapshot. Worth checking whether the destination-change path can run concurrently with a rebuild.

## Simplifications

- Two keys, bounded revisions (one revision per commit and per reset) and bounded budgets. Liveness is checked under finite budgets.
- Each commit is atomic (resource write plus outbox write). The advisory lock (`14,1`) is implied by atomic steps; interleavings inside a transaction are not modelled.
- Each graph delivery is one atomic step. `deliver_resource` makes several graph calls (upsert, clear tags, tags, edges); a crash between them is approximated by `Crash` after the graph write. Partial-node states are not observable.
- `ver` abstracts the content version of the DB record. The Rust `resources` table has no revision column.
- Single deliverer and crash semantics only. Graph fencing (`projection_delivery.rs:309-327`, `graph-store/src/fence.rs`) is assumed to reject stale in-flight writes; stale writes are not modelled.
- Batch limit is "all rows" (the Rust limit is a parameter, 1..=1000 rows).
- `metadata.projection_identity`, `destination_needs_rebuild` (`runner.rs:104-118`) and the metadata rebuild marker are not modelled.
- Overflow path (`Pending::enqueue`, `MAX_PROJECTION_ROWS`, `outbox.rs:30-37`) is not modelled; the row-count decision is abstracted away.
- Reference-edge and deletion-completion enqueue sites (`references/write.rs:181`, `completion/deletion/projection.rs:47`) are folded into `Commit`.
