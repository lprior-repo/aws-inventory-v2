-------------------------- MODULE SweepChildSeed --------------------------
EXTENDS Naturals, FiniteSets
CONSTANT Mode
Parents == {1, 2}
VARIABLES phase, child, first, payload, highWater, duplicateContinued, rolledBack
vars == <<phase, child, first, payload, highWater, duplicateContinued, rolledBack>>

Init ==
  /\ phase = [p \in Parents |-> "Pending"]
  /\ child = 0 /\ first = 0 /\ payload = 0 /\ highWater = 0
  /\ duplicateContinued = FALSE /\ rolledBack = FALSE

Stage(p) ==
  /\ phase[p] = "Pending"
  /\ \A q \in Parents : phase[q] # "Staged"
  /\ phase' = [phase EXCEPT ![p] = "Staged"]
  /\ IF Mode = "early" /\ child = 0
       THEN /\ child' = 1 /\ first' = p /\ payload' = p /\ highWater' = 1
       ELSE UNCHANGED <<child, first, payload, highWater>>
  /\ UNCHANGED <<duplicateContinued, rolledBack>>

RejectStale(p) ==
  /\ phase[p] = "Pending"
  /\ phase' = [phase EXCEPT ![p] = "Stale"]
  /\ UNCHANGED <<child, first, payload, highWater, duplicateContinued, rolledBack>>

Rollback(p) ==
  /\ phase[p] = "Staged"
  /\ phase' = [phase EXCEPT ![p] = "Pending"]
  /\ rolledBack' = TRUE
  /\ UNCHANGED <<child, first, payload, highWater, duplicateContinued>>

Publish(p) ==
  /\ phase[p] = "Staged"
  /\ phase' = [phase EXCEPT ![p] = "Advanced"]
  /\ IF child = 0
       THEN /\ child' = 1 /\ first' = p /\ payload' = p /\ highWater' = 1
       ELSE /\ IF Mode = "overwrite"
                  THEN /\ child' = 1 /\ payload' = p
                  ELSE UNCHANGED <<child, payload>>
            /\ UNCHANGED <<first, highWater>>
  /\ duplicateContinued' = (duplicateContinued \/ child >= 3)
  /\ UNCHANGED rolledBack

ChildProgress ==
  /\ \A p \in Parents : phase[p] # "Staged"
  /\ child \in 1..3
  /\ child' = child + 1
  /\ highWater' = IF child' > highWater THEN child' ELSE highWater
  /\ UNCHANGED <<phase, first, payload, duplicateContinued, rolledBack>>

Next ==
  ChildProgress \/ \E p \in Parents : Stage(p) \/ RejectStale(p) \/ Rollback(p) \/ Publish(p)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in [Parents -> {"Pending", "Staged", "Stale", "Advanced"}]
  /\ child \in 0..4 /\ highWater \in 0..4
  /\ first \in 0..2 /\ payload \in 0..2
  /\ duplicateContinued \in BOOLEAN /\ rolledBack \in BOOLEAN

VisibleWithParent ==
  /\ ((child # 0) <=> (\E p \in Parents : phase[p] = "Advanced"))
  /\ (child # 0 => first \in {p \in Parents : phase[p] = "Advanced"})

FirstCommittedPayload == payload = first
ProgressNeverReset == child = highWater
NoDuplicateAfterContinuation == ~duplicateContinued
NoRollback == ~rolledBack
=============================================================================
