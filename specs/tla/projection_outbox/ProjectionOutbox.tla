---- MODULE ProjectionOutbox ----
(*
Model of Projection outbox delivery from the Postgres inventory store to the
graph store. Two resources (Keys), one full-rebuild sentinel row (RB).

Abstractions:
  - "ver" of a resource record is the outbox revision of the commit that last
    wrote it. The Rust resources table has no revision column; this makes the
    "graph never older than acked" property expressible.
  - A writer commit is one atomic transaction (resource write + outbox write
    under the revision advisory lock). Intra-transaction interleaving is not
    modelled.
  - A graph delivery is one atomic step. The real deliver_resource performs
    several graph calls (upsert, clear_tags, tags, edges); a crash between them
    is approximated by Crash after the graph write.
  - Single deliverer (advisory lock 14,3). Crash drops the in-memory batch and
    the deliverer restarts with a fresh drain. Graph fencing (generation) is
    not modelled: no stale in-flight graph writes exist.

Source references (crates/engine/src/inventory/...):
  Commit INSERT rules ........ postgres/outbox.rs:11, 45-66 (Pending::flush)
  Pending::enqueue ........... postgres/outbox.rs:22-43
  reset_outbox ............... postgres/outbox.rs:135-142
  drain (ORDER BY) ........... postgres/outbox.rs:69-79 (ORDER at :76)
  ack (DELETE by rev) ........ postgres/outbox.rs:98-118 (DELETE at :106)
  request_rebuild ............ postgres/outbox.rs:120-126
  REPEATABLE READ snapshot ... postgres/projection_read.rs:17-26
  delivery lock/generation ... postgres/projection_delivery.rs:309-327
  run_owned_projection ....... projection/runner.rs:76-98
  deliver_batch .............. projection/runner.rs:120-142
  deliver_entries ............ projection/runner.rs:144-170
  deliver_entry (delete w/o DB read) projection/runner.rs:172-190 (:181-182)
  deliver_resource (snapshot) projection/runner.rs:192-213 (:198-207)
  rebuild_graph .............. projection/runner/rebuild.rs:80-104 (clear :86, snapshot :87, ack :100-102)
  schema table ............... postgres/schema/shared.rs:30
*)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    Keys,        \* resource keys (model values), 2 in the cfg
    MaxWrites,   \* budget: writer commits
    MaxResets,   \* budget: request_rebuild calls
    MaxCrashes   \* budget: deliverer crashes

ASSUME Keys # {} /\ MaxWrites \in Nat /\ MaxResets \in Nat /\ MaxCrashes \in Nat

RB == "RB"                      \* full_rebuild sentinel row (resource_key = 0x00 in Rust)
OKeys == Keys \cup {RB}
MaxRev == MaxWrites + MaxResets \* every commit and every reset consumes one revision

VARIABLES
    db,        \* [Keys -> [ver, live]]           resources table
    rs,        \* last issued revision (projection_revision_seq)
    ob,        \* [OKeys -> [rev, del]]           projection_outbox; rev = 0 means no row
    graph,     \* [Keys -> [ver, live]]           graph store state
    batch,     \* Seq of entries drained but not yet acked
    stage,     \* "send" (head not yet applied to graph) | "ack" (applied, not acked)
    acked,     \* [Keys -> Nat] highest revision acked (removed) per key
    ackedDel,  \* [Keys -> Nat] highest delete revision acked per key
    writes, resets, crashes

vars == <<db, rs, ob, graph, batch, stage, acked, ackedDel, writes, resets, crashes>>
graphVars == <<graph>>

Rec(v, l) == [ver |-> v, live |-> l]

(* ---------- helpers ---------- *)

\* Outbox rows as a sequence, full_rebuild first, then revision ascending
\* (runner/outbox.rs drain: ORDER BY full_rebuild DESC, revision, resource_key).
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

(* ---------- initial state ---------- *)

Init ==
    /\ db = [k \in Keys |-> Rec(0, FALSE)]
    /\ rs = 0
    /\ ob = [j \in OKeys |-> [rev |-> 0, del |-> FALSE]]
    /\ graph = [k \in Keys |-> Rec(0, FALSE)]
    /\ batch = <<>>
    /\ stage = "send"
    /\ acked = [k \in Keys |-> 0]
    /\ ackedDel = [k \in Keys |-> 0]
    /\ writes = 0
    /\ resets = 0
    /\ crashes = 0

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
    /\ UNCHANGED <<graph, batch, stage, acked, ackedDel, resets, crashes>>

\* request_rebuild: reset_outbox (outbox.rs:120-126, 135-142).
\* Deletes every row, inserts the RB row with a fresh revision.
RequestRebuild ==
    /\ resets < MaxResets
    /\ rs < MaxRev
    /\ LET rev == rs + 1 IN
        /\ ob' = [j \in OKeys |->
                    IF j = RB THEN [rev |-> rev, del |-> FALSE]
                    ELSE [rev |-> 0, del |-> FALSE]]
        /\ rs' = rev
    /\ resets' = resets + 1
    /\ UNCHANGED <<db, graph, batch, stage, acked, ackedDel, writes, crashes>>

(* ---------- deliverer side ---------- *)

\* drain_projection (outbox.rs:69-79), taken when the deliverer has no batch.
\* Read-committed autocommit read: no lock, sees only committed rows.
Drain ==
    /\ batch = <<>>
    /\ \E j \in OKeys : ob[j].rev # 0
    /\ batch' = DrainedBatch
    /\ stage' = "send"
    /\ UNCHANGED <<db, rs, ob, graph, acked, ackedDel, writes, resets, crashes>>

\* Apply the head entry to the graph.
\*  - RB: rebuild_graph (rebuild.rs:80-104). clear (:86) then a REPEATABLE READ
\*    snapshot taken now (:87) copied to the graph. Modelled as one atomic step.
\*  - deleted entry: deliver_entry (runner.rs:181-182) deletes the node WITHOUT
\*    reading the DB.
\*  - upsert entry: deliver_resource (runner.rs:198-207) reads the snapshot;
\*    absent resource -> delete_node (:199-203), present -> upsert.
DeliverHead ==
    /\ batch # <<>>
    /\ stage = "send"
    /\ LET e == Head(batch) IN
        graph' =
            IF e.key = RB
            THEN [k \in Keys |-> db[k]]
            ELSE IF e.del
                 THEN [graph EXCEPT ![e.key] = Rec(e.rev, FALSE)]
                 ELSE [graph EXCEPT ![e.key] = db[e.key]]
    /\ stage' = "ack"
    /\ UNCHANGED <<db, rs, ob, batch, acked, ackedDel, writes, resets, crashes>>

\* ack_projection (outbox.rs:98-118). DELETE ... WHERE resource_key=$1 AND
\* revision=$2 (:106): a row rewritten by a newer commit is not removed.
\* RB ack: the metadata marker write (:112-115) is not modelled.
AckHead ==
    /\ batch # <<>>
    /\ stage = "ack"
    /\ LET e == Head(batch) IN
        /\ IF ob[e.key].rev = e.rev
           THEN /\ ob' = [ob EXCEPT ![e.key] = [rev |-> 0, del |-> FALSE]]
                /\ acked' = IF e.key = RB THEN acked
                            ELSE [acked EXCEPT ![e.key] = e.rev]
                /\ ackedDel' = IF e.key = RB THEN ackedDel
                               ELSE IF e.del
                                    THEN [ackedDel EXCEPT ![e.key] = e.rev]
                                    ELSE ackedDel
           ELSE /\ ob' = ob
                /\ acked' = acked
                /\ ackedDel' = ackedDel
    /\ batch' = Tail(batch)
    /\ stage' = "send"
    /\ UNCHANGED <<db, rs, graph, writes, resets, crashes>>

\* Deliverer process dies (between send and ack, or before send).
\* In-memory batch is lost; durable outbox rows and graph contents are kept.
Crash ==
    /\ batch # <<>>
    /\ crashes < MaxCrashes
    /\ batch' = <<>>
    /\ stage' = "send"
    /\ crashes' = crashes + 1
    /\ UNCHANGED <<db, rs, ob, graph, acked, ackedDel, writes, resets>>

(* ---------- top level ---------- *)

Commit_Any == \E k \in Keys, del \in BOOLEAN : Commit(k, del)

Next ==
    \/ Commit_Any
    \/ RequestRebuild
    \/ Drain
    \/ DeliverHead
    \/ AckHead
    \/ Crash

\* Fairness: the deliverer is weakly fair when it has work. Writers, operator
\* rebuild requests and crashes are not fair (they are bounded by budgets).
DelivererStep == Drain \/ DeliverHead \/ AckHead
Spec == Init /\ [][Next]_vars /\ WF_vars(DelivererStep)

(* ---------- invariants ---------- *)

TypeOK ==
    /\ db \in [Keys -> [ver : 0..MaxRev, live : BOOLEAN]]
    /\ graph \in [Keys -> [ver : 0..MaxRev, live : BOOLEAN]]
    /\ ob \in [OKeys -> [rev : 0..MaxRev, del : BOOLEAN]]
    /\ rs \in 0..MaxRev
    /\ Len(batch) <= Cardinality(OKeys)
    /\ stage \in {"send", "ack"}
    /\ acked \in [Keys -> 0..MaxRev]
    /\ ackedDel \in [Keys -> 0..MaxRev]
    /\ writes \in 0..MaxWrites
    /\ resets \in 0..MaxResets
    /\ crashes \in 0..MaxCrashes

\* Rebuild sentinel and key rows never coexist (SQL decision in outbox.rs:11).
NoRowCoexistence ==
    ob[RB].rev # 0 => \A k \in Keys : ob[k].rev = 0

\* A key row mirrors the latest commit to that key.
RowMatchesDB ==
    \A k \in Keys :
        ob[k].rev # 0 => (ob[k].rev = db[k].ver /\ ob[k].del = ~db[k].live)

\* RB row revision is the most recent revision (every commit during a pending
\* rebuild bumps it; outbox.rs:11).
RBIsLatest ==
    ob[RB].rev # 0 => ob[RB].rev = rs

\* SAFETY 1: a row is removed only after its revision was delivered, and then
\* the graph holds the DB state for every key with no pending row. (Removal
\* happens only on a matching ack; the graph is written from a snapshot taken
\* after drain, so it reflects at least the drained revision.)
NoStaleGraphAtRest ==
    (\A j \in OKeys : ob[j].rev = 0) => (\A k \in Keys : graph[k] = db[k])

\* SAFETY 2: the graph never holds an older revision than one already acked.
GraphNotOlderThanAcked ==
    \A k \in Keys : graph[k].ver >= acked[k]

\* SAFETY 3: a delete that was acked is not undone by an older upsert.
NoResurrection ==
    \A k \in Keys : graph[k].live => graph[k].ver > ackedDel[k]

(* ---------- liveness ---------- *)

\* Every outbox row is eventually removed (eventual delivery).
EveryRowEventuallyAcked ==
    \A j \in OKeys : (ob[j].rev # 0) ~> (ob[j].rev = 0)

\* Eventual consistency: the graph converges to the DB and the outbox drains.
Quiet == (\A j \in OKeys : ob[j].rev = 0) /\ batch = <<>>
Converged == \A k \in Keys : graph[k] = db[k]
EventualConvergence == <>[](Quiet /\ Converged)

====
