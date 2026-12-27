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
CostDomain == {MissingRate, 0, 1, 99, 100, 1000, 5000}
QuantityDomain == {MissingRate} \cup 0..100
Threshold == 0
ThresholdDomain == {Threshold}

CheckSource(check) == IF check = "proxy-overprovisioned" THEN "rds-proxy" ELSE "aurora-cluster"

Proxy(capacity, needed, p95, lookback) ==
    [kind |-> "rds-proxy", capacity |-> capacity, needed |-> needed,
     p95 |-> p95, connections |-> 0, queries |-> MissingRate,
     running |-> FALSE, standby |-> FALSE, lookback |-> lookback,
     deletionProtectionPresent |-> TRUE, deletionProtection |-> FALSE, backupRetention |-> 7,
     retentionPresent |-> TRUE]
Aurora(connections, queries, running, standby, lookback) ==
    [kind |-> "aurora-cluster", capacity |-> 0, needed |-> 0,
     p95 |-> MissingRate, connections |-> connections, queries |-> queries,
     running |-> running, standby |-> standby, lookback |-> lookback,
     deletionProtectionPresent |-> TRUE, deletionProtection |-> FALSE, backupRetention |-> 7,
     retentionPresent |-> TRUE]
ZeroEvidence ==
    [kind |-> "rds-proxy", capacity |-> MissingRate, needed |-> MissingRate,
     p95 |-> MissingRate, connections |-> MissingRate, queries |-> MissingRate,
     running |-> FALSE, standby |-> FALSE, lookback |-> MissingRate,
     deletionProtectionPresent |-> TRUE, deletionProtection |-> FALSE, backupRetention |-> 7,
     retentionPresent |-> TRUE]

Costs(proxyUnitCost, clusterCost) ==
    [proxyUnit |-> [amount |-> proxyUnitCost, sourceHash |-> "proxy-source-a", skuDigest |-> "proxy-sku-a"],
     cluster |-> [amount |-> clusterCost, sourceHash |-> "cluster-source-a", skuDigest |-> "cluster-sku-a"]]
FullCosts == Costs(1000, 5000)
NoClusterCost == Costs(1000, MissingRate)
BoundaryCosts == Costs(1, 5000)
AlternateProxySourceCosts ==
    [proxyUnit |-> [amount |-> 1000, sourceHash |-> "proxy-source-b", skuDigest |-> "proxy-sku-a"],
     cluster |-> [amount |-> 5000, sourceHash |-> "cluster-source-a", skuDigest |-> "cluster-sku-a"]]
AlternateProxySkuCosts ==
    [proxyUnit |-> [amount |-> 1000, sourceHash |-> "proxy-source-a", skuDigest |-> "proxy-sku-b"],
     cluster |-> [amount |-> 5000, sourceHash |-> "cluster-source-a", skuDigest |-> "cluster-sku-a"]]

Input(check, res, costs, priceBound, partition, subject, observation, measurementBound) ==
    [check |-> check, res |-> res, costs |-> costs, priceBound |-> priceBound,
     partition |-> partition, subject |-> subject, observation |-> observation,
     measurementBound |-> measurementBound, measurementFingerprint |-> res,
     findingFingerprint |-> res, findingBound |-> TRUE, threshold |-> Threshold]

ProxyInput == Input("proxy-overprovisioned", Proxy(100, 94, 25, 720), FullCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", TRUE)
UnmatchedProxyInput == [ProxyInput EXCEPT !.findingBound = FALSE]
TamperedProxyInput == [Input("proxy-overprovisioned", Proxy(40, 0, 25, 720), FullCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", TRUE) EXCEPT !.findingFingerprint = Proxy(100, 94, 25, 720)]
ProxyAlternateObservation == Input("proxy-overprovisioned", Proxy(100, 84, 25, 720), FullCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-2", TRUE)
ProxyAlternateSource == Input("proxy-overprovisioned", Proxy(100, 94, 25, 720), AlternateProxySourceCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", TRUE)
ProxyAlternateSku == Input("proxy-overprovisioned", Proxy(100, 94, 25, 720), AlternateProxySkuCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", TRUE)
BoundaryInput == Input("proxy-overprovisioned", Proxy(100, 99, 25, 720), BoundaryCosts, TRUE, "aws", "proxy-b", "proxy-b-ref", TRUE)
BelowBoundaryInput == Input("proxy-overprovisioned", Proxy(100, 99, 25, 720), Costs(0, 5000), TRUE, "aws", "proxy-below", "proxy-below-ref", TRUE)
MissingProxyNeedInput == Input("proxy-overprovisioned", Proxy(100, MissingRate, 25, 720), FullCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", TRUE)
ShortLookbackProxyInput == Input("proxy-overprovisioned", Proxy(100, 94, 25, 719), FullCosts, TRUE, "aws", "proxy-a", "proxy-a-ref-1", TRUE)
HighP95ProxyInput == Input("proxy-overprovisioned", Proxy(100, 0, 26, 720), FullCosts, TRUE, "aws", "proxy-high-demand", "proxy-high-demand-ref", TRUE)
MissingP95ProxyInput == Input("proxy-overprovisioned", Proxy(100, 0, MissingRate, 720), FullCosts, TRUE, "aws", "proxy-missing-p95", "proxy-missing-p95-ref", TRUE)
AuroraInput == Input("aurora-idle", Aurora(0, 0, TRUE, FALSE, 720), FullCosts, TRUE, "aws", "aurora-a", "aurora-a-ref", TRUE)
NoClusterCostInput == Input("aurora-idle", Aurora(0, 0, TRUE, FALSE, 720), NoClusterCost, TRUE, "aws", "aurora-b", "aurora-b-ref", TRUE)
UnboundProxyCostInput == Input("proxy-overprovisioned", Proxy(100, 94, 25, 720), FullCosts, FALSE, "aws", "proxy-c", "proxy-c-ref", TRUE)
UnboundAuroraCostInput == Input("aurora-idle", Aurora(0, 0, TRUE, FALSE, 720), FullCosts, FALSE, "aws", "aurora-c", "aurora-c-ref", TRUE)
NonAwsInput == Input("aurora-idle", Aurora(0, 0, TRUE, FALSE, 720), FullCosts, TRUE, "none", "aurora-d", "aurora-d-ref", TRUE)
AuroraActiveInput == Input("aurora-idle", Aurora(42, 1, TRUE, FALSE, 720), FullCosts, TRUE, "aws", "aurora-e", "aurora-e-ref", TRUE)
AuroraActiveMissingCostInput == Input("aurora-idle", Aurora(42, 1, TRUE, FALSE, 720), NoClusterCost, TRUE, "aws", "aurora-f", "aurora-f-ref", TRUE)
ProxyOnAuroraInput == Input("proxy-overprovisioned", Aurora(0, 0, TRUE, FALSE, 720), FullCosts, TRUE, "aws", "cluster-a", "cluster-a-ref", TRUE)
ProtectedProxyEvidence == [ProxyInput.res EXCEPT !.deletionProtection = TRUE]
RetentionProtectedAuroraEvidence == [AuroraInput.res EXCEPT !.backupRetention = 30]
UnknownProtectionProxyEvidence == [ProxyInput.res EXCEPT !.deletionProtectionPresent = FALSE]
UnknownRetentionProxyEvidence == [ProxyInput.res EXCEPT !.retentionPresent = FALSE]
UnknownProtectionAndRetentionProxyEvidence ==
    [ProxyInput.res EXCEPT !.deletionProtectionPresent = FALSE, !.retentionPresent = FALSE]
ProtectedProxyInput ==
    [ProxyInput EXCEPT !.res = ProtectedProxyEvidence, !.measurementFingerprint = ProtectedProxyEvidence, !.findingFingerprint = ProtectedProxyEvidence]
RetentionProtectedAuroraInput ==
    [AuroraInput EXCEPT !.res = RetentionProtectedAuroraEvidence, !.measurementFingerprint = RetentionProtectedAuroraEvidence, !.findingFingerprint = RetentionProtectedAuroraEvidence]
UnknownProtectionProxyInput ==
    [ProxyInput EXCEPT !.res = UnknownProtectionProxyEvidence, !.measurementFingerprint = UnknownProtectionProxyEvidence, !.findingFingerprint = UnknownProtectionProxyEvidence]
UnknownRetentionProxyInput ==
    [ProxyInput EXCEPT !.res = UnknownRetentionProxyEvidence, !.measurementFingerprint = UnknownRetentionProxyEvidence, !.findingFingerprint = UnknownRetentionProxyEvidence]
UnknownProtectionAndRetentionProxyInput ==
    [ProxyInput EXCEPT !.res = UnknownProtectionAndRetentionProxyEvidence, !.measurementFingerprint = UnknownProtectionAndRetentionProxyEvidence, !.findingFingerprint = UnknownProtectionAndRetentionProxyEvidence]
AllInputs == {ProxyInput, UnmatchedProxyInput, TamperedProxyInput, ProxyAlternateObservation, BoundaryInput, BelowBoundaryInput,
              MissingProxyNeedInput, ShortLookbackProxyInput, HighP95ProxyInput, MissingP95ProxyInput,
              AuroraInput, NoClusterCostInput,
              UnboundProxyCostInput, UnboundAuroraCostInput, NonAwsInput,
              AuroraActiveInput, AuroraActiveMissingCostInput, ProxyOnAuroraInput, ProxyAlternateSource, ProxyAlternateSku,
              ProtectedProxyInput, RetentionProtectedAuroraInput, UnknownProtectionProxyInput,
              UnknownRetentionProxyInput, UnknownProtectionAndRetentionProxyInput}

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
EvidenceQuantitiesValid(input) ==
    /\ (input.res.capacity = MissingRate \/ input.res.capacity >= 0)
    /\ (input.res.needed = MissingRate \/ input.res.needed >= 0)
    /\ (input.res.p95 = MissingRate \/ input.res.p95 >= 0)
    /\ (input.res.connections = MissingRate \/ input.res.connections >= 0)
    /\ (input.res.queries = MissingRate \/ input.res.queries >= 0)
    /\ (input.res.lookback = MissingRate \/ input.res.lookback >= 0)
    /\ (input.res.backupRetention = MissingRate \/ input.res.backupRetention >= 0)
    /\ (input.check # "proxy-overprovisioned" \/ input.res.capacity = MissingRate
        \/ input.res.needed = MissingRate \/ input.res.needed <= input.res.capacity)

SignalPresent(input) ==
    IF input.check = "proxy-overprovisioned"
    THEN /\ input.res.capacity # MissingRate
         /\ input.res.needed # MissingRate
         /\ input.res.lookback # MissingRate
         /\ input.res.lookback >= 720
         /\ input.res.p95 # MissingRate
    ELSE /\ input.res.connections # MissingRate
         /\ input.res.queries # MissingRate
         /\ input.res.running = TRUE
         /\ input.res.standby = FALSE
         /\ input.res.lookback # MissingRate
         /\ input.res.lookback >= 720
CostPresent(input) == (CostOf(input) # MissingRate) /\ input.priceBound
ProtectionBlocks(input) ==
    IF input.res.deletionProtectionPresent = FALSE
    THEN TRUE
    ELSE IF input.res.deletionProtection = TRUE
         THEN TRUE
         ELSE IF ~input.res.retentionPresent
              THEN TRUE
              ELSE input.res.backupRetention >= 30
PriceCanPublish(input) ==
    CostPresent(input) /\ input.partition = "aws"
        /\ input.check = "proxy-overprovisioned"

QuantitiesValid(input) ==
    EvidenceQuantitiesValid(input)

Delta(input) ==
    IF input.check = "proxy-overprovisioned"
    THEN (input.res.capacity - input.res.needed) * input.costs.proxyUnit.amount
    ELSE 0

SavingsMeetsThreshold(input) == Delta(input) > 0

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF ~QuantitiesValid(input)
    THEN "not-assessed"
    ELSE IF ProtectionBlocks(input)
    THEN "not-assessed"
    ELSE IF ~CostPresent(input)
    THEN "not-assessed"
    ELSE IF ~SignalPresent(input)
    THEN "not-assessed"
    ELSE IF input.check = "aurora-idle"
    THEN IF input.res.connections > 0 \/ input.res.queries > 0
         THEN "below-threshold"
         ELSE "not-assessed"
    ELSE IF input.res.p95 * 4 > input.res.capacity
                        THEN "below-threshold"
                        ELSE IF ~PriceCanPublish(input)
                             THEN "not-assessed"
                             ELSE IF SavingsMeetsThreshold(input)
                                  THEN "priced"
                                  ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0

ObservationBindingValid(input) ==
    input.measurementBound
        /\ input.measurementFingerprint = input.findingFingerprint
ClassifyBound(input) ==
    IF ObservationBindingValid(input) THEN Classify(input) ELSE "not-assessed"

ConsumerClassify(input) ==
    IF input.findingBound THEN ClassifyBound(input) ELSE "not-assessed"

Result(input) ==
    IF ~input.findingBound \/ ~ObservationBindingValid(input)
    THEN [classification |-> "not-assessed", savings |-> 0,
          reason |-> "invalid-binding", input |-> input]
    ELSE [classification |-> Classify(input),
          savings |-> IF Classify(input) = "priced" THEN Delta(input) ELSE 0,
          reason |-> "none", input |-> input]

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
            \/ first.partition # later.partition)

ModelAssessment(calls) ==
    LET keys == {SubjectCheckKey(calls[index]) : index \in 1..Len(calls)}
        latestInput(key) ==
            LET lastIndex == CHOOSE index \in 1..Len(calls) :
                /\ SubjectCheckKey(calls[index]) = key
                /\ \A later \in (index + 1)..Len(calls) :
                    SubjectCheckKey(calls[later]) # key
            IN calls[lastIndex]
        HasConflict(key) ==
            \E i \in 1..Len(calls) :
                \E j \in 1..Len(calls) :
                    /\ i < j
                    /\ SubjectCheckKey(calls[i]) = key
                    /\ InputConflict(calls[i], calls[j])
    IN {IF HasConflict(key)
        THEN [classification |-> "not-assessed", savings |-> 0,
              input |-> latestInput(key)]
        ELSE Result(latestInput(key))
        : key \in keys}


BoundScenarioInput ==
    [check |-> "proxy-overprovisioned", res |-> Proxy(40, 0, 25, 720),
     costs |-> FullCosts, priceBound |-> TRUE, partition |-> "aws",
     subject |-> "proxy-z", observation |-> "proxy-z-ref", measurementBound |-> FALSE,
     findingBound |-> TRUE, threshold |-> Threshold]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     reason |-> "none",
     input |-> Input("proxy-overprovisioned", ZeroEvidence, FullCosts, FALSE, "none", "no-subject", "no-observation", FALSE)]

Calls ==
    CASE Scenario = "happy" -> <<ProxyInput, AuroraInput, ProxyInput, AuroraInput>>
      [] Scenario = "failure" -> <<ProxyInput, MissingProxyNeedInput,
                                      ShortLookbackProxyInput, UnboundProxyCostInput,
                                      ProxyInput, TamperedProxyInput, ProxyInput,
                                      AuroraInput, AuroraActiveInput,
                                      UnmatchedProxyInput, ProxyInput>>
      [] Scenario = "edge" -> <<BoundaryInput>>
      [] Scenario = "conflict" -> <<ProxyInput, ProxyAlternateSource, ProxyAlternateSku>>
CallLimit == Len(Calls)

BatchInput == [observations |-> Calls]
BatchResult ==
    CHOOSE result \in ModelAssessment(BatchInput.observations) : TRUE
ResultDomain == {NoResult, BatchResult} \cup {Result(i) : i \in AllInputs}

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
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>>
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
       IN /\ public_result' = result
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
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ call \in 1..CallLimit
    /\ public_result \in ResultDomain \cup {NoResult}
    /\ consumer_result \in ResultDomain \cup {NoResult}
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..100000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.res.kind \in Kinds
         /\ input.res.capacity \in QuantityDomain
         /\ input.res.needed \in QuantityDomain
         /\ input.res.p95 \in QuantityDomain
         /\ input.res.queries \in QuantityDomain
         /\ input.res.running \in {TRUE, FALSE}
         /\ input.res.standby \in {TRUE, FALSE}
         /\ input.res.connections \in QuantityDomain
         /\ input.res.lookback \in {MissingRate} \cup 0..1000
         /\ input.res.deletionProtectionPresent \in BOOLEAN
         /\ input.res.deletionProtection \in BOOLEAN
         /\ input.res.backupRetention \in {MissingRate} \cup 0..100
         /\ input.res.retentionPresent \in BOOLEAN
         /\ input.costs.proxyUnit.amount \in CostDomain
         /\ input.costs.cluster.amount \in CostDomain
         /\ input.costs.proxyUnit.sourceHash \in {"proxy-source-a", "proxy-source-b", "cluster-source-a"}
         /\ input.costs.proxyUnit.skuDigest \in {"proxy-sku-a", "proxy-sku-b", "cluster-sku-a"}
         /\ input.costs.cluster.sourceHash \in {"proxy-source-a", "proxy-source-b", "cluster-source-a"}
         /\ input.costs.cluster.skuDigest \in {"proxy-sku-a", "proxy-sku-b", "cluster-sku-a"}
         /\ input.priceBound \in BOOLEAN
         /\ input.measurementBound \in BOOLEAN
         /\ input.measurementFingerprint \in {input.res}
         /\ input.findingFingerprint \in {input.res, Proxy(100, 94, 25, 720)}
         /\ input.findingBound \in BOOLEAN
         /\ input.partition \in {"aws", "none"}
         /\ input.threshold \in ThresholdDomain

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(ProxyOnAuroraInput) = "not-eligible"
    /\ Classify(ProxyInput) = "priced"
    /\ Classify(AuroraInput) = "not-assessed"
    /\ Classify(ProtectedProxyInput) = "not-assessed"
    /\ Classify(RetentionProtectedAuroraInput) = "not-assessed"
    /\ Classify(UnknownProtectionProxyInput) = "not-assessed"
    /\ Classify(UnknownRetentionProxyInput) = "not-assessed"
    /\ Classify(AuroraActiveInput) = "below-threshold"
    /\ Classify(AuroraActiveMissingCostInput) = "not-assessed"
    /\ Classify(HighP95ProxyInput) = "below-threshold"
    /\ Classify(MissingP95ProxyInput) = "not-assessed"
    /\ Classify(AuroraInput) = "not-assessed"
    /\ Classify(UnknownProtectionAndRetentionProxyInput) = "not-assessed"
    /\ Result(UnknownProtectionProxyInput).classification = "not-assessed"
    /\ Result(UnknownProtectionProxyInput).savings = 0
    /\ Result(UnknownRetentionProxyInput).classification = "not-assessed"
    /\ Result(UnknownRetentionProxyInput).savings = 0
    /\ Result(UnknownProtectionAndRetentionProxyInput).classification = "not-assessed"
    /\ Result(UnknownProtectionAndRetentionProxyInput).savings = 0

Decides(input) ==
    Eligible(input) /\ ObservationBindingValid(input) /\ QuantitiesValid(input)
        /\ PriceCanPublish(input) /\ SignalPresent(input)
        /\ ~ProtectionBlocks(input)
        /\ IF input.check = "proxy-overprovisioned" THEN input.res.p95 * 4 <= input.res.capacity ELSE TRUE
        /\ ~( /\ input.check = "aurora-idle" /\ input.res.connections > 0)

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Decides(input) =>
            (Classify(input) = "priced" <=> SavingsMeetsThreshold(input))
            /\ (Classify(input) = "below-threshold" <=> ~SavingsMeetsThreshold(input)))
    /\ Delta(ProxyInput) = 6000
    /\ Delta(UnboundProxyCostInput) = 6000
    /\ Delta(BoundaryInput) = 1
    /\ Classify(BoundaryInput) = "priced"
    /\ Delta(BelowBoundaryInput) = 0
    /\ Classify(BelowBoundaryInput) = "below-threshold"
    /\ Delta(HighP95ProxyInput) = 100000
    /\ Classify(HighP95ProxyInput) = "below-threshold"
    /\ Result(BelowBoundaryInput).classification = "below-threshold"
    /\ Result(BelowBoundaryInput).savings = 0

ExactUnmatchedProxyFailsClosed ==
    /\ ProxyInput.res.capacity = 100
    /\ ProxyInput.res.needed = 94
    /\ ProxyInput.res.p95 = 25
    /\ ProxyInput.res.lookback = 720
    /\ CostOf(ProxyInput) = 1000
    /\ Delta(UnmatchedProxyInput) = 6000
    /\ ConsumerClassify(UnmatchedProxyInput) = "not-assessed"
    /\ Result(UnmatchedProxyInput).classification = "not-assessed"
    /\ Result(UnmatchedProxyInput).reason = "invalid-binding"
    /\ Result(UnmatchedProxyInput).savings = 0

CallerMeasurementsRequireFindingBinding ==
    /\ ExactUnmatchedProxyFailsClosed
    /\ ObservationBindingValid(TamperedProxyInput) = FALSE
    /\ Result(TamperedProxyInput).classification = "not-assessed"
    /\ Result(TamperedProxyInput).reason = "invalid-binding"
    /\ Result(TamperedProxyInput).savings = 0

ProtectionBlocksAssessmentAndPublication ==
    /\ Classify(ProtectedProxyInput) = "not-assessed"
    /\ Result(ProtectedProxyInput).savings = 0
    /\ Classify(RetentionProtectedAuroraInput) = "not-assessed"
    /\ Result(RetentionProtectedAuroraInput).savings = 0
    /\ Classify(UnknownProtectionProxyInput) = "not-assessed"
    /\ Result(UnknownProtectionProxyInput).savings = 0
    /\ Classify(UnknownRetentionProxyInput) = "not-assessed"
    /\ Result(UnknownRetentionProxyInput).savings = 0
    /\ Classify(UnknownProtectionAndRetentionProxyInput) = "not-assessed"
    /\ Result(UnknownProtectionAndRetentionProxyInput).savings = 0

OneResultPerSubjectCheck ==
    Scenario = "conflict"
    => /\ (phase = "ready" => history = <<>> /\ public_result = NoResult)
       /\ (phase = "done" =>
             /\ Len(history) = 1
             /\ history[1].input.subject = ProxyInput.subject
             /\ history[1].input.check = ProxyInput.check
             /\ history[1] = BatchResult)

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
    /\ Classify(AuroraActiveInput) = "below-threshold"
    /\ Classify(AuroraActiveMissingCostInput) = "not-assessed"
    /\ PricedSavings(AuroraActiveMissingCostInput) = 0
    /\ Classify(UnboundProxyCostInput) = "not-assessed"
    /\ PricedSavings(UnboundProxyCostInput) = 0
    /\ Classify(UnboundAuroraCostInput) = "not-assessed"
    /\ PricedSavings(UnboundAuroraCostInput) = 0
    /\ Classify(NonAwsInput) = "not-assessed"
    /\ PricedSavings(NonAwsInput) = 0
    /\ (UnboundProxyCostInput.priceBound = FALSE)
    /\ (UnboundAuroraCostInput.priceBound = FALSE)
    /\ (ProxyInput.priceBound = TRUE)

ActiveCounterexampleNeverPrices ==
    Classify(AuroraActiveInput) = "below-threshold"
    /\ PricedSavings(AuroraActiveInput) = 0
    /\ Classify(AuroraActiveMissingCostInput) = "not-assessed"
    /\ PricedSavings(AuroraActiveMissingCostInput) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = IF Scenario = "conflict" THEN 1 ELSE call)
    /\ (Scenario = "conflict" =>
          /\ (phase = "ready" => public_result = NoResult)
          /\ (phase = "done" => history = <<BatchResult>> /\ public_result = BatchResult))
    /\ (Scenario # "conflict" =>
          \A i \in 1..Len(history) : history[i] = Result(Calls[i]))
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ \A input \in AllInputs :
         ((input.priceBound = FALSE \/ input.partition # "aws"
             \/ ObservationBindingValid(input) = FALSE
             \/ input.res.deletionProtectionPresent = FALSE
             \/ input.res.deletionProtection = TRUE
             \/ ~input.res.retentionPresent
             \/ input.res.backupRetention >= 30) =>
             Result(input).classification # "priced" /\ Result(input).savings = 0)
    /\ \A input \in AllInputs :
         (input.findingBound = FALSE =>
             Result(input).classification # "priced" /\ Result(input).savings = 0)
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
    /\ (public_result.input.res.deletionProtectionPresent = FALSE => publication = <<>>)
    /\ (public_result.input.res.deletionProtection = TRUE => publication = <<>>)
    /\ (~public_result.input.res.retentionPresent => publication = <<>>)
    /\ (public_result.input.res.retentionPresent /\ public_result.input.res.backupRetention >= 30 => publication = <<>>)

NoStaleResultAfterFailure ==
    /\ publication = IF public_result.classification = "priced"
                     THEN <<public_result.savings>>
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
    /\ Len(history) = 11
    /\ history[1] = Result(ProxyInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 6000
    /\ history[2] = Result(MissingProxyNeedInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(ShortLookbackProxyInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(UnboundProxyCostInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(ProxyInput)
    /\ history[5].classification = "priced"
    /\ history[5].savings = 6000
    /\ history[6] = Result(TamperedProxyInput)
    /\ history[6].classification = "not-assessed"
    /\ history[6].savings = 0
    /\ history[7] = Result(ProxyInput)
    /\ history[7].classification = "priced"
    /\ history[7].savings = 6000
    /\ history[8] = Result(AuroraInput)
    /\ history[8].classification = "not-assessed"
    /\ history[8].savings = 0
    /\ history[9] = Result(AuroraActiveInput)
    /\ history[9].classification = "below-threshold"
    /\ history[9].savings = 0
    /\ history[10] = Result(UnmatchedProxyInput)
    /\ history[10].classification = "not-assessed"
    /\ history[10].reason = "invalid-binding"
    /\ history[10].savings = 0
    /\ history[11] = Result(ProxyInput)
    /\ history[11].classification = "priced"
    /\ history[11].savings = 6000
    /\ publication = <<6000>>
    /\ public_result = history[11]
    /\ consumer_result = history[11]

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1
    /\ Delta(BoundaryInput) = Threshold + 1
    /\ call = CallLimit
    /\ public_result.classification = "priced"
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<1>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
