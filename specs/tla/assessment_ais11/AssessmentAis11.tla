---- MODULE AssessmentAis11 ----
EXTENDS Naturals, Sequences, FiniteSets

ResourceKey(account, region, kind, id) ==
    [account |-> account, region |-> region, kind |-> kind, id |-> id]
SourceA == ResourceKey("123456789012", "us-east-1", "AWS::Example::Node", "node-a")
SourceB == ResourceKey("123456789012", "us-east-1", "AWS::Example::Node", "node-b")
Sources == {SourceA, SourceB}
Relationship(from, to, relation, provenance) ==
    [from |-> from, to |-> to, relation |-> relation, provenance |-> provenance]
EdgeA == Relationship(SourceA, SourceB, "attached-to", "reviewed-rule")
EdgeB == Relationship(SourceB, SourceA, "attached-to", "model")
EdgeAAltered == Relationship(SourceA, SourceB, "depends-on", "reviewed-rule")
Edges == {EdgeA, EdgeB}
AlteredEdges == {EdgeAAltered, EdgeB}
Cursor(sourceId, edgeId) == [source_id |-> sourceId, edge_id |-> edgeId]
CursorA == Cursor(1, 2)
CursorB == Cursor(2, 1)
CursorTieLeft == Cursor(1, 1)
CursorLess(left, right) ==
    left.source_id < right.source_id \/
    (left.source_id = right.source_id /\ left.edge_id < right.edge_id)
CursorValid(cursorValue) ==
    cursorValue.source_id \in 1..2 /\ cursorValue.edge_id \in 0..2
Row(cursorValue, edgeValue) == [cursor |-> cursorValue, edge |-> edgeValue]
RowCursor(row) == row.cursor
RowEdge(row) == row.edge
StableRows == <<Row(CursorA, EdgeA), Row(CursorB, EdgeB)>>
AdjacentRows == <<Row(CursorTieLeft, EdgeA), Row(CursorA, EdgeB)>>
StableRowSet == {StableRows[index] : index \in 1..Len(StableRows)}
ChangedRows == <<Row(CursorA, EdgeAAltered), Row(CursorB, EdgeB)>>
InputRowSet == StableRowSet \cup {ChangedRows[1], ChangedRows[2]}
WireRow(row) == <<row.cursor.source_id, row.cursor.edge_id,
                  row.edge.from, row.edge.to, row.edge.relation, row.edge.provenance>>
EncodeRows(rows) == [index \in 1..Len(rows) |-> WireRow(rows[index])]
ExpectedWireRows(rows, encodedRows) ==
    Len(encodedRows) = Len(rows) /\
    \A index \in 1..Len(rows) :
        encodedRows[index] = <<RowCursor(rows[index]).source_id,
            RowCursor(rows[index]).edge_id, RowEdge(rows[index]).from,
            RowEdge(rows[index]).to, RowEdge(rows[index]).relation,
            RowEdge(rows[index]).provenance>>
WireValues == {WireRow(row) : row \in InputRowSet}
BoundedWireSequence(sequence) ==
    /\ Len(sequence) <= Len(StableRows)
    /\ \A index \in 1..Len(sequence) : sequence[index] \in WireValues
DecodedRow(wire) == Row(Cursor(wire[1], wire[2]),
    Relationship(wire[3], wire[4], wire[5], wire[6]))
DecodeRows(rows) == [index \in 1..Len(rows) |-> DecodedRow(rows[index])]
CursorTieRows == {AdjacentRows[index] : index \in 1..Len(AdjacentRows)}
CursorLexicographicSemantics ==
    /\ \A row \in StableRowSet \cup CursorTieRows : CursorValid(RowCursor(row))
    /\ ~CursorValid(Cursor(0, 1))
    /\ CursorLess(CursorA, CursorB)
    /\ CursorLess(CursorTieLeft, CursorA)
    /\ ~CursorLess(CursorB, CursorA)
    /\ CursorLess(RowCursor(AdjacentRows[1]), RowCursor(AdjacentRows[2]))
SourceOutcomes == {"complete", "partial", "inaccessible", "unsupported", "failed", "unobserved"}
ReferenceOutcomes == {"complete", "partial", "inaccessible", "unsupported", "failed", "unobserved"}
Snapshots == {"none", "snapshot-1", "snapshot-2", "snapshot-3"}
Phases == {"idle", "admitting", "reading", "framed", "encoded", "decoded", "published", "failed"}
StreamStates == {"not-started", "open", "complete", "broken"}
Results == {"none", "pending", "complete", "incomplete"}
EvidenceAdmissionStates == {"not-checked", "accepted", "rejected"}

VARIABLES phase, attempt, activeSnapshot, readIndex, cursorSourceId, cursorEdgeId,
          stagedRows, evidenceAdmission, streamState, sourceStatus, sourceSnapshot,
          referenceStatus, referenceSnapshot, frameRows, wireRows, decodedRows,
          frameCount, frameSnapshot, result, consumerRows, consumerEdges,
          consumerSnapshot, firstPublishedRows, boundaryObserved
vars == <<phase, attempt, activeSnapshot, readIndex, cursorSourceId, cursorEdgeId,
          stagedRows, evidenceAdmission, streamState, sourceStatus, sourceSnapshot,
          referenceStatus, referenceSnapshot, frameRows, wireRows, decodedRows,
          frameCount, frameSnapshot, result, consumerRows, consumerEdges,
          consumerSnapshot, firstPublishedRows, boundaryObserved>>

Prefix(count) == IF count = 0 THEN <<>> ELSE SubSeq(StableRows, 1, count)
RowsSet(rows) == {rows[index] : index \in 1..Len(rows)}
RowsEdges(rows) == {RowEdge(rows[index]) : index \in 1..Len(rows)}
CursorOrdered(rows) ==
    Len(rows) < 2 \/ \A index \in 1..(Len(rows) - 1) :
        CursorLess(RowCursor(rows[index]), RowCursor(rows[index + 1]))
CursorReplayPreserves(rows, expectedRows) ==
    Len(rows) = Len(expectedRows) /\ RowsSet(rows) = RowsSet(expectedRows) => rows = expectedRows
RecoveryPreservesReplayOrder ==
    attempt = 3 /\ result = "complete" =>
        /\ frameRows = stagedRows
        /\ consumerRows = stagedRows
        /\ CursorOrdered(frameRows)
        /\ CursorOrdered(consumerRows)
        /\ CursorReplayPreserves(frameRows, stagedRows)
        /\ CursorReplayPreserves(consumerRows, stagedRows)
CursorAfterCurrent(nextCursor) ==
    readIndex = 0 \/ CursorLess(Cursor(cursorSourceId, cursorEdgeId), nextCursor)
CursorAtLastRow(rows, sourceId, edgeId) ==
    Len(rows) > 0 /\ sourceId = RowCursor(rows[Len(rows)]).source_id /\
        edgeId = RowCursor(rows[Len(rows)]).edge_id
VisibleSources == {edge.from : edge \in consumerEdges}
VisibleProvenances == {edge.provenance : edge \in consumerEdges}
ConsumerRowsMatchPublishedEdges == consumerEdges = RowsEdges(consumerRows)
SourceEvidenceComplete ==
    \A source \in Sources : sourceStatus[source] = "complete"
ReferenceEvidenceComplete == referenceStatus = "complete"
CompleteEvidence == SourceEvidenceComplete /\ ReferenceEvidenceComplete
EvidenceSharesSnapshot ==
    /\ \A source \in Sources : sourceSnapshot[source] = activeSnapshot
    /\ referenceSnapshot = activeSnapshot

Init ==
    /\ phase = "idle"
    /\ attempt = 0
    /\ evidenceAdmission = "not-checked"
    /\ activeSnapshot = "none"
    /\ readIndex = 0
    /\ cursorSourceId = 0
    /\ cursorEdgeId = 0
    /\ stagedRows = <<>>
    /\ streamState = "not-started"
    /\ sourceStatus = [source \in Sources |-> "unobserved"]
    /\ sourceSnapshot = [source \in Sources |-> "none"]
    /\ referenceStatus = "unobserved"
    /\ referenceSnapshot = "none"
    /\ frameRows = <<>>
    /\ wireRows = <<>>
    /\ decodedRows = <<>>
    /\ frameCount = 0
    /\ frameSnapshot = "none"
    /\ result = "none"
    /\ consumerRows = <<>>
    /\ consumerEdges = {}
    /\ consumerSnapshot = "none"
    /\ firstPublishedRows = <<>>
    /\ boundaryObserved = FALSE

Begin(snapshot, nextAttempt, sourceOutcome, referenceOutcome, referenceReadSnapshot) ==
    /\ attempt = nextAttempt - 1
    /\ ((nextAttempt = 1 /\ phase = "idle") \/
       (nextAttempt = 2 /\ phase = "published" /\ result = "complete" /\ boundaryObserved) \/
       (nextAttempt = 3 /\ phase = "failed" /\ result = "incomplete"))
    /\ phase' = "admitting"
    /\ attempt' = nextAttempt
    /\ activeSnapshot' = snapshot
    /\ readIndex' = 0
    /\ cursorSourceId' = 0
    /\ cursorEdgeId' = 0
    /\ stagedRows' = <<>>
    /\ evidenceAdmission' = "not-checked"
    /\ streamState' = "not-started"
    /\ sourceStatus' = [source \in Sources |-> sourceOutcome]
    /\ sourceSnapshot' = [source \in Sources |-> snapshot]
    /\ referenceStatus' = referenceOutcome
    /\ referenceSnapshot' = referenceReadSnapshot
    /\ frameRows' = <<>>
    /\ wireRows' = <<>>
    /\ decodedRows' = <<>>
    /\ frameCount' = 0
    /\ frameSnapshot' = "none"
    /\ result' = "pending"
    /\ consumerRows' = <<>>
    /\ consumerEdges' = {}
    /\ consumerSnapshot' = "none"
    /\ firstPublishedRows' = firstPublishedRows
    /\ boundaryObserved' = FALSE

BeginFirst == Begin("snapshot-1", 1, "complete", "complete", "snapshot-1")
BeginPartialEvidence == Begin("snapshot-1", 1, "partial", "complete", "snapshot-1")
BeginMismatchedEvidence == Begin("snapshot-1", 1, "complete", "complete", "snapshot-2")
IncompleteReferenceOutcomes == ReferenceOutcomes \ {"complete"}
BeginIncompleteReferenceEvidence ==
    \E outcome \in IncompleteReferenceOutcomes :
        Begin("snapshot-1", 1, "complete", outcome, "snapshot-1")
BeginAfterSuccess == Begin("snapshot-2", 2, "complete", "complete", "snapshot-2")
BeginRecovery == Begin("snapshot-3", 3, "complete", "complete", "snapshot-3")

AdmitEvidence ==
    /\ phase = "admitting"
    /\ evidenceAdmission = "not-checked"
    /\ IF CompleteEvidence /\ EvidenceSharesSnapshot
       THEN /\ evidenceAdmission' = "accepted"
            /\ phase' = "reading"
            /\ streamState' = "open"
            /\ UNCHANGED <<attempt, activeSnapshot, readIndex, cursorSourceId,
                            cursorEdgeId, stagedRows, sourceStatus, sourceSnapshot,
                            referenceStatus, referenceSnapshot, frameRows, wireRows,
                            decodedRows, frameCount, frameSnapshot, result,
                            consumerRows, consumerEdges, consumerSnapshot,
                            firstPublishedRows, boundaryObserved>>
       ELSE /\ evidenceAdmission' = "rejected"
            /\ phase' = "failed"
            /\ result' = "incomplete"
            /\ UNCHANGED <<attempt, activeSnapshot, readIndex, cursorSourceId,
                            cursorEdgeId, stagedRows, streamState, sourceStatus,
                            sourceSnapshot, referenceStatus, referenceSnapshot,
                            frameRows, wireRows, decodedRows, frameCount, frameSnapshot,
                            consumerRows, consumerEdges, consumerSnapshot,
                            firstPublishedRows, boundaryObserved>>

ReadNext ==
    /\ phase = "reading"
    /\ evidenceAdmission = "accepted"
    /\ streamState = "open"
    /\ ((attempt \in {1, 3} /\ readIndex < Len(StableRows)) \/
       (attempt = 2 /\ readIndex = 0))
    /\ \E nextRow \in InputRowSet :
          /\ nextRow \notin RowsSet(stagedRows)
          /\ (attempt # 2 \/ nextRow = StableRows[1])
          /\ CursorAfterCurrent(RowCursor(nextRow))
          /\ stagedRows' = Append(stagedRows, nextRow)
          /\ readIndex' = readIndex + 1
          /\ cursorSourceId' = RowCursor(nextRow).source_id
          /\ cursorEdgeId' = RowCursor(nextRow).edge_id
    /\ UNCHANGED <<phase, attempt, activeSnapshot, evidenceAdmission, streamState,
                    sourceStatus, sourceSnapshot, referenceStatus, referenceSnapshot,
                    frameRows, wireRows, decodedRows, frameCount, frameSnapshot, result,
                    consumerRows, consumerEdges, consumerSnapshot, firstPublishedRows,
                    boundaryObserved>>

RejectUnorderedRow ==
    /\ phase = "reading"
    /\ attempt \in {1, 3}
    /\ readIndex > 0
    /\ streamState = "open"
    /\ \E nextRow \in StableRowSet :
          /\ nextRow \notin RowsSet(stagedRows)
          /\ ~CursorAfterCurrent(RowCursor(nextRow))
    /\ phase' = "failed"
    /\ streamState' = "broken"
    /\ frameRows' = <<>>
    /\ frameCount' = 0
    /\ frameSnapshot' = "none"
    /\ result' = "incomplete"
    /\ consumerRows' = <<>>
    /\ consumerEdges' = {}
    /\ consumerSnapshot' = "none"
    /\ firstPublishedRows' = firstPublishedRows
    /\ UNCHANGED <<attempt, activeSnapshot, readIndex, cursorSourceId,
                    cursorEdgeId, stagedRows, evidenceAdmission, sourceStatus,
                    sourceSnapshot, referenceStatus, referenceSnapshot, wireRows,
                    decodedRows, boundaryObserved>>

FrameCompleteStream ==
    /\ phase = "reading"
    /\ attempt \in {1, 3}
    /\ readIndex = Len(StableRows)
    /\ Len(stagedRows) = Len(StableRows)
    /\ stagedRows \in {StableRows, ChangedRows}
    /\ CursorOrdered(stagedRows)
    /\ phase' = "framed"
    /\ streamState' = "complete"
    /\ frameRows' = stagedRows
    /\ frameCount' = Len(stagedRows)
    /\ frameSnapshot' = activeSnapshot
    /\ UNCHANGED <<attempt, activeSnapshot, readIndex, cursorSourceId,
                    cursorEdgeId, stagedRows, evidenceAdmission, sourceStatus,
                    sourceSnapshot, referenceStatus, referenceSnapshot, wireRows,
                    decodedRows, result, consumerRows, consumerEdges,
                    consumerSnapshot, firstPublishedRows, boundaryObserved>>

EncodeFrame ==
    /\ phase = "framed"
    /\ frameRows \in {StableRows, ChangedRows}
    /\ phase' = "encoded"
    /\ wireRows' = EncodeRows(frameRows)
    /\ UNCHANGED <<attempt, activeSnapshot, readIndex, cursorSourceId,
                    cursorEdgeId, stagedRows, evidenceAdmission, streamState,
                    sourceStatus, sourceSnapshot, referenceStatus, referenceSnapshot,
                    frameRows, decodedRows, frameCount, frameSnapshot, result,
                    consumerRows, consumerEdges, consumerSnapshot, firstPublishedRows,
                    boundaryObserved>>

DecodeFrame ==
    /\ phase = "encoded"
    /\ wireRows = EncodeRows(frameRows)
    /\ phase' = "decoded"
    /\ decodedRows' = DecodeRows(wireRows)
    /\ UNCHANGED <<attempt, activeSnapshot, readIndex, cursorSourceId,
                    cursorEdgeId, stagedRows, evidenceAdmission, streamState,
                    sourceStatus, sourceSnapshot, referenceStatus, referenceSnapshot,
                    frameRows, wireRows, frameCount, frameSnapshot, result,
                    consumerRows, consumerEdges, consumerSnapshot, firstPublishedRows,
                    boundaryObserved>>

ConsumeFrame ==
    /\ phase = "decoded"
    /\ streamState = "complete"
    /\ frameCount = Len(frameRows)
    /\ frameSnapshot = activeSnapshot
    /\ frameRows \in {StableRows, ChangedRows}
    /\ wireRows = EncodeRows(frameRows)
    /\ decodedRows = frameRows
    /\ CompleteEvidence
    /\ EvidenceSharesSnapshot
    /\ phase' = "published"
    /\ result' = "complete"
    /\ consumerRows' = decodedRows
    /\ consumerEdges' = {RowEdge(decodedRows[index]) : index \in 1..Len(decodedRows)}
    /\ consumerSnapshot' = frameSnapshot
    /\ firstPublishedRows' = IF attempt = 1 THEN decodedRows ELSE firstPublishedRows
    /\ UNCHANGED <<attempt, activeSnapshot, readIndex, cursorSourceId,
                    cursorEdgeId, stagedRows, evidenceAdmission, streamState,
                    sourceStatus, sourceSnapshot, referenceStatus, referenceSnapshot,
                    frameRows, wireRows, decodedRows, frameCount, frameSnapshot,
                    boundaryObserved>>


ObserveConsumerBoundary ==
    /\ phase = "published"
    /\ result = "complete"
    /\ ~boundaryObserved
    /\ VisibleSources = Sources
    /\ Cardinality(VisibleSources) = 2
    /\ boundaryObserved' = TRUE
    /\ UNCHANGED <<phase, attempt, activeSnapshot, readIndex, cursorSourceId,
                    cursorEdgeId, stagedRows, evidenceAdmission, streamState,
                    sourceStatus, sourceSnapshot, referenceStatus, referenceSnapshot,
                    frameRows, wireRows, decodedRows, frameCount, frameSnapshot, result,
                    consumerRows, consumerEdges, consumerSnapshot, firstPublishedRows>>

BreakStream ==
    /\ phase = "reading"
    /\ attempt = 2
    /\ readIndex = 1
    /\ stagedRows = Prefix(1)
    /\ phase' = "failed"
    /\ evidenceAdmission' = "accepted"
    /\ streamState' = "broken"
    /\ frameRows' = <<>>
    /\ frameCount' = 0
    /\ frameSnapshot' = "none"
    /\ result' = "incomplete"
    /\ consumerRows' = <<>>
    /\ consumerEdges' = {}
    /\ consumerSnapshot' = "none"
    /\ firstPublishedRows' = firstPublishedRows
    /\ UNCHANGED <<attempt, activeSnapshot, readIndex, cursorSourceId,
                    cursorEdgeId, stagedRows, sourceStatus, sourceSnapshot,
                    referenceStatus, referenceSnapshot, wireRows, decodedRows,
                    boundaryObserved>>

Terminal ==
    /\ phase \in {"published", "failed"}
    /\ UNCHANGED vars

Next == BeginFirst \/ BeginPartialEvidence \/ BeginMismatchedEvidence \/ BeginIncompleteReferenceEvidence \/ BeginAfterSuccess \/ BeginRecovery \/ AdmitEvidence \/ ReadNext \/ RejectUnorderedRow \/ FrameCompleteStream \/ EncodeFrame \/ DecodeFrame \/ ConsumeFrame \/ ObserveConsumerBoundary \/ BreakStream \/ Terminal
Spec == Init /\ [][Next]_vars

BoundedRowSequence(sequence) ==
    /\ Len(sequence) <= Len(StableRows)
    /\ \A index \in 1..Len(sequence) : sequence[index] \in InputRowSet

TypeOK ==
    /\ phase \in Phases
    /\ attempt \in 0..3
    /\ activeSnapshot \in Snapshots
    /\ readIndex \in 0..Len(StableRows)
    /\ cursorSourceId \in 0..2
    /\ cursorEdgeId \in 0..2
    /\ BoundedRowSequence(stagedRows)
    /\ evidenceAdmission \in EvidenceAdmissionStates
    /\ streamState \in StreamStates
    /\ sourceStatus \in [Sources -> SourceOutcomes]
    /\ sourceSnapshot \in [Sources -> Snapshots]
    /\ referenceStatus \in ReferenceOutcomes
    /\ referenceSnapshot \in Snapshots
    /\ BoundedRowSequence(frameRows)
    /\ BoundedWireSequence(wireRows)
    /\ BoundedRowSequence(decodedRows)
    /\ frameCount \in 0..Len(StableRows)
    /\ frameSnapshot \in Snapshots
    /\ result \in Results
    /\ consumerEdges \subseteq Edges \cup AlteredEdges
    /\ consumerSnapshot \in Snapshots
    /\ BoundedRowSequence(consumerRows)
    /\ BoundedRowSequence(firstPublishedRows)
    /\ boundaryObserved \in BOOLEAN

StableCursorOrder ==
    /\ CursorLexicographicSemantics
    /\ readIndex = Len(stagedRows)
    /\ (readIndex = 0 => cursorSourceId = 0 /\ cursorEdgeId = 0)
    /\ (readIndex > 0 => CursorAtLastRow(stagedRows, cursorSourceId, cursorEdgeId))
    /\ RecoveryPreservesReplayOrder

CursorOrderPreservedAcrossPipeline ==
    /\ CursorOrdered(StableRows)
    /\ CursorOrdered(stagedRows)
    /\ CursorOrdered(frameRows)
    /\ CursorOrdered(firstPublishedRows)
    /\ CursorOrdered(consumerRows)

StatusesShareReadSnapshot ==
    result = "complete" => EvidenceSharesSnapshot

CompleteFrameIsCoherent ==
    phase \in {"framed", "encoded", "decoded", "published"} =>
        /\ streamState = "complete"
        /\ frameRows = stagedRows
        /\ CursorOrdered(frameRows)
        /\ frameCount = Len(frameRows)
        /\ frameSnapshot = activeSnapshot

NoSuccessWithoutCompleteEvidence ==
    result = "complete" =>
        /\ phase = "published"
        /\ streamState = "complete"
        /\ frameRows \in {StableRows, ChangedRows}
        /\ frameCount = Len(frameRows)
        /\ ExpectedWireRows(frameRows, wireRows)
        /\ wireRows = EncodeRows(frameRows)
        /\ decodedRows = frameRows
        /\ consumerRows = decodedRows
        /\ consumerEdges = RowsEdges(decodedRows)
        /\ consumerSnapshot = activeSnapshot
        /\ SourceEvidenceComplete

AdmissionMatchesEvidence ==
    /\ (evidenceAdmission = "accepted" =>
        CompleteEvidence /\ EvidenceSharesSnapshot)
    /\ (evidenceAdmission = "rejected" =>
        ~CompleteEvidence \/ ~EvidenceSharesSnapshot)

NoReadsBeforeEvidenceAdmission ==
    /\ (evidenceAdmission # "accepted" =>
        /\ readIndex = 0
        /\ stagedRows = <<>>
        /\ streamState # "open")
    /\ (evidenceAdmission = "rejected" =>
        /\ phase = "failed"
        /\ frameRows = <<>>
        /\ frameCount = 0
        /\ frameSnapshot = "none"
        /\ wireRows = <<>>
        /\ decodedRows = <<>>)

WireRoundtripPreservesEdgeFields ==
    /\ (phase \in {"encoded", "decoded", "published"} =>
        ExpectedWireRows(frameRows, wireRows))
    /\ (phase \in {"decoded", "published"} => decodedRows = frameRows)
    /\ (phase = "published" => consumerRows = decodedRows)

NoReadOrFrameBeforeEvidenceAdmission ==
    evidenceAdmission # "accepted" =>
        /\ readIndex = 0
        /\ stagedRows = <<>>
        /\ streamState # "open"
        /\ frameRows = <<>>
        /\ frameCount = 0
        /\ frameSnapshot = "none"
        /\ wireRows = <<>>
        /\ decodedRows = <<>>

PublicationUsesStreamRows ==
    result = "complete" =>
        /\ wireRows = EncodeRows(frameRows)
        /\ decodedRows = frameRows
        /\ consumerRows = decodedRows
        /\ consumerEdges = RowsEdges(decodedRows)

NoPartialOrStalePublication ==
    /\ (result # "complete" =>
        /\ consumerRows = <<>>
        /\ consumerEdges = {}
        /\ consumerSnapshot = "none")
    /\ (result = "incomplete" =>
        /\ phase = "failed"
        /\ IF evidenceAdmission = "rejected"
           THEN /\ streamState = "not-started"
                /\ readIndex = 0
                /\ stagedRows = <<>>
                /\ frameRows = <<>>
                /\ frameCount = 0
                /\ frameSnapshot = "none"
           ELSE /\ streamState = "broken"
                /\ frameRows = <<>>
                /\ frameCount = 0
                /\ frameSnapshot = "none")

NoIncompleteReferencePublication ==
    /\ (result = "complete" => ReferenceEvidenceComplete)
    /\ (referenceStatus # "complete" => result # "complete")

RecoveryUsesCurrentReadEvidence ==
    attempt = 3 /\ result = "complete" =>
        /\ activeSnapshot = "snapshot-3"
        /\ frameSnapshot = activeSnapshot
        /\ consumerSnapshot = activeSnapshot
        /\ CompleteEvidence
        /\ EvidenceSharesSnapshot

RecoveryPublishesCurrentReadRows ==
    attempt = 3 /\ result = "complete" =>
        /\ frameRows = stagedRows
        /\ wireRows = EncodeRows(frameRows)
        /\ decodedRows = frameRows
        /\ consumerRows = decodedRows
        /\ consumerEdges = RowsEdges(decodedRows)
        /\ frameSnapshot = activeSnapshot
        /\ consumerSnapshot = activeSnapshot

RecoveryPreservesChangedEdgeEvidence ==
    attempt = 3 /\ result = "complete" /\ stagedRows # firstPublishedRows =>
        /\ consumerRows = stagedRows
        /\ consumerRows # firstPublishedRows
        /\ consumerEdges = RowsEdges(stagedRows)
        /\ consumerEdges # RowsEdges(firstPublishedRows)
        /\ consumerSnapshot = activeSnapshot

PublicationKeepsDistinctSources ==
    result = "complete" =>
        /\ VisibleSources = Sources
        /\ VisibleProvenances = {"model", "reviewed-rule"}
        /\ Cardinality(VisibleSources) = 2
        /\ Cardinality(VisibleProvenances) = 2

ReachedHappy ==
    /\ attempt = 1
    /\ phase = "published"
    /\ evidenceAdmission = "accepted"
    /\ result = "complete"
    /\ frameRows = StableRows
    /\ wireRows = EncodeRows(StableRows)
    /\ decodedRows = StableRows
    /\ consumerRows = StableRows
    /\ consumerEdges = Edges
    /\ consumerSnapshot = "snapshot-1"

ReachedFailure ==
    /\ attempt = 2
    /\ phase = "failed"
    /\ evidenceAdmission = "accepted"
    /\ streamState = "broken"
    /\ stagedRows = Prefix(1)
    /\ frameRows = <<>>
    /\ frameCount = 0
    /\ consumerRows = <<>>
    /\ consumerEdges = {}
    /\ consumerSnapshot = "none"
    /\ result = "incomplete"

ReachedEdge ==
    /\ attempt = 1
    /\ phase = "published"
    /\ boundaryObserved
    /\ wireRows = EncodeRows(StableRows)
    /\ decodedRows = StableRows
    /\ consumerRows = StableRows
    /\ consumerEdges = Edges

ReachedChangedEdgeRoundtrip ==
    /\ attempt = 1
    /\ phase = "published"
    /\ evidenceAdmission = "accepted"
    /\ result = "complete"
    /\ boundaryObserved
    /\ frameRows = ChangedRows
    /\ ExpectedWireRows(ChangedRows, wireRows)
    /\ wireRows = EncodeRows(ChangedRows)
    /\ decodedRows = ChangedRows
    /\ consumerRows = ChangedRows
    /\ consumerEdges = AlteredEdges
    /\ consumerEdges # Edges
    /\ ConsumerRowsMatchPublishedEdges
    /\ consumerSnapshot = activeSnapshot
    /\ activeSnapshot = "snapshot-1"
    /\ SourceEvidenceComplete
    /\ ReferenceEvidenceComplete
    /\ EvidenceSharesSnapshot
    /\ VisibleSources = Sources
    /\ VisibleProvenances = {"model", "reviewed-rule"}
    /\ Cardinality(VisibleSources) = 2
    /\ Cardinality(VisibleProvenances) = 2

ReachedRecovery ==
    /\ attempt = 3
    /\ phase = "published"
    /\ result = "complete"
    /\ boundaryObserved
    /\ firstPublishedRows = StableRows
    /\ stagedRows = ChangedRows
    /\ frameRows = stagedRows
    /\ wireRows = EncodeRows(frameRows)
    /\ decodedRows = frameRows
    /\ frameRows # firstPublishedRows
    /\ consumerRows = decodedRows
    /\ consumerRows # firstPublishedRows
    /\ consumerEdges = AlteredEdges
    /\ consumerEdges # Edges
    /\ consumerEdges # RowsEdges(firstPublishedRows)
    /\ frameSnapshot = "snapshot-3"
    /\ consumerSnapshot = "snapshot-3"
    /\ CompleteEvidence
    /\ EvidenceSharesSnapshot

ReachedPartialEvidenceRejection ==
    /\ attempt = 1
    /\ phase = "failed"
    /\ result = "incomplete"
    /\ evidenceAdmission = "rejected"
    /\ streamState = "not-started"
    /\ readIndex = 0
    /\ stagedRows = <<>>
    /\ frameRows = <<>>
    /\ frameCount = 0
    /\ frameSnapshot = "none"
    /\ wireRows = <<>>
    /\ decodedRows = <<>>
    /\ \A source \in Sources : sourceStatus[source] = "partial"
    /\ consumerRows = <<>>
    /\ consumerEdges = {}

ReachedIncompleteReferenceEvidenceRejection ==
    /\ attempt = 1
    /\ phase = "failed"
    /\ result = "incomplete"
    /\ evidenceAdmission = "rejected"
    /\ streamState = "not-started"
    /\ readIndex = 0
    /\ stagedRows = <<>>
    /\ frameRows = <<>>
    /\ frameCount = 0
    /\ frameSnapshot = "none"
    /\ wireRows = <<>>
    /\ decodedRows = <<>>
    /\ \A source \in Sources : sourceStatus[source] = "complete"
    /\ referenceStatus # "complete"
    /\ referenceSnapshot = activeSnapshot
    /\ consumerRows = <<>>
    /\ consumerEdges = {}

ReachedPartialReferenceEvidenceRejection ==
    /\ attempt = 1
    /\ phase = "failed"
    /\ result = "incomplete"
    /\ evidenceAdmission = "rejected"
    /\ streamState = "not-started"
    /\ readIndex = 0
    /\ stagedRows = <<>>
    /\ frameRows = <<>>
    /\ frameCount = 0
    /\ frameSnapshot = "none"
    /\ wireRows = <<>>
    /\ decodedRows = <<>>
    /\ \A source \in Sources : sourceStatus[source] = "complete"
    /\ referenceStatus = "partial"
    /\ referenceSnapshot = activeSnapshot
    /\ consumerRows = <<>>
    /\ consumerEdges = {}

ReachedMismatchedEvidenceRejection ==
    /\ attempt = 1
    /\ phase = "failed"
    /\ evidenceAdmission = "rejected"
    /\ result = "incomplete"
    /\ streamState = "not-started"
    /\ readIndex = 0
    /\ stagedRows = <<>>
    /\ frameRows = <<>>
    /\ frameCount = 0
    /\ frameSnapshot = "none"
    /\ wireRows = <<>>
    /\ decodedRows = <<>>
    /\ activeSnapshot = "snapshot-1"
    /\ \A source \in Sources : sourceStatus[source] = "complete"
    /\ referenceStatus = "complete"
    /\ referenceSnapshot = "snapshot-2"
    /\ consumerRows = <<>>
    /\ consumerEdges = {}

ReachedUnorderedRejection ==
    /\ attempt = 1
    /\ phase = "failed"
    /\ evidenceAdmission = "accepted"
    /\ result = "incomplete"
    /\ streamState = "broken"
    /\ readIndex = 1
    /\ stagedRows = <<Row(CursorB, EdgeB)>>
    /\ ~CursorAfterCurrent(RowCursor(StableRows[1]))
    /\ consumerRows = <<>>
    /\ consumerEdges = {}

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
NotReachedPartialEvidenceRejection == ~ReachedPartialEvidenceRejection
NotReachedIncompleteReferenceEvidenceRejection == ~ReachedIncompleteReferenceEvidenceRejection
NotReachedPartialReferenceEvidenceRejection == ~ReachedPartialReferenceEvidenceRejection
NotReachedMismatchedEvidenceRejection == ~ReachedMismatchedEvidenceRejection
NotReachedUnorderedRejection == ~ReachedUnorderedRejection
NotReachedChangedEdgeRoundtrip == ~ReachedChangedEdgeRoundtrip
FailedAttemptPublishesNothing ==
    phase = "failed" =>
        /\ result = "incomplete"
        /\ frameRows = <<>>
        /\ wireRows = <<>>
        /\ decodedRows = <<>>
        /\ consumerRows = <<>>

ReferenceCompletenessRequired ==
    referenceStatus # "complete" => result # "complete"

StableCursorAndEdgeSet ==
    phase \in {"framed", "encoded", "decoded", "published"} => frameRows # <<>>

FrameWireRoundtripPreservesCycleAndMetadata ==
    phase \in {"encoded", "decoded", "published"} => wireRows # <<>>

DistinctSourcesAtBoundary ==
    result = "complete" => consumerRows # <<>>

ReachedSourceCursorReset == phase \in {"reading", "framed"}
NotReachedSourceCursorReset == ~ReachedSourceCursorReset

ReachedDescendingSourceRejection == phase = "failed"
NotReachedDescendingSourceRejection == ~ReachedDescendingSourceRejection


====
