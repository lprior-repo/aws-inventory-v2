---------------------------- MODULE SchemaLanes ----------------------------
\* schema/kinds.rs create_all acquires the shared schema_init lock and
\* one exclusive lane per transaction. Two lanes stand in for four and
\* one chunk per lane models same-chunk contention between two installers.
\* Matching catalog digests imply a common kind order and lane assignment.
\* Serial and old-version installers use the exclusive global lock.
\* This checks lock safety, not fairness or PostgreSQL DDL performance.
EXTENDS Naturals, FiniteSets

CONSTANT Mutant  \* "none", "same-lane", or "global-exclusive"

Installers == {"a", "b"}
Chunks == {0, 1}
Lanes == Chunks
Txns == Installers \X Chunks
Statuses == {"idle", "shared", "lane", "done"}
LaneOf(c) == c % 2

VARIABLES shared, exclusive, laneOwners, phase, committed
vars == <<shared, exclusive, laneOwners, phase, committed>>

Init ==
    /\ shared = {}
    /\ exclusive = FALSE
    /\ laneOwners = [l \in Lanes |-> {}]
    /\ phase = [t \in Txns |-> "idle"]
    /\ committed = {}

AcquireShared(t) ==
    /\ phase[t] = "idle"
    /\ ~exclusive
    /\ shared' = shared \cup {t}
    /\ phase' = [phase EXCEPT ![t] = "shared"]
    /\ UNCHANGED <<exclusive, laneOwners, committed>>

AcquireLane(t) ==
    /\ phase[t] = "shared"
    /\ LET lane == LaneOf(t[2]) IN
       /\ (Mutant = "same-lane" \/ laneOwners[lane] = {})
       /\ laneOwners' = [laneOwners EXCEPT ![lane] = @ \cup {t}]
    /\ phase' = [phase EXCEPT ![t] = "lane"]
    /\ UNCHANGED <<shared, exclusive, committed>>

\* The presence check happens inside the lock. Union with an already
\* committed chunk represents a resumer skipping all present kinds.
Commit(t) ==
    /\ phase[t] = "lane"
    /\ LET lane == LaneOf(t[2]) IN
       /\ laneOwners' = [laneOwners EXCEPT ![lane] = @ \ {t}]
    /\ shared' = shared \ {t}
    /\ committed' = committed \cup {t[2]}
    /\ phase' = [phase EXCEPT ![t] = "done"]
    /\ UNCHANGED exclusive

AcquireExclusive ==
    /\ ~exclusive
    /\ (Mutant = "global-exclusive" \/ shared = {})
    /\ exclusive' = TRUE
    /\ UNCHANGED <<shared, laneOwners, phase, committed>>

ReleaseExclusive ==
    /\ exclusive
    /\ exclusive' = FALSE
    /\ UNCHANGED <<shared, laneOwners, phase, committed>>

Crash(t) ==
    /\ phase[t] \in {"shared", "lane"}
    /\ shared' = shared \ {t}
    /\ laneOwners' = [l \in Lanes |-> laneOwners[l] \ {t}]
    /\ phase' = [phase EXCEPT ![t] = "idle"]
    /\ UNCHANGED <<exclusive, committed>>

Next ==
    \/ \E t \in Txns: AcquireShared(t)
    \/ \E t \in Txns: AcquireLane(t)
    \/ \E t \in Txns: Commit(t)
    \/ AcquireExclusive
    \/ ReleaseExclusive
    \/ \E t \in Txns: Crash(t)

TypeOK ==
    /\ shared \subseteq Txns
    /\ exclusive \in BOOLEAN
    /\ laneOwners \in [Lanes -> SUBSET Txns]
    /\ phase \in [Txns -> Statuses]
    /\ committed \subseteq Chunks

LockOwnership ==
    /\ shared = {t \in Txns : phase[t] \in {"shared", "lane"}}
    /\ \A l \in Lanes : laneOwners[l] = {t \in Txns : phase[t] = "lane" /\ LaneOf(t[2]) = l}
    /\ \A t \in Txns : phase[t] = "done" => t[2] \in committed

LaneExclusion == \A l \in Lanes: Cardinality(laneOwners[l]) <= 1
GlobalExclusion == exclusive => shared = {}

Spec == Init /\ [][Next]_vars

=============================================================================
