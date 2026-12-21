---- MODULE AssessmentWcontainers04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers04"
CurInputID == "aws-inventory-v2-aiwebs02"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"extended-support-premium", "idle-fargate-profile"}
Kinds == {"eks-cluster", "fargate-profile", "ecs-service"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 2}
\* Missing quantity is a distinct state from a known zero quantity (TLC cannot
\* put None in an integer record), so absent evidence is modelled as MissingQty.
MissingQty == -1

Threshold == 100
LookbackDays == 30

EligibleKind(check) == IF check = "extended-support-premium" THEN "eks-cluster" ELSE "fargate-profile"

ClusterEvid(days, hours, tasks) ==
    [kind |-> "eks-cluster", ended |-> days, hours |-> hours,
     lastTask |-> 0, tasks |-> tasks, idleHours |-> 0, protected |-> FALSE, retention |-> 0]
ProfileEvid(days, hours, tasks, idle) ==
    [kind |-> "fargate-profile", ended |-> 0, hours |-> 0,
     lastTask |-> days, tasks |-> tasks, idleHours |-> idle, protected |-> FALSE, retention |-> 0]

Rates(premium, vcpu) == [premium |-> premium, vcpu |-> vcpu]
FullRates == Rates(2, 2)
NoPremiumRates == Rates(MissingRate, 2)

Input(check, evid, rates) ==
    [check |-> check, evid |-> evid, rates |-> rates, threshold |-> Threshold]

ClusterInput == Input("extended-support-premium", ClusterEvid(45, 100, 0), FullRates)
\* Observation absent: distinct from a known zero quantity, which prices as
\* BelowThreshold(0) rather than NotAssessed.
NoQtyInput == Input("extended-support-premium", ClusterEvid(45, MissingQty, 0), FullRates)
NoRateInput == Input("extended-support-premium", ClusterEvid(45, 100, 0), NoPremiumRates)
BoundaryInput == Input("extended-support-premium", ClusterEvid(45, 50, 0), FullRates)
InsideSupportInput == Input("extended-support-premium", ClusterEvid(0, 100, 0), FullRates)
ProfileInput == Input("idle-fargate-profile", ProfileEvid(200, 0, 0, 100), FullRates)
AllInputs == {ClusterInput, NoQtyInput, NoRateInput, BoundaryInput,
              InsideSupportInput, ProfileInput}

\* Missing quantity is its own state, never folded into 0; a known zero
\* quantity stays 0 and can only ever reach BelowThreshold.
Quantity(input) ==
    CASE input.check = "extended-support-premium" -> input.evid.hours
      [] input.check = "idle-fargate-profile" -> input.evid.idleHours

Rate(input) ==
    IF input.check = "extended-support-premium"
    THEN input.rates.premium
    ELSE input.rates.vcpu

QuantityMissing(input) == Quantity(input) = MissingQty
RateMissing(input) == Rate(input) = MissingRate

Eligible(input) == input.evid.kind = EligibleKind(input.check)

InsideSupport(input) == input.check = "extended-support-premium" /\ input.evid.ended <= 0
IdleBeyondLookback(input) ==
    input.check = "idle-fargate-profile"
    /\ input.evid.lastTask > LookbackDays
    /\ input.evid.tasks = 0

SignalReady(input) ==
    \/ (input.check = "extended-support-premium" /\ ~InsideSupport(input))
    \/ IdleBeyondLookback(input)

Delta(input) == Quantity(input) * Rate(input)

\* Mirrors the Rust gates exactly: eligibility, lifecycle/activity signal,
\* then quantity presence, rate presence, threshold.
Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF InsideSupport(input)
         THEN "not-eligible"
         ELSE IF ~SignalReady(input)
              THEN "not-eligible"
              ELSE IF QuantityMissing(input)
                   THEN "not-assessed"
                   ELSE IF RateMissing(input)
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
     input |-> Input("", ClusterEvid(0, 0, 0), Rates(MissingRate, MissingRate))]

Calls ==
    CASE Scenario = "happy" -> <<ClusterInput, ClusterInput>>
      [] Scenario = "failure" -> <<ClusterInput, NoQtyInput, NoRateInput>>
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
    /\ publication \in {<<n>> : n \in 0..400} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.evid.kind \in Kinds
         /\ input.evid.ended \in -1..60
         /\ (input.evid.hours \in {-1} \cup 0..200)
         /\ input.evid.lastTask \in 0..300
         /\ input.evid.tasks \in 0..2
         /\ (input.evid.idleHours \in {-1} \cup 0..200)
         /\ input.rates.premium \in RateDomain
         /\ input.rates.vcpu \in RateDomain
         /\ input.threshold = Threshold

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) \/ Classify(input) = "not-eligible")
    /\ Classify(ProfileInput) = "priced"
    /\ Classify(ClusterInput) = "priced"

SignalGatesEligibility ==
    \A input \in AllInputs :
        (input.check = "extended-support-premium" =>
            (InsideSupport(input) <=> Classify(input) = "not-eligible"))
    /\ Classify(InsideSupportInput) = "not-eligible"

\* With the lifecycle signal ready and both evidence legs present, the
\* threshold decision is exact on either side, matching the Rust gate order.
ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input) /\ SignalReady(input) /\ ~QuantityMissing(input) /\ ~RateMissing(input) =>
            (Classify(input) = "priced" <=> Delta(input) >= input.threshold)
            /\ (Classify(input) = "below-threshold" <=> Delta(input) < input.threshold))
    /\ Delta(ClusterInput) = 200
    /\ Delta(BoundaryInput) = 100
    /\ Delta(ProfileInput) = 200
    /\ Classify(BoundaryInput) = "priced"

\* A missing quantity observation is NotAssessed with no savings — it is
\* never recast as a known zero that would fall through to BelowThreshold.
NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ QuantityMissing(NoQtyInput)
    /\ Classify(NoQtyInput) = "not-assessed"
    /\ Classify(NoQtyInput) # "below-threshold"
    /\ PricedSavings(NoQtyInput) = 0
    /\ RateMissing(NoRateInput)
    /\ Classify(NoRateInput) = "not-assessed"
    /\ PricedSavings(NoRateInput) = 0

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
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ClusterInput)
    /\ history[2] = Result(ClusterInput)
    /\ history[1] = history[2]
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<200>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ QuantityMissing(history[2].input)
    \* The missing-quantity rejection never recasts as a zero-cost row.
    /\ history[2].classification # "below-threshold"
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ RateMissing(history[3].input)
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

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
\* Local Variables:
\* mode: tla
\* End:
