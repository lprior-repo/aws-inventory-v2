------------------------ MODULE ScopeMemberRetirement ------------------------
EXTENDS Naturals, FiniteSets
CONSTANT IgnoreAlternative, IgnoreChildObservation, CountPartial
Members == {1, 2}
Inputs == {"Seen", "CompleteAbsent", "PartialAbsent"}
VARIABLES streak, childMiss, newInput, childSeen, phase, removed, forceChild
vars == <<streak, childMiss, newInput, childSeen, phase, removed, forceChild>>
Init ==
  /\ streak = [i \in Members |-> 0]
  /\ childMiss = 0
  /\ newInput = [i \in Members |-> "Seen"]
  /\ childSeen = FALSE /\ phase = "observe"
  /\ removed = {} /\ forceChild = FALSE

NextSweep ==
  /\ phase = "observe"
  /\ newInput' \in [Members -> Inputs]
  /\ childSeen' \in BOOLEAN
  /\ phase' = "settle" /\ removed' = {} /\ forceChild' = FALSE
  /\ UNCHANGED <<streak, childMiss>>

Miss(i) ==
  IF newInput[i] = "Seen" THEN 0
  ELSE IF streak[i] < 2 /\ (newInput[i] = "CompleteAbsent" \/ CountPartial)
       THEN streak[i] + 1 ELSE streak[i]

Settle ==
  /\ phase = "settle"
  /\ streak' = [i \in Members |-> Miss(i)]
  /\ removed' = {i \in Members : streak[i] < 2 /\ streak'[i] = 2}
  /\ forceChild' = (childMiss < 2 /\ removed' # {} /\ (IgnoreAlternative \/ \A i \in Members : streak'[i] = 2)
                     /\ (IgnoreChildObservation \/ ~childSeen))
  /\ childMiss' = IF forceChild' THEN 2 ELSE IF childSeen THEN 0 ELSE childMiss
  /\ phase' = "observe"
  /\ UNCHANGED <<newInput, childSeen>>

Next == NextSweep \/ Settle
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ streak \in [Members -> 0..2] /\ childMiss \in 0..2
  /\ newInput \in [Members -> Inputs] /\ childSeen \in BOOLEAN
  /\ phase \in {"observe", "settle"} /\ removed \subseteq Members
  /\ forceChild \in BOOLEAN
NoForceWithAlternative == forceChild => \A i \in Members : streak[i] = 2
NoForceWhenObserved == childSeen => ~forceChild
CompleteMissOnly ==
  [][phase = "settle" /\ phase' = "observe" =>
      \A i \in Members : (streak'[i] > streak[i]) => newInput[i] = "CompleteAbsent"]_vars
SeenResetsStreak ==
  [][phase = "settle" /\ phase' = "observe" =>
      \A i \in Members : newInput[i] = "Seen" => streak'[i] = 0]_vars
NeverForce == ~forceChild
=============================================================================
