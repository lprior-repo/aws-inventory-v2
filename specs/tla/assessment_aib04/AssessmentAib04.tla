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

Row(rowId, lineItemType, resource, interval, amount) ==
  [rowId |-> rowId, lineItemType |-> lineItemType, resource |-> resource,
   interval |-> interval, amount |-> amount]

NoRow == Row(0, Absent, Absent, Absent, Absent)

\* Finite representative CUR2 input values.
TypeValues == {Txt("Usage"), Txt("Fee")}
BlankLineItemType == "   "
ControlLineItemType == "Us\nage"
InvalidLineItemTypes == {BlankLineItemType, ControlLineItemType}
ResourceValues == {Txt("res-alpha"), Txt("res-beta")}
Intervals == {Ivl(0, 1), Ivl(1, 2)}
BadInterval == Ivl(2, 1)
Amounts == {Amt(12, 34), Amt(7, 5)}

StrictUsageTypes == {"Usage", "DiscountedUsage", "SavingsPlanCoveredUsage"}

UsageWindowInvalid(itemType, start, finish) ==
  start > finish \/ (start = finish /\ itemType \in StrictUsageTypes)

SameSourceRowNumber == 77
SameSourceFeeAmount == Amt(0, 1)
SameSourceFee == Row(SameSourceRowNumber, Txt("Fee"), Absent, Ivl(1, 1), SameSourceFeeAmount)
SameSourceMissingAmount ==
  Row(SameSourceRowNumber, Txt("Usage"), Absent, SameSourceFee.interval, Absent)
SameSourceCorrectedFee ==
  [SameSourceFee EXCEPT !.resource = Txt("res-beta"), !.amount = Amt(0, 2)]

ResourceIdentityRecoveryAccepted == SameSourceCorrectedFee
ResourceIdentityRecoveryRejected ==
  Row(SameSourceRowNumber, Txt("Fee"), Absent, SameSourceFee.interval, Absent)
ResourceIdentityRecoveryRecovered ==
  Row(SameSourceRowNumber, Txt("Fee"), Absent, SameSourceFee.interval,
      ResourceIdentityRecoveryAccepted.amount)

SingleRecoveryInput(accepted, rejected) ==
  IF accepted = SameSourceFee /\ rejected = SameSourceMissingAmount
  THEN SameSourceCorrectedFee
  ELSE IF accepted = ResourceIdentityRecoveryAccepted
          /\ rejected = ResourceIdentityRecoveryRejected
       THEN ResourceIdentityRecoveryRecovered
       ELSE accepted

InitialRowsWithResource ==
  { Row(20, t, r, i, a) :
      t \in TypeValues, r \in ResourceValues, i \in Intervals, a \in Amounts }
  \cup {ResourceIdentityRecoveryAccepted}

ValidRowsWithResource == InitialRowsWithResource \cup {SameSourceCorrectedFee}

\* Boundary case: optional resource absent; the line is retained without a
\* fabricated resource.
ValidRowsWithoutResource ==
  { Row(10, t, Absent, i, a) : t \in TypeValues, i \in Intervals, a \in Amounts }
  \cup {SameSourceFee}

ResourceIdentityRecoveryRows == {ResourceIdentityRecoveryRecovered}

InvalidMissingType ==
  { Row(21, Absent, r, i, a) : r \in ResourceValues, i \in Intervals, a \in Amounts }

InvalidTypeRows ==
  { Row(22, Txt(t), Txt("res-alpha"), Ivl(0, 1), Amt(12, 34)) : t \in InvalidLineItemTypes }

InvalidBadInterval ==
  { Row(23, t, r, BadInterval, a) : t \in TypeValues, r \in ResourceValues, a \in Amounts }

InvalidMissingAmount ==
  { Row(24, t, r, i, Absent) : t \in TypeValues, r \in ResourceValues, i \in Intervals }
  \cup {SameSourceMissingAmount, ResourceIdentityRecoveryRejected}

InvalidRows ==
  InvalidMissingType \cup InvalidTypeRows \cup InvalidBadInterval \cup InvalidMissingAmount

ValidRows ==
  ValidRowsWithResource \cup ValidRowsWithoutResource \cup ResourceIdentityRecoveryRows

InputRows == ValidRows \cup InvalidRows

Fault(kind, field, detail) ==
  [kind |-> kind, field |-> field, detail |-> detail]

NoFault == Fault("None", "none", "none")
RequiredFault(field, state) == Fault("InvalidRequiredField", field, state)
ValueFault(field) == Fault("InvalidValue", field, "none")

SingleRowFault(row) ==
  IF row.lineItemType = Absent THEN RequiredFault("lineItemType", "Missing")
  ELSE IF row.amount = Absent THEN RequiredFault("amount", "Missing")
  ELSE IF row.lineItemType.text \in InvalidLineItemTypes THEN ValueFault("lineItemType")
  ELSE IF UsageWindowInvalid(row.lineItemType.text, row.interval.start, row.interval.finish)
       THEN ValueFault("usageEnd")
  ELSE NoFault

NamedFieldInvalid(row, fault) ==
  CASE fault = RequiredFault("lineItemType", "Missing") -> row.lineItemType = Absent
    [] fault = RequiredFault("amount", "Missing") -> row.amount = Absent
    [] fault = ValueFault("lineItemType") -> row.lineItemType.text \in InvalidLineItemTypes
    [] fault = ValueFault("usageEnd") ->
         UsageWindowInvalid(row.lineItemType.text, row.interval.start, row.interval.finish)
    [] OTHER -> FALSE

\* CUR2 row -> normalized CUR line.  Line item type, resource (Absent stays
\* Absent), usage interval and decimal amount are preserved verbatim.
NormalizeRow(row) ==
  [lineType |-> CurLine,
   sourceRowId |-> row.rowId,
   lineItemType |-> row.lineItemType,
   resource |-> row.resource,
   interval |-> row.interval,
   amount |-> row.amount]

NormalizedWithResource ==
  { NormalizeRow(row) : row \in ValidRowsWithResource }

NormalizedWithoutResource ==
  { NormalizeRow(row) : row \in (ValidRowsWithoutResource \cup ResourceIdentityRecoveryRows) }

NormalizedLines ==
  NormalizedWithResource \cup NormalizedWithoutResource

ResourceObservation(resource) ==
  IF resource = Absent
  THEN [kind |-> "Unmatched", reason |-> "MissingResourceId", resource |-> Absent]
  ELSE [kind |-> "Matched", reason |-> "none", resource |-> resource]

ConsumerCategory(lineItemType) ==
  IF lineItemType = Txt("Usage") THEN "Usage"
  ELSE IF lineItemType = Txt("Fee") THEN "Fee" ELSE "Unclassified"

ObserveNormalizedLine(line) ==
  [chargeCategory |-> ConsumerCategory(line.lineItemType),
   identity |-> ResourceObservation(line.resource),
   amount |-> line.amount]

ExpectedConsumerCategory(lineItemType) ==
  IF lineItemType = Txt("Usage") THEN "Usage"
  ELSE IF lineItemType = Txt("Fee") THEN "Fee" ELSE "Unclassified"

ExpectedResourceObservation(resource) ==
  IF resource = Absent
  THEN [kind |-> "Unmatched", reason |-> "MissingResourceId", resource |-> Absent]
  ELSE [kind |-> "Matched", reason |-> "none", resource |-> resource]

ExpectedConsumerObservation(row) ==
  [chargeCategory |-> ExpectedConsumerCategory(row.lineItemType),
   identity |-> ExpectedResourceObservation(row.resource),
   amount |-> row.amount]

ConsumerObservationValues ==
  {ObserveNormalizedLine(line) : line \in NormalizedLines}

ConsumerObservationHistoryValues ==
  {<<>>}
  \cup {<<observation>> : observation \in ConsumerObservationValues}
  \cup {<<observation, observation>> : observation \in ConsumerObservationValues}

NoLine ==
  [lineType |-> "None", sourceRowId |-> 0,
   lineItemType |-> Absent, resource |-> Absent,
   interval |-> Absent, amount |-> Absent]

LineOutcome(row) ==
  [kind |-> "Line", line |-> NormalizeRow(row), sourceRow |-> row,
   fault |-> NoFault]

RowError(row) ==
  [kind |-> "RowError", line |-> NoLine, sourceRow |-> row,
   fault |-> SingleRowFault(row)]

NoResult ==
  [kind |-> "NoResult", line |-> NoLine, sourceRow |-> NoRow,
   fault |-> NoFault]

LineOutcomesWithResource ==
  { LineOutcome(row) : row \in ValidRowsWithResource }

LineOutcomesWithoutResource ==
  { LineOutcome(row) : row \in (ValidRowsWithoutResource \cup ResourceIdentityRecoveryRows) }

LineOutcomes ==
  LineOutcomesWithResource \cup LineOutcomesWithoutResource

RowErrors == { RowError(row) : row \in InvalidRows }

Results == {NoResult} \cup LineOutcomes \cup RowErrors

\* Total adaptation function: invalid row -> row-specific error; valid row,
\* with or without resource -> normalized line; anything else -> NoResult.
Adapter(row) ==
  IF row \notin InputRows THEN NoResult
  ELSE IF SingleRowFault(row) = NoFault THEN LineOutcome(row)
  ELSE RowError(row)

Instant(year, month, day, hour) ==
  [year |-> year, month |-> month, day |-> day, hour |-> hour]

LeapYear(year) == year % 400 = 0 \/ (year % 4 = 0 /\ year % 100 # 0)

DaysInMonth(year, month) ==
  CASE month = 2 -> IF LeapYear(year) THEN 29 ELSE 28
    [] month \in {4, 6, 9, 11} -> 30
    [] OTHER -> 31

InstantValid(time) ==
  /\ time.year \in 1..9999
  /\ time.month \in 1..12
  /\ time.day \in 1..DaysInMonth(time.year, time.month)
  /\ time.hour \in 0..23

InstantOrder(time) == ((time.year * 12 + time.month) * 31 + time.day) * 24 + time.hour

NoBillingMonth == <<>>

BillingMonth(start) ==
  IF InstantValid(start) /\ start.day = 1 /\ start.hour = 0
  THEN <<start.year, start.month>> ELSE NoBillingMonth

PayerAccount == <<1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1, 2>>
UsageAccount == <<2, 1, 0, 9, 8, 7, 6, 5, 4, 3, 2, 1>>

AccountValid(account) ==
  /\ Len(account) = 12
  /\ (\A i \in 1..Len(account) : account[i] \in 0..9)

ReservationEvidence(service, partition, region, account, resourceKind, resourceId, arn) ==
  [service |-> service, partition |-> partition, region |-> region,
   account |-> account, resourceKind |-> resourceKind,
   resourceId |-> resourceId, arn |-> arn]

NoReservation == ReservationEvidence("", "", "", "", "", "", "")
RdsReservation ==
  ReservationEvidence("rds", "aws", "us-east-1", "123456789012", "ri",
    "myreservedinstance",
    "arn:aws:rds:us-east-1:123456789012:ri:myreservedinstance")
Ec2TrueUpReservation ==
  ReservationEvidence("ec2", "aws", "eu-west-1", "012345678901",
    "reserved-instance-exchange",
    "riex-f8c204c1-5d71-4215-886f-17a3f64ea972",
    "arn:aws:ec2:eu-west-1:012345678901:reserved-instance-exchange/riex-f8c204c1-5d71-4215-886f-17a3f64ea972")
ReservationUuid == "438012d3-4052-4cc7-b2e3-8d3372e0e706"
Ec2Reservation ==
  ReservationEvidence("ec2", "aws", "us-east-1", "123456789012", "reserved-instances",
    "ri-123", "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123")
Ec2UuidReservation ==
  ReservationEvidence("ec2", "aws-us-gov", "us-gov-west-1", "123456789012",
    "reserved-instances", ReservationUuid,
    "arn:aws-us-gov:ec2:us-gov-west-1:123456789012:reserved-instances/438012d3-4052-4cc7-b2e3-8d3372e0e706")
ElasticacheReservation ==
  ReservationEvidence("elasticache", "aws-cn", "cn-north-1", "123456789012",
    "reserved-instance", "ri-2017-03-27-08-33-25-582",
    "arn:aws-cn:elasticache:cn-north-1:123456789012:reserved-instance:ri-2017-03-27-08-33-25-582")
RedshiftReservation ==
  ReservationEvidence("redshift", "aws", "eu-west-1", "123456789012",
    "reservednode", ReservationUuid,
    "arn:aws:redshift:eu-west-1:123456789012:reservednode:438012d3-4052-4cc7-b2e3-8d3372e0e706")
OpenSearchReservation ==
  ReservationEvidence("es", "aws", "us-east-1", "123456789012",
    "reservedInstance", ReservationUuid,
    "arn:aws:es:us-east-1:123456789012:reservedInstance/438012d3-4052-4cc7-b2e3-8d3372e0e706")
DynamoTableReservation ==
  ReservationEvidence("dynamodb", "aws", "us-east-1", "123456789012", "table",
    "orders", "arn:aws:dynamodb:us-east-1:123456789012:table/orders")
DynamoReservedCapacity ==
  ReservationEvidence("dynamodb", "aws", "us-east-1", "123456789012",
    "reserved-capacity", "438012d3-4052-4cc7-b2e3-8d3372e0e706",
    "arn:aws:dynamodb:us-east-1:123456789012:reserved-capacity/438012d3-4052-4cc7-b2e3-8d3372e0e706")
DynamoLegacyCapacity ==
  ReservationEvidence("dynamodb", "aws", "us-east-1", "123456789012",
    "reserved-capacity", "rc-123",
    "arn:aws:dynamodb:us-east-1:123456789012:reserved-capacity/rc-123")
DynamoShortLegacyCapacity ==
  ReservationEvidence("dynamodb", "aws", "us-east-1", "123456789012",
    "reserved-capacity", "rc-123", "rc-123")

ReservationPartition(region) ==
  CASE region \in {"us-east-1", "eu-west-1"} -> "aws"
    [] region = "us-gov-west-1" -> "aws-us-gov"
    [] region = "cn-north-1" -> "aws-cn"
    [] OTHER -> ""

CanonicalBatchService(service) ==
  CASE service \in {"ec2", "EC2", "AmazonEC2",
                    "Amazon Elastic Compute Cloud",
                    "Amazon Elastic Compute Cloud - Compute"} -> "ec2"
    [] service \in {"rds", "AmazonRDS", "Amazon Relational Database Service"} -> "rds"
    [] service \in {"dynamodb", "AmazonDynamoDB", "Amazon DynamoDB"} -> "dynamodb"
    [] service \in {"elasticache", "AmazonElastiCache", "Amazon ElastiCache"} -> "elasticache"
    [] service \in {"redshift", "AmazonRedshift", "Amazon Redshift"} -> "redshift"
    [] service \in {"es", "opensearch", "AmazonES", "Amazon OpenSearch Service",
                    "Amazon Elasticsearch Service"} -> "opensearch"
    [] OTHER -> ""


ReservationResourceValid(evidence) ==
  CASE evidence.service = "ec2" ->
         \/ (/\ evidence.resourceKind = "reserved-instances"
             /\ evidence.resourceId \in {Ec2Reservation.resourceId, ReservationUuid})
         \/ (/\ evidence.resourceKind = "reserved-instance-exchange"
             /\ evidence.resourceId = "riex-f8c204c1-5d71-4215-886f-17a3f64ea972")
    [] evidence.service = "rds" ->
         /\ evidence.resourceKind = "ri"
         /\ evidence.resourceId = "myreservedinstance"
    [] evidence.service = "elasticache" ->
         /\ evidence.resourceKind = "reserved-instance"
         /\ evidence.resourceId = ElasticacheReservation.resourceId
    [] evidence.service = "redshift" ->
         /\ evidence.resourceKind = "reservednode"
         /\ evidence.resourceId = ReservationUuid
    [] evidence.service = "es" ->
         /\ evidence.resourceKind = "reservedInstance"
         /\ evidence.resourceId = ReservationUuid
    [] OTHER -> FALSE

ReservationInvalid(row) ==
  LET evidence == row.reservation
      service == CanonicalBatchService(row.service)
      arnService == IF service = "opensearch" THEN "es" ELSE service
  IN evidence # NoReservation
     /\ \/ service = ""
        \/ evidence.service # arnService
        \/ evidence.partition # ReservationPartition(row.region)
        \/ evidence.region # row.region
        \/ evidence.account \notin {"123456789012", "012345678901"}
        \/ ~ReservationResourceValid(evidence)

NoInstant == Instant(0, 0, 0, 0)
Jan31At23Utc == Instant(2026, 1, 31, 23)
Feb01At00Utc == Instant(2026, 2, 1, 0)
Feb01At01Utc == Instant(2026, 2, 1, 1)

BatchUsage(id) ==
  [rowId |-> id,
   lineItemType |-> "Usage",
   resource |-> Txt("res-alpha"),
   billingStart |-> Feb01At00Utc,
   usageStart |-> Jan31At23Utc,
   usageEnd |-> Feb01At00Utc,
   usageAmount |-> Amt(1, 0),
   amount |-> Amt(12, 34),
   currency |-> "USD",
   payerAccount |-> PayerAccount,
   usageAccount |-> UsageAccount,
   region |-> "us-east-1",
   service |-> "AmazonEC2",
   reservation |-> NoReservation]

BatchFee(id) ==
  [BatchUsage(id) EXCEPT !.lineItemType = "Fee",
                         !.resource = Absent, !.usageStart = Feb01At00Utc, !.amount = Amt(-7, -5),
                         !.currency = "EUR", !.service = "AmazonRDS",
                         !.reservation = RdsReservation]

BatchUsageReplayInput == <<BatchUsage(20), BatchFee(10)>>

FirstRdsSnapshot == Txt("arn:aws:rds:us-east-1:210987654321:snapshot:rds:Orders-2026-01-01")
DistinctRdsSnapshot == Txt("arn:aws:rds:us-east-1:210987654321:snapshot:rds:Orders-2026-01-02")
NamelessRdsSnapshot == Txt("arn:aws:rds:us-east-1:210987654321:snapshot:rds:")

RdsSnapshotRow(id, resource, usage, cost) ==
  [BatchUsage(id) EXCEPT !.service = "AmazonRDS", !.resource = resource,
                         !.billingStart = Instant(2026, 1, 1, 0),
                         !.usageStart = Instant(2026, 1, 5, 12),
                         !.usageEnd = Instant(2026, 1, 5, 13),
                         !.usageAmount = usage, !.amount = cost]

BatchRdsSnapshotInput ==
  <<RdsSnapshotRow(701, FirstRdsSnapshot, Amt(1, 0), Amt(1, 25)),
    RdsSnapshotRow(702, NamelessRdsSnapshot, Amt(2, 0), Amt(2, 50)),
    RdsSnapshotRow(703, DistinctRdsSnapshot, Amt(3, 0), Amt(3, 75))>>

BatchRdsSnapshotInitial == SubSeq(BatchRdsSnapshotInput, 1, 2)

BatchInstantFee ==
  [BatchUsage(SameSourceRowNumber) EXCEPT !.lineItemType = "Fee", !.resource = Absent,
                                         !.usageStart = Feb01At00Utc,
                                         !.amount = SameSourceFeeAmount]

BatchSameSourceInput == <<BatchUsage(20), BatchInstantFee>>
BatchSameSourceCorrectedInput ==
  [BatchSameSourceInput EXCEPT ![2].resource = SameSourceCorrectedFee.resource,
                               ![2].amount = SameSourceCorrectedFee.amount]

BatchExchangeFee(id, service) ==
  [BatchFee(id) EXCEPT !.service = service,
                       !.region = "eu-west-1",
                       !.resource = Txt("i-0123456789abcdef0"),
                       !.reservation = Ec2TrueUpReservation]
BatchExchangeInput ==
  <<BatchUsage(30), BatchExchangeFee(31, "Amazon Elastic Compute Cloud - Compute")>>
BatchExchangeAliasInput ==
  <<BatchUsage(32), BatchExchangeFee(33, "AmazonEC2")>>
BatchUnknownTypeInput ==
  <<[BatchUsage(42) EXCEPT !.lineItemType = " FutureUsageType "],
    [BatchFee(43) EXCEPT !.reservation = NoReservation]>>

LeapCenturyUsage ==
  [BatchUsage(90) EXCEPT !.billingStart = Instant(2000, 2, 1, 0),
                         !.usageStart = Instant(2000, 2, 29, 0),
                         !.usageEnd = Instant(2000, 3, 1, 0),
                         !.resource = Txt("i-leap-century")]

OrdinaryLeapUsage ==
  [BatchUsage(91) EXCEPT !.billingStart = Instant(2004, 3, 1, 0),
                         !.usageStart = Instant(2004, 2, 29, 0),
                         !.usageEnd = Instant(2004, 3, 1, 0),
                         !.resource = Txt("i-leap-day")]

NonLeapCenturyUsage ==
  [BatchUsage(92) EXCEPT !.billingStart = Instant(1900, 2, 1, 0),
                         !.usageStart = Instant(1900, 2, 28, 0),
                         !.usageEnd = Instant(1900, 3, 1, 0),
                         !.resource = Absent]

BatchCalendarInput == <<LeapCenturyUsage, OrdinaryLeapUsage, NonLeapCenturyUsage>>

BatchReservationFee(id, service, evidence) ==
  [BatchFee(id) EXCEPT !.service = service, !.region = evidence.region,
                       !.reservation = evidence]

BatchComputeCacheInput ==
  <<BatchReservationFee(50, "AmazonEC2", Ec2Reservation),
    BatchReservationFee(51, "EC2", Ec2UuidReservation),
    BatchReservationFee(52, "Amazon ElastiCache", ElasticacheReservation)>>

OpenSearchDomain == Txt("arn:aws:es:us-east-1:210987654321:domain/Orders")
BatchAnalyticsSearchInput ==
  <<BatchReservationFee(53, "Amazon Redshift", RedshiftReservation),
    [BatchReservationFee(54, "AmazonES", OpenSearchReservation)
      EXCEPT !.resource = OpenSearchDomain]>>

BatchReservationInputs == {BatchComputeCacheInput, BatchAnalyticsSearchInput}

BatchAcceptedInputs ==
  {BatchUsageReplayInput, BatchExchangeInput, BatchExchangeAliasInput,
   BatchUnknownTypeInput, BatchCalendarInput, BatchSameSourceInput, BatchRdsSnapshotInitial}
  \cup BatchReservationInputs

BatchPublishableInputs ==
  BatchAcceptedInputs \cup {BatchSameSourceCorrectedInput, BatchRdsSnapshotInput}
BatchDynamoTable(id) ==
  [BatchFee(id) EXCEPT !.service = "Amazon DynamoDB",
                       !.reservation = DynamoTableReservation]
BatchDynamoCapacity(id) ==
  [BatchFee(id) EXCEPT !.service = "Amazon DynamoDB",
                       !.reservation = DynamoReservedCapacity]
BatchDynamoLegacyCapacity(id) ==
  [BatchFee(id) EXCEPT !.service = "Amazon DynamoDB",
                       !.reservation = DynamoLegacyCapacity]
BatchDynamoLegacyAlias(id) ==
  [BatchFee(id) EXCEPT !.service = "AmazonDynamoDB",
                       !.reservation = DynamoLegacyCapacity]
BatchDynamoShortLegacy(id) ==
  [BatchFee(id) EXCEPT !.service = "AmazonDynamoDB",
                       !.reservation = DynamoShortLegacyCapacity]

BatchMissingAmount(id) == [BatchUsage(id) EXCEPT !.amount = Absent]
BatchEmptyType(id) == [BatchUsage(id) EXCEPT !.lineItemType = ""]
BatchBadBilling(id) ==
  [BatchUsage(id) EXCEPT !.billingStart = Instant(2026, 2, 2, 0)]
BatchReversedUsage(id) == [BatchUsage(id) EXCEPT !.usageStart = Feb01At01Utc]
BatchEqualUsage(itemType) ==
  [BatchUsage(20) EXCEPT !.lineItemType = itemType,
                         !.usageStart = Feb01At00Utc, !.usageAmount = Amt(0, 0)]

NormalizationFault(field, cause) == Fault("Normalization", field, cause)
AccountFault(field) == Fault("InvalidAccount", field, "none")
ReservationFault == Fault("InvalidReservation", "reservationArn", "none")

BadDecimal == Txt("1e3")
TooPreciseUsageAmount == Txt("0.00000000001")
OverflowUsageAmount == Txt("17014118346046923173168730371.5884105728")
TooPreciseCostAmount == Txt("0.00000000001")
OverflowCostAmount == Txt("17014118346046923173168730371.5884105728")

UsageAmountFault(cause) == Fault("InvalidUsageAmount", "usageAmount", cause)
ShortAccount == <<1, 2, 3>>

BatchCurrencyAndCost(id) ==
  [BatchUsage(id) EXCEPT !.currency = "US1", !.amount = BadDecimal]

BatchInvalidUsageAmount(id, value) ==
  [BatchUsage(id) EXCEPT !.usageAmount = value]

BatchInvalidCostAmount(id, value) ==
  [BatchUsage(id) EXCEPT !.amount = value]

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

InvalidDecimalCostRejection ==
  RejectFixture(<<BatchUsage(20), BatchInvalidCostAmount(23, BadDecimal)>>,
                2, NormalizationFault("amount", "InvalidAmount(InvalidDecimal)"))

TooPreciseCostRejection ==
  RejectFixture(<<BatchUsage(20), BatchInvalidCostAmount(24, TooPreciseCostAmount)>>,
                2, NormalizationFault("amount", "InvalidAmount(TooPrecise)"))

OverflowCostRejection ==
  RejectFixture(<<BatchUsage(20), BatchInvalidCostAmount(25, OverflowCostAmount)>>,
                2, NormalizationFault("amount", "InvalidAmount(Overflow)"))

ReservationMismatchRejection ==
  RejectFixture(<<BatchUsage(20), [BatchFee(5) EXCEPT !.service = "AmazonEC2"],
                  BatchFee(10)>>, 2, ReservationFault)

DynamoTableRejection ==
  RejectFixture(<<BatchUsage(20), BatchDynamoTable(5)>>, 2, ReservationFault)

DynamoLegacyCapacityRejection ==
  RejectFixture(<<BatchUsage(42), BatchDynamoLegacyCapacity(43)>>, 2, ReservationFault)
DynamoUuidRejection ==
  RejectFixture(<<BatchUsage(42), BatchDynamoCapacity(43)>>, 2, ReservationFault)
DynamoLegacyAliasRejection ==
  RejectFixture(<<BatchUsage(44), BatchDynamoLegacyAlias(45)>>, 2, ReservationFault)
DynamoShortLegacyRejection ==
  RejectFixture(<<BatchUsage(46), BatchDynamoShortLegacy(47)>>, 2, ReservationFault)

BatchTypeRejection(id, itemType) ==
  RejectFixture(<<BatchUsage(20), [BatchUsage(id) EXCEPT !.lineItemType = itemType],
                  BatchFee(10)>>, 2, ValueFault("lineItemType"))

BlankTypeRejection == BatchTypeRejection(44, BlankLineItemType)
ControlTypeRejection == BatchTypeRejection(45, ControlLineItemType)

InvalidDecimalUsageRejection ==
  RejectFixture(<<BatchUsage(20), BatchInvalidUsageAmount(23, BadDecimal)>>,
                2, UsageAmountFault("InvalidDecimal"))

TooPreciseUsageRejection ==
  RejectFixture(<<BatchUsage(20),
                  BatchInvalidUsageAmount(24, TooPreciseUsageAmount)>>,
                2, UsageAmountFault("TooPrecise"))

OverflowUsageRejection ==
  RejectFixture(<<BatchUsage(20),
                  BatchInvalidUsageAmount(25, OverflowUsageAmount)>>,
                2, UsageAmountFault("Overflow"))
BatchRejections ==
  {CurrencyFirstRejection, CostFirstRejection,
   InvalidDecimalCostRejection, TooPreciseCostRejection, OverflowCostRejection,
   InvalidDecimalUsageRejection, TooPreciseUsageRejection,
   OverflowUsageRejection,
   DynamoTableRejection, DynamoUuidRejection, DynamoLegacyCapacityRejection,
   DynamoLegacyAliasRejection, DynamoShortLegacyRejection,
   BlankTypeRejection, ControlTypeRejection,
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
                 1, UsageAmountFault("InvalidDecimal")),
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
   ReservationMismatchRejection,
   RejectFixture(<<BatchEqualUsage("Usage")>>, 1, ValueFault("usageEnd")),
   RejectFixture(<<BatchEqualUsage("DiscountedUsage")>>, 1, ValueFault("usageEnd")),
   RejectFixture(<<BatchEqualUsage("SavingsPlanCoveredUsage")>>, 1, ValueFault("usageEnd"))}

CalendarUsageStartRejection ==
  RejectFixture(<<LeapCenturyUsage,
                  [NonLeapCenturyUsage EXCEPT !.usageStart = Instant(1900, 2, 29, 0)],
                  OrdinaryLeapUsage>>, 2, ValueFault("usageStart"))

CalendarUsageEndRejection ==
  RejectFixture(<<LeapCenturyUsage,
                  [NonLeapCenturyUsage EXCEPT !.usageEnd = Instant(1900, 2, 29, 0)]>>,
                2, ValueFault("usageEnd"))

CalendarBillingDayRejection ==
  RejectFixture(<<LeapCenturyUsage,
                  [LeapCenturyUsage EXCEPT !.rowId = 93,
                                           !.billingStart = Instant(2000, 2, 29, 0)]>>,
                2, ValueFault("billingPeriodStartDate"))

CalendarBillingHourRejection ==
  RejectFixture(<<LeapCenturyUsage,
                  [OrdinaryLeapUsage EXCEPT !.billingStart = Instant(2004, 3, 1, 1)]>>,
                2, ValueFault("billingPeriodStartDate"))

BatchCalendarRejections ==
  {CalendarUsageStartRejection, CalendarUsageEndRejection,
   CalendarBillingDayRejection, CalendarBillingHourRejection}

BatchSameSourceRejection ==
  RejectFixture(<<BatchInstantFee,
                  [BatchInstantFee EXCEPT !.lineItemType = "Usage", !.amount = Absent]>>,
                2, RequiredFault("amount", "Missing"))

BatchRdsSnapshotRejection ==
  RejectFixture([BatchRdsSnapshotInput EXCEPT ![3].usageStart = Instant(2026, 1, 5, 14)],
                3, ValueFault("usageEnd"))

BatchRecoveryInput(accepted, rejected) ==
  CASE accepted = BatchSameSourceInput /\ rejected = BatchSameSourceRejection.rows ->
         BatchSameSourceCorrectedInput
    [] accepted = BatchRdsSnapshotInitial /\ rejected = BatchRdsSnapshotRejection.rows ->
         BatchRdsSnapshotInput
    [] OTHER -> accepted

RejectionsAfter(rows) ==
  CASE rows = BatchCalendarInput -> BatchCalendarRejections
    [] rows = BatchSameSourceInput -> {BatchSameSourceRejection}
    [] rows = BatchRdsSnapshotInitial -> {BatchRdsSnapshotRejection}
    [] rows \in BatchReservationInputs -> {ReservationMismatchRejection}
    [] OTHER -> BatchRejections

BatchRejectedInputs(rows) == {fixture.rows : fixture \in RejectionsAfter(rows)}

BatchStructuralFault(row) ==
  IF row.lineItemType = "" THEN RequiredFault("lineItemType", "Empty")
  ELSE IF row.billingStart = NoInstant THEN RequiredFault("billingPeriodStartDate", "Empty")
  ELSE IF row.usageStart = NoInstant THEN RequiredFault("usageStart", "Missing")
  ELSE IF row.usageEnd = NoInstant THEN RequiredFault("usageEnd", "Missing")
  ELSE IF row.usageAmount = Absent THEN RequiredFault("usageAmount", "Missing")
  ELSE IF row.amount = Absent THEN RequiredFault("amount", "Missing")
  ELSE IF row.currency = "" THEN RequiredFault("currency", "Empty")
  ELSE IF row.currency = "USDD" THEN RequiredFault("currency", "TooLong")
  ELSE NoFault

BatchRowFault(row, month) ==
  LET structural == BatchStructuralFault(row)
  IN IF structural # NoFault THEN structural
     ELSE IF row.lineItemType \in InvalidLineItemTypes THEN ValueFault("lineItemType")
     ELSE IF month = NoBillingMonth THEN ValueFault("billingPeriodStartDate")
     ELSE IF ~InstantValid(row.usageStart) THEN ValueFault("usageStart")
     ELSE IF ~InstantValid(row.usageEnd) THEN ValueFault("usageEnd")
     ELSE IF UsageWindowInvalid(row.lineItemType, InstantOrder(row.usageStart),
                                InstantOrder(row.usageEnd)) THEN ValueFault("usageEnd")
     ELSE IF row.usageAmount = BadDecimal
          THEN UsageAmountFault("InvalidDecimal")
     ELSE IF row.usageAmount = TooPreciseUsageAmount
          THEN UsageAmountFault("TooPrecise")
     ELSE IF row.usageAmount = OverflowUsageAmount
          THEN UsageAmountFault("Overflow")
     ELSE IF row.usageAmount.tag # "Amount" THEN UsageAmountFault("InvalidDecimal")
     ELSE IF row.currency \notin {"USD", "EUR"} THEN ValueFault("currency")
     ELSE IF row.payerAccount = <<>> THEN NormalizationFault("payerAccount", "EmptyField")
     ELSE IF row.usageAccount = <<>> THEN NormalizationFault("usageAccount", "EmptyField")
     ELSE IF row.amount = BadDecimal
          THEN NormalizationFault("amount", "InvalidAmount(InvalidDecimal)")
     ELSE IF row.amount = TooPreciseCostAmount
          THEN NormalizationFault("amount", "InvalidAmount(TooPrecise)")
     ELSE IF row.amount = OverflowCostAmount
          THEN NormalizationFault("amount", "InvalidAmount(Overflow)")
     ELSE IF row.amount.tag # "Amount" THEN NormalizationFault("amount", "InvalidAmount(InvalidDecimal)")
     ELSE IF ~AccountValid(row.payerAccount) THEN AccountFault("payerAccount")
     ELSE IF ~AccountValid(row.usageAccount) THEN AccountFault("usageAccount")
     ELSE IF ReservationInvalid(row) THEN ReservationFault
     ELSE NoFault

BatchChargeCategory(line) ==
  CASE line.lineItemType \in StrictUsageTypes -> "Usage"
    [] line.lineItemType = "Fee" ->
         IF line.reservationArn = "" THEN "Fee" ELSE "Commitment"
    [] line.lineItemType \in {"FlatRateSubscription", "FlateRateSubscription"} -> "Fee"
    [] line.lineItemType \in {"RIFee", "SavingsPlanRecurringFee",
                             "SavingsPlanUpfrontFee", "CommitmentFee"} -> "Commitment"
    [] line.lineItemType = "Credit" -> "Credit"
    [] line.lineItemType = "Refund" -> "Refund"
    [] line.lineItemType = "Tax" -> "Tax"
    [] line.lineItemType \in {"Discount", "EdpDiscount", "PrivateRateDiscount",
                             "BundledDiscount", "SavingsPlanNegation"} -> "Discount"
    [] OTHER -> "Unclassified"

BatchIdentity(kind, reason, account, region, service, resource) ==
  [kind |-> kind, reason |-> reason, account |-> account,
   region |-> region, service |-> service, resource |-> resource]

UnmatchedBatchIdentity(reason) == BatchIdentity("Unmatched", reason, <<>>, "", "", Absent)

BatchResourceIdentity(line) ==
  LET service == CanonicalBatchService(line.service)
  IN IF line.resource = Absent THEN UnmatchedBatchIdentity("MissingResourceId")
     ELSE IF service = "" \/
             (service = "rds" /\ line.resource \notin {FirstRdsSnapshot, DistinctRdsSnapshot})
          THEN UnmatchedBatchIdentity("UnknownService")
     ELSE BatchIdentity("Matched", "none", line.usageAccount, line.region, service, line.resource)

BatchConsumerObservations(lines) ==
  [i \in 1..Len(lines) |->
     [chargeCategory |-> BatchChargeCategory(lines[i]),
      identity |-> BatchResourceIdentity(lines[i]),
      amount |-> lines[i].amount,
      currency |-> lines[i].currency]]

ExpectedBatchCategories(rows) ==
  CASE rows \in {BatchUsageReplayInput, BatchExchangeInput, BatchExchangeAliasInput} ->
         <<"Usage", "Commitment">>
    [] rows = BatchUnknownTypeInput -> <<"Unclassified", "Fee">>
    [] rows \in {BatchSameSourceInput, BatchSameSourceCorrectedInput} -> <<"Usage", "Fee">>
    [] rows \in {BatchCalendarInput, BatchRdsSnapshotInitial, BatchRdsSnapshotInput} ->
         [i \in 1..Len(rows) |-> "Usage"]
    [] rows \in BatchReservationInputs -> [i \in 1..Len(rows) |-> "Commitment"]
    [] OTHER -> <<>>

ExpectedBatchIdentities(rows) ==
  LET matched == BatchIdentity("Matched", "none", UsageAccount, "us-east-1", "ec2", Txt("res-alpha"))
      absent == UnmatchedBatchIdentity("MissingResourceId")
  IN CASE rows \in {BatchExchangeInput, BatchExchangeAliasInput} ->
            <<matched, BatchIdentity("Matched", "none", UsageAccount, "eu-west-1", "ec2",
                                     Txt("i-0123456789abcdef0"))>>
       [] rows = BatchCalendarInput ->
            <<BatchIdentity("Matched", "none", UsageAccount, "us-east-1", "ec2",
                            Txt("i-leap-century")),
              BatchIdentity("Matched", "none", UsageAccount, "us-east-1", "ec2",
                            Txt("i-leap-day")), absent>>
       [] rows = BatchComputeCacheInput -> <<absent, absent, absent>>
       [] rows = BatchAnalyticsSearchInput ->
            <<absent, BatchIdentity("Matched", "none", UsageAccount, "us-east-1", "opensearch",
                                    OpenSearchDomain)>>
       [] rows = BatchSameSourceCorrectedInput ->
            <<matched, BatchIdentity("Matched", "none", UsageAccount, "us-east-1", "ec2",
                                     Txt("res-beta"))>>
       [] rows \in {BatchRdsSnapshotInitial, BatchRdsSnapshotInput} ->
            SubSeq(<<BatchIdentity("Matched", "none", UsageAccount, "us-east-1", "rds", FirstRdsSnapshot),
                     UnmatchedBatchIdentity("UnknownService"),
                     BatchIdentity("Matched", "none", UsageAccount, "us-east-1", "rds", DistinctRdsSnapshot)>>,
                   1, Len(rows))
       [] OTHER -> <<matched, absent>>

ExpectedBatchMonths(rows) ==
  CASE rows = BatchCalendarInput -> << <<2000, 2>>, <<2004, 3>>, <<1900, 2>> >>
    [] rows \in {BatchRdsSnapshotInitial, BatchRdsSnapshotInput, BatchRdsSnapshotRejection.rows} ->
         [i \in 1..Len(rows) |-> <<2026, 1>>]
    [] OTHER -> [i \in 1..Len(rows) |-> <<2026, 2>>]

BatchLine(row, month) ==
  [sourceRowId |-> row.rowId,
   lineType |-> CurLine,
   region |-> row.region,
   lineItemType |-> row.lineItemType,
   resource |-> row.resource,
   billingMonth |-> month,
   usageStart |-> row.usageStart,
   usageEnd |-> row.usageEnd,
   usageAmount |-> row.usageAmount,
   amount |-> row.amount,
   currency |-> row.currency,
   payerAccount |-> row.payerAccount,
   usageAccount |-> row.usageAccount,
   service |-> row.service,
   reservationArn |-> row.reservation.arn]

BatchAcceptedOutput(lines) ==
  [status |-> "Accepted", sourceRowId |-> 0, fault |-> NoFault,
   lines |-> lines, observations |-> BatchConsumerObservations(lines)]

BatchLineMatches(line, row, month) ==
  /\ line.sourceRowId = row.rowId
  /\ line.lineType = CurLine
  /\ line.region = row.region
  /\ line.lineItemType = row.lineItemType
  /\ line.resource = row.resource
  /\ line.billingMonth = month
  /\ line.usageStart = row.usageStart
  /\ line.usageEnd = row.usageEnd
  /\ line.usageAmount = row.usageAmount
  /\ line.amount = row.amount
  /\ line.currency = row.currency
  /\ line.payerAccount = row.payerAccount
  /\ line.usageAccount = row.usageAccount
  /\ line.service = row.service
  /\ line.reservationArn = row.reservation.arn
  /\ ~ReservationInvalid(row)

BatchPrefixMatches(lines, rows, months) ==
  IF Len(lines) <= Len(rows) /\ Len(lines) <= Len(months)
  THEN \A i \in 1..Len(lines) : BatchLineMatches(lines[i], rows[i], months[i])
  ELSE FALSE

BatchLinesMatch(lines, rows, observations) ==
  LET categories == ExpectedBatchCategories(rows)
      identities == ExpectedBatchIdentities(rows)
  IN /\ Len(lines) = Len(rows)
     /\ BatchPrefixMatches(lines, rows, ExpectedBatchMonths(rows))
     /\ (IF /\ Len(lines) = Len(categories)
            /\ Len(lines) = Len(identities)
            /\ Len(lines) = Len(observations)
         THEN \A i \in 1..Len(lines) :
                /\ observations[i].chargeCategory = categories[i]
                /\ observations[i].identity = identities[i]
                /\ observations[i].amount = rows[i].amount
                /\ observations[i].currency = rows[i].currency
         ELSE FALSE)

BatchNoResult ==
  [status |-> "None", sourceRowId |-> 0, fault |-> NoFault,
   lines |-> <<>>, observations |-> <<>>]

BatchRejected(id, fault) ==
  [status |-> "Rejected", sourceRowId |-> id, fault |-> fault,
   lines |-> <<>>, observations |-> <<>>]

BatchCall(rows, outcome) == [rows |-> rows, outcome |-> outcome]
NoBatchCall == BatchCall(<<>>, BatchNoResult)

VARIABLES result, committed, lastInput, acceptedRow, acceptedCalls, consumerObservations,
          repeatedSuccess, singlePhase, rejectedRow, replayOutcome, recoveryObservations,
          batchResult, batchInput, batchCursor, batchPhase, batchStaged, initialBatch,
          replayedRejection

singleVars == <<result, committed, lastInput, acceptedRow, acceptedCalls,
                consumerObservations, repeatedSuccess, singlePhase, rejectedRow,
                replayOutcome, recoveryObservations>>
batchVars == <<batchResult, batchInput, batchCursor, batchPhase, batchStaged,
               initialBatch, replayedRejection>>
vars == <<singleVars, batchVars>>

Init ==
  /\ result = NoResult
  /\ committed = <<>>
  /\ lastInput = NoRow
  /\ acceptedRow = NoRow
  /\ acceptedCalls = 0
  /\ consumerObservations = <<>>
  /\ repeatedSuccess = FALSE
  /\ singlePhase = "Ready"
  /\ rejectedRow = NoRow
  /\ replayOutcome = NoResult
  /\ recoveryObservations = <<>>
  /\ batchResult = BatchNoResult
  /\ batchInput = <<>>
  /\ batchCursor = 0
  /\ batchPhase = "Ready"
  /\ batchStaged = <<>>
  /\ initialBatch = NoBatchCall
  /\ replayedRejection = NoBatchCall

BatchReading ==
  batchPhase \in {"ReadingInitial", "ReadingInitialRepeat", "ReadingAdverse",
                  "ReadingReplay", "ReadingRejectedReplay"}

BatchSeed == batchPhase = "Ready" /\ result = NoResult

BeginBatch(rows, phase) ==
  /\ batchInput' = rows
  /\ batchCursor' = 1
  /\ batchPhase' = phase
  /\ batchStaged' = <<>>
  /\ batchResult' = BatchNoResult
  /\ replayedRejection' = IF phase = "ReadingRejectedReplay"
                          THEN BatchCall(batchInput, batchResult) ELSE replayedRejection
  /\ UNCHANGED initialBatch

BatchScan ==
  /\ BatchReading
  /\ batchCursor \in 1..Len(batchInput)
  /\ LET row == batchInput[batchCursor]
         month == BillingMonth(row.billingStart)
         fault == BatchRowFault(row, month)
     IN IF fault = NoFault
        THEN /\ batchStaged' = Append(batchStaged, BatchLine(row, month))
             /\ batchCursor' = batchCursor + 1
             /\ UNCHANGED <<batchPhase, batchResult>>
        ELSE /\ batchPhase' = IF batchPhase = "ReadingRejectedReplay"
                              THEN "RejectedAgain" ELSE "Rejected"
             /\ batchStaged' = <<>>
             /\ batchResult' = BatchRejected(row.rowId, fault)
             /\ UNCHANGED batchCursor
  /\ UNCHANGED <<batchInput, initialBatch, replayedRejection>>

BatchFinish ==
  /\ BatchReading
  /\ batchCursor = Len(batchInput) + 1
  /\ LET outcome == BatchAcceptedOutput(batchStaged)
     IN /\ batchResult' = outcome
        /\ initialBatch' = IF batchPhase = "ReadingInitial"
                           THEN BatchCall(batchInput, outcome) ELSE initialBatch
  /\ batchPhase' = CASE batchPhase = "ReadingInitialRepeat" -> "AcceptedRepeat"
                     [] batchPhase = "ReadingReplay" -> "Recovered"
                     [] OTHER -> "Accepted"
  /\ UNCHANGED <<batchInput, batchCursor, batchStaged, replayedRejection>>

BatchNext ==
  \/ (/\ BatchSeed
      /\ (\E rows \in BatchAcceptedInputs : BeginBatch(rows, "ReadingInitial")))
  \/ (/\ batchPhase = "Accepted"
      /\ batchInput = BatchSameSourceInput
      /\ BeginBatch(batchInput, "ReadingInitialRepeat"))
  \/ (/\ (batchPhase = "AcceptedRepeat" \/
          (batchPhase = "Accepted" /\ batchInput # BatchSameSourceInput))
      /\ batchInput \in BatchAcceptedInputs
      /\ (\E rows \in BatchRejectedInputs(batchInput) : BeginBatch(rows, "ReadingAdverse")))
  \/ (/\ batchPhase = "Rejected"
      /\ batchInput \in BatchRejectedInputs(initialBatch.rows)
      /\ BeginBatch(batchInput, "ReadingRejectedReplay"))
  \/ (/\ batchPhase = "RejectedAgain"
      /\ BeginBatch(BatchRecoveryInput(initialBatch.rows, batchInput), "ReadingReplay"))
  \/ BatchScan
  \/ BatchFinish
  \/ (batchPhase = "Recovered" /\ UNCHANGED batchVars)

AcceptFirst(row) ==
  /\ row \in InitialRowsWithResource
  /\ result = NoResult
  /\ committed = <<>>
  /\ lastInput = NoRow
  /\ acceptedRow = NoRow
  /\ UNCHANGED batchVars
  /\ LET out == Adapter(row) IN
       (/\ result' = out
        /\ committed' = <<out>>
        /\ lastInput' = row
        /\ acceptedRow' = row
        /\ acceptedCalls' = 1
        /\ consumerObservations' = <<ObserveNormalizedLine(out.line)>>
        /\ repeatedSuccess' = FALSE
        /\ singlePhase' = "Accepted"
        /\ UNCHANGED <<rejectedRow, replayOutcome, recoveryObservations>>)

\* Boundary case: optional resource absent -> line retained without resource.
Boundary(row) ==
  /\ row \in ValidRowsWithoutResource
  /\ result = NoResult
  /\ committed = <<>>
  /\ lastInput = NoRow
  /\ acceptedRow = NoRow
  /\ UNCHANGED batchVars
  /\ LET out == Adapter(row) IN
       (/\ result' = out
        /\ committed' = <<out>>
        /\ lastInput' = row
        /\ acceptedRow' = row
        /\ acceptedCalls' = 1
        /\ consumerObservations' = <<ObserveNormalizedLine(out.line)>>
        /\ repeatedSuccess' = FALSE
        /\ singlePhase' = "Accepted"
        /\ UNCHANGED <<rejectedRow, replayOutcome, recoveryObservations>>)

\* The accepted case repeated through the consuming boundary with the very
\* same row: the observable result is preserved and the published history is
\* two copies of that one line.
AcceptRepeat(row) ==
  /\ row \in ValidRows
  /\ row = lastInput
  /\ row = acceptedRow
  /\ singlePhase = "Accepted"
  /\ Len(committed) = 1
  /\ result = LineOutcome(row)
  /\ UNCHANGED batchVars
  /\ LET out == Adapter(row) IN
       (/\ result' = out
        /\ committed' = Append(committed, out)
        /\ lastInput' = row
        /\ acceptedRow' = row
        /\ acceptedCalls' = 2
        /\ consumerObservations' = Append(consumerObservations,
                                          ObserveNormalizedLine(out.line))
        /\ repeatedSuccess' = TRUE
        /\ UNCHANGED <<singlePhase, rejectedRow, replayOutcome, recoveryObservations>>)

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
  /\ singlePhase = "Accepted"
  /\ Len(committed) \in 1..2
  /\ (IF Len(committed) = 1 THEN result = committed[1]
      ELSE IF Len(committed) = 2 THEN result = committed[2]
      ELSE FALSE)
  /\ UNCHANGED committed
  /\ UNCHANGED acceptedRow
  /\ UNCHANGED <<acceptedCalls, consumerObservations, repeatedSuccess, batchVars,
                 replayOutcome, recoveryObservations>>
  /\ result' = Adapter(row)
  /\ lastInput' = row
  /\ singlePhase' = "Rejected"
  /\ rejectedRow' = row

ReplayAdverse ==
  /\ singlePhase = "Rejected"
  /\ result.kind = "RowError"
  /\ result.sourceRow = rejectedRow
  /\ lastInput = rejectedRow
  /\ replayOutcome' = Adapter(lastInput)
  /\ singlePhase' = "Replayed"
  /\ UNCHANGED <<result, committed, lastInput, acceptedRow, acceptedCalls,
                 consumerObservations, repeatedSuccess, rejectedRow,
                 recoveryObservations, batchVars>>

RecoverReplay ==
  /\ singlePhase = "Replayed"
  /\ replayOutcome.kind = "RowError"
  /\ replayOutcome.sourceRow = rejectedRow
  /\ replayOutcome = result
  /\ Len(committed) \in 1..2
  /\ LET row == SingleRecoveryInput(acceptedRow, rejectedRow)
         out == Adapter(row)
     IN /\ result' = out
        /\ lastInput' = row
        /\ recoveryObservations' = <<ObserveNormalizedLine(out.line)>>
  /\ singlePhase' = "Recovered"
  /\ UNCHANGED <<committed, acceptedRow, acceptedCalls, consumerObservations,
                 repeatedSuccess, rejectedRow, replayOutcome, batchVars>>

\* A completed observation may stutter; it publishes nothing.
Terminal ==
  /\ result.kind \in {"Line", "RowError"}
  /\ UNCHANGED vars

SingleNext ==
  \/ (\E row \in InitialRowsWithResource : AcceptFirst(row))
  \/ (\E row \in ValidRowsWithoutResource : Boundary(row))
  \/ AcceptRepeat(acceptedRow)
  \/ (\E row \in InvalidRows : Adverse(row))
  \/ ReplayAdverse
  \/ RecoverReplay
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
        /\ result.line.sourceRowId = result.sourceRow.rowId
        /\ CommittedOneIsResult
  /\ consumerObservations = <<ExpectedConsumerObservation(result.sourceRow)>>

HappyExact ==
  /\ result.kind = "Line"
  /\ result.line.lineType = CurLine
  /\ result.line.resource \in ResourceValues
  /\ result.line.resource = result.sourceRow.resource
        /\ result.sourceRow \in ValidRowsWithResource
        /\ result.line.sourceRowId = result.sourceRow.rowId
        /\ CommittedTwoEqualResult
  /\ consumerObservations =
       <<ExpectedConsumerObservation(result.sourceRow),
         ExpectedConsumerObservation(result.sourceRow)>>

FailureExact ==
  /\ result.kind = "RowError"
  /\ result.line = NoLine
  /\ FailureCommittedOK
  /\ result.sourceRow \in InvalidRows
  /\ result.sourceRow = rejectedRow
  /\ rejectedRow = lastInput
  /\ result.fault = SingleRowFault(result.sourceRow)
  /\ NamedFieldInvalid(result.sourceRow, result.fault)
  /\ result.sourceRow # acceptedRow

FailureAfterRepeatExact ==
  /\ FailureExact
  /\ acceptedCalls = 2
  /\ Len(committed) = 2
  /\ consumerObservations =
       <<ExpectedConsumerObservation(acceptedRow),
         ExpectedConsumerObservation(acceptedRow)>>

SingleReplayExact ==
  /\ singlePhase = "Replayed"
  /\ replayOutcome = result
  /\ replayOutcome = RowError(rejectedRow)
  /\ rejectedRow = lastInput
  /\ rejectedRow # acceptedRow

SingleRejectionExact ==
  /\ singlePhase = "Rejected"
  /\ result.kind = "RowError"
  /\ result.sourceRow = rejectedRow
  /\ rejectedRow = lastInput
  /\ result.fault = SingleRowFault(result.sourceRow)
  /\ NamedFieldInvalid(result.sourceRow, result.fault)
  /\ Len(committed) \in 1..2
  /\ committed[1] = LineOutcome(acceptedRow)

SingleRecoveryExact ==
  /\ singlePhase = "Recovered"
  /\ acceptedRow \in ValidRows
  /\ rejectedRow \in InvalidRows
  /\ replayOutcome = RowError(rejectedRow)
  /\ NamedFieldInvalid(rejectedRow, replayOutcome.fault)
  /\ LET row == SingleRecoveryInput(acceptedRow, rejectedRow)
     IN /\ row \in ValidRows
        /\ lastInput = row
        /\ result = LineOutcome(row)
        /\ recoveryObservations = <<ExpectedConsumerObservation(row)>>
        /\ (IF row = acceptedRow
            THEN IF Len(committed) \in 1..2 /\ Len(consumerObservations) = Len(committed)
                 THEN /\ result = committed[Len(committed)]
                      /\ recoveryObservations = <<consumerObservations[Len(committed)]>>
                 ELSE FALSE
            ELSE TRUE)

EdgeLineExact ==
  /\ result.kind = "Line"
  /\ result.line.lineType = CurLine
  /\ result.line.resource = Absent
  /\ result.line.resource = result.sourceRow.resource
  /\ result.sourceRow \in ValidRowsWithoutResource
  /\ result.line.sourceRowId = result.sourceRow.rowId

EdgeExact ==
  /\ EdgeLineExact
  /\ CommittedOneIsResult
  /\ consumerObservations = <<ExpectedConsumerObservation(result.sourceRow)>>

EdgeRepeatExact ==
  /\ EdgeLineExact
  /\ CommittedTwoEqualResult
  /\ consumerObservations =
       <<ExpectedConsumerObservation(result.sourceRow),
         ExpectedConsumerObservation(result.sourceRow)>>

BatchRejectionMatches(fixture, outcome) ==
  /\ outcome.status = "Rejected"
  /\ outcome.sourceRowId = fixture.rows[fixture.index].rowId
  /\ outcome.fault = fixture.fault
  /\ outcome.lines = <<>>
  /\ outcome.observations = <<>>

BatchRejectionAt(fixture) ==
  /\ batchInput = fixture.rows
  /\ batchCursor = fixture.index
  /\ BatchRejectionMatches(fixture, batchResult)

BatchAdverseOK ==
  \E fixture \in RejectionsAfter(initialBatch.rows) :
    /\ (IF batchPhase \in {"ReadingAdverse", "ReadingRejectedReplay"}
        THEN /\ batchInput = fixture.rows
             /\ batchCursor \in 1..fixture.index
        ELSE BatchRejectionAt(fixture))
    /\ (CASE batchPhase = "ReadingRejectedReplay" ->
                /\ replayedRejection.rows = fixture.rows
                /\ BatchRejectionMatches(fixture, replayedRejection.outcome)
          [] batchPhase = "RejectedAgain" ->
                replayedRejection = BatchCall(batchInput, batchResult)
          [] OTHER -> replayedRejection = NoBatchCall)

AcceptedBatchMatches(rows, outcome) ==
  /\ rows \in BatchPublishableInputs
  /\ outcome.status = "Accepted"
  /\ outcome.sourceRowId = 0
  /\ outcome.fault = NoFault
  /\ BatchLinesMatch(outcome.lines, rows, outcome.observations)

BatchAcceptedExact ==
  /\ batchCursor = Len(batchInput) + 1
  /\ batchResult.lines = batchStaged
  /\ AcceptedBatchMatches(batchInput, batchResult)

BatchExchangeExact ==
  IF batchPhase = "Accepted"
     /\ batchInput \in {BatchExchangeInput, BatchExchangeAliasInput}
     /\ batchCursor = Len(batchInput) + 1
  THEN /\ BatchAcceptedExact
       /\ batchResult.lines[2].service = batchInput[2].service
       /\ batchResult.lines[2].region = "eu-west-1"
       /\ batchResult.lines[2].resource = Txt("i-0123456789abcdef0")
       /\ batchResult.lines[2].reservationArn = Ec2TrueUpReservation.arn
       /\ batchResult.observations[2].chargeCategory = "Commitment"
       /\ batchResult.lines[2].currency = "EUR"
       /\ batchResult.lines[2].currency = batchInput[2].currency
       /\ batchResult.lines[2].amount = Amt(-7, -5)
       /\ batchResult.lines[2].amount = batchInput[2].amount
  ELSE FALSE

BatchExchangeAliasExact ==
  IF batchPhase = "Accepted"
     /\ batchInput = BatchExchangeAliasInput
     /\ batchCursor = Len(BatchExchangeAliasInput) + 1
  THEN /\ BatchAcceptedExact
       /\ batchResult.lines[2].service = "AmazonEC2"
       /\ batchResult.lines[2].region = "eu-west-1"
       /\ batchResult.lines[2].resource = Txt("i-0123456789abcdef0")
       /\ batchResult.lines[2].reservationArn = Ec2TrueUpReservation.arn
       /\ batchResult.observations[2].chargeCategory = "Commitment"
       /\ batchResult.lines[2].currency = "EUR"
       /\ batchResult.lines[2].currency = batchInput[2].currency
       /\ batchResult.lines[2].amount = Amt(-7, -5)
       /\ batchResult.lines[2].amount = batchInput[2].amount
  ELSE FALSE

TypedFault(fault) ==
  CASE fault.kind = "None" -> fault = NoFault
    [] fault.kind = "InvalidRequiredField" ->
         /\ fault.field \in {"lineItemType", "billingPeriodStartDate", "usageStart",
                             "usageEnd", "usageAmount", "amount", "currency"}
         /\ fault.detail \in {"Missing", "Empty", "TooLong"}
    [] fault.kind = "InvalidValue" ->
         /\ fault.field \in {"lineItemType", "billingPeriodStartDate", "usageStart",
                             "usageEnd", "currency"}
         /\ fault.detail = "none"
    [] fault.kind = "InvalidUsageAmount" ->
         /\ fault.field = "usageAmount"
         /\ fault.detail \in {"InvalidDecimal", "TooPrecise", "Overflow"}
     [] fault.kind = "Normalization" ->
          /\ fault.field \in {"amount", "payerAccount", "usageAccount"}
          /\ fault.detail \in {"InvalidAmount(InvalidDecimal)", "InvalidAmount(TooPrecise)",
                               "InvalidAmount(Overflow)", "EmptyField"}
    [] fault.kind = "InvalidAccount" ->
         /\ fault.field \in {"payerAccount", "usageAccount"}
         /\ fault.detail = "none"
    [] fault.kind = "InvalidReservation" ->
         /\ fault.field = "reservationArn"
         /\ fault.detail = "none"
    [] OTHER -> FALSE

TypedFailureDistinction ==
  /\ TypedFault(NoFault)
  /\ TypedFault(RequiredFault("amount", "Missing"))
  /\ TypedFault(ValueFault("lineItemType"))
  /\ TypedFault(ValueFault("usageEnd"))
  /\ TypedFault(UsageAmountFault("InvalidDecimal"))
  /\ TypedFault(UsageAmountFault("TooPrecise"))
  /\ TypedFault(UsageAmountFault("Overflow"))
  /\ UsageAmountFault("InvalidDecimal").detail # UsageAmountFault("TooPrecise").detail
  /\ UsageAmountFault("TooPrecise").detail # UsageAmountFault("Overflow").detail
  /\ NormalizationFault("amount", "InvalidAmount(InvalidDecimal)").kind # UsageAmountFault("InvalidDecimal").kind
  /\ TypedFault(NormalizationFault("amount", "InvalidAmount(InvalidDecimal)"))
  /\ TypedFault(AccountFault("payerAccount"))
  /\ TypedFault(ReservationFault)
  /\ RequiredFault("amount", "Missing").kind # ValueFault("amount").kind
   /\ UsageAmountFault("Overflow").kind # NormalizationFault("amount", "InvalidAmount(InvalidDecimal)").kind
   /\ TypedFault(NormalizationFault("amount", "InvalidAmount(TooPrecise)"))
   /\ TypedFault(NormalizationFault("amount", "InvalidAmount(Overflow)"))
   /\ NormalizationFault("amount", "InvalidAmount(InvalidDecimal)").detail #
      NormalizationFault("amount", "InvalidAmount(TooPrecise)").detail
   /\ NormalizationFault("amount", "InvalidAmount(TooPrecise)").detail #
      NormalizationFault("amount", "InvalidAmount(Overflow)").detail
   /\ ReservationFault.kind # RequiredFault("reservationArn", "Missing").kind
  /\ TypedFault(Fault("Normalization", "amount", "InvalidAmount(InvalidDecimal)"))

BatchStagingOK ==
  IF BatchReading
  THEN LET months == IF batchPhase \in {"ReadingAdverse", "ReadingRejectedReplay"}
                        /\ initialBatch.rows = BatchCalendarInput
                     THEN << <<2000, 2>> >>
                     ELSE ExpectedBatchMonths(batchInput)
       IN /\ batchResult = BatchNoResult
          /\ Len(batchStaged) = batchCursor - 1
          /\ BatchPrefixMatches(batchStaged, batchInput, months)
  ELSE batchPhase \in {"Accepted", "AcceptedRepeat", "Recovered"} \/ batchStaged = <<>>

BatchStateOK ==
  /\ BatchStagingOK
  /\ TypedFailureDistinction
  /\ TypedFault(batchResult.fault)
  /\ TypedFault(replayedRejection.outcome.fault)
  /\ (IF batchPhase \in {"Ready", "ReadingInitial"}
      THEN initialBatch = NoBatchCall
      ELSE /\ initialBatch.rows \in BatchAcceptedInputs
           /\ AcceptedBatchMatches(initialBatch.rows, initialBatch.outcome))
  /\ CASE batchPhase = "Ready" ->
            /\ batchInput = <<>>
            /\ batchCursor = 0
            /\ batchResult = BatchNoResult
       [] batchPhase = "ReadingInitial" -> batchInput \in BatchAcceptedInputs
       [] batchPhase = "ReadingInitialRepeat" ->
            /\ batchInput = BatchSameSourceInput
            /\ batchInput = initialBatch.rows
       [] batchPhase = "ReadingReplay" -> TRUE
       [] batchPhase \in {"ReadingAdverse", "Rejected", "ReadingRejectedReplay", "RejectedAgain"} ->
            BatchAdverseOK
       [] batchPhase \in {"Accepted", "AcceptedRepeat"} ->
            /\ BatchAcceptedExact
            /\ initialBatch = BatchCall(batchInput, batchResult)
            /\ (batchPhase = "AcceptedRepeat" => batchInput = BatchSameSourceInput)
       [] batchPhase = "Recovered" ->
            /\ BatchAcceptedExact
            /\ (batchInput = initialBatch.rows => batchResult = initialBatch.outcome)
       [] OTHER -> FALSE
  /\ (CASE batchPhase \in {"ReadingReplay", "Recovered"} ->
              /\ batchInput = BatchRecoveryInput(initialBatch.rows, replayedRejection.rows)
              /\ (\E fixture \in RejectionsAfter(initialBatch.rows) :
                    /\ replayedRejection.rows = fixture.rows
                    /\ BatchRejectionMatches(fixture, replayedRejection.outcome))
        [] batchPhase \in {"ReadingAdverse", "Rejected", "ReadingRejectedReplay", "RejectedAgain"} -> TRUE
        [] OTHER -> replayedRejection = NoBatchCall)

SingleStateOK ==
  CASE singlePhase = "Ready" ->
         /\ rejectedRow = NoRow
         /\ replayOutcome = NoResult
    [] singlePhase = "Accepted" ->
         /\ acceptedRow \in ValidRows
         /\ lastInput = acceptedRow
         /\ result = LineOutcome(acceptedRow)
         /\ Len(committed) \in 1..2
         /\ rejectedRow = NoRow
         /\ replayOutcome = NoResult
    [] singlePhase = "Rejected" ->
         /\ lastInput = rejectedRow
         /\ rejectedRow \in InvalidRows
         /\ result = Adapter(rejectedRow)
         /\ replayOutcome = NoResult
    [] singlePhase = "Replayed" ->
         /\ lastInput = rejectedRow
         /\ rejectedRow \in InvalidRows
         /\ result = Adapter(rejectedRow)
         /\ SingleReplayExact
    [] singlePhase = "Recovered" -> SingleRecoveryExact

TypeOK ==
  /\ result \in Results
  /\ TypedFault(result.fault)
  /\ Len(committed) <= 2
  /\ (\A i \in 1..Len(committed) : committed[i] \in LineOutcomes)
  /\ consumerObservations \in ConsumerObservationHistoryValues
  /\ acceptedCalls \in 0..2
  /\ repeatedSuccess \in BOOLEAN
  /\ lastInput \in InputRows \cup {NoRow}
  /\ acceptedRow \in ValidRows \cup {NoRow}
  /\ result.sourceRow \in InputRows \cup {NoRow}
  /\ singlePhase \in {"Ready", "Accepted", "Rejected", "Replayed", "Recovered"}
  /\ rejectedRow \in InvalidRows \cup {NoRow}
  /\ replayOutcome \in Results
  /\ (singlePhase # "Recovered" => recoveryObservations = <<>>)
  /\ SingleStateOK

\* Published history is the accepted line, unaffected by any rejection.
AcceptedHistoryOK ==
  /\ Len(committed) = acceptedCalls
  /\ Len(consumerObservations) = acceptedCalls
  /\ (\A i \in 1..Len(committed) :
       /\ committed[i] = LineOutcome(acceptedRow)
       /\ consumerObservations[i] = ObserveNormalizedLine(committed[i].line)
       /\ consumerObservations[i] = ExpectedConsumerObservation(acceptedRow))

RepeatedSuccessHistoryOK ==
  IF repeatedSuccess
  THEN /\ acceptedCalls = 2
       /\ Len(committed) = 2
       /\ Len(consumerObservations) = 2
       /\ committed = <<LineOutcome(acceptedRow), LineOutcome(acceptedRow)>>
       /\ consumerObservations =
            <<ExpectedConsumerObservation(acceptedRow),
              ExpectedConsumerObservation(acceptedRow)>>
  ELSE TRUE

HistoryOK ==
  /\ Len(committed) <= 2
  /\ (IF Len(committed) = 0
      THEN (/\ result = NoResult
            /\ lastInput = NoRow
            /\ acceptedRow = NoRow)
      ELSE (/\ acceptedRow \in ValidRows
            /\ CommittedIsAcceptedLine))

RetentionOK ==
  /\ (IF result \in LineOutcomes /\ singlePhase # "Recovered"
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
        /\ result.sourceRow = rejectedRow
        /\ rejectedRow = lastInput
        /\ result.fault = SingleRowFault(result.sourceRow)
        /\ NamedFieldInvalid(result.sourceRow, result.fault)
        /\ result.line = NoLine)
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
        /\ result.line.sourceRowId = result.sourceRow.rowId
        /\ result.line.lineItemType = result.sourceRow.lineItemType
        /\ result.line.resource = result.sourceRow.resource
        /\ result.line.interval = result.sourceRow.interval
        /\ result.line.amount = result.sourceRow.amount
        /\ result.line.lineItemType \in TypeValues
        /\ result.line.interval \in (Intervals \cup {SameSourceFee.interval})
        /\ result.line.amount \in (Amounts \cup {SameSourceFeeAmount, SameSourceCorrectedFee.amount})
        /\ result.sourceRow \in ValidRows)
  ELSE TRUE

RefinementOK ==
  IF lastInput = NoRow
  THEN (/\ result = NoResult
        /\ committed = <<>>
        /\ acceptedRow = NoRow)
  ELSE /\ lastInput \in InputRows
       /\ result = Adapter(lastInput)

ResourceBoundsOK ==
  /\ Len(committed) <= 2
  /\ result \in Results

WitnessOK ==
  /\ (IF result.kind = "Line" /\ singlePhase # "Recovered" /\ result.line.resource \in ResourceValues
      THEN (HappyFirstExact \/ HappyExact)
      ELSE TRUE)
  /\ (IF result.kind = "RowError"
      THEN FailureExact
      ELSE TRUE)
  /\ (IF result.kind = "Line" /\ singlePhase # "Recovered" /\ result.line.resource = Absent
      THEN EdgeExact \/ EdgeRepeatExact
      ELSE TRUE)

Safety ==
  /\ TypeOK
  /\ BatchStateOK
  /\ HistoryOK
  /\ AcceptedHistoryOK
  /\ RepeatedSuccessHistoryOK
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
  /\ BatchRejectionAt(CostFirstRejection)

BatchRejectedReplayExact ==
  /\ batchPhase = "RejectedAgain"
  /\ (\E fixture \in RejectionsAfter(initialBatch.rows) : BatchRejectionAt(fixture))
  /\ replayedRejection = BatchCall(batchInput, batchResult)

BatchRejectedReplayWitness(fixture) ==
  /\ batchPhase = "RejectedAgain"
  /\ BatchRejectionAt(fixture)
  /\ replayedRejection = BatchCall(batchInput, batchResult)

BatchRecoveryAfter(fixture) ==
  /\ batchPhase = "Recovered"
  /\ batchInput = BatchRecoveryInput(initialBatch.rows, fixture.rows)
  /\ (batchInput = initialBatch.rows => batchResult = initialBatch.outcome)
  /\ BatchAcceptedExact
  /\ replayedRejection.rows = fixture.rows
  /\ BatchRejectionMatches(fixture, replayedRejection.outcome)

BatchRecoveryExact == BatchRecoveryAfter(CurrencyFirstRejection)

CalendarRejectionWitness(fixture) ==
  /\ batchPhase = "Rejected"
  /\ initialBatch.rows = BatchCalendarInput
  /\ BatchRejectionAt(fixture)

CalendarRecoveryWitness(fixture) ==
  /\ initialBatch.rows = BatchCalendarInput
  /\ BatchRecoveryAfter(fixture)

SingleSameSourceFeeRecovery ==
  /\ SingleRecoveryExact
  /\ acceptedCalls = 2
  /\ acceptedRow = SameSourceFee
  /\ rejectedRow = SameSourceMissingAmount
  /\ lastInput = SameSourceCorrectedFee
  /\ lastInput # acceptedRow
  /\ lastInput # rejectedRow
  /\ result.line.sourceRowId = acceptedRow.rowId
  /\ result.line.lineItemType = Txt("Fee")
  /\ result.line.interval.start = result.line.interval.finish
  /\ replayOutcome.sourceRow.rowId = result.line.sourceRowId
  /\ replayOutcome.fault = RequiredFault("amount", "Missing")
  /\ recoveryObservations =
       <<[chargeCategory |-> "Fee", identity |-> ExpectedResourceObservation(Txt("res-beta")),
          amount |-> Amt(0, 2)]>>

SingleResourceIdentityRejection ==
  /\ singlePhase = "Rejected"
  /\ acceptedRow = ResourceIdentityRecoveryAccepted
  /\ rejectedRow = ResourceIdentityRecoveryRejected
  /\ lastInput = rejectedRow
  /\ result = RowError(rejectedRow)
  /\ result.fault = RequiredFault("amount", "Missing")
  /\ result.line = NoLine
  /\ rejectedRow.rowId = acceptedRow.rowId
  /\ rejectedRow.lineItemType = acceptedRow.lineItemType
  /\ rejectedRow.interval = acceptedRow.interval
  /\ rejectedRow.resource = Absent
  /\ rejectedRow.amount = Absent
  /\ Len(committed) = 1
  /\ committed[1] = LineOutcome(acceptedRow)
  /\ committed[1].line.resource = Txt("res-beta")
  /\ committed[1].line.amount = acceptedRow.amount
  /\ consumerObservations = <<ExpectedConsumerObservation(acceptedRow)>>

SingleResourceIdentityRecovery ==
  /\ SingleRecoveryExact
  /\ acceptedRow = ResourceIdentityRecoveryAccepted
  /\ rejectedRow = ResourceIdentityRecoveryRejected
  /\ lastInput = ResourceIdentityRecoveryRecovered
  /\ acceptedRow.resource = Txt("res-beta")
  /\ result.sourceRow.rowId = acceptedRow.rowId
  /\ result.line.sourceRowId = acceptedRow.rowId
  /\ result.line.lineItemType = acceptedRow.lineItemType
  /\ result.sourceRow.lineItemType = acceptedRow.lineItemType
  /\ result.sourceRow.interval = acceptedRow.interval
  /\ result.sourceRow.amount = acceptedRow.amount
  /\ result.sourceRow.amount = Amt(0, 2)
  /\ result.line.amount = acceptedRow.amount
  /\ result.line.amount = Amt(0, 2)
  /\ result.sourceRow.resource = Absent
  /\ result.line.resource = Absent
  /\ recoveryObservations =
       <<[chargeCategory |-> "Fee",
          identity |-> ExpectedResourceObservation(Absent),
          amount |-> acceptedRow.amount]>>

BatchSameSourceFeeRecovery ==
  IF initialBatch.rows = BatchSameSourceInput /\ BatchRecoveryAfter(BatchSameSourceRejection)
  THEN LET fee == batchResult.lines[2]
           rejected == replayedRejection.outcome
       IN /\ batchInput = BatchSameSourceCorrectedInput
          /\ batchInput[2] # initialBatch.rows[2]
          /\ batchInput[2] # replayedRejection.rows[2]
          /\ fee.sourceRowId = initialBatch.rows[2].rowId
          /\ fee.lineItemType = "Fee"
          /\ fee.usageStart = fee.usageEnd
          /\ fee.usageAmount = Amt(1, 0)
          /\ fee.amount = Amt(0, 2)
          /\ fee.currency = "USD"
          /\ fee.resource = Txt("res-beta")
          /\ batchResult.observations[2].chargeCategory = "Fee"
          /\ rejected.sourceRowId = fee.sourceRowId
          /\ rejected.fault = RequiredFault("amount", "Missing")
  ELSE FALSE

NotReachedCalendarUsageStartRejection == ~CalendarRejectionWitness(CalendarUsageStartRejection)
NotReachedCalendarUsageEndRejection == ~CalendarRejectionWitness(CalendarUsageEndRejection)
NotReachedCalendarBillingDayRejection == ~CalendarRejectionWitness(CalendarBillingDayRejection)
NotReachedCalendarBillingHourRejection == ~CalendarRejectionWitness(CalendarBillingHourRejection)
NotReachedCalendarUsageStartRecovery == ~CalendarRecoveryWitness(CalendarUsageStartRejection)
NotReachedCalendarUsageEndRecovery == ~CalendarRecoveryWitness(CalendarUsageEndRejection)
NotReachedCalendarBillingDayRecovery == ~CalendarRecoveryWitness(CalendarBillingDayRejection)
NotReachedCalendarBillingHourRecovery == ~CalendarRecoveryWitness(CalendarBillingHourRejection)
NotReachedSingleSameSourceFeeRecovery == ~SingleSameSourceFeeRecovery
NotReachedSingleResourceIdentityRejection == ~SingleResourceIdentityRejection
NotReachedSingleResourceIdentityRecovery == ~SingleResourceIdentityRecovery
NotReachedBatchSameSourceFeeRecovery == ~BatchSameSourceFeeRecovery

BatchDynamoCapacityWitness ==
  /\ batchPhase = "Rejected"
  /\ BatchRejectionAt(DynamoUuidRejection)
BatchDynamoLegacyCapacityWitness ==
  /\ batchPhase = "Rejected"
  /\ BatchRejectionAt(DynamoLegacyCapacityRejection)

BatchExchangeWitness ==
  /\ batchInput = BatchExchangeInput
  /\ BatchExchangeExact

DynamoTableRejectionWitness ==
  /\ batchPhase = "Rejected"
  /\ BatchRejectionAt(DynamoTableRejection)

BatchUsageRecoveryWitness(fixture) ==
  /\ initialBatch.rows = BatchUsageReplayInput
  /\ BatchRecoveryAfter(fixture)

NotReachedHappy == ~HappyExact
NotReachedFailure == ~FailureExact
NotReachedFailureAfterRepeat == ~FailureAfterRepeatExact
NotReachedEdge == ~EdgeExact
NotReachedSingleRejection == ~SingleRejectionExact
NotReachedSingleUsageEndRejection ==
  ~(SingleRejectionExact /\ rejectedRow \in InvalidBadInterval /\ result.fault = ValueFault("usageEnd"))
NotReachedRdsSnapshotRecovery ==
  ~(initialBatch.rows = BatchRdsSnapshotInitial /\ batchInput = BatchRdsSnapshotInput
    /\ BatchRecoveryAfter(BatchRdsSnapshotRejection))
NotReachedSingleReplay == ~SingleReplayExact
NotReachedSingleRecovery == ~SingleRecoveryExact
NotReachedBatchRejection == ~BatchRejectionExact

BatchInvalidDecimalUsageRejectionWitness ==
  /\ batchPhase = "Rejected"
  /\ BatchRejectionAt(InvalidDecimalUsageRejection)

BatchInvalidDecimalUsageReplayWitness ==
  /\ batchPhase = "RejectedAgain"
  /\ BatchRejectedReplayWitness(InvalidDecimalUsageRejection)

BatchOverflowUsageRejectionWitness ==
  /\ batchPhase = "Rejected"
  /\ BatchRejectionAt(OverflowUsageRejection)

BatchOverflowUsageReplayWitness ==
  /\ batchPhase = "RejectedAgain"
  /\ BatchRejectedReplayWitness(OverflowUsageRejection)

BatchTooPreciseUsageReplayWitness ==
  /\ batchPhase = "RejectedAgain"
  /\ BatchRejectedReplayWitness(TooPreciseUsageRejection)

BatchTooPreciseUsageRejectionWitness ==
  /\ batchPhase = "Rejected"
  /\ BatchRejectionAt(TooPreciseUsageRejection)

BatchInvalidDecimalCostRejectionWitness ==
  /\ batchPhase = "Rejected"
  /\ BatchRejectionAt(InvalidDecimalCostRejection)

BatchTooPreciseCostRejectionWitness ==
  /\ batchPhase = "Rejected"
  /\ BatchRejectionAt(TooPreciseCostRejection)

BatchOverflowCostRejectionWitness ==
  /\ batchPhase = "Rejected"
  /\ BatchRejectionAt(OverflowCostRejection)

BatchInvalidDecimalCostReplayWitness ==
  /\ batchPhase = "RejectedAgain"
  /\ BatchRejectedReplayWitness(InvalidDecimalCostRejection)

BatchTooPreciseCostReplayWitness ==
  /\ batchPhase = "RejectedAgain"
  /\ BatchRejectedReplayWitness(TooPreciseCostRejection)

BatchOverflowCostReplayWitness ==
  /\ batchPhase = "RejectedAgain"
  /\ BatchRejectedReplayWitness(OverflowCostRejection)

NotReachedInvalidDecimalCostRejection ==
  ~BatchInvalidDecimalCostRejectionWitness

NotReachedTooPreciseCostRejection ==
  ~BatchTooPreciseCostRejectionWitness

NotReachedOverflowCostRejection ==
  ~BatchOverflowCostRejectionWitness

NotReachedInvalidDecimalCostReplay ==
  ~BatchInvalidDecimalCostReplayWitness

NotReachedTooPreciseCostReplay ==
  ~BatchTooPreciseCostReplayWitness

NotReachedOverflowCostReplay ==
  ~BatchOverflowCostReplayWitness

NotReachedInvalidDecimalUsageRejection ==
  ~BatchInvalidDecimalUsageRejectionWitness

NotReachedInvalidDecimalUsageReplay ==
  ~BatchInvalidDecimalUsageReplayWitness

NotReachedOverflowUsageRejection ==
  ~BatchOverflowUsageRejectionWitness

NotReachedOverflowUsageReplay ==
  ~BatchOverflowUsageReplayWitness

NotReachedTooPreciseUsageReplay ==
  ~BatchTooPreciseUsageReplayWitness

BatchInvalidDecimalUsageRecoveryWitness ==
  BatchUsageRecoveryWitness(InvalidDecimalUsageRejection)

BatchTooPreciseUsageRecoveryWitness ==
  BatchUsageRecoveryWitness(TooPreciseUsageRejection)

BatchOverflowUsageRecoveryWitness ==
  BatchUsageRecoveryWitness(OverflowUsageRejection)

BatchInvalidDecimalCostRecoveryWitness ==
  BatchUsageRecoveryWitness(InvalidDecimalCostRejection)

BatchTooPreciseCostRecoveryWitness ==
  BatchUsageRecoveryWitness(TooPreciseCostRejection)

BatchOverflowCostRecoveryWitness ==
  BatchUsageRecoveryWitness(OverflowCostRejection)

NotReachedInvalidDecimalCostRecovery ==
  ~BatchInvalidDecimalCostRecoveryWitness

NotReachedTooPreciseCostRecovery ==
  ~BatchTooPreciseCostRecoveryWitness

NotReachedOverflowCostRecovery ==
  ~BatchOverflowCostRecoveryWitness

NotReachedInvalidDecimalUsageRecovery ==
  ~BatchInvalidDecimalUsageRecoveryWitness

NotReachedTooPreciseUsageRecovery ==
  ~BatchTooPreciseUsageRecoveryWitness

NotReachedOverflowUsageRecovery ==
  ~BatchOverflowUsageRecoveryWitness

NotReachedTooPreciseUsageRejection ==
  ~BatchTooPreciseUsageRejectionWitness
NotReachedBatchRecovery == ~BatchRecoveryExact
NotReachedBatchExchange == ~BatchExchangeWitness
NotReachedBatchExchangeAlias == ~BatchExchangeAliasExact
NotReachedDynamoTableRejection == ~DynamoTableRejectionWitness
NotReachedDynamoCapacity == ~BatchDynamoCapacityWitness
NotReachedDynamoLegacyCapacity == ~BatchDynamoLegacyCapacityWitness
NotReachedDynamoLegacyAlias ==
  ~(batchPhase = "Rejected" /\ BatchRejectionAt(DynamoLegacyAliasRejection))
NotReachedDynamoShortLegacy ==
  ~(batchPhase = "Rejected" /\ BatchRejectionAt(DynamoShortLegacyRejection))
NotReachedBatchRejectedReplay == ~BatchRejectedReplayExact
NotReachedDynamoUuidRejectedReplay ==
  ~BatchRejectedReplayWitness(DynamoUuidRejection)
NotReachedDynamoLegacyRejectedReplay ==
  ~BatchRejectedReplayWitness(DynamoLegacyCapacityRejection)
NotReachedDynamoShortLegacyRejectedReplay ==
  ~BatchRejectedReplayWitness(DynamoShortLegacyRejection)
NotReachedBlankTypeRejectedReplay ==
  ~BatchRejectedReplayWitness(BlankTypeRejection)
NotReachedControlTypeRejectedReplay ==
  ~BatchRejectedReplayWitness(ControlTypeRejection)
NotReachedBlankTypeRejection == ~BatchUsageRecoveryWitness(BlankTypeRejection)
NotReachedControlTypeRejection == ~BatchUsageRecoveryWitness(ControlTypeRejection)
NotReachedDynamoUuidRecovery == ~BatchUsageRecoveryWitness(DynamoUuidRejection)
NotReachedDynamoLegacyRecovery == ~BatchUsageRecoveryWitness(DynamoLegacyCapacityRejection)
NotReachedDynamoShortLegacyRecovery == ~BatchUsageRecoveryWitness(DynamoShortLegacyRejection)

====
