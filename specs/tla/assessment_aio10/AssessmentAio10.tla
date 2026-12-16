---------------- MODULE AssessmentAio10 ----------------
EXTENDS Naturals

CONSTANTS Input, Valid, Invalid, Missing
VARIABLES phase, result, certificate, expiry, source
vars == <<phase, result, certificate, expiry, source>>

Init ==
    /\ phase = "ready"
    /\ result = "none"
    /\ certificate = "none"
    /\ expiry = "none"
    /\ source = "none"

Process ==
    /\ phase = "ready"
    /\ IF Input = Valid
          THEN /\ phase' = "done"
               /\ result' = "known"
               /\ certificate' = "cert-1"
               /\ expiry' = "2031-04-05T12:00:00.125Z"
               /\ source' = "acm:certificate:cert-1"
          ELSE IF Input = Invalid
               THEN /\ phase' = "done"
                    /\ result' = "rejected"
                    /\ certificate' = "none"
                    /\ expiry' = "none"
                    /\ source' = "none"
               ELSE /\ phase' = "done"
                    /\ result' = "unknown"
                    /\ certificate' = "cert-1"
                    /\ expiry' = "none"
                    /\ source' = "acm:certificate:cert-1"

Stutter == UNCHANGED vars
Next == Process \/ Stutter
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ result \in {"none", "known", "rejected", "unknown"}
    /\ certificate \in {"none", "cert-1"}
    /\ expiry \in {"none", "2031-04-05T12:00:00.125Z"}
    /\ source \in {"none", "acm:certificate:cert-1"}
NoStaleFailure == result = "rejected" => certificate = "none" /\ expiry = "none"
UnknownIsNotExpiry == result = "unknown" => expiry = "none" /\ certificate = "cert-1"
NotReachedHappy == result # "known"
NotReachedFailure == result # "rejected"
NotReachedEdge == result # "unknown"
TerminalStutters == phase = "done" => Stutter

=============================================================
