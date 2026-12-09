---- MODULE SavedWorkspace ----
EXTENDS Naturals, FiniteSets
CONSTANTS Writers, MaxRev, HonorCAS, AtomicRename
VARIABLES disk, loaded, dirty, blocked, stage, lock, rev, conflict, editCount
vars == <<disk, loaded, dirty, blocked, stage, lock, rev, conflict, editCount>>
NoOwner == "none"
Missing == 0
Invalid == MaxRev + 1
Partial == MaxRev + 2
Valid == 1..MaxRev
Statuses == {"unloaded","ready","locked","checked","written","synced"}
ASSUME /\ Cardinality(Writers) = 2
       /\ NoOwner \notin Writers
Init ==
    /\ disk \in {Missing, Invalid, 1}
    /\ loaded = [w \in Writers |-> Missing]
    /\ dirty = {}
    /\ blocked = {}
    /\ stage = [w \in Writers |-> "unloaded"]
    /\ lock = NoOwner
    /\ rev = 1
    /\ conflict = FALSE
    /\ editCount = [w \in Writers |-> 0]

\* Invalid stands for a recognized malformed/over-limit file, unreadable file,
\* or unsupported header. Reading doesn’t take the cooperative write lock.
Load(w) ==
    /\ stage[w] = "unloaded"
    /\ disk # Partial
    /\ loaded' = [loaded EXCEPT ![w] = disk]
    /\ blocked' = IF disk = Invalid THEN blocked \cup {w} ELSE blocked
    /\ stage' = [stage EXCEPT ![w] = "ready"]
    /\ UNCHANGED <<disk, dirty, lock, rev, conflict, editCount>>

\* UI mutates RAM before persistence, even when the saved state is read-only.
Edit(w) ==
    /\ stage[w] = "ready" /\ w \notin dirty /\ editCount[w] < 2
    /\ dirty' = dirty \cup {w}
    /\ editCount' = [editCount EXCEPT ![w] = @ + 1]
    /\ UNCHANGED <<disk, loaded, blocked, stage, lock, rev, conflict>>

Acquire(w) ==
    /\ w \in dirty \ blocked
    /\ stage[w] = "ready" /\ lock = NoOwner
    /\ lock' = w
    /\ stage' = [stage EXCEPT ![w] = "locked"]
    /\ UNCHANGED <<disk, loaded, dirty, blocked, rev, conflict, editCount>>

CheckMatch(w) ==
    /\ stage[w] = "locked"
    /\ ~HonorCAS \/ disk = loaded[w]
    /\ stage' = [stage EXCEPT ![w] = "checked"]
    /\ UNCHANGED <<disk, loaded, dirty, blocked, lock, rev, conflict, editCount>>

RejectCAS(w) ==
    /\ stage[w] = "locked"
    /\ HonorCAS /\ disk # loaded[w]
    /\ blocked' = blocked \cup {w}
    /\ stage' = [stage EXCEPT ![w] = "ready"] /\ lock' = NoOwner
    /\ UNCHANGED <<disk, loaded, dirty, rev, conflict, editCount>>

WriteTemp(w) ==
    /\ stage[w] = "checked"
    /\ stage' = [stage EXCEPT ![w] = "written"]
    /\ disk' = IF AtomicRename THEN disk ELSE Partial
    /\ UNCHANGED <<loaded, dirty, blocked, lock, rev, conflict, editCount>>

SyncTemp(w) ==
    /\ stage[w] = "written"
    /\ stage' = [stage EXCEPT ![w] = "synced"]
    /\ UNCHANGED <<disk, loaded, dirty, blocked, lock, rev, conflict, editCount>>

\* Group rename, local revision update and lock drop. Disk readers may see
\* new contents before writer returns; their next write still takes the lock.
Publish(w) ==
    /\ stage[w] = "synced" /\ rev < MaxRev
    /\ rev' = rev + 1 /\ disk' = rev'
    /\ loaded' = [loaded EXCEPT ![w] = disk']
    /\ conflict' = (conflict \/ (AtomicRename /\ disk # loaded[w]))
    /\ dirty' = dirty \ {w}
    /\ stage' = [stage EXCEPT ![w] = "ready"] /\ lock' = NoOwner
    /\ UNCHANGED <<blocked, editCount>>

\* Pre-rename failure returns to editing and drops the lock; permit retry.
FailBeforeRename(w) ==
    /\ stage[w] \in {"locked","checked","written","synced"}
    /\ stage' = [stage EXCEPT ![w] = "ready"] /\ lock' = NoOwner
    /\ UNCHANGED <<disk, loaded, dirty, blocked, rev, conflict, editCount>>

Next == \E w \in Writers : Load(w) \/ Edit(w) \/ Acquire(w) \/ CheckMatch(w)
           \/ RejectCAS(w) \/ WriteTemp(w) \/ SyncTemp(w) \/ Publish(w) \/ FailBeforeRename(w)
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ disk \in Valid \cup {Missing,Invalid,Partial}
    /\ loaded \in [Writers -> Valid \cup {Missing,Invalid}]
    /\ dirty \subseteq Writers /\ blocked \subseteq Writers
    /\ stage \in [Writers -> Statuses] /\ lock \in Writers \cup {NoOwner}
    /\ rev \in Valid /\ conflict \in BOOLEAN /\ editCount \in [Writers -> 0..2]
NoTornTarget == disk # Partial
NoLostCAS == ~conflict
BlockedHasNoWriteLock == lock \notin blocked
LockOwnedExactly ==
    {w \in Writers : stage[w] \in {"locked","checked","written","synced"}}
        = (IF lock = NoOwner THEN {} ELSE {lock})
=============================================================================
