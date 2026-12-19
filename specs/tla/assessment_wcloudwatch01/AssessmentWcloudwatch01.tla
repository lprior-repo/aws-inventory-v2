---- MODULE AssessmentWcloudwatch01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcloudwatch01"
ConsumerID == "aws-inventory-v2-aitssavings"

Checks == {"infinite-log-retention", "stale-billed-storage"}
ResourceKinds == {"log-group", "log-stream"}
MissingRate == -1
RateDomain == {MissingRate, 2, 3}
IndefiniteRetention == -2

StaleAfterDays == 90
RetainFlagThreshold == 100
StaleFlagThreshold == 100
RecommendedRetentionDays == 365

LogGroup(retention, days_ago, gib) ==
    [kind |-> "log-group", retention |-> retention, days_ago |-> days_ago, gib |-> gib]
LogStream(gib) ==
    [kind |-> "log-stream", retention |-> IndefiniteRetention, days_ago |-> 0, gib |-> gib]

Rates(rate) == [storage |-> rate]
FullRates == Rates(2)
NoRates == Rates(MissingRate)

Policy ==
    [retain_threshold |-> RetainFlagThreshold,
     stale_threshold |-> StaleFlagThreshold,
     stale_after |-> StaleAfterDays,
     recommended |-> RecommendedRetentionDays]

Input(check, ev, rates) ==
    [check |-> check, ev |-> ev, rates |-> rates, policy |-> Policy]

InfPricedInput == Input("infinite-log-retention", LogGroup(IndefiniteRetention, 5, 100), FullRates)
StalePricedInput == Input("stale-billed-storage", LogGroup(365, 200, 100), FullRates)
InfNoRateInput == Input("infinite-log-retention", LogGroup(IndefiniteRetention, 5, 100), NoRates)
ActiveInput == Input("stale-billed-storage", LogGroup(365, 90, 100), FullRates)
BoundaryInput == Input("infinite-log-retention", LogGroup(IndefiniteRetention, 5, 50), FullRates)
BelowBoundaryInput == Input("infinite-log-retention", LogGroup(IndefiniteRetention, 5, 49), FullRates)
StreamInput == Input("infinite-log-retention", LogStream(100), FullRates)
AllInputs == {InfPricedInput, StalePricedInput, InfNoRateInput, ActiveInput,
               BoundaryInput, BelowBoundaryInput, StreamInput}

MonthlyCost(input) == input.ev.gib * input.rates.storage

InfiniteSignal(input) == input.ev.retention = IndefiniteRetention
StaleSignal(input) == input.ev.days_ago > Policy.stale_after
RatesPresent(input) == input.rates.storage # MissingRate

Classify(input) ==
    IF input.ev.kind # "log-group"
    THEN "not-eligible"
    ELSE IF input.check = "infinite-log-retention"
         THEN IF ~InfiniteSignal(input)
              THEN "not-eligible"
              ELSE IF ~RatesPresent(input)
                   THEN "not-assessed"
                   ELSE IF MonthlyCost(input) >= RetainFlagThreshold
                        THEN "priced"
                        ELSE "below-threshold"
         ELSE IF ~StaleSignal(input)
              THEN "not-eligible"
              ELSE IF ~RatesPresent(input)
                   THEN "not-assessed"
                   ELSE IF MonthlyCost(input) >= StaleFlagThreshold
                        THEN "priced"
                        ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN MonthlyCost(input) ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> Input("", LogStream(0), Rates(MissingRate))]

Calls ==
    CASE Scenario = "happy" -> <<InfPricedInput, StalePricedInput>>
      [] Scenario = "failure" -> <<InfPricedInput, InfNoRateInput>>
      [] Scenario = "edge" -> <<BoundaryInput, BelowBoundaryInput>>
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
    /\ publication \in {<<n>> : n \in 0..1000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.ev.kind \in ResourceKinds
         /\ input.ev.retention \in {IndefiniteRetention} \cup 0..1000
         /\ input.ev.days_ago \in 0..1000
         /\ input.ev.gib \in 0..1000
         /\ input.rates.storage \in RateDomain
         /\ input.policy = Policy
    /\ \A ev \in {LogGroup(IndefiniteRetention, 5, 100), LogGroup(365, 200, 100),
                  LogGroup(365, 90, 100), LogGroup(IndefiniteRetention, 5, 50),
                  LogGroup(IndefiniteRetention, 5, 49), LogStream(100)} :
         /\ ev.gib \in 0..1000

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Classify(input) # "not-eligible" => input.ev.kind = "log-group")
    /\ Classify(StreamInput) = "not-eligible"
    /\ Classify(ActiveInput) = "not-eligible"
    /\ Classify(Input("infinite-log-retention", LogGroup(365, 200, 100), FullRates))
       = "not-eligible"
    /\ Classify(InfPricedInput) = "priced"
    /\ Classify(StalePricedInput) = "priced"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (input.ev.kind = "log-group"
         /\ ((input.check = "infinite-log-retention" => InfiniteSignal(input))
             /\ (input.check = "stale-billed-storage" => StaleSignal(input)))
         /\ RatesPresent(input) =>
            (Classify(input) = "priced" <=> MonthlyCost(input) >=
                IF input.check = "infinite-log-retention"
                THEN RetainFlagThreshold ELSE StaleFlagThreshold)
            /\ (Classify(input) = "below-threshold" <=> MonthlyCost(input) <
                IF input.check = "infinite-log-retention"
                THEN RetainFlagThreshold ELSE StaleFlagThreshold))
    /\ MonthlyCost(InfPricedInput) = 200
    /\ MonthlyCost(BoundaryInput) = RetainFlagThreshold
    /\ Classify(BoundaryInput) = "priced"
    /\ Classify(BelowBoundaryInput) = "below-threshold"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(InfNoRateInput) = "not-assessed"
    /\ PricedSavings(InfNoRateInput) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = MonthlyCost(input)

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
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(InfPricedInput)
    /\ history[2] = Result(StalePricedInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[2].classification = "priced"
    /\ history[2].savings = 200
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<200>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(InfPricedInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[2] = Result(InfNoRateInput)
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
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ MonthlyCost(BoundaryInput) = RetainFlagThreshold
    /\ history[2] = Result(BelowBoundaryInput)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====