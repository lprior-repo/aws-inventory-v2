---- MODULE AssessmentWrds03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "conflict"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwrds03"
CurInputID == "aws-inventory-v2-aie06"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"proxy-overprovisioned", "aurora-idle"}
Kinds == {"rds-proxy", "aurora-cluster"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
MissingRate == -1
CostDomain == {MissingRate, 1, 100, 99, 1000, 5000}
Threshold == 100

CheckSource(check) == IF check = "proxy-overprovisioned" THEN "rds-proxy" ELSE "aurora-cluster"

Proxy(capacity, needed, lookback) ==
    [kind |-> "rds-proxy", capacity |-> capacity, needed |-> needed,
     connections |-> 0, lookback |-> lookback]
Aurora(connections, lookback) ==
    [kind |-> "aurora-cluster", capacity |-> 0, needed |-> 0,
     connections |-> connections, lookback |-> lookback]
ZeroEvidence ==
    [kind |-> "rds-proxy", capacity |-> MissingRate, needed |-> MissingRate,
     connections |-> MissingRate, lookback |-> MissingRate]

Costs(proxyUnitCost, clusterCost) ==
    [proxyUnit |-> [amount |-> proxyUnitCost, sourceHash |-> "proxy-source-a", skuDigest |-> "proxy-sku-a"],
     cluster |-> [amount |-> clusterCost, sourceHash |-> "cluster-source-a", skuDigest |-> "cluster-sku-a"]]
FullCosts == Costs(1000, 5000)
NoClusterCost == Costs(1000, MissingRate)
BoundaryCosts == Costs(100, 5000)
AlternateProxySourceCosts ==
    [proxyUnit |-> [amount |-> 1000, sourceHash |-> "proxy-source-b", skuDigest |-> "proxy-sku-a"],
     cluster |-> [amount |-> 5000, sourceHash |-> "cluster-source-a", skuDigest |-> "cluster-sku-a"]]
AlternateProxySkuCosts ==
    [proxyUnit |-> [amount |-> 1000, sourceHash |-> "proxy-source-a", skuDigest |-> "proxy-sku-b"],
     cluster |-> [amount |-> 5000, sourceHash |-> "cluster-source-a", skuDigest |-> "cluster-sku-a"]]

Input(check, res, costs, priceBound, partition, subject, observation, measurementBound) ==
    [check |-> check, res |-> res, costs |-> costs, priceBound |-> priceBound,
     partition |-> partition, subject |-> subject, observation |-> observation,
     measurementBound |-> measurementBound, findingBound |-> TRUE,
     threshold |-> Threshold]

ProxyInput == Input("proxy-overprovisioned", Proxy(8, 2, 720), FullCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", TRUE)
UnmatchedProxyInput == [ProxyInput EXCEPT !.findingBound = FALSE]
TamperedProxyInput == Input("proxy-overprovisioned", Proxy(40, 0, 720), FullCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", FALSE)
ProxyAlternateObservation == Input("proxy-overprovisioned", Proxy(12, 1, 720), FullCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-2", TRUE)
ProxyAlternateSource == Input("proxy-overprovisioned", Proxy(8, 2, 720), AlternateProxySourceCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", TRUE)
ProxyAlternateSku == Input("proxy-overprovisioned", Proxy(8, 2, 720), AlternateProxySkuCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", TRUE)
BoundaryInput == Input("proxy-overprovisioned", Proxy(2, 1, 720), BoundaryCosts, TRUE, "aws", "proxy-b", "proxy-b-ref", TRUE)
AuroraInput == Input("aurora-idle", Aurora(0, 720), FullCosts, TRUE, "aws", "aurora-a", "aurora-a-ref", TRUE)
NoClusterCostInput == Input("aurora-idle", Aurora(0, 720), NoClusterCost, TRUE, "aws", "aurora-b", "aurora-b-ref", TRUE)
UnboundProxyCostInput == Input("proxy-overprovisioned", Proxy(8, 2, 720), FullCosts, FALSE, "aws", "proxy-c", "proxy-c-ref", TRUE)
UnboundAuroraCostInput == Input("aurora-idle", Aurora(0, 720), FullCosts, FALSE, "aws", "aurora-c", "aurora-c-ref", TRUE)
NonAwsInput == Input("aurora-idle", Aurora(0, 720), FullCosts, TRUE, "none", "aurora-d", "aurora-d-ref", TRUE)
AuroraActiveInput == Input("aurora-idle", Aurora(42, 720), FullCosts, TRUE, "aws", "aurora-e", "aurora-e-ref", TRUE)
ProxyOnAuroraInput == Input("proxy-overprovisioned", Aurora(0, 720), FullCosts, TRUE, "aws", "cluster-a", "cluster-a-ref", TRUE)
AllInputs == {ProxyInput, UnmatchedProxyInput, TamperedProxyInput, ProxyAlternateObservation, BoundaryInput,
              AuroraInput, NoClusterCostInput,
              UnboundProxyCostInput, UnboundAuroraCostInput, NonAwsInput,
              AuroraActiveInput, ProxyOnAuroraInput, ProxyAlternateSource, ProxyAlternateSku}

CostOf(input) ==
    IF input.check = "proxy-overprovisioned"
    THEN input.costs.proxyUnit.amount
    ELSE input.costs.cluster.amount

QuoteSource(input) ==
    IF input.check = "proxy-overprovisioned"
    THEN input.costs.proxyUnit.sourceHash
    ELSE input.costs.cluster.sourceHash

QuoteSku(input) ==
    IF input.check = "proxy-overprovisioned"
    THEN input.costs.proxyUnit.skuDigest
    ELSE input.costs.cluster.skuDigest

Eligible(input) == input.res.kind = CheckSource(input.check)
SignalPresent(input) ==
    IF input.check = "proxy-overprovisioned"
    THEN /\ input.res.capacity # MissingRate
         /\ input.res.needed # MissingRate
         /\ input.res.lookback # MissingRate
    ELSE /\ input.res.connections # MissingRate
         /\ input.res.lookback # MissingRate
CostPresent(input) == (CostOf(input) # MissingRate) /\ input.priceBound
\* No current model input represents a complete per-instance cluster quote.
PriceCanPublish(input) ==
    CostPresent(input) /\ input.partition = "aws"
        /\ input.check = "proxy-overprovisioned"

\* Observed need may not exceed provisioned capacity.
QuantitiesValid(input) ==
    input.res.capacity = MissingRate \/ input.res.needed = MissingRate
        \/ input.res.needed <= input.res.capacity

\* Proxy savings = (provisioned - needed) * monthly cost per unit.
\* Aurora cluster-month pricing is unmodeled: one instance-hour rate cannot
\* establish complete member-by-member cluster pricing scope.
Delta(input) ==
    IF input.check = "proxy-overprovisioned"
    THEN (input.res.capacity - input.res.needed) * input.costs.proxyUnit.amount
    ELSE 0

Classify(input) ==
    IF ~input.measurementBound
    THEN "not-assessed"
    ELSE IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF ~QuantitiesValid(input)
    THEN "not-assessed"
    ELSE IF ~SignalPresent(input)
              THEN "not-assessed"
              ELSE IF /\ input.check = "aurora-idle"
                        /\ input.res.connections > 0
                   THEN "below-threshold"
                   ELSE IF ~PriceCanPublish(input)
                        THEN "not-assessed"
                        ELSE IF Delta(input) >= input.threshold
                             THEN "priced"
                             ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0

ClassifyBound(input) ==
    IF input.measurementBound THEN Classify(input) ELSE "not-assessed"

ConsumerClassify(input) ==
    IF input.findingBound THEN ClassifyBound(input) ELSE "invalid-binding"

CoreResult(input) ==
    [classification |-> ClassifyBound(input),
     savings |-> IF ClassifyBound(input) = "priced" THEN Delta(input) ELSE 0,
     reason |-> "none",
     input |-> input]

\* The deployed consumer joins the complete observation to a current finding
\* before allowing the core classification into public savings output.
ConsumerResult(input) ==
    IF input.findingBound
    THEN CoreResult(input)
    ELSE [classification |-> "not-assessed", savings |-> 0,
          reason |-> "invalid-binding", input |-> input]

Result(input) == CoreResult(input)

SubjectCheckKey(input) == <<input.subject, input.check>>

InputConflict(first, later) ==
    SubjectCheckKey(first) = SubjectCheckKey(later)
        /\ first.measurementBound
        /\ later.measurementBound
        /\ (first.observation # later.observation \/ first.res # later.res
            \/ CostOf(first) # CostOf(later)
            \/ QuoteSource(first) # QuoteSource(later)
            \/ QuoteSku(first) # QuoteSku(later)
             \/ first.priceBound # later.priceBound
             \/ first.partition # later.partition
             \/ first.findingBound # later.findingBound)

ConsumerModelAssessment(calls) ==
    LET latestIndex(key) == CHOOSE index \in 1..Len(calls) :
            SubjectCheckKey(calls[index]) = key
        keys == {SubjectCheckKey(calls[index]) : index \in 1..Len(calls)}
        HasConflict(key) ==
            \E earlier \in 1..(Len(calls) - 1), later \in (earlier + 1)..Len(calls) :
                /\ SubjectCheckKey(calls[earlier]) = key
                /\ InputConflict(calls[earlier], calls[later])
    IN {IF HasConflict(key)
        THEN [classification |-> "not-assessed", savings |-> 0,
              reason |-> "invalid-binding", input |-> calls[latestIndex(key)]]
        ELSE ConsumerResult(calls[latestIndex(key)])
        : key \in keys}

CoreModelAssessment(calls) ==
    LET latestIndex(key) == CHOOSE index \in 1..Len(calls) :
            SubjectCheckKey(calls[index]) = key
        keys == {SubjectCheckKey(calls[index]) : index \in 1..Len(calls)}
        HasConflict(key) ==
            \E earlier \in 1..(Len(calls) - 1), later \in (earlier + 1)..Len(calls) :
                /\ SubjectCheckKey(calls[earlier]) = key
                /\ InputConflict(calls[earlier], calls[later])
    IN {IF HasConflict(key)
        THEN [classification |-> "not-assessed", savings |-> 0,
              reason |-> "invalid-binding", input |-> calls[latestIndex(key)]]
        ELSE CoreResult(calls[latestIndex(key)])
        : key \in keys}


BoundScenarioInput ==
    [check |-> "proxy-overprovisioned", res |-> Proxy(40, 0, 720),
     costs |-> FullCosts, priceBound |-> TRUE, partition |-> "aws",
     subject |-> "proxy-z", observation |-> "proxy-z-ref", measurementBound |-> FALSE,
     findingBound |-> TRUE, threshold |-> Threshold]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     reason |-> "none",
     input |-> Input("", ZeroEvidence, Costs(MissingRate, MissingRate), FALSE, "none", "", "", FALSE)]

Calls ==
    CASE Scenario = "happy" -> <<ProxyInput, AuroraInput, ProxyInput, AuroraInput>>
      [] Scenario = "failure" -> <<ProxyInput, AuroraInput, TamperedProxyInput,
                                      UnboundProxyCostInput, ProxyInput, AuroraActiveInput,
                                      UnmatchedProxyInput, ProxyInput>>
      [] Scenario = "edge" -> <<BoundaryInput>>
      [] Scenario = "conflict" -> <<ProxyInput, ProxyAlternateSource, ProxyAlternateSku>>
CallLimit == IF Scenario = "conflict" THEN 1 ELSE Len(Calls)

BatchInput == [observations |-> Calls]
BatchResult ==
    CHOOSE result \in ConsumerModelAssessment(BatchInput.observations) : TRUE
CoreBatchResult ==
    CHOOSE result \in CoreModelAssessment(BatchInput.observations) : TRUE
ResultDomain == {NoResult, BatchResult, CoreBatchResult}
    \cup {Result(i) : i \in AllInputs}
    \cup {ConsumerResult(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ Scenario # "conflict"
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET core == CoreResult(Calls[call])
           consumed == ConsumerResult(Calls[call])
       IN /\ public_result' = core
          /\ consumer_result' = consumed
          /\ history' = Append(history, consumed)
          /\ publication' = IF consumed.classification = "priced"
                            THEN <<consumed.savings>>
                            ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

EvaluateConflictBatch ==
    /\ Scenario = "conflict"
    /\ phase = "ready"
    /\ call = 1
    /\ LET result == BatchResult
           core == CoreBatchResult
       IN /\ public_result' = core
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>>
                            ELSE <<>>
    /\ phase' = "done"
    /\ call' = CallLimit

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ EvaluateConflictBatch \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ \A input \in AllInputs : input.findingBound \in BOOLEAN
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = IF Scenario = "conflict" THEN 2 ELSE CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..100000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.res.kind \in Kinds
         /\ input.res.capacity \in {MissingRate} \cup 0..100
         /\ input.res.needed \in {MissingRate} \cup 0..100
         /\ input.res.connections \in {MissingRate} \cup 0..100
         /\ input.res.lookback \in {MissingRate} \cup 0..1000
         /\ input.costs.proxyUnit.amount \in CostDomain
         /\ input.costs.cluster.amount \in CostDomain
         /\ input.costs.proxyUnit.sourceHash \in {"proxy-source-a", "proxy-source-b", "cluster-source-a"}
         /\ input.costs.proxyUnit.skuDigest \in {"proxy-sku-a", "proxy-sku-b", "cluster-sku-a"}
         /\ input.costs.cluster.sourceHash \in {"proxy-source-a", "proxy-source-b", "cluster-source-a"}
         /\ input.costs.cluster.skuDigest \in {"proxy-sku-a", "proxy-sku-b", "cluster-sku-a"}
         /\ input.priceBound \in BOOLEAN
         /\ input.measurementBound \in BOOLEAN
         /\ input.partition \in {"aws", "none"}
         /\ input.threshold = Threshold

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(ProxyOnAuroraInput) = "not-eligible"
    /\ Classify(ProxyInput) = "priced"
    /\ Classify(AuroraInput) = "not-assessed"

\* Only fully evidenced proxy inputs with a modeled price scope participate in
\* scalar delta-threshold comparison; Aurora cluster pricing remains unpriced.
Decides(input) ==
    Eligible(input) /\ input.measurementBound /\ QuantitiesValid(input)
        /\ PriceCanPublish(input) /\ SignalPresent(input)
        /\ ~(/\ input.check = "aurora-idle" /\ input.res.connections > 0)

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Decides(input) =>
            (Classify(input) = "priced" <=> Delta(input) >= input.threshold)
            /\ (Classify(input) = "below-threshold" <=> Delta(input) < input.threshold))
    /\ Delta(ProxyInput) = 6000
    /\ Delta(UnboundProxyCostInput) = 6000
    /\ Delta(BoundaryInput) = 100
    /\ Classify(BoundaryInput) = "priced"

CallerMeasurementsRequireFindingBinding ==
    ClassifyBound(TamperedProxyInput) = "not-assessed"
    /\ Result(TamperedProxyInput).classification = "not-assessed"
    /\ Result(TamperedProxyInput).savings = 0

OneResultPerSubjectCheck ==
    Scenario = "conflict"
    => /\ phase = "done"
       /\ Len(history) = 1
       /\ Cardinality({SubjectCheckKey(history[index].input)
                         : index \in 1..Len(history)}) = 1
       /\ Cardinality({SubjectCheckKey(input) : input \in Calls}) = 1
       /\ history[1] = BatchResult

ConflictingCurrentObservationsFailClosed ==
    Scenario = "conflict"
    => /\ CostOf(ProxyInput) = CostOf(ProxyAlternateSource)
       /\ QuoteSource(ProxyInput) # QuoteSource(ProxyAlternateSource)
       /\ QuoteSku(ProxyInput) = QuoteSku(ProxyAlternateSource)
       /\ InputConflict(ProxyInput, ProxyAlternateSource)
       /\ CostOf(ProxyInput) = CostOf(ProxyAlternateSku)
       /\ QuoteSource(ProxyInput) = QuoteSource(ProxyAlternateSku)
       /\ QuoteSku(ProxyInput) # QuoteSku(ProxyAlternateSku)
       /\ InputConflict(ProxyInput, ProxyAlternateSku)
       /\ (phase = "ready" => public_result = NoResult /\ publication = <<>>)
       /\ (phase = "done" =>
             /\ public_result.classification = "not-assessed"
             /\ public_result.savings = 0
             /\ public_result.input.subject = ProxyInput.subject
             /\ public_result.input.check = ProxyInput.check
             /\ consumer_result = public_result
             /\ publication = <<>>)

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(AuroraInput) = "not-assessed"
    /\ PricedSavings(AuroraInput) = 0
    /\ Classify(NoClusterCostInput) = "not-assessed"
    /\ PricedSavings(NoClusterCostInput) = 0
    /\ Classify(UnboundProxyCostInput) = "not-assessed"
    /\ PricedSavings(UnboundProxyCostInput) = 0
    /\ Classify(UnboundAuroraCostInput) = "not-assessed"
    /\ PricedSavings(UnboundAuroraCostInput) = 0
    /\ Classify(NonAwsInput) = "not-assessed"
    /\ PricedSavings(NonAwsInput) = 0
    /\ (UnboundProxyCostInput.priceBound = FALSE)
    /\ (UnboundAuroraCostInput.priceBound = FALSE)
    /\ (ProxyInput.priceBound = TRUE)
    /\ ConsumerResult(UnmatchedProxyInput).classification = "not-assessed"
    /\ ConsumerResult(UnmatchedProxyInput).reason = "invalid-binding"
    /\ ConsumerResult(UnmatchedProxyInput).savings = 0

ActiveCounterexampleNeverPrices ==
    Classify(AuroraActiveInput) = "below-threshold"
    /\ PricedSavings(AuroraActiveInput) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = IF Scenario = "conflict" THEN 1 ELSE call)
    /\ (Scenario = "conflict" =>
          /\ (phase = "ready" => public_result = NoResult)
          /\ (phase = "done" => history = <<BatchResult>>
              /\ public_result = CoreBatchResult))
    /\ (Scenario # "conflict" =>
          \A i \in 1..Len(history) : history[i] = ConsumerResult(Calls[i]))
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Scenario # "conflict" =>
          /\ (phase = "ready" /\ call = 1 =>
                public_result = NoResult /\ consumer_result = NoResult)
          /\ (Len(history) > 0 =>
                consumer_result = ConsumerResult(Calls[Len(history)])))
    /\ (Scenario = "conflict" =>
          /\ (phase = "ready" => consumer_result = NoResult)
          /\ (phase = "done" =>
                consumer_result.classification = "not-assessed"
                /\ consumer_result.reason = "invalid-binding"
                /\ public_result.classification = "not-assessed"))

NoUnverifiedPublication ==
    /\ \A input \in AllInputs :
         ((input.priceBound = FALSE \/ input.partition # "aws"
             \/ input.measurementBound = FALSE) =>
             Classify(input) # "priced" /\ PricedSavings(input) = 0)
    /\ \A input \in AllInputs :
         ~input.findingBound =>
             ConsumerResult(input).classification = "not-assessed"
             /\ ConsumerResult(input).reason = "invalid-binding"
             /\ ConsumerResult(input).savings = 0
    /\ (consumer_result.classification = "not-assessed" => publication = <<>>)
    /\ (consumer_result.classification = "not-eligible" => publication = <<>>)
    /\ (consumer_result.classification = "priced" => publication = <<consumer_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

ExactUnmatchedProxyFailsClosed ==
    /\ ProxyInput.res.capacity = 8
    /\ ProxyInput.res.needed = 2
    /\ ProxyInput.res.lookback = 720
    /\ CostOf(ProxyInput) = 1000
    /\ Classify(UnmatchedProxyInput) = "priced"
    /\ Delta(UnmatchedProxyInput) = 6000
    /\ ConsumerResult(UnmatchedProxyInput).classification = "not-assessed"
    /\ ConsumerClassify(UnmatchedProxyInput) = "invalid-binding"
    /\ ConsumerResult(UnmatchedProxyInput).reason = "invalid-binding"
    /\ ConsumerResult(UnmatchedProxyInput).savings = 0
    /\ (consumer_result = ConsumerResult(UnmatchedProxyInput) => publication = <<>>)

\* Publication tracks the consuming-boundary result; a rejected or
\* below-threshold result clears any previous amount rather than leaving it stale.
NoStaleResultAfterFailure ==
    /\ publication = IF consumer_result.classification = "priced"
                     THEN <<consumer_result.savings>>
                     ELSE <<>>

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(ProxyInput)
    /\ history[2] = Result(AuroraInput)
    /\ history[3] = Result(ProxyInput)
    /\ history[4] = Result(AuroraInput)
    /\ history[1] = history[3]
    /\ history[2] = history[4]
    /\ history[1].classification = "priced"
    /\ history[1].savings = 6000
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ ExactUnmatchedProxyFailsClosed
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 8
    /\ history[1] = Result(ProxyInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 6000
    /\ history[2] = Result(AuroraInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(TamperedProxyInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(UnboundProxyCostInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(ProxyInput)
    /\ history[5].input.priceBound = TRUE
    /\ history[5].classification = "priced"
    /\ history[5].savings = 6000
    /\ history[6] = Result(AuroraActiveInput)
    /\ history[6].classification = "below-threshold"
    /\ history[6].savings = 0
    /\ history[7] = ConsumerResult(UnmatchedProxyInput)
    /\ history[7].classification = "not-assessed"
    /\ ConsumerClassify(UnmatchedProxyInput) = "invalid-binding"
    /\ history[7].reason = "invalid-binding"
    /\ history[7].savings = 0
    /\ history[8] = ConsumerResult(ProxyInput)
    /\ history[8].classification = "priced"
    /\ history[8].savings = 6000
    /\ publication = <<6000>>
    /\ public_result = Result(ProxyInput)
    /\ consumer_result = history[8]

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ Delta(BoundaryInput) = Threshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<100>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
