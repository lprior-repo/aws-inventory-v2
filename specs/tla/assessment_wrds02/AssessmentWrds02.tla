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
Ceiling == 5
Threshold == 100
Rate == 730000

CheckKind(check) == IF check = "idle-reader" THEN "reader" ELSE "proxy"

ReaderRes(connections, lookback, digest, readerRole) ==
    [kind |-> "reader", connections |-> connections, lookback |-> lookback,
     isReader |-> readerRole, protection |-> "none", digest |-> digest]
ProxyRes(connections, lookback, digest) ==
    [kind |-> "proxy", connections |-> connections, lookback |-> lookback,
     isReader |-> "unknown", protection |-> "none", digest |-> digest]


Input(check, res, rate) ==
    [check |-> check, res |-> res, rate |-> rate, term |-> "OnDemand",
     quoteDigest |-> res.digest, quoteAmount |-> rate,
     currency |-> "USD", effective |-> TRUE,
     source |-> "aws", region |-> "us-east-1", sku |-> "RDS-SKU",
     dimension |-> "RDS-SKU.T1.Hourly", unit |-> "Hrs",
     ceiling |-> Ceiling, threshold |-> Threshold]

ReaderInput == Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Rate)
ReaderRoleFalseInput == Input("idle-reader", ReaderRes(2, 744, 7, "not-reader"), Rate)
ReaderRoleMissingInput == Input("idle-reader", ReaderRes(2, 744, 7, "unknown"), Rate)
ProxyInput == Input("unused-proxy", ProxyRes(0, 744, 11), Rate)
ProxySharedDigestInput == Input("unused-proxy", ProxyRes(0, 744, 7), Rate)
ProxyOtherCheckInput == Input("unused-proxy", ReaderRes(2, 744, 7, "reader"), Rate)
BoundaryInput == Input("idle-reader", ReaderRes(5, 744, 7, "reader"), Rate)
RateBelowThresholdInput == Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Threshold - 1)
RateAtThresholdInput == Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Threshold)
RateAboveThresholdInput == Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Threshold + 1)
ActiveInput == Input("idle-reader", ReaderRes(6, 744, 7, "reader"), Rate)
ZeroReaderInput == Input("idle-reader", ReaderRes(2, 0, 7, "reader"), Rate)
ThresholdLookbackReaderInput == Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Rate)
ZeroConnectionReaderInput == Input("idle-reader", ReaderRes(0, 744, 7, "reader"), Rate)
ShortReaderInput == Input("idle-reader", ReaderRes(2, 743, 7, "reader"), Rate)
ShortProxyInput == Input("unused-proxy", ProxyRes(0, 743, 11), Rate)
ZeroProxyInput == Input("unused-proxy", ProxyRes(0, 0, 11), Rate)
NoIntervalInput == Input("idle-reader", ReaderRes(2, Missing, 7, "reader"), Rate)
NegativeLookbackInput == Input("idle-reader", ReaderRes(2, -2, 7, "reader"), Rate)
NegativeConnectionsInput == Input("idle-reader", ReaderRes(-2, 744, 7, "reader"), Rate)
NoRateInput == Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Missing)
NegativeRateInput == Input("idle-reader", ReaderRes(2, 744, 7, "reader"), -2)
ZeroRateInput == Input("idle-reader", ReaderRes(2, 744, 7, "reader"), 0)
UnboundRateInput == [Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Rate)
    EXCEPT !.rate = 999999]
MismatchedCurrencyInput == [Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Rate)
    EXCEPT !.currency = "EUR"]
MismatchedDateInput == [Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Rate)
    EXCEPT !.effective = FALSE]
MismatchedResourceInput == [Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Rate)
    EXCEPT !.quoteDigest = 8]
MismatchedScopeInput == [Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Rate)
    EXCEPT !.source = "gcp"]
MismatchedUnitInput == [Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Rate)
    EXCEPT !.unit = "GB-Mo"]
MissingTermInput == [Input("idle-reader", ReaderRes(2, 744, 7, "reader"), Rate)
    EXCEPT !.term = "Reserved"]
NoDigestInput == Input("idle-reader", ReaderRes(2, 744, 0, "reader"), Rate)
ProtectedInput == Input("idle-reader",
    [ReaderRes(2, 744, 7, "reader") EXCEPT !.protection = "deletion"], Rate)
ForeignInput == Input("idle-reader", ProxyRes(0, 744, 11), Rate)
AllInputs == {ReaderInput, ProxyInput, ProxySharedDigestInput, BoundaryInput, ActiveInput,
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
    /\ input.res.lookback >= 744
    /\ (IF input.check = "idle-reader" THEN input.res.isReader = "reader"
        ELSE input.res.isReader = "unknown")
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

Delta(input) == input.rate

DecisionClass(row) ==
    IF row.check # "idle-reader" /\ row.check # "unused-proxy" THEN "not-eligible"
    ELSE IF (row.check = "idle-reader" /\ row.res.kind # "reader")
         \/ (row.check = "unused-proxy" /\ row.res.kind # "proxy")
    THEN "not-eligible"
    ELSE IF row.res.digest = 0 THEN "not-assessed"
    ELSE IF ~ReaderRoleValid(row) THEN "not-assessed"
    ELSE IF row.res.connections < 0 \/ (row.res.lookback # Missing /\ row.res.lookback < 744)
         THEN "not-assessed"
    ELSE IF row.res.connections = Missing THEN "not-assessed"
    ELSE IF row.res.lookback = Missing THEN "not-assessed"
    ELSE IF row.res.connections > row.ceiling THEN "below-threshold"
    ELSE IF row.res.protection # "none" THEN "not-assessed"
    ELSE IF row.check = "unused-proxy" THEN "not-assessed"
    ELSE IF row.rate = Missing THEN "not-assessed"
    ELSE IF row.rate < 0 THEN "not-assessed"
    ELSE IF row.rate > 0 /\ row.rate >= row.threshold THEN "priced"
    ELSE "below-threshold"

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
      [] Scenario = "edge" -> <<BoundaryInput>>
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

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.res.kind \in ResourceKinds
         /\ input.res.connections \in {-2, Missing, 0, 2, 5, 6}
         /\ input.res.lookback \in {-2, Missing, 0, 1, 743, 744}
         /\ input.res.protection \in {"none", "deletion"}
         /\ input.res.isReader \in {"reader", "not-reader", "unknown"}
         /\ input.res.digest \in {0, 7, 11}
         /\ input.rate \in {-2, Missing, 0, Threshold - 1, Threshold, Threshold + 1, Rate, 999999}
         /\ input.ceiling = Ceiling
         /\ input.threshold = Threshold
    /\ ZeroReaderInput.res.lookback = 0
    /\ ZeroProxyInput.res.lookback = 0
    /\ ZeroConnectionReaderInput.res.connections = 0
    /\ ZeroConnectionReaderInput.res.lookback = 744
    /\ NoIntervalInput.res.lookback = Missing
    /\ NoRateInput.rate = Missing
    /\ NegativeRateInput.rate < 0
    /\ ZeroRateInput.rate = 0
    /\ UnboundRateInput.rate = 999999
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
          /\ input.res.connections <= input.ceiling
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
    /\ Classify(NoIntervalInput) = "not-assessed"
    /\ Classify(ThresholdLookbackReaderInput) = "priced"
    /\ Classify(ZeroConnectionReaderInput) = "priced"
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

HappyWitnessIsReaderThenUnpricedProxy ==
    /\ Scenario = "happy" =>
        /\ Result(ReaderInput).classification = "priced"
        /\ Result(ProxyInput).classification = "not-assessed"
        /\ Result(ProxyInput).savings = 0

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
    /\ Len(history) = 1
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Rate
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<Rate>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
