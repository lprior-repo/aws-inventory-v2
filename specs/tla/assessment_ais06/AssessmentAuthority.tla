---- MODULE AssessmentAuthority ----
EXTENDS Naturals, FiniteSets

VARIABLES phase, scopeCount, parent, child, members, retirement, selectedPrefixes,
          observed, completed, generation, authorityGeneration, missingComplete,
          outcome, published
vars == <<phase, scopeCount, parent, child, members, retirement, selectedPrefixes,
         observed, completed, generation, authorityGeneration, missingComplete,
         outcome, published>>
ResourceIds == {0, 1, 2}
InvalidParent == 0
InvalidChild == 2
Init ==
    /\ phase = "ready"
    /\ scopeCount = 2
    /\ parent = 0
    /\ child = 1
    /\ members = {0, 1, 2}
    /\ retirement = {0, 1}
    /\ selectedPrefixes = {0, 1}
    /\ observed = {10, 11}
    /\ completed = {10}
    /\ generation = 7
    /\ authorityGeneration = 3
    /\ missingComplete = 1
    /\ outcome = "unobserved"
    /\ published = FALSE
Accept ==
    /\ phase = "ready"
    /\ parent < scopeCount /\ child < scopeCount
    /\ phase' = "accepted"
    /\ outcome' = "complete"
    /\ published' = TRUE
    /\ UNCHANGED <<scopeCount, parent, child, members, retirement, selectedPrefixes,
                    observed, completed, generation, authorityGeneration,
                    missingComplete>>
RejectInvalidLink ==
    /\ phase = "accepted"
    /\ InvalidParent < scopeCount
    /\ InvalidChild >= scopeCount
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ UNCHANGED <<scopeCount, parent, child, members, retirement, selectedPrefixes,
                    observed, completed, generation, authorityGeneration,
                    missingComplete, outcome>>
FailedEmpty ==
    /\ phase = "ready"
    /\ phase' = "failed-empty"
    /\ outcome' = "failed"
    /\ members' = {}
    /\ UNCHANGED <<scopeCount, parent, child, retirement, selectedPrefixes,
                    observed, completed, generation, authorityGeneration,
                    missingComplete, published>>
CompletedEmpty ==
    /\ phase = "ready"
    /\ phase' = "complete-empty"
    /\ outcome' = "complete"
    /\ members' = {}
    /\ published' = TRUE
    /\ UNCHANGED <<scopeCount, parent, child, retirement, selectedPrefixes,
                    observed, completed, generation, authorityGeneration,
                    missingComplete>>
Terminal == (phase = "rejected" \/ phase = "failed-empty" \/ phase = "complete-empty")
           /\ UNCHANGED vars
Next == Accept \/ RejectInvalidLink \/ FailedEmpty \/ CompletedEmpty \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"ready", "accepted", "rejected", "failed-empty", "complete-empty"}
    /\ scopeCount \in 1..2
    /\ parent \in ResourceIds /\ child \in ResourceIds
    /\ members \subseteq ResourceIds /\ retirement \subseteq ResourceIds
    /\ selectedPrefixes \subseteq {0, 1}
    /\ observed \subseteq {10, 11} /\ completed \subseteq observed
    /\ generation \in 7..7 /\ authorityGeneration \in 3..3
    /\ missingComplete \in 0..2
    /\ outcome \in {"unobserved", "complete", "failed"}
    /\ published \in BOOLEAN
ValidStoredLink == parent < scopeCount /\ child < scopeCount
LinkSurvivesAcceptance == phase = "accepted" => parent = 0 /\ child = 1
NoStaleSuccess == phase = "rejected" => published = FALSE
RetirementEvidencePreserved == {0, 1} \subseteq retirement
SweepEvidenceConsistent == completed \subseteq observed
EmptyOutcomeDistinct == phase = "failed-empty" => outcome = "failed"
NotReachedHappy == ~(phase = "accepted" /\ published /\ ValidStoredLink)
NotReachedFailure == ~(phase = "rejected" /\ ~published /\ ValidStoredLink)
NotReachedEdge == ~(phase = "failed-empty" /\ members = {} /\ outcome = "failed")
====
