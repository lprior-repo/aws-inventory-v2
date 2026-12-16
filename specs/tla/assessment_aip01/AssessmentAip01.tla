---------------- MODULE AssessmentAip01 ----------------
EXTENDS Naturals, Integers

CONSTANT Mode

VARIABLES phase, scaled, outcome
vars == <<phase, scaled, outcome>>

Init ==
    /\ phase = "input"
    /\ scaled = 0
    /\ outcome = "pending"

Accept ==
    /\ Mode = "happy"
    /\ phase = "input"
    /\ phase' = "happy"
    /\ scaled' = 3000000000
    /\ outcome' = "priced"

Overflow ==
    /\ Mode = "failure"
    /\ phase = "input"
    /\ phase' = "failure"
    /\ scaled' = 0
    /\ outcome' = "error"

NegativeCredit ==
    /\ Mode = "edge"
    /\ phase = "input"
    /\ phase' = "edge"
    /\ scaled' = -10000000000
    /\ outcome' = "priced"

Next == Accept \/ Overflow \/ NegativeCredit \/ UNCHANGED vars
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"input", "happy", "failure", "edge"}
    /\ scaled \in Int
    /\ outcome \in {"pending", "priced", "error"}
NotReachedHappy == phase # "happy"
NotReachedFailure == phase # "failure"
NotReachedEdge == phase # "edge"

======================================================