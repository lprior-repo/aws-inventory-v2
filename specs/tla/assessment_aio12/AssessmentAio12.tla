---- MODULE AssessmentAio12 ----
VARIABLES phase, scope

vars == <<phase, scope>>

Phases == {"raw", "accepted", "rejected"}
Scopes == {"unset", "service", "resource"}

TypeOK == phase \in Phases /\ scope \in Scopes

Init == phase = "raw" /\ scope = "unset"

Accept ==
    /\ phase = "raw"
    /\ phase' = "accepted"
    /\ scope' \in {"service", "resource"}

Reject ==
    /\ phase = "raw"
    /\ phase' = "rejected"
    /\ scope' = "unset"

Terminal ==
    /\ phase \in {"accepted", "rejected"}
    /\ UNCHANGED vars

Next == Accept \/ Reject \/ Terminal

Spec == Init /\ [][Next]_vars

NotReachedHappy == ~(phase = "accepted" /\ scope = "resource")
NotReachedFailure == phase # "rejected"
NotReachedEdge == ~(phase = "accepted" /\ scope = "service")

====
