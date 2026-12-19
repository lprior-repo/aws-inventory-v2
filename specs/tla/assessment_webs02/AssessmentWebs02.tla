---- MODULE AssessmentWebs02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwebs02"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"gp2-to-gp3", "io1-to-io2"}
VolumeTypes == {"gp2", "gp3", "io1", "io2"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 6, 8, 9, 10, 12}

BaselineIncludedIops == 3000
BaselineExcessIopsRate == 1
Threshold == 100

SourceRate(check) == IF check = "gp2-to-gp3" THEN "gp2" ELSE "io1"
CheckSource(check) == IF check = "gp2-to-gp3" THEN "gp2" ELSE "io1"

Gp2Vol(gib, iops) ==
    [type |-> "gp2", gib |-> gib, iops |-> iops]
Io1Vol(gib, iops) ==
    [type |-> "io1", gib |-> gib, iops |-> iops]
Gp3Vol(gib) ==
    [type |-> "gp3", gib |-> gib, iops |-> 0]

Rates(g2, g3, io1, io2) ==
    [gp2 |-> g2, gp3 |-> g3, io1 |-> io1, io2 |-> io2]
FullRates == Rates(10, 8, 12, 9)
NoGp2Rates == Rates(MissingRate, 8, 12, 9)

Input(check, vol, rates) ==
    [check |-> check, vol |-> vol, rates |-> rates, threshold |-> Threshold]

Gp2Input == Input("gp2-to-gp3", Gp2Vol(100, 0), FullRates)
NoGp2Input == Input("gp2-to-gp3", Gp2Vol(100, 0), NoGp2Rates)
BoundaryInput == Input("gp2-to-gp3", Gp2Vol(50, 0), FullRates)
Io1Input == Input("io1-to-io2", Io1Vol(100, 0), FullRates)
Gp3Input == Input("gp2-to-gp3", Gp3Vol(100), FullRates)
AllInputs == {Gp2Input, NoGp2Input, BoundaryInput, Io1Input, Gp3Input}

ExcessIopsCost(vol) ==
    IF vol.iops > BaselineIncludedIops
    THEN (vol.iops - BaselineIncludedIops) * BaselineExcessIopsRate
    ELSE 0

SourceRateOf(input) == IF input.check = "gp2-to-gp3" THEN input.rates.gp2 ELSE input.rates.io1
TargetRateOf(input) == IF input.check = "gp2-to-gp3" THEN input.rates.gp3 ELSE input.rates.io2

Eligible(input) == input.vol.type = CheckSource(input.check)
RatesPresent(input) ==
    /\ SourceRateOf(input) # MissingRate
    /\ TargetRateOf(input) # MissingRate

Delta(input) ==
    IF input.check = "gp2-to-gp3"
    THEN input.vol.gib * input.rates.gp2
         - (input.vol.gib * input.rates.gp3 + ExcessIopsCost(input.vol))
    ELSE input.vol.gib * input.rates.io1 - input.vol.gib * input.rates.io2

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF ~RatesPresent(input)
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
     input |-> Input("", Gp3Vol(0), Rates(MissingRate, MissingRate, MissingRate, MissingRate))]

Calls ==
    CASE Scenario = "happy" -> <<Gp2Input, Gp2Input>>
      [] Scenario = "failure" -> <<Gp2Input, NoGp2Input>>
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
    /\ publication \in {<<n>> : n \in 0..1000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.vol.type \in VolumeTypes
         /\ input.vol.gib \in 0..1000
         /\ input.vol.iops \in 0..10000
         /\ input.rates.gp2 \in RateDomain
         /\ input.rates.gp3 \in RateDomain
         /\ input.rates.io1 \in RateDomain
         /\ input.rates.io2 \in RateDomain
         /\ input.threshold = Threshold
    /\ \A vol \in {Gp2Vol(100,0), Gp2Vol(50,0), Io1Vol(100,0), Gp3Vol(100)} :
         /\ vol.gib \in 0..1000

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(Gp3Input) = "not-eligible"
    /\ Classify(Io1Input) = "priced"
    /\ Classify(Gp2Input) = "priced"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input) /\ RatesPresent(input) =>
            (Classify(input) = "priced" <=> Delta(input) >= input.threshold)
            /\ (Classify(input) = "below-threshold" <=> Delta(input) < input.threshold))
    /\ Delta(Gp2Input) = 200
    /\ Delta(BoundaryInput) = 100
    /\ Delta(Io1Input) = 300
    /\ Classify(Gp2Input) = "priced"
    /\ Classify(BoundaryInput) = "priced"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(NoGp2Input) = "not-assessed"
    /\ PricedSavings(NoGp2Input) = 0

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
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(Gp2Input)
    /\ history[2] = Result(Gp2Input)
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
    /\ Len(history) = 2
    /\ history[1] = Result(Gp2Input)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[2] = Result(NoGp2Input)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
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