---- MODULE AssessmentAib04 ----
EXTENDS Naturals, Sequences

\* Bounded CUR2 -> normalized CUR line adapter (assessment aib04).
\*
\* Type discipline, repairing the TLC failure recorded in
\* target/tla/assessment_aib04/AssessmentAib04.log and the three sibling
\* failure logs:
\* 1. Every value slot (line item type, resource, usage interval, decimal
\*    amount) is an element of ONE record domain with consistent field
\*    types: {tag, text, units, fraction, start, finish}.  Absent is a typed
\*    sentinel in that same domain, so absent evidence is never zero, never
\*    a fabricated resource, and never compared against a scalar.
\* 2. Every adapter outcome is a record with ONE domain
\*    {kind, line, sourceRow, field}, so NoResult, LineOutcome and RowError
\*    are compared directly and `outcome.line` is total.
\* 3. NoLine is a typed line sentinel in the normalized-line domain
\*    {lineType, lineItemType, resource, interval, amount}; NoRow is a
\*    typed row sentinel in the row domain
\*    {lineItemType, resource, interval, amount}.
\* 4. Every quantifier whose value is conjoined with something else is
\*    wrapped in parentheses.  TLA+ extends a quantifier body maximally, so
\*    "\A i \in S : P" followed by "/\ Q" would otherwise absorb Q into the
\*    loop body and silently drop Q when the range is empty.
\* 5. Every subscript and projection is behind a guard, so no expression
\*    compares or extends incompatible values.

Txt(s) ==
  [tag |-> "Text", text |-> s, units |-> 0, fraction |-> 0,
   start |-> 0, finish |-> 0]

Amt(u, f) ==
  [tag |-> "Amount", text |-> "", units |-> u, fraction |-> f,
   start |-> 0, finish |-> 0]

Ivl(a, b) ==
  [tag |-> "Interval", text |-> "", units |-> 0, fraction |-> 0,
   start |-> a, finish |-> b]

Absent ==
  [tag |-> "Absent", text |-> "", units |-> 0, fraction |-> 0,
   start |-> 0, finish |-> 0]

CurLine == "CUR-Line"

Row(lineItemType, resource, interval, amount) ==
  [lineItemType |-> lineItemType, resource |-> resource,
   interval |-> interval, amount |-> amount]

NoRow == Row(Absent, Absent, Absent, Absent)

\* Finite representative CUR2 input values.
TypeValues == {Txt("Usage"), Txt("Fee")}
ResourceValues == {Txt("res-alpha"), Txt("res-beta")}
Intervals == {Ivl(0, 1), Ivl(1, 2)}
BadInterval == Ivl(2, 1)
Amounts == {Amt(12, 34), Amt(7, 5)}

ValidRowsWithResource ==
  { Row(t, r, i, a) :
      t \in TypeValues, r \in ResourceValues, i \in Intervals, a \in Amounts }

\* Boundary case: optional resource absent; the line is retained without a
\* fabricated resource.
ValidRowsWithoutResource ==
  { Row(t, Absent, i, a) :
      t \in TypeValues, i \in Intervals, a \in Amounts }

InvalidMissingType ==
  { Row(Absent, r, i, a) :
      r \in ResourceValues, i \in Intervals, a \in Amounts }

InvalidBadInterval ==
  { Row(t, r, BadInterval, a) :
      t \in TypeValues, r \in ResourceValues, a \in Amounts }

InvalidMissingAmount ==
  { Row(t, r, i, Absent) :
      t \in TypeValues, r \in ResourceValues, i \in Intervals }

\* Distinct sentinel tags keep the three invalid families pairwise disjoint,
\* so every invalid row carries exactly one defect.
InvalidRows ==
  InvalidMissingType \cup InvalidBadInterval \cup InvalidMissingAmount

ValidRows ==
  ValidRowsWithResource \cup ValidRowsWithoutResource

InputRows == ValidRows \cup InvalidRows

\* Row-specific failing required field.  Valid rows report "none".
ErrorField(row) ==
  IF row.lineItemType = Absent
  THEN "lineItemType"
  ELSE IF row.interval \notin Intervals
       THEN "interval"
       ELSE IF row.amount = Absent
            THEN "amount"
            ELSE "none"

NamedFieldInvalid(row) ==
  \/ (ErrorField(row) = "lineItemType" /\ row.lineItemType = Absent)
  \/ (ErrorField(row) = "interval" /\ row.interval \notin Intervals)
  \/ (ErrorField(row) = "amount" /\ row.amount = Absent)

\* CUR2 row -> normalized CUR line.  Line item type, resource (Absent stays
\* Absent), usage interval and decimal amount are preserved verbatim.
NormalizeRow(row) ==
  [lineType |-> CurLine,
   lineItemType |-> row.lineItemType,
   resource |-> row.resource,
   interval |-> row.interval,
   amount |-> row.amount]

NormalizedWithResource ==
  { NormalizeRow(row) : row \in ValidRowsWithResource }

NormalizedWithoutResource ==
  { NormalizeRow(row) : row \in ValidRowsWithoutResource }

NormalizedLines ==
  NormalizedWithResource \cup NormalizedWithoutResource

NoLine ==
  [lineType |-> "None",
   lineItemType |-> Absent, resource |-> Absent,
   interval |-> Absent, amount |-> Absent]

\* Adapter outcomes: one record domain {kind, line, sourceRow, field}.
LineOutcome(row) ==
  [kind |-> "Line", line |-> NormalizeRow(row), sourceRow |-> row,
   field |-> "none"]

RowError(row) ==
  [kind |-> "RowError", line |-> NoLine, sourceRow |-> row,
   field |-> ErrorField(row)]

NoResult ==
  [kind |-> "NoResult", line |-> NoLine, sourceRow |-> NoRow,
   field |-> "none"]

LineOutcomesWithResource ==
  { LineOutcome(row) : row \in ValidRowsWithResource }

LineOutcomesWithoutResource ==
  { LineOutcome(row) : row \in ValidRowsWithoutResource }

LineOutcomes ==
  LineOutcomesWithResource \cup LineOutcomesWithoutResource

RowErrors == { RowError(row) : row \in InvalidRows }

Results == {NoResult} \cup LineOutcomes \cup RowErrors

\* Total adaptation function: invalid row -> row-specific error; valid row,
\* with or without resource -> normalized line; anything else -> NoResult.
Adapter(row) ==
  IF row \in InvalidRows
  THEN RowError(row)
  ELSE IF row \in ValidRows
       THEN LineOutcome(row)
       ELSE NoResult

\* Preserved through every attempt; no adaptation action may mutate these.
PreservedLedger ==
  [reconciliation |-> [units |-> 120, fraction |-> 0],
   unallocated |-> [units |-> 5, fraction |-> 25],
   commitments |-> [units |-> 40, fraction |-> 10],
   netRealizedSavings |-> [units |-> 3, fraction |-> 75],
   unitCosts |-> [units |-> 2, fraction |-> 50],
   aiCosts |-> [units |-> 1, fraction |-> 25]]

VARIABLES result, committed, lastInput, acceptedRow, ledger

vars == <<result, committed, lastInput, acceptedRow, ledger>>

Init ==
  /\ result = NoResult
  /\ committed = <<>>
  /\ lastInput = NoRow
  /\ acceptedRow = NoRow
  /\ ledger = PreservedLedger

\* Success case: CUR2 row with resource -> normalized line with resource.
AcceptFirst(row) ==
  /\ row \in ValidRowsWithResource
  /\ result = NoResult
  /\ committed = <<>>
  /\ lastInput = NoRow
  /\ acceptedRow = NoRow
  /\ UNCHANGED ledger
  /\ LET out == LineOutcome(row) IN
       (/\ result' = out
        /\ committed' = <<out>>
        /\ lastInput' = row
        /\ acceptedRow' = row)

\* Boundary case: optional resource absent -> line retained without resource.
Boundary(row) ==
  /\ row \in ValidRowsWithoutResource
  /\ result = NoResult
  /\ committed = <<>>
  /\ lastInput = NoRow
  /\ acceptedRow = NoRow
  /\ UNCHANGED ledger
  /\ LET out == LineOutcome(row) IN
       (/\ result' = out
        /\ committed' = <<out>>
        /\ lastInput' = row
        /\ acceptedRow' = row)

\* The accepted case repeated through the consuming boundary with the very
\* same row: the observable result is preserved and the published history is
\* two copies of that one line.
AcceptRepeat(row) ==
  /\ row \in ValidRowsWithResource
  /\ row = lastInput
  /\ row = acceptedRow
  /\ Len(committed) = 1
  /\ result = LineOutcome(row)
  /\ UNCHANGED ledger
  /\ result' = result
  /\ committed' = Append(committed, result)
  /\ lastInput' = row
  /\ acceptedRow' = row

\* Adverse case: invalid required CUR2 field -> row-specific error, run
\* immediately after a valid accepted call (resource-bearing acceptance,
\* resource-absent boundary acceptance, or the repeated acceptance).
\* Nothing is published: committed and the accepted row are unchanged, so
\* the rejected call neither reuses nor overwrites a stale successful result
\* and produces no partial publication.
Adverse(row) ==
  /\ row \in InvalidRows
  /\ lastInput = acceptedRow
  /\ acceptedRow \in ValidRows
  /\ Len(committed) \in 1..2
  /\ (IF Len(committed) = 1 THEN result = committed[1]
      ELSE IF Len(committed) = 2 THEN result = committed[2]
      ELSE FALSE)
  /\ UNCHANGED committed
  /\ UNCHANGED acceptedRow
  /\ UNCHANGED ledger
  /\ result' = RowError(row)
  /\ lastInput' = row

\* A completed observation may stutter; it publishes nothing.
Terminal ==
  /\ result.kind \in {"Line", "RowError"}
  /\ UNCHANGED vars

Next ==
  \/ (\E row \in ValidRowsWithResource : AcceptFirst(row))
  \/ (\E row \in ValidRowsWithoutResource : Boundary(row))
  \/ (\E row \in ValidRowsWithResource : AcceptRepeat(row))
  \/ (\E row \in InvalidRows : Adverse(row))
  \/ Terminal

Spec == Init /\ [][Next]_vars

CommittedOneIsResult ==
  IF Len(committed) = 1 THEN committed[1] = result ELSE FALSE

CommittedTwoEqualResult ==
  IF Len(committed) = 2
  THEN (committed[1] = result /\ committed[2] = result)
  ELSE FALSE

CommittedIsAcceptedLine ==
  (\A i \in 1..Len(committed) :
       committed[i] = LineOutcome(acceptedRow))

\* During a rejection the published history is still exactly the accepted
\* line(s): all entries normalize one valid accepted row, and the observable
\* resource of that line is either a real resource or the typed Absent.
FailureCommittedOK ==
  IF Len(committed) \in 1..2
  THEN (/\ acceptedRow \in ValidRows
        /\ CommittedIsAcceptedLine
        /\ committed[1].line \in NormalizedLines
        /\ (committed[1].line \in NormalizedWithResource
            \/ committed[1].line \in NormalizedWithoutResource)
        /\ committed[1].line.resource = acceptedRow.resource
        /\ (IF Len(committed) = 2
            THEN committed[1] = committed[2]
            ELSE TRUE))
  ELSE FALSE

HappyFirstExact ==
  /\ result.kind = "Line"
  /\ result.line.lineType = CurLine
  /\ result.line.resource \in ResourceValues
  /\ result.line.resource = result.sourceRow.resource
  /\ result.sourceRow \in ValidRowsWithResource
  /\ CommittedOneIsResult

HappyExact ==
  /\ result.kind = "Line"
  /\ result.line.lineType = CurLine
  /\ result.line.resource \in ResourceValues
  /\ result.line.resource = result.sourceRow.resource
  /\ result.sourceRow \in ValidRowsWithResource
  /\ CommittedTwoEqualResult

FailureExact ==
  /\ result.kind = "RowError"
  /\ result.line = NoLine
  /\ FailureCommittedOK
  /\ result.sourceRow \in InvalidRows
  /\ result.field = ErrorField(result.sourceRow)
  /\ NamedFieldInvalid(result.sourceRow)
  /\ result.sourceRow = lastInput
  /\ result.sourceRow # acceptedRow

EdgeExact ==
  /\ result.kind = "Line"
  /\ result.line.lineType = CurLine
  /\ result.line.resource = Absent
  /\ result.line.resource = result.sourceRow.resource
  /\ result.sourceRow \in ValidRowsWithoutResource
  /\ CommittedOneIsResult

TypeOK ==
  /\ result \in Results
  /\ result.field \in {"none", "lineItemType", "interval", "amount"}
  /\ Len(committed) <= 2
  /\ (\A i \in 1..Len(committed) : committed[i] \in LineOutcomes)
  /\ lastInput \in InputRows \cup {NoRow}
  /\ acceptedRow \in ValidRows \cup {NoRow}
  /\ result.sourceRow \in InputRows \cup {NoRow}
  /\ ledger = PreservedLedger

\* Published history is the accepted line, unaffected by any rejection.
HistoryOK ==
  /\ Len(committed) <= 2
  /\ (IF Len(committed) = 0
      THEN (/\ result = NoResult
            /\ lastInput = NoRow
            /\ acceptedRow = NoRow)
      ELSE (/\ acceptedRow \in ValidRows
            /\ CommittedIsAcceptedLine))

RetentionOK ==
  /\ (IF result \in LineOutcomes
      THEN (IF Len(committed) \in 1..2
            THEN committed[Len(committed)] = result
            ELSE FALSE)
      ELSE TRUE)
  /\ (IF result.kind = "RowError"
      THEN FailureCommittedOK
      ELSE TRUE)

RejectionOK ==
  IF result.kind = "RowError"
  THEN (/\ result.sourceRow \in InvalidRows
        /\ result.field = ErrorField(result.sourceRow)
        /\ NamedFieldInvalid(result.sourceRow)
        /\ result.line = NoLine
        /\ result.sourceRow = lastInput)
  ELSE TRUE

NoStaleOK ==
  IF result.kind = "RowError"
  THEN (/\ Len(committed) \in 1..2
        /\ (\A i \in 1..Len(committed) : committed[i] # result)
        /\ (\A i \in 1..Len(committed) : committed[i] \notin RowErrors)
        /\ result.sourceRow = lastInput
        /\ result.sourceRow # acceptedRow)
  ELSE TRUE

\* CUR2 row with resource => normalized line that still carries that
\* resource.
ResourcePreservedOK ==
  IF result.kind = "Line" /\ result.sourceRow \in ValidRowsWithResource
  THEN (/\ result.line.lineType = CurLine
        /\ result.line.resource \in ResourceValues
        /\ result.line.resource = result.sourceRow.resource)
  ELSE TRUE

\* Field-for-field normalization; an absent resource stays absent instead of
\* acquiring a fabricated one.
NormalizationOK ==
  IF result.kind = "Line"
  THEN (/\ result.line \in NormalizedLines
        /\ result.line.lineType = CurLine
        /\ result.line.lineItemType = result.sourceRow.lineItemType
        /\ result.line.resource = result.sourceRow.resource
        /\ result.line.interval = result.sourceRow.interval
        /\ result.line.amount = result.sourceRow.amount
        /\ result.line.lineItemType \in TypeValues
        /\ result.line.interval \in Intervals
        /\ result.line.amount \in Amounts
        /\ result.sourceRow \in ValidRows)
  ELSE TRUE

\* Per-call refinement: the observable result is the adapter output for the
\* most recent modeled input row, and a published line is the committed one.
RefinementOK ==
  IF lastInput = NoRow
  THEN (/\ result = NoResult
        /\ committed = <<>>
        /\ acceptedRow = NoRow)
  ELSE (/\ lastInput \in InputRows
        /\ result = Adapter(lastInput)
        /\ (IF result.kind = "Line"
            THEN (IF Len(committed) = 0
                  THEN FALSE
                  ELSE committed[Len(committed)] = result)
            ELSE TRUE))

ResourceBoundsOK ==
  /\ Len(committed) <= 2
  /\ result \in Results

ProtectedTotalsOK ==
  ledger = PreservedLedger

WitnessOK ==
  /\ (IF result.kind = "Line" /\ result.line.resource \in ResourceValues
      THEN (HappyFirstExact \/ HappyExact)
      ELSE TRUE)
  /\ (IF result.kind = "RowError"
      THEN FailureExact
      ELSE TRUE)
  /\ (IF result.kind = "Line" /\ result.line.resource = Absent
      THEN EdgeExact
      ELSE TRUE)

Safety ==
  /\ TypeOK
  /\ HistoryOK
  /\ RetentionOK
  /\ RejectionOK
  /\ NoStaleOK
  /\ ResourcePreservedOK
  /\ NormalizationOK
  /\ RefinementOK
  /\ ResourceBoundsOK
  /\ ProtectedTotalsOK
  /\ WitnessOK

NotReachedHappy == ~HappyExact
NotReachedFailure == ~FailureExact
NotReachedEdge == ~EdgeExact

\* Findings and precise limitations:
\* - Failure being repaired: the previous revision initialized and compared
\*   the string "NoResult" and the sentinel string "ABSENT" against record
\*   values, so TLC aborted in the initial state in all four configs before
\*   exploring any transition.  Absent, NoRow, NoLine, NoResult and every
\*   outcome now share the domain and field types of the values they stand
\*   for, invalid rows select Absent, BadInterval or an Amounts element, and
\*   every projection or subscript is guarded, so no equality, membership or
\*   record access mixes incompatible values.
\* - Latent defect also repaired: the previous TypeOK conjoined a "\A" loop
\*   with a following conjunct, which TLA+ absorbs into the loop body and
\*   drops for an empty range; quantified conjuncts are now parenthesized.
\* - Bounded finite safety model, safety-only and unfair.  This module makes
\*   no TLC claim of its own; the parent runs TLC on AssessmentAib04.cfg and
\*   the three expect-violation configs.
\* - Bound: two line item types, two resources, two intervals, two decimal
\*   amounts, one resource-absent variant, and exactly one invalid value per
\*   required field.  Rows with several defects, and resources that are
\*   present but outside ResourceValues, are outside the modeled domain
\*   (ErrorField reports the first defect it tests).
\* - Bound: committed holds at most two published lines; only the repeated
\*   accepted case reaches two, and then both entries equal that line.
\* - Adverse is enabled only when the last input row is the accepted row, so
\*   rejection always immediately follows a valid acceptance; it covers
\*   resource-bearing acceptance, resource-absent boundary acceptance, and
\*   the repeated acceptance.
\* - Witness reachability is existential: each NotReached* probe is expected
\*   to be violated on a healthy accepted, rejected, and resource-absent
\*   trace respectively, so the expect-violation configs are non-vacuous.
\*   No liveness property is claimed or implied.
====
