------------------------- MODULE AssessmentAii13 -------------------------
EXTENDS Naturals

VARIABLES phase, value
vars == <<phase, value>>

Init == /\ phase = "empty"
        /\ value = "unobserved"

KnownConfiguredScalar ==
    /\ phase = "empty"
    /\ phase' = "known"
    /\ value' = "Enabled"

UnsupportedExpression ==
    /\ phase = "empty"
    /\ phase' = "unknown"
    /\ value' = "unsupported-expression"

UnsupportedAfterSuccess ==
    /\ phase = "known"
    /\ phase' = "unknown"
    /\ value' = "unsupported-expression"

AbsentProperty ==
    /\ phase = "empty"
    /\ phase' = "absent"
    /\ value' = "absent"

ExplicitNullProperty ==
    /\ phase = "empty"
    /\ phase' = "null"
    /\ value' = "explicit-null"

Next == KnownConfiguredScalar
    \/ UnsupportedExpression
    \/ UnsupportedAfterSuccess
    \/ AbsentProperty
    \/ ExplicitNullProperty
    \/ UNCHANGED vars

Spec == Init /\ [][Next]_vars

TypeOK == phase \in {"empty", "known", "unknown", "absent", "null"}
    /\ value \in {"unobserved", "Enabled", "unsupported-expression", "absent", "explicit-null"}

UnknownIsNotAValue == phase = "unknown" => value = "unsupported-expression"
AbsentAndNullAreDistinct == phase = "absent" => value # "explicit-null"
NullIsNotAbsence == phase = "null" => value # "absent"
NotReachedHappy == phase # "known"
NotReachedFailure == phase # "unknown"
NotReachedEdge == phase # "null"

=============================================================================
