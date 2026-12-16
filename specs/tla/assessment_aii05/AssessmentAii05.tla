---- MODULE AssessmentAii05 ----
EXTENDS Naturals
VARIABLES phase, version, serial, mode, resources
Versions == {0, 4, 99}
Modes == {"managed", "data", "unknown"}
vars == <<phase, version, serial, mode, resources>>
Init ==
    /\ phase = "input"
    /\ version \in Versions /\ serial \in {0, 7} /\ mode \in Modes
    /\ resources = 0
ParseManaged ==
    /\ phase = "input" /\ version = 4 /\ mode = "managed"
    /\ phase' = "accepted" /\ resources' = 1
    /\ UNCHANGED <<version, serial, mode>>
ParseData ==
    /\ phase = "input" /\ version = 4 /\ mode = "data"
    /\ phase' = "boundary" /\ resources' = 1
    /\ UNCHANGED <<version, serial, mode>>
RejectVersion ==
    /\ phase = "input" /\ version # 4
    /\ phase' = "rejected" /\ resources' = 0
    /\ UNCHANGED <<version, serial, mode>>
RejectMode ==
    /\ phase = "input" /\ version = 4 /\ mode = "unknown"
    /\ phase' = "rejected" /\ resources' = 0
    /\ UNCHANGED <<version, serial, mode>>
Terminal ==
    /\ phase \in {"accepted", "boundary", "rejected"}
    /\ UNCHANGED vars
Next == ParseManaged \/ ParseData \/ RejectVersion \/ RejectMode \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"input", "accepted", "boundary", "rejected"}
    /\ version \in Versions /\ serial \in {0, 7} /\ mode \in Modes
    /\ resources \in 0..1
AcceptedExact ==
    phase = "accepted" => version = 4 /\ mode = "managed" /\ resources = 1
DataDistinct ==
    phase = "boundary" => version = 4 /\ mode = "data" /\ resources = 1
NoPartialReject ==
    phase = "rejected" => resources = 0
NotReachedHappy == ~(phase = "accepted" /\ version = 4 /\ mode = "managed" /\ resources = 1)
NotReachedFailure == ~(phase = "rejected" /\ version = 99 /\ mode = "managed" /\ resources = 0)
NotReachedEdge == ~(phase = "boundary" /\ version = 4 /\ mode = "data" /\ resources = 1)
====
