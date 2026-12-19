---------------- MODULE AssessmentAib01 ----
EXTENDS Integers, Sequences

CONSTANT Mode

VARIABLES phase, requiredShape, inputFields, amountShape, amountUnits, periodShape, currencyShape, resourceShape,
          identityTag, attempt, publishedGen, lineRequired, linePeriod, lineAmount, lineCurrency,
          lineResource, lineIdentity, lineRows, published, outcome, hadPriorSuccess, hadRepeat, firstLine,
          batchResult, previousBatchResult, batchProbeStage, batchProbeResults, batchProbePrefixes

inputVars ==
    <<requiredShape, inputFields, amountShape, amountUnits, periodShape, currencyShape, resourceShape, identityTag>>

workflowVars ==
    <<phase, requiredShape, inputFields, amountShape, periodShape, currencyShape, resourceShape,
      amountUnits, identityTag, attempt, publishedGen, lineRequired, linePeriod, lineAmount, lineCurrency,
      lineResource, lineIdentity, lineRows, published, outcome, hadPriorSuccess, hadRepeat, firstLine,
      batchResult, previousBatchResult>>

vars == <<workflowVars, batchProbeStage, batchProbeResults, batchProbePrefixes>>

Modes == {"all", "happy", "edge", "failure", "batch"}
ASSUME Mode \in Modes

RequiredFields == {"payer_account", "usage_account", "region", "service", "usage"}
IdentityShapes == {"valid", "empty", "oversized", "blank", "control"}
FieldValues(field) ==
    CASE field = "payer_account" -> {"payer-A", "payer-B"}
      [] field = "usage_account" -> {"usage-A", "usage-B"}
      [] field = "region" -> {"us-east-1", "eu-west-1", ""}
      [] field = "service" -> {"AmazonEC2", "AmazonS3"}
      [] field = "usage" -> {"BoxUsage:m5.large", "TimedStorage-ByteHrs"}
FieldValueAtoms == {"", "payer-A", "payer-B", "usage-A", "usage-B", "us-east-1", "eu-west-1",
                    "AmazonEC2", "AmazonS3", "BoxUsage:m5.large", "TimedStorage-ByteHrs"}
AmountShapes == {"valid", "missing", "empty", "oversized", "malformed", "overprecise"}
AmountUnits == -2..2
NoAmount == -3
AmountSlots == {NoAmount} \cup AmountUnits
PeriodValidValues == {"2026-01", "2026-12", "0001-01"}
PeriodShapes == PeriodValidValues \cup {"empty", "malformed", "0000-01", "2026-00", "2026-13"}
CurrencyValidValues == {"USD", "EUR"}
CurrencyShapes == CurrencyValidValues \cup {"usd", "US", "empty"}
ResourceShapes == IdentityShapes \cup {"absent"}
IdentityTags == {"alpha", "beta"}
Attempts == 0..3
AcceptedPhases == {"happy", "edge", "repeat", "recovered"}
SettledPhases == AcceptedPhases \cup {"rejected", "failure"}
Phases == {"input"} \cup SettledPhases
MissingAmountError == "MissingField(Amount)"
OtherCurParseError == "OtherCurParseError"
ParseErrors == {MissingAmountError, OtherCurParseError}
Outcomes == {"pending", "accepted"} \cup ParseErrors

ModeResources ==
    IF Mode = "happy" THEN {"valid", "empty", "oversized"}
    ELSE IF Mode = "edge" THEN {"absent", "empty", "oversized"}
    ELSE IF Mode = "batch" THEN {"valid"}
    ELSE ResourceShapes

RequiredValid ==
    \A f \in RequiredFields :
        requiredShape[f] = "valid" \/ (f = "region" /\ requiredShape[f] = "empty")
AmountValid == amountShape = "valid"
PeriodValid == periodShape \in PeriodValidValues
CurrencyValid == currencyShape \in CurrencyValidValues
ResourceValid == resourceShape \in {"absent", "valid"}

InputValid == RequiredValid /\ AmountValid /\ PeriodValid /\ CurrencyValid /\ ResourceValid

AmountDefectOnly ==
    /\ RequiredValid
    /\ amountShape = "missing"
    /\ PeriodValid
    /\ CurrencyValid
    /\ ResourceValid

InputFieldsValid ==
    \A f \in RequiredFields : inputFields[f] \in FieldValues(f)

EmptyLineRequired == [f \in RequiredFields |-> "none"]

ModelOnlyPublicationIsCurrent == publishedGen = attempt
presented == published /\ ModelOnlyPublicationIsCurrent

AmountUnitsFor(shape) == IF shape = "valid" THEN AmountUnits ELSE {NoAmount}
Line(required, period, amount, currency, resource, identity) ==
    [required |-> required, period |-> period, amount |-> amount,
     currency |-> currency, resource |-> resource, identity |-> identity]
NoLine == Line(EmptyLineRequired, "none", NoAmount, "none", "none", "none")
InputLine == Line(inputFields, periodShape, amountUnits, currencyShape, resourceShape, identityTag)
PublishedLine == Line(lineRequired, linePeriod, lineAmount, lineCurrency, lineResource, lineIdentity)

MoneyValue(units, code) == [scaled_units |-> units, currency |-> code]

CurLineView(line) ==
    [required |-> line.required, period |-> line.period,
     amount |-> MoneyValue(line.amount, line.currency),
     resource_id |-> IF line.resource = "absent" THEN <<>> ELSE <<line.identity>>]

NoResult == [tag |-> "pending", value |-> <<>>, error |-> "none"]
OkResult(line) == [tag |-> "Ok", value |-> <<line>>, error |-> "none"]
ErrResult(error) == [tag |-> "Err", value |-> <<>>, error |-> error]

ParseCurLineResult ==
    IF presented THEN OkResult(CurLineView(PublishedLine))
    ELSE IF outcome \in ParseErrors THEN ErrResult(outcome)
    ELSE NoResult

RejectedParseError == IF AmountDefectOnly THEN MissingAmountError ELSE OtherCurParseError

ModelBatchRowLimit == 3
ModelMoneyMin == -4
ModelMoneyMax == 3
CompanionUnits == -1
BatchProbeCases == {"oversized", "empty", "dimension", "currency", "upperOverflow", "lowerOverflow",
                    "upperAccumulated", "lowerAccumulated", "recovery"}
BatchProbeSides == {"upper", "lower"}
BatchProbeStages == {"oversized-ready", "empty-ready", "dimension-ready", "currency-ready",
                     "upper-prefix-ready", "upper-suffix-ready", "lower-prefix-ready",
                     "lower-suffix-ready", "recovery-ready", "done"}
BatchTooLargeError == "BatchTooLarge"
CurrencyMismatchError == "InvalidAmount(CurrencyMismatch)"
OverflowError == "InvalidAmount(Overflow)"
OkNone == [tag |-> "Ok", value |-> <<>>, error |-> "none"]

DimensionErrors ==
    <<"DimensionMismatch(Period)", "DimensionMismatch(PayerAccount)", "DimensionMismatch(UsageAccount)",
      "DimensionMismatch(Region)", "DimensionMismatch(Service)", "DimensionMismatch(Usage)",
      "DimensionMismatch(ResourceId)">>
DimensionValues(line) ==
    <<line.period, line.required.payer_account, line.required.usage_account, line.required.region,
      line.required.service, line.required.usage, line.resource_id>>

FirstDimensionMismatch(first, line) ==
    LET a == DimensionValues(first)
        b == DimensionValues(line)
        changed == {i \in 1..Len(DimensionErrors) : a[i] # b[i]}
    IN IF changed = {} THEN "none"
       ELSE DimensionErrors[CHOOSE i \in changed : \A j \in changed : i <= j]

AddMoney(total, amount) ==
    LET units == total.scaled_units + amount.scaled_units IN
    IF total.currency # amount.currency THEN ErrResult(CurrencyMismatchError)
    ELSE IF units \notin ModelMoneyMin..ModelMoneyMax THEN ErrResult(OverflowError)
    ELSE OkResult(MoneyValue(units, total.currency))

RECURSIVE SumRemaining(_, _, _)
SumRemaining(first, total, rows) ==
    IF Len(rows) = 0 THEN OkResult(total)
    ELSE LET parsed == Head(rows) IN
         IF parsed.tag = "Err" THEN parsed
         ELSE LET line == parsed.value[1]
                  mismatch == FirstDimensionMismatch(first, line)
              IN IF mismatch # "none" THEN ErrResult(mismatch)
                 ELSE LET added == AddMoney(total, line.amount) IN
                      IF added.tag = "Err" THEN added
                      ELSE SumRemaining(first, added.value[1], Tail(rows))

SumCurAmounts(rows) ==
    IF Len(rows) > ModelBatchRowLimit THEN ErrResult(BatchTooLargeError)
    ELSE IF Len(rows) = 0 THEN OkNone
    ELSE LET parsed == Head(rows) IN
         IF parsed.tag = "Err" THEN parsed
         ELSE LET first == parsed.value[1] IN SumRemaining(first, first.amount, Tail(rows))

Companion(line) == OkResult(CurLineView([line EXCEPT !.amount = CompanionUnits]))
BatchRows(parsed) ==
    IF InputValid /\ resourceShape = "valid" THEN <<Companion(InputLine), parsed>>
    ELSE IF hadRepeat /\ AmountDefectOnly
         THEN <<Companion(firstLine), OkResult(CurLineView(firstLine)), parsed>>
         ELSE <<parsed>>

BatchErrors == ParseErrors \cup {BatchTooLargeError, CurrencyMismatchError, OverflowError}
    \cup {DimensionErrors[i] : i \in 1..Len(DimensionErrors)}
BatchResults == {NoResult, OkNone} \cup {ErrResult(error) : error \in BatchErrors}
    \cup {OkResult(MoneyValue(units, code)) : units \in ModelMoneyMin..ModelMoneyMax, code \in CurrencyValidValues}

RejectionIdentityFields ==
    [payer_account |-> "payer-A", usage_account |-> "usage-A", region |-> "us-east-1",
     service |-> "AmazonEC2", usage |-> "BoxUsage:m5.large"]
FieldCombinations ==
    [payer_account : FieldValues("payer_account"), usage_account : FieldValues("usage_account"),
     region : FieldValues("region"),
     service : FieldValues("service"), usage : FieldValues("usage")]
BatchProbeNoResults == [case \in BatchProbeCases |-> NoResult]
BatchProbeNoPrefixes == [side \in BatchProbeSides |-> NoResult]
BatchProbeExpectedResults ==
    [oversized |-> ErrResult(BatchTooLargeError),
     empty |-> OkNone,
     dimension |-> ErrResult("DimensionMismatch(Region)"),
     currency |-> ErrResult(CurrencyMismatchError),
     upperOverflow |-> ErrResult(OverflowError),
     lowerOverflow |-> ErrResult(OverflowError),
     upperAccumulated |-> ErrResult(OverflowError),
     lowerAccumulated |-> ErrResult(OverflowError),
     recovery |-> OkResult(MoneyValue(ModelMoneyMin, "USD"))]
BatchProbeExpectedPrefixes ==
    [upper |-> OkResult(MoneyValue(ModelMoneyMax, "USD")),
     lower |-> OkResult(MoneyValue(ModelMoneyMin, "USD"))]
BatchProbeCompletedAt(stage) ==
    CASE stage = "oversized-ready" -> {}
      [] stage = "empty-ready" -> {"oversized"}
      [] stage = "dimension-ready" -> {"oversized", "empty"}
      [] stage = "currency-ready" -> {"oversized", "empty", "dimension"}
      [] stage \in {"upper-prefix-ready", "upper-suffix-ready"} ->
            {"oversized", "empty", "dimension", "currency"}
      [] stage \in {"lower-prefix-ready", "lower-suffix-ready"} ->
            {"oversized", "empty", "dimension", "currency", "upperOverflow", "upperAccumulated"}
      [] stage = "recovery-ready" -> BatchProbeCases \ {"recovery"}
      [] OTHER -> BatchProbeCases
BatchProbePrefixesCompletedAt(stage) ==
    CASE stage \in {"upper-suffix-ready", "lower-prefix-ready"} -> {"upper"}
      [] stage \in {"lower-suffix-ready", "recovery-ready", "done"} -> {"upper", "lower"}
      [] OTHER -> {}
BatchProbeConsistent ==
    /\ batchProbeStage \in BatchProbeStages
    /\ batchProbeResults \in [BatchProbeCases -> BatchResults]
    /\ batchProbePrefixes \in [BatchProbeSides -> BatchResults]
    /\ \A case \in BatchProbeCases :
          IF case \in BatchProbeCompletedAt(batchProbeStage)
          THEN batchProbeResults[case] = BatchProbeExpectedResults[case]
          ELSE batchProbeResults[case] = NoResult
    /\ \A side \in BatchProbeSides :
          IF side \in BatchProbePrefixesCompletedAt(batchProbeStage)
          THEN batchProbePrefixes[side] = BatchProbeExpectedPrefixes[side]
          ELSE batchProbePrefixes[side] = NoResult
BatchProbeWitness ==
    /\ batchProbeStage = "done"
    /\ batchProbeResults = BatchProbeExpectedResults
    /\ batchProbePrefixes = BatchProbeExpectedPrefixes
NotReachedBatchProbe == ~BatchProbeWitness

LineCleared ==
    /\ lineRequired = EmptyLineRequired
    /\ linePeriod = "none"
    /\ lineAmount = NoAmount
    /\ lineCurrency = "none"
    /\ lineResource = "none"
    /\ lineIdentity = "none"
    /\ lineRows = 0
    /\ published = FALSE

AllPresent == [f \in RequiredFields |-> "valid"]
RequiredCases ==
    {AllPresent} \cup
    {[AllPresent EXCEPT ![field] = defect] : field \in RequiredFields, defect \in IdentityShapes \ {"valid"}}

Init ==
    /\ phase = "input"
    /\ requiredShape \in (IF Mode = "all" THEN RequiredCases ELSE {AllPresent})
    /\ amountShape \in (IF Mode = "all" THEN AmountShapes ELSE {"valid"})
    /\ amountUnits \in (IF Mode = "batch" THEN {0} ELSE AmountUnitsFor(amountShape))
    /\ periodShape \in (IF Mode = "all" THEN PeriodShapes ELSE IF Mode = "batch" THEN {"2026-01"} ELSE PeriodValidValues)
    /\ currencyShape \in (IF Mode = "all" THEN CurrencyShapes ELSE IF Mode = "batch" THEN {"USD"} ELSE CurrencyValidValues)
    /\ resourceShape \in ModeResources
    /\ IF InputValid
      THEN /\ inputFields \in (IF Mode = "batch" THEN {RejectionIdentityFields} ELSE FieldCombinations)
           /\ requiredShape["region"] = "empty" => inputFields.region = ""
           /\ identityTag \in (IF Mode = "batch" THEN {"alpha"} ELSE IdentityTags)
       ELSE /\ inputFields = RejectionIdentityFields
            /\ identityTag = "alpha"
    /\ attempt = 0
    /\ publishedGen = -1
    /\ lineRequired = EmptyLineRequired
    /\ linePeriod = "none"
    /\ lineAmount = NoAmount
    /\ lineCurrency = "none"
    /\ lineResource = "none"
    /\ lineIdentity = "none"
    /\ lineRows = 0
    /\ published = FALSE
    /\ outcome = "pending"
    /\ hadPriorSuccess = FALSE
    /\ hadRepeat = FALSE
    /\ firstLine = NoLine
    /\ batchResult = NoResult
    /\ previousBatchResult = NoResult
    /\ batchProbeStage = "oversized-ready"
    /\ batchProbeResults = BatchProbeNoResults
    /\ batchProbePrefixes = BatchProbeNoPrefixes

Accept(ph) ==
    /\ phase' = ph
    /\ lineRequired' = inputFields
    /\ linePeriod' = periodShape
    /\ lineAmount' = amountUnits
    /\ lineCurrency' = currencyShape
    /\ lineResource' = resourceShape
    /\ lineIdentity' = identityTag
    /\ lineRows' = 1
    /\ published' = TRUE
    /\ publishedGen' = attempt
    /\ hadPriorSuccess' = TRUE
    /\ hadRepeat' = (hadRepeat \/ ph = "repeat")
    /\ firstLine' = IF hadPriorSuccess THEN firstLine ELSE InputLine
    /\ UNCHANGED <<inputVars, attempt, previousBatchResult, batchProbeStage, batchProbeResults, batchProbePrefixes>>
    /\ outcome' = "accepted"
    /\ batchResult' = SumCurAmounts(BatchRows(ParseCurLineResult'))

Reject(ph, error) ==
    /\ phase' = ph
    /\ lineRequired' = EmptyLineRequired
    /\ linePeriod' = "none"
    /\ lineAmount' = NoAmount
    /\ lineCurrency' = "none"
    /\ lineResource' = "none"
    /\ lineIdentity' = "none"
    /\ lineRows' = 0
    /\ published' = FALSE
    /\ publishedGen' = attempt
    /\ outcome' = error
    /\ UNCHANGED <<inputVars, attempt, hadPriorSuccess, hadRepeat, firstLine, previousBatchResult,
                   batchProbeStage, batchProbeResults, batchProbePrefixes>>
    /\ batchResult' = SumCurAmounts(BatchRows(ParseCurLineResult'))

AcceptWithResource ==
    /\ phase = "input"
    /\ ~hadPriorSuccess
    /\ InputValid
    /\ resourceShape = "valid"
    /\ Accept("happy")

AcceptAbsentResource ==
    /\ phase = "input"
    /\ ~hadPriorSuccess
    /\ InputValid
    /\ resourceShape = "absent"
    /\ Accept("edge")

RepeatAccepted ==
    /\ phase = "input"
    /\ attempt = 1
    /\ hadPriorSuccess
    /\ ~hadRepeat
    /\ InputValid
    /\ resourceShape = firstLine.resource
    /\ Accept("repeat")

AcceptRecovery ==
    /\ phase = "input"
    /\ attempt = 3
    /\ hadRepeat
    /\ InputValid
    /\ Accept("recovered")

RejectInvalid ==
    /\ phase = "input"
    /\ ~InputValid
    /\ ~(hadRepeat /\ amountShape = "missing")
    /\ Reject("rejected", RejectedParseError)

RejectMissingAmountAfterSuccess ==
    /\ phase = "input"
    /\ attempt = 2
    /\ hadPriorSuccess
    /\ hadRepeat
    /\ AmountDefectOnly
    /\ Reject("failure", MissingAmountError)

Arrive(shape, units) ==
    /\ attempt' = attempt + 1
    /\ amountShape' = shape
    /\ amountUnits' = units
    /\ phase' = "input"
    /\ outcome' = "pending"
    /\ previousBatchResult' = batchResult
    /\ batchResult' = NoResult
    /\ UNCHANGED <<requiredShape, inputFields, periodShape, currencyShape, resourceShape, identityTag,
                   lineRequired, linePeriod, lineAmount, lineCurrency, lineResource, lineIdentity,
                   lineRows, published, publishedGen, hadPriorSuccess, hadRepeat, firstLine,
                   batchProbeStage, batchProbeResults, batchProbePrefixes>>

ArriveAccepted == phase \in {"happy", "edge"} /\ Arrive(amountShape, amountUnits)
ArriveAmountDefect == phase = "repeat" /\ Arrive("missing", NoAmount)
ArriveRecovery == phase = "failure" /\ Arrive("valid", firstLine.amount)

ProbeLine(amount, currency, region) ==
    OkResult(CurLineView(Line([RejectionIdentityFields EXCEPT !.region = region],
                              "2026-01", amount, currency, "valid", "alpha")))

ProbeOversizedBatch ==
    /\ Mode = "batch"
    /\ batchProbeStage = "oversized-ready"
    /\ batchProbeStage' = "empty-ready"
    /\ batchProbeResults' = [batchProbeResults EXCEPT !["oversized"] =
          SumCurAmounts(<<ErrResult(MissingAmountError), ProbeLine(1, "USD", "us-east-1"),
                         ProbeLine(1, "USD", "us-east-1"), ProbeLine(1, "USD", "us-east-1")>>)]
    /\ UNCHANGED <<workflowVars, batchProbePrefixes>>

ProbeEmptyBatch ==
    /\ Mode = "batch"
    /\ batchProbeStage = "empty-ready"
    /\ batchProbeStage' = "dimension-ready"
    /\ batchProbeResults' = [batchProbeResults EXCEPT !["empty"] = SumCurAmounts(<<>>)]
    /\ UNCHANGED <<workflowVars, batchProbePrefixes>>

ProbeDimensionMismatch ==
    /\ Mode = "batch"
    /\ batchProbeStage = "dimension-ready"
    /\ batchProbeStage' = "currency-ready"
    /\ batchProbeResults' = [batchProbeResults EXCEPT !["dimension"] =
          SumCurAmounts(<<ProbeLine(1, "USD", "us-east-1"), ProbeLine(1, "EUR", "eu-west-1")>>)]
    /\ UNCHANGED <<workflowVars, batchProbePrefixes>>

ProbeCurrencyMismatch ==
    /\ Mode = "batch"
    /\ batchProbeStage = "currency-ready"
    /\ batchProbeStage' = "upper-prefix-ready"
    /\ batchProbeResults' = [batchProbeResults EXCEPT !["currency"] =
          SumCurAmounts(<<ProbeLine(1, "USD", "us-east-1"), ProbeLine(1, "EUR", "us-east-1")>>)]
    /\ UNCHANGED <<workflowVars, batchProbePrefixes>>

UpperBoundaryBatch == <<ProbeLine(ModelMoneyMax - 1, "USD", "us-east-1"),
                        ProbeLine(1, "USD", "us-east-1")>>

ProbeUpperOverflowPrefix ==
    /\ Mode = "batch"
    /\ batchProbeStage = "upper-prefix-ready"
    /\ batchProbeStage' = "upper-suffix-ready"
    /\ batchProbePrefixes' = [batchProbePrefixes EXCEPT !["upper"] =
          SumCurAmounts(UpperBoundaryBatch)]
    /\ UNCHANGED <<workflowVars, batchProbeResults>>

ProbeUpperOverflow ==
    /\ Mode = "batch"
    /\ batchProbeStage = "upper-suffix-ready"
    /\ batchProbeStage' = "lower-prefix-ready"
    /\ batchProbeResults' = [batchProbeResults EXCEPT !["upperOverflow"] =
          SumCurAmounts(<<ProbeLine(ModelMoneyMax, "USD", "us-east-1"),
                         ProbeLine(1, "USD", "us-east-1"), ErrResult(MissingAmountError)>>),
          !["upperAccumulated"] = SumCurAmounts(Append(UpperBoundaryBatch, ProbeLine(1, "USD", "us-east-1")))]
    /\ UNCHANGED <<workflowVars, batchProbePrefixes>>

LowerBoundaryBatch == <<ProbeLine(-3, "USD", "us-east-1"),
                        ProbeLine(-1, "USD", "us-east-1")>>

ProbeLowerOverflowPrefix ==
    /\ Mode = "batch"
    /\ batchProbeStage = "lower-prefix-ready"
    /\ batchProbeStage' = "lower-suffix-ready"
    /\ batchProbePrefixes' = [batchProbePrefixes EXCEPT !["lower"] =
          SumCurAmounts(LowerBoundaryBatch)]
    /\ UNCHANGED <<workflowVars, batchProbeResults>>

ProbeLowerOverflow ==
    /\ Mode = "batch"
    /\ batchProbeStage = "lower-suffix-ready"
    /\ batchProbeStage' = "recovery-ready"
    /\ batchProbeResults' = [batchProbeResults EXCEPT !["lowerOverflow"] =
          SumCurAmounts(<<ProbeLine(ModelMoneyMin, "USD", "us-east-1"),
                         ProbeLine(-1, "USD", "us-east-1"), ErrResult(MissingAmountError)>>),
          !["lowerAccumulated"] = SumCurAmounts(Append(LowerBoundaryBatch, ProbeLine(-1, "USD", "us-east-1")))]
    /\ UNCHANGED <<workflowVars, batchProbePrefixes>>

ProbeBatchRecovery ==
    /\ Mode = "batch"
    /\ batchProbeStage = "recovery-ready"
    /\ batchProbeStage' = "done"
    /\ batchProbeResults' = [batchProbeResults EXCEPT !["recovery"] =
          SumCurAmounts(LowerBoundaryBatch)]
    /\ UNCHANGED <<workflowVars, batchProbePrefixes>>

BatchProbeDone ==
    /\ Mode = "batch"
    /\ batchProbeStage = "done"
    /\ UNCHANGED vars

Settle ==
    /\ phase \in SettledPhases
    /\ UNCHANGED vars

BatchProbeNext ==
    \/ ProbeOversizedBatch
    \/ ProbeEmptyBatch
    \/ ProbeDimensionMismatch
    \/ ProbeCurrencyMismatch
    \/ ProbeUpperOverflowPrefix
    \/ ProbeUpperOverflow
    \/ ProbeLowerOverflowPrefix
    \/ ProbeLowerOverflow
    \/ ProbeBatchRecovery
    \/ BatchProbeDone

Next ==
    IF Mode = "batch"
    THEN BatchProbeNext
    ELSE \/ AcceptWithResource
         \/ AcceptAbsentResource
         \/ RepeatAccepted
         \/ AcceptRecovery
         \/ RejectInvalid
         \/ RejectMissingAmountAfterSuccess
         \/ ArriveAccepted
         \/ ArriveAmountDefect
         \/ ArriveRecovery
         \/ Settle

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ requiredShape \in [RequiredFields -> IdentityShapes]
    /\ inputFields \in FieldCombinations
    /\ InputFieldsValid
    /\ amountShape \in AmountShapes
    /\ amountUnits \in AmountSlots
    /\ periodShape \in PeriodShapes
    /\ currencyShape \in CurrencyShapes
    /\ resourceShape \in ModeResources
    /\ identityTag \in IdentityTags
    /\ attempt \in Attempts
    /\ publishedGen \in {-1} \cup Attempts
    /\ lineRequired \in [RequiredFields -> {"none"} \cup FieldValueAtoms]
    /\ linePeriod \in {"none"} \cup PeriodValidValues
    /\ lineAmount \in AmountSlots
    /\ lineCurrency \in {"none"} \cup CurrencyValidValues
    /\ lineResource \in {"none", "absent", "valid"}
    /\ lineIdentity \in {"none"} \cup IdentityTags
    /\ lineRows \in 0..1
    /\ published \in BOOLEAN
    /\ outcome \in Outcomes
    /\ hadPriorSuccess \in BOOLEAN
    /\ hadRepeat \in BOOLEAN
    /\ batchResult \in BatchResults
    /\ previousBatchResult \in BatchResults
    /\ firstLine = NoLine \/ firstLine \in
        [required : FieldCombinations,
         period : PeriodValidValues,
         amount : AmountUnits,
         currency : CurrencyValidValues,
         resource : {"absent", "valid"},
         identity : IdentityTags]

PublishedRequiresEveryRequiredField ==
    published =>
        /\ DOMAIN lineRequired = RequiredFields
        /\ \A f \in RequiredFields : lineRequired[f] # "none"
        /\ lineRows = 1
        /\ publishedGen >= 0
        /\ linePeriod # "none"
        /\ lineAmount # NoAmount
        /\ lineCurrency # "none"
        /\ lineResource # "none"
        /\ lineIdentity # "none"

PublishedLineIsWellFormed ==
published =>
        /\ (\A f \in RequiredFields : lineRequired[f] \in FieldValues(f))
        /\ linePeriod \in PeriodValidValues
        /\ lineCurrency \in CurrencyValidValues
        /\ lineResource \in {"absent", "valid"}
        /\ lineAmount \in AmountUnits
        /\ lineIdentity \in IdentityTags

PublishedFieldsPreserveInput ==
presented =>
    /\ lineRequired = inputFields
        /\ linePeriod = periodShape
        /\ lineCurrency = currencyShape
        /\ lineResource = resourceShape
        /\ lineIdentity = identityTag
        /\ lineRows = 1

ExactMinorUnitsPreserved ==
    presented => lineAmount = amountUnits

AbsentResourceIsOptional ==
    (presented /\ resourceShape = "absent") =>
        /\ lineResource = "absent"
        /\ ParseCurLineResult.value[1].resource_id = <<>>

PresentedRequiresCurrentInputValid ==
    presented => InputValid

InvalidRequiredInputCannotPublish ==
    phase = "rejected" =>
        /\ ~published
        /\ ~InputValid
        /\ lineRows = 0
        /\ outcome \in ParseErrors
        /\ LineCleared

MissingAmountClearsPriorOutput ==
    phase = "failure" =>
        /\ hadPriorSuccess
        /\ hadRepeat
        /\ amountShape = "missing"
        /\ AmountDefectOnly
        /\ ~published
        /\ lineRows = 0
        /\ LineCleared
        /\ outcome = MissingAmountError

MissingAmountNeverImplicitZero ==
    (phase \in {"rejected", "failure"} /\ AmountDefectOnly) =>
        /\ ParseCurLineResult = ErrResult(MissingAmountError)
        /\ ~published
        /\ lineRows = 0
        /\ lineAmount = NoAmount

AmountUnitsDefinedIffAmountValid ==
    (amountUnits # NoAmount) <=> (amountShape = "valid")

NoStalePresentationAfterSettle ==
    phase \in AcceptedPhases =>
        /\ presented
        /\ outcome = "accepted"

RepeatPreservesAcceptedResult ==
    phase = "repeat" =>
        /\ presented
        /\ lineRows = 1
        /\ firstLine # NoLine
        /\ lineRequired = firstLine.required
        /\ linePeriod = firstLine.period
        /\ lineAmount = firstLine.amount
        /\ lineCurrency = firstLine.currency
        /\ lineResource = firstLine.resource
        /\ lineIdentity = firstLine.identity
        /\ lineRequired = inputFields
        /\ lineAmount = amountUnits
        /\ linePeriod = periodShape
        /\ lineCurrency = currencyShape
        /\ lineResource = resourceShape
        /\ lineIdentity = identityTag
        /\ outcome = "accepted"
        /\ hadPriorSuccess
        /\ hadRepeat

SuccessHistoryConsistent ==
    /\ (hadPriorSuccess <=> firstLine # NoLine)
    /\ (hadRepeat => hadPriorSuccess)

PublicResultMatchesInput ==
    LET result == ParseCurLineResult IN
    CASE phase = "input" -> result = NoResult
      [] phase \in AcceptedPhases ->
            /\ result = OkResult(CurLineView(InputLine))
            /\ (resourceShape = "valid" => result.value[1].resource_id = <<identityTag>>)
      [] OTHER -> result = ErrResult(RejectedParseError)

ConsumerResultMatchesInput ==
    CASE phase = "input" -> batchResult = NoResult
      [] phase \in AcceptedPhases ->
            batchResult = OkResult(MoneyValue(
                IF resourceShape = "absent" THEN amountUnits ELSE CompanionUnits + amountUnits,
                currencyShape))
      [] phase = "failure" -> batchResult = ErrResult(MissingAmountError)
      [] phase = "rejected" -> batchResult = ErrResult(RejectedParseError)

OriginalBatchTotal == OkResult(MoneyValue(
    IF firstLine.resource = "absent" THEN firstLine.amount ELSE CompanionUnits + firstLine.amount,
    firstLine.currency))

ConsumerHistoryIsExact ==
    CASE phase = "repeat" -> batchResult = previousBatchResult
      [] phase = "failure" -> previousBatchResult = OriginalBatchTotal
      [] phase = "recovered" ->
            /\ previousBatchResult = ErrResult(MissingAmountError)
            /\ ParseCurLineResult = OkResult(CurLineView(firstLine))
            /\ batchResult = OriginalBatchTotal
      [] OTHER -> TRUE


BatchProbeIsSound == BatchProbeConsistent

ConsumerEdgeCases ==
    LET row == CurLineView(Line(RejectionIdentityFields, "2026-01", 1, "USD", "valid", "alpha"))
        one == OkResult(row)
        missing == ErrResult(MissingAmountError)
        max == OkResult([row EXCEPT !.amount.scaled_units = ModelMoneyMax])
        min == OkResult([row EXCEPT !.amount.scaled_units = ModelMoneyMin])
        credit == OkResult([row EXCEPT !.amount.scaled_units = -1])
        eur == OkResult([row EXCEPT !.amount.currency = "EUR"])
        differentId == OkResult([row EXCEPT !.resource_id = <<"beta">>])
        differentPeriodAndId == OkResult([row EXCEPT !.period = "2026-02", !.resource_id = <<"beta">>])
        absent == OkResult([row EXCEPT !.resource_id = <<>>])
        absentCredit == OkResult([row EXCEPT !.resource_id = <<>>, !.amount.scaled_units = -1])
        otherScope == OkResult([row EXCEPT !.required.region = "eu-west-1", !.amount.currency = "EUR",
                                          !.resource_id = <<>>])
    IN /\ SumCurAmounts(<<>>) = OkNone
       /\ SumCurAmounts(<<one, credit>>) = OkResult(MoneyValue(0, "USD"))
       /\ SumCurAmounts(<<one, one, one>>) = OkResult(MoneyValue(3, "USD"))
       /\ SumCurAmounts(<<missing, one, one, one>>) = ErrResult(BatchTooLargeError)
       /\ SumCurAmounts(<<max, one, missing>>) = ErrResult(OverflowError)
       /\ SumCurAmounts(<<min, credit, one>>) = ErrResult(OverflowError)
       /\ SumCurAmounts(<<missing, max, one>>) = missing
       /\ SumCurAmounts(<<max, eur>>) = ErrResult(CurrencyMismatchError)
       /\ SumCurAmounts(<<max, otherScope, missing>>) = ErrResult("DimensionMismatch(Region)")
       /\ SumCurAmounts(<<one, differentId>>) = ErrResult("DimensionMismatch(ResourceId)")
       /\ SumCurAmounts(<<one, differentPeriodAndId>>) = ErrResult("DimensionMismatch(Period)")
       /\ SumCurAmounts(<<one, absent>>) = ErrResult("DimensionMismatch(ResourceId)")
       /\ SumCurAmounts(<<absent, absent>>) = OkResult(MoneyValue(2, "USD"))
       /\ SumCurAmounts(<<absent, absentCredit>>) = OkResult(MoneyValue(0, "USD"))

Witness_parsed_cur_rows_feed_exact_money_aggregation_and_ordered_errors(step) ==
    /\ firstLine # NoLine
    /\ firstLine.amount = 2
    /\ ParseCurLineResult = OkResult(CurLineView(firstLine))
    /\ batchResult = OriginalBatchTotal
    /\ CASE step = "repeat" -> phase = "repeat" /\ previousBatchResult = batchResult
          [] step = "failure" -> phase = "recovered" /\ previousBatchResult = ErrResult(MissingAmountError)
          [] OTHER -> FALSE

Witness_valid_cur_line_preserves_required_fields_exact_amount_and_absent_resource ==
    /\ phase = "recovered"
    /\ hadRepeat
    /\ previousBatchResult = ErrResult(MissingAmountError)
    /\ ParseCurLineResult = OkResult(CurLineView(firstLine))
    /\ ParseCurLineResult.value[1].resource_id = <<>>
    /\ batchResult = OkResult(MoneyValue(amountUnits, currencyShape))

NotReachedHappy == ~Witness_parsed_cur_rows_feed_exact_money_aggregation_and_ordered_errors("repeat")
NotReachedFailure == ~Witness_parsed_cur_rows_feed_exact_money_aggregation_and_ordered_errors("failure")
NotReachedEdge == ~Witness_valid_cur_line_preserves_required_fields_exact_amount_and_absent_resource

======================================================
