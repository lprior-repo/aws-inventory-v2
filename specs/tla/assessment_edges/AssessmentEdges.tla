---- MODULE AssessmentEdges ----
EXTENDS FiniteSets, Sequences, Naturals
CONSTANTS Tgt
VARIABLES phase, matches, observed, scopeFail, edge, absence, log
vars == <<phase, matches, observed, scopeFail, edge, absence, log>>
Outcomes == {"edge", "ambiguous", "absent", "unresolved"}
Init ==
  /\ phase = "resolve"
  /\ matches = {}
  /\ observed = {}
  /\ scopeFail = FALSE
  /\ absence = FALSE
  /\ edge = "none"
  /\ log = <<>>
Pick ==
  /\ phase = "resolve"
  /\ phase' = "observe"
  /\ (\E m \in SUBSET(Tgt) : matches' = m)
  /\ UNCHANGED <<observed, scopeFail, edge, absence, log>>
SeeTarget(t) ==
  /\ phase = "observe"
  /\ t \in Tgt \ observed
  /\ observed' = observed \cup {t}
  /\ UNCHANGED <<phase, matches, scopeFail, edge, absence, log>>
ScopeFailAct ==
  /\ phase = "observe"
  /\ ~scopeFail
  /\ scopeFail' = TRUE
  /\ UNCHANGED <<phase, matches, observed, edge, absence, log>>
CloseScope ==
  /\ phase = "observe"
  /\ phase' = "decide"
  /\ UNCHANGED <<matches, observed, scopeFail, edge, absence, log>>
EmitUnique ==
  /\ phase = "decide"
  /\ Cardinality(matches) = 1
  /\ observed = Tgt
  /\ ~scopeFail
  /\ edge' = CHOOSE t \in matches : TRUE
  /\ log' = Append(log, "edge")
  /\ phase' = "done"
  /\ UNCHANGED <<matches, observed, scopeFail, absence>>
EmitAmbiguous ==
  /\ phase = "decide"
  /\ Cardinality(matches) = 2
  /\ observed = Tgt
  /\ ~scopeFail
  /\ log' = Append(log, "ambiguous")
  /\ phase' = "done"
  /\ UNCHANGED <<matches, observed, scopeFail, edge, absence>>
ClaimAbsent ==
  /\ phase = "decide"
  /\ matches = {}
  /\ observed = Tgt
  /\ ~scopeFail
  /\ absence' = TRUE
  /\ log' = Append(log, "absent")
  /\ phase' = "done"
  /\ UNCHANGED <<matches, observed, scopeFail, edge>>
NoClaim ==
  /\ phase = "decide"
  /\ (observed # Tgt \/ scopeFail)
  /\ log' = Append(log, "unresolved")
  /\ phase' = "done"
  /\ UNCHANGED <<matches, observed, scopeFail, edge, absence>>
Next ==
  \/ Pick
  \/ (\E t \in Tgt : SeeTarget(t))
  \/ ScopeFailAct
  \/ CloseScope
  \/ EmitUnique
  \/ EmitAmbiguous
  \/ ClaimAbsent
  \/ NoClaim
  \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"resolve", "observe", "decide", "done"}
  /\ matches \subseteq Tgt
  /\ observed \subseteq Tgt
  /\ scopeFail \in BOOLEAN
  /\ absence \in BOOLEAN
  /\ edge \in {"none"} \cup Tgt
  /\ log \in Seq(Outcomes)
  /\ Len(log) <= 1
EdgeNeedsUniqueObserved ==
  edge # "none" => matches = {edge} /\ edge \in observed
AmbiguousNoDefinitiveEdge ==
  Cardinality(matches) = 2 => edge = "none"
AbsenceNeedsExhaustiveComparable ==
  absence => matches = {} /\ observed = Tgt /\ ~scopeFail
NoEdgeAndAbsent == ~(edge # "none" /\ absence)
OneDecision ==
  /\ (phase = "done" <=> Len(log) = 1)
  /\ phase = "done" =>
       IF scopeFail \/ observed # Tgt THEN log = <<"unresolved">>
       ELSE CASE Cardinality(matches) = 2 -> log = <<"ambiguous">>
              [] Cardinality(matches) = 1 -> edge \in matches
              [] OTHER -> absence
EdgeLogConsistency == edge # "none" => Len(log) = 1 /\ log[1] = "edge"
AbsentLogConsistency == absence => Len(log) = 1 /\ log[1] = "absent"
DefinitiveEdgeNeedsCompleteScope == edge # "none" => observed = Tgt /\ ~scopeFail
ReachedHappy == edge # "none"
ReachedFailure == log = <<"ambiguous">> /\ edge = "none"
ReachedEdge == scopeFail /\ observed = Tgt /\ log = <<"unresolved">> /\ ~absence

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

====