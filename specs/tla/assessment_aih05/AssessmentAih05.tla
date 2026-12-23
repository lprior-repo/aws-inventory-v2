---------------- MODULE AssessmentAih05 ----------------
EXTENDS FiniteSets, Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "adverse", "edge", "recovery", "between", "lookup-absent", "lookup-present", "enumeration"}
SnapshotIds == {1, 2, 3, 4}
SelectedIds == {1, 2, 3}
EnumerationIds == {1, 2, 3}
SnapshotTime == [id \in SnapshotIds |->
  IF Scenario = "enumeration" /\ id = 1 THEN 200
  ELSE IF Scenario = "enumeration" /\ id = 2 THEN 100
  ELSE IF id = 1 THEN 100 ELSE IF id = 2 THEN 200 ELSE IF id = 3 THEN 200 ELSE 250]
OffsetMs == 1000
RetentionUtcMs == 100
RetentionLocalMs == RetentionUtcMs + OffsetMs
LatestLocalMs == 1200
BetweenLocalMs == 1150
IndexRecord == [kind |-> "indexed", ids |-> SelectedIds,
                timezoneOffsetMs |-> OffsetMs, retentionStartUtcMs |-> RetentionUtcMs,
                digests |-> [id \in SnapshotIds |-> IF id \in SelectedIds THEN <<"sha256", id>> ELSE <<"none">>],
                codecs |-> [id \in SnapshotIds |-> IF id \in SelectedIds THEN "cbor" ELSE "none"],
                identity |-> <<"aws", "catalog-v1">>]
NoIndex == [kind |-> "none", ids |-> {},
            timezoneOffsetMs |-> 0, retentionStartUtcMs |-> 0,
            digests |-> [id \in SnapshotIds |-> <<"none">>],
            codecs |-> [id \in SnapshotIds |-> "none"],
            identity |-> <<>>]
NoResult == [kind |-> "none", id |-> 0, reason |-> "none"]
Accepted == [kind |-> "accepted", id |-> 0, reason |-> "none"]
AsOf(id) == [kind |-> "as-of", id |-> id, reason |-> "none"]
QueryRejected(reason) == [kind |-> "query-rejected", id |-> 0, reason |-> reason]

VARIABLES indexRecord, buildStatus, digestOK, visibleResult, queryLocalMs,
          sawConsumerReject, sawConsumerSuccess, lastConsumerReadValid,
          metadataCursor, metadataSeen, exactLookupId, exactLookupResult
vars == <<indexRecord, buildStatus, digestOK, visibleResult, queryLocalMs,
          sawConsumerReject, sawConsumerSuccess, lastConsumerReadValid,
          metadataCursor, metadataSeen, exactLookupId, exactLookupResult>>

SnapshotValid(id) == digestOK[id]
Candidates(localMs) ==
  {id \in IndexRecord.ids : SnapshotTime[id] >= IndexRecord.retentionStartUtcMs
    /\ SnapshotTime[id] <= localMs - IndexRecord.timezoneOffsetMs}
BestSnapshot(localMs) ==
  IF Candidates(localMs) = {}
  THEN 0
  ELSE CHOOSE id \in Candidates(localMs):
    \A other \in Candidates(localMs):
      SnapshotTime[other] < SnapshotTime[id]
        \/ (SnapshotTime[other] = SnapshotTime[id] /\ other <= id)

Init ==
  /\ Scenario \in Scenarios
  /\ indexRecord = NoIndex
  /\ buildStatus = "unbuilt"
  /\ digestOK = [id \in SnapshotIds |-> TRUE]
  /\ visibleResult = NoResult
  /\ queryLocalMs = -1
  /\ sawConsumerReject = FALSE
  /\ sawConsumerSuccess = FALSE
  /\ lastConsumerReadValid = FALSE
  /\ metadataCursor = 0
  /\ metadataSeen = <<>>
  /\ exactLookupId = IF Scenario = "lookup-absent" THEN 4 ELSE 3
  /\ exactLookupResult = [kind |-> "none", id |-> 0, reason |-> "none"]

BuildSelectedIndex ==
  /\ indexRecord = NoIndex
  /\ buildStatus = "unbuilt"
  /\ \A id \in SelectedIds: SnapshotValid(id)
  /\ indexRecord' = IndexRecord
  /\ buildStatus' = "accepted"
  /\ visibleResult' = Accepted
  /\ lastConsumerReadValid' = FALSE
  /\ metadataCursor' = 0
  /\ metadataSeen' = <<>>
  /\ exactLookupId' = IF Scenario = "lookup-absent" THEN 4 ELSE 3
  /\ exactLookupResult' = [kind |-> "none", id |-> 0, reason |-> "none"]
  /\ UNCHANGED <<digestOK, queryLocalMs, sawConsumerReject, sawConsumerSuccess>>

EnumerateMetadata ==
  /\ Scenario = "enumeration"
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ metadataCursor < Cardinality(EnumerationIds)
  /\ LET id == CHOOSE candidate \in EnumerationIds:
       Cardinality({seen \in EnumerationIds : SnapshotTime[seen] < SnapshotTime[candidate]
        \/ (SnapshotTime[seen] = SnapshotTime[candidate] /\ seen <= candidate)}) = metadataCursor + 1
     IN /\ metadataSeen' = Append(metadataSeen, <<id, SnapshotTime[id]>>)
        /\ metadataCursor' = metadataCursor + 1
  /\ UNCHANGED <<indexRecord, buildStatus, digestOK, visibleResult, queryLocalMs,
                 sawConsumerReject, sawConsumerSuccess, lastConsumerReadValid,
                 exactLookupId, exactLookupResult>>

LookupAdverseId ==
  /\ Scenario = "lookup-absent"
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ exactLookupResult.kind = "none"
  /\ exactLookupId = 4
  /\ exactLookupResult' = [kind |-> "absent", id |-> 0, reason |-> "none"]
  /\ UNCHANGED <<indexRecord, buildStatus, digestOK, visibleResult, queryLocalMs,
                 sawConsumerReject, sawConsumerSuccess, lastConsumerReadValid,
                 metadataCursor, metadataSeen, exactLookupId>>

LookupExactId ==
  /\ Scenario = "lookup-present"
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ exactLookupResult.kind = "none"
  /\ exactLookupId \in indexRecord.ids
  /\ exactLookupResult' = [kind |-> "found", id |-> exactLookupId, reason |-> "none"]
  /\ UNCHANGED <<indexRecord, buildStatus, digestOK, visibleResult, queryLocalMs,
                 sawConsumerReject, sawConsumerSuccess, lastConsumerReadValid,
                 metadataCursor, metadataSeen, exactLookupId>>

QueryLatest ==
  /\ Scenario \in {"happy", "adverse", "recovery"}
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ visibleResult.kind \in {"accepted", "query-rejected"}
  /\ BestSnapshot(LatestLocalMs) # 0
  /\ queryLocalMs' = LatestLocalMs
  /\ IF SnapshotValid(BestSnapshot(LatestLocalMs))
       THEN /\ visibleResult' = AsOf(BestSnapshot(LatestLocalMs))
            /\ sawConsumerSuccess' = TRUE
            /\ sawConsumerReject' = sawConsumerReject
            /\ lastConsumerReadValid' = TRUE
       ELSE /\ visibleResult' = QueryRejected("selected-file-digest")
            /\ sawConsumerReject' = TRUE
            /\ sawConsumerSuccess' = sawConsumerSuccess
            /\ lastConsumerReadValid' = FALSE
  /\ UNCHANGED <<indexRecord, buildStatus, digestOK, metadataCursor, metadataSeen,
                 exactLookupId, exactLookupResult>>

CorruptSelectedFile ==
  /\ Scenario \in {"adverse", "recovery"}
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ sawConsumerSuccess
  /\ visibleResult.kind = "as-of"
  /\ visibleResult.id = 3
  /\ digestOK[3]
  /\ digestOK' = [digestOK EXCEPT ![3] = FALSE]
  /\ visibleResult' = Accepted
  /\ lastConsumerReadValid' = FALSE
  /\ UNCHANGED <<indexRecord, buildStatus, queryLocalMs, sawConsumerReject,
                 sawConsumerSuccess, metadataCursor, metadataSeen,
                 exactLookupId, exactLookupResult>>

RejectCorruptConsumerRead ==
  /\ Scenario \in {"adverse", "recovery"}
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ visibleResult.kind = "accepted"
  /\ BestSnapshot(LatestLocalMs) = 3
  /\ ~digestOK[3]
  /\ visibleResult' = QueryRejected("selected-file-digest")
  /\ queryLocalMs' = LatestLocalMs
  /\ sawConsumerReject' = TRUE
  /\ lastConsumerReadValid' = FALSE
  /\ UNCHANGED <<indexRecord, buildStatus, digestOK, sawConsumerSuccess,
                 metadataCursor, metadataSeen, exactLookupId, exactLookupResult>>

RestoreIndexedFile ==
  /\ Scenario = "recovery"
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ visibleResult.kind = "query-rejected"
  /\ ~digestOK[3]
  /\ digestOK' = [digestOK EXCEPT ![3] = TRUE]
  /\ UNCHANGED <<indexRecord, buildStatus, visibleResult, queryLocalMs,
                sawConsumerReject, sawConsumerSuccess, lastConsumerReadValid,
                metadataCursor, metadataSeen, exactLookupId, exactLookupResult>>

QueryAfterRecovery ==
  /\ Scenario = "recovery"
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ visibleResult.kind = "query-rejected"
  /\ sawConsumerReject
  /\ SnapshotValid(BestSnapshot(LatestLocalMs))
  /\ visibleResult' = AsOf(BestSnapshot(LatestLocalMs))
  /\ queryLocalMs' = LatestLocalMs
  /\ sawConsumerSuccess' = TRUE
  /\ lastConsumerReadValid' = TRUE
  /\ UNCHANGED <<indexRecord, buildStatus, digestOK, sawConsumerReject,
                 metadataCursor, metadataSeen, exactLookupId, exactLookupResult>>

QueryBetweenSnapshots ==
  /\ Scenario = "between"
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ visibleResult.kind \in {"accepted", "query-rejected"}
  /\ SnapshotValid(1)
  /\ BetweenLocalMs - OffsetMs > SnapshotTime[1]
  /\ BetweenLocalMs - OffsetMs < SnapshotTime[2]
  /\ BestSnapshot(BetweenLocalMs) = 1
  /\ queryLocalMs' = BetweenLocalMs
  /\ visibleResult' = AsOf(BestSnapshot(BetweenLocalMs))
  /\ sawConsumerSuccess' = TRUE
  /\ lastConsumerReadValid' = TRUE
  /\ UNCHANGED <<indexRecord, buildStatus, digestOK, sawConsumerReject,
                 metadataCursor, metadataSeen, exactLookupId, exactLookupResult>>

QueryRetentionBoundary ==
  /\ Scenario \in {"happy", "edge"}
  /\ indexRecord = IndexRecord
  /\ buildStatus = "accepted"
  /\ SnapshotValid(1)
  /\ queryLocalMs' = RetentionLocalMs
  /\ visibleResult' = AsOf(1)
  /\ sawConsumerSuccess' = TRUE
  /\ lastConsumerReadValid' = TRUE
  /\ UNCHANGED <<indexRecord, buildStatus, digestOK, sawConsumerReject,
                 metadataCursor, metadataSeen, exactLookupId, exactLookupResult>>

Next == BuildSelectedIndex \/ EnumerateMetadata \/ LookupExactId \/ LookupAdverseId \/ QueryLatest \/
        CorruptSelectedFile \/ RejectCorruptConsumerRead \/ RestoreIndexedFile \/ QueryAfterRecovery \/
        QueryRetentionBoundary \/ QueryBetweenSnapshots \/ UNCHANGED vars
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ Scenario \in Scenarios
  /\ (indexRecord = NoIndex \/ indexRecord = IndexRecord)
  /\ (indexRecord.kind = "none" \/ indexRecord.kind = "indexed")
  /\ indexRecord.ids \in {NoIndex.ids, IndexRecord.ids}
  /\ indexRecord.digests \in {NoIndex.digests, IndexRecord.digests}
  /\ indexRecord.codecs \in {NoIndex.codecs, IndexRecord.codecs}
  /\ buildStatus \in {"unbuilt", "accepted"}
  /\ digestOK \in [SnapshotIds -> BOOLEAN]
  /\ lastConsumerReadValid \in BOOLEAN
  /\ visibleResult.kind \in {"none", "accepted", "as-of", "query-rejected"}
  /\ visibleResult.id \in {0} \cup SnapshotIds
  /\ queryLocalMs \in {-1, RetentionLocalMs, BetweenLocalMs, LatestLocalMs}
  /\ metadataCursor \in 0..Cardinality(EnumerationIds)
  /\ metadataSeen \in Seq(EnumerationIds \X {SnapshotTime[id] : id \in EnumerationIds})
  /\ exactLookupId \in SnapshotIds
  /\ exactLookupResult.kind \in {"none", "found", "absent"}
  /\ exactLookupResult.id \in {0} \cup SnapshotIds
  /\ (exactLookupResult.kind = "found" => exactLookupResult.id = exactLookupId)
  /\ sawConsumerReject \in BOOLEAN
  /\ sawConsumerSuccess \in BOOLEAN

IndexSelectionImmutable == indexRecord \in {NoIndex, IndexRecord}
MetadataEnumerationBounded ==
  /\ metadataCursor = Len(metadataSeen)
  /\ metadataCursor <= Cardinality(EnumerationIds)
  /\ metadataSeen = SubSeq(<< <<2, SnapshotTime[2]>>, <<1, SnapshotTime[1]>>, <<3, SnapshotTime[3]>> >>, 1, metadataCursor)
MetadataEnumerationExact ==
  metadataCursor = Cardinality(EnumerationIds) =>
    metadataSeen = << <<2, SnapshotTime[2]>>, <<1, SnapshotTime[1]>>, <<3, SnapshotTime[3]>> >>
ExactLookupReturnsOnlyIndexedId ==
  /\ (exactLookupResult.kind = "none" => exactLookupResult.id = 0)
  /\ (exactLookupResult.kind = "found" =>
       exactLookupId \in indexRecord.ids
       /\ exactLookupResult.id = exactLookupId)
  /\ (exactLookupResult.kind = "absent" => exactLookupId \notin indexRecord.ids)
BuildPublicationIntegrity ==
  /\ (indexRecord = NoIndex => buildStatus = "unbuilt")
  /\ (indexRecord = IndexRecord => buildStatus = "accepted")
AsOfMostRecent ==
  visibleResult.kind = "as-of" =>
    /\ visibleResult.id = BestSnapshot(queryLocalMs)
    /\ SnapshotTime[visibleResult.id] <= queryLocalMs - OffsetMs
    /\ SnapshotTime[visibleResult.id] >= RetentionUtcMs
    /\ \A other \in Candidates(queryLocalMs):
         SnapshotTime[other] < SnapshotTime[visibleResult.id]
           \/ (SnapshotTime[other] = SnapshotTime[visibleResult.id]
               /\ other <= visibleResult.id)
NoUnverifiedEvidence ==
  visibleResult.kind \in {"none", "accepted", "query-rejected"} =>
    visibleResult.id = 0
StableTimestampTie ==
  visibleResult.kind = "as-of" /\ queryLocalMs = LatestLocalMs =>
    /\ SnapshotTime[2] = SnapshotTime[3]
    /\ visibleResult.id = 3
RetentionBoundaryInclusive ==
  visibleResult.kind = "as-of" /\ queryLocalMs = RetentionLocalMs =>
    /\ queryLocalMs - OffsetMs = RetentionUtcMs
    /\ visibleResult.id = 1
CorruptDigestNeverConsumed ==
  visibleResult.kind = "as-of" => lastConsumerReadValid
RejectedConsumerHasNoStaleSuccess ==
  visibleResult.kind = "query-rejected" => visibleResult.id = 0
ConsumerResultReflectsLastCheck ==
  /\ (visibleResult.kind = "query-rejected" => sawConsumerReject)
  /\ (visibleResult.kind = "query-rejected" => ~lastConsumerReadValid)
  /\ (visibleResult.kind = "as-of" => lastConsumerReadValid)
  /\ (visibleResult.kind = "as-of" => SnapshotValid(visibleResult.id))

ReachedEnumeration ==
  Scenario = "enumeration"
  /\ indexRecord = IndexRecord
  /\ metadataCursor = Cardinality(EnumerationIds)
  /\ metadataSeen = << <<2, SnapshotTime[2]>>, <<1, SnapshotTime[1]>>, <<3, SnapshotTime[3]>> >>

ReachedExactLookup ==
  Scenario = "lookup-present"
  /\ indexRecord = IndexRecord
  /\ exactLookupResult.kind = "found"
  /\ exactLookupId = 3
  /\ exactLookupResult.id = 3

ReachedAbsentLookup ==
  Scenario = "lookup-absent"
  /\ indexRecord = IndexRecord
  /\ exactLookupResult.kind = "absent"
  /\ exactLookupId = 4

ReachedHappy ==
  Scenario = "happy"
  /\ indexRecord = IndexRecord
  /\ sawConsumerSuccess
  /\ queryLocalMs = LatestLocalMs
  /\ visibleResult = AsOf(3)
  /\ lastConsumerReadValid
ReachedAdverse ==
  Scenario = "adverse"
  /\ indexRecord = IndexRecord
  /\ sawConsumerSuccess
  /\ sawConsumerReject
  /\ ~digestOK[3]
  /\ visibleResult = QueryRejected("selected-file-digest")
  /\ ~lastConsumerReadValid
ReachedEdge ==
  Scenario = "edge"
  /\ indexRecord = IndexRecord
  /\ queryLocalMs = RetentionLocalMs
  /\ visibleResult = AsOf(1)
  /\ lastConsumerReadValid
ReachedBetween ==
  Scenario = "between"
  /\ indexRecord = IndexRecord
  /\ queryLocalMs = BetweenLocalMs
  /\ BetweenLocalMs - OffsetMs > SnapshotTime[1]
  /\ BetweenLocalMs - OffsetMs < SnapshotTime[2]
  /\ visibleResult = AsOf(1)
  /\ lastConsumerReadValid

ReachedRecovery ==
  Scenario = "recovery"
  /\ indexRecord = IndexRecord
  /\ digestOK[3]
  /\ sawConsumerReject
  /\ queryLocalMs = LatestLocalMs
  /\ visibleResult = AsOf(3)
  /\ lastConsumerReadValid
NotReachedEnumeration == ~ReachedEnumeration
NotReachedExactLookup == ~ReachedExactLookup
NotReachedAbsentLookup == ~ReachedAbsentLookup
NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
NotReachedBetween == ~ReachedBetween

====
