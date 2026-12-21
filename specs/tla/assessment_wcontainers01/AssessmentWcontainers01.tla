---- MODULE AssessmentWcontainers01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"idle-eks-node-group", "low-requested-cpu"}
SubjectKinds == {"eks-node-group", "ecs-service"}
Classifications == {"priced", "below-threshold", "no-waste", "protected",
                     "not-assessed", "not-eligible"}
MissingNumber == -1
MissingText == "missing"
RateDomain == {MissingNumber, 1, 100}
LookbackDomain == {MissingNumber, 1, 24, 744}

IdleCeiling == 5
FullCpuUtilizationBp == 10000

(* The published pricing modules contain no EKS node-group or ECS service
   offer; fixture unit rates below are measurements/test data only. *)
CatalogQuoteAvailable == FALSE

ExactQuoteAvailable(input) == CatalogQuoteAvailable

CheckKind(check) ==
    IF check = "idle-eks-node-group" THEN "eks-node-group" ELSE "ecs-service"

NodeGroupInput(check, nodes, util, blocked, threshold, lookback) ==
     [check |-> check, kind |-> "eks-node-group", subject |-> "ng-1",
     provenance |-> "cloudwatch-node-group", price_provenance |-> "node-month",
     nodes |-> nodes, node_rate |-> 100, util |-> util,
     req |-> MissingNumber, obs |-> MissingNumber, cpu_rate |-> MissingNumber,
     lookback |-> lookback, blocked |-> blocked, threshold |-> threshold]

(* req: ECS CPU units; obs: CloudWatch CPUUtilization Average in basis points;
   cpu_rate: USD micros per CPU-unit-month. *)
ServiceInput(check, req, obs, blocked, threshold) ==
     [check |-> check, kind |-> "ecs-service", subject |-> "service-1",
     provenance |-> "ecs-task-definition+cloudwatch", price_provenance |-> "cpu-unit-month",
     nodes |-> MissingNumber, node_rate |-> MissingNumber, util |-> MissingNumber,
     req |-> req, obs |-> obs, cpu_rate |-> 1,
     lookback |-> 24, blocked |-> blocked, threshold |-> threshold]

IdlePriced == NodeGroupInput("idle-eks-node-group", 3, 2, FALSE, 300, 24)
IdleActive == NodeGroupInput("idle-eks-node-group", 3, 6, FALSE, 300, 24)
IdleProtected == NodeGroupInput("idle-eks-node-group", 3, 2, TRUE, 300, 24)
MissingLookbackInput == NodeGroupInput("idle-eks-node-group", 3, 2, FALSE, 300, MissingNumber)
LowCpuPriced == ServiceInput("low-requested-cpu", 4000, 2500, FALSE, 3000)
LowCpuOneBelow == ServiceInput("low-requested-cpu", 4000, 2500, FALSE, 3001)
LowCpuProtected == ServiceInput("low-requested-cpu", 4000, 2500, TRUE, 3000)
LowCpuActive == ServiceInput("low-requested-cpu", 1000, 10000, FALSE, 100)
LowCpuWrongOffer == [LowCpuPriced EXCEPT !.price_provenance = "foreign-offer"]
LowCpuRecovered == LowCpuPriced
WrongKindInput == ServiceInput("idle-eks-node-group", 4000, 2500, FALSE, 300)
MissingScopeInput == [IdlePriced EXCEPT !.kind = MissingText]
MissingPriceInput == [LowCpuPriced EXCEPT !.price_provenance = MissingText]
ForeignOfferInput == LowCpuWrongOffer
MissingLowCpuObservation == [LowCpuPriced EXCEPT !.obs = MissingNumber]

AllInputs == {IdlePriced, IdleActive, IdleProtected, MissingLookbackInput,
              LowCpuPriced, LowCpuOneBelow, LowCpuProtected, LowCpuActive,
              LowCpuWrongOffer, LowCpuRecovered,
              WrongKindInput, MissingScopeInput, MissingPriceInput,
              MissingLowCpuObservation, ForeignOfferInput}

Eligible(input) == input.kind = CheckKind(input.check)

ProvenanceValid(input) ==
    /\ input.provenance # MissingText
    /\ input.price_provenance # MissingText
    /\ input.price_provenance # "foreign-offer"
    /\ IF input.check = "idle-eks-node-group"
       THEN /\ input.provenance = "cloudwatch-node-group"
            /\ input.price_provenance = "node-month"
       ELSE /\ input.provenance = "ecs-task-definition+cloudwatch"
            /\ input.price_provenance = "cpu-unit-month"

LookbackValid(input) ==
    input.lookback >= 1 /\ input.lookback <= 744

EvidenceComplete(input) ==
    IF input.check = "idle-eks-node-group"
    THEN          /\ input.util # MissingNumber
         /\ input.nodes # MissingNumber
         /\ input.node_rate # MissingNumber
    ELSE /\ input.req # MissingNumber
         /\ input.obs # MissingNumber
         /\ input.cpu_rate # MissingNumber

IdleSavings(input) ==
    IF input.nodes = MissingNumber THEN MissingNumber
    ELSE input.nodes * input.node_rate

LowCpuExcessNumerator(input) ==
    IF input.req = 0 \/ input.obs >= FullCpuUtilizationBp
    THEN 0
    ELSE input.req * (FullCpuUtilizationBp - input.obs)

(* Whole USD micros, rounded down; utilization at/above 100% has zero excess. *)
LowCpuSavings(input) ==
    (LowCpuExcessNumerator(input) * input.cpu_rate) \div FullCpuUtilizationBp

Savings(input) ==
    IF input.check = "idle-eks-node-group"
    THEN IdleSavings(input)
    ELSE LowCpuSavings(input)

SignalFires(input) ==
    IF input.check = "idle-eks-node-group"
    THEN input.util <= IdleCeiling
    ELSE input.req > 0 /\ input.obs < FullCpuUtilizationBp

Classify(input) ==
    IF input.kind = MissingText
    THEN "not-assessed"
    ELSE IF ~Eligible(input)
         THEN "not-eligible"
    ELSE IF ~ProvenanceValid(input)
         THEN "not-assessed"
    ELSE IF ~LookbackValid(input)
         THEN "not-assessed"
         ELSE IF ~EvidenceComplete(input)
              THEN "not-assessed"
              ELSE IF input.check = "idle-eks-node-group" /\ input.util > 100
                   THEN "not-assessed"
                   ELSE IF ~SignalFires(input)
                        THEN "no-waste"
                        ELSE IF input.blocked
                             THEN IF Savings(input) > 0 /\ Savings(input) >= input.threshold
                                  THEN "protected" ELSE "below-threshold"
                             ELSE IF ~ExactQuoteAvailable(input)
                                  THEN IF Savings(input) > 0 /\ Savings(input) >= input.threshold
                                       THEN "not-assessed" ELSE "below-threshold"
                                  ELSE IF Savings(input) > 0 /\ Savings(input) >= input.threshold
                                       THEN "priced" ELSE "below-threshold"

PricedSavings(input) ==
    IF Classify(input) = "priced" THEN Savings(input) ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

(* Consumer intake is a separate publication gate. It independently requires
   eligible, complete, correctly scoped observations and exact catalog price
   authority before allowing a priced result through to the consumer. *)
IntakeHasCompleteEligibleEvidence(input) ==
    /\ Eligible(input)
    /\ ProvenanceValid(input)
    /\ LookbackValid(input)
    /\ EvidenceComplete(input)
    /\ (input.check # "idle-eks-node-group" \/ input.util <= 100)

IntakeAcceptsPrice(input) ==
    /\ IntakeHasCompleteEligibleEvidence(input)
    /\ CatalogQuoteAvailable
    /\ SignalFires(input)
    /\ ~input.blocked
    /\ Savings(input) > 0
    /\ Savings(input) >= input.threshold

ConsumerClassification(input) ==
    IF input.kind = MissingText
    THEN "not-assessed"
    ELSE IF ~Eligible(input)
         THEN "not-eligible"
         ELSE IF ~ProvenanceValid(input)
              THEN "not-assessed"
              ELSE IF ~LookbackValid(input) \/ ~EvidenceComplete(input)
                   THEN "not-assessed"
                   ELSE IF input.check = "idle-eks-node-group" /\ input.util > 100
                        THEN "not-assessed"
                        ELSE IF ~SignalFires(input)
                             THEN "no-waste"
                             ELSE IF input.blocked
                                  THEN IF Savings(input) > 0 /\ Savings(input) >= input.threshold
                                       THEN "protected" ELSE "below-threshold"
                                  ELSE IF ~CatalogQuoteAvailable
                                       THEN IF Savings(input) > 0 /\ Savings(input) >= input.threshold
                                            THEN "not-assessed" ELSE "below-threshold"
                                       ELSE IF Savings(input) > 0 /\ Savings(input) >= input.threshold
                                            THEN "priced" ELSE "below-threshold"

ConsumerResult(input) ==
    [classification |-> ConsumerClassification(input),
     savings |-> IF IntakeAcceptsPrice(input) THEN Savings(input) ELSE 0,
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> [check |-> "", kind |-> "ecs-service",
                provenance |-> MissingText, price_provenance |-> MissingText,
                subject |-> "", nodes |-> MissingNumber, node_rate |-> MissingNumber, util |-> MissingNumber,
                req |-> MissingNumber, obs |-> MissingNumber, cpu_rate |-> MissingNumber,
                lookback |-> MissingNumber, blocked |-> FALSE, threshold |-> 0]]

Calls ==
    CASE Scenario = "happy" -> <<IdlePriced, IdlePriced>>
      [] Scenario = "failure" -> <<MissingLookbackInput, LowCpuWrongOffer, LowCpuRecovered>>
      [] Scenario = "edge" -> <<LowCpuOneBelow, LowCpuActive>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, consumer_history, publication
vars == <<phase, call, public_result, consumer_result, history, consumer_history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ consumer_history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           public == Result(input)
           consumer == ConsumerResult(input)
       IN /\ public_result' = public
          /\ consumer_result' = consumer
          /\ history' = Append(history, public)
          /\ consumer_history' = Append(consumer_history, consumer)
          /\ publication' = IF consumer.classification = "priced"
                            THEN <<consumer.savings>>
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
    /\ consumer_history \in Seq(ResultDomain)
    /\ Len(consumer_history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..10000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.kind \in {MissingText} \cup SubjectKinds
         /\ input.provenance \in {MissingText, "cloudwatch-node-group", "ecs-task-definition+cloudwatch"}
         /\ input.price_provenance \in {MissingText, "node-month", "cpu-unit-month", "foreign-offer"}
         /\ input.nodes \in {MissingNumber} \cup 0..1000
         /\ input.node_rate \in RateDomain
         /\ input.util \in {MissingNumber} \cup 0..100
         /\ input.req \in {MissingNumber} \cup 0..100000
         /\ input.obs \in {MissingNumber} \cup 0..100000
         /\ input.cpu_rate \in RateDomain
         /\ input.lookback \in LookbackDomain
         /\ input.threshold \in 0..10000
    /\ \A input \in AllInputs : input.lookback \in {24, MissingNumber}

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        /\ (input.kind # MissingText /\ Eligible(input) => Classify(input) # "not-eligible")
        /\ (input.kind # MissingText /\ ~Eligible(input) => Classify(input) = "not-eligible")
        /\ (input.kind = MissingText => Classify(input) = "not-assessed")
    /\ Classify(WrongKindInput) = "not-eligible"
    /\ Classify(IdleProtected) = "protected"
    /\ Classify(LowCpuProtected) = "protected"
    /\ Classify(MissingScopeInput) = "not-assessed"
    /\ Classify(MissingPriceInput) = "not-assessed"
    /\ Classify(IdlePriced) = "not-assessed"
    /\ Classify(ForeignOfferInput) = "not-assessed"
    /\ PricedSavings(ForeignOfferInput) = 0
    /\ Classify(LowCpuActive) = "no-waste"
    /\ PricedSavings(LowCpuActive) = 0
    /\ Classify(LowCpuPriced) = "not-assessed"
    /\ Classify(LowCpuWrongOffer) = "not-assessed"
    /\ PricedSavings(LowCpuWrongOffer) = 0
    /\ Classify(LowCpuRecovered) = "not-assessed"
    /\ PricedSavings(LowCpuRecovered) = 0

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input) /\ ProvenanceValid(input) /\ LookbackValid(input) /\ EvidenceComplete(input) =>
            (Classify(input) = "not-assessed" <=> SignalFires(input) /\ ~input.blocked
                /\ ~ExactQuoteAvailable(input) /\ Savings(input) > 0 /\ Savings(input) >= input.threshold)
            /\ (Classify(input) = "below-threshold" <=>
                SignalFires(input) /\ ~(Savings(input) > 0 /\ Savings(input) >= input.threshold))
            /\ (Classify(input) = "no-waste" <=> ~SignalFires(input))
            /\ (input.blocked /\ SignalFires(input) /\ Savings(input) > 0
                /\ Savings(input) >= input.threshold => Classify(input) = "protected")
            /\ (ExactQuoteAvailable(input) /\ SignalFires(input) /\ Savings(input) > 0
                /\ Savings(input) >= input.threshold /\ ~input.blocked
                => Classify(input) = "priced"))
    /\ Savings(IdlePriced) = 300
    /\ Savings(LowCpuPriced) = 3000
    /\ ~CatalogQuoteAvailable
    /\ Classify(IdlePriced) = "not-assessed"
    /\ Classify(LowCpuPriced) = "not-assessed"
    /\ Classify(LowCpuWrongOffer) = "not-assessed"
    /\ PricedSavings(LowCpuWrongOffer) = 0
    /\ Classify(LowCpuRecovered) = "not-assessed"
    /\ PricedSavings(LowCpuRecovered) = 0
    /\ Classify(LowCpuOneBelow) = "below-threshold"
    /\ Classify(IdleProtected) = "protected"
    /\ Classify(LowCpuProtected) = "protected"

NoWasteHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "no-waste" => PricedSavings(input) = 0
    /\ Classify(IdleActive) = "no-waste"
    /\ Classify(LowCpuActive) = "no-waste"
    /\ PricedSavings(LowCpuActive) = 0
    /\ Classify(LowCpuPriced) # "no-waste"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(MissingLookbackInput) = "not-assessed"
    /\ PricedSavings(MissingLookbackInput) = 0
    /\ PricedSavings(MissingScopeInput) = 0
    /\ PricedSavings(MissingPriceInput) = 0
    /\ Classify(MissingLowCpuObservation) = "not-assessed"
    /\ PricedSavings(MissingLowCpuObservation) = 0

PricedSavingsEqualsComputed ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Savings(input)

ProtectedBlocksCleanupGuidance ==
    \A input \in AllInputs :
        Classify(input) = "protected" => input.blocked = TRUE
    /\ Classify(IdleProtected) = "protected"
    /\ PricedSavings(IdleProtected) = 0
    /\ Classify(LowCpuProtected) = "protected"
    /\ PricedSavings(LowCpuProtected) = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ Len(consumer_history) = Len(history)
    /\ (Len(consumer_history) = 0 => consumer_result = NoResult)
    /\ (Len(consumer_history) > 0 => consumer_result = consumer_history[Len(consumer_history)])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ \A i \in 1..Len(history) :
           /\ history[i] = Result(Calls[i])
           /\ consumer_history[i] = ConsumerResult(Calls[i])
           /\ history[i].input = consumer_history[i].input

ConsumerIntakeGateSafety ==
    /\ \A input \in AllInputs :
           ConsumerResult(input).classification = "priced"
           => IntakeAcceptsPrice(input)
    /\ \A input \in AllInputs :
           ~CatalogQuoteAvailable
           => /\ ConsumerResult(input).classification # "priced"
              /\ ConsumerResult(input).savings = 0

NoUnverifiedPublication ==
    /\ (consumer_result.classification # "priced" => publication = <<>>)
    /\ (consumer_result.classification = "priced"
         => /\ IntakeAcceptsPrice(consumer_result.input)
            /\ publication = <<consumer_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IdlePriced)
    /\ history[2] = Result(IdlePriced)
    /\ history[1] = history[2]
    /\ history[2].input = IdlePriced
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(MissingLookbackInput)
    /\ history[2] = Result(LowCpuWrongOffer)
    /\ history[3] = Result(LowCpuRecovered)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[3].input = LowCpuRecovered
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

RecoveryWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ Len(consumer_history) = 3
    /\ history[2] = Result(LowCpuWrongOffer)
    /\ consumer_history[2] = ConsumerResult(LowCpuWrongOffer)
    /\ LowCpuWrongOffer.price_provenance = "foreign-offer"
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumer_history[2].classification = "not-assessed"
    /\ consumer_history[2].savings = 0
    /\ history[3] = Result(LowCpuRecovered)
    /\ consumer_history[3] = ConsumerResult(LowCpuRecovered)
    /\ ProvenanceValid(LowCpuRecovered)
    /\ LookbackValid(LowCpuRecovered)
    /\ EvidenceComplete(LowCpuRecovered)
    /\ LowCpuRecovered.req > 0
    /\ LowCpuRecovered.obs < FullCpuUtilizationBp
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ consumer_history[3].classification = "not-assessed"
    /\ consumer_history[3].input = LowCpuRecovered
    /\ consumer_history[3].savings = 0
    /\ history[3].input = LowCpuRecovered
    /\ ~ExactQuoteAvailable(LowCpuRecovered)

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(LowCpuOneBelow)
    /\ history[1].classification = "below-threshold"
    /\ history[1].savings = 0
    /\ history[2] = Result(LowCpuActive)
    /\ history[2].classification = "no-waste"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedEdge == ~EdgeWitness
====