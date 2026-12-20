---- MODULE AssessmentAib27 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS CurrentVersion, Versions, InitialVersion, InitialPhase, InitialHasPublished, PlannedShardCount, InitialLoaded
Failures == {"missing", "checksum", "oversubscribed"}
Status == {"ready", "reading", "complete", "incomplete", "rejected"}
VARIABLES phase, version, recovered, selected, loaded, verified, cursor, ledger, failed, acceptedResult, emptyShard
vars == <<phase, version, recovered, selected, loaded, verified, cursor, ledger, failed, acceptedResult, emptyShard>>

Partitions == {"a", "b", "empty", "old"}
StalePartitions == {"old"}
OldVersion == 1
SufficientCandidates == {
    [partition |-> "a", version |-> CurrentVersion],
    [partition |-> "b", version |-> CurrentVersion],
    [partition |-> "old", version |-> OldVersion]
}
InsufficientCandidates == {
    [partition |-> "a", version |-> CurrentVersion],
    [partition |-> "b", version |-> OldVersion],
    [partition |-> "old", version |-> OldVersion]
}
EmptyCandidates == {
    [partition |-> "empty", version |-> CurrentVersion],
    [partition |-> "b", version |-> CurrentVersion],
    [partition |-> "old", version |-> OldVersion]
}
OversubscribedCandidates == {
    [partition |-> "a", version |-> CurrentVersion],
    [partition |-> "b", version |-> CurrentVersion],
    [partition |-> "empty", version |-> CurrentVersion],
    [partition |-> "old", version |-> OldVersion]
}
CandidateSets == {SufficientCandidates, InsufficientCandidates, EmptyCandidates, OversubscribedCandidates}
CurrentShards(candidates, manifestVersion) == {shard \in candidates : shard.version = manifestVersion}
SelectedPartitions(candidates, manifestVersion) == {shard.partition : shard \in CurrentShards(candidates, manifestVersion)}
Init ==
    /\ phase = InitialPhase
    /\ version = InitialVersion
    /\ PlannedShardCount = 2
    /\ recovered = FALSE
    /\ selected = {"a", "b"}
    /\ loaded = InitialLoaded
    /\ verified = << >>
    /\ cursor = IF InitialHasPublished THEN "end" ELSE "start"
    /\ ledger = IF InitialHasPublished THEN "published" ELSE "absent"
    /\ failed = "none"
    /\ acceptedResult = IF InitialHasPublished THEN "published" ELSE "absent"
    /\ emptyShard = FALSE

SelectVersioned(candidates) ==
    /\ phase \in {"ready", "complete"}
    /\ candidates \in CandidateSets
    /\ selected' = SelectedPartitions(candidates, version)
    /\ phase' = IF Cardinality(SelectedPartitions(candidates, version)) > PlannedShardCount THEN "rejected" ELSE "reading"
    /\ failed' = IF Cardinality(SelectedPartitions(candidates, version)) > PlannedShardCount THEN "oversubscribed" ELSE "none"
    /\ loaded' = {}
    /\ verified' = <<>>
    /\ cursor' = "start"
    /\ ledger' = "absent"
    /\ acceptedResult' = "absent"
    /\ emptyShard' = FALSE
    /\ UNCHANGED <<version, recovered>>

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
    /\ UNCHANGED <<version, recovered, selected, cursor, ledger>>

Publish ==
    /\ phase = "reading"
    /\ loaded = selected
    /\ Len(verified) = Cardinality(selected)
    /\ Cardinality(selected) = PlannedShardCount
    /\ phase' = "complete"
    /\ ledger' = "published"
    /\ cursor' = "end"
    /\ acceptedResult' = "published"
    /\ UNCHANGED <<version, recovered, selected, loaded, verified, failed, emptyShard>>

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
    /\ UNCHANGED <<version, recovered, selected, emptyShard>>

InsufficientCurrentCoverage ==
    /\ phase = "reading"
    /\ loaded = selected
    /\ Len(verified) = Cardinality(selected)
    /\ Cardinality(selected) < PlannedShardCount
    /\ failed = "none"
    /\ phase' = "incomplete"
    /\ failed' = "missing"
    /\ acceptedResult' = "absent"
    /\ ledger' = "absent"
    /\ cursor' = "start"
    /\ UNCHANGED <<version, recovered, selected, loaded, verified, emptyShard>>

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
    /\ UNCHANGED <<version, recovered, selected, emptyShard>>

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
    /\ UNCHANGED <<version, recovered, selected, emptyShard>>

Retry ==
    /\ phase \in {"incomplete", "rejected"}
    /\ phase' = "ready"
    /\ recovered' = TRUE
    /\ emptyShard' = FALSE
    /\ version' = CurrentVersion
    /\ selected' = {}
    /\ loaded' = {}
    /\ verified' = <<>>
    /\ cursor' = "start"
    /\ ledger' = "absent"
    /\ failed' = "none"
    /\ acceptedResult' = "absent"

Next == (\E candidates \in CandidateSets : SelectVersioned(candidates))
    \/ (\E p \in Partitions : Load(p))
    \/ Publish \/ Missing \/ InsufficientCurrentCoverage
    \/ FirstShardChecksumFailure \/ ChecksumFailure \/ Retry

OrdinaryNext == Next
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
    /\ recovered \in BOOLEAN
    /\ CurrentVersion \in Versions
    /\ OldVersion \in Versions
    /\ \A candidates \in CandidateSets : "old" \in {shard.partition : shard \in candidates}
    /\ selected \subseteq Partitions
    /\ (Cardinality(selected) <= PlannedShardCount \/ failed = "oversubscribed")
    /\ loaded \subseteq selected
    /\ verified \in Seq(Partitions)
    /\ cursor \in {"start", "end"}
    /\ ledger \in {"absent", "published"}
    /\ failed \in {"none", "missing", "checksum", "oversubscribed"}
    /\ acceptedResult \in {"absent", "published"}
NoDuplicateLoads == \A i, j \in 1..Len(verified) : i # j => verified[i] # verified[j]
LoadedOnlySelected == loaded \subseteq selected
VerifiedMatchesLoaded == {verified[i] : i \in 1..Len(verified)} = loaded
PublicationComplete == ledger = "published" => (phase = "complete" /\ loaded = selected /\ Cardinality(selected) = PlannedShardCount /\ cursor = "end" /\ acceptedResult = "published")
NoStaleShardProcessed ==
    /\ selected \intersect StalePartitions = {}
    /\ loaded \intersect StalePartitions = {}
    /\ ~(\E i \in 1..Len(verified) : verified[i] \in StalePartitions)
NoPartialPublication == phase \in {"incomplete", "rejected"} => ledger = "absent"
NoStaleResult == phase \in {"incomplete", "rejected"} => acceptedResult = "absent"
NotReachedHappy == ~HappyWitness
NotReachedCurrentEmptyPartition == ~CurrentEmptyPartitionWitness
NotReachedEmptyShard == ~EmptyShardWitness
NotReachedFailure == ~(phase = "incomplete" /\ loaded = {"a"} /\ failed = "missing" /\ ledger = "absent")
NotReachedFirstChecksumFailure == ~FirstShardChecksumFailureWitness
NotReachedChecksumFailure == ~SecondShardChecksumFailureWitness
NotReachedFailedState == ~(failed \in Failures /\ ledger = "absent")
NotReachedRecovery == ~RecoveryWitness

VersionedCompleteWitness ==
    /\ version = CurrentVersion
    /\ phase = "complete"
    /\ SelectedPartitions(SufficientCandidates, version) = {"a", "b"}
    /\ CurrentShards(SufficientCandidates, version) # SufficientCandidates
    /\ selected = {"a", "b"}
    /\ loaded = selected
    /\ Len(verified) = Cardinality(selected)
    /\ StalePartitions \intersect selected = {}
    /\ StalePartitions \intersect loaded = {}
    /\ ~(\E i \in 1..Len(verified) : verified[i] \in StalePartitions)
    /\ ledger = "published"

VersionedIncompleteWitness ==
    /\ version = CurrentVersion
    /\ phase = "incomplete"
    /\ SelectedPartitions(InsufficientCandidates, version) = {"a"}
    /\ [partition |-> "old", version |-> OldVersion] \in InsufficientCandidates
    /\ [partition |-> "old", version |-> OldVersion] \notin CurrentShards(InsufficientCandidates, version)
    /\ selected = {"a"}
    /\ loaded = {"a"}
    /\ verified = <<"a">>
    /\ failed = "missing"
    /\ StalePartitions \intersect selected = {}
    /\ StalePartitions \intersect loaded = {}
    /\ ledger = "absent"
    /\ acceptedResult = "absent"

VersionedOversubscribedWitness ==
    /\ version = CurrentVersion
    /\ phase = "rejected"
    /\ SelectedPartitions(OversubscribedCandidates, version) = {"a", "b", "empty"}
    /\ [partition |-> "old", version |-> OldVersion] \notin CurrentShards(OversubscribedCandidates, version)
    /\ selected = {"a", "b", "empty"}
    /\ loaded = {}
    /\ verified = <<>>
    /\ failed = "oversubscribed"
    /\ ledger = "absent"
    /\ acceptedResult = "absent"

NotReachedVersionedComplete == ~VersionedCompleteWitness
NotReachedVersionedIncomplete == ~VersionedIncompleteWitness
NotReachedVersionedOversubscribed == ~VersionedOversubscribedWitness

LedgerResultConsistent == (ledger = "published") = (acceptedResult = "published")
=============================================================================
