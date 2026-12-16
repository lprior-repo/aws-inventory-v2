---- MODULE AssessmentAii01 ----
EXTENDS Naturals

VARIABLES phase, capturedId, capturedStatus, outputId, outputStatus
vars == <<phase, capturedId, capturedStatus, outputId, outputStatus>>

Ids == {"valid", "missing", "malformed"}
Statuses == {"CREATE_COMPLETE", "DELETE_COMPLETE", "FUTURE_STATUS"}
Phases == {"ready", "parsed", "rejected"}

Init ==
    /\ phase = "ready"
    /\ capturedId \in Ids
    /\ capturedStatus \in Statuses
    /\ outputId = "none"
    /\ outputStatus = "none"

ParseValid ==
    /\ phase = "ready"
    /\ capturedId = "valid"
    /\ phase' = "parsed"
    /\ outputId' = capturedId
    /\ outputStatus' = capturedStatus
    /\ UNCHANGED <<capturedId, capturedStatus>>

RejectInvalidId ==
    /\ phase = "ready"
    /\ capturedId \in {"missing", "malformed"}
    /\ phase' = "rejected"
    /\ outputId' = "none"
    /\ outputStatus' = "none"
    /\ UNCHANGED <<capturedId, capturedStatus>>

TerminalStutter ==
    /\ phase \in {"parsed", "rejected"}
    /\ UNCHANGED vars

Next == ParseValid \/ RejectInvalidId \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ capturedId \in Ids
    /\ capturedStatus \in Statuses
    /\ outputId \in Ids \cup {"none"}
    /\ outputStatus \in Statuses \cup {"none"}

IdentityPreserved == phase = "parsed" => outputId = capturedId
StatusPreserved == phase = "parsed" => outputStatus = capturedStatus
NoSynthesis == phase = "rejected" => outputId = "none"
NotReachedHappy == ~(phase = "parsed" /\ capturedId = "valid" /\ capturedStatus = "CREATE_COMPLETE")
NotReachedFailure == ~(phase = "rejected" /\ capturedId = "missing" /\ outputId = "none")
NotReachedEdge == ~(phase = "parsed" /\ capturedStatus = "DELETE_COMPLETE" /\ outputStatus = "DELETE_COMPLETE")
====
