---- MODULE AssessmentWrds02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwrds02"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"idle-reader", "unused-proxy"}
ResourceKinds == {"reader", "proxy", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1
Ceiling == 5
Threshold == 100
Rate == 730000

CheckKind(check) == IF check = "idle-reader" THEN "reader" ELSE "proxy"

ReaderRes(connections, lookback, digest) ==
    [kind |-> "reader", connections |-> connections, lookback |-> lookback,
     protection |-> "none", digest |-> digest]
ProxyRes(connections, lookback, digest) ==
    [kind |-> "proxy", connections |-> connections, lookback |-> lookback,
     protection |-> "none", digest |-> digest]

ProxyRate(input) == Missing

Input(check, res, rate) ==
    [check |-> check, res |-> res, rate |-> rate, term |-> "OnDemand",
     quoteDigest |-> res.digest, quoteAmount |-> rate,
     currency |-> "USD", effective |-> TRUE,
     source |-> "aws", region |-> "us-east-1", sku |-> "RDS-SKU",
     dimension |-> "RDS-SKU.T1.Hourly", unit |-> "Hrs",
     ceiling |-> Ceiling, threshold |-> Threshold]

ReaderInput == Input("idle-reader", ReaderRes(2, 744, 7), Rate)
ProxyInput == Input("unused-proxy", ProxyRes(0, 744, 11), Rate)
ProxySharedDigestInput == Input("unused-proxy", ProxyRes(0, 744, 7), Rate)
BoundaryInput == Input("idle-reader", ReaderRes(5, 744, 7), Rate)
ActiveInput == Input("idle-reader", ReaderRes(6, 744, 7), Rate)
ZeroReaderInput == Input("idle-reader", ReaderRes(2, 0, 7), Rate)
ZeroProxyInput == Input("unused-proxy", ProxyRes(0, 0, 11), Rate)
NoIntervalInput == Input("idle-reader", ReaderRes(2, Missing, 7), Rate)
NegativeLookbackInput == Input("idle-reader", ReaderRes(2, -2, 7), Rate)
NegativeConnectionsInput == Input("idle-reader", ReaderRes(-2, 744, 7), Rate)
NoRateInput == Input("idle-reader", ReaderRes(2, 744, 7), Missing)
NegativeRateInput == Input("idle-reader", ReaderRes(2, 744, 7), -2)
ZeroRateInput == Input("idle-reader", ReaderRes(2, 744, 7), 0)
UnboundRateInput == [Input("idle-reader", ReaderRes(2, 744, 7), Rate)
    EXCEPT !.rate = 999999]
UnboundRateOutput == Classify(UnboundRateInput) = "not-assessed"
MismatchedCurrencyInput == [Input("idle-reader", ReaderRes(2, 744, 7), Rate)
    EXCEPT !.currency = "EUR"]
MismatchedDateInput == [Input("idle-reader", ReaderRes(2, 744, 7), Rate)
    EXCEPT !.effective = FALSE]
MismatchedDateOutput == Classify(MismatchedDateInput) = "not-assessed"
MismatchedResourceInput == [Input("idle-reader", ReaderRes(2, 744, 7), Rate)
    EXCEPT !.quoteDigest = 8]
MismatchedResourceOutput == Classify(MismatchedResourceInput) = "not-assessed"
MismatchedScopeInput == [Input("idle-reader", ReaderRes(2, 744, 7), Rate)
    EXCEPT !.source = "gcp"]
MismatchedScopeOutput == Classify(MismatchedScopeInput) = "not-assessed"
MismatchedUnitInput == [Input("idle-reader", ReaderRes(2, 744, 7), Rate)
    EXCEPT !.unit = "GB-Mo"]
MismatchedUnitOutput == Classify(MismatchedUnitInput) = "not-assessed"
MissingTermInput == [Input("idle-reader", ReaderRes(2, 744, 7), Rate)
    EXCEPT !.term = "Reserved"]
MissingTermOutput == Classify(MissingTermInput) = "not-assessed"
NoDigestInput == Input("idle-reader", ReaderRes(2, 744, 0), Rate)
ProtectedInput == Input("idle-reader",
    [ReaderRes(2, 744, 7) EXCEPT !.protection = "deletion"], Rate)
ForeignInput == Input("idle-reader", ProxyRes(0, 744, 11), Rate)
AllInputs == {ReaderInput, ProxyInput, ProxySharedDigestInput, BoundaryInput, ActiveInput,
              ZeroReaderInput, ZeroProxyInput, NoIntervalInput,
              NegativeLookbackInput, NegativeConnectionsInput, NoRateInput,
              NegativeRateInput, ZeroRateInput, UnboundRateInput, MismatchedCurrencyInput,
              MismatchedDateInput, MismatchedResourceInput,
              MismatchedScopeInput, MismatchedUnitInput, MissingTermInput,
              NoDigestInput, ProtectedInput,
              ForeignInput}

Eligible(input) == input.res.kind = CheckKind(input.check)
EvidencePresent(input) ==
    /\ input.res.connections >= 0
    /\ input.res.lookback >= 1
    /\ input.rate >= 0
    /\ input.res.digest >= 1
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

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF input.res.digest < 1
         THEN "not-assessed"
         ELSE IF input.res.connections < 0
                   \/ (input.res.lookback # Missing /\ input.res.lookback <= 0)
              THEN "not-assessed"
              ELSE IF input.res.connections = Missing
                   THEN "not-assessed"
                   ELSE IF input.res.lookback = Missing
                        THEN "not-assessed"
                        ELSE IF input.res.connections > input.ceiling
                             THEN "below-threshold"
                             ELSE IF input.res.protection # "none"
                                  THEN "not-assessed"
                                  ELSE IF input.res.kind = "proxy"
                                       THEN "not-assessed"
                                       ELSE IF input.quoteDigest # input.res.digest
                                            \/ input.currency # "USD"
                                            \/ ~input.effective
                                            \/ input.source # "aws"
                                            \/ input.region # "us-east-1"
                                            \/ input.sku # "RDS-SKU"
                                            \/ input.dimension # "RDS-SKU.T1.Hourly"
                                            \/ input.unit # "Hrs"
                                            \/ input.term # "OnDemand"
                                       THEN "not-assessed"
                                  ELSE IF input.rate # input.quoteAmount
                                       THEN "not-assessed"
                                       ELSE IF input.rate < 0
                                                 THEN "not-assessed"
                                                 ELSE IF input.rate > 0
                                                           /\ input.rate >= input.threshold
                                                      THEN "priced"
                                                      ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]
NoResult ==
    [classification |-> "not-eligible", savings |-> 0,
     input |-> Input("", [kind |-> "other", connections |-> 0,
                          lookback |-> 0, protection |-> "none", digest |-> 0],
                     Missing)]

\* A binding is the (check, deployed resource) pair used by project_batch.
Binding(input) == <<input.check, input.res.digest>>
DuplicateBinding(batch) ==
    \E i, j \in 1..Len(batch) :
        /\ i # j
        /\ batch[i].res.digest # 0
        /\ batch[j].res.digest # 0
        /\ Binding(batch[i]) = Binding(batch[j])

\* This is the simultaneous batch boundary; Calls below remain sequential.
BatchOutcome(batch) ==
    IF DuplicateBinding(batch)
    THEN [status |-> "duplicate-binding", results |-> <<>>]
    ELSE [status |-> "projected",
          results |-> [i \in 1..Len(batch) |-> Result(batch[i])]]

DuplicateBatch == <<ReaderInput, ReaderInput>>
DistinctCheckBatch == <<ReaderInput, ProxySharedDigestInput>>
SingleReaderBatch == <<ReaderInput>>
DuplicateBatchOutcome == BatchOutcome(DuplicateBatch)
DistinctCheckBatchOutcome == BatchOutcome(DistinctCheckBatch)
SingleReaderBatchOutcome == BatchOutcome(SingleReaderBatch)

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
PublicationDomain == {<<>>} \cup {<<n>> : n \in 0..1000}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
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
                            THEN <<result.savings>> ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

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
         /\ input.res.lookback \in {-2, Missing, 0, 1, 744}
         /\ input.res.protection \in {"none", "deletion"}
         /\ input.res.digest \in {0, 7, 11}
         /\ input.rate \in {-2, Missing, 0, Rate, 999999}
         /\ input.ceiling = Ceiling
         /\ input.threshold = Threshold
    /\ ZeroReaderInput.res.lookback = 0
    /\ ZeroProxyInput.res.lookback = 0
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
    /\ Classify(ProxyInput) = "not-assessed"
    /\ PricedSavings(ProxyInput) = 0
    /\ Classify(ActiveInput) = "below-threshold"

ThresholdEitherSide ==
    /\ \A input \in AllInputs :
         (Eligible(input) /\ EvidencePresent(input)
          /\ input.res.protection = "none"
          /\ input.res.connections <= input.ceiling =>
            (Classify(input) = "priced" <=>
                (Delta(input) > 0 /\ Delta(input) >= input.threshold))
            /\ (Classify(input) = "below-threshold" <=>
                ~(Delta(input) > 0 /\ Delta(input) >= input.threshold)))
    /\ Classify(BoundaryInput) = "priced"
    /\ Classify(ActiveInput) = "below-threshold"
    /\ Classify(ZeroRateInput) = "below-threshold"
    /\ Classify(UnboundRateInput) = "not-assessed"
    /\ PricedSavings(ActiveInput) = 0
    /\ PricedSavings(ZeroRateInput) = 0

NotAssessedHasNoSavings ==
    /\ \A input \in AllInputs :
         Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(ZeroReaderInput) = "not-assessed"
    /\ Classify(ZeroProxyInput) = "not-assessed"
    /\ Classify(NoIntervalInput) = "not-assessed"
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
    /\ (phase = "done" => Len(history) = call)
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

\* The same key may recur in different Evaluate steps; it is not suppressed.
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
         publication = <<public_result.savings>>)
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
    \* Call 3 repeats call 1's key across time, not within one batch.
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
    \* Call 7 likewise remains independent of call 5's identical binding.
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
