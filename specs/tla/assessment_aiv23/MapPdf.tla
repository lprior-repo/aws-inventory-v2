---- MODULE MapPdf ----
EXTENDS FiniteSets, Naturals, Sequences
CONSTANTS NodeCap, EdgeCap, EvidenceCap, PageCap, OutputCap, Witness, RenderMode
VARIABLES expectedRows, renderedRows, pageItems, outputBytes, outputLimit,
          phase, docPresent, hadPriorSuccess, rejectedAfterSuccess, unverified
vars == <<expectedRows, renderedRows, pageItems, outputBytes, outputLimit,
          phase, docPresent, hadPriorSuccess, rejectedAfterSuccess, unverified>>

Phases == {"idle", "ready", "published", "rejected", "recovered"}
RenderModes == {"correct", "wrong-node", "wrong-source", "wrong-period"}
Witnesses == {"happy", "page-boundary", "page-overflow", "byte-exact",
              "byte-short", "limit", "unverified", "recovery",
              "same-period", "duplicate-evidence", "same-period-duplicate"}
NodeIds == {"node-a", "node-b", "node-c"}
EdgeIds == {"attaches", "routes"}
Sources == {"source-a", "source-b"}
Periods == {"period-07", "period-08"}

NodeRow(id) == [kind |-> "NODE", identity |-> id, source |-> "", period |-> ""]
EdgeRow(id) == [kind |-> "EDGE", identity |-> id, source |-> "", period |-> ""]
EvidenceRow(src, per) ==
    [kind |-> "EVIDENCE", identity |-> src, source |-> src, period |-> per]
NodeRows == {NodeRow(id) : id \in NodeIds}
EdgeRows == {EdgeRow(id) : id \in EdgeIds}
EvidenceRows == {EvidenceRow(src, per) : src \in Sources, per \in Periods}
RowAlphabet == NodeRows \cup EdgeRows \cup EvidenceRows

\* The wire grammar is ASCII: kind|identity|source|period\n for each row,
\* with the literal PDF-model header and trailer. Len therefore counts bytes.
RowWire(row) == row.kind \o "|" \o row.identity \o "|" \o row.source
                \o "|" \o row.period \o "\n"

RenderRow(row) ==
    IF RenderMode = "wrong-node" /\ row.kind = "NODE"
    THEN [row EXCEPT !.identity =
        IF row.identity = "node-a" THEN "node-b" ELSE "node-a"]
    ELSE IF RenderMode = "wrong-source" /\ row.kind = "EVIDENCE"
    THEN [row EXCEPT
        !.identity = IF row.identity = "source-a" THEN "source-b" ELSE "source-a",
        !.source = IF row.source = "source-a" THEN "source-b" ELSE "source-a"]
    ELSE IF RenderMode = "wrong-period" /\ row.kind = "EVIDENCE"
    THEN [row EXCEPT !.period = IF row.period = "period-07" THEN "period-08" ELSE "period-07"]
    ELSE row
RECURSIVE WireJoin(_)
WireJoin(rows) ==
    IF Len(rows) = 0
    THEN ""
    ELSE RowWire(Head(rows)) \o WireJoin(Tail(rows))
SerializedContent(rows) == "PDF|" \o WireJoin(rows) \o "EOF"
SerializedBytes(rows) == Len(SerializedContent(rows))
RenderProjection(rows) == [i \in 1..Len(rows) |-> RenderRow(rows[i])]

HappyRows == <<NodeRow("node-a"), NodeRow("node-b"), EdgeRow("attaches"),
              EvidenceRow("source-a", "period-07"),
              EvidenceRow("source-b", "period-08")>>
ByteRows == <<NodeRow("node-a"), EvidenceRow("source-a", "period-07")>>
RecoveryRows == <<NodeRow("node-b"), EvidenceRow("source-b", "period-08")>>
SamePeriodRows == <<EvidenceRow("source-a", "period-07"),
                    EvidenceRow("source-b", "period-07")>>
DuplicateEvidenceRows == <<EvidenceRow("source-a", "period-07"),
                           EvidenceRow("source-a", "period-07")>>
OverflowRows == <<NodeRow("node-a"), NodeRow("node-b"), NodeRow("node-c"),
                  EdgeRow("attaches"), EdgeRow("routes"),
                  EvidenceRow("source-a", "period-07")>>
ScenarioRows ==
    CASE Witness = "happy" -> HappyRows
      [] Witness = "page-boundary" -> HappyRows
      [] Witness = "page-overflow" -> OverflowRows
      [] Witness = "byte-exact" -> ByteRows
      [] Witness = "byte-short" -> ByteRows
      [] Witness = "limit" -> ByteRows
      [] Witness = "unverified" -> ByteRows
      [] Witness = "recovery" ->
          IF hadPriorSuccess /\ rejectedAfterSuccess THEN ByteRows ELSE RecoveryRows
      [] Witness = "same-period" -> SamePeriodRows
      [] Witness = "same-period-duplicate" -> DuplicateEvidenceRows
      [] Witness = "duplicate-evidence" -> DuplicateEvidenceRows
ScenarioPageItems ==
    IF Witness = "page-overflow" THEN PageCap + 1
    ELSE IF Witness = "page-boundary" THEN PageCap
    ELSE Len(ScenarioRows)
ScenarioLimit ==
    IF Witness = "byte-exact" THEN SerializedBytes(ScenarioRows)
    ELSE IF Witness = "byte-short" \/ (Witness = "recovery" /\ hadPriorSuccess
                                              /\ ~rejectedAfterSuccess)
         THEN SerializedBytes(ScenarioRows) - 1
         ELSE IF Witness = "limit" THEN SerializedBytes(ScenarioRows) - 2
              ELSE OutputCap
CountKind(rows, kind) ==
    Cardinality({i \in 1..Len(rows) : rows[i].kind = kind})
NodeCount(rows) == CountKind(rows, "NODE")
EdgeCount(rows) == CountKind(rows, "EDGE")
EvidenceCount(rows) == CountKind(rows, "EVIDENCE")
EvidenceIndices(rows) == {i \in 1..Len(rows) : rows[i].kind = "EVIDENCE"}
EvidenceRowsOf(rows) == {rows[i] : i \in EvidenceIndices(rows)}
EvidenceSources(rows) == {row.source : row \in EvidenceRowsOf(rows)}
EvidencePeriods(rows) == {row.period : row \in EvidenceRowsOf(rows)}
EvidencePairs(rows) == {<<row.identity, row.period>> : row \in EvidenceRowsOf(rows)}
DistinctEvidenceRows(rows) ==
    Cardinality(EvidencePairs(rows)) = EvidenceCount(rows)
RowsWellFormed(rows) ==
    /\ Len(rows) <= PageCap + 1
    /\ \A i \in 1..Len(rows) : rows[i] \in RowAlphabet
    /\ \A i \in EvidenceIndices(rows) : rows[i].identity = rows[i].source

Init ==
    /\ expectedRows = <<>>
    /\ renderedRows = <<>>
    /\ pageItems = 0
    /\ outputBytes = 0
    /\ outputLimit = OutputCap
    /\ phase = "idle"
    /\ docPresent = FALSE
    /\ hadPriorSuccess = FALSE
    /\ rejectedAfterSuccess = FALSE
    /\ unverified = FALSE

Load ==
    /\ phase \in {"idle", "published", "rejected", "recovered"}
    /\ expectedRows' = ScenarioRows
    /\ pageItems' = ScenarioPageItems
    /\ outputLimit' = IF Witness = "recovery" /\ hadPriorSuccess /\ rejectedAfterSuccess
                      THEN SerializedBytes(ScenarioRows)
                      ELSE ScenarioLimit
    /\ unverified' = (Witness = "unverified")
    /\ phase' = "ready"
    /\ UNCHANGED <<renderedRows, outputBytes, docPresent, hadPriorSuccess, rejectedAfterSuccess>>

Admissible ==
    /\ ~unverified
    /\ NodeCount(expectedRows) <= NodeCap
    /\ EdgeCount(expectedRows) <= EdgeCap
    /\ EvidenceCount(expectedRows) <= EvidenceCap
    /\ DistinctEvidenceRows(expectedRows)
    /\ pageItems <= PageCap
    /\ SerializedBytes(RenderProjection(expectedRows)) <= outputLimit
    /\ SerializedBytes(RenderProjection(expectedRows)) <= OutputCap
Render ==
    /\ phase = "ready"
    /\ Admissible
    /\ renderedRows' = RenderProjection(expectedRows)
    /\ outputBytes' = SerializedBytes(RenderProjection(expectedRows))
    /\ docPresent' = TRUE
    /\ hadPriorSuccess' = TRUE
    /\ phase' = IF hadPriorSuccess \/ docPresent THEN "recovered" ELSE "published"
    /\ UNCHANGED <<expectedRows, pageItems, outputLimit, rejectedAfterSuccess, unverified>>

Reject ==
    /\ phase = "ready"
    /\ ~Admissible
    /\ renderedRows' = <<>>
    /\ outputBytes' = 0
    /\ docPresent' = FALSE
    /\ hadPriorSuccess' = (hadPriorSuccess \/ docPresent)
    /\ rejectedAfterSuccess' = (rejectedAfterSuccess \/ hadPriorSuccess \/ docPresent)
    /\ phase' = "rejected"
    /\ UNCHANGED <<expectedRows, pageItems, outputLimit, unverified>>

Next == Load \/ Render \/ Reject
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Witness \in Witnesses
    /\ RenderMode \in RenderModes
    /\ NodeCap = 3
    /\ EdgeCap = 2
    /\ EvidenceCap = 2
    /\ PageCap = 5
    /\ OutputCap >= SerializedBytes(OverflowRows)
    /\ expectedRows \in Seq(RowAlphabet)
    /\ renderedRows \in Seq(RowAlphabet)
    /\ RowsWellFormed(expectedRows)
    /\ RowsWellFormed(renderedRows)
    /\ pageItems \in 0..(PageCap + 1)
    /\ outputBytes \in 0..OutputCap
    /\ outputLimit \in 0..OutputCap
    /\ phase \in Phases
    /\ docPresent \in BOOLEAN
    /\ docPresent => outputBytes > 0
    /\ phase = "idle" => outputBytes = 0 /\ renderedRows = <<>>
    /\ hadPriorSuccess \in BOOLEAN
    /\ rejectedAfterSuccess \in BOOLEAN
    /\ unverified \in BOOLEAN

Successful == phase \in {"published", "recovered"}
PublishedBounded == Successful => outputBytes <= outputLimit /\ outputBytes <= OutputCap
SinglePage == Successful => pageItems <= PageCap
IdentityPreserved == Successful => renderedRows = expectedRows
EvidenceMappingPreserved == Successful =>
    /\ \A i \in 1..Len(expectedRows) :
        expectedRows[i].kind # "EVIDENCE" \/
        <<renderedRows[i].source, renderedRows[i].period>> =
            <<expectedRows[i].source, expectedRows[i].period>>
DistinctEvidenceIdentity == Successful => DistinctEvidenceRows(expectedRows)
SamePeriodSourcesRemainDistinct == Successful =>
    /\ \A i, j \in EvidenceIndices(expectedRows) :
        i # j /\ expectedRows[i].period = expectedRows[j].period
            => expectedRows[i].identity # expectedRows[j].identity
EvidenceMappingDistinct == Successful =>
    /\ DistinctEvidenceRows(renderedRows)
    /\ EvidencePairs(renderedRows) = EvidencePairs(expectedRows)
    /\ EvidenceSources(renderedRows) = EvidenceSources(expectedRows)
    /\ EvidencePeriods(renderedRows) = EvidencePeriods(expectedRows)
NoUnverifiedSuccess == Successful => ~unverified
ByteAccounting == Successful => outputBytes = SerializedBytes(renderedRows)
PublishedDocumentComplete == Successful => docPresent /\ renderedRows = expectedRows
RejectedClears == phase = "rejected" =>
    /\ ~docPresent
    /\ outputBytes = 0
    /\ renderedRows = <<>>

ReachedHappy ==
    /\ phase = "published"
    /\ Witness = "happy"
    /\ NodeCount(expectedRows) = 2
    /\ EdgeCount(expectedRows) = 1
    /\ EvidenceCount(expectedRows) = 2
    /\ expectedRows = renderedRows
ReachedPageBoundary ==
    /\ phase = "published"
    /\ Witness = "page-boundary"
    /\ pageItems = PageCap
ReachedPageOverflow ==
    /\ phase = "rejected"
    /\ Witness = "page-overflow"
    /\ pageItems = PageCap + 1
ReachedExactBytes ==
    /\ phase = "published"
    /\ Witness = "byte-exact"
    /\ outputLimit = SerializedBytes(expectedRows)
    /\ outputBytes = outputLimit
    /\ renderedRows = expectedRows
ReachedOneByteShort ==
    /\ phase = "rejected"
    /\ Witness = "byte-short"
    /\ outputLimit + 1 = SerializedBytes(RenderProjection(expectedRows))
    /\ ~docPresent /\ outputBytes = 0 /\ renderedRows = <<>>
ReachedGeneralLimitReject ==
    /\ phase = "rejected"
    /\ Witness = "limit"
    /\ outputLimit + 2 = SerializedBytes(RenderProjection(expectedRows))
    /\ ~docPresent /\ outputBytes = 0 /\ renderedRows = <<>>
ReachedUnverifiedReject ==
    /\ phase = "rejected"
    /\ Witness = "unverified"
    /\ unverified
ReachedCleanReplacementReject ==
    /\ phase = "rejected" /\ Witness = "recovery" /\ rejectedAfterSuccess
    /\ outputLimit + 1 = SerializedBytes(expectedRows)
    /\ expectedRows = RecoveryRows
    /\ ~docPresent /\ outputBytes = 0 /\ renderedRows = <<>>
ReachedRecovery ==
    /\ phase = "recovered" /\ Witness = "recovery" /\ hadPriorSuccess /\ rejectedAfterSuccess /\ docPresent
    /\ expectedRows = ByteRows
    /\ outputLimit = SerializedBytes(expectedRows)
    /\ outputBytes = outputLimit
    /\ renderedRows = expectedRows
ReachedSamePeriodDistinctSources ==
    /\ phase = "published" /\ Witness = "same-period"
    /\ EvidenceCount(expectedRows) = 2
    /\ Cardinality(EvidencePairs(expectedRows)) = 2
    /\ Cardinality(EvidencePeriods(expectedRows)) = 1
    /\ Cardinality(EvidenceSources(expectedRows)) = 2
    /\ SamePeriodSourcesRemainDistinct
    /\ renderedRows = expectedRows
ReachedSamePeriodDuplicateReject ==
    /\ phase = "rejected" /\ Witness = "same-period-duplicate"
    /\ expectedRows = DuplicateEvidenceRows
    /\ EvidenceCount(expectedRows) = 2
    /\ Cardinality(EvidencePeriods(expectedRows)) = 1
    /\ Cardinality(EvidenceSources(expectedRows)) = 1
    /\ ~DistinctEvidenceRows(expectedRows)
    /\ ~docPresent /\ outputBytes = 0 /\ renderedRows = <<>>
ReachedDuplicateEvidenceReject ==
    /\ phase = "rejected" /\ Witness = "duplicate-evidence"
    /\ expectedRows = DuplicateEvidenceRows
    /\ ~docPresent /\ outputBytes = 0 /\ renderedRows = <<>>
NotReachedSamePeriodDistinctSources == ~ReachedSamePeriodDistinctSources
NotReachedSamePeriodDuplicateReject == ~ReachedSamePeriodDuplicateReject
NotReachedDuplicateEvidenceReject == ~ReachedDuplicateEvidenceReject
ReachedIdentityMismatch == Successful /\ RenderMode = "wrong-node" /\ renderedRows # expectedRows
ReachedSourceMismatch ==
    Successful /\ RenderMode = "wrong-source" /\ \E i \in 1..Len(expectedRows) :
        expectedRows[i].kind = "EVIDENCE" /\ renderedRows[i].source # expectedRows[i].source
ReachedPeriodMismatch ==
    Successful /\ RenderMode = "wrong-period" /\ \E i \in 1..Len(expectedRows) :
        expectedRows[i].kind = "EVIDENCE" /\ renderedRows[i].period # expectedRows[i].period

NotReachedHappy == ~ReachedHappy
NotReachedPageBoundary == ~ReachedPageBoundary
NotReachedPageOverflow == ~ReachedPageOverflow
NotReachedExactBytes == ~ReachedExactBytes
NotReachedOneByteShort == ~ReachedOneByteShort
NotReachedGeneralLimitReject == ~ReachedGeneralLimitReject
NotReachedUnverifiedReject == ~ReachedUnverifiedReject
NotReachedCleanReplacementReject == ~ReachedCleanReplacementReject
NotReachedRecovery == ~ReachedRecovery
NotReachedIdentityMismatch == ~ReachedIdentityMismatch
NotReachedSourceMismatch == ~ReachedSourceMismatch
NotReachedPeriodMismatch == ~ReachedPeriodMismatch
====
