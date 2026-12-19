---- MODULE AssessmentWcontainers01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"idle-eks-node-group", "low-requested-cpu"}
SubjectKinds == {"eks-node-group", "workload-pod"}
Classifications == {"priced", "below-threshold", "no-waste", "protected",
                     "not-assessed", "not-eligible"}
Missing == -1
RateDomain == {Missing, 1, 100}
LookbackDomain == {Missing, 1, 24, 744}

IdleCeiling == 5

CheckKind(check) ==
    IF check = "idle-eks-node-group" THEN "eks-node-group" ELSE "workload-pod"

NodeGroupInput(check, nodes, util, blocked, threshold, lookback) ==
    [check |-> check, kind |-> "eks-node-group",
     nodes |-> nodes, node_rate |-> 100, util |-> util,
     req |-> Missing, obs |-> Missing, cpu_rate |-> Missing,
     lookback |-> lookback, blocked |-> blocked, threshold |-> threshold]

PodInput(check, req, obs, blocked, threshold) ==
    [check |-> check, kind |-> "workload-pod",
     nodes |-> Missing, node_rate |-> Missing, util |-> Missing,
     req |-> req, obs |-> obs, cpu_rate |-> 1,
     lookback |-> 24, blocked |-> blocked, threshold |-> threshold]

IdlePriced == NodeGroupInput("idle-eks-node-group", 3, 2, FALSE, 300, 24)
IdleActive == NodeGroupInput("idle-eks-node-group", 3, 6, FALSE, 300, 24)
IdleProtected == NodeGroupInput("idle-eks-node-group", 3, 2, TRUE, 300, 24)
MissingLookbackInput == NodeGroupInput("idle-eks-node-group", 3, 2, FALSE, 300, Missing)
LowCpuPriced == PodInput("low-requested-cpu", 4000, 1000, FALSE, 3000)
LowCpuOneBelow == PodInput("low-requested-cpu", 4000, 1000, FALSE, 3001)
WrongKindInput == PodInput("idle-eks-node-group", 4000, 1000, FALSE, 300)

AllInputs == {IdlePriced, IdleActive, IdleProtected, MissingLookbackInput,
              LowCpuPriced, LowCpuOneBelow, WrongKindInput}

Eligible(input) == input.kind = CheckKind(input.check)

LookbackValid(input) ==
    input.lookback >= 1 /\ input.lookback <= 744

EvidenceComplete(input) ==
    IF input.check = "idle-eks-node-group"
    THEN /\ input.util # Missing
         /\ input.nodes # Missing
         /\ input.node_rate # Missing
    ELSE /\ input.req # Missing
         /\ input.obs # Missing
         /\ input.cpu_rate # Missing

IdleSavings(input) ==
    IF input.nodes = Missing THEN Missing
    ELSE input.nodes * input.node_rate

LowCpuExcess(input) == input.req - input.obs

LowCpuSavings(input) ==
    IF LowCpuExcess(input) > 0 THEN LowCpuExcess(input) * input.cpu_rate ELSE 0

Savings(input) ==
    IF input.check = "idle-eks-node-group"
    THEN IdleSavings(input)
    ELSE LowCpuSavings(input)

SignalFires(input) ==
    IF input.check = "idle-eks-node-group"
    THEN input.util <= IdleCeiling
    ELSE LowCpuExcess(input) > 0

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF ~LookbackValid(input)
         THEN "not-assessed"
         ELSE IF ~EvidenceComplete(input)
              THEN "not-assessed"
              ELSE IF input.check = "idle-eks-node-group" /\ input.util > 100
                   THEN "not-assessed"
                   ELSE IF ~SignalFires(input)
                        THEN "no-waste"
                        ELSE IF Savings(input) > 0 /\ Savings(input) >= input.threshold
                             THEN IF input.blocked
                                  THEN "protected"
                                  ELSE "priced"
                             ELSE "below-threshold"

PricedSavings(input) ==
    IF Classify(input) = "priced" THEN Savings(input) ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> [check |-> "", kind |-> "workload-pod",
                nodes |-> Missing, node_rate |-> Missing, util |-> Missing,
                req |-> Missing, obs |-> Missing, cpu_rate |-> Missing,
                lookback |-> Missing, blocked |-> FALSE, threshold |-> 0]]

Calls ==
    CASE Scenario = "happy" -> <<IdlePriced, IdlePriced>>
      [] Scenario = "failure" -> <<IdlePriced, MissingLookbackInput>>
      [] Scenario = "edge" -> <<LowCpuPriced, LowCpuOneBelow>>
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
    /\ publication \in {<<n>> : n \in 0..10000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.kind \in SubjectKinds
         /\ input.nodes \in {Missing} \cup 0..1000
         /\ input.node_rate \in RateDomain
         /\ input.util \in {Missing} \cup 0..100
         /\ input.req \in {Missing} \cup 0..100000
         /\ input.obs \in {Missing} \cup 0..100000
         /\ input.cpu_rate \in RateDomain
         /\ input.lookback \in LookbackDomain
         /\ input.threshold \in 0..10000
    /\ \A input \in AllInputs : input.lookback \in {24, Missing}

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(WrongKindInput) = "not-eligible"
    /\ Classify(IdlePriced) = "priced"
    /\ Classify(LowCpuPriced) = "priced"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input) /\ LookbackValid(input) /\ EvidenceComplete(input) =>
            (Classify(input) = "priced" <=>
                SignalFires(input) /\ Savings(input) > 0
                /\ Savings(input) >= input.threshold
                /\ ~input.blocked)
            /\ (Classify(input) = "below-threshold" <=>
                SignalFires(input)
                /\ ~(Savings(input) > 0 /\ Savings(input) >= input.threshold))
            /\ (Classify(input) = "no-waste" <=> ~SignalFires(input))
            /\ (Classify(input) = "protected" <=>
                SignalFires(input) /\ Savings(input) > 0
                /\ Savings(input) >= input.threshold
                /\ input.blocked))
    /\ Savings(IdlePriced) = 300
    /\ Savings(LowCpuPriced) = 3000
    /\ Savings(LowCpuOneBelow) = 3000
    /\ Classify(IdlePriced) = "priced"
    /\ Classify(LowCpuPriced) = "priced"
    /\ Classify(LowCpuOneBelow) = "below-threshold"

NoWasteHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "no-waste" => PricedSavings(input) = 0
    /\ Classify(IdleActive) = "no-waste"
    /\ Classify(LowCpuPriced) # "no-waste"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(MissingLookbackInput) = "not-assessed"
    /\ PricedSavings(MissingLookbackInput) = 0

PricedSavingsEqualsComputed ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Savings(input)

ProtectedBlocksCleanupGuidance ==
    \A input \in AllInputs :
        Classify(input) = "protected" => input.blocked = TRUE
    /\ Classify(IdleProtected) = "protected"
    /\ PricedSavings(IdleProtected) = 0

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
    /\ history[1].classification = "priced"
    /\ history[1].savings = 300
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<300>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IdlePriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 300
    /\ history[2] = Result(MissingLookbackInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(LowCpuPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 3000
    /\ Savings(LowCpuPriced) = LowCpuPriced.threshold
    /\ history[2] = Result(LowCpuOneBelow)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====