---- MODULE ProjectionOutbox ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    Keys,
    MaxWrites,
    MaxResets,
    AtomicRebuildAck,
    BrokenGroupReceipt,
    MaxCrashes,
    MaxErrors,
    MaxDests

ASSUME AtomicRebuildAck \in BOOLEAN /\ BrokenGroupReceipt \in BOOLEAN /\ Keys # {} /\ MaxWrites \in Nat /\ MaxResets \in Nat /\ MaxCrashes \in Nat /\ MaxErrors \in Nat
       /\ MaxDests \in Nat

RB == "RB"
OKeys == Keys \cup {RB}
MaxRev == MaxWrites + MaxResets

VARIABLES
    db,
    rs,
    ob,
    graph,
    batch,
    sent,
    stage,
    group,
    acked,
    ackedDel,
    writes, resets, crashes, errors,
    dest,
    ident,
    marker,
    pendingPersist,
    staleDelta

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

StaleNeedsMark == ident # dest /\ ob[RB].rev = 0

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

Drain ==
    /\ batch = <<>>
    /\ \E j \in OKeys : ob[j].rev # 0
    /\ ~StaleNeedsMark
    /\ ~pendingPersist
    /\ batch' = DrainedBatch
    /\ sent' = 0
    /\ stage' = "send"
    /\ group' = [group EXCEPT !.mode = "idle", !.snapshot = EmptyGroupSnapshot,
                 !.receipt = FALSE]
    /\ UNCHANGED <<db, rs, ob, graph, acked, ackedDel, writes, resets, crashes, errors,
                   dest, ident, marker, pendingPersist, staleDelta>>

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

FallbackGroup ==
    /\ stage = "group-create"
    /\ group.mode = "snapshot"
    /\ \E k \in Keys : graph[k].live
    /\ group' = [group EXCEPT !.mode = "fallback", !.receipt = FALSE]
    /\ stage' = "send"
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, acked, ackedDel,
                   writes, resets, crashes, errors, dest, ident, marker,
                   pendingPersist, staleDelta>>

GroupError ==
    /\ stage = "group-create"
    /\ group.mode = "snapshot"
    /\ errors < MaxErrors
    /\ stage' = "ack"
    /\ errors' = errors + 1
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, group, acked, ackedDel,
                   writes, resets, crashes, dest, ident, marker,
                   pendingPersist, staleDelta>>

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

MarkRebuild ==
    /\ batch = <<>>
    /\ ~pendingPersist
    /\ marker = 0
    /\ StaleNeedsMark
    /\ marker' = 1
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, stage, group, acked, ackedDel, writes, resets,
                   crashes, errors, dest, ident, pendingPersist, staleDelta>>

PersistIdent ==
    /\ pendingPersist
    /\ batch = <<>>
    /\ ident' = dest
    /\ pendingPersist' = FALSE
    /\ UNCHANGED <<db, rs, ob, graph, batch, sent, stage, group, acked, ackedDel, writes, resets,
                   crashes, errors, dest, marker, staleDelta>>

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

DelivererStep == Drain \/ SnapshotGroup \/ CreateGroup \/ FallbackGroup \/ GroupError
    \/ DeliverHead \/ GraphError \/ AckBatch \/ MarkRebuild \/ PersistIdent
Spec == Init /\ [][Next]_vars /\ WF_vars(DelivererStep)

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

NoRowCoexistence ==
    ob[RB].rev # 0 => \A k \in Keys : ob[k].rev = 0

BatchNoRebuildWithKeys ==
    RB \in {batch[i].key : i \in 1..Len(batch)} => Len(batch) = 1

NoUnsentGroupAck == ~group.badAck

RowMatchesDB ==
    \A k \in Keys :
        ob[k].rev # 0 => (ob[k].rev = db[k].ver /\ ob[k].del = ~db[k].live)

RBIsLatest ==
    ob[RB].rev # 0 => ob[RB].rev = rs

Reconciled == ident = dest

NoStaleGraphAtRest ==
    (Reconciled /\ (\A j \in OKeys : ob[j].rev = 0)) => (\A k \in Keys : graph[k] = db[k])

GraphNotOlderThanAcked ==
    Reconciled => \A k \in Keys : graph[k].ver >= acked[k]

NoResurrection ==
    Reconciled => \A k \in Keys : graph[k].live => graph[k].ver > ackedDel[k]

MarkerImpliesStale == marker = 1 => ident # dest

NoStaleDelta == ~staleDelta

EveryRowEventuallyAcked ==
    \A j \in OKeys : (ob[j].rev # 0) ~> (ob[j].rev = 0)

Quiet == (\A j \in OKeys : ob[j].rev = 0) /\ batch = <<>>
Converged == \A k \in Keys : graph[k] = db[k]
EventualConvergence == <>[](Quiet /\ Converged)

RebuildPersisted ==
    (ob[RB].rev # 0) ~> (ob[RB].rev = 0 /\ ident = dest)

StaleEventuallyFlagged ==
    (ident # dest) ~> (marker = 1 \/ ident = dest)

====
