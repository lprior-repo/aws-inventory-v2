---- MODULE AssessmentAib27 ----
EXTENDS Naturals, Sequences, FiniteSets

Partitions == {"a", "b", "empty", "old"}
CONSTANTS CurrentVersion, Versions, InitialVersion, InitialPhase, InitialHasPublished, PlannedShardCount, InitialLoaded
Failures == {"missing", "checksum"}
Status == {"ready", "reading", "complete", "incomplete", "rejected"}
VARIABLES phase, version, superseded, recovered, edge, selected, loaded, verified, cursor, ledger, failed, acceptedResult, emptyShard
vars == <<phase, version, superseded, recovered, edge, selected, loaded, verified, cursor, ledger, failed, acceptedResult, emptyShard>>

Init ==
    /\ phase = InitialPhase
    /\ version = InitialVersion
    /\ PlannedShardCount = 2
    /\ superseded = FALSE
    /\ recovered = FALSE
    /\ edge = FALSE
    /\ selected = {"a", "b"}
    /\ loaded = InitialLoaded
    /\ verified = << >>
    /\ cursor = IF InitialHasPublished THEN "end" ELSE "start"
    /\ ledger = IF InitialHasPublished THEN "published" ELSE "absent"
    /\ failed = "none"
    /\ acceptedResult = IF InitialHasPublished THEN "published" ELSE "absent"
    /\ emptyShard = FALSE

SelectCurrent ==
    /\ phase \in {"ready", "complete"}
    /\ version = CurrentVersion
    /\ selected' = {"a", "b"}
    /\ phase' = "reading"
    /\ failed' = "none"
    /\ loaded' = {}
    /\ verified' = <<>>
    /\ cursor' = "start"
    /\ ledger' = "absent"
    /\ acceptedResult' = "absent"
    /\ emptyShard' = FALSE
    /\ UNCHANGED <<version, superseded, recovered, edge>>

SelectEmptyCurrent ==
    /\ phase \in {"ready", "complete"}
    /\ version = CurrentVersion
    /\ selected' = {"empty", "b"}
    /\ phase' = "reading"
    /\ failed' = "none"
    /\ loaded' = {}
    /\ verified' = <<>>
    /\ cursor' = "start"
    /\ ledger' = "absent"
    /\ acceptedResult' = "absent"
    /\ emptyShard' = FALSE
    /\ UNCHANGED <<version, superseded, recovered, edge>>

SelectSuperseded ==
    /\ phase = "ready"
    /\ version # CurrentVersion
    /\ phase' = "rejected"
    /\ superseded' = TRUE
    /\ recovered' = recovered
    /\ edge' = TRUE
    /\ selected' = {}
    /\ loaded' = {}
    /\ verified' = <<>>
    /\ ledger' = "absent"
    /\ failed' = "none"
    /\ acceptedResult' = "absent"
    /\ emptyShard' = FALSE
    /\ UNCHANGED <<version, cursor>>

Load(partition) ==
    /\ phase = "reading"
    /\ partition \in selected \ loaded
    /\ failed = "none"
    /\ loaded' = loaded \cup {partition}
    /\ verified' = Append(verified, partition)
    /\ emptyShard' = IF partition = "empty" THEN TRUE ELSE emptyShard
    /\ phase' = "reading"
    /\ failed' = "none"
    /\ acceptedResult' = acceptedResult
    /\ UNCHANGED <<version, superseded, recovered, edge, selected, cursor, ledger>>

Publish ==
    /\ phase = "reading"
    /\ loaded = selected
    /\ Len(verified) = Cardinality(selected)
    /\ phase' = "complete"
    /\ ledger' = "published"
    /\ cursor' = "end"
    /\ acceptedResult' = "published"
    /\ UNCHANGED <<version, superseded, recovered, edge, selected, loaded, verified, failed, emptyShard>>

Missing ==
    /\ phase = "reading"
    /\ loaded # selected
    /\ failed = "none"
    /\ phase' = "incomplete"
    /\ failed' = "missing"
    /\ acceptedResult' = "absent"
    /\ loaded' = loaded
    /\ verified' = verified
    /\ ledger' = "absent"
    /\ cursor' = "start"
    /\ UNCHANGED <<version, superseded, recovered, edge, selected, emptyShard>>

FirstShardChecksumFailure ==
    /\ phase = "reading"
    /\ selected = {"a", "b"}
    /\ loaded = {}
    /\ failed = "none"
    /\ phase' = "rejected"
    /\ failed' = "checksum"
    /\ acceptedResult' = "absent"
    /\ loaded' = loaded
    /\ verified' = verified
    /\ ledger' = "absent"
    /\ cursor' = "start"
    /\ UNCHANGED <<version, superseded, recovered, edge, selected, emptyShard>>

ChecksumFailure ==
    /\ phase = "reading"
    /\ selected = {"a", "b"}
    /\ loaded = {"a"}
    /\ failed = "none"
    /\ phase' = "rejected"
    /\ failed' = "checksum"
    /\ acceptedResult' = "absent"
    /\ loaded' = loaded
    /\ verified' = verified
    /\ ledger' = "absent"
    /\ cursor' = "start"
    /\ UNCHANGED <<version, superseded, recovered, edge, selected, emptyShard>>

Retry ==
    /\ phase \in {"incomplete", "rejected"}
    /\ phase' = "ready"
    /\ superseded' = FALSE
    /\ recovered' = TRUE
    /\ emptyShard' = FALSE
    /\ edge' = edge
    /\ version' = CurrentVersion
    /\ selected' = {"empty", "b"}
    /\ loaded' = {}
    /\ verified' = <<>>
    /\ cursor' = "start"
    /\ ledger' = "absent"
    /\ failed' = "none"
    /\ acceptedResult' = "absent"

Next == SelectCurrent \/ SelectEmptyCurrent \/ SelectSuperseded \/ \E p \in Partitions : Load(p) \/ Publish \/ Missing \/ FirstShardChecksumFailure \/ ChecksumFailure \/ Retry

OrdinaryNext == SelectCurrent \/ SelectSuperseded \/ \E p \in Partitions : Load(p) \/ Publish \/ Missing \/ FirstShardChecksumFailure \/ ChecksumFailure \/ Retry
OrdinarySpec == Init /\ [][OrdinaryNext]_vars

Spec == Init /\ [][Next]_vars

HappyWitness ==
    /\ version = CurrentVersion
    /\ phase = "complete"
    /\ selected = {"a", "b"}
    /\ loaded = {"a", "b"}
    /\ Len(verified) = 2
    /\ ~emptyShard
    /\ ledger = "published"
    /\ cursor = "end"

CurrentEmptyPartitionWitness ==
    /\ version = CurrentVersion
    /\ phase = "complete"
    /\ selected = {"empty", "b"}
    /\ loaded = {"empty", "b"}
    /\ "empty" \in loaded
    /\ Len(verified) = 2
    /\ emptyShard
    /\ ledger = "published"
    /\ cursor = "end"

EmptyShardWitness ==
    /\ phase = "reading"
    /\ selected = {"empty", "b"}
    /\ "empty" \in loaded
    /\ Len(verified) = 1
    /\ emptyShard
    /\ failed = "none"
    /\ ledger = "absent"

MissingWitness ==
    /\ phase = "incomplete"
    /\ loaded = {"a"}
    /\ failed = "missing"
    /\ acceptedResult = "absent"
    /\ ledger = "absent"

FirstShardChecksumFailureWitness ==
    /\ phase = "rejected"
    /\ selected = {"a", "b"}
    /\ loaded = {}
    /\ failed = "checksum"
    /\ acceptedResult = "absent"
    /\ ledger = "absent"

SecondShardChecksumFailureWitness ==
    /\ phase = "rejected"
    /\ selected = {"a", "b"}
    /\ loaded = {"a"}
    /\ failed = "checksum"
    /\ acceptedResult = "absent"
    /\ ledger = "absent"

SupersededWitness ==
    /\ phase = "rejected"
    /\ superseded
    /\ selected = {}
    /\ ledger = "absent"

RecoveryWitness ==
    /\ recovered
    /\ phase = "complete"
    /\ loaded = {"empty", "b"}
    /\ ledger = "published"

TypeOK ==
    /\ phase \in Status
    /\ version \in Versions
    /\ InitialVersion \in Versions
    /\ InitialPhase \in Status
    /\ InitialHasPublished \in BOOLEAN
    /\ emptyShard \in BOOLEAN
    /\ InitialLoaded \subseteq selected
    /\ superseded \in BOOLEAN
    /\ recovered \in BOOLEAN
    /\ edge \in BOOLEAN
    /\ selected \subseteq Partitions
    /\ Cardinality(selected) <= PlannedShardCount
    /\ loaded \subseteq selected
    /\ verified \in Seq(Partitions)
    /\ cursor \in {"start", "end"}
    /\ ledger \in {"absent", "published"}
    /\ failed \in {"none", "missing", "checksum"}
    /\ acceptedResult \in {"absent", "published"}
NoDuplicateLoads == \A i, j \in 1..Len(verified) : i # j => verified[i] # verified[j]
LoadedOnlySelected == loaded \subseteq selected
VerifiedMatchesLoaded == {verified[i] : i \in 1..Len(verified)} = loaded
PublicationComplete == ledger = "published" => (phase = "complete" /\ loaded = selected /\ cursor = "end" /\ acceptedResult = "published")
NoPartialPublication == phase \in {"incomplete", "rejected"} => ledger = "absent"
NoStaleResult == phase \in {"incomplete", "rejected"} => acceptedResult = "absent"
NotReachedHappy == ~HappyWitness
NotReachedCurrentEmptyPartition == ~CurrentEmptyPartitionWitness
NotReachedEmptyShard == ~EmptyShardWitness
NotReachedFailure == ~(phase = "incomplete" /\ loaded = {"a"} /\ failed = "missing" /\ ledger = "absent")
NotReachedFirstChecksumFailure == ~FirstShardChecksumFailureWitness
NotReachedChecksumFailure == ~SecondShardChecksumFailureWitness
NotReachedFailedState == ~(failed \in Failures /\ ledger = "absent")
NotReachedEdge == ~(edge /\ phase = "rejected" /\ superseded /\ selected = {} /\ ledger = "absent")
NotReachedRecovery == ~RecoveryWitness

LedgerResultConsistent == (ledger = "published") = (acceptedResult = "published")
=============================================================================
