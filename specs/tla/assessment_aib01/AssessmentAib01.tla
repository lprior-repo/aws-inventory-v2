---------------- MODULE AssessmentAib01 ----
EXTENDS Integers, FiniteSets

CONSTANT Mode

VARIABLES phase, requiredShape, inputFields, amountShape, amountUnits, periodShape, currencyShape, resourceShape,
          identityTag, attempt, publishedGen, lineRequired, linePeriod, lineAmount, lineCurrency,
          lineResource, lineIdentity, lineRows, published, outcome, hadPriorSuccess, hadRepeat, firstLine

inputVars ==
    <<requiredShape, inputFields, amountShape, amountUnits, periodShape, currencyShape, resourceShape, identityTag>>

vars ==
    <<phase, requiredShape, inputFields, amountShape, amountUnits, periodShape, currencyShape, resourceShape,
      identityTag, attempt, publishedGen, lineRequired, linePeriod, lineAmount, lineCurrency,
      lineResource, lineIdentity, lineRows, published, outcome, hadPriorSuccess, hadRepeat, firstLine>>

Modes == {"all", "happy", "edge", "failure"}
ASSUME Mode \in Modes

RequiredFields == {"payer_account", "usage_account", "region", "service", "usage"}
IdentityShapes == {"valid", "empty", "oversized"}
FieldValues(field) ==
    CASE field = "payer_account" -> {"payer-A", "payer-B"}
      [] field = "usage_account" -> {"usage-A", "usage-B"}
      [] field = "region" -> {"us-east-1", "eu-west-1"}
      [] field = "service" -> {"AmazonEC2", "AmazonS3"}
      [] field = "usage" -> {"BoxUsage:m5.large", "TimedStorage-ByteHrs"}
FieldValueAtoms == {"payer-A", "payer-B", "usage-A", "usage-B", "us-east-1", "eu-west-1",
                    "AmazonEC2", "AmazonS3", "BoxUsage:m5.large", "TimedStorage-ByteHrs"}
AmountShapes == {"valid", "missing", "empty", "oversized", "malformed", "overprecise"}
AmountUnits == -2..2
NoAmount == -3
AmountSlots == {NoAmount} \cup AmountUnits
PeriodValidValues == {"2026-01", "2026-12", "0001-01"}
PeriodShapes == PeriodValidValues \cup {"empty", "malformed", "0000-01", "2026-00", "2026-13"}
CurrencyValidValues == {"USD", "EUR"}
CurrencyShapes == CurrencyValidValues \cup {"usd", "US", "empty"}
ResourceShapes == {"absent", "valid", "empty", "oversized"}
IdentityTags == {"alpha", "beta"}
Attempts == 0..2
AcceptedPhases == {"happy", "edge", "repeat"}
SettledPhases == {"happy", "edge", "repeat", "rejected", "failure"}
Phases == {"input"} \cup SettledPhases
Outcomes == {"pending", "accepted", "error"}

ModeResources ==
    IF Mode = "happy" THEN {"valid", "empty", "oversized"}
    ELSE IF Mode = "edge" THEN {"absent", "empty", "oversized"}
    ELSE ResourceShapes

RequiredValid == \A f \in RequiredFields : requiredShape[f] = "valid"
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

presented == published /\ publishedGen = attempt

AmountUnitsFor(shape) == IF shape = "valid" THEN AmountUnits ELSE {NoAmount}
NoLine == [required |-> EmptyLineRequired, period |-> "none", amount |-> NoAmount,
           currency |-> "none", resource |-> "none", identity |-> "none"]
FieldCombinations ==
    [payer_account : FieldValues("payer_account"), usage_account : FieldValues("usage_account"),
     region : FieldValues("region"), service : FieldValues("service"), usage : FieldValues("usage")]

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
    {[AllPresent EXCEPT ![field] = defect] : field \in RequiredFields, defect \in {"empty", "oversized"}}

Init ==
    /\ phase = "input"
    /\ requiredShape \in (IF Mode = "all" THEN RequiredCases ELSE {AllPresent})
    /\ inputFields \in FieldCombinations
    /\ amountShape \in (IF Mode = "all" THEN AmountShapes ELSE {"valid"})
    /\ amountUnits \in AmountUnitsFor(amountShape)
    /\ periodShape \in (IF Mode = "all" THEN PeriodShapes ELSE PeriodValidValues)
    /\ currencyShape \in (IF Mode = "all" THEN CurrencyShapes ELSE CurrencyValidValues)
    /\ resourceShape \in ModeResources
    /\ identityTag \in IdentityTags
    /\ InputFieldsValid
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
    /\ firstLine' =
        IF hadPriorSuccess
        THEN firstLine
        ELSE [required |-> inputFields,
              period |-> periodShape,
              amount |-> amountUnits,
              currency |-> currencyShape,
              resource |-> resourceShape,
              identity |-> identityTag]
    /\ UNCHANGED <<inputVars, attempt>>

    /\ outcome' = "accepted"

Reject(ph) ==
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
    /\ outcome' = "error"
    /\ UNCHANGED <<inputVars, attempt, hadPriorSuccess, hadRepeat, firstLine>>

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
    /\ attempt > 0
    /\ hadPriorSuccess
    /\ ~hadRepeat
    /\ InputValid
    /\ resourceShape = "valid"
    /\ Accept("repeat")

RejectInvalid ==
    /\ phase = "input"
    /\ ~InputValid
    /\ ~(hadRepeat /\ amountShape = "missing")
    /\ Reject("rejected")

RejectMissingAmountAfterSuccess ==
    /\ phase = "input"
    /\ hadPriorSuccess
    /\ hadRepeat
    /\ AmountDefectOnly
    /\ Reject("failure")

ArriveAccepted ==
    /\ phase = "happy"
    /\ attempt < 2
    /\ attempt' = attempt + 1
    /\ phase' = "input"
    /\ outcome' = "pending"
    /\ UNCHANGED <<inputVars, lineRequired, linePeriod, lineAmount, lineCurrency, lineResource,
                   lineIdentity, lineRows, published, publishedGen, hadPriorSuccess, hadRepeat, firstLine>>

ArriveAmountDefect ==
    /\ phase = "repeat"
    /\ attempt < 2
    /\ attempt' = attempt + 1
    /\ amountShape' = "missing"
    /\ amountUnits' = NoAmount
    /\ phase' = "input"
    /\ outcome' = "pending"
    /\ UNCHANGED <<requiredShape, inputFields, periodShape, currencyShape, resourceShape, identityTag,
                   lineRequired, linePeriod, lineAmount, lineCurrency, lineResource, lineIdentity,
                   lineRows, published, publishedGen, hadPriorSuccess, hadRepeat, firstLine>>

Settle ==
    /\ phase \in SettledPhases
    /\ UNCHANGED vars

Next ==
    \/ AcceptWithResource
    \/ AcceptAbsentResource
    \/ RepeatAccepted
    \/ RejectInvalid
    \/ RejectMissingAmountAfterSuccess
    \/ ArriveAccepted
    \/ ArriveAmountDefect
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
    /\ publishedGen \in -1..2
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
    (presented /\ resourceShape = "absent") => lineResource = "absent"

PresentedRequiresCurrentInputValid ==
    presented => InputValid

InvalidRequiredInputCannotPublish ==
    phase = "rejected" =>
        /\ ~published
        /\ ~InputValid
        /\ lineRows = 0
        /\ outcome = "error"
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
        /\ outcome = "error"

MissingAmountNeverImplicitZero ==
    (phase = "failure" /\ amountShape = "missing") =>
        /\ outcome = "error"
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

NotReachedHappy == phase # "happy"
NotReachedFailure == phase # "failure"
NotReachedEdge == phase # "edge"

======================================================
