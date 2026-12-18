---- MODULE AssessmentAiq01 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS ProjectionMode, RegionPolicy

ResourceIds == {"r1", "r2"}
CoreAccount == "123456789012"
EmptyAccount == "210987654321"
PartialAccount == "111111111111"
UncoveredAccount == "222222222222"
OutsideAccount == "333333333333"
AccountIds == {CoreAccount, EmptyAccount, PartialAccount, UncoveredAccount, OutsideAccount}
QueryRegions == {"global", "us-east-1"}
SnapshotIds == {"snapshot-1", "snapshot-2"}
ProjectionModes == {"faithful", "conflate", "wrong-tags", "wrong-confidence", "fabricate-unknown", "ignore-history-cutoff", "ignore-history-hash", "ignore-tag-cutoff", "omit-unknown-tags", "uncovered-as-complete", "empty-as-uncovered"}
RegionPolicies == {"preserve-global", "rewrite-global"}
CoverageStates == {"complete", "partial", "uncovered"}
SnapshotTime == [id \in SnapshotIds |-> IF id = "snapshot-1" THEN 1 ELSE 3]
ResourceRegions == QueryRegions
ValidRegions == QueryRegions
Regions == {"none"} \cup ValidRegions
TagValues == {"prod", "test"}
TagSets == SUBSET TagValues
TagUnavailable == [available |-> FALSE, values |-> {}]
ObservedTags(values) == [available |-> TRUE, values |-> values]
TagObservations == {TagUnavailable} \cup {ObservedTags(values) : values \in TagSets}
EvidenceTimes == 0..4
Absent == "absent"

SnapshotTags(id, selectedSnapshot) ==
    IF selectedSnapshot = "snapshot-1"
    THEN IF id = "r1" THEN {"test"} ELSE IF id = "r2" THEN {"prod"} ELSE {}
    ELSE IF id = "r1" THEN {"prod"} ELSE IF id = "r2" THEN {"test"} ELSE {"test"}

TagObservedAt(id, selectedSnapshot) ==
    IF selectedSnapshot = "snapshot-1"
    THEN IF id = "r1" THEN 1 ELSE IF id = "r2" THEN 2 ELSE 1
    ELSE IF id = "r1" THEN 2 ELSE 3

HistoryFirstSeen(id, selectedSnapshot) == 0

HistoryLastChanged(id, selectedSnapshot) ==
    IF id = "r1" /\ selectedSnapshot = "snapshot-1" THEN 2
    ELSE IF id = "r2" /\ selectedSnapshot = "snapshot-2" THEN 3
    ELSE SnapshotTime[selectedSnapshot]

HistoryPresent(id, account) == ~(id = "r1" /\ account = PartialAccount)
RecordHash(id) == IF id = "r1" THEN "hash-r1" ELSE IF id = "r2" THEN "hash-r2" ELSE "hash-r3"
HistoryContentHash(id, selectedSnapshot) ==
    IF id = "r2" /\ selectedSnapshot = "snapshot-2" THEN "stale-hash" ELSE RecordHash(id)

HistoryHashMatches(id, selectedSnapshot) ==
    (RecordHash(id) = HistoryContentHash(id, selectedSnapshot))

NormalizedRegion(region) ==
    IF RegionPolicy = "rewrite-global" /\ region = "global"
    THEN "us-east-1"
    ELSE region

ConfidenceFor(kind, recordsComplete, hasHistory) ==
    IF kind = "unknown" THEN "unknown"
    ELSE IF ~recordsComplete THEN "partial"
    ELSE IF hasHistory THEN "verified"
    ELSE "unknown"

ConfidenceForEvidence(kind, recordsComplete, hasHistory, hashesMatch) ==
    IF kind = "unknown" THEN "unknown"
    ELSE IF ~recordsComplete THEN "partial"
    ELSE IF hasHistory /\ hashesMatch THEN "verified"
    ELSE "unknown"


HistoryWithinCutoff(row, cutoff) ==
    row.historyPresent
    /\ row.historyFirstSeen <= cutoff
    /\ row.historyLastChanged <= cutoff

HistoryEvidenceIncluded(row, cutoff) ==
    HistoryWithinCutoff(row, cutoff) /\ row.historyHashMatches

ProjectedHistoryIncluded(row, cutoff) ==
    IF ProjectionMode = "ignore-history-cutoff"
    THEN row.historyPresent /\ row.historyHashMatches
    ELSE IF ProjectionMode = "ignore-history-hash"
    THEN HistoryWithinCutoff(row, cutoff)
    ELSE HistoryEvidenceIncluded(row, cutoff)

ProjectedConfidence(kind, recordsComplete, historyIncluded, hashesMatch) ==
    IF (ProjectionMode = "ignore-history-hash") /\ (kind = "instance") /\ recordsComplete /\ historyIncluded
    THEN "verified"
    ELSE ConfidenceForEvidence(kind, recordsComplete, historyIncluded, hashesMatch)

TagWithinCutoff(row, cutoff) ==
    row.tags.available /\ row.tagObservedAt <= cutoff

ValidRecord(id, account, region, sourceSnapshot) ==
    LET recordsComplete == (~(id = "r2" /\ sourceSnapshot = "snapshot-1"))
    IN [id |-> id,
        idAccount |-> account,
        name |-> "shared",
        kind |-> "instance",
        kindValue |-> "instance",
        schema |-> "instance-schema",
        scope |-> region,
        tags |-> ObservedTags(SnapshotTags(id, sourceSnapshot)),
        recordsComplete |-> recordsComplete,
        historyPresent |-> HistoryPresent(id, account),
        historyFirstSeen |-> HistoryFirstSeen(id, sourceSnapshot),
        historyLastChanged |-> HistoryLastChanged(id, sourceSnapshot),
        recordHash |-> RecordHash(id),
        historyContentHash |-> HistoryContentHash(id, sourceSnapshot),
        historyHashMatches |-> HistoryHashMatches(id, sourceSnapshot),
        tagObservedAt |-> TagObservedAt(id, sourceSnapshot),
        hasHistory |-> HistoryPresent(id, account)
                      /\ HistoryFirstSeen(id, sourceSnapshot) <= SnapshotTime[sourceSnapshot]
                      /\ HistoryLastChanged(id, sourceSnapshot) <= SnapshotTime[sourceSnapshot]
                      /\ HistoryHashMatches(id, sourceSnapshot),
        historyProvenance |-> HistoryPresent(id, account)
                             /\ HistoryFirstSeen(id, sourceSnapshot) <= SnapshotTime[sourceSnapshot]
                             /\ HistoryLastChanged(id, sourceSnapshot) <= SnapshotTime[sourceSnapshot]
                             /\ HistoryHashMatches(id, sourceSnapshot),
        tagProvenance |-> TagObservedAt(id, sourceSnapshot) <= SnapshotTime[sourceSnapshot],
        confidence |-> ConfidenceForEvidence("instance", recordsComplete,
            HistoryPresent(id, account)
            /\ HistoryFirstSeen(id, sourceSnapshot) <= SnapshotTime[sourceSnapshot]
            /\ HistoryLastChanged(id, sourceSnapshot) <= SnapshotTime[sourceSnapshot],
            HistoryHashMatches(id, sourceSnapshot)),
        provenance |-> sourceSnapshot,
        sourceSnapshot |-> sourceSnapshot]

UnknownRecord(account, region, sourceSnapshot) ==
    [id |-> "r3",
     idAccount |-> account,
     name |-> Absent,
     kind |-> "unknown",
     kindValue |-> "vendor::new::resource",
     schema |-> Absent,
     scope |-> region,
     tags |-> ObservedTags(SnapshotTags("r3", sourceSnapshot)),
     recordsComplete |-> TRUE,
     historyPresent |-> FALSE,
     historyFirstSeen |-> 0,
     historyLastChanged |-> 0,
     recordHash |-> "hash-r3",
     historyContentHash |-> "hash-r3",
     historyHashMatches |-> TRUE,
     tagObservedAt |-> TagObservedAt("r3", sourceSnapshot),
     hasHistory |-> FALSE,
     historyProvenance |-> FALSE,
     tagProvenance |-> TRUE,
     confidence |-> "unknown",
     provenance |-> sourceSnapshot,
     sourceSnapshot |-> sourceSnapshot]

SourceCatalog ==
    [selectedSnapshot \in SnapshotIds |->
        {ValidRecord(id, CoreAccount, region, selectedSnapshot) :
            id \in ResourceIds, region \in ResourceRegions}
        \cup {ValidRecord("r1", PartialAccount, "global", selectedSnapshot)}
        \cup {UnknownRecord(CoreAccount, region, selectedSnapshot) : region \in ResourceRegions}]

ValidSourceRows(account, region, selectedSnapshot) ==
    {row \in SourceCatalog[selectedSnapshot] :
        row.kind = "instance" /\ row.idAccount = account /\ row.scope = region}

UnknownSourceRows(account, region, selectedSnapshot) ==
    {row \in SourceCatalog[selectedSnapshot] :
        row.kind = "unknown" /\ row.idAccount = account /\ row.scope = region}

ResourceRecords == UNION {SourceCatalog[selectedSnapshot] : selectedSnapshot \in SnapshotIds}

ProjectedValidRow(row, cutoff) ==
    LET historyIncluded == ProjectedHistoryIncluded(row, cutoff)
        tagsIncluded == TagWithinCutoff(row, cutoff)
        tagCutoffIgnored == (ProjectionMode = "ignore-tag-cutoff") /\ row.tags.available
        selectedTags == IF tagCutoffIgnored THEN row.tags
                        ELSE IF tagsIncluded THEN row.tags ELSE TagUnavailable
        projectedId == IF ((ProjectionMode = "conflate") /\ (row.id = "r2")) THEN "r1" ELSE row.id
        projectedTags == IF (ProjectionMode = "wrong-tags")
                         THEN ObservedTags(IF (selectedTags.values = {"prod"}) THEN {"test"} ELSE {"prod"})
                         ELSE selectedTags
        projectedConfidence == IF ((ProjectionMode = "wrong-confidence") /\ (row.id = "r2"))
                               THEN "verified"
                               ELSE ProjectedConfidence(row.kind, row.recordsComplete, historyIncluded, row.historyHashMatches)
        tagProvenanceIncluded == (tagCutoffIgnored \/ tagsIncluded)
    IN [row EXCEPT
        !.id = projectedId,
        !.hasHistory = historyIncluded,
        !.historyProvenance = historyIncluded,
        !.tagProvenance = tagProvenanceIncluded,
        !.tags = projectedTags,
        !.confidence = projectedConfidence,
        !.provenance = IF historyIncluded \/ tagProvenanceIncluded THEN row.sourceSnapshot ELSE Absent]

ProjectedUnknownRow(row, cutoff) ==
    LET tagsIncluded == TagWithinCutoff(row, cutoff)
        tagCutoffIgnored == ((ProjectionMode = "ignore-tag-cutoff") /\ row.tags.available)
        selectedTags == IF tagCutoffIgnored THEN row.tags
                        ELSE IF tagsIncluded THEN row.tags ELSE TagUnavailable
        projectedTags == IF (ProjectionMode = "fabricate-unknown")
                         THEN ObservedTags({"prod"})
                         ELSE IF (ProjectionMode = "omit-unknown-tags") THEN TagUnavailable ELSE selectedTags
        projectedKindValue == IF (ProjectionMode = "fabricate-unknown") THEN "instance" ELSE row.kindValue
        projectedName == IF (ProjectionMode = "fabricate-unknown") THEN "mystery" ELSE row.name
        projectedSchema == IF (ProjectionMode = "fabricate-unknown") THEN "instance-schema" ELSE row.schema
        tagProvenanceIncluded == (tagsIncluded \/ tagCutoffIgnored) /\ (ProjectionMode # "omit-unknown-tags")
    IN [row EXCEPT
        !.kindValue = projectedKindValue,
        !.name = projectedName,
        !.schema = projectedSchema,
        !.tags = projectedTags,
        !.tagProvenance = tagProvenanceIncluded,
        !.provenance = IF tagProvenanceIncluded THEN row.sourceSnapshot ELSE Absent]

ProjectedRows ==
    {ProjectedValidRow(row, SnapshotTime[row.sourceSnapshot]) :
        row \in {sourceRow \in ResourceRecords : sourceRow.kind = "instance"}}
    \cup {ProjectedUnknownRow(row, SnapshotTime[row.sourceSnapshot]) :
        row \in {sourceRow \in ResourceRecords : sourceRow.kind = "unknown"}}

ReturnedRows(sourceRows, cutoff) ==
    {ProjectedValidRow(row, cutoff) : row \in {sourceRow \in sourceRows : sourceRow.kind = "instance"}}
    \cup {ProjectedUnknownRow(row, cutoff) : row \in {sourceRow \in sourceRows : sourceRow.kind = "unknown"}}

Phases == {"idle", "normalizing", "reading", "success", "failed", "cancelled"}
Modes == {"none", "valid", "unknown", "failure"}
Results == {"none", "pending", "success", "error", "cancelled"}

VARIABLES phase, mode, cursor, working, published, result, inputAccount, inputRegion,
          queryAccount, queryRegion, coverage, snapshotFinishedAt, snapshot, sourceSnapshot,
          sourceRows, previousSnapshot, queryCount, successfulEver, unknownEver, recovered

vars == <<phase, mode, cursor, working, published, result, inputAccount, inputRegion,
          queryAccount, queryRegion, coverage, snapshotFinishedAt, snapshot, sourceSnapshot,
          sourceRows, previousSnapshot, queryCount, successfulEver, unknownEver, recovered>>

SeqSet(sequence) == {sequence[index] : index \in 1..Len(sequence)}

ExpectedCoverageCount(account, region) == IF account = OutsideAccount THEN 0 ELSE 1
FoundCoverageCount(account, region) == IF account = UncoveredAccount \/ account = OutsideAccount THEN 0 ELSE 1
CoverageEntriesComplete(account, region) == account # PartialAccount /\ account # UncoveredAccount
SweepComplete(account, region) == account # PartialAccount
RecordsCompleteForScope(account, region) == TRUE
ExpectedScopeCount(account, region) == ExpectedCoverageCount(account, region)
FoundScopeCount(account, region) == FoundCoverageCount(account, region)
CoverageComplete(account, region) == CoverageEntriesComplete(account, region)
SweepFinished(account, region) == SweepComplete(account, region)
RecordsComplete(account, region) == RecordsCompleteForScope(account, region)

ScopeCoverageFor(account, region) ==
    IF (ExpectedScopeCount(account, region) = 0)
       \/ ((ExpectedScopeCount(account, region) # 0) /\ (FoundScopeCount(account, region) = 0))
    THEN "uncovered"
    ELSE IF (ExpectedScopeCount(account, region) = FoundScopeCount(account, region))
            /\ CoverageComplete(account, region)
            /\ SweepFinished(account, region)
            /\ RecordsComplete(account, region)
         THEN "complete"
         ELSE "partial"

ProjectedCoverage(account, region) ==
    IF ((ProjectionMode = "uncovered-as-complete") /\ (account = UncoveredAccount))
    THEN "complete"
    ELSE IF ((ProjectionMode = "empty-as-uncovered") /\ (account = EmptyAccount))
    THEN "uncovered"
    ELSE ScopeCoverageFor(account, region)

Init ==
    /\ phase = "idle"
    /\ mode = "none"
    /\ cursor = 0
    /\ working = <<>>
    /\ published = <<>>
    /\ result = "none"
    /\ inputAccount = "none"
    /\ inputRegion = "none"
    /\ queryAccount = "none"
    /\ queryRegion = "none"
    /\ coverage = "none"
    /\ snapshotFinishedAt = 0
    /\ snapshot = "none"
    /\ sourceSnapshot = "none"
    /\ sourceRows = {}
    /\ previousSnapshot = "none"
    /\ queryCount = 0
    /\ successfulEver = FALSE
    /\ unknownEver = FALSE
    /\ recovered = FALSE

StartValid(account, region, suppliedSnapshot) ==
    /\ account \in AccountIds
    /\ region \in ValidRegions
    /\ suppliedSnapshot \in SnapshotIds
    /\ phase \in {"idle", "success", "cancelled"}
    /\ queryCount < 3
    /\ phase' = "normalizing"
    /\ mode' = "valid"
    /\ cursor' = 0
    /\ working' = <<>>
    /\ published' = <<>>
    /\ result' = "pending"
    /\ inputAccount' = account
    /\ inputRegion' = region
    /\ queryAccount' = "none"
    /\ queryRegion' = "none"
    /\ coverage' = "none"
    /\ snapshotFinishedAt' = SnapshotTime[suppliedSnapshot]
    /\ snapshot' = suppliedSnapshot
    /\ sourceRows' = {}
    /\ sourceSnapshot' = "none"
    /\ previousSnapshot' = "none"
    /\ queryCount' = queryCount + 1
    /\ UNCHANGED <<successfulEver, unknownEver, recovered>>

NormalizeValid ==
    /\ phase = "normalizing"
    /\ mode = "valid"
    /\ phase' = "reading"
    /\ queryAccount' = inputAccount
    /\ queryRegion' = NormalizedRegion(inputRegion)
    /\ sourceRows' = ValidSourceRows(inputAccount, NormalizedRegion(inputRegion), snapshot)
    /\ sourceSnapshot' = snapshot
    /\ UNCHANGED <<mode, cursor, working, published, result, inputAccount, inputRegion,
                    coverage, snapshotFinishedAt, snapshot, previousSnapshot, queryCount,
                    successfulEver, unknownEver, recovered>>

StartRecovery(suppliedSnapshot) ==
    /\ suppliedSnapshot \in SnapshotIds
    /\ phase = "failed"
    /\ mode = "failure"
    /\ queryCount = 2
    /\ successfulEver
    /\ phase' = "normalizing"
    /\ mode' = "valid"
    /\ cursor' = 0
    /\ working' = <<>>
    /\ published' = <<>>
    /\ result' = "pending"
    /\ inputAccount' = queryAccount
    /\ inputRegion' = queryRegion
    /\ queryAccount' = "none"
    /\ queryRegion' = "none"
    /\ coverage' = "none"
    /\ snapshotFinishedAt' = SnapshotTime[suppliedSnapshot]
    /\ snapshot' = suppliedSnapshot
    /\ sourceRows' = {}
    /\ sourceSnapshot' = "none"
    /\ previousSnapshot' = snapshot
    /\ queryCount' = queryCount + 1
    /\ UNCHANGED <<successfulEver, unknownEver, recovered>>

StartUnknown(suppliedSnapshot) ==
    /\ suppliedSnapshot \in SnapshotIds
    /\ queryAccount = CoreAccount
    /\ queryRegion \in ResourceRegions
    /\ phase = "success"
    /\ queryCount = 1
    /\ successfulEver
    /\ phase' = "reading"
    /\ mode' = "unknown"
    /\ cursor' = 0
    /\ working' = <<>>
    /\ published' = <<>>
    /\ result' = "pending"
    /\ inputAccount' = inputAccount
    /\ inputRegion' = inputRegion
    /\ queryAccount' = queryAccount
    /\ queryRegion' = queryRegion
    /\ coverage' = "none"
    /\ snapshotFinishedAt' = SnapshotTime[suppliedSnapshot]
    /\ snapshot' = suppliedSnapshot
    /\ sourceRows' = UnknownSourceRows(queryAccount, queryRegion, suppliedSnapshot)
    /\ sourceSnapshot' = suppliedSnapshot
    /\ previousSnapshot' = snapshot
    /\ queryCount' = queryCount + 1
    /\ UNCHANGED <<inputAccount, successfulEver, unknownEver, recovered>>

StartFailure ==
    /\ phase = "success"
    /\ mode = "valid"
    /\ queryAccount = CoreAccount
    /\ queryRegion \in ResourceRegions
    /\ queryCount = 1
    /\ successfulEver
    /\ phase' = "reading"
    /\ mode' = "failure"
    /\ cursor' = 0
    /\ working' = <<>>
    /\ published' = <<>>
    /\ result' = "pending"
    /\ queryAccount' = queryAccount
    /\ queryRegion' = queryRegion
    /\ coverage' = "none"
    /\ snapshotFinishedAt' = SnapshotTime["snapshot-2"]
    /\ snapshot' = "snapshot-2"
    /\ sourceRows' = ValidSourceRows(queryAccount, queryRegion, "snapshot-2")
    /\ sourceSnapshot' = "snapshot-2"
    /\ previousSnapshot' = snapshot
    /\ queryCount' = queryCount + 1
    /\ UNCHANGED <<inputAccount, inputRegion, successfulEver, unknownEver, recovered>>

ReadValid ==
    /\ phase = "reading"
    /\ mode = "valid"
    /\ cursor < Cardinality(sourceRows)
    /\ \E row \in sourceRows :
        /\ row.id = IF cursor = 0 THEN "r1" ELSE "r2"
        /\ cursor' = cursor + 1
        /\ working' = Append(working, ProjectedValidRow(row, snapshotFinishedAt))
        /\ UNCHANGED <<phase, mode, published, result, inputAccount, inputRegion,
                        queryAccount, queryRegion, coverage, snapshotFinishedAt, snapshot,
                        sourceSnapshot, sourceRows, previousSnapshot, queryCount,
                        successfulEver, unknownEver, recovered>>

FinishValid ==
    /\ phase = "reading"
    /\ mode = "valid"
    /\ cursor = Cardinality(sourceRows)
    /\ phase' = "success"
    /\ published' = working
    /\ result' = "success"
    /\ coverage' = ProjectedCoverage(queryAccount, queryRegion)
    /\ successfulEver' = TRUE
    /\ recovered' = IF unknownEver THEN TRUE ELSE recovered
    /\ UNCHANGED <<mode, cursor, working, inputAccount, inputRegion, queryAccount,
                    queryRegion, snapshotFinishedAt, snapshot, sourceSnapshot, sourceRows,
                    previousSnapshot, queryCount, unknownEver>>

ReadUnknown ==
    /\ phase = "reading"
    /\ mode = "unknown"
    /\ cursor = 0
    /\ \E row \in sourceRows :
        /\ cursor' = 1
        /\ working' = Append(working, ProjectedUnknownRow(row, snapshotFinishedAt))
        /\ UNCHANGED <<phase, mode, published, result, inputAccount, inputRegion,
                        queryAccount, queryRegion, coverage, snapshotFinishedAt, snapshot,
                        sourceSnapshot, sourceRows, previousSnapshot, queryCount,
                        successfulEver, unknownEver, recovered>>

ReadFailurePartial ==
    /\ phase = "reading"
    /\ mode = "failure"
    /\ cursor = 0
    /\ \E row \in sourceRows :
        /\ row.id = "r1"
        /\ cursor' = 1
        /\ working' = Append(working, ProjectedValidRow(row, snapshotFinishedAt))
        /\ UNCHANGED <<phase, mode, published, result, inputAccount, inputRegion,
                        queryAccount, queryRegion, coverage, snapshotFinishedAt, snapshot,
                        sourceSnapshot, sourceRows, previousSnapshot, queryCount,
                        successfulEver, unknownEver, recovered>>

FailQuery ==
    /\ phase = "reading"
    /\ mode = "failure"
    /\ cursor = 1
    /\ Len(working) = 1
    /\ phase' = "failed"
    /\ working' = <<>>
    /\ published' = <<>>
    /\ result' = "error"
    /\ UNCHANGED <<mode, cursor, inputAccount, inputRegion, queryAccount, queryRegion, coverage,
                    snapshotFinishedAt, snapshot,
                    sourceSnapshot, sourceRows, previousSnapshot, queryCount,
                    successfulEver, unknownEver, recovered>>

FinishUnknown ==
    /\ phase = "reading"
    /\ mode = "unknown"
    /\ cursor = 1
    /\ phase' = "success"
    /\ published' = working
    /\ result' = "success"
    /\ coverage' = ProjectedCoverage(queryAccount, queryRegion)
    /\ successfulEver' = TRUE
    /\ unknownEver' = TRUE
    /\ UNCHANGED <<mode, cursor, working, inputAccount, inputRegion, queryAccount,
                    queryRegion, snapshotFinishedAt, snapshot, sourceSnapshot, sourceRows,
                    previousSnapshot, queryCount, recovered>>

Cancel ==
    /\ phase \in {"normalizing", "reading"}
    /\ phase' = "cancelled"
    /\ cursor' = 0
    /\ working' = <<>>
    /\ published' = <<>>
    /\ result' = "cancelled"
    /\ snapshot' = "none"
    /\ sourceSnapshot' = "none"
    /\ coverage' = "none"
    /\ sourceRows' = {}
    /\ UNCHANGED <<mode, inputAccount, inputRegion, queryAccount, queryRegion,
                    snapshotFinishedAt, previousSnapshot, queryCount,
                    successfulEver, unknownEver, recovered>>

TerminalStutter ==
    /\ phase \in {"success", "failed", "cancelled"}
    /\ UNCHANGED vars

Next ==
    \/ \E account \in AccountIds :
        \E region \in ValidRegions :
            \E suppliedSnapshot \in SnapshotIds : StartValid(account, region, suppliedSnapshot)
    \/ NormalizeValid
    \/ \E suppliedSnapshot \in SnapshotIds : StartUnknown(suppliedSnapshot)
    \/ StartFailure
    \/ \E suppliedSnapshot \in SnapshotIds : StartRecovery(suppliedSnapshot)
    \/ ReadValid
    \/ FinishValid
    \/ ReadUnknown
    \/ ReadFailurePartial
    \/ FailQuery
    \/ FinishUnknown
    \/ Cancel
    \/ TerminalStutter

Spec == Init /\ [][Next]_vars

ValidRow(row) ==
    /\ row.id \in ResourceIds
    /\ row.idAccount \in AccountIds
    /\ row.name = "shared"
    /\ row.kind = "instance"
    /\ row.kindValue = "instance"
    /\ row.schema = "instance-schema"
    /\ row.scope \in ValidRegions
    /\ row.tags \in TagObservations
    /\ row.recordsComplete \in BOOLEAN
    /\ row.historyPresent \in BOOLEAN
    /\ row.historyFirstSeen \in EvidenceTimes
    /\ row.historyLastChanged \in EvidenceTimes
    /\ row.recordHash \in {"hash-r1", "hash-r2"}
    /\ row.historyContentHash \in {"hash-r1", "hash-r2", "stale-hash"}
    /\ row.historyHashMatches \in BOOLEAN
    /\ row.historyHashMatches = (row.recordHash = row.historyContentHash)
    /\ row.historyProvenance \in BOOLEAN
    /\ row.tagProvenance \in BOOLEAN
    /\ row.tagObservedAt \in EvidenceTimes
    /\ row.hasHistory \in BOOLEAN
    /\ row.confidence \in {"verified", "partial", "unknown"}
    /\ row.provenance \in {Absent} \cup SnapshotIds
    /\ row.sourceSnapshot \in SnapshotIds

UnknownRowType(row) ==
    /\ row.id = "r3"
    /\ row.idAccount = CoreAccount
    /\ row.name \in {Absent, "mystery"}
    /\ row.kind = "unknown"
    /\ row.kindValue \in {"vendor::new::resource", "instance"}
    /\ row.schema \in {Absent, "instance-schema"}
    /\ row.scope \in ValidRegions
    /\ row.tags \in TagObservations
    /\ row.recordsComplete \in BOOLEAN
    /\ row.historyPresent \in BOOLEAN
    /\ row.historyFirstSeen \in EvidenceTimes
    /\ row.historyLastChanged \in EvidenceTimes
    /\ row.recordHash = "hash-r3"
    /\ row.historyContentHash = "hash-r3"
    /\ row.historyHashMatches = TRUE
    /\ row.historyProvenance \in BOOLEAN
    /\ row.tagProvenance \in BOOLEAN
    /\ row.tagObservedAt \in EvidenceTimes
    /\ row.hasHistory \in BOOLEAN
    /\ row.confidence \in {"verified", "partial", "unknown"}
    /\ row.provenance \in {Absent} \cup SnapshotIds
    /\ row.sourceSnapshot \in SnapshotIds

TypedRow(row) == ValidRow(row) \/ UnknownRowType(row)

TypeOK ==
    /\ phase \in Phases
    /\ mode \in Modes
    /\ cursor \in 0..2
    /\ ProjectionMode \in ProjectionModes
    /\ RegionPolicy \in RegionPolicies
    /\ working \in Seq(ProjectedRows)
    /\ published \in Seq(ProjectedRows)
    /\ sourceRows \subseteq ResourceRecords
    /\ \A row \in sourceRows \cup SeqSet(working) \cup SeqSet(published) : TypedRow(row)
    /\ result \in Results
    /\ inputAccount \in {"none"} \cup AccountIds
    /\ inputRegion \in Regions
    /\ queryAccount \in {"none"} \cup AccountIds
    /\ queryRegion \in Regions
    /\ coverage \in {"none"} \cup CoverageStates
    /\ snapshotFinishedAt \in {0, 1, 3}
    /\ snapshot \in {"none"} \cup SnapshotIds
    /\ sourceSnapshot \in {"none"} \cup SnapshotIds
    /\ previousSnapshot \in {"none"} \cup SnapshotIds
    /\ queryCount \in 0..3
    /\ successfulEver \in BOOLEAN
    /\ unknownEver \in BOOLEAN
    /\ recovered \in BOOLEAN

QueryBounded ==
    /\ cursor <= 2
    /\ Len(working) <= 2
    /\ Len(published) <= 2
    /\ queryCount <= 3



CoverageTracksScope ==
    result = "success" => coverage = ScopeCoverageFor(queryAccount, queryRegion)

EmptyScopeCoveragePreserved ==
    result = "success" /\ mode = "valid" /\ queryAccount = EmptyAccount =>
        /\ sourceRows = {}
        /\ published = <<>>
        /\ ExpectedScopeCount(queryAccount, queryRegion) = 1
        /\ FoundScopeCount(queryAccount, queryRegion) = 1
        /\ CoverageComplete(queryAccount, queryRegion)
        /\ SweepFinished(queryAccount, queryRegion)
        /\ RecordsComplete(queryAccount, queryRegion)
        /\ coverage = "complete"

DistinctIdentityPreserved ==
    result = "success" /\ mode = "valid" /\ queryAccount = CoreAccount /\ queryRegion \in ResourceRegions =>
        /\ Len(published) = 2
        /\ Cardinality(sourceRows) = 2
        /\ published[1].idAccount = published[2].idAccount
        /\ published[1].id # published[2].id
        /\ published[1].name = published[2].name
        /\ published[1].kind = published[2].kind
        /\ published[1].scope = published[2].scope

TagMappingPreserved ==
    result = "success" /\ mode = "valid" =>
        \A index \in 1..Len(published) :
            LET sourceRow == CHOOSE row \in sourceRows : row.id = published[index].id
                tagsIncluded == TagWithinCutoff(sourceRow, snapshotFinishedAt)
                expectedTags == IF (ProjectionMode = "ignore-tag-cutoff")
                                THEN sourceRow.tags
                                ELSE IF tagsIncluded THEN sourceRow.tags ELSE TagUnavailable
            IN published[index].tags = expectedTags

EvidenceCutoffRespected ==
    result = "success" =>
        \A index \in 1..Len(published) :
            LET row == published[index]
                sourceRow == CHOOSE candidate \in sourceRows : candidate.id = row.id
                historyIncluded == HistoryEvidenceIncluded(sourceRow, snapshotFinishedAt)
                tagsIncluded == TagWithinCutoff(sourceRow, snapshotFinishedAt)
            IN /\ row.hasHistory = historyIncluded
               /\ row.historyProvenance = historyIncluded
               /\ row.tagProvenance = tagsIncluded
               /\ row.tags = IF tagsIncluded THEN sourceRow.tags ELSE TagUnavailable
               /\ row.provenance = IF historyIncluded \/ tagsIncluded THEN sourceSnapshot ELSE Absent
               /\ (row.confidence = "verified" => historyIncluded /\ row.recordsComplete)

AsOfResourceDataPreserved ==
    result = "success" /\ mode = "valid" =>
        \A index \in 1..Len(published) :
            LET sourceRow == CHOOSE row \in sourceRows : row.id = published[index].id
            IN published[index].tags =
                IF TagWithinCutoff(sourceRow, snapshotFinishedAt)
                THEN sourceRow.tags ELSE TagUnavailable

EvidenceMetadataPreserved ==
    result = "success" =>
        \A index \in 1..Len(published) :
            LET sourceRow == CHOOSE row \in sourceRows : row.id = published[index].id
                historyIncluded == HistoryEvidenceIncluded(sourceRow, snapshotFinishedAt)
                tagsIncluded == TagWithinCutoff(sourceRow, snapshotFinishedAt)
            IN /\ published[index].recordsComplete = sourceRow.recordsComplete
               /\ published[index].historyFirstSeen = sourceRow.historyFirstSeen
               /\ published[index].historyLastChanged = sourceRow.historyLastChanged
               /\ published[index].recordHash = sourceRow.recordHash
               /\ published[index].historyContentHash = sourceRow.historyContentHash
               /\ published[index].historyHashMatches = sourceRow.historyHashMatches
               /\ published[index].historyProvenance = historyIncluded
               /\ published[index].tagProvenance = tagsIncluded
               /\ published[index].tagObservedAt = sourceRow.tagObservedAt
               /\ published[index].sourceSnapshot = sourceRow.sourceSnapshot
               /\ published[index].hasHistory = historyIncluded
               /\ published[index].provenance = IF historyIncluded \/ tagsIncluded THEN sourceSnapshot ELSE Absent

HashMismatchEvidenceRejected ==
    result = "success" =>
        \A row \in SeqSet(published) :
            row.historyHashMatches \/ (~row.hasHistory /\ row.confidence # "verified")

HashMismatchNotTrusted ==
    result = "success" =>
        \A row \in SeqSet(published) :
            (row.kind = "instance" /\ ~row.historyHashMatches) =>
                ~row.hasHistory /\ ~row.historyProvenance /\ row.confidence # "verified"

HashMismatchConfidenceSafe ==
    result = "success" =>
        \A row \in SeqSet(published) :
            (row.kind = "instance" /\ row.recordsComplete /\ ~row.historyHashMatches) =>
                row.confidence = "unknown"

ObservationHashEvidencePreserved ==
    result = "success" =>
        \A index \in 1..Len(published) :
            LET row == published[index]
                sourceRow == CHOOSE candidate \in sourceRows : candidate.id = row.id
                historyIncluded == HistoryEvidenceIncluded(sourceRow, snapshotFinishedAt)
                tagsIncluded == TagWithinCutoff(sourceRow, snapshotFinishedAt)
            IN /\ row.recordHash = sourceRow.recordHash
               /\ row.historyContentHash = sourceRow.historyContentHash
               /\ row.historyHashMatches = sourceRow.historyHashMatches
               /\ row.hasHistory = historyIncluded
               /\ row.historyProvenance = historyIncluded
               /\ row.tagProvenance = tagsIncluded
               /\ row.confidence = ProjectedConfidence(row.kind, row.recordsComplete, historyIncluded, row.historyHashMatches)
               /\ row.provenance = IF historyIncluded \/ tagsIncluded THEN sourceSnapshot ELSE Absent


ConfidenceTracksEvidence ==
    result = "success" =>
        \A row \in SeqSet(published) :
            /\ (row.kind = "unknown" => row.confidence = "unknown")
            /\ (row.kind = "instance" /\ ~row.recordsComplete => row.confidence = "partial")
            /\ (row.kind = "instance" /\ row.recordsComplete /\ row.hasHistory /\ row.historyHashMatches => row.confidence = "verified")
            /\ (row.kind = "instance" /\ row.recordsComplete /\ (~row.hasHistory \/ ~row.historyHashMatches) => row.confidence = "unknown")

UnknownKindUnfabricated ==
    result = "success" /\ mode = "unknown" =>
        /\ Len(published) = 1
        /\ LET sourceRow == CHOOSE candidate \in sourceRows : candidate.id = "r3"
               outputRow == published[1]
           IN /\ outputRow.kind = "unknown"
              /\ outputRow.kindValue = sourceRow.kindValue
              /\ outputRow.name = Absent
              /\ outputRow.schema = Absent
              /\ outputRow.idAccount = sourceRow.idAccount
              /\ outputRow.scope = queryRegion

NotFabricatedUnknownFields ==
    result = "success" /\ mode = "unknown" =>
        /\ Len(published) = 1
        /\ LET sourceRow == CHOOSE candidate \in sourceRows : candidate.id = "r3"
               outputRow == published[1]
           IN /\ outputRow.kind = "unknown"
              /\ outputRow.kindValue = sourceRow.kindValue
              /\ outputRow.name = Absent
              /\ outputRow.schema = Absent
              /\ outputRow.tags = IF TagWithinCutoff(sourceRow, snapshotFinishedAt)
                                  THEN sourceRow.tags ELSE TagUnavailable

UnknownFabricationReached ==
    /\ result = "success"
    /\ mode = "unknown"
    /\ Len(published) = 1
    /\ LET sourceRow == CHOOSE candidate \in sourceRows : candidate.id = "r3"
           outputRow == published[1]
       IN /\ outputRow.kind = "unknown"
          /\ (outputRow.kindValue # sourceRow.kindValue
              \/ outputRow.name # sourceRow.name
              \/ outputRow.schema # sourceRow.schema
              \/ outputRow.tags # (IF TagWithinCutoff(sourceRow, snapshotFinishedAt)
                                  THEN sourceRow.tags ELSE TagUnavailable))

NotReachedUnknownFabrication == ~UnknownFabricationReached


UnknownKindProjectionSafe ==
    result = "success" /\ mode = "unknown" =>
        /\ Len(published) = 1
        /\ published[1].kind = "unknown"
        /\ published[1].confidence = "unknown"
        /\ published[1].kindValue = "vendor::new::resource"
        /\ published[1].name = Absent
        /\ published[1].schema = Absent

UnknownKindTagEvidencePreserved ==
    result = "success" /\ mode = "unknown" =>
        /\ Len(published) = 1
        /\ LET sourceRow == CHOOSE row \in sourceRows : row.id = "r3"
               outputRow == published[1]
               tagsIncluded == TagWithinCutoff(sourceRow, snapshotFinishedAt)
           IN /\ outputRow.tags = IF tagsIncluded THEN sourceRow.tags ELSE TagUnavailable
              /\ outputRow.tagProvenance = tagsIncluded
              /\ outputRow.provenance = IF tagsIncluded THEN sourceSnapshot ELSE Absent

NoUnverifiedSuccess ==
    result = "success" =>
        \A row \in SeqSet(published) :
            row.confidence = "verified" =>
                row.kind = "instance" /\ row.recordsComplete /\ row.hasHistory /\ row.historyHashMatches

MissingHistoryCannotBeVerified ==
    result = "success" =>
        \A row \in SeqSet(published) :
            row.kind = "instance" /\ ~row.hasHistory => row.confidence # "verified"

PartialEvidenceTracksHistory ==
    result = "success" =>
        \A row \in SeqSet(published) :
            row.kind = "instance" /\ ~row.recordsComplete =>
                row.confidence = "partial" /\ (row.hasHistory => row.historyHashMatches /\ row.historyProvenance)


UnknownKindQuerySucceeds ==
    result = "success" /\ mode = "unknown" =>
        /\ phase = "success"
        /\ queryCount = 2
        /\ previousSnapshot \in SnapshotIds
        /\ Len(published) = 1
        /\ published[1].id = "r3"
        /\ published[1].kind = "unknown"
        /\ published[1].kindValue = "vendor::new::resource"
        /\ published[1].name = Absent
        /\ published[1].schema = Absent
        /\ published[1].scope = queryRegion
        /\ published[1].tags =
            IF TagObservedAt("r3", snapshot) <= snapshotFinishedAt
            THEN ObservedTags(SnapshotTags("r3", snapshot))
            ELSE TagUnavailable
        /\ published[1].confidence = "unknown"
        /\ published[1].provenance =
            IF TagObservedAt("r3", snapshot) <= snapshotFinishedAt THEN sourceSnapshot ELSE Absent

AtomicCurrentResult ==
    /\ (result = "none" => phase = "idle" /\ published = <<>>)
    /\ (result = "pending" => phase \in {"normalizing", "reading"} /\ published = <<>>)
    /\ (result = "success" => phase = "success" /\ Len(published) = Cardinality(sourceRows) /\ working = published)
    /\ (result = "error" => phase = "failed")
    /\ (result = "cancelled" => phase = "cancelled" /\ published = <<>> /\ working = <<>>)

SourceCatalogSelection ==
    phase \in {"reading", "success"} =>
        /\ snapshot \in SnapshotIds
        /\ sourceRows \subseteq SourceCatalog[snapshot]
        /\ \A row \in sourceRows : row.sourceSnapshot = sourceSnapshot
        /\ (mode = "valid" => sourceRows = ValidSourceRows(queryAccount, queryRegion, snapshot))
        /\ (mode = "unknown" => sourceRows = UnknownSourceRows(queryAccount, queryRegion, snapshot))
        /\ (mode = "failure" => sourceRows = ValidSourceRows(queryAccount, queryRegion, snapshot))

QueryRowsFromSource ==
    \A row \in SeqSet(working) \cup SeqSet(published) :
        \E sourceRow \in sourceRows :
            /\ row.id = sourceRow.id
            /\ row.idAccount = sourceRow.idAccount
            /\ row.kind = sourceRow.kind
            /\ row.scope = sourceRow.scope
            /\ row.name = sourceRow.name
            /\ row.schema = sourceRow.schema
            /\ row.kindValue = sourceRow.kindValue
            /\ row.sourceSnapshot = sourceRow.sourceSnapshot
            /\ row.recordsComplete = sourceRow.recordsComplete
            /\ row.historyPresent = sourceRow.historyPresent
            /\ row.historyFirstSeen = sourceRow.historyFirstSeen
            /\ row.historyLastChanged = sourceRow.historyLastChanged
            /\ row.recordHash = sourceRow.recordHash
            /\ row.historyContentHash = sourceRow.historyContentHash
            /\ row.historyHashMatches = sourceRow.historyHashMatches
            /\ row.tagObservedAt = sourceRow.tagObservedAt

AsOfSnapshotSelection ==
    phase \in {"reading", "success"} =>
        /\ snapshot \in SnapshotIds
        /\ sourceSnapshot = snapshot

QueryInputSnapshotCutoff ==
    phase \in {"reading", "success"} =>
        /\ snapshot \in SnapshotIds
        /\ snapshotFinishedAt = SnapshotTime[snapshot]

SnapshotProvenance ==
    phase \in {"reading", "success"} =>
        /\ sourceSnapshot \in SnapshotIds
        /\ snapshot = sourceSnapshot
        /\ \A row \in SeqSet(working) \cup SeqSet(published) :
            /\ row.sourceSnapshot = sourceSnapshot
            /\ row.provenance = IF row.hasHistory \/ row.tags.available THEN sourceSnapshot ELSE Absent

GlobalRegionStable ==
    phase \in {"reading", "success"} /\ inputRegion = "global" => queryRegion = "global"

RegionRequestPreserved ==
    phase \in {"reading", "success"} /\ inputRegion = "us-east-1" => queryRegion = "us-east-1"

ScopeMatchesQuery ==
    /\ ((phase = "reading" /\ mode \in {"valid", "unknown", "failure"}) =>
        \A row \in SeqSet(working) : row.idAccount = queryAccount /\ row.scope = queryRegion)
    /\ (result = "success" =>
        \A row \in SeqSet(published) : row.idAccount = queryAccount /\ row.scope = queryRegion)

RecoveredAfterUnknown ==
    recovered =>
        /\ result = "success"
        /\ phase = "success"
        /\ mode = "valid"
        /\ queryCount = 3
        /\ successfulEver
        /\ unknownEver
        /\ SeqSet(published) = ReturnedRows(sourceRows, snapshotFinishedAt)

FailureHasNoStaleResult ==
    result = "error" =>
        /\ phase = "failed"
        /\ mode = "failure"
        /\ queryCount = 2
        /\ successfulEver
        /\ cursor = 1
        /\ working = <<>>
        /\ published = <<>>

ReachedHappy ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = CoreAccount
    /\ queryCount = 1
    /\ successfulEver
    /\ snapshotFinishedAt = 3
    /\ sourceSnapshot = "snapshot-2"
    /\ snapshot = sourceSnapshot
    /\ Cardinality(sourceRows) = 2
    /\ SeqSet(published) = ReturnedRows(sourceRows, snapshotFinishedAt)
    /\ published[1].id # published[2].id
    /\ published[1].name = published[2].name
    /\ published[1].tags = ObservedTags({"prod"})
    /\ published[2].tags = ObservedTags({"test"})
    /\ published[1].confidence = "verified"
    /\ published[2].confidence = "unknown"
    /\ ~published[2].hasHistory
    /\ published[2].provenance = "snapshot-2"
    /\ ConfidenceTracksEvidence
    /\ EvidenceCutoffRespected
    /\ MissingHistoryCannotBeVerified
    /\ NoUnverifiedSuccess

ReachedUncertainSuccess ==
    ReachedHappy
    /\ published[2].recordsComplete
    /\ ~published[2].hasHistory
    /\ published[2].confidence = "unknown"
    /\ published[2].provenance = "snapshot-2"

ReachedUnknownKindSuccess ==
    /\ successfulEver
    /\ queryAccount = CoreAccount
    /\ unknownEver
    /\ queryCount = 2
    /\ mode = "unknown"
    /\ result = "success"
    /\ phase = "success"
    /\ previousSnapshot = "snapshot-1"
    /\ snapshotFinishedAt = 3
    /\ snapshot = "snapshot-2"
    /\ sourceSnapshot = "snapshot-2"
    /\ SeqSet(published) = ReturnedRows(sourceRows, snapshotFinishedAt)
    /\ Len(published) = 1
    /\ published[1].kind = "unknown"
    /\ published[1].kindValue = "vendor::new::resource"
    /\ published[1].name = Absent
    /\ published[1].schema = Absent
    /\ published[1].scope = queryRegion
    /\ published[1].tags = ObservedTags({"test"})
    /\ published[1].confidence = "unknown"
    /\ published[1].provenance = "snapshot-2"
    /\ UnknownKindUnfabricated
    /\ UnknownKindTagEvidencePreserved
    /\ UnknownKindQuerySucceeds

ReachedMissingHistorySuccess ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = PartialAccount
    /\ queryRegion = "global"
    /\ Cardinality(sourceRows) = 1
    /\ Len(published) = 1
    /\ published[1].id = "r1"
    /\ published[1].recordsComplete
    /\ ~published[1].hasHistory
    /\ published[1].confidence = "unknown"
    /\ published[1].provenance = sourceSnapshot
    /\ MissingHistoryCannotBeVerified

ReachedPartialEvidenceWithHistory ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = CoreAccount
    /\ snapshotFinishedAt = 1
    /\ snapshot = "snapshot-1"
    /\ Len(published) = 2
    /\ published[2].id = "r2"
    /\ ~published[2].recordsComplete
    /\ published[2].hasHistory
    /\ published[2].tags = TagUnavailable
    /\ published[2].confidence = "partial"
    /\ published[2].provenance = "snapshot-1"
    /\ PartialEvidenceTracksHistory

ReachedFailureRecovery ==
    /\ result = "success"
    /\ phase = "success"
    /\ mode = "valid"
    /\ queryCount = 3
    /\ successfulEver
    /\ snapshot \in SnapshotIds
    /\ sourceSnapshot = snapshot
    /\ previousSnapshot = "snapshot-2"
    /\ published = working
    /\ Len(published) > 0
    /\ SeqSet(published) = ReturnedRows(sourceRows, snapshotFinishedAt)

ReachedFailure ==
    /\ result = "error"
    /\ phase = "failed"
    /\ mode = "failure"
    /\ queryCount = 2
    /\ successfulEver
    /\ cursor = 1
    /\ working = <<>>
    /\ published = <<>>
    /\ snapshot = "snapshot-2"
    /\ sourceSnapshot = snapshot

ReachedEdge ==
    /\ recovered
    /\ result = "success"
    /\ queryAccount = CoreAccount
    /\ mode = "valid"
    /\ inputRegion = "global"
    /\ queryRegion = "global"
    /\ snapshotFinishedAt = 3
    /\ queryCount = 3
    /\ sourceSnapshot = "snapshot-2"
    /\ snapshot = sourceSnapshot
    /\ SeqSet(published) = ReturnedRows(sourceRows, snapshotFinishedAt)
    /\ published[1].scope = "global"
    /\ published[2].scope = "global"

ReachedAsOfDataContrast ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = CoreAccount
    /\ snapshotFinishedAt = 1
    /\ snapshot = "snapshot-1"
    /\ sourceSnapshot = "snapshot-1"
    /\ Len(published) = 2
    /\ published[1].id = "r1"
    /\ published[1].tags = ObservedTags({"test"})
    /\ published[1].historyLastChanged = 2
    /\ ~published[1].hasHistory
    /\ published[1].confidence = "unknown"
    /\ published[1].provenance = "snapshot-1"
    /\ published[2].id = "r2"
    /\ published[2].tags = TagUnavailable
    /\ published[2].tagObservedAt = 2
    /\ published[2].recordsComplete = FALSE
    /\ published[2].hasHistory
    /\ published[2].confidence = "partial"
    /\ published[2].provenance = "snapshot-1"
    /\ EvidenceCutoffRespected

ReachedWrongAsOfData ==
    /\ result = "success"
    /\ mode = "valid"
    /\ snapshotFinishedAt = 1
    /\ snapshot = "snapshot-1"
    /\ Len(published) = 2
    /\ published[1].id = "r1"
    /\ published[1].tags = ObservedTags({"test"})
    /\ published[2].id = "r2"
    /\ published[2].tags = ObservedTags({"prod"})
    /\ published[2].tagObservedAt = 2
    /\ ~TagWithinCutoff(CHOOSE row \in sourceRows : row.id = "r2", snapshotFinishedAt)

ReachedEvidenceCutoff ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = CoreAccount
    /\ snapshotFinishedAt = 1
    /\ snapshot = "snapshot-1"
    /\ Len(published) = 2
    /\ LET sourceRow == CHOOSE row \in sourceRows : row.id = "r1"
           outputRow == published[1]
       IN /\ sourceRow.historyPresent
          /\ sourceRow.historyFirstSeen <= snapshotFinishedAt
          /\ sourceRow.historyLastChanged > snapshotFinishedAt
          /\ outputRow.id = sourceRow.id
          /\ outputRow.hasHistory
          /\ outputRow.confidence = "verified"
          /\ outputRow.provenance = sourceSnapshot

ReachedEmptyValidScope ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = EmptyAccount
    /\ queryRegion = "global"
    /\ ExpectedScopeCount(queryAccount, queryRegion) = 1
    /\ FoundScopeCount(queryAccount, queryRegion) = 1
    /\ CoverageComplete(queryAccount, queryRegion) = TRUE
    /\ SweepFinished(queryAccount, queryRegion) = TRUE
    /\ RecordsComplete(queryAccount, queryRegion) = TRUE
    /\ sourceRows = {}
    /\ published = <<>>
    /\ coverage = "complete"

ReachedPartialScopeCoverage ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = PartialAccount
    /\ queryRegion = "global"
    /\ CoverageEntriesComplete(queryAccount, queryRegion) = FALSE
    /\ SweepComplete(queryAccount, queryRegion) = FALSE
    /\ Cardinality(sourceRows) = 1
    /\ Len(published) = 1
    /\ coverage = "partial"
NotReachedPartialScopeCoverage == ~ReachedPartialScopeCoverage

NotReachedConfidenceEvidence == ~ConfidenceTracksEvidence
HashMismatchRejectedWitness ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = CoreAccount
    /\ queryRegion = "global"
    /\ snapshot = "snapshot-2"
    /\ \E row \in SeqSet(published) :
        /\ row.id = "r2"
        /\ row.kind = "instance"
        /\ row.historyPresent = TRUE
        /\ row.historyFirstSeen <= snapshotFinishedAt
        /\ row.historyLastChanged <= snapshotFinishedAt
        /\ row.recordHash = "hash-r2"
        /\ row.historyContentHash = "stale-hash"
        /\ row.historyHashMatches = FALSE
        /\ ~row.hasHistory
        /\ ~row.historyProvenance
        /\ row.confidence = "unknown"
        /\ row.tagProvenance
        /\ row.provenance = sourceSnapshot

NotReachedHashMismatchHandling == ~HashMismatchRejectedWitness
NotReachedEvidenceCutoff == ~ReachedEvidenceCutoff

ReachedZeroExpectedScope ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = OutsideAccount
    /\ queryRegion = "global"
    /\ ExpectedScopeCount(queryAccount, queryRegion) = 0
    /\ FoundScopeCount(queryAccount, queryRegion) = 0
    /\ sourceRows = {}
    /\ published = <<>>
    /\ coverage = "uncovered"
NotReachedZeroExpectedScope == ~ReachedZeroExpectedScope

ReachedUncoveredByMissingEntries ==
    /\ result = "success"
    /\ mode = "valid"
    /\ queryAccount = UncoveredAccount
    /\ queryRegion = "global"
    /\ ExpectedScopeCount(queryAccount, queryRegion) = 1
    /\ FoundScopeCount(queryAccount, queryRegion) = 0
    /\ CoverageComplete(queryAccount, queryRegion) = FALSE
    /\ sourceRows = {}
    /\ published = <<>>
    /\ coverage = "uncovered"

NotReachedEmptyValidScope == ~ReachedEmptyValidScope
NotReachedUncoveredByMissingEntries == ~ReachedUncoveredByMissingEntries
NotReachedAsOfResourceData == ~AsOfResourceDataPreserved

UnknownWithObservedTagEvidence ==
    /\ result = "success"
    /\ mode = "unknown"
    /\ snapshot = "snapshot-2"
    /\ snapshotFinishedAt = SnapshotTime[snapshot]
    /\ Len(published) = 1
    /\ LET sourceRow == CHOOSE row \in sourceRows : row.id = "r3"
           outputRow == published[1]
       IN /\ outputRow.kind = "unknown"
          /\ outputRow.kindValue = "vendor::new::resource"
          /\ outputRow.name = Absent
          /\ outputRow.schema = Absent
          /\ TagWithinCutoff(sourceRow, snapshotFinishedAt)
          /\ outputRow.tags = sourceRow.tags
          /\ outputRow.provenance = sourceSnapshot

UnknownWithEmptyObservedTags ==
    /\ result = "success"
    /\ mode = "unknown"
    /\ snapshot = "snapshot-1"
    /\ snapshotFinishedAt = SnapshotTime[snapshot]
    /\ Len(published) = 1
    /\ LET sourceRow == CHOOSE row \in sourceRows : row.id = "r3"
           outputRow == published[1]
       IN /\ outputRow.kind = "unknown"
          /\ outputRow.kindValue = "vendor::new::resource"
          /\ outputRow.name = Absent
          /\ outputRow.schema = Absent
          /\ TagWithinCutoff(sourceRow, snapshotFinishedAt)
          /\ sourceRow.tags = ObservedTags({})
          /\ outputRow.tags = ObservedTags({})
          /\ outputRow.provenance = sourceSnapshot

NotReachedWrongAsOfData == ~ReachedWrongAsOfData
NotReachedUnknownKindTagEvidence == ~UnknownKindTagEvidencePreserved
NotReachedUnknownWithObservedTagEvidence == ~UnknownWithObservedTagEvidence
NotReachedUnknownWithEmptyObservedTags == ~UnknownWithEmptyObservedTags
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedFailureRecovery == ~ReachedFailureRecovery
NotReachedEdge == ~ReachedEdge
NotReachedAsOfDataContrast == ~ReachedAsOfDataContrast
NotReachedUnknownWitness == ~ReachedUnknownKindSuccess
NotReachedMissingHistoryWitness == ~ReachedMissingHistorySuccess
NotReachedPartialEvidenceWitness == ~ReachedPartialEvidenceWithHistory
NotReachedUncertainSuccess == ~ReachedUncertainSuccess

====
