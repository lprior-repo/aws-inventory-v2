---- MODULE AssessmentWrds03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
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
    [proxyUnit |-> proxyUnitCost, cluster |-> clusterCost]
FullCosts == Costs(1000, 5000)
NoClusterCost == Costs(1000, MissingRate)
BoundaryCosts == Costs(100, 5000)

Input(check, res, costs, priceBound, partition) ==
    [check |-> check, res |-> res, costs |-> costs, priceBound |-> priceBound,
     partition |-> partition, threshold |-> Threshold]

ProxyInput == Input("proxy-overprovisioned", Proxy(8, 2, 720), FullCosts, TRUE, "aws")
BoundaryInput == Input("proxy-overprovisioned", Proxy(2, 1, 720), BoundaryCosts, TRUE, "aws")
AuroraInput == Input("aurora-idle", Aurora(0, 720), FullCosts, TRUE, "aws")
NoClusterCostInput == Input("aurora-idle", Aurora(0, 720), NoClusterCost, TRUE, "aws")
UnboundProxyCostInput == Input("proxy-overprovisioned", Proxy(8, 2, 720), FullCosts, FALSE, "aws")
UnboundAuroraCostInput == Input("aurora-idle", Aurora(0, 720), FullCosts, FALSE, "aws")
NonAwsInput == Input("aurora-idle", Aurora(0, 720), FullCosts, TRUE, "none")
AuroraActiveInput == Input("aurora-idle", Aurora(42, 720), FullCosts, TRUE, "aws")
ProxyOnAuroraInput == Input("proxy-overprovisioned", Aurora(0, 720), FullCosts, TRUE, "aws")
AllInputs == {ProxyInput, BoundaryInput, AuroraInput, NoClusterCostInput,
              UnboundProxyCostInput, UnboundAuroraCostInput, NonAwsInput,
              AuroraActiveInput, ProxyOnAuroraInput}

CostOf(input) ==
    IF input.check = "proxy-overprovisioned"
    THEN input.costs.proxyUnit
    ELSE input.costs.cluster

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
    THEN (input.res.capacity - input.res.needed) * input.costs.proxyUnit
    ELSE 0

Classify(input) ==
    IF ~Eligible(input)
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

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> Input("", ZeroEvidence, Costs(MissingRate, MissingRate), FALSE, "none", FALSE)]

Calls ==
    CASE Scenario = "happy" -> <<ProxyInput, AuroraInput, ProxyInput, AuroraInput>>
      [] Scenario = "failure" -> <<ProxyInput, AuroraInput, UnboundProxyCostInput,
                                      ProxyInput, AuroraActiveInput>>
      [] Scenario = "edge" -> <<BoundaryInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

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

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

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
    /\ publication \in {<<n>> : n \in 0..100000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.res.kind \in Kinds
         /\ input.res.capacity \in {MissingRate} \cup 0..100
         /\ input.res.needed \in {MissingRate} \cup 0..100
         /\ input.res.connections \in {MissingRate} \cup 0..100
         /\ input.res.lookback \in {MissingRate} \cup 0..1000
         /\ input.costs.proxyUnit \in CostDomain
         /\ input.costs.cluster \in CostDomain
         /\ input.priceBound \in BOOLEAN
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
    Eligible(input) /\ QuantitiesValid(input) /\ PriceCanPublish(input)
        /\ SignalPresent(input)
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

ActiveCounterexampleNeverPrices ==
    Classify(AuroraActiveInput) = "below-threshold"
    /\ PricedSavings(AuroraActiveInput) = 0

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

NoUnverifiedPublication ==
    /\ \A input \in AllInputs :
         ((input.priceBound = FALSE \/ input.partition # "aws") =>
             Classify(input) # "priced" /\ PricedSavings(input) = 0)
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

\* The publication always tracks the current public result: a below-threshold
\* or not-assessed call replaces any priced publication with an empty one, so
\* a stale amount never survives a failure.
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
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = Result(ProxyInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 6000
    /\ history[2] = Result(AuroraInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(UnboundProxyCostInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(ProxyInput)
    /\ history[4].input.priceBound = TRUE
    /\ history[4].classification = "priced"
    /\ history[4].savings = 6000
    /\ history[5] = Result(AuroraActiveInput)
    /\ history[5].classification = "below-threshold"
    /\ history[5].savings = 0
    /\ publication = <<>>
    /\ public_result = history[5]
    /\ consumer_result = history[5]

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
