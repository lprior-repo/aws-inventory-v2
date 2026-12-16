------------------------- MODULE AssessmentAii07 -------------------------
EXTENDS TLC

CONSTANT Scenario

VARIABLES stage, outcomes, complete
vars == <<stage, outcomes, complete>>

Scenarios == {"happy", "failure", "edge"}
Stages == {"supplied", "parsed", "resolved"}
OutcomeValues == {"A:ok", "B:missing"}

Init ==
    /\ Scenario \in Scenarios
    /\ stage = "supplied"
    /\ outcomes = {}
    /\ complete = FALSE

ParseManifest ==
    /\ stage = "supplied"
    /\ stage' = "parsed"
    /\ UNCHANGED <<outcomes, complete>>

ResolveHappy ==
    /\ stage = "parsed"
    /\ Scenario = "happy"
    /\ stage' = "resolved"
    /\ outcomes' = {"A:ok"}
    /\ complete' = TRUE

ResolveFailure ==
    /\ stage = "parsed"
    /\ Scenario = "failure"
    /\ stage' = "resolved"
    /\ outcomes' = {"A:ok", "B:missing"}
    /\ complete' = FALSE

ResolveEmpty ==
    /\ stage = "parsed"
    /\ Scenario = "edge"
    /\ stage' = "resolved"
    /\ outcomes' = {}
    /\ complete' = TRUE

Next == ParseManifest \/ ResolveHappy \/ ResolveFailure \/ ResolveEmpty

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ stage \in Stages
    /\ outcomes \subseteq OutcomeValues
    /\ complete \in BOOLEAN

FailureIsNotComplete == Scenario = "failure" => ~complete
FailureRetainsSibling ==
    Scenario = "failure" /\ stage = "resolved" => outcomes = {"A:ok", "B:missing"}
EmptyAssemblyStaysEmpty == Scenario = "edge" => outcomes = {}

ReachedHappy == Scenario = "happy" /\ stage = "resolved" /\ outcomes = {"A:ok"} /\ complete
ReachedFailure == Scenario = "failure" /\ stage = "resolved" /\ outcomes = {"A:ok", "B:missing"} /\ ~complete
ReachedEdge == Scenario = "edge" /\ stage = "resolved" /\ outcomes = {} /\ complete

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

=============================================================================
