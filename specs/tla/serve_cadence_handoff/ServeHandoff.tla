---- MODULE ServeHandoff ----
EXTENDS TLC
VARIABLES phase, active, planned, resumed, outcome
vars == <<phase, active, planned, resumed, outcome>>
No == "none"
Ids == {"old", "other"}
Init ==
  /\ phase = "plan" /\ active \in {No, "old"}
  /\ planned = No /\ resumed = No /\ outcome = No
Plan ==
  /\ phase = "plan"
  /\ planned' = active /\ phase' = "start"
  /\ UNCHANGED <<active, resumed, outcome>>
PeerFinish ==
  /\ phase = "start" /\ active = "old"
  /\ active' = No /\ UNCHANGED <<phase, planned, resumed, outcome>>
PeerStart ==
  /\ phase = "start" /\ active = No
  /\ active' = "other" /\ UNCHANGED <<phase, planned, resumed, outcome>>
ResumeRequired ==
  /\ phase = "start" /\ planned # No
  /\ phase' = "done" /\ resumed' = active
  /\ outcome' = IF active = No THEN "gone" ELSE "resumed"
  /\ UNCHANGED <<active, planned>>
StartFresh ==
  /\ phase = "start" /\ planned = No
  /\ phase' = "done"
  /\ outcome' = IF active = No THEN "fresh" ELSE "seed_conflict"
  /\ UNCHANGED <<active, planned, resumed>>
Next == Plan \/ PeerFinish \/ PeerStart \/ ResumeRequired \/ StartFresh
Spec == Init /\ [][Next]_vars
Terminal == phase = "done"
OutcomeConsistent ==
  /\ (outcome = "resumed" => planned \in Ids /\ resumed = active /\ resumed \in Ids)
  /\ (outcome = "gone" => planned \in Ids /\ resumed = No /\ active = No)
  /\ (outcome = "fresh" => planned = No /\ active = No)
  /\ (outcome = "seed_conflict" => planned = No /\ active \in Ids)
NoObservedIdChange == outcome # "resumed" \/ resumed = planned
NoMissingOnRequired == outcome # "gone"
NoFreshSeedConflict == outcome # "seed_conflict"
====
