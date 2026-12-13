---- MODULE ProjectionOutbox ----
(*
Model of Projection outbox delivery from the Postgres inventory store to the
graph store. Two resources (Keys), one full-rebuild sentinel row (RB).
Destination identity, the rebuild marker and mark_projection_rebuild_required
are modelled in the extension (MaxDests > 0 in the cfg). With MaxDests = 0 the
destination never changes and those actions are disabled.

Abstractions:
  - "ver" of a resource record is the outbox revision of the commit that last
    wrote it. The Rust resources table has no revision column; this makes the
    "graph never older than acked" property expressible.
  - A writer commit is one atomic transaction (resource write + outbox write
    under the revision advisory lock). Intra-transaction interleaving is not
    modelled.
  - Entries from one drain are delivered serially in graph order. The successful
    prefix is acknowledged in one transaction at completion or graph error;
    the failed entry and suffix remain in the outbox. A crash before that
    transaction replays the whole drain; after it, only remaining rows replay.
  - When the entire bounded batch contains live, graph-absent candidates, the
    optional isolated-node path takes one earlier DB snapshot and attempts one
    atomic multi-node graph CREATE. Commits may interleave before that CREATE;
    exact receipt revisions keep newer outbox rows pending. Tags and edges are
    abstracted as absent. A false CREATE result falls back to ordered entries.
    A graph error gives no group receipt and acknowledges none of that group.
    The real deliver_resource performs
    several graph calls (upsert, clear_tags, tags, edges); a crash between them
    is approximated by Crash after the graph write. The rebuild (clear, paged
    node/edge passes) is one atomic step too; partial graph states during a
    rebuild are not observable in this model.
  - Single deliverer (advisory lock 14,3). Crash drops the in-memory batch and
    the deliverer restarts with a fresh drain. Graph fencing (generation) is
    not modelled: no stale in-flight graph writes exist.
  - A destination change is a process restart with a new endpoint/graph name:
    the in-memory batch is dropped, the durable outbox and metadata survive,
    and the graph content is either unchanged or empty (nondeterministic).

Source references (crates/engine/src/inventory/...):
  Commit INSERT rules ........ postgres/outbox.rs:11, 45-66 (Pending::flush)
  Pending::enqueue ........... postgres/outbox.rs:22-43
  lock_revision 14,1 ......... postgres/outbox.rs::lock_revision
  reset_outbox ............... postgres/outbox.rs::reset_outbox
  drain (ORDER BY) ........... postgres/outbox.rs:69-79 (ORDER at :76)
  batch ack (exact key+rev) .. postgres/outbox.rs::ack_batch
  rebuild ack (exact rev) .... postgres/outbox.rs::ack (conditional metadata update)
  request_rebuild ............ postgres/outbox.rs::request_rebuild -> reset_outbox
  mark_rebuild (no lock) ..... postgres/projection_state.rs:35-39
  REPEATABLE READ snapshot ... postgres/projection_read.rs:17-26
  delivery lock 14,3 ......... postgres/projection_delivery.rs:21-38 (try lock :28)
  graph fence ................ graph-store/src/fence.rs:4-15 (CLAIM), 55-91 (request)
  run_owned_projection ....... projection/runner.rs:76-98 (mark at :84, claim :90)
  destination_needs_rebuild .. projection/runner.rs:104-118
  deliver_batch .............. projection/runner.rs:120-142 (drain at :125)
  deliver_entries ............ projection/runner.rs:144-170
  try_create_group ........... projection/runner.rs::deliver_groups / ::try_create_group
  isolated snapshot .......... postgres/projection_read/resources.rs::isolated
  atomic node group .......... graph-store/src/falkor/isolated.rs::create_new / ::verify_created
  deliver_entry (delete w/o DB read) projection/runner.rs:172-190 (:181-182)
  deliver_resource (snapshot) projection/runner.rs:192-213 (snapshot :198,
                               absent delete :200-203, upsert :204-207)
  persist_identity ........... projection/runner.rs:252-265 (called :95)
  rebuild_graph .............. projection/runner/rebuild.rs:80-104 (clear :86,
                               snapshot :87, ack :101)
  schema table ............... postgres/schema/shared.rs:30
*)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    Keys,        \* resource keys (model values), 2 in the cfg
    MaxWrites,   \* budget: writer commits
    MaxResets,   \* budget: request_rebuild calls
    AtomicRebuildAck, \* FALSE retains the historical split-commit counterexample
    BrokenGroupReceipt, \* mutant: ack a fresh-node group without a successful graph receipt
    MaxCrashes,  \* budget: deliverer crashes
    MaxErrors,   \* budget: graph errors that end a drain after its successful prefix
    MaxDests     \* budget: destination (endpoint/graph name) changes, 0 = none

ASSUME AtomicRebuildAck \in BOOLEAN /\ BrokenGroupReceipt \in BOOLEAN /\ Keys # {} /\ MaxWrites \in Nat /\ MaxResets \in Nat /\ MaxCrashes \in Nat /\ MaxErrors \in Nat
       /\ MaxDests \in Nat

RB == "RB"                      \* full_rebuild sentinel row (resource_key = 0x00 in Rust)
OKeys == Keys \cup {RB}
MaxRev == MaxWrites + MaxResets \* every commit and every reset consumes one revision

VARIABLES
    db,        \* [Keys -> [ver, live]]           resources table
    rs,        \* last issued revision (projection_revision_seq)
    ob,        \* [OKeys -> [rev, del]]           projection_outbox; rev = 0 means no row
    graph,     \* [Keys -> [ver, live]]           graph store state
    batch,     \* Seq of entries drained but not yet acked
    sent,      \* count of successful serial graph deliveries in this drain
    stage,     \* "send" (next item) | "ack" (batch complete or graph error)
    group,     \* isolated-create attempt snapshot, receipt, and witness ghost
    acked,     \* [Keys -> Nat] highest revision acked (removed) per key
    ackedDel,  \* [Keys -> Nat] highest delete revision acked per key
    writes, resets, crashes, errors,
    dest,      \* current destination id (endpoint + graph name); changes = budget used
    ident,     \* stored projection identity (metadata projection_identity); 0 = absent
    marker,    \* metadata projection_rebuild: 1 = rebuild required (mark_rebuild)
    pendingPersist, \* RB ack done and identity differs, persist_identity not yet run
    staleDelta \* ghost: a key entry was applied while ident # dest (must stay FALSE)

vars == <<db, rs, ob, graph, batch, sent, stage, acked, ackedDel, writes, resets, crashes,
          errors, group, dest, ident, marker, pendingPersist, staleDelta>>
graphVars == <<graph>>

Rec(v, l) == [ver |-> v, live |-> l]
EmptyGroupSnapshot == [k \in Keys |-> Rec(0, FALSE)]
GroupSnapshotValues == [Keys -> [ver : 0..MaxRev, live : BOOLEAN]]

GroupEntries == {batch[i].key : i \in 1..Len(batch)}
GroupEligible ==
    /\ Len(batch) = Cardinality(Keys)
    /\ GroupEntries = Keys
    /\ \A i \in 1..Len(batch) : ~batch[i].del /\ batch[i].rev > 0

AckCount ==
    IF group.mode = "snapshot" /\ group.receipt THEN Len(batch)
    ELSE IF group.mode = "snapshot" /\ BrokenGroupReceipt THEN Len(batch)
    ELSE sent

(* ---------- helpers ---------- *)

\* Outbox rows as a sequence, full_rebuild first, then revision ascending
\* (postgres/outbox.rs drain: ORDER BY full_rebuild DESC, revision, resource_key).
RECURSIVE OrdRows(_)
OrdRows(S) ==
    IF S = {} THEN <<>>
    ELSE LET j == CHOOSE x \in S : \A y \in S : ob[x].rev <= ob[y].rev
         IN <<[key |-> j, rev |-> ob[j].rev, del |-> ob[j].del]>> \o OrdRows(S \ {j})

DrainedBatch ==
    LET rows == {j \in OKeys : ob[j].rev # 0}
    IN IF ob[RB].rev # 0
       THEN <<[key |-> RB, rev |-> ob[RB].rev, del |-> FALSE]>>
       ELSE OrdRows(rows)

\* run_owned_projection (runner.rs:104-118): a changed destination with no RB
\* row at the head makes the run mark and return without delivering.
StaleNeedsMark == ident # dest /\ ob[RB].rev = 0

(* ---------- initial state ---------- *)

Init ==
    /\ db = [k \in Keys |-> Rec(0, FALSE)]
    /\ rs = 0
    /\ ob = [j \in OKeys |-> [rev |-> 0, del |-> FALSE]]
    /\ graph = [k \in Keys |-> Rec(0, FALSE)]
    /\ batch = <<>>
    /\ sent = 0
    /\ stage = "send"
    /\ group = [mode |-> "idle", snapshot |-> EmptyGroupSnapshot,
                receipt |-> FALSE, badAck |-> FALSE]
    /\ acked = [k \in Keys |-> 0]
    /\ ackedDel = [k \in Keys |-> 0]
    /\ writes = 0
    /\ resets = 0
    /\ crashes = 0
    /\ errors = 0
    /\ dest = 0
    /\ ident = 0
    /\ marker = 0
    /\ pendingPersist = FALSE
    /\ staleDelta = FALSE

(* ---------- writer side ---------- *)

\* Writer transaction committing resource k (del = TRUE for a deletion).
\* Source: commit.rs:210-224 (Pending enqueue + flush inside the commit tx),
\* outbox.rs:45-66 (flush: lock 14,1, INSERT with rebuild decision),
\* outbox.rs:11 (INSERT: while a full_rebuild row exists, the decision is
\* rebuild=true, so non-RB rows are deleted and the RB row gets the new revision;
\* the key's own row is NOT written).
Commit(k, del) ==
    /\ writes < MaxWrites
    /\ rs < MaxRev
    /\ LET rev == rs + 1 IN
        /\ db' = [db EXCEPT ![k] = Rec(rev, ~del)]
        /\ ob' = IF ob[RB].rev # 0
                 THEN [j \in OKeys |->
                         IF j = RB THEN [rev |-> rev, del |-> FALSE]
                         ELSE [rev |-> 0, del |-> FALSE]]
                 ELSE [ob EXCEPT ![k] = [rev |-> rev, del |-> del]]
        /\ rs' = rev
    /\ writes' = writes + 1
    /\ UNCHANGED <<graph, batch, sent, stage, group, acked, ackedDel, resets, crashes, errors,
                   dest, ident, marker, pendingPersist, staleDelta>>

\* request_rebuild: reset_outbox (outbox.rs:120-126, 135-142) under lock 14,1.
\* Deletes every row, inserts the RB row with a fresh revision. Not guarded by
\* the deliverer: it may happen while an RB rebuild is in flight.
RequestRebuild ==
    /\ resets < MaxResets
    /\ rs < MaxRev
    /\ LET rev == rs + 1 IN
        /\ ob' = [j \in OKeys |->
                    IF j = RB THEN [rev |-> rev, del |-> FALSE]
                    ELSE [rev |-> 0, del |-> FALSE]]
        /\ rs' = rev
    /\ resets' = resets + 1
    /\ UNCHANGED <<db, graph, batch, sent, stage, group, acked, ackedDel, writes, crashes, errors,
                   dest, ident, marker, pendingPersist, staleDelta>>

(* ---------- deliverer side ---------- *)

\* drain_projection (postgres/outbox.rs:69-79), taken when the deliverer has no
\* batch. Read-committed autocommit read: no lock, sees only committed rows.
\* Disabled when the destination is stale and no RB row exists: run_owned_projection
\* marks and returns instead (runner.rs:83-85).
Drain ==
    /\ batch = <<>>
    /\ \E j \in OKeys : ob[j].rev # 0
    /\ ~StaleNeedsMark
    /\ ~pendingPersist   \* the run that acked an RB persists the identity before returning
    /\ batch' = DrainedBatch
    /\ sent' = 0
    /\ stage' = "send"
    /\ group' = [group EXCEPT !.mode = "idle", !.snapshot = EmptyGroupSnapshot,
                 !.receipt = FALSE]
    /\ UNCHANGED <<db, rs, ob, graph, acked, ackedDel, writes, resets, crashes, errors,
                   dest, ident, marker, pendingPersist, staleDelta>>

\* Apply the head entry to the graph.
\*  - RB: rebuild_graph (rebuild.rs:80-104). clear (:86) then a REPEATABLE READ
\*    snapshot taken now (:87) copied to the graph. Modelled as one atomic step.
\*  - deleted entry: deliver_entry (runner.rs:181-182) deletes the node WITHOUT
\*    reading the DB.
\*  - upsert entry: deliver_resource (runner.rs:198-207) reads the snapshot;
\*    absent resource -> delete_node (:200-203), present -> upsert.
DeliverHead ==
    /\ batch # <<>>
    /\ stage = "send"
    /\ sent < Len(batch)
    /\ LET e == batch[sent + 1] IN
        /\ graph' =
            IF e.key = RB
            THEN [k \in Keys |-> db[k]]
            ELSE IF e.del
                 THEN [graph EXCEPT ![e.key] = Rec(e.rev, FALSE)]
                 ELSE [graph EXCEPT ![e.key] = db[e.key]]
        /\ staleDelta' = (staleDelta \/ (e.key # RB /\ ident # dest))
    /\ sent' = sent + 1
    /\ stage' = IF sent + 1 = Len(batch) THEN "ack" ELSE "send"
    /\ UNCHANGED <<db, rs, ob, batch, group, acked, ackedDel, writes, resets, crashes, errors,
                   dest, ident, marker, pendingPersist>>

\* Isolated-resource read captures one earlier PostgreSQL snapshot for the
\* complete contiguous live batch. Writers may commit before the graph CREATE.
SnapshotGroup ==
    /\ batch # <<>>
    /\ stage = "send"
    /\ sent = 0
    /\ group.mode = "idle"
    /\ GroupEligible
    /\ \A k \in Keys : db[k].live
    /\ group' = [group EXCEPT !.mode = "snapshot",
                 !.snapshot = [k \in Keys |-> db[k]], !.receipt = FALSE]
    /\ stage' = "group-create"
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, acked, ackedDel,
                   writes, resets, crashes, errors, dest, ident, marker,
                   pendingPersist, staleDelta>>

\* One fenced graph statement creates all nodes iff every key is absent.
\* Graph values come from the earlier isolated_resources snapshot.
CreateGroup ==
    /\ stage = "group-create"
    /\ group.mode = "snapshot"
    /\ \A k \in Keys : ~graph[k].live
    /\ graph' = [k \in Keys |-> group.snapshot[k]]
    /\ sent' = Len(batch)
    /\ stage' = "ack"
    /\ group' = [group EXCEPT !.receipt = TRUE]
    /\ UNCHANGED <<db, rs, ob, batch, acked, ackedDel, writes, resets,
                   crashes, errors, dest, ident, marker, pendingPersist,
                   staleDelta>>

\* Existing graph nodes make the atomic CREATE return false; then the same
\* ordered single-entry reconciliation path handles the whole group.
FallbackGroup ==
    /\ stage = "group-create"
    /\ group.mode = "snapshot"
    /\ \E k \in Keys : graph[k].live
    /\ group' = [group EXCEPT !.mode = "fallback", !.receipt = FALSE]
    /\ stage' = "send"
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, acked, ackedDel,
                   writes, resets, crashes, errors, dest, ident, marker,
                   pendingPersist, staleDelta>>

\* A graph error during the atomic group operation yields no group receipt.
GroupError ==
    /\ stage = "group-create"
    /\ group.mode = "snapshot"
    /\ errors < MaxErrors
    /\ stage' = "ack"
    /\ errors' = errors + 1
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, group, acked, ackedDel,
                   writes, resets, crashes, dest, ident, marker,
                   pendingPersist, staleDelta>>

\* A graph error aborts this drain after its successful prefix. The failed
\* entry and suffix remain unacknowledged and will be replayed on the next drain.
GraphError ==
    /\ batch # <<>>
    /\ stage = "send"
    /\ sent < Len(batch)
    /\ errors < MaxErrors
    /\ stage' = "ack"
    /\ errors' = errors + 1
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, group, acked, ackedDel,
                   writes, resets, crashes, dest, ident, marker,
                   pendingPersist, staleDelta>>

\* One transaction ACKs every matching row in the successful prefix. The SQL
\* deletes exact current (key, revision) pairs only; a changed or failed row
\* and every suffix entry stay durable. The RB sentinel is never mixed in a batch.
AckBatch ==
    /\ batch # <<>>
    /\ stage = "ack"
    /\ ob' = [j \in OKeys |->
          IF \E i \in 1..AckCount : batch[i].key = j /\ ob[j].rev = batch[i].rev
          THEN [rev |-> 0, del |-> FALSE] ELSE ob[j]]
    /\ acked' = [k \in Keys |->
          IF \E i \in 1..AckCount : batch[i].key = k /\ ob[k].rev = batch[i].rev
          THEN ob[k].rev
          ELSE acked[k]]
    /\ ackedDel' = [k \in Keys |->
          IF \E i \in 1..AckCount : batch[i].key = k /\ ob[k].rev = batch[i].rev /\ batch[i].del
          THEN ob[k].rev
          ELSE ackedDel[k]]
    /\ marker' = IF \E i \in 1..AckCount : batch[i].key = RB /\ ob[RB].rev = batch[i].rev
                 THEN 0 ELSE marker
    /\ ident' = IF AtomicRebuildAck /\ (\E i \in 1..AckCount : batch[i].key = RB /\ ob[RB].rev = batch[i].rev)
                THEN dest ELSE ident
    /\ pendingPersist' = IF \E i \in 1..AckCount : batch[i].key = RB /\ ob[RB].rev = batch[i].rev
                         THEN ~AtomicRebuildAck /\ ident # dest ELSE pendingPersist
    /\ batch' = <<>>
    /\ stage' = "send"
    /\ sent' = 0
    /\ group' = [group EXCEPT !.mode = "idle", !.snapshot = EmptyGroupSnapshot,
                 !.receipt = FALSE,
                 !.badAck = group.badAck \/ (BrokenGroupReceipt /\ group.mode = "snapshot"
                     /\ ~group.receipt
                     /\ \E i \in 1..AckCount : batch[i].key \in Keys
                          /\ ob[batch[i].key].rev = batch[i].rev)]
    /\ UNCHANGED <<db, rs, graph, writes, resets, crashes, errors, dest, staleDelta>>

\* mark_projection_rebuild_required (runner.rs:83-85 -> projection_state.rs:35-39).
\* Runs at the start of a run, before any batch exists, and only when no RB row
\* is pending (the head check at runner.rs:116-117). projection_state.rs:35-39
\* takes NO lock; it is serialised with the RB ack only because both run in the
\* single deliverer that holds lock 14,3.
MarkRebuild ==
    /\ batch = <<>>
    /\ ~pendingPersist   \* same run as the RB ack: no new run has started yet
    /\ marker = 0
    /\ StaleNeedsMark
    /\ marker' = 1
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, stage, group, acked, ackedDel, writes, resets,
                   crashes, errors, dest, ident, pendingPersist, staleDelta>>

\* persist_identity (runner.rs:95, 252-265), after the run's batch is finished.
PersistIdent ==
    /\ pendingPersist
    /\ batch = <<>>
    /\ ident' = dest
    /\ pendingPersist' = FALSE
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, stage, group, acked, ackedDel, writes, resets,
                   crashes, errors, dest, marker, staleDelta>>

\* Deliverer process dies (between send and ack, between ack and persist, or
\* before send). In-memory batch is lost; durable outbox rows, metadata marker,
\* and graph contents are kept.
Crash ==
    /\ (batch # <<>> \/ pendingPersist)
    /\ crashes < MaxCrashes
    /\ batch' = <<>>
    /\ stage' = "send"
    /\ pendingPersist' = FALSE
    /\ crashes' = crashes + 1
    /\ sent' = 0
    /\ group' = [group EXCEPT !.mode = "idle", !.snapshot = EmptyGroupSnapshot,
                 !.receipt = FALSE]
    /\ UNCHANGED <<db, rs, ob, graph, acked, ackedDel, writes, resets, errors,
                   dest, ident, marker, staleDelta>>

\* Operator changes the destination (endpoint or graph name) and restarts the
\* process. The graph content of the new destination is unknown: unchanged
\* (same store, other name) or empty. Per-destination ack history restarts.
ChangeDest ==
    /\ dest < MaxDests
    /\ dest' = dest + 1
    /\ graph' \in {graph, [k \in Keys |-> Rec(0, FALSE)]}
    /\ acked' = [k \in Keys |-> 0]
    /\ ackedDel' = [k \in Keys |-> 0]
    /\ batch' = <<>>
    /\ sent' = 0
    /\ stage' = "send"
    /\ pendingPersist' = FALSE
    /\ group' = [group EXCEPT !.mode = "idle", !.snapshot = EmptyGroupSnapshot,
                 !.receipt = FALSE]
    /\ UNCHANGED <<db, rs, ob, writes, resets, crashes, errors, ident, marker, staleDelta>>

(* ---------- top level ---------- *)

Commit_Any == \E k \in Keys, del \in BOOLEAN : Commit(k, del)

Next ==
    \/ Commit_Any
    \/ RequestRebuild
    \/ Drain
    \/ SnapshotGroup
    \/ CreateGroup
    \/ FallbackGroup
    \/ GroupError
    \/ DeliverHead
    \/ GraphError
    \/ AckBatch
    \/ Crash
    \/ MarkRebuild
    \/ PersistIdent
    \/ ChangeDest

\* Fairness: the deliverer is weakly fair when it has work. Writers, operator
\* rebuild requests, destination changes and crashes are not fair (they are
\* bounded by budgets, and the operator is not assumed to request a rebuild).
DelivererStep == Drain \/ SnapshotGroup \/ CreateGroup \/ FallbackGroup \/ GroupError
    \/ DeliverHead \/ GraphError \/ AckBatch \/ MarkRebuild \/ PersistIdent
Spec == Init /\ [][Next]_vars /\ WF_vars(DelivererStep)

(* ---------- invariants ---------- *)

TypeOK ==
    /\ db \in [Keys -> [ver : 0..MaxRev, live : BOOLEAN]]
    /\ graph \in [Keys -> [ver : 0..MaxRev, live : BOOLEAN]]
    /\ ob \in [OKeys -> [rev : 0..MaxRev, del : BOOLEAN]]
    /\ rs \in 0..MaxRev
    /\ Len(batch) <= Cardinality(OKeys)
    /\ sent \in 0..Len(batch)
    /\ stage \in {"send", "group-create", "ack"}
    /\ group \in [mode : {"idle", "fallback", "snapshot"},
                   snapshot : GroupSnapshotValues, receipt : BOOLEAN,
                   badAck : BOOLEAN]
    /\ acked \in [Keys -> 0..MaxRev]
    /\ ackedDel \in [Keys -> 0..MaxRev]
    /\ writes \in 0..MaxWrites
    /\ resets \in 0..MaxResets
    /\ crashes \in 0..MaxCrashes
    /\ errors \in 0..MaxErrors
    /\ dest \in 0..MaxDests
    /\ ident \in 0..MaxDests
    /\ marker \in 0..1
    /\ pendingPersist \in BOOLEAN
    /\ staleDelta \in BOOLEAN

\* Rebuild sentinel and key rows never coexist (SQL decision in outbox.rs:11).
NoRowCoexistence ==
    ob[RB].rev # 0 => \A k \in Keys : ob[k].rev = 0

\* Drain returns the sentinel alone, never in a resource batch.
BatchNoRebuildWithKeys ==
    RB \in {batch[i].key : i \in 1..Len(batch)} => Len(batch) = 1

\* A batch containing an isolated-create candidate is acknowledged only after
\* the graph operation returned a receipt for every node.
NoUnsentGroupAck == ~group.badAck

\* A key row mirrors the latest commit to that key.
RowMatchesDB ==
    \A k \in Keys :
        ob[k].rev # 0 => (ob[k].rev = db[k].ver /\ ob[k].del = ~db[k].live)

\* RB row revision is the most recent revision (every commit during a pending
\* rebuild bumps it; outbox.rs:11).
RBIsLatest ==
    ob[RB].rev # 0 => ob[RB].rev = rs

\* The graph is reconciled to the destination that the deliverer last recorded.
\* Until the identity is persisted (after a destination change), the graph
\* history invariants below are not claimed.
Reconciled == ident = dest

\* SAFETY 1: when the destination is reconciled and no outbox row exists, the
\* graph holds the DB state for every key. (Removal happens only on a matching
\* ack; the graph is written from a snapshot taken after drain.)
NoStaleGraphAtRest ==
    (Reconciled /\ (\A j \in OKeys : ob[j].rev = 0)) => (\A k \in Keys : graph[k] = db[k])

\* SAFETY 2: the graph never holds an older revision than one already acked.
GraphNotOlderThanAcked ==
    Reconciled => \A k \in Keys : graph[k].ver >= acked[k]

\* SAFETY 3: a delete that was acked is not undone by an older upsert.
NoResurrection ==
    Reconciled => \A k \in Keys : graph[k].live => graph[k].ver > ackedDel[k]

\* SAFETY 4 (mark_rebuild): the rebuild marker is only ever set for a stale
\* destination, and the identity only advances after a rebuild (PersistIdent).
MarkerImpliesStale == marker = 1 => ident # dest

\* SAFETY 5 (run gating, runner.rs:104-118): no key entry is applied to a graph
\* whose identity is stale. Only an RB rebuild may run against a new destination.
NoStaleDelta == ~staleDelta

(* ---------- liveness ---------- *)

\* Every outbox row is eventually removed (eventual delivery). Not claimed once
\* the destination is changed without an operator rebuild (see RebuildPersisted).
EveryRowEventuallyAcked ==
    \A j \in OKeys : (ob[j].rev # 0) ~> (ob[j].rev = 0)

\* Eventual convergence: the graph converges to the DB and the outbox drains.
Quiet == (\A j \in OKeys : ob[j].rev = 0) /\ batch = <<>>
Converged == \A k \in Keys : graph[k] = db[k]
EventualConvergence == <>[](Quiet /\ Converged)

\* A rebuild that is started is eventually completed and its identity persisted.
\* Expected to FAIL when a crash lands between the RB ack and persist_identity:
\* the RB row is gone, the stored identity is stale, and nothing recreates the
\* RB row (the next run only re-marks; an operator rebuild is needed).
RebuildPersisted ==
    (ob[RB].rev # 0) ~> (ob[RB].rev = 0 /\ ident = dest)

\* A stale destination is eventually flagged (marker) or fixed, without an
\* operator action (WF on the deliverer).
StaleEventuallyFlagged ==
    (ident # dest) ~> (marker = 1 \/ ident = dest)

====
