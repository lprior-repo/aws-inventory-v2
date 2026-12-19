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
ForeignOfferRateInput == [LowCpuPriced EXCEPT !.cpu_rate = 100]
ForeignOfferSourceInput == [LowCpuPriced EXCEPT !.provenance = "ec2-hourly-offer"]
MissingRateInput == [LowCpuPriced EXCEPT !.cpu_rate = MissingNumber]
MissingCpuInput == [LowCpuPriced EXCEPT !.obs = MissingNumber]
NoRegionInput == [LowCpuPriced EXCEPT !.provenance = MissingText]
LookbackDomain == {MissingNumber, 1, 24, 744}

IdleCeiling == 5
FullCpuUtilizationBp == 10000

(* The published pricing modules contain no EKS node-group or ECS service
   offer; fixture unit rates below are measurements/test data only. *)
CatalogQuoteAvailable == FALSE

(* A well-typed source label cannot create quote authority either: no exact
   offer, region, effective date, currency and unit binding exists here. *)
ExactQuoteAvailable(input) == FALSE

CheckKind(check) ==
    IF check = "idle-eks-node-group" THEN "eks-node-group" ELSE "ecs-service"

NodeGroupInput(check, nodes, util, blocked, threshold, lookback) ==
    [check |-> check, kind |-> "eks-node-group", provenance |-> "cloudwatch-node-group", price_provenance |-> "node-month",
     nodes |-> nodes, node_rate |-> 100, util |-> util,
     req |-> MissingNumber, obs |-> MissingNumber, cpu_rate |-> MissingNumber,
     lookback |-> lookback, blocked |-> blocked, threshold |-> threshold]

(* req: ECS CPU units; obs: CloudWatch CPUUtilization Average in basis points;
   cpu_rate: caller fixture USD micros per CPU-unit-month, not a catalog quote. *)
ServiceInput(check, req, obs, blocked, threshold) ==
    [check |-> check, kind |-> "ecs-service",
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
WrongKindInput == ServiceInput("idle-eks-node-group", 4000, 2500, FALSE, 300)
MissingScopeInput == [IdlePriced EXCEPT !.kind = MissingText]
MissingPriceInput == [LowCpuPriced EXCEPT !.price_provenance = MissingText]
ForeignOfferInput == [LowCpuPriced EXCEPT !.price_provenance = "foreign-offer"]
LowCpuWrongOffer == ForeignOfferInput
LowCpuRecovered == LowCpuPriced
MissingLowCpuObservation == [LowCpuPriced EXCEPT !.obs = MissingNumber]

AllInputs == {IdlePriced, IdleActive, IdleProtected, MissingLookbackInput,
              LowCpuPriced, LowCpuOneBelow, LowCpuProtected, LowCpuActive,
              WrongKindInput, MissingScopeInput, MissingPriceInput,
              MissingLowCpuObservation, ForeignOfferInput, ForeignOfferRateInput,
              ForeignOfferSourceInput, MissingRateInput, MissingCpuInput, NoRegionInput, LowCpuRecovered}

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
                             ELSE IF ~ExactQuoteAvailable(input)
                                  THEN "not-assessed"
                                  ELSE IF input.blocked
                                       THEN IF Savings(input) > 0 /\ Savings(input) >= input.threshold
                                            THEN "protected" ELSE "below-threshold"
                                  ELSE IF Savings(input) > 0 /\ Savings(input) >= input.threshold
                                       THEN "priced" ELSE "below-threshold"

PricedSavings(input) ==
    IF Classify(input) = "priced" THEN Savings(input) ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> [check |-> "", kind |-> "ecs-service",
                provenance |-> MissingText, price_provenance |-> MissingText,
                nodes |-> MissingNumber, node_rate |-> MissingNumber, util |-> MissingNumber,
                req |-> MissingNumber, obs |-> MissingNumber, cpu_rate |-> MissingNumber,
                lookback |-> MissingNumber, blocked |-> FALSE, threshold |-> 0]]

Calls ==
    CASE Scenario = "happy" -> <<IdlePriced, IdlePriced>>
      [] Scenario = "failure" -> <<MissingLookbackInput, LowCpuWrongOffer, LowCpuRecovered>>
      [] Scenario = "edge" -> <<LowCpuPriced, LowCpuActive>>

(* The Rust intake retains independent current findings by (check id, scoped
   resource key) inside one report section. An unavailable observation updates
   only its own identity; a different check/resource remains current. *)
ContainerIdentity(check, resource) == [check |-> check, resource |-> resource]
ContainerSnapshot ==
    [ContainerIdentity("idle-eks-node-group", "node-group-A") |-> "known-zero",
     ContainerIdentity("idle-eks-node-group", "node-group-B") |-> "known-zero"]
ContainerUnknownUpdate ==
    [ContainerSnapshot EXCEPT ![ContainerIdentity("idle-eks-node-group", "node-group-A")] = "not-assessed"]
ContainerUnpricedUpdate ==
    [ContainerSnapshot EXCEPT ![ContainerIdentity("idle-eks-node-group", "node-group-A")] = "unpriced"]
ContainerActiveCounterexample ==
    [ContainerSnapshot EXCEPT ![ContainerIdentity("idle-eks-node-group", "node-group-A")] = "known-zero"]

ContainerAllUnknown ==
    [ContainerUnknownUpdate EXCEPT ![ContainerIdentity("idle-eks-node-group", "node-group-B")] = "not-assessed"]
ContainerUnknownRecovery ==
    [ContainerAllUnknown EXCEPT ![ContainerIdentity("idle-eks-node-group", "node-group-A")] = "recovered-unpriced"]
ContainerRecoveryPreservesOther ==
    [ContainerUnknownUpdate EXCEPT ![ContainerIdentity("idle-eks-node-group", "node-group-A")] = "recovered-unpriced"]
ContainerStateMatchesCall(current, currentPhase, nextCall) ==
    /\ (Scenario = "happy" /\ nextCall = 1 /\ currentPhase = "ready" => current = ContainerSnapshot)
    /\ (Scenario = "happy" /\ (nextCall = 2 \/ currentPhase = "done") => current = ContainerUnpricedUpdate)
    /\ (Scenario = "failure" /\ nextCall = 1 /\ currentPhase = "ready" => current = ContainerSnapshot)
    /\ (Scenario = "failure" /\ nextCall = 2 => current = ContainerUnknownUpdate)
    /\ (Scenario = "failure" /\ nextCall = 3 /\ currentPhase = "ready" => current = ContainerUnknownUpdate)
    /\ (Scenario = "failure" /\ nextCall = 3 /\ currentPhase = "done" => current = ContainerRecoveryPreservesOther)
    /\ (Scenario = "edge" /\ nextCall = 1 /\ currentPhase = "ready" => current = ContainerSnapshot)
    /\ (Scenario = "edge" /\ nextCall = 2 /\ currentPhase = "ready" => current = ContainerUnpricedUpdate)
    /\ (Scenario = "edge" /\ nextCall = 2 /\ currentPhase = "done" => current = ContainerActiveCounterexample)

ContainerIsolationWitness ==
    /\ DOMAIN container_current = DOMAIN ContainerSnapshot
    /\ ContainerStateMatchesCall(container_current, phase, call)
    /\ (Len(history) > 0 /\ container_current = ContainerActiveCounterexample =>
          Classify(history[Len(history)].input) = "no-waste")
    /\ (Len(history) > 0 /\ container_current = ContainerUnpricedUpdate =>
          /\ Classify(history[Len(history)].input) = "not-assessed"
          /\ SignalFires(history[Len(history)].input)
          /\ ~CatalogQuoteAvailable)
    /\ (container_current = ContainerSnapshot =>
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-A")] = "known-zero"
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-B")] = "known-zero")
    /\ (container_current = ContainerUnknownUpdate =>
          container_current[ContainerIdentity("idle-eks-node-group", "node-group-B")] = "known-zero")
    /\ (container_current = ContainerUnpricedUpdate =>
          container_current[ContainerIdentity("idle-eks-node-group", "node-group-B")] = "known-zero")
    /\ (container_current = ContainerActiveCounterexample =>
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-A")] = "known-zero"
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-B")] = "known-zero")
    /\ (Len(history) = 0 => container_current = ContainerSnapshot)
    /\ (Len(history) > 0 =>
          LET latest == history[Len(history)].input
          IN CASE container_current = ContainerSnapshot ->
                    Classify(latest) \in {"below-threshold", "no-waste"}
             [] container_current = ContainerUnknownUpdate ->
                    /\ Classify(latest) = "not-assessed"
                    /\ (~ProvenanceValid(latest) \/ ~LookbackValid(latest) \/ ~EvidenceComplete(latest))
             [] container_current = ContainerUnpricedUpdate ->
                    /\ Classify(latest) = "not-assessed"
                    /\ ProvenanceValid(latest)
                    /\ LookbackValid(latest)
                    /\ EvidenceComplete(latest)
                    /\ SignalFires(latest)
                    /\ ~CatalogQuoteAvailable
             [] container_current = ContainerRecoveryPreservesOther ->
                    /\ Classify(latest) = "not-assessed"
                    /\ ProvenanceValid(latest)
                    /\ LookbackValid(latest)
                    /\ EvidenceComplete(latest)
                    /\ SignalFires(latest)
                    /\ ~CatalogQuoteAvailable
             [] OTHER -> TRUE)
    /\ (container_current = ContainerUnpricedUpdate /\ Scenario = "happy" =>
          container_current[ContainerIdentity("idle-eks-node-group", "node-group-A")] = "unpriced")
    /\ (container_current = ContainerRecoveryPreservesOther =>
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-A")] = "recovered-unpriced"
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-B")] = "known-zero")
    /\ (container_current = ContainerAllUnknown =>
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-A")] = "not-assessed"
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-B")] = "not-assessed")
    /\ (container_current = ContainerUnknownRecovery =>
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-A")] = "recovered-unpriced"
          /\ container_current[ContainerIdentity("idle-eks-node-group", "node-group-B")] = "not-assessed")

CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication, container_current
vars == <<phase, call, public_result, consumer_result, history, publication, container_current>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ container_current = ContainerSnapshot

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
          /\ container_current' = IF Scenario = "failure"
                                  THEN IF call = 1
                                       THEN ContainerUnknownUpdate
                                       ELSE IF call = 2
                                            THEN container_current
                                            ELSE ContainerRecoveryPreservesOther
                                       ELSE IF Scenario = "edge"
                                            THEN IF call = 1
                                                 THEN ContainerUnpricedUpdate
                                                 ELSE ContainerActiveCounterexample
                                       ELSE IF Scenario = "happy" /\ call = 1
                                                 THEN ContainerUnpricedUpdate
                                                 ELSE container_current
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
    /\ ContainerStateMatchesCall(container_current, phase, call)
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..10000} \cup {<<>>}
    /\ container_current \in {ContainerSnapshot, ContainerUnknownUpdate,
                               ContainerUnpricedUpdate, ContainerActiveCounterexample,
                               ContainerRecoveryPreservesOther, ContainerAllUnknown,
                               ContainerUnknownRecovery}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.kind \in {MissingText} \cup SubjectKinds
         /\ input.provenance \in {MissingText, "cloudwatch-node-group", "ecs-task-definition+cloudwatch", "ec2-hourly-offer"}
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
    /\ Classify(MissingScopeInput) = "not-assessed"
    /\ Classify(MissingPriceInput) = "not-assessed"
    /\ Classify(IdlePriced) = "not-assessed"
    /\ Classify(ForeignOfferInput) = "not-assessed"
    /\ PricedSavings(ForeignOfferInput) = 0
    /\ Classify(ForeignOfferRateInput) = "not-assessed"
    /\ PricedSavings(ForeignOfferRateInput) = 0
    /\ Classify(ForeignOfferSourceInput) = "not-assessed"
    /\ PricedSavings(ForeignOfferSourceInput) = 0
    /\ Classify(MissingRateInput) = "not-assessed"
    /\ PricedSavings(MissingRateInput) = 0
    /\ Classify(MissingCpuInput) = "not-assessed"
    /\ PricedSavings(MissingCpuInput) = 0
    /\ Classify(NoRegionInput) = "not-assessed"
    /\ PricedSavings(NoRegionInput) = 0
    /\ Classify([ForeignOfferRateInput EXCEPT !.cpu_rate = MissingNumber]) = "not-assessed"
    /\ PricedSavings([ForeignOfferRateInput EXCEPT !.cpu_rate = MissingNumber]) = 0
    /\ Classify(LowCpuWrongOffer) = "not-assessed"
    /\ PricedSavings(LowCpuWrongOffer) = 0
    /\ Classify(LowCpuRecovered) = "not-assessed"
    /\ PricedSavings(LowCpuRecovered) = 0
    /\ Classify([LowCpuRecovered EXCEPT !.lookback = MissingNumber]) = "not-assessed"
    /\ PricedSavings([LowCpuRecovered EXCEPT !.lookback = MissingNumber]) = 0
    /\ Classify(LowCpuActive) = "no-waste"
    /\ PricedSavings(LowCpuActive) = 0
    /\ Classify(LowCpuPriced) = "not-assessed"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input) /\ ProvenanceValid(input) /\ LookbackValid(input) /\ EvidenceComplete(input) =>
            (Classify(input) = "not-assessed" <=> SignalFires(input) /\ ~ExactQuoteAvailable(input))
            /\ (Classify(input) = "below-threshold" <=>
                ExactQuoteAvailable(input) /\ SignalFires(input)
                    /\ ~(Savings(input) > 0 /\ Savings(input) >= input.threshold))
            /\ (Classify(input) = "protected" => ExactQuoteAvailable(input))
            /\ (Classify(input) = "no-waste" <=> ~SignalFires(input))
            /\ (ExactQuoteAvailable(input) /\ input.blocked /\ SignalFires(input)
                /\ Savings(input) > 0 /\ Savings(input) >= input.threshold
                => Classify(input) = "protected")
            /\ (ExactQuoteAvailable(input) /\ SignalFires(input) /\ Savings(input) > 0
                /\ Savings(input) >= input.threshold /\ ~input.blocked
                => Classify(input) = "priced"))
    /\ Classify([ForeignOfferRateInput EXCEPT !.cpu_rate = MissingNumber]) = "not-assessed"
    /\ Classify(ForeignOfferInput) = "not-assessed"
    /\ PricedSavings(ForeignOfferInput) = 0
    /\ Classify(ForeignOfferSourceInput) = "not-assessed"
    /\ PricedSavings(ForeignOfferSourceInput) = 0
    /\ Classify(ForeignOfferRateInput) = "not-assessed"
    /\ PricedSavings(ForeignOfferRateInput) = 0
    /\ Classify(MissingRateInput) = "not-assessed"
    /\ PricedSavings(MissingRateInput) = 0
    /\ Classify(MissingCpuInput) = "not-assessed"
    /\ PricedSavings(MissingCpuInput) = 0
    /\ Classify(NoRegionInput) = "not-assessed"
    /\ PricedSavings(NoRegionInput) = 0
    /\ ~CatalogQuoteAvailable
    /\ Classify(LowCpuOneBelow) = "not-assessed"
    /\ PricedSavings(LowCpuOneBelow) = 0
    /\ Classify(IdleProtected) = "not-assessed"
    /\ PricedSavings(IdleProtected) = 0
    /\ Classify(LowCpuProtected) = "not-assessed"
    /\ PricedSavings(LowCpuProtected) = 0
    /\ Classify(IdlePriced) = "not-assessed"
    /\ Classify(LowCpuPriced) = "not-assessed"
    /\ Classify(LowCpuActive) = "no-waste"
    /\ ExactQuoteAvailable(LowCpuRecovered) = FALSE
    /\ ~CatalogQuoteAvailable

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

ContainerSavingsRequireExactQuote ==
    \A input \in AllInputs :
        Classify(input) \in {"priced", "below-threshold", "protected"}
            => ExactQuoteAvailable(input)

ProtectedBlocksCleanupGuidance ==
    \A input \in AllInputs :
        Classify(input) = "protected" => input.blocked = TRUE
    /\ ~CatalogQuoteAvailable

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
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "no-waste" => publication = <<>>)
    /\ (public_result.classification = "protected" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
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

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(LowCpuPriced)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ ContainerActiveCounterexample = container_current
    /\ history[2] = Result(LowCpuActive)
    /\ history[2].classification = "no-waste"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

RecoveryWitness ==
    /\ FailureWitness
    /\ Len(history) = 3
    /\ history[2].input = LowCpuWrongOffer
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3].input = LowCpuRecovered
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ ProvenanceValid(LowCpuRecovered)
    /\ LookbackValid(LowCpuRecovered)
    /\ EvidenceComplete(LowCpuRecovered)
    /\ SignalFires(LowCpuRecovered)
    /\ ~ExactQuoteAvailable(LowCpuRecovered)
    /\ PricedSavings(LowCpuRecovered) = 0

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedEdge == ~EdgeWitness
====