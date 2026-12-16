---- MODULE AssessmentAio07 ----
VARIABLES phase, extended

vars == <<phase, extended>>

Phases == {"raw", "parsed", "rejected"}
Extended == {"unset", "present", "absent"}

TypeOK == phase \in Phases /\ extended \in Extended

Init == phase = "raw" /\ extended = "unset"

Parse ==
    /\ phase = "raw"
    /\ phase' = "parsed"
    /\ extended' \in {"present", "absent"}

Reject ==
    /\ phase = "raw"
    /\ phase' = "rejected"
    /\ extended' = "unset"

Terminal ==
    /\ phase \in {"parsed", "rejected"}
    /\ UNCHANGED vars

Next == Parse \/ Reject \/ Terminal

Spec == Init /\ [][Next]_vars

NotReachedHappy == ~(phase = "parsed" /\ extended = "present")
NotReachedFailure == phase # "rejected"
NotReachedEdge == ~(phase = "parsed" /\ extended = "absent")

====
