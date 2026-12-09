# Projection outbox delivery (Postgres -> graph store) TLA+ model

## Current acknowledgement contract

The matching rebuild acknowledgement now stores the destination identity
in the same PostgreSQL transaction that removes the rebuild marker. A stale
revision changes neither. The destination configuration with
AtomicRebuildAck enabled passes RebuildPersisted over 10,482 distinct states.
The split-ack mutation still fails RebuildPersisted over 10,749 states.
The prior crash-window analysis below is retained as historical evidence;
it describes AtomicRebuildAck disabled. This does not model all graph or
delivery-lock failure modes.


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
| `batch`, `stage` | drained batch (head entry) and whether head is applied to graph | deliverer in-memory state |
| `acked[k]`, `ackedDel[k]` | history: highest acked revision / delete revision per key (per destination) | ack history (model only) |
| `dest` | current destination (endpoint + graph name), a counter | runner config (`graph.target_identity()`) |
| `ident` | stored projection identity; `dest` is the value it must equal | metadata `projection_identity` (`runner.rs:109`, written `runner.rs:252-265`) |
| `marker` | metadata `projection_rebuild` marker: 1 = rebuild required | metadata `projection_rebuild` (`projection_state.rs:35-39`; cleared `outbox.rs:112-115`) |
| `pendingPersist` | RB ack committed, `persist_identity` not yet run (same run) | `runner.rs:95` after `runner.rs:90-95` |
| `staleDelta` | ghost: a key entry was applied while `ident # dest` (must stay FALSE) | model only |
| `writes`, `resets`, `crashes` | budgets | model only |

`RB` is the full-rebuild sentinel row (`resource_key = 0x00`). Resource keys are length-prefixed
(`work/transitions.rs:107-118`: four length-prefixed text fields, so a key is never the single byte `0x00`).

## Transitions

| Action | From -> To | Trigger | Guard / effect | Source |
|---|---|---|---|---|
| `Commit(k, del)` | any -> any | writer transaction commits a change to k | no RB row: upsert row k with `rev = rs+1`. RB row present: delete all key rows, bump RB row to `rs+1` (key row not written) | `commit.rs:210-224`, `commit.rs:371`, `outbox.rs:45-66` (flush, lock at :55), `outbox.rs:11` (INSERT decision), `outbox.rs:22-43` (enqueue) |
| `RequestRebuild` | any -> any | `request_graph_rebuild` / `request_rebuild` | delete all rows, insert RB row with `rev = rs+1`. No deliverer guard: may happen while an RB rebuild is in flight | `outbox.rs:120-126` (lock :122), `outbox.rs:135-142`, callers `src/graph_rebuild.rs:29`, `src/sweep_command/enabled.rs:25` |
| `Drain` | idle -> batch loaded | batch empty, rows exist, not (`ident # dest` and no RB row), not `pendingPersist` | batch = RB row alone if present, else key rows by revision ascending | `outbox.rs:69-79` (ORDER BY at :76), `runner.rs:120-125` (drain :125), stale gate `runner.rs:116-118`, `runner.rs:83-86` |
| `DeliverHead` (RB) | send -> ack | head is RB | graph := snapshot of DB (clear then copy, one step) | `runner/rebuild.rs:80-104` (clear :86, snapshot :87) |
| `DeliverHead` (delete) | send -> ack | head is deleted entry | graph node k := absent at `rev`; DB is not read | `runner.rs:181-182` |
| `DeliverHead` (upsert) | send -> ack | head is live entry | graph := DB state at this moment (absent -> delete) | `runner.rs:192-207` (snapshot :198, absent delete :200-203, upsert :204-207), `projection_read.rs:17-26` (REPEATABLE READ snapshot) |
| `AckHead` | ack -> send (pop) | `ack_projection` | row removed only if `ob[k].rev = entry.rev`; `acked`/`ackedDel` updated on removal. RB removal also sets `marker := 0` and `pendingPersist := (ident # dest)` | `outbox.rs:98-118` (DELETE :106; metadata write :112-115 only if `affected == 1`), `runner.rs:186-189`, `runner/rebuild.rs:101` |
| `MarkRebuild` | idle -> marked | `run_owned_projection` finds `ident # dest` with no RB row at the head | `marker := 1`; no batch, no `pendingPersist`, `marker = 0` | `runner.rs:83-85` (mark :84), `runner.rs:104-118`, `projection_state.rs:35-39` (single autocommit INSERT, no lock) |
| `PersistIdent` | ack -> idle | `persist_identity` after the run's batch | `ident := dest` | `runner.rs:95`, `runner.rs:252-265` |
| `Crash` | any non-idle -> idle | deliverer process dies (before send, between send and ack, or between RB ack and persist) | batch and `pendingPersist` dropped; graph, outbox and metadata kept | `projection_delivery.rs:21-38` (tx-scoped lock 14,3 released on drop) |
| `ChangeDest` | any -> any | operator changes endpoint/graph name and restarts | `dest := dest+1`; in-memory batch and `pendingPersist` dropped; graph unchanged or empty (nondeterministic); per-destination ack history reset | operator action; runner config (`runner.rs:60-63`) |

Fairness: `WF` on the deliverer steps (`Drain`, `DeliverHead`, `AckHead`, `MarkRebuild`, `PersistIdent`).
Writers, rebuild requests, destination changes and crashes are unfair but bounded by budgets. The operator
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

Liveness (`PROPERTIES` in the cfgs):
- `EveryRowEventuallyAcked` - `(ob[j].rev # 0) ~> (ob[j].rev = 0)` for every outbox row, including RB (default cfg only; not claimed after a destination change without an operator rebuild).
- `EventualConvergence` - `<>[](no rows, batch empty, graph = DB)` (default cfg only).
- `StaleEventuallyFlagged` - `(ident # dest) ~> (marker = 1 \/ ident = dest)` (dest cfg).
- `RebuildPersisted` - `(RB row present) ~> (RB row absent and ident = dest)` (dest cfg). **Expected to fail**, see Findings.

## TLC results

Run from this directory with `export TLC_WORKERS=2` (shared CPU). `tlc` is the wrapper at `/c/Users/prior/bin/tlc`.

Default config (`ProjectionOutbox.cfg`: Keys={k1,k2}, MaxWrites=3, MaxResets=1, MaxCrashes=2, MaxDests=0):
- **PASS.** `Model checking completed. No error has been found.`
- 82,219 states generated, 39,505 distinct, depth 21. Temporal checks on 158,020 distinct states.
- Same counts as before the destination extension (the new actions are disabled when `MaxDests = 0`).

Destination config (`ProjectionOutboxDest.cfg`: Keys={k1,k2}, MaxWrites=2, MaxResets=1, MaxCrashes=2, MaxDests=1):
- **FAIL on temporal property `RebuildPersisted`** (expected; see Findings). `Error: Temporal property RebuildPersisted was violated.`
- All listed safety invariants pass (TLC checks invariants before temporal properties).
- 28,129 states generated, 10,749 distinct, depth 19 at the violation.
- Property isolation (scratch cfg with only `StaleEventuallyFlagged`): **PASS**, 28,129 generated, 10,749 distinct.
- Removing the window crash (scratch copy: `Crash` guard `batch # <<>>` only): `RebuildPersisted` **PASS**, 27,951 generated, 10,749 distinct. The violation is exactly the crash between RB ack and `persist_identity`.

Larger bounds (default config with MaxWrites=4, MaxResets=2, MaxCrashes=3, MaxDests=0), scratch copy:
- **PASS.** `Model checking completed. No error has been found.` 2,953,460 generated, 1,185,565 distinct, depth 31. About 5 minutes with 2 workers.

Mutation checks (scratch copies):
- `AckHead` with the key-row `revision=$2` guard removed (`IF ob[e.key].rev # 0`): **violated** `NoStaleGraphAtRest` (771 distinct states in this run; the count at the first violation varies with worker scheduling; the README's earlier figure of 1,243 was not reproduced).
- `AckHead` with the RB revision guard removed (`IF e.key = RB \/ ob[e.key].rev = e.rev`), default cfg: **violated** `NoStaleGraphAtRest`. A late rebuild ack would delete a newer RB row, so the newer request's effect is lost.
- `MarkRebuild` allowed while an RB row is pending (guard `StaleNeedsMark` replaced by `ident # dest`), dest cfg: all safety invariants **pass**. A marker set during a pending rebuild is harmless.
- Crash-window removal (see above): fixes `RebuildPersisted`.

Probes (scratch copy, negated invariants, to show the new states are reached): `marker = 1`, `~pendingPersist`, `ident = dest` after a change, `ident # dest` are all reachable (each probe violated). `marker = 1` with an RB row present is also reachable (operator request after a mark).

Run commands: `sany ProjectionOutbox.tla`, then `tlc ProjectionOutbox.tla ProjectionOutbox.cfg` and `tlc ProjectionOutbox.tla ProjectionOutboxDest.cfg` from this directory.

## Findings

No violation of the safety properties. One liveness gap, found by the destination extension (not a data-loss bug).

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

### New finding: crash between RB ack and identity persist

`RebuildPersisted` fails in the destination config. The trace: destination change, RB request, RB rebuild, RB ack (`outbox.rs:104-116` commits, marker cleared, RB row gone), **crash before `persist_identity` (`runner.rs:95`)**, then nothing recreates an RB row and `ident` stays stale.

- Consequence per the code: the next run calls `destination_needs_rebuild` with `pending == 0`, sees `changed`, and marks again (`runner.rs:113-114`). `rebuild_required` stays true until an operator runs a graph rebuild (`src/graph_rebuild.rs:28-41`, or `sweep --rebuild`). The graph itself is complete, so this is a stuck, over-reported flag, not a stale graph.
- Likelihood: requires a crash in the window between two statements in the same run. Medium confidence on the code path; not reproduced against a live Postgres.
- The fix would be to make the ack and identity write one transaction, or to persist the identity before the RB ack (with the usual trade-offs). Not changed here (Rust is out of scope).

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

## Review (2026-12-08)

Reviewer pass against the Rust source, independent of the original author.

Verified:
- Every citation in the spec header and README. Drifted or wrong citations were fixed: `projection_delivery.rs:303-327` and `:309-327` (the file has 39 lines; the lock is `:21-38`), `projection_state.rs:362-366` (mark is `:35-39`), `runner.rs:116-125` (drain is `:125`, deliver_batch `:120-142`), `runner/outbox.rs` (the drain is `postgres/outbox.rs:69-79`), `runner.rs:192-213` snapshot/absent/upsert sub-ranges, `rebuild.rs` ack at `:101`.
- Guards and effects of every action against `outbox.rs`, `runner.rs`, `runner/rebuild.rs`, `projection_read.rs`, `projection_state.rs`, `projection_delivery.rs`, `graph-store/src/fence.rs`.
- Found and modelled the two actions the original spec lacked: `mark_projection_rebuild_required` (with the rebuild marker and destination identity) and `persist_identity`.
- Found the README's "unconditional" marker write was conditional on `affected == 1` (`outbox.rs:112-115`).

Changed:
- `ProjectionOutbox.tla`: citation fixes in the header and on actions; `Drain` gated on `ident = dest` or an RB row, and on `~pendingPersist`; new variables and actions `ChangeDest`, `MarkRebuild`, `PersistIdent`; RB ack sets the marker and the pending persist; `Crash` covers the RB-ack/persist window; new invariants `NoStaleDelta`, `MarkerImpliesStale`; new properties `StaleEventuallyFlagged`, `RebuildPersisted`; `NoStaleGraphAtRest`, `GraphNotOlderThanAcked`, `NoResurrection` are now conditional on `ident = dest`.
- `ProjectionOutbox.cfg`: added `MaxDests = 0` and the two new invariants. Default counts are unchanged.
- `ProjectionOutboxDest.cfg`: new.
- `README.md`: citations, state, transitions, invariants, results, findings (the answer above), simplifications (edges and tags are not in the graph model; that was overstated before).

Final TLC results (after the changes; 2 workers):
- `ProjectionOutbox.cfg`: PASS. 82,219 generated, 39,505 distinct, depth 21; 158,020 distinct states in the temporal check.
- `ProjectionOutboxDest.cfg`: FAIL on temporal property `RebuildPersisted` (the window finding above). All listed safety invariants pass. 28,129 generated, 10,749 distinct, depth 19 at the violation.
- Scratch checks: `StaleEventuallyFlagged` PASS; `RebuildPersisted` PASS without the window crash; larger bounds (MaxWrites=4, MaxResets=2, MaxCrashes=3) PASS, 2,953,460 generated, 1,185,565 distinct, depth 31.
