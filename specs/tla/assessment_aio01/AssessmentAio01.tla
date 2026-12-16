---------------- MODULE AssessmentAio01 ----------------
EXTENDS Naturals

CONSTANTS Input, Valid, Invalid, MissingTargets, Other
VARIABLES phase, result, eventArn, targets
vars == <<phase, result, eventArn, targets>>

Init ==
    /\ phase = "ready"
    /\ result = "none"
    /\ eventArn = "none"
    /\ targets = "none"

Process ==
    /\ phase = "ready"
    /\ IF Input = Valid
          THEN /\ phase' = "done"
               /\ result' = "scheduled"
               /\ eventArn' = "arn:test:health:e1"
               /\ targets' = "n1"
          ELSE IF Input = Invalid
               THEN /\ phase' = "done"
                    /\ result' = "rejected"
                    /\ eventArn' = "none"
                    /\ targets' = "none"
               ELSE IF Input = MissingTargets
                    THEN /\ phase' = "done"
                         /\ result' = "scheduled"
                         /\ eventArn' = "arn:test:health:e1"
                         /\ targets' = "empty"
                    ELSE /\ phase' = "done"
                         /\ result' = "ignored"
                         /\ eventArn' = "none"
                         /\ targets' = "none"

Stutter == UNCHANGED vars
Next == Process \/ Stutter
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ result \in {"none", "scheduled", "rejected", "ignored"}
    /\ eventArn \in {"none", "arn:test:health:e1"}
    /\ targets \in {"none", "n1", "empty"}
NoStaleFailure == result = "rejected" => eventArn = "none" /\ targets = "none"
NotReachedHappy == result # "scheduled"
NotReachedFailure == result # "rejected"
NotReachedEdge == result # "scheduled" \/ targets # "empty"
TerminalStutters == phase = "done" => Stutter

=============================================================
