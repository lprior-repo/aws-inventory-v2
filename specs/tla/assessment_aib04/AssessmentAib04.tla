---- MODULE AssessmentAib04 ----
EXTENDS Integers, Sequences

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

StrictUsageTypes == {"Usage", "DiscountedUsage", "SavingsPlanCoveredUsage"}

UsageWindowInvalid(itemType, start, finish) ==
  start > finish \/ (start = finish /\ itemType \in StrictUsageTypes)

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
  IF row.lineItemType = Absent THEN "lineItemType"
  ELSE IF row.amount = Absent THEN "amount"
  ELSE IF UsageWindowInvalid(row.lineItemType.text, row.interval.start,
                             row.interval.finish)
       THEN "interval"
  ELSE "none"

NamedFieldInvalid(row) ==
  \/ (ErrorField(row) = "lineItemType" /\ row.lineItemType = Absent)
  \/ (ErrorField(row) = "interval" /\
      UsageWindowInvalid(row.lineItemType.text, row.interval.start,
                         row.interval.finish))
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

FebruaryStart == "2026-02-01T00:00:00Z"

BillingMonth(start) ==
  IF start = FebruaryStart THEN "2026-02" ELSE "none"

PayerAccount == <<1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1, 2>>
UsageAccount == <<2, 1, 0, 9, 8, 7, 6, 5, 4, 3, 2, 1>>

AccountValid(account) ==
  /\ Len(account) = 12
  /\ (\A i \in 1..Len(account) : account[i] \in 0..9)

NoReservation == [service |-> "", arn |-> ""]
RdsReservation ==
  [service |-> "rds",
   arn |-> "arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance"]

ReservationInvalid(row) ==
  LET service == CASE row.service = "AmazonEC2" -> "ec2"
                   [] row.service = "AmazonRDS" -> "rds"
                   [] OTHER -> ""
  IN row.reservation # NoReservation /\ row.reservation.service # service

NoInstant == 0
Jan31At23Utc == 1
Feb01At00Utc == 2
Feb01At01Utc == 3

BatchUsage(id) ==
  [rowId |-> id,
   lineItemType |-> "Usage",
   resource |-> Txt("res-alpha"),
   billingStart |-> FebruaryStart,
   usageStart |-> Jan31At23Utc,
   usageEnd |-> Feb01At00Utc,
   usageAmount |-> Amt(1, 0),
   amount |-> Amt(12, 34),
   currency |-> "USD",
   payerAccount |-> PayerAccount,
   usageAccount |-> UsageAccount,
   service |-> "AmazonEC2",
   reservation |-> NoReservation]

BatchFee(id) ==
  [BatchUsage(id) EXCEPT !.lineItemType = "Fee", !.resource = Absent,
                         !.usageStart = Feb01At00Utc, !.amount = Amt(-7, -5),
                         !.currency = "EUR", !.service = "AmazonRDS",
                         !.reservation = RdsReservation]

BatchRecoveryInput == <<BatchUsage(20), BatchFee(10)>>

BatchMissingAmount(id) == [BatchUsage(id) EXCEPT !.amount = Absent]
BatchEmptyType(id) == [BatchUsage(id) EXCEPT !.lineItemType = ""]
BatchBadBilling(id) ==
  [BatchUsage(id) EXCEPT !.billingStart = "2026-02-02T00:00:00Z"]
BatchReversedUsage(id) == [BatchUsage(id) EXCEPT !.usageStart = Feb01At01Utc]
BatchEqualUsage(itemType) ==
  [BatchUsage(20) EXCEPT !.lineItemType = itemType,
                         !.usageStart = Feb01At00Utc, !.usageAmount = Amt(0, 0)]

Fault(kind, field, detail) ==
  [kind |-> kind, field |-> field, detail |-> detail]

NoFault == Fault("None", "none", "none")
RequiredFault(field, state) == Fault("InvalidRequiredField", field, state)
ValueFault(field) == Fault("InvalidValue", field, "none")
NormalizationFault(field, cause) == Fault("Normalization", field, cause)
AccountFault(field) == Fault("InvalidAccount", field, "none")
ReservationFault == Fault("InvalidReservation", "reservationArn", "none")

BadDecimal == Txt("1e3")
ShortAccount == <<1, 2, 3>>

BatchCurrencyAndCost(id) ==
  [BatchUsage(id) EXCEPT !.currency = "US1", !.amount = BadDecimal]

BatchCostAndAccount(id) ==
  [BatchUsage(id) EXCEPT !.amount = BadDecimal, !.payerAccount = ShortAccount]

RejectFixture(rows, index, fault) ==
  [rows |-> rows, index |-> index, fault |-> fault]

CurrencyFirstRejection ==
  RejectFixture(<<BatchUsage(20), BatchCurrencyAndCost(23), BatchCostAndAccount(6)>>,
                2, ValueFault("currency"))

CostFirstRejection ==
  RejectFixture(<<BatchUsage(20), BatchCostAndAccount(6), BatchCurrencyAndCost(23)>>,
                2, NormalizationFault("amount", "InvalidAmount(InvalidDecimal)"))

BatchRejections ==
  {CurrencyFirstRejection, CostFirstRejection,
   RejectFixture(<<BatchMissingAmount(20), BatchEmptyType(10)>>,
                 1, RequiredFault("amount", "Missing")),
   RejectFixture(<<[BatchEmptyType(20) EXCEPT !.amount = Absent]>>,
                 1, RequiredFault("lineItemType", "Empty")),
   RejectFixture(<<[BatchReversedUsage(20) EXCEPT !.amount = Absent]>>,
                 1, RequiredFault("amount", "Missing")),
   RejectFixture(<<BatchReversedUsage(20), BatchMissingAmount(10)>>,
                 1, ValueFault("usageEnd")),
   RejectFixture(<<BatchReversedUsage(20), BatchBadBilling(10)>>,
                 1, ValueFault("usageEnd")),
   RejectFixture(<<[BatchBadBilling(20) EXCEPT !.usageStart = Feb01At01Utc]>>,
                 1, ValueFault("billingPeriodStartDate")),
   RejectFixture(<<[BatchFee(20) EXCEPT !.usageStart = Feb01At01Utc]>>,
                 1, ValueFault("usageEnd")),
   RejectFixture(<<BatchUsage(20), BatchMissingAmount(5), BatchFee(10)>>,
                 2, RequiredFault("amount", "Missing")),
   RejectFixture(<<[BatchCurrencyAndCost(20) EXCEPT !.amount = Absent]>>,
                 1, RequiredFault("amount", "Missing")),
   RejectFixture(<<[BatchCurrencyAndCost(20) EXCEPT !.usageStart = Feb01At01Utc]>>,
                 1, ValueFault("usageEnd")),
   RejectFixture(<<[BatchReversedUsage(20) EXCEPT !.currency = "USDD"]>>,
                 1, RequiredFault("currency", "TooLong")),
   RejectFixture(<<[BatchCurrencyAndCost(20) EXCEPT !.usageAmount = BadDecimal]>>,
                 1, ValueFault("usageAmount")),
   RejectFixture(<<[BatchCostAndAccount(20) EXCEPT !.payerAccount = <<>>,
                                                 !.usageAccount = <<>>]>>,
                 1, NormalizationFault("payerAccount", "EmptyField")),
   RejectFixture(<<[BatchCostAndAccount(20) EXCEPT !.usageAccount = <<>>]>>,
                 1, NormalizationFault("usageAccount", "EmptyField")),
   RejectFixture(<<BatchUsage(20),
                   [BatchUsage(5) EXCEPT !.payerAccount = SubSeq(PayerAccount, 1, 11)],
                   BatchFee(10)>>, 2, AccountFault("payerAccount")),
   RejectFixture(<<BatchUsage(20),
                   [BatchFee(5) EXCEPT !.usageAccount = Append(UsageAccount, 0)]>>,
                 2, AccountFault("usageAccount")),
   RejectFixture(<<BatchUsage(20),
                   [BatchUsage(5) EXCEPT !.payerAccount[12] = 10]>>,
                 2, AccountFault("payerAccount")),
   RejectFixture(<<BatchUsage(20),
                   [BatchFee(5) EXCEPT !.service = "AmazonEC2"],
                   BatchFee(10)>>, 2, ReservationFault),
   RejectFixture(<<BatchEqualUsage("Usage")>>, 1, ValueFault("usageEnd")),
   RejectFixture(<<BatchEqualUsage("DiscountedUsage")>>, 1, ValueFault("usageEnd")),
   RejectFixture(<<BatchEqualUsage("SavingsPlanCoveredUsage")>>, 1, ValueFault("usageEnd"))}

BatchRejectedInputs == {fixture.rows : fixture \in BatchRejections}

BatchStructuralFault(row) ==
  IF row.lineItemType = "" THEN RequiredFault("lineItemType", "Empty")
  ELSE IF row.billingStart = "" THEN RequiredFault("billingPeriodStartDate", "Empty")
  ELSE IF row.usageStart = NoInstant THEN RequiredFault("usageStart", "Missing")
  ELSE IF row.usageEnd = NoInstant THEN RequiredFault("usageEnd", "Missing")
  ELSE IF row.usageAmount = Absent THEN RequiredFault("usageAmount", "Missing")
  ELSE IF row.amount = Absent THEN RequiredFault("amount", "Missing")
  ELSE IF row.currency = "" THEN RequiredFault("currency", "Empty")
  ELSE IF row.currency = "USDD" THEN RequiredFault("currency", "TooLong")
  ELSE NoFault

BatchRowFault(row) ==
  LET structural == BatchStructuralFault(row)
  IN IF structural # NoFault THEN structural
     ELSE IF BillingMonth(row.billingStart) = "none" THEN ValueFault("billingPeriodStartDate")
     ELSE IF UsageWindowInvalid(row.lineItemType, row.usageStart, row.usageEnd)
          THEN ValueFault("usageEnd")
     ELSE IF row.usageAmount.tag # "Amount" THEN ValueFault("usageAmount")
     ELSE IF row.currency \notin {"USD", "EUR"} THEN ValueFault("currency")
     ELSE IF row.payerAccount = <<>> THEN NormalizationFault("payerAccount", "EmptyField")
     ELSE IF row.usageAccount = <<>> THEN NormalizationFault("usageAccount", "EmptyField")
     ELSE IF row.amount.tag # "Amount" THEN NormalizationFault("amount", "InvalidAmount(InvalidDecimal)")
     ELSE IF ~AccountValid(row.payerAccount) THEN AccountFault("payerAccount")
     ELSE IF ~AccountValid(row.usageAccount) THEN AccountFault("usageAccount")
     ELSE IF ReservationInvalid(row) THEN ReservationFault
     ELSE NoFault

BatchLine(row) ==
  [sourceRowId |-> row.rowId,
   lineType |-> CurLine,
   lineItemType |-> row.lineItemType,
   resource |-> row.resource,
   billingMonth |-> BillingMonth(row.billingStart),
   usageStart |-> row.usageStart,
   usageEnd |-> row.usageEnd,
   usageAmount |-> row.usageAmount,
   amount |-> row.amount,
   currency |-> row.currency,
   payerAccount |-> row.payerAccount,
   usageAccount |-> row.usageAccount,
   service |-> row.service,
   reservationArn |-> row.reservation.arn]

BatchLinesMatch(lines) ==
  IF Len(lines) = Len(BatchRecoveryInput)
  THEN \A i \in 1..Len(lines) :
         LET row == BatchRecoveryInput[i]
             line == lines[i]
         IN /\ line.sourceRowId = row.rowId
            /\ line.lineType = CurLine
            /\ line.lineItemType = row.lineItemType
            /\ line.resource = row.resource
            /\ line.billingMonth = "2026-02"
            /\ line.usageStart = row.usageStart
            /\ line.usageEnd = row.usageEnd
            /\ line.usageAmount = row.usageAmount
            /\ line.amount = row.amount
            /\ line.currency = row.currency
            /\ line.payerAccount = row.payerAccount
            /\ line.usageAccount = row.usageAccount
            /\ line.service = row.service
            /\ line.reservationArn = row.reservation.arn
  ELSE FALSE

BatchNoResult ==
  [status |-> "None", sourceRowId |-> 0, fault |-> NoFault, lines |-> <<>>]

BatchRejected(id, fault) ==
  [status |-> "Rejected", sourceRowId |-> id, fault |-> fault, lines |-> <<>>]

VARIABLES result, committed, lastInput, acceptedRow,
          batchResult, batchInput, batchCursor, batchPhase, replayedRejection

singleVars == <<result, committed, lastInput, acceptedRow>>
batchVars == <<batchResult, batchInput, batchCursor, batchPhase, replayedRejection>>
vars == <<singleVars, batchVars>>

Init ==
  /\ result = NoResult
  /\ committed = <<>>
  /\ lastInput = NoRow
  /\ acceptedRow = NoRow
  /\ batchResult = BatchNoResult
  /\ batchInput = <<>>
  /\ batchCursor = 0
  /\ batchPhase = "Ready"
  /\ replayedRejection = BatchNoResult

BatchReading == batchPhase \in {"ReadingInitial", "ReadingAdverse", "ReadingReplay"}

BeginBatch(rows, phase) ==
  /\ batchInput' = rows
  /\ batchCursor' = 1
  /\ batchPhase' = phase
  /\ batchResult' = BatchNoResult
  /\ replayedRejection' = IF phase = "ReadingReplay" THEN batchResult ELSE replayedRejection

BatchScan ==
  /\ BatchReading
  /\ batchCursor \in 1..Len(batchInput)
  /\ LET row == batchInput[batchCursor]
         fault == BatchRowFault(row)
     IN IF fault = NoFault
        THEN /\ batchCursor' = batchCursor + 1
             /\ UNCHANGED <<batchPhase, batchResult>>
        ELSE /\ batchPhase' = "Rejected"
             /\ batchResult' = BatchRejected(row.rowId, fault)
             /\ UNCHANGED batchCursor
  /\ UNCHANGED <<batchInput, replayedRejection>>

BatchFinish ==
  /\ BatchReading
  /\ batchCursor = Len(batchInput) + 1
  /\ batchResult' = [status |-> "Accepted", sourceRowId |-> 0, fault |-> NoFault,
                     lines |-> [i \in 1..Len(batchInput) |-> BatchLine(batchInput[i])]]
  /\ batchPhase' = IF batchPhase = "ReadingReplay" THEN "Recovered" ELSE "Accepted"
  /\ UNCHANGED <<batchInput, batchCursor, replayedRejection>>

BatchNext ==
  \/ (/\ batchPhase = "Ready"
      /\ BeginBatch(BatchRecoveryInput, "ReadingInitial"))
  \/ (/\ batchPhase = "Accepted"
      /\ (\E rows \in BatchRejectedInputs : BeginBatch(rows, "ReadingAdverse")))
  \/ (/\ batchPhase = "Rejected"
      /\ BeginBatch(BatchRecoveryInput, "ReadingReplay"))
  \/ BatchScan
  \/ BatchFinish
  \/ (batchPhase = "Recovered" /\ UNCHANGED batchVars)

AcceptFirst(row) ==
  /\ row \in ValidRowsWithResource
  /\ result = NoResult
  /\ committed = <<>>
  /\ lastInput = NoRow
  /\ acceptedRow = NoRow
  /\ UNCHANGED batchVars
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
  /\ UNCHANGED batchVars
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
  /\ UNCHANGED batchVars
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
  /\ UNCHANGED batchVars
  /\ result' = RowError(row)
  /\ lastInput' = row

\* A completed observation may stutter; it publishes nothing.
Terminal ==
  /\ result.kind \in {"Line", "RowError"}
  /\ UNCHANGED vars

SingleNext ==
  \/ (\E row \in ValidRowsWithResource : AcceptFirst(row))
  \/ (\E row \in ValidRowsWithoutResource : Boundary(row))
  \/ (\E row \in ValidRowsWithResource : AcceptRepeat(row))
  \/ (\E row \in InvalidRows : Adverse(row))
  \/ Terminal

Next ==
  \/ (batchPhase = "Ready" /\ SingleNext)
  \/ (result = NoResult /\ BatchNext /\ UNCHANGED singleVars)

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

BatchRejectionMatches(fixture, outcome) ==
  /\ outcome.status = "Rejected"
  /\ outcome.sourceRowId = fixture.rows[fixture.index].rowId
  /\ outcome.fault = fixture.fault
  /\ outcome.lines = <<>>

BatchAdverseOK ==
  \E fixture \in BatchRejections :
    /\ batchInput = fixture.rows
    /\ IF batchPhase = "ReadingAdverse"
       THEN /\ batchCursor \in 1..fixture.index
            /\ batchResult = BatchNoResult
       ELSE /\ batchCursor = fixture.index
            /\ BatchRejectionMatches(fixture, batchResult)

BatchAcceptedExact ==
  /\ batchInput = BatchRecoveryInput
  /\ batchCursor = Len(BatchRecoveryInput) + 1
  /\ batchResult.status = "Accepted"
  /\ batchResult.sourceRowId = 0
  /\ batchResult.fault = NoFault
  /\ BatchLinesMatch(batchResult.lines)

BatchStateOK ==
  /\ CASE batchPhase = "Ready" ->
            /\ batchInput = <<>>
            /\ batchCursor = 0
            /\ batchResult = BatchNoResult
       [] batchPhase \in {"ReadingInitial", "ReadingReplay"} ->
            /\ batchInput = BatchRecoveryInput
            /\ batchCursor \in 1..(Len(BatchRecoveryInput) + 1)
            /\ batchResult = BatchNoResult
       [] batchPhase \in {"ReadingAdverse", "Rejected"} -> BatchAdverseOK
       [] batchPhase \in {"Accepted", "Recovered"} -> BatchAcceptedExact
       [] OTHER -> FALSE
  /\ IF batchPhase \in {"ReadingReplay", "Recovered"}
     THEN (\E fixture \in BatchRejections : BatchRejectionMatches(fixture, replayedRejection))
     ELSE replayedRejection = BatchNoResult

TypeOK ==
  /\ result \in Results
  /\ result.field \in {"none", "lineItemType", "interval", "amount"}
  /\ Len(committed) <= 2
  /\ (\A i \in 1..Len(committed) : committed[i] \in LineOutcomes)
  /\ lastInput \in InputRows \cup {NoRow}
  /\ acceptedRow \in ValidRows \cup {NoRow}
  /\ result.sourceRow \in InputRows \cup {NoRow}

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
  /\ BatchStateOK
  /\ HistoryOK
  /\ RetentionOK
  /\ RejectionOK
  /\ NoStaleOK
  /\ ResourcePreservedOK
  /\ NormalizationOK
  /\ RefinementOK
  /\ ResourceBoundsOK
  /\ WitnessOK

BatchRejectionExact ==
  /\ batchPhase = "Rejected"
  /\ batchInput = CostFirstRejection.rows
  /\ batchCursor = CostFirstRejection.index
  /\ BatchRejectionMatches(CostFirstRejection, batchResult)

BatchRecoveryExact ==
  /\ batchPhase = "Recovered"
  /\ BatchAcceptedExact
  /\ BatchRejectionMatches(CurrencyFirstRejection, replayedRejection)

NotReachedHappy == ~HappyExact
NotReachedFailure == ~FailureExact
NotReachedEdge == ~EdgeExact
NotReachedBatchRejection == ~BatchRejectionExact
NotReachedBatchRecovery == ~BatchRecoveryExact

====
