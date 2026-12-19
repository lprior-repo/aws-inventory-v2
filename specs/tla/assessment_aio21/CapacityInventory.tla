---- MODULE CapacityInventory ----
EXTENDS Naturals, FiniteSets

Ids == {"cr-a", "cr-b"}
CONSTANTS Members, InitialProjected, ScopeInitiallyComplete, RelationshipInitiallyResolved
VARIABLES phase, projected, scopeComplete, relationshipResolved, outcome, total, unresolved
vars == <<phase, projected, scopeComplete, relationshipResolved, outcome, total, unresolved>>

Init ==
  /\ phase = "ready"
  /\ projected = InitialProjected
  /\ scopeComplete = ScopeInitiallyComplete
  /\ relationshipResolved = RelationshipInitiallyResolved
  /\ outcome = "Unknown"
  /\ total = 0
  /\ unresolved = {}

Evaluate ==
  /\ phase = "ready"
  /\ outcome' = IF scopeComplete /\ projected = Members /\ relationshipResolved
       THEN "Complete" ELSE "Partial"
  /\ total' = Cardinality(projected)
  /\ unresolved' = (Members \ projected) \cup (projected \ Members)
       \cup (IF relationshipResolved THEN {} ELSE projected)
  /\ phase' = "evaluated"
  /\ UNCHANGED <<projected, scopeComplete, relationshipResolved>>

Recover ==
  /\ phase = "evaluated"
  /\ outcome = "Partial"
  /\ projected' = Members
  /\ scopeComplete' = TRUE
  /\ relationshipResolved' = TRUE
  /\ outcome' = IF scopeComplete' /\ projected' = Members /\ relationshipResolved'
       THEN "Complete" ELSE "Partial"
  /\ total' = Cardinality(projected')
  /\ unresolved' = (Members \ projected') \cup (projected' \ Members)
       \cup (IF relationshipResolved' THEN {} ELSE projected')
  /\ phase' = "evaluated"

Next == Evaluate \/ Recover \/ (phase = "evaluated" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
SpecRecovery == Spec /\ WF_vars(Evaluate) /\ WF_vars(Recover)
SpecComplete == Spec /\ WF_vars(Evaluate)
EventuallyComplete == <> (outcome = "Complete" /\ projected = Members
  /\ total = Cardinality(Members) /\ unresolved = {})

TypeOK ==
  /\ phase \in {"ready", "evaluated"}
  /\ projected \subseteq Ids
  /\ Members \subseteq Ids
  /\ scopeComplete \in BOOLEAN
  /\ relationshipResolved \in BOOLEAN
  /\ outcome \in {"Unknown", "Complete", "Partial"}
  /\ total \in 0..2
  /\ unresolved \subseteq Ids

NoFalseComplete ==
  outcome = "Complete" =>
    scopeComplete /\ projected = Members /\ relationshipResolved
      /\ total = Cardinality(projected) /\ unresolved = {}

MismatchesRemainUnknown ==
  outcome = "Partial" =>
    (projected # Members \/ ~scopeComplete \/ ~relationshipResolved)
      /\ total = Cardinality(projected)
      /\ unresolved = (Members \ projected) \cup (projected \ Members)
        \cup (IF relationshipResolved THEN {} ELSE projected)

ReachedHappy == outcome = "Complete" /\ Cardinality(Members) = 2
ReachedFailure == outcome = "Partial" /\ ~relationshipResolved
  /\ "cr-a" \in unresolved /\ outcome # "Complete"
ReachedEdge == outcome = "Partial" /\ Members = {} /\ projected = {"cr-a"}
  /\ ~scopeComplete /\ total = 1 /\ unresolved = {"cr-a"}
ReachedRecovery == phase = "evaluated" /\ outcome = "Complete"
  /\ projected = Members /\ total = Cardinality(Members) /\ unresolved = {}
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
