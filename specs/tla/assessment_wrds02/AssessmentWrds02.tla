---- MODULE AssessmentWrds02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwrds02"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID ==     "aws-inventory-v2-aitsavings"

Checks == {"idle-reader", "unused-proxy"}
ResourceKinds == {"reader", "proxy", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1
MissingBool == "missing"
BoolTrue == "true"
BoolFalse == "false"
Threshold == 100
Rate == 730

CheckKind(check) == IF check = "idle-reader" THEN "reader" ELSE "proxy"

ReaderRes(connections, lookback, digest, readerRole, noFailover, noCapacity) ==
    [kind |-> "reader", connections |-> connections, lookback |-> lookback,
     metricsComplete |-> BoolTrue,
     billedHours |-> 7300, billedDigest |-> digest,
     isReader |-> readerRole, noFailover |-> noFailover, noCapacity |-> noCapacity,
     backendConnections |-> Missing, targetsComplete |-> MissingBool,
     consumersComplete |-> MissingBool, registeredConsumer |-> MissingBool,
     latentConsumer |-> MissingBool, drConsumer |-> MissingBool, ownerClear |-> MissingBool,
     protection |-> "none", digest |-> digest]
ProxyRes(connections, lookback, digest, backend, targetsComplete,
         consumersComplete, registered, latent, dr, ownerClear) ==
    [kind |-> "proxy", connections |-> connections, lookback |-> lookback,
     metricsComplete |-> BoolTrue,
     billedHours |-> Missing, billedDigest |-> Missing,
     isReader |-> "unknown", noFailover |-> MissingBool, noCapacity |-> MissingBool,
     backendConnections |-> backend, targetsComplete |-> targetsComplete,
     consumersComplete |-> consumersComplete, registeredConsumer |-> registered,
     latentConsumer |-> latent, drConsumer |-> dr, ownerClear |-> ownerClear,
     protection |-> "none", digest |-> digest]


Reader(connections, lookback, digest, role) ==
    ReaderRes(connections, lookback, digest, role, BoolTrue, BoolTrue)
Proxy(connections, lookback, digest) ==
    ProxyRes(connections, lookback, digest, 0, BoolTrue, BoolTrue, BoolFalse, BoolFalse, BoolFalse, BoolTrue)

Input(check, res, rate) ==
    [check |-> check, res |-> res, rate |-> rate, term |-> "OnDemand",
     quoteDigest |-> res.digest, quoteAmount |-> rate,
     currency |-> "USD", effective |-> TRUE,
     source |-> "aws", region |-> "us-east-1", sku |-> "RDS-SKU",
     dimension |-> "RDS-SKU.T1.Hourly", unit |-> "Hrs",
     threshold |-> Threshold]

ReaderInput == Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
ReaderOneConnectionInput == Input("idle-reader", Reader(1, 720, 7, "reader"), Rate)
ReaderMissingBilledQuantityInput == [ReaderInput EXCEPT !.res.billedHours = Missing]
ReaderNegativeBilledQuantityInput == [ReaderInput EXCEPT !.res.billedHours = -2]
ReaderMismatchedBilledDigestInput == [ReaderInput EXCEPT !.res.billedDigest = 8]
ReaderHalfBilledInput == [ReaderInput EXCEPT !.res.billedHours = 3650, !.threshold = 50]

ReaderRoleFalseInput == Input("idle-reader", Reader(0, 720, 7, "not-reader"), Rate)
ReaderRoleMissingInput == Input("idle-reader", Reader(0, 720, 7, "unknown"), Rate)
ReaderDutyInput == Input("idle-reader", ReaderRes(0, 720, 7, "reader", BoolFalse, BoolTrue), Rate)
ReaderDutyMissingInput == Input("idle-reader", ReaderRes(0, 720, 7, "reader", MissingBool, BoolTrue), Rate)
ProxyInput == Input("unused-proxy", Proxy(0, 720, 11), Rate)
MissingConnectionMetricsReaderInput == [ReaderInput EXCEPT !.res.metricsComplete = MissingBool]
MissingConnectionMetricsProxyInput == [ProxyInput EXCEPT !.res.metricsComplete = MissingBool]
ProxySharedDigestInput == Input("unused-proxy", Proxy(0, 720, 7), Rate)
ProxyOtherCheckInput == Input("unused-proxy", Reader(0, 720, 7, "reader"), Rate)
BoundaryInput == Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
RateBelowThresholdInput == Input("idle-reader", Reader(0, 720, 7, "reader"), Threshold - 1)
RateAtThresholdInput == Input("idle-reader", Reader(0, 720, 7, "reader"), Threshold)
RateAboveThresholdInput == Input("idle-reader", Reader(0, 720, 7, "reader"), Threshold + 1)
ActiveInput == Input("idle-reader", Reader(1, 720, 7, "reader"), Rate)
ZeroReaderInput == Input("idle-reader", Reader(0, 0, 7, "reader"), Rate)
ThresholdLookbackReaderInput == Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
ZeroConnectionReaderInput == Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
ShortReaderInput == Input("idle-reader", Reader(0, 719, 7, "reader"), Rate)
ShortProxyInput == Input("unused-proxy", Proxy(0, 719, 11), Rate)
ZeroProxyInput == Input("unused-proxy", Proxy(0, 0, 11), Rate)
NoIntervalInput == Input("idle-reader", Reader(0, Missing, 7, "reader"), Rate)
NegativeLookbackInput == Input("idle-reader", Reader(0, -2, 7, "reader"), Rate)
NegativeConnectionsInput == Input("idle-reader", Reader(-2, 720, 7, "reader"), Rate)
NoRateInput == Input("idle-reader", Reader(0, 720, 7, "reader"), Missing)
NegativeRateInput == Input("idle-reader", Reader(0, 720, 7, "reader"), -2)
ZeroRateInput == Input("idle-reader", Reader(0, 720, 7, "reader"), 0)
UnboundRateInput == [Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
    EXCEPT !.rate = 9999]
ProxyOneConnectionInput == Input("unused-proxy", Proxy(1, 720, 12), Rate)
ProxyMissingTargetInput == Input("unused-proxy",
    ProxyRes(0, 720, 12, 0, MissingBool, BoolTrue, BoolFalse, BoolFalse, BoolFalse, BoolTrue), Rate)
ProxyLatentConsumerInput == Input("unused-proxy",
    ProxyRes(0, 720, 12, 0, BoolTrue, BoolTrue, BoolFalse, BoolTrue, BoolFalse, BoolTrue), Rate)
ProxyMissingConsumerInput == Input("unused-proxy",
    ProxyRes(0, 720, 12, 0, BoolTrue, MissingBool, BoolFalse, BoolFalse, BoolFalse, BoolTrue), Rate)
ProxyIncompleteTargetInput == Input("unused-proxy",
    ProxyRes(0, 720, 12, 0, BoolFalse, BoolTrue, BoolFalse, BoolFalse, BoolFalse, BoolTrue), Rate)
MismatchedCurrencyInput == [Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
    EXCEPT !.currency = "EUR"]
MismatchedDateInput == [Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
    EXCEPT !.effective = FALSE]
MismatchedResourceInput == [Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
    EXCEPT !.quoteDigest = 8]
MismatchedScopeInput == [Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
    EXCEPT !.source = "gcp"]
MismatchedUnitInput == [Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
    EXCEPT !.unit = "GB-Mo"]
MissingTermInput == [Input("idle-reader", Reader(0, 720, 7, "reader"), Rate)
    EXCEPT !.term = "Reserved"]
NoDigestInput == Input("idle-reader", Reader(0, 720, 0, "reader"), Rate)
ProtectedInput == Input("idle-reader",
    [Reader(0, 720, 7, "reader") EXCEPT !.protection = "deletion"], Rate)
ForeignInput == Input("idle-reader", ProxyRes(0, 744, 11, 0, BoolTrue, BoolTrue, BoolFalse, BoolFalse, BoolFalse, BoolTrue), Rate)
AllInputs == {ReaderInput, ReaderMissingBilledQuantityInput,
              ReaderNegativeBilledQuantityInput, ReaderMismatchedBilledDigestInput,
              ReaderHalfBilledInput,
              ReaderOneConnectionInput, ProxyInput, ProxySharedDigestInput,
              ProxyOneConnectionInput, ProxyMissingTargetInput, ProxyLatentConsumerInput,
              MissingConnectionMetricsReaderInput, MissingConnectionMetricsProxyInput,
              ProxyMissingConsumerInput, ProxyIncompleteTargetInput, ReaderDutyInput,
              ReaderDutyMissingInput, BoundaryInput, ActiveInput,
              ZeroReaderInput, ThresholdLookbackReaderInput, ZeroConnectionReaderInput,
              ShortReaderInput, ShortProxyInput, ZeroProxyInput, ReaderRoleFalseInput,
              ReaderRoleMissingInput, NoIntervalInput,
              NegativeLookbackInput, NegativeConnectionsInput, NoRateInput,
              NegativeRateInput, ZeroRateInput, RateBelowThresholdInput, RateAtThresholdInput,
              RateAboveThresholdInput, UnboundRateInput, MismatchedCurrencyInput,
              MismatchedDateInput, MismatchedResourceInput,
              ProxyOtherCheckInput,
              MismatchedScopeInput, MismatchedUnitInput, MissingTermInput,
              NoDigestInput, ProtectedInput,
              ForeignInput}

Eligible(input) == input.check \in Checks /\ input.res.kind = CheckKind(input.check)
ReaderRoleValid(input) ==
    IF input.check = "idle-reader" THEN input.res.isReader = "reader"
    ELSE input.res.isReader = "unknown"
EvidencePresent(input) ==
    /\ input.res.connections >= 0
    /\ input.res.metricsComplete = BoolTrue
    /\ input.res.lookback >= 720
    /\ input.res.digest >= 1
    /\ (input.check # "idle-reader"
        \/ (input.res.billedHours # Missing /\ input.res.billedHours >= 0
            /\ input.res.billedDigest = input.res.digest))
    /\ input.res.protection = "none"
    /\ input.res.kind = CheckKind(input.check)
    /\ (IF input.check = "idle-reader" THEN input.res.isReader = "reader"
        ELSE input.res.isReader = "unknown")
    /\ (IF input.check = "idle-reader"
        THEN input.res.noFailover = BoolTrue /\ input.res.noCapacity = BoolTrue
        ELSE input.res.backendConnections = 0
             /\ input.res.targetsComplete = BoolTrue
             /\ input.res.consumersComplete = BoolTrue
             /\ input.res.registeredConsumer = BoolFalse
             /\ input.res.latentConsumer = BoolFalse
             /\ input.res.drConsumer = BoolFalse
             /\ input.res.ownerClear = BoolTrue)
    /\ input.rate >= 0
    /\ input.res.digest >= 1
    /\ input.res.kind \in ResourceKinds
    /\ input.quoteDigest = input.res.digest
    /\ input.quoteAmount = input.rate
    /\ input.currency = "USD"
    /\ input.effective
    /\ input.source = "aws"
    /\ input.region = "us-east-1"
    /\ input.sku = "RDS-SKU"
    /\ input.dimension = "RDS-SKU.T1.Hourly"
    /\ input.unit = "Hrs"
    /\ input.term = "OnDemand"

BilledHours(input) ==
    IF input.check # "idle-reader" THEN 0
    ELSE IF input.res.billedHours = Missing
         \/ input.res.billedDigest # input.res.digest
         \/ input.res.billedHours < 0
         THEN 0
    ELSE input.res.billedHours

Delta(input) == IF input.check = "idle-reader"
    THEN (input.rate * BilledHours(input)) \div 7300
    ELSE input.rate

DecisionClassChecked(row) ==
    IF row.check # "idle-reader" /\ row.check # "unused-proxy" THEN "not-eligible"
    ELSE IF (row.check = "idle-reader" /\ row.res.kind # "reader")
         \/ (row.check = "unused-proxy" /\ row.res.kind # "proxy")
         THEN "not-eligible"
    ELSE IF row.res.digest = 0 THEN "not-assessed"
    ELSE IF row.check = "idle-reader" /\ row.res.isReader # "reader" THEN "not-assessed"
    ELSE IF row.check = "idle-reader"
         /\ (row.res.noFailover = MissingBool \/ row.res.noCapacity = MissingBool)
         THEN "not-assessed"
    ELSE IF row.check = "unused-proxy"
         /\ (row.res.backendConnections = Missing
             \/ row.res.targetsComplete = MissingBool
             \/ row.res.consumersComplete = MissingBool
             \/ row.res.registeredConsumer = MissingBool
             \/ row.res.latentConsumer = MissingBool
             \/ row.res.drConsumer = MissingBool
             \/ row.res.ownerClear = MissingBool)
         THEN "not-assessed"
    ELSE IF row.check = "unused-proxy"
         /\ (row.res.targetsComplete # BoolTrue \/ row.res.consumersComplete # BoolTrue)
         THEN "not-assessed"
    ELSE IF row.res.metricsComplete # BoolTrue THEN "not-assessed"
    ELSE IF row.res.connections < 0
         \/ (row.check = "unused-proxy" /\ row.res.backendConnections < 0)
         \/ (row.res.lookback # Missing /\ row.res.lookback < 720)
         THEN "not-assessed"
     ELSE IF row.res.connections = Missing THEN "not-assessed"
     ELSE IF row.check = "idle-reader" /\ (row.res.billedHours = Missing
              \/ row.res.billedDigest # row.res.digest) THEN "not-assessed"
     ELSE IF row.check = "idle-reader" /\ row.res.billedHours # Missing
              /\ row.res.billedHours < 0 THEN "not-assessed"
     ELSE IF row.res.lookback = Missing THEN "not-assessed"
    ELSE IF row.res.connections # 0 THEN "below-threshold"
    ELSE IF row.check = "idle-reader"
         /\ (row.res.noFailover # BoolTrue \/ row.res.noCapacity # BoolTrue)
         THEN "below-threshold"
     ELSE IF row.check = "unused-proxy"
          /\ (row.res.backendConnections # 0
              \/ row.res.targetsComplete # BoolTrue
              \/ row.res.consumersComplete # BoolTrue
              \/ row.res.registeredConsumer # BoolFalse
              \/ row.res.latentConsumer # BoolFalse
              \/ row.res.drConsumer # BoolFalse
              \/ row.res.ownerClear # BoolTrue)
         THEN "below-threshold"
    ELSE IF row.res.protection # "none" THEN "not-assessed"
    ELSE IF row.check = "unused-proxy" THEN "not-assessed"
    ELSE IF row.rate = Missing THEN "not-assessed"
    ELSE IF row.rate < 0 THEN "not-assessed"
    ELSE IF Delta(row) > 0 /\ Delta(row) >= row.threshold THEN "priced"
    ELSE "below-threshold"

DecisionClass(row) == DecisionClassChecked(row)

QuoteValid(input) ==
    /\ input.quoteDigest = input.res.digest
    /\ input.quoteAmount = input.rate
    /\ input.currency = "USD"
    /\ input.effective
    /\ input.source = "aws"
    /\ input.region = "us-east-1"
    /\ input.sku = "RDS-SKU"
    /\ input.dimension = "RDS-SKU.T1.Hourly"
    /\ input.unit = "Hrs"
    /\ input.term = "OnDemand"

Classify(input) ==
    IF DecisionClass(input) = "not-eligible" THEN "not-eligible"
    ELSE IF DecisionClass(input) = "not-assessed" THEN "not-assessed"
    ELSE IF DecisionClass(input) = "below-threshold" THEN "below-threshold"
    ELSE IF ~QuoteValid(input) THEN "not-assessed"
    ELSE DecisionClass(input)

UnboundRateOutput == Classify(UnboundRateInput) = "not-assessed"
MismatchedDateOutput == Classify(MismatchedDateInput) = "not-assessed"
MismatchedResourceOutput == Classify(MismatchedResourceInput) = "not-assessed"
MismatchedScopeOutput == Classify(MismatchedScopeInput) = "not-assessed"
MismatchedUnitOutput == Classify(MismatchedUnitInput) = "not-assessed"
MissingTermOutput == Classify(MissingTermInput) = "not-assessed"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

 InitialInput == Input("", [kind |-> "other", connections |-> 0,
                              billedHours |-> Missing, billedDigest |-> Missing,
                              lookback |-> 0, isReader |-> "unknown", 
                              protection |-> "none", digest |-> 0], Missing)
NoResult == Result(InitialInput)

Binding(input) == <<input.check, input.res.digest>>
DuplicateBinding(batch) ==
    \E i, j \in 1..Len(batch) :
        /\ i # j
        /\ batch[i].res.digest # 0
        /\ batch[j].res.digest # 0
        /\ Binding(batch[i]) = Binding(batch[j])

BatchOutcome(batch) ==
    IF DuplicateBinding(batch)
    THEN [status |-> "duplicate-binding", results |-> <<>>]
    ELSE IF \E i \in 1..Len(batch) : batch[i].res.digest = 0
    THEN [status |-> "finding-unavailable", results |-> <<>>]
    ELSE [status |-> "projected",
          results |-> [i \in 1..Len(batch) |-> Result(batch[i])]]

DuplicateBatch == <<ReaderInput, ReaderInput>>
DistinctCheckBatch == <<ReaderInput, ProxySharedDigestInput>>
SingleReaderBatch == <<ReaderInput>>
MissingDigestBatch == <<ReaderInput, NoDigestInput>>
DuplicateBatchOutcome == BatchOutcome(DuplicateBatch)
DistinctCheckBatchOutcome == BatchOutcome(DistinctCheckBatch)
SingleReaderBatchOutcome == BatchOutcome(SingleReaderBatch)
MissingDigestBatchOutcome == BatchOutcome(MissingDigestBatch)

Calls ==
    CASE Scenario = "happy" -> <<ReaderInput, ProxyInput>>
      [] Scenario = "failure" ->
           <<ReaderInput, ZeroReaderInput, ReaderInput, ZeroProxyInput,
             ProxyInput, NoIntervalInput, ProxyInput, UnboundRateInput,
             MismatchedCurrencyInput, MismatchedDateInput,
             MismatchedResourceInput, MismatchedScopeInput, MismatchedUnitInput,
             ReaderInput>>
      [] Scenario = "edge" -> <<ReaderInput, ReaderMissingBilledQuantityInput,
                              ReaderNegativeBilledQuantityInput,
                              ReaderMismatchedBilledDigestInput,
                              ReaderHalfBilledInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
PublicationDomain == {<<>>} \cup {<<PricedSavings(i)>> : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ CallLimit >= 1
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<PricedSavings(Calls[call])>> ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

InitialDomain ==
    /\ NoResult \in ResultDomain
    /\ NoResult.input.check = ""
    /\ NoResult.input.res.kind = "other"
    /\ NoResult.input.res.isReader = "unknown"

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in PublicationDomain

EvidenceKinds ==
    \A input \in AllInputs :
        input.check \in Checks /\ input.res.kind \in ResourceKinds
EvidenceConnections ==
    \A input \in AllInputs :
        input.res.connections \in {-2, Missing, 0, 1, 2, 5, 6}
EvidenceWindowsAndProtection ==
    /\ \A input \in AllInputs : input.res.metricsComplete \in {MissingBool, BoolTrue}
    /\ \A input \in AllInputs :
        input.res.lookback \in {-2, Missing, 0, 1, 719, 720, 743, 744}
        /\ input.res.protection \in {"none", "deletion"}
        /\ input.res.isReader \in {"reader", "not-reader", "unknown"}
EvidenceDutyAndReferences ==
    \A input \in AllInputs :
        input.res.noFailover \in {MissingBool, BoolFalse, BoolTrue}
        /\ input.res.noCapacity \in {MissingBool, BoolFalse, BoolTrue}
        /\ input.res.backendConnections \in {Missing, 0, 1}
        /\ input.res.targetsComplete \in {MissingBool, BoolFalse, BoolTrue}
        /\ input.res.consumersComplete \in {MissingBool, BoolFalse, BoolTrue}
        /\ input.res.registeredConsumer \in {MissingBool, BoolFalse, BoolTrue}
        /\ input.res.latentConsumer \in {MissingBool, BoolFalse, BoolTrue}
        /\ input.res.drConsumer \in {MissingBool, BoolFalse, BoolTrue}
        /\ input.res.ownerClear \in {MissingBool, BoolFalse, BoolTrue}
EvidencePriceAndConstants ==
    /\ \A input \in AllInputs :
        /\ input.res.digest \in {0, 7, 11, 12}
        /\ input.res.billedHours \in {Missing, 0, -2, 3650, 7300}
        /\ input.res.billedDigest \in {Missing, 0, 7, 8, 11, 12}
        /\ input.rate \in {-2, Missing, 0, Threshold - 1, Threshold, Threshold + 1, Rate, 9999}
        /\ input.threshold \in {50, Threshold}
EvidenceTypes == EvidenceKinds /\ EvidenceConnections
    /\ EvidenceWindowsAndProtection /\ EvidenceDutyAndReferences /\ EvidencePriceAndConstants
    /\ ReaderInput.res.billedHours = 7300
    /\ ReaderInput.res.billedDigest = ReaderInput.res.digest
    /\ ReaderMissingBilledQuantityInput.res.billedHours = Missing
    /\ ReaderNegativeBilledQuantityInput.res.billedHours < 0
    /\ ReaderMismatchedBilledDigestInput.res.billedDigest # ReaderMismatchedBilledDigestInput.res.digest
    /\ ReaderHalfBilledInput.res.billedHours = 3650
    /\ ZeroReaderInput.res.lookback = 0
    /\ ZeroProxyInput.res.lookback = 0
    /\ ZeroConnectionReaderInput.res.connections = 0
    /\ ZeroConnectionReaderInput.res.lookback = 720
    /\ NoIntervalInput.res.connections = 0
    /\ NoIntervalInput.res.lookback = Missing
    /\ NoRateInput.rate = Missing
    /\ NegativeRateInput.rate < 0
    /\ ZeroRateInput.rate = 0
    /\ UnboundRateInput.rate = 9999
    /\ UnboundRateInput.quoteAmount # UnboundRateInput.rate
    /\ UnboundRateInput.quoteAmount = Rate
    /\ MismatchedCurrencyInput.currency = "EUR"
    /\ MismatchedDateInput.effective = FALSE
    /\ MismatchedResourceInput.quoteDigest # MismatchedResourceInput.res.digest
    /\ MismatchedScopeInput.source # "aws"
    /\ MismatchedUnitInput.unit # "Hrs"

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
         (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(ForeignInput) = "not-eligible"
    /\ Classify(ReaderInput) = "priced"
    /\ Classify(ReaderMissingBilledQuantityInput) = "not-assessed"
    /\ Classify(ReaderNegativeBilledQuantityInput) = "not-assessed"
    /\ Classify(ReaderMismatchedBilledDigestInput) = "not-assessed"
    /\ PricedSavings(ReaderMissingBilledQuantityInput) = 0
    /\ PricedSavings(ReaderNegativeBilledQuantityInput) = 0
    /\ PricedSavings(ReaderMismatchedBilledDigestInput) = 0
    /\ Classify(ReaderDutyInput) = "below-threshold"
    /\ Classify(ReaderDutyMissingInput) = "not-assessed"
    /\ Classify(ReaderOneConnectionInput) = "below-threshold"
    /\ Classify(ProxyOneConnectionInput) = "below-threshold"
    /\ Classify(ProxyMissingTargetInput) = "not-assessed"
    /\ Classify(ProxyMissingConsumerInput) = "not-assessed"
    /\ Classify(ProxyIncompleteTargetInput) = "not-assessed"
    /\ Classify(ProxyLatentConsumerInput) = "below-threshold"
    /\ Classify(ReaderRoleFalseInput) = "not-assessed"
    /\ Classify(ReaderRoleMissingInput) = "not-assessed"
    /\ Classify(ProxyOtherCheckInput) = "not-eligible"
    /\ Classify(ProxyInput) = "not-assessed"
    /\ PricedSavings(ProxyInput) = 0
    /\ Classify(ActiveInput) = "below-threshold"

ThresholdEitherSide ==
    /\ \A input \in AllInputs :
         (Eligible(input) /\ input.check = "idle-reader"
          /\ EvidencePresent(input) /\ input.res.protection = "none"
          /\ QuoteValid(input)
          /\ input.res.connections = 0
          /\ input.rate = input.quoteAmount =>
            (Classify(input) = "priced" <=>
                (Delta(input) > 0 /\ Delta(input) >= input.threshold))
            /\ (Classify(input) = "below-threshold" <=>
                ~(Delta(input) > 0 /\ Delta(input) >= input.threshold)))
    /\ Classify(BoundaryInput) = "priced"
    /\ Classify(ActiveInput) = "below-threshold"
    /\ Classify(ZeroRateInput) = "below-threshold"
    /\ Classify(RateBelowThresholdInput) = "below-threshold"
    /\ Classify(RateAtThresholdInput) = "priced"
    /\ Classify(RateAboveThresholdInput) = "priced"
    /\ PricedSavings(RateBelowThresholdInput) = 0
    /\ PricedSavings(RateAtThresholdInput) = Threshold
    /\ PricedSavings(RateAboveThresholdInput) = Threshold + 1
    /\ Classify(UnboundRateInput) = "not-assessed"
    /\ PricedSavings(ActiveInput) = 0
    /\ PricedSavings(ZeroRateInput) = 0

NotAssessedHasNoSavings ==
    /\ \A input \in AllInputs :
         Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(ZeroReaderInput) = "not-assessed"
    /\ Classify(ZeroProxyInput) = "not-assessed"
    /\ Classify(ReaderRoleFalseInput) = "not-assessed"
    /\ Classify(ReaderRoleMissingInput) = "not-assessed"
    /\ Classify(ReaderDutyMissingInput) = "not-assessed"
    /\ Classify(ProxyMissingTargetInput) = "not-assessed"
    /\ Classify(NoIntervalInput) = "not-assessed"
    /\ Classify(ReaderMissingBilledQuantityInput) = "not-assessed"
    /\ Classify(ReaderNegativeBilledQuantityInput) = "not-assessed"
    /\ Classify(ReaderMismatchedBilledDigestInput) = "not-assessed"
    /\ PricedSavings(ReaderMissingBilledQuantityInput) = 0
    /\ PricedSavings(ReaderNegativeBilledQuantityInput) = 0
    /\ PricedSavings(ReaderMismatchedBilledDigestInput) = 0
    /\ Classify(ThresholdLookbackReaderInput) = "priced"
    /\ Classify(ZeroConnectionReaderInput) = "priced"
    /\ Classify(ReaderInput) = "priced"
    /\ Delta(ReaderInput) = Rate
    /\ Classify(ReaderHalfBilledInput) = "priced"
    /\ Delta(ReaderHalfBilledInput) = Rate \div 2
    /\ Classify(ShortReaderInput) = "not-assessed"
    /\ Classify(ShortProxyInput) = "not-assessed"
    /\ Classify(NegativeLookbackInput) = "not-assessed"
    /\ Classify(NegativeConnectionsInput) = "not-assessed"
    /\ Classify(NoRateInput) = "not-assessed"
    /\ Classify(NegativeRateInput) = "not-assessed"
    /\ Classify(MismatchedCurrencyInput) = "not-assessed"
    /\ Classify(MismatchedDateInput) = "not-assessed"
    /\ Classify(MismatchedResourceInput) = "not-assessed"
    /\ Classify(MismatchedScopeInput) = "not-assessed"
    /\ Classify(MismatchedUnitInput) = "not-assessed"
    /\ Classify(MissingTermInput) = "not-assessed"
    /\ Classify(NoDigestInput) = "not-assessed"
    /\ Classify(ProtectedInput) = "not-assessed"

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = CallLimit)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

BatchBindingSemantics ==
    /\ DuplicateBatchOutcome.status = "duplicate-binding"
    /\ DuplicateBatchOutcome.results = <<>>
    /\ DistinctCheckBatchOutcome.status = "projected"
    /\ DistinctCheckBatchOutcome.results =
         <<Result(ReaderInput), Result(ProxySharedDigestInput)>>
    /\ SingleReaderBatchOutcome.status = "projected"
    /\ SingleReaderBatchOutcome.results = <<Result(ReaderInput)>>
    /\ MissingDigestBatchOutcome.status = "finding-unavailable"
    /\ MissingDigestBatchOutcome.results = <<>>

TemporalRecoveryAcrossCalls ==
    /\ (Scenario = "failure" /\ Len(history) >= 3 =>
         /\ Calls[1] = Calls[3]
         /\ DuplicateBinding(<<Calls[1], Calls[3]>>)
         /\ history[1] = Result(Calls[1])
         /\ history[3] = Result(Calls[3])
         /\ history[1].classification = "priced"
         /\ history[3].classification = "priced")
    /\ (Scenario = "failure" /\ Len(history) >= 7 =>
         /\ Calls[5] = Calls[7]
         /\ DuplicateBinding(<<Calls[5], Calls[7]>>)
         /\ history[5] = Result(Calls[5])
         /\ history[7] = Result(Calls[7])
         /\ history[5].classification = "not-assessed"
         /\ history[7].classification = "not-assessed")

NoUnverifiedPublication ==
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (public_result.classification = "priced" =>
         publication = <<PricedSavings(public_result.input)>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
    /\ \A input \in AllInputs : Classify(input) = "not-assessed" => PricedSavings(input) = 0

PositiveReaderRequiresExactEvidence ==
    /\ Classify(ReaderInput) = "priced"
    /\ Classify(ReaderOneConnectionInput) = "below-threshold"
    /\ ReaderInput.res.connections = 0
    /\ ReaderInput.res.noFailover = BoolTrue
    /\ ReaderInput.res.noCapacity = BoolTrue
ProxyCounterexamplesAreClosed ==
    /\ Classify(ProxyOneConnectionInput) = "below-threshold"
    /\ Classify(MissingConnectionMetricsReaderInput) = "not-assessed"
    /\ Classify(MissingConnectionMetricsProxyInput) = "not-assessed"
    /\ Classify(ProxyMissingTargetInput) = "not-assessed"
    /\ Classify(ProxyMissingConsumerInput) = "not-assessed"
    /\ Classify(ProxyIncompleteTargetInput) = "not-assessed"
    /\ Classify(ProxyLatentConsumerInput) = "below-threshold"

HappyWitnessIsReaderThenUnpricedProxy ==
    /\ Scenario = "happy" =>
        /\ Result(ReaderInput).classification = "priced"
        /\ Result(ProxyInput).classification = "not-assessed"
        /\ Result(ProxyInput).savings = 0

BilledQuantityEdgeWitness ==
    (Scenario = "edge" /\ phase = "done") =>
        /\ Len(history) = 5
        /\ history[1] = Result(ReaderInput)
        /\ history[1].classification = "priced"
        /\ history[2] = Result(ReaderMissingBilledQuantityInput)
        /\ history[2].classification = "not-assessed"
        /\ history[2].savings = 0
        /\ DecisionClassChecked(ReaderMissingBilledQuantityInput) = "not-assessed"
        /\ PricedSavings(ReaderMissingBilledQuantityInput) = 0
        /\ history[3] = Result(ReaderNegativeBilledQuantityInput)
        /\ history[3].classification = "not-assessed"
        /\ history[3].savings = 0
        /\ DecisionClassChecked(ReaderNegativeBilledQuantityInput) = "not-assessed"
        /\ PricedSavings(ReaderNegativeBilledQuantityInput) = 0
        /\ history[4] = Result(ReaderMismatchedBilledDigestInput)
        /\ history[4].classification = "not-assessed"
        /\ history[4].savings = 0
        /\ DecisionClassChecked(ReaderMismatchedBilledDigestInput) = "not-assessed"
        /\ PricedSavings(ReaderMismatchedBilledDigestInput) = 0
        /\ history[5] = Result(ReaderHalfBilledInput)
        /\ history[5].classification = "priced"
        /\ history[5].savings = Rate \div 2
        /\ ReaderHalfBilledInput.threshold = 50
        /\ Delta(ReaderHalfBilledInput) = Rate \div 2
        /\ PricedSavings(ReaderHalfBilledInput) = Rate \div 2
        /\ publication = <<Rate \div 2>>

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ReaderInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Rate
    /\ history[2] = Result(ProxyInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 14
    /\ history[1] = Result(ReaderInput)
    /\ history[1].classification = "priced"
    /\ history[2] = Result(ZeroReaderInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ Calls[1] = Calls[3]
    /\ DuplicateBinding(<<Calls[1], Calls[3]>>)
    /\ history[3] = Result(ReaderInput)
    /\ history[3].classification = "priced"
    /\ history[4] = Result(ZeroProxyInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(ProxyInput)
    /\ history[5].classification = "not-assessed"
    /\ history[5].savings = 0
    /\ history[6] = Result(NoIntervalInput)
    /\ history[6].classification = "not-assessed"
    /\ history[6].savings = 0
    /\ Calls[5] = Calls[7]
    /\ DuplicateBinding(<<Calls[5], Calls[7]>>)
    /\ history[7] = Result(ProxyInput)
    /\ history[7].classification = "not-assessed"
    /\ history[7].savings = 0
    /\ history[8] = Result(UnboundRateInput)
    /\ history[8].classification = "not-assessed"
    /\ history[8].savings = 0
    /\ history[9] = Result(MismatchedCurrencyInput)
    /\ history[9].classification = "not-assessed"
    /\ history[9].savings = 0
    /\ history[10] = Result(MismatchedDateInput)
    /\ history[10].classification = "not-assessed"
    /\ history[10].savings = 0
    /\ history[11] = Result(MismatchedResourceInput)
    /\ history[11].classification = "not-assessed"
    /\ history[11].savings = 0
    /\ history[12] = Result(MismatchedScopeInput)
    /\ history[12].classification = "not-assessed"
    /\ history[12].savings = 0
    /\ history[13] = Result(MismatchedUnitInput)
    /\ history[13].classification = "not-assessed"
    /\ history[13].savings = 0
    /\ history[14] = Result(ReaderInput)
    /\ history[14].classification = "priced"
    /\ history[14].savings = Rate
    /\ public_result = history[14]
    /\ consumer_result = history[14]
    /\ publication = <<Rate>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = Result(ReaderInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Rate
    /\ history[2] = Result(ReaderMissingBilledQuantityInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(ReaderNegativeBilledQuantityInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(ReaderMismatchedBilledDigestInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(ReaderHalfBilledInput)
    /\ history[5].classification = "priced"
    /\ history[5].savings = Rate \div 2
    /\ public_result = history[5]
    /\ consumer_result = history[5]
    /\ publication = <<Rate \div 2>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
