---- MODULE AssessmentS04 ----
EXTENDS Integers, Sequences

VARIABLES version, coverage, source, observedAt, lastComplete, tags, outcome

vars == <<version, coverage, source, observedAt, lastComplete, tags, outcome>>
CodesValid(c) == c <= 3
SourceValid(s) == s <= 1
Canonical(seq) ==
    /\ Len(seq) <= 1
    /\ \A i, j \in 1..Len(seq) : i < j => seq[i] # seq[j]
TimestampsValid ==
    /\ observedAt >= 0
    /\ (lastComplete = -1 \/ lastComplete >= 0)
    /\ (coverage = 0 => lastComplete = observedAt)
    /\ (lastComplete = -1 \/ lastComplete <= observedAt)
InvariantsHold == CodesValid(coverage) /\ SourceValid(source) /\ Canonical(tags) /\ TimestampsValid

Init ==
    /\ version = 1
    /\ coverage \in 0..4
    /\ source \in {0, 1, 2}
    /\ observedAt \in {-1, 0, 1}
    /\ lastComplete \in {-1, 0, 1}
    /\ tags \in {<<>>, <<"a">>}
    /\ outcome = "idle"

Encode ==
    /\ outcome = "idle"
    /\ InvariantsHold
    /\ outcome' = "encoded"
    /\ UNCHANGED <<version, coverage, source, observedAt, lastComplete, tags>>
RejectCoverage ==
    /\ outcome = "idle"
    /\ ~CodesValid(coverage)
    /\ outcome' = "rejected"
    /\ UNCHANGED <<version, coverage, source, observedAt, lastComplete, tags>>
RejectSource ==
    /\ outcome = "idle"
    /\ CodesValid(coverage)
    /\ ~SourceValid(source)
    /\ outcome' = "rejected"
    /\ UNCHANGED <<version, coverage, source, observedAt, lastComplete, tags>>
RejectTimestamps ==
    /\ outcome = "idle"
    /\ CodesValid(coverage)
    /\ SourceValid(source)
    /\ Canonical(tags)
    /\ ~TimestampsValid
    /\ outcome' = "rejected"
    /\ UNCHANGED <<version, coverage, source, observedAt, lastComplete, tags>>
FailedPreserves ==
    /\ outcome = "encoded"
    /\ coverage = 0
    /\ observedAt < 1
    /\ coverage' = 2
    /\ source' \in {0, 1}
    /\ observedAt' \in observedAt..1
    /\ lastComplete' = lastComplete
    /\ outcome' = "readFailed"
    /\ UNCHANGED <<version, tags>>
Next == Encode \/ RejectCoverage \/ RejectSource \/ RejectTimestamps \/ FailedPreserves
        \/ (outcome # "idle" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ outcome \in {"idle", "encoded", "rejected", "readFailed"}
    /\ coverage \in 0..4
    /\ source \in 0..2
    /\ observedAt \in -1..1
    /\ lastComplete \in -1..1
    /\ tags \in {<<>>, <<"a">>}
OnlyValidEncoded ==
    /\ (outcome \in {"encoded", "readFailed"} => InvariantsHold)
    /\ (outcome = "rejected" => ~InvariantsHold)
FailedPreservesTags == outcome = "readFailed" => coverage = 2 /\ lastComplete = 0
NotReachedHappy == ~(outcome = "encoded" /\ coverage = 0 /\ tags = <<>>)
NotReachedFailure == ~(outcome = "rejected" /\ coverage = 4 /\ source = 0 /\ observedAt = 0)
NotReachedEdge == ~(outcome = "readFailed" /\ tags = <<"a">> /\ lastComplete < observedAt)
====
