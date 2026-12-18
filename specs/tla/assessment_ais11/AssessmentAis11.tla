---- MODULE AssessmentAis11 ----
EXTENDS Naturals, Sequences, FiniteSets

ResourceKey(account, region, kind, id) ==
    [account |-> account, region |-> region, kind |-> kind, id |-> id]
NodeA == ResourceKey("111111111111", "us-east-1", "AWS::Example::Kind0", "node-a")
NodeB == ResourceKey("111111111111", "us-east-1", "AWS::Example::Kind0", "node-b")
NodeC == ResourceKey("111111111111", "us-east-1", "AWS::Example::Kind0", "node-c")
Nodes == {NodeA, NodeB, NodeC}
Sources == {"model", "reviewed-rule", "inferred-exact"}

Edge(from, to, relation, source) ==
    [from |-> from, to |-> to, relation |-> relation, source |-> source]
CycleEdges == {
    Edge(NodeA, NodeB, "depends-on", "model"),
    Edge(NodeB, NodeC, "contains", "reviewed-rule"),
    Edge(NodeC, NodeA, "protects", "inferred-exact")
}
ChangedEdges == {
    Edge(NodeA, NodeB, "attached-to", "model"),
    Edge(NodeB, NodeC, "contains", "reviewed-rule"),
    Edge(NodeC, NodeA, "protects", "inferred-exact")
}
Cursor(sourceId, edgeId) == [source_id |-> sourceId, edge_id |-> edgeId]
CursorLess(left, right) ==
    left.source_id < right.source_id \/
    (left.source_id = right.source_id /\ left.edge_id < right.edge_id)
Row(cursor, edge) == [cursor |-> cursor, edge |-> edge]
RowCursor(row) == row.cursor
RowEdge(row) == row.edge
ExpectedRows == <<
    Row(Cursor(10, 2), Edge(NodeA, NodeB, "depends-on", "model")),
    Row(Cursor(11, 1), Edge(NodeB, NodeC, "contains", "reviewed-rule")),
    Row(Cursor(11, 4), Edge(NodeC, NodeA, "protects", "inferred-exact"))
>>
ChangedRows == <<
    Row(Cursor(10, 2), Edge(NodeA, NodeB, "attached-to", "model")),
    Row(Cursor(11, 1), Edge(NodeB, NodeC, "contains", "reviewed-rule")),
    Row(Cursor(11, 4), Edge(NodeC, NodeA, "protects", "inferred-exact"))
>>
Prefix(rows, count) == IF count = 0 THEN <<>> ELSE SubSeq(rows, 1, count)
RowsSet(rows) == {rows[index] : index \in 1..Len(rows)}
EdgesSet(rows) == {RowEdge(rows[index]) : index \in 1..Len(rows)}
RowsOrdered(rows) == Len(rows) < 2 \/ \A index \in 1..(Len(rows) - 1) :
    CursorLess(RowCursor(rows[index]), RowCursor(rows[index + 1]))

Snapshots == {"none", "snapshot-a", "snapshot-b"}
Statuses == {"complete", "partial", "failed"}
Phases == {"idle", "reading", "framed", "encoded", "decoded", "published", "failed"}
StreamStates == {"not-started", "open", "complete", "broken"}
Results == {"none", "pending", "complete", "incomplete"}

EmptyFrame == [snapshot |-> "none", sourceStatus |-> "failed",
               referenceStatus |-> "failed", rows |-> <<>>]
Frame(snapshotId, sourceOutcome, referenceOutcome, rows) ==
    [snapshot |-> snapshotId, sourceStatus |-> sourceOutcome,
     referenceStatus |-> referenceOutcome, rows |-> rows]

VARIABLES phase, attempt, changed, snapshot, sourceSnapshot, referenceSnapshot,
          sourceStatus, referenceStatus, readIndex, staged, stream, frameRows,
          encodedFrame, decodedFrame, consumerRows, consumerSnapshot, result,
          boundarySeen, firstPublished
vars == <<phase, attempt, changed, snapshot, sourceSnapshot, referenceSnapshot,
          sourceStatus, referenceStatus, readIndex, staged, stream, frameRows,
          encodedFrame, decodedFrame, consumerRows, consumerSnapshot, result,
          boundarySeen, firstPublished>>
RowsForRun == IF changed THEN ChangedRows ELSE ExpectedRows

EvidenceComplete == sourceStatus = "complete" /\ referenceStatus = "complete"
EvidenceSameSnapshot ==
    sourceSnapshot = snapshot /\ referenceSnapshot = snapshot
Admission == EvidenceComplete /\ EvidenceSameSnapshot
ConsumerEdges == EdgesSet(consumerRows)
ConsumerSources == {RowEdge(consumerRows[index]).source : index \in 1..Len(consumerRows)}

Init ==
    /\ phase = "idle"
    /\ attempt = 0
    /\ changed = FALSE
    /\ snapshot = "none"
    /\ sourceSnapshot = "none"
    /\ referenceSnapshot = "none"
    /\ sourceStatus = "failed"
    /\ referenceStatus = "failed"
    /\ readIndex = 0
    /\ staged = <<>>
    /\ stream = "not-started"
    /\ frameRows = <<>>
    /\ encodedFrame = EmptyFrame
    /\ decodedFrame = EmptyFrame
    /\ consumerRows = <<>>
    /\ consumerSnapshot = "none"
    /\ result = "none"
    /\ boundarySeen = FALSE
    /\ firstPublished = <<>>

Start(snapshotId, nextAttempt, sourceOutcome, referenceOutcome,
      referenceReadSnapshot, newChanged, allowed, nextPhase) ==
    /\ allowed
    /\ nextPhase \in {"reading", "failed"}
    /\ phase' = nextPhase
    /\ attempt' = nextAttempt
    /\ changed' = newChanged
    /\ snapshot' = snapshotId
    /\ sourceSnapshot' = snapshotId
    /\ referenceSnapshot' = referenceReadSnapshot
    /\ sourceStatus' = sourceOutcome
    /\ referenceStatus' = referenceOutcome
    /\ readIndex' = 0
    /\ staged' = <<>>
    /\ stream' = "not-started"
    /\ frameRows' = <<>>
    /\ encodedFrame' = EmptyFrame
    /\ decodedFrame' = EmptyFrame
    /\ consumerRows' = <<>>
    /\ consumerSnapshot' = "none"
    /\ result' = IF nextPhase = "reading" THEN "pending" ELSE "incomplete"
    /\ boundarySeen' = FALSE
    /\ UNCHANGED firstPublished

StartValid == Start("snapshot-a", 1, "complete", "complete", "snapshot-a",
                    FALSE, phase = "idle", "reading")
StartIncompleteSource == Start("snapshot-a", 1, "partial", "complete", "snapshot-a",
                               FALSE, phase = "idle", "failed")
StartIncompleteReference == Start("snapshot-a", 1, "complete", "partial", "snapshot-a",
                                   FALSE, phase = "idle", "failed")
StartMismatchedReference == Start("snapshot-a", 1, "complete", "complete", "snapshot-b",
                                  FALSE, phase = "idle", "failed")
StartAfterSuccess == Start("snapshot-b", 2, "complete", "complete", "snapshot-b",
                           FALSE, phase = "published" /\ attempt = 1 /\ result = "complete" /\ boundarySeen,
                           "reading")
StartRecovery == Start("snapshot-a", 3, "complete", "complete", "snapshot-a",
                       TRUE, phase = "failed" /\ attempt = 2 /\ result = "incomplete",
                       "reading")

Admit ==
    /\ phase = "reading"
    /\ stream = "not-started"
    /\ IF Admission
       THEN /\ stream' = "open"
            /\ UNCHANGED <<phase, attempt, changed, snapshot, sourceSnapshot,
                            referenceSnapshot, sourceStatus, referenceStatus,
                            readIndex, staged, frameRows, encodedFrame, decodedFrame,
                            consumerRows, consumerSnapshot, result, boundarySeen,
                            firstPublished>>
       ELSE /\ phase' = "failed"
            /\ stream' = "not-started"
            /\ result' = "incomplete"
            /\ frameRows' = <<>>
            /\ encodedFrame' = EmptyFrame
            /\ decodedFrame' = EmptyFrame
            /\ consumerRows' = <<>>
            /\ consumerSnapshot' = "none"
            /\ UNCHANGED <<attempt, changed, snapshot, sourceSnapshot,
                            referenceSnapshot, sourceStatus, referenceStatus,
                            readIndex, staged, stream, boundarySeen, firstPublished>>

ReadNext ==
    /\ phase = "reading"
    /\ stream = "open"
    /\ readIndex < Len(ExpectedRows)
    /\ staged' = Append(staged, RowsForRun[readIndex + 1])
    /\ readIndex' = readIndex + 1
    /\ UNCHANGED <<phase, attempt, changed, snapshot, sourceSnapshot,
                    referenceSnapshot, sourceStatus, referenceStatus, stream,
                    frameRows, encodedFrame, decodedFrame, consumerRows,
                    consumerSnapshot, result, boundarySeen, firstPublished>>

RejectedDescendingRow ==
    Row(Cursor(10, 1), Edge(NodeB, NodeC, "contains", "reviewed-rule"))
RejectedDescendingSourceRow ==
    Row(Cursor(10, 9), Edge(NodeC, NodeA, "protects", "inferred-exact"))
RejectUnorderedAt(index, offered) ==
    /\ phase = "reading"
    /\ stream = "open"
    /\ attempt = 1
    /\ readIndex = index
    /\ staged = Prefix(ExpectedRows, index)
    /\ ~CursorLess(RowCursor(staged[index]), RowCursor(offered))
    /\ phase' = "failed"
    /\ stream' = "broken"
    /\ result' = "incomplete"
    /\ frameRows' = <<>>
    /\ consumerRows' = <<>>
    /\ consumerSnapshot' = "none"
    /\ encodedFrame' = EmptyFrame
    /\ decodedFrame' = EmptyFrame
    /\ UNCHANGED <<attempt, changed, snapshot, sourceSnapshot,
                    referenceSnapshot, sourceStatus, referenceStatus,
                    readIndex, staged, boundarySeen, firstPublished>>

RejectUnordered ==
    \/ RejectUnorderedAt(1, RejectedDescendingRow)
    \/ RejectUnorderedAt(2, RejectedDescendingSourceRow)

BreakStream ==
    /\ phase = "reading"
    /\ stream = "open"
    /\ attempt = 2
    /\ readIndex = 1
    /\ staged = Prefix(ExpectedRows, 1)
    /\ phase' = "failed"
    /\ stream' = "broken"
    /\ result' = "incomplete"
    /\ frameRows' = <<>>
    /\ consumerRows' = <<>>
    /\ consumerSnapshot' = "none"
    /\ encodedFrame' = EmptyFrame
    /\ decodedFrame' = EmptyFrame
    /\ UNCHANGED <<attempt, changed, snapshot, sourceSnapshot,
                    referenceSnapshot, sourceStatus, referenceStatus,
                    readIndex, staged, boundarySeen, firstPublished>>

FinishStream ==
    /\ phase = "reading"
    /\ stream = "open"
    /\ readIndex = Len(ExpectedRows)
    /\ staged = RowsForRun
    /\ RowsOrdered(staged)
    /\ phase' = "framed"
    /\ stream' = "complete"
    /\ frameRows' = staged
    /\ encodedFrame' = EmptyFrame
    /\ decodedFrame' = EmptyFrame
    /\ UNCHANGED <<attempt, changed, snapshot, sourceSnapshot,
                    referenceSnapshot, sourceStatus, referenceStatus, readIndex,
                    staged, consumerRows, consumerSnapshot, result,
                    boundarySeen, firstPublished>>

EncodeFrame ==
    /\ phase = "framed"
    /\ stream = "complete"
    /\ Admission
    /\ frameRows = RowsForRun
    /\ encodedFrame' = Frame(snapshot, sourceStatus, referenceStatus, frameRows)
    /\ phase' = "encoded"
    /\ UNCHANGED <<attempt, changed, snapshot, sourceSnapshot,
                    referenceSnapshot, sourceStatus, referenceStatus,
                    readIndex, staged, stream, frameRows, decodedFrame,
                    consumerRows, consumerSnapshot, result, boundarySeen,
                    firstPublished>>

DecodeFrame ==
    /\ phase = "encoded"
    /\ encodedFrame = Frame(snapshot, sourceStatus, referenceStatus, RowsForRun)
    /\ decodedFrame' = encodedFrame
    /\ phase' = "decoded"
    /\ UNCHANGED <<attempt, changed, snapshot, sourceSnapshot,
                    referenceSnapshot, sourceStatus, referenceStatus,
                    readIndex, staged, stream, frameRows, encodedFrame,
                    consumerRows, consumerSnapshot, result, boundarySeen,
                    firstPublished>>

ConsumeFrame ==
    /\ phase = "decoded"
    /\ stream = "complete"
    /\ encodedFrame = Frame(snapshot, sourceStatus, referenceStatus, RowsForRun)
    /\ decodedFrame = encodedFrame
    /\ Admission
    /\ phase' = "published"
    /\ consumerRows' = decodedFrame.rows
    /\ consumerSnapshot' = decodedFrame.snapshot
    /\ result' = "complete"
    /\ firstPublished' = IF firstPublished = <<>> THEN decodedFrame.rows ELSE firstPublished
    /\ boundarySeen' = FALSE
    /\ UNCHANGED <<attempt, changed, snapshot, sourceSnapshot,
                    referenceSnapshot, sourceStatus, referenceStatus,
                    readIndex, staged, stream, frameRows, encodedFrame, decodedFrame>>

ObserveConsumer ==
    /\ phase = "published"
    /\ result = "complete"
    /\ ConsumerSources = Sources
    /\ boundarySeen' = TRUE
    /\ UNCHANGED <<phase, attempt, changed, snapshot, sourceSnapshot,
                    referenceSnapshot, sourceStatus, referenceStatus,
                    readIndex, staged, stream, frameRows, encodedFrame,
                    decodedFrame, consumerRows, consumerSnapshot, result,
                    firstPublished>>

Terminal ==
    /\ (phase = "failed" \/ (phase = "published" /\ boundarySeen))
    /\ UNCHANGED vars

Next == StartValid \/ StartIncompleteSource \/ StartIncompleteReference \/
        StartMismatchedReference \/ StartAfterSuccess \/ StartRecovery \/
        Admit \/ ReadNext \/ RejectUnordered \/ BreakStream \/ FinishStream \/
        EncodeFrame \/ DecodeFrame \/ ConsumeFrame \/ ObserveConsumer \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ attempt \in 0..3
    /\ changed \in BOOLEAN
    /\ snapshot \in Snapshots
    /\ sourceSnapshot \in Snapshots
    /\ referenceSnapshot \in Snapshots
    /\ sourceStatus \in Statuses
    /\ referenceStatus \in Statuses
    /\ readIndex \in 0..Len(ExpectedRows)
    /\ Len(staged) <= Len(ExpectedRows)
    /\ stream \in StreamStates
    /\ Len(frameRows) <= Len(ExpectedRows)
    /\ encodedFrame.snapshot \in Snapshots
    /\ encodedFrame.sourceStatus \in Statuses
    /\ encodedFrame.referenceStatus \in Statuses
    /\ Len(encodedFrame.rows) <= Len(ExpectedRows)
    /\ decodedFrame.snapshot \in Snapshots
    /\ decodedFrame.sourceStatus \in Statuses
    /\ decodedFrame.referenceStatus \in Statuses
    /\ Len(decodedFrame.rows) <= Len(ExpectedRows)
    /\ Len(consumerRows) <= Len(ExpectedRows)
    /\ consumerSnapshot \in Snapshots
    /\ result \in Results
    /\ boundarySeen \in BOOLEAN
    /\ Len(firstPublished) <= Len(ExpectedRows)

NoSuccessWithoutCompleteEvidence ==
    result = "complete" =>
        /\ phase = "published"
        /\ Admission
        /\ stream = "complete"
        /\ frameRows = RowsForRun
        /\ consumerRows = RowsForRun
        /\ consumerSnapshot = snapshot

NoPartialOrStalePublication ==
    result # "complete" =>
        /\ consumerRows = <<>>
        /\ consumerSnapshot = "none"

FailedAttemptPublishesNothing ==
    phase = "failed" =>
        /\ result = "incomplete"
        /\ frameRows = <<>>
        /\ encodedFrame = EmptyFrame
        /\ decodedFrame = EmptyFrame
        /\ consumerRows = <<>>
        /\ consumerSnapshot = "none"

ReferenceCompletenessRequired ==
    referenceStatus # "complete" => result # "complete"

NoIncompleteReferencePublication ==
    referenceStatus # "complete" => result # "complete"

AdmissionMatchesEvidence ==
    (stream = "open" \/ stream = "complete") => Admission

NoReadsBeforeEvidenceAdmission ==
    ~Admission =>
        /\ readIndex = 0
        /\ staged = <<>>
        /\ stream # "open"
        /\ frameRows = <<>>
        /\ encodedFrame = EmptyFrame
        /\ decodedFrame = EmptyFrame

NoReadOrFrameBeforeEvidenceAdmission ==
    ~Admission =>
        /\ readIndex = 0
        /\ staged = <<>>
        /\ frameRows = <<>>
        /\ encodedFrame = EmptyFrame
        /\ decodedFrame = EmptyFrame
        /\ stream # "open"

RecoveryUsesCurrentReadEvidence ==
    attempt = 3 /\ result = "complete" =>
        /\ consumerSnapshot = snapshot
        /\ Admission

RecoveryPublishesCurrentReadRows ==
    attempt = 3 /\ result = "complete" =>
        /\ frameRows = RowsForRun
        /\ consumerRows = RowsForRun

RecoveryPreservesChangedEdgeEvidence ==
    attempt = 3 /\ result = "complete" =>
        /\ consumerRows # firstPublished
        /\ ConsumerEdges = ChangedEdges

StableCursorAndEdgeSet ==
    /\ (Len(staged) < 2 \/ RowsOrdered(staged))
    /\ (phase \in {"framed", "encoded", "decoded", "published"} => frameRows = RowsForRun)
    /\ (phase \in {"framed", "encoded", "decoded", "published"} => RowsOrdered(frameRows))
    /\ (phase \in {"decoded", "published"} => RowsOrdered(decodedFrame.rows))
    /\ (result = "complete" =>
        EdgesSet(consumerRows) = IF changed THEN ChangedEdges ELSE CycleEdges)
FrameWireRoundtripPreservesCycleAndMetadata ==
    /\ (phase \in {"encoded", "decoded", "published"} =>
        encodedFrame = Frame(snapshot, sourceStatus, referenceStatus, RowsForRun))
    /\ (phase \in {"decoded", "published"} =>
        /\ decodedFrame = encodedFrame
        /\ decodedFrame.rows = RowsForRun
        /\ decodedFrame.snapshot = snapshot
        /\ decodedFrame.sourceStatus = sourceStatus
        /\ decodedFrame.referenceStatus = referenceStatus
        /\ RowsOrdered(decodedFrame.rows)
        /\ EdgesSet(decodedFrame.rows) = IF changed THEN ChangedEdges ELSE CycleEdges
        /\ {RowEdge(decodedFrame.rows[index]).source : index \in 1..Len(decodedFrame.rows)} = Sources)


DistinctSourcesAtBoundary ==
    result = "complete" /\ boundarySeen => ConsumerSources = Sources

ReachedHappy ==
    /\ phase = "published"
    /\ decodedFrame = Frame(snapshot, sourceStatus, referenceStatus, ExpectedRows)
    /\ result = "complete"
    /\ boundarySeen
    /\ attempt = 1
    /\ ~changed
    /\ consumerRows = ExpectedRows
    /\ ConsumerEdges = CycleEdges
    /\ ConsumerSources = Sources

ReachedFailure ==
    /\ phase = "failed"
    /\ result = "incomplete"
    /\ attempt = 2
    /\ stream = "broken"
    /\ firstPublished = ExpectedRows
    /\ frameRows = <<>>
    /\ consumerRows = <<>>
    /\ consumerSnapshot = "none"

ReachedEdge ==
    /\ phase = "published"
    /\ result = "complete"
    /\ boundarySeen
    /\ attempt = 1
    /\ ConsumerEdges = CycleEdges
    /\ ConsumerSources = Sources
    /\ Cardinality(ConsumerSources) = 3

ReachedChangedEdgeRoundtrip ==
    /\ phase = "published"
    /\ decodedFrame = Frame(snapshot, sourceStatus, referenceStatus, ChangedRows)
    /\ result = "complete"
    /\ boundarySeen
    /\ attempt = 3
    /\ changed
    /\ firstPublished = ExpectedRows
    /\ consumerRows = ChangedRows
    /\ ConsumerEdges = ChangedEdges
    /\ ConsumerSources = Sources
    /\ consumerSnapshot = snapshot
    /\ snapshot = "snapshot-a"

ReachedRecovery == ReachedChangedEdgeRoundtrip

ReachedPartialEvidenceRejection ==
    /\ phase = "failed"
    /\ result = "incomplete"
    /\ sourceStatus = "partial"
    /\ stream = "not-started"
    /\ readIndex = 0
    /\ staged = <<>>
    /\ consumerRows = <<>>

ReachedIncompleteReferenceEvidenceRejection ==
    /\ phase = "failed"
    /\ result = "incomplete"
    /\ sourceStatus = "complete"
    /\ referenceStatus # "complete"
    /\ referenceSnapshot = snapshot
    /\ stream = "not-started"
    /\ readIndex = 0
    /\ consumerRows = <<>>

ReachedPartialReferenceEvidenceRejection ==
    ReachedIncompleteReferenceEvidenceRejection /\ referenceStatus = "partial"

ReachedMismatchedEvidenceRejection ==
    /\ phase = "failed"
    /\ result = "incomplete"
    /\ sourceStatus = "complete"
    /\ referenceStatus = "complete"
    /\ sourceSnapshot # referenceSnapshot
    /\ stream = "not-started"
    /\ readIndex = 0
    /\ consumerRows = <<>>

ReachedUnorderedRejection ==
    /\ phase = "failed"
    /\ result = "incomplete"
    /\ stream = "broken"
    /\ readIndex = 1
    /\ staged = Prefix(ExpectedRows, 1)
    /\ ~CursorLess(RowCursor(staged[1]), RowCursor(RejectedDescendingRow))
    /\ consumerRows = <<>>

ReachedSourceCursorReset ==
    /\ ReachedHappy
    /\ RowCursor(consumerRows[1]) = Cursor(10, 2)
    /\ RowCursor(consumerRows[2]) = Cursor(11, 1)

ReachedDescendingSourceRejection ==
    /\ phase = "failed"
    /\ result = "incomplete"
    /\ attempt = 1
    /\ stream = "broken"
    /\ readIndex = 2
    /\ staged = Prefix(ExpectedRows, 2)
    /\ RowCursor(staged[2]) = Cursor(11, 1)
    /\ RowCursor(RejectedDescendingSourceRow) = Cursor(10, 9)
    /\ encodedFrame = EmptyFrame
    /\ decodedFrame = EmptyFrame
    /\ consumerRows = <<>>

NotReachedSourceCursorReset == ~ReachedSourceCursorReset
NotReachedDescendingSourceRejection == ~ReachedDescendingSourceRejection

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

====

