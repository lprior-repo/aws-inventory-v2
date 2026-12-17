---- MODULE AssessmentAio03 ----
EXTENDS Naturals

CONSTANT MaxSourceLength

RuntimeIds == {"python3.13", "nodejs", "provided.al2", "nodejs22.x", "runtime.unknown",
               "Python3.13", "python3.test", "python", ""}
SupportedRuntimes == {"python3.13", "nodejs", "provided.al2", "nodejs22.x"}
RuntimeOk(r) == r \in SupportedRuntimes

Kinds == {"Deprecation", "Block", "StandardSupportEnd", "ExtendedSupportEnd"}
SupportedKinds == {"Deprecation", "Block"}
KindOk(k) == k \in SupportedKinds

Dates == {"2031-04-05", "2031-10-05", "2032-02-29", "2032-02-30", "2032-03-01",
          "2031-04-31", "2031-13-01", ""}
SupportedDates == {"2031-04-05", "2031-10-05", "2032-02-29", "2032-03-01"}
DateOk(d) == d \in SupportedDates

SourceLengths == {0, 1, 2, MaxSourceLength - 1, MaxSourceLength, MaxSourceLength + 1}

\* The provenance byte limit exceeded by exactly one byte.
SourceTooLongRow ==
    [runtime |-> "nodejs22.x", kind |-> "Deprecation", date |-> "2031-04-05",
     sourceLen |-> MaxSourceLength + 1]

\* Known runtime milestone row that must be retained exactly.
HappyRow ==
    [runtime |-> "python3.13", kind |-> "Deprecation", date |-> "2031-04-05", sourceLen |-> 1]

\* Block milestone: its date must land in the block slot, not the deprecation one.
BlockRow ==
    [runtime |-> "nodejs", kind |-> "Block", date |-> "2031-10-05",
     sourceLen |-> MaxSourceLength]

NearLimitRow ==
    [runtime |-> "nodejs", kind |-> "Deprecation", date |-> "2031-10-05",
     sourceLen |-> MaxSourceLength - 1]

\* Real leap day accepted at the provenance limit; block date stays absent.
BoundaryRow ==
    [runtime |-> "nodejs22.x", kind |-> "Deprecation", date |-> "2032-02-29",
     sourceLen |-> MaxSourceLength]

ProvidedRow ==
    [runtime |-> "provided.al2", kind |-> "Block", date |-> "2032-03-01", sourceLen |-> 2]

\* Four independent defects at once; carried only by the precedence oracle.
UnknownAdverseRow ==
    [runtime |-> "runtime.unknown", kind |-> "ExtendedSupportEnd", date |-> "2032-02-30",
     sourceLen |-> 0]

\* Adverse witness: otherwise fully valid, the runtime id alone is unsupported.
UnknownRow ==
    [runtime |-> "runtime.unknown", kind |-> "Deprecation", date |-> "2031-04-05",
     sourceLen |-> 1]

\* Case-sensitive allowlist: a case-folding regression accepts this row.
WrongCaseRow ==
    [runtime |-> "Python3.13", kind |-> "Deprecation", date |-> "2031-04-05", sourceLen |-> 1]

\* Prefix matching regression accepts this row.
UnknownVariantRow ==
    [runtime |-> "python3.test", kind |-> "Deprecation", date |-> "2031-04-05", sourceLen |-> 1]

\* The bare family name is not a runtime id.
UnknownPythonRow ==
    [runtime |-> "python", kind |-> "Deprecation", date |-> "2031-04-05", sourceLen |-> 1]

\* An empty runtime id is unsupported input, never a wildcard.
UnknownEmptyRuntimeRow ==
    [runtime |-> "", kind |-> "Deprecation", date |-> "2031-04-05", sourceLen |-> 1]

KindPriorityRow ==
    [runtime |-> "python3.13", kind |-> "ExtendedSupportEnd", date |-> "2032-02-30",
     sourceLen |-> 0]

DatePriorityRow ==
    [runtime |-> "python3.13", kind |-> "Block", date |-> "2032-02-30", sourceLen |-> 0]

DateBeforeSourceLimitRow ==
    [runtime |-> "python3.13", kind |-> "Block", date |-> "2032-02-30",
     sourceLen |-> MaxSourceLength + 1]

\* Valid runtime, kind and date but no provenance: a provenance rejection that
\* must not be reported as an unsupported runtime.
MissingSourceRow ==
    [runtime |-> "nodejs22.x", kind |-> "Deprecation", date |-> "2031-04-05", sourceLen |-> 0]

\* One day past the accepted leap-day milestone: adjacent and invalid.
AdjacentInvalidDateRow ==
    [runtime |-> "nodejs22.x", kind |-> "Deprecation", date |-> "2032-02-30", sourceLen |-> 1]

\* Out-of-range month, otherwise fully valid: parser boundary, not admission.
InvalidMonthRow ==
    [runtime |-> "nodejs22.x", kind |-> "Deprecation", date |-> "2031-13-01", sourceLen |-> 1]

\* Empty date is missing evidence, never a zero-valued milestone.
EmptyDateRow ==
    [runtime |-> "nodejs22.x", kind |-> "Deprecation", date |-> "", sourceLen |-> 1]

\* Day 31 of a thirty-day month with no provenance: both invalid date and
\* missing source hold, and the date check must win. The success/failure boolean
\* alone cannot distinguish the two errors here.
DateOverlapRow ==
    [runtime |-> "python3.13", kind |-> "Deprecation", date |-> "2031-04-31",
     sourceLen |-> 0]

Rows ==
    {HappyRow, BlockRow, NearLimitRow, BoundaryRow, ProvidedRow, UnknownAdverseRow,
     UnknownRow, WrongCaseRow, UnknownVariantRow, UnknownPythonRow,
     UnknownEmptyRuntimeRow, KindPriorityRow, DatePriorityRow,
     DateBeforeSourceLimitRow, MissingSourceRow, SourceTooLongRow,
     AdjacentInvalidDateRow, InvalidMonthRow, EmptyDateRow, DateOverlapRow}

NoRow == [runtime |-> "none", kind |-> "none", date |-> "none", sourceLen |-> 0]

\* The transition function under test. Safety is stated independently of this
\* definition, so a mutation here cannot satisfy both sides.
ErrorFor(row) ==
    IF ~RuntimeOk(row.runtime) THEN "UnsupportedRuntime"
    ELSE IF ~KindOk(row.kind) THEN "UnsupportedMilestoneKind"
    ELSE IF ~DateOk(row.date) THEN "InvalidDate"
    ELSE IF row.sourceLen = 0 THEN "MissingSourceId"
    ELSE IF row.sourceLen > MaxSourceLength THEN "SourceIdTooLong"
    ELSE "none"

OutcomeFor(row) ==
    IF ErrorFor(row) = "none" THEN "accepted" ELSE "rejected"

\* Independent admission oracle, stated from raw row fields without ErrorFor or
\* OutcomeFor.
Admissible(row) ==
    /\ row.runtime \in SupportedRuntimes
    /\ row.kind \in SupportedKinds
    /\ row.date \in SupportedDates
    /\ row.sourceLen \in 1..MaxSourceLength

VARIABLES phase, attemptNo, current, previous, outcome, previousOutcome,
          error, published, deprecation, block, previousPublished,
          previousDeprecation, previousBlock, successStreak, previousSuccessStreak

vars == <<phase, attemptNo, current, previous, outcome, previousOutcome,
          error, published, deprecation, block, previousPublished,
          previousDeprecation, previousBlock, successStreak, previousSuccessStreak>>

Init ==
    /\ phase = "ready"
    /\ attemptNo = 0
    /\ current = NoRow
    /\ previous = NoRow
    /\ outcome = "none"
    /\ previousOutcome = "none"
    /\ error = "none"
    /\ published = NoRow
    /\ deprecation = "absent"
    /\ block = "absent"
    /\ previousPublished = NoRow
    /\ previousDeprecation = "absent"
    /\ previousBlock = "absent"
    /\ successStreak = 0
    /\ previousSuccessStreak = 0

MilestoneProjection(runtime, kind, canonicalDate, sourceUtf8ByteLength) ==
    [runtime |-> runtime, kind |-> kind, date |-> canonicalDate,
     sourceLen |-> sourceUtf8ByteLength]

ParseLambdaMilestoneReturnAssumingAllocation(row) ==
    IF OutcomeFor(row) = "accepted"
    THEN MilestoneProjection(row.runtime, row.kind, row.date, row.sourceLen)
    ELSE NoRow

Attempt(row) ==
    /\ row \in Rows
    /\ phase = "ready"
    /\ attemptNo < 3
    /\ previous' = current
    /\ previousOutcome' = outcome
    /\ previousSuccessStreak' = successStreak
    /\ previousPublished' = published
    /\ previousDeprecation' = deprecation
    /\ previousBlock' = block
    /\ attemptNo' = attemptNo + 1
    /\ current' = row
    /\ outcome' = OutcomeFor(row)
    /\ error' = ErrorFor(row)
    /\ successStreak' =
        IF OutcomeFor(row) = "accepted"
        THEN IF outcome = "accepted" /\ current = row
             THEN IF successStreak < 2 THEN successStreak + 1 ELSE 2
             ELSE 1
        ELSE 0
    /\ published' = ParseLambdaMilestoneReturnAssumingAllocation(row)
    /\ deprecation' = IF published'.kind = "Deprecation" THEN published'.date ELSE "absent"
    /\ block' = IF published'.kind = "Block" THEN published'.date ELSE "absent"
    /\ phase' = "ready"

Finish ==
    /\ phase = "ready"
    /\ outcome # "none"
    /\ phase' = "done"
    /\ UNCHANGED <<attemptNo, current, previous, outcome, previousOutcome, error,
                   published, deprecation, block, previousPublished, previousDeprecation,
                   previousBlock, successStreak, previousSuccessStreak>>

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

AttemptNext == \E row \in Rows : Attempt(row)

Next ==
    \/ AttemptNext
    \/ Finish
    \/ Terminal

Spec == Init /\ [][Next]_vars


TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ attemptNo \in 0..3
    /\ current \in Rows \cup {NoRow}
    /\ previous \in Rows \cup {NoRow}
    /\ outcome \in {"none", "accepted", "rejected"}
    /\ previousOutcome \in {"none", "accepted", "rejected"}
    /\ error \in {"none", "UnsupportedRuntime", "UnsupportedMilestoneKind",
                  "InvalidDate", "MissingSourceId", "SourceIdTooLong"}
    /\ published \in Rows \cup {NoRow}
    /\ deprecation \in {"absent"} \cup Dates
    /\ block \in {"absent"} \cup Dates
    /\ previousPublished \in Rows \cup {NoRow}
    /\ previousDeprecation \in {"absent"} \cup Dates
    /\ previousBlock \in {"absent"} \cup Dates
    /\ successStreak \in 0..2
    /\ previousSuccessStreak \in 0..2
    /\ \A row \in Rows :
        /\ row.runtime \in RuntimeIds
        /\ row.sourceLen \in SourceLengths

\* ---------- Independent admission oracles ----------
\* Each of these is stated from raw row fields, never from ErrorFor/OutcomeFor,
\* so a special case that only fits one concrete fixture cannot satisfy them.

IndependentAdmissionGate ==
    ((outcome = "accepted") <=>
     (current \in Rows /\ Admissible(current)))

IndependentRuntimeRejection ==
    /\ ((current \in Rows /\ current.runtime \notin SupportedRuntimes) =>
            (outcome = "rejected"
             /\ error = "UnsupportedRuntime"
             /\ published = NoRow
             /\ deprecation = "absent"
             /\ block = "absent"))
    /\ ((current \in Rows /\ current.runtime \in SupportedRuntimes) =>
            error # "UnsupportedRuntime")

IndependentKindRejection ==
    ((current \in Rows
      /\ current.runtime \in SupportedRuntimes
      /\ current.kind \notin SupportedKinds) =>
            (outcome = "rejected"
             /\ error = "UnsupportedMilestoneKind"
             /\ published = NoRow))

IndependentDateRejection ==
    ((current \in Rows
      /\ current.runtime \in SupportedRuntimes
      /\ current.kind \in SupportedKinds
      /\ current.date \notin SupportedDates) =>
            (outcome = "rejected"
             /\ error = "InvalidDate"
             /\ published = NoRow))

IndependentSourceRejection ==
    /\ ((current \in Rows
         /\ current.runtime \in SupportedRuntimes
         /\ current.kind \in SupportedKinds
         /\ current.date \in SupportedDates
         /\ current.sourceLen = 0) =>
            (outcome = "rejected"
             /\ error = "MissingSourceId"
             /\ published = NoRow))
    /\ ((current \in Rows
         /\ current.runtime \in SupportedRuntimes
         /\ current.kind \in SupportedKinds
         /\ current.date \in SupportedDates
         /\ current.sourceLen > MaxSourceLength) =>
            (outcome = "rejected"
             /\ error = "SourceIdTooLong"
             /\ published = NoRow))

PreviousAdmissionOracle ==
    ((previousOutcome = "accepted") <=>
     (previous \in Rows /\ Admissible(previous)))

PreviousUnsupportedRuntimeRejected ==
    ((previous \in Rows /\ previous.runtime \notin SupportedRuntimes) =>
        (previousOutcome = "rejected"
         /\ previousPublished = NoRow))

DecisionConsistency ==
    /\ ((error = "none") <=> (outcome # "rejected"))
    /\ ((published # NoRow) <=> (outcome = "accepted"))

OutcomeMatchesInput ==
    (IF current = NoRow
     THEN (outcome = "none" /\ error = "none")
     ELSE (outcome = OutcomeFor(current) /\ error = ErrorFor(current)))

\* Exact error per multi-defect fixture: this is what a success/failure boolean
\* cannot check. DateOverlapRow is the overlapping-date case where only the
\* date-before-source precedence distinguishes the two rejections.
ErrorPrecedence ==
    /\ (current = UnknownAdverseRow => error = "UnsupportedRuntime")
    /\ (current = WrongCaseRow => error = "UnsupportedRuntime")
    /\ (current = UnknownVariantRow => error = "UnsupportedRuntime")
    /\ (current = UnknownPythonRow => error = "UnsupportedRuntime")
    /\ (current = UnknownEmptyRuntimeRow => error = "UnsupportedRuntime")
    /\ (current = KindPriorityRow => error = "UnsupportedMilestoneKind")
    /\ (current = DatePriorityRow => error = "InvalidDate")
    /\ (current = DateBeforeSourceLimitRow => error = "InvalidDate")
    /\ (current = AdjacentInvalidDateRow => error = "InvalidDate")
    /\ (current = InvalidMonthRow => error = "InvalidDate")
    /\ (current = EmptyDateRow => error = "InvalidDate")
    /\ (current = DateOverlapRow => error = "InvalidDate")
    /\ (current = MissingSourceRow => error = "MissingSourceId")
    /\ (current = SourceTooLongRow => error = "SourceIdTooLong")

\* ---------- Visible publication: whole, exact, never a staged value ----------

NoPublicationBeforeDecision ==
    ((outcome = "none") =>
        (published = NoRow
         /\ deprecation = "absent"
         /\ block = "absent"))

NoStalePublication ==
    (IF outcome = "accepted"
     THEN (published # NoRow /\ current # NoRow)
     ELSE (published = NoRow
           /\ deprecation = "absent"
           /\ block = "absent"))

NoStalePublicationAfterSuccess ==
    ((previousOutcome = "accepted") /\ (outcome = "rejected") =>
        (published = NoRow
         /\ deprecation = "absent"
         /\ block = "absent"))

AcceptedExactRetention ==
    (IF outcome = "accepted"
     THEN (/\ current # NoRow
           /\ published = current
           /\ deprecation = (IF current.kind = "Deprecation" THEN current.date ELSE "absent")
           /\ block = (IF current.kind = "Block" THEN current.date ELSE "absent"))
     ELSE TRUE)

PreviousPublicationExactness ==
    (IF previousOutcome = "accepted"
     THEN (/\ previousPublished = previous
           /\ previousDeprecation = (IF previous.kind = "Deprecation" THEN previous.date ELSE "absent")
           /\ previousBlock = (IF previous.kind = "Block" THEN previous.date ELSE "absent"))
     ELSE (previousPublished = NoRow
           /\ previousDeprecation = "absent"
           /\ previousBlock = "absent"))

\* The visible slot only ever holds the just-decided row or nothing: it is
\* replaced whole, never partially rewritten (no staged or half-built value),
\* and it never lags behind the decision it is supposed to publish.
VisiblePublicationReplacement ==
    ((published # previousPublished) =>
        (published = NoRow \/ published = current))

PublicationNotStaging ==
    ((published # NoRow) =>
        (published.runtime \in SupportedRuntimes
         /\ published.kind \in SupportedKinds
         /\ published.date \in SupportedDates
         /\ published.sourceLen \in 1..MaxSourceLength))

NoUnsupportedPublication ==
    /\ ((published # NoRow) => published.runtime \in SupportedRuntimes)
    /\ ((previousPublished # NoRow) => previousPublished.runtime \in SupportedRuntimes)

\* Both slots agree with the visible row, and each slot matches the row's kind:
\* a block date can never surface in the deprecation slot or vice versa.
PublicationFieldsCoherent ==
    /\ ((deprecation # "absent") =>
            (published # NoRow
             /\ published.kind = "Deprecation"
             /\ deprecation = published.date))
    /\ ((block # "absent") =>
            (published # NoRow
             /\ published.kind = "Block"
             /\ block = published.date))
    /\ ((published # NoRow /\ published.kind = "Deprecation") =>
            (deprecation = published.date /\ block = "absent"))
    /\ ((published # NoRow /\ published.kind = "Block") =>
            (block = published.date /\ deprecation = "absent"))

DeprecationBlockExclusive ==
    ~((deprecation # "absent") /\ (block # "absent"))

\* ---------- Boundary witnesses on the accepted row ----------

BoundaryDeprecationNoBlock ==
    ((outcome = "accepted" /\ current \in Rows /\ current.kind = "Deprecation") =>
        (deprecation = current.date /\ block = "absent"))

BoundaryBlockNoDeprecation ==
    ((outcome = "accepted" /\ current \in Rows /\ current.kind = "Block") =>
        (block = current.date /\ deprecation = "absent"))

\* ---------- Repeat evidence ----------

ConsecutiveSuccessExactness ==
    ((successStreak = 2) =>
        (outcome = "accepted"
         /\ previousOutcome = "accepted"
         /\ previous = current))

RepeatedAcceptanceStable ==
    ((successStreak = 2) =>
        (previousPublished = published
         /\ published # NoRow
         /\ published = current))

RejectionResetsStreak ==
    ((outcome = "rejected") => (successStreak = 0))

PositiveStreakNeedsPublication ==
    ((successStreak > 0) =>
        (published = current /\ current # NoRow))

\* ---------- Witnesses ----------

ReachedHappy ==
    /\ attemptNo = 2
    /\ previousSuccessStreak = 1
    /\ previous = HappyRow
    /\ previousOutcome = "accepted"
    /\ previousPublished = HappyRow
    /\ previousDeprecation = "2031-04-05"
    /\ previousBlock = "absent"
    /\ current = HappyRow
    /\ outcome = "accepted"
    /\ error = "none"
    /\ published = HappyRow
    /\ deprecation = "2031-04-05"
    /\ block = "absent"
    /\ successStreak = 2

\* Program order valid, repeat, then immediately rejected: attempt 3 is the
\* otherwise-valid row whose runtime id alone is unsupported, and no prior
\* success stays visible.
ReachedFailure ==
    /\ attemptNo = 3
    /\ previousSuccessStreak = 2
    /\ previous = HappyRow
    /\ previousOutcome = "accepted"
    /\ previousPublished = HappyRow
    /\ previousDeprecation = "2031-04-05"
    /\ previousBlock = "absent"
    /\ current = UnknownRow
    /\ outcome = "rejected"
    /\ error = "UnsupportedRuntime"
    /\ successStreak = 0
    /\ published = NoRow
    /\ deprecation = "absent"
    /\ block = "absent"

\* Boundary: a real leap-day deprecation at the byte limit is retained with the
\* block date absent, then the adjacent invalid date is rejected without
\* reviving the publication.
ReachedEdge ==
    /\ attemptNo = 2
    /\ previousSuccessStreak = 1
    /\ previous = BoundaryRow
    /\ previousOutcome = "accepted"
    /\ previousPublished = BoundaryRow
    /\ previousDeprecation = "2032-02-29"
    /\ previousBlock = "absent"
    /\ current = AdjacentInvalidDateRow
    /\ outcome = "rejected"
    /\ error = "InvalidDate"
    /\ successStreak = 0
    /\ published = NoRow
    /\ deprecation = "absent"
    /\ block = "absent"

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge


====
