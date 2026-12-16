---- MODULE AssessmentAis05 ----
EXTENDS Naturals, FiniteSets
CONSTANTS Targets, MaxEvidence
VARIABLES phase, allowed, observed, matches, broken, evidence, outcome, edge
vars == <<phase, allowed, observed, matches, broken, evidence, outcome, edge>>
Init ==
  /\ phase = "init"
  /\ allowed = {}
  /\ observed = {}
  /\ matches = {}
  /\ broken = FALSE
  /\ evidence = 1
  /\ outcome = "none"
  /\ edge = "none"
PickMatches ==
  /\ phase = "init"
  /\ phase' = "scan"
  /\ (\E m \in SUBSET Targets : allowed' = m)
  /\ UNCHANGED <<observed, matches, broken, evidence, outcome, edge>>
Observe(t) ==
  /\ phase = "scan"
  /\ t \in Targets \ observed
  /\ observed' = observed \cup {t}
  /\ matches' = IF t \in allowed THEN matches \cup {t} ELSE matches
  /\ UNCHANGED <<phase, allowed, broken, evidence, outcome, edge>>
ObserveBroken ==
  /\ phase = "scan"
  /\ ~broken
  /\ broken' = TRUE
  /\ UNCHANGED <<phase, allowed, observed, matches, evidence, outcome, edge>>
AddEvidence ==
  /\ phase = "scan"
  /\ evidence < MaxEvidence
  /\ evidence' = evidence + 1
  /\ UNCHANGED <<phase, allowed, observed, matches, broken, outcome, edge>>
Close ==
  /\ phase = "scan"
  /\ observed = Targets
  /\ phase' = "decide"
  /\ UNCHANGED <<allowed, observed, matches, broken, evidence, outcome, edge>>
EmitResolved ==
  /\ phase = "decide"
  /\ ~broken
  /\ Cardinality(matches) = 1
  /\ outcome' = "resolved"
  /\ edge' = CHOOSE t \in matches : TRUE
  /\ phase' = "done"
  /\ UNCHANGED <<allowed, observed, matches, broken, evidence>>
EmitAmbiguous ==
  /\ phase = "decide"
  /\ ~broken
  /\ Cardinality(matches) = 2
  /\ outcome' = "ambiguous"
  /\ edge' = "none"
  /\ phase' = "done"
  /\ UNCHANGED <<allowed, observed, matches, broken, evidence>>
EmitUnresolved ==
  /\ phase = "decide"
  /\ broken \/ Cardinality(matches) = 0
  /\ outcome' = "unresolved"
  /\ edge' = "none"
  /\ phase' = "done"
  /\ UNCHANGED <<allowed, observed, matches, broken, evidence>>
Terminal ==
  /\ phase = "done"
  /\ UNCHANGED vars
Next ==
  \/ PickMatches
  \/ (\E t \in Targets : Observe(t))
  \/ ObserveBroken
  \/ AddEvidence
  \/ Close
  \/ EmitResolved
  \/ EmitAmbiguous
  \/ EmitUnresolved
  \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"init", "scan", "decide", "done"}
  /\ allowed \subseteq Targets
  /\ observed \subseteq Targets
  /\ matches \subseteq Targets
  /\ broken \in BOOLEAN
  /\ evidence \in 1..MaxEvidence
  /\ outcome \in {"none", "resolved", "ambiguous", "unresolved"}
  /\ edge \in {"none"} \cup Targets
MatchesObserved == matches \subseteq observed
MatchesAllowed == matches \subseteq allowed
ResolvedUniqueValid == edge # "none" => Cardinality(matches) = 1 /\ edge \in matches
AmbiguousPreservesAlternatives == outcome = "ambiguous" => Cardinality(matches) = 2 /\ edge = "none"
BrokenEndpointCannotResolve == broken => outcome # "resolved" /\ edge = "none"
OutcomeAfterCompleteScan == outcome # "none" => observed = Targets /\ phase = "done"
EvidenceRetained == evidence >= 1 /\ evidence <= MaxEvidence
NoEdgeForUnresolved == outcome = "unresolved" => edge = "none"
ReachedHappy ==
  /\ phase = "done"
  /\ outcome = "resolved"
  /\ edge # "none"
  /\ evidence = MaxEvidence
  /\ ~broken
  /\ observed = Targets
ReachedFailure ==
  /\ phase = "done"
  /\ outcome = "unresolved"
  /\ broken
  /\ edge = "none"
ReachedEdge ==
  /\ phase = "done"
  /\ outcome = "ambiguous"
  /\ edge = "none"
  /\ Cardinality(matches) = 2
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
