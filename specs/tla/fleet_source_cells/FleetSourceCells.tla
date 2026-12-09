---- MODULE FleetSourceCells ----
EXTENDS Naturals, FiniteSets
CONSTANTS Callers, Keys, Capacity, Mutant
VARIABLES cell, held, pc
vars == <<cell, held, pc>>

Init ==
    /\ cell = [k \in Keys |-> "Absent"]
    /\ held = [c \in Callers |-> 0]
    /\ pc = [c \in Callers |-> "Idle"]

Resident == {k \in Keys : cell[k] # "Absent"}
Pinned(k) == \E c \in Callers : held[c] = k
Available == {k \in Resident : Mutant = "EvictPinned" \/ ~Pinned(k)}

Borrow(c, k) ==
    /\ pc[c] = "Idle"
    /\ IF k \in Resident THEN UNCHANGED cell
       ELSE IF Cardinality(Resident) < Capacity
            THEN cell' = [cell EXCEPT ![k] = "Empty"]
            ELSE \E old \in Available :
                /\ \A other \in Available : old <= other
                /\ cell' = [cell EXCEPT ![old] = "Absent", ![k] = "Empty"]
    /\ held' = [held EXCEPT ![c] = k]
    /\ pc' = [pc EXCEPT ![c] = "Borrowed"]

CapacityFailure(c, k) ==
    /\ pc[c] = "Idle" /\ k \notin Resident
    /\ Cardinality(Resident) = Capacity /\ Available = {}
    /\ pc' = [pc EXCEPT ![c] = "CapacityError"]
    /\ UNCHANGED <<cell, held>>

Begin(c) ==
    /\ pc[c] = "Borrowed" /\ held[c] \in Resident
    /\ \/ cell[held[c]] = "Empty"
       \/ (Mutant = "DoubleInit" /\ cell[held[c]] = "Loading")
    /\ cell' = [cell EXCEPT ![held[c]] = "Loading"]
    /\ pc' = [pc EXCEPT ![c] = "Init"]
    /\ UNCHANGED held

Finish(c, succeeds) ==
    /\ pc[c] = "Init" /\ cell[held[c]] = "Loading"
    /\ cell' = [cell EXCEPT ![held[c]] = IF succeeds THEN "Ready" ELSE "Empty"]
    /\ pc' = [pc EXCEPT ![c] = IF succeeds THEN "Cloned" ELSE "Idle"]
    /\ held' = [held EXCEPT ![c] = 0]

Read(c) ==
    /\ pc[c] = "Borrowed" /\ cell[held[c]] = "Ready"
    /\ pc' = [pc EXCEPT ![c] = "Cloned"]
    /\ held' = [held EXCEPT ![c] = 0]
    /\ UNCHANGED cell

Drop(c) ==
    /\ pc[c] \in {"Borrowed", "Cloned", "CapacityError"}
    /\ pc' = [pc EXCEPT ![c] = "Idle"]
    /\ held' = [held EXCEPT ![c] = 0]
    /\ UNCHANGED cell

Next == \E c \in Callers :
    (\E k \in Keys : Borrow(c,k) \/ CapacityFailure(c,k))
    \/ Begin(c) \/ Finish(c,TRUE) \/ Finish(c,FALSE) \/ Read(c) \/ Drop(c)

Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ cell \in [Keys -> {"Absent","Empty","Loading","Ready"}]
    /\ held \in [Callers -> Keys \cup {0}]
    /\ pc \in [Callers -> {"Idle","Borrowed","Init","Cloned","CapacityError"}]
Bounded == Cardinality(Resident) <= Capacity
PinnedResident == \A c \in Callers :
    IF pc[c] \in {"Borrowed","Init"} THEN held[c] \in Resident ELSE held[c] = 0
SingleInit == \A k \in Keys :
    Cardinality({c \in Callers : pc[c] = "Init" /\ held[c] = k}) <= 1
LoadingHasOwner == \A k \in Resident :
    (cell[k] = "Loading") <=> (\E c \in Callers : pc[c] = "Init" /\ held[c] = k)
NoReachableCapacityFailure == \A c \in Callers : pc[c] # "CapacityError"
====
