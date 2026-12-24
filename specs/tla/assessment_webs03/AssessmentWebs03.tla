---- MODULE AssessmentWebs03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwebs03"

Checks == {"excess-gp3-throughput", "excess-gp3-iops"}
VolumeTypes == {"gp2", "gp3", "io1", "io2"}
Classifications ==
    {"priced", "no-finding", "no-economic-claim", "not-assessed", "not-eligible"}
MissingRate == -1
MissingObs == -1
RateDomain == {MissingRate, 2, 3}
ObsDomain == {MissingObs} \cup 0..40000
ProvDomain == 0..20000
IopsDomain == 0..40000

ThroughputFloor == 125
IopsFloor == 3000

CheckFloor(check) ==
    IF check = "excess-gp3-throughput" THEN ThroughputFloor ELSE IopsFloor

Gp3Vol(tp, iops) == [type |-> "gp3", tp |-> tp, iops |-> iops]
Gp2Vol(tp, iops) == [type |-> "gp2", tp |-> tp, iops |-> iops]

Rates(tp, iops) == [tp |-> tp, iops |-> iops]
FullRates == Rates(2, 3)
NoTpRates == Rates(MissingRate, 3)

Input(check, vol, obs_tp, obs_iops, rates) ==
    [check |-> check, vol |-> vol, obs_tp |-> obs_tp, obs_iops |-> obs_iops,
     rates |-> rates]

TpPriced == Input("excess-gp3-throughput", Gp3Vol(500, 0), 125, 0, FullRates)
IopsPriced == Input("excess-gp3-iops", Gp3Vol(0, 16000), 0, 4000, FullRates)
TpBoundary == Input("excess-gp3-throughput", Gp3Vol(500, 0), 399, 0, FullRates)
TpNoFinding == Input("excess-gp3-throughput", Gp3Vol(500, 0), 400, 0, FullRates)
TpMissingObs == Input("excess-gp3-throughput", Gp3Vol(500, 0), MissingObs, 0, FullRates)
TpNoRate == Input("excess-gp3-throughput", Gp3Vol(500, 0), 125, 0, NoTpRates)
Gp2WrongClass == Input("excess-gp3-throughput", Gp2Vol(500, 0), 125, 0, FullRates)

AllInputs ==
    {TpPriced, IopsPriced, TpBoundary, TpNoFinding, TpMissingObs, TpNoRate,
     Gp2WrongClass}

ObsOf(input) ==
    IF input.check = "excess-gp3-throughput" THEN input.obs_tp ELSE input.obs_iops

RateOfFixed(input) ==
    IF input.check = "excess-gp3-throughput" THEN input.rates.tp ELSE input.rates.iops

ProvOf(input) ==
    IF input.check = "excess-gp3-throughput" THEN input.vol.tp ELSE input.vol.iops

Eligible(input) == input.vol.type = "gp3"

ObsPresent(input) == ObsOf(input) # MissingObs

Headroom(obs) == (5 * obs + 3) \div 4

Target(input) ==
    LET head == Headroom(ObsOf(input))
        floor == CheckFloor(input.check)
    IN IF head > floor THEN head ELSE floor

Removable(input) ==
    LET diff == ProvOf(input) - Target(input)
    IN IF diff > 0 THEN diff ELSE 0

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF ~ObsPresent(input)
         THEN "not-assessed"
         ELSE IF Removable(input) = 0
              THEN "no-finding"
              ELSE IF RateOfFixed(input) = MissingRate
                   THEN "no-economic-claim"
                   ELSE "priced"

SavingsOf(input) ==
    IF Classify(input) = "priced"
    THEN Removable(input) * RateOfFixed(input)
    ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> SavingsOf(input),
     removable |-> Removable(input),
     target |-> Target(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     removable |-> 0,
     target |-> 0,
     input |-> Input("", Gp3Vol(0, 0), MissingObs, MissingObs,
                      Rates(MissingRate, MissingRate))]

Calls ==
    CASE Scenario = "happy" -> <<TpPriced, IopsPriced>>
      [] Scenario = "failure" -> <<TpPriced, TpMissingObs>>
      [] Scenario = "edge" -> <<TpBoundary, TpNoFinding>>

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
    /\ publication \in {<<n>> : n \in 0..60000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.vol.type \in VolumeTypes
         /\ input.vol.tp \in ProvDomain
         /\ input.vol.iops \in IopsDomain
         /\ input.obs_tp \in ObsDomain
         /\ input.obs_iops \in ObsDomain
         /\ input.rates.tp \in RateDomain
         /\ input.rates.iops \in RateDomain
    /\ TpPriced.vol.tp = 500
    /\ TpPriced.obs_tp = 125
    /\ IopsPriced.vol.iops = 16000
    /\ IopsPriced.obs_iops = 4000
    /\ TpBoundary.obs_tp = 399
    /\ TpNoFinding.obs_tp = 400

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        /\ (Eligible(input) <=> Classify(input) # "not-eligible")
        /\ (Eligible(input) => Classify(input) # "not-eligible")
    /\ Classify(Gp2WrongClass) = "not-eligible"

ZeroBoundaryExact ==
    \A input \in AllInputs :
        (ObsPresent(input) =>
            (Removable(input) = 0 <=> ProvOf(input) <= Target(input)))
    /\ Target(TpPriced) = 157
    /\ Removable(TpPriced) = 343
    /\ Target(IopsPriced) = 5000
    /\ Removable(IopsPriced) = 11000
    /\ Target(TpBoundary) = 499
    /\ Removable(TpBoundary) = 1
    /\ Target(TpNoFinding) = 500
    /\ Removable(TpNoFinding) = 0

CeilingExactBounded ==
    \A obs \in 0..2000 :
        LET x == 5 * obs + 3
            head == x \div 4
        IN /\ head * 4 >= 5 * obs
           /\ head * 4 < 5 * obs + 4

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => SavingsOf(input) = 0
    /\ Classify(TpMissingObs) = "not-assessed"
    /\ SavingsOf(TpMissingObs) = 0

NoFindingHasZeroRemovable ==
    \A input \in AllInputs :
        Classify(input) = "no-finding" => Removable(input) = 0
    /\ Classify(TpNoFinding) = "no-finding"

NoEconomicClaimHasPositiveRemovable ==
    \A input \in AllInputs :
        Classify(input) = "no-economic-claim" => Removable(input) > 0
    /\ Classify(TpNoRate) = "no-economic-claim"
    /\ Removable(TpNoRate) = 343

PricedSavingsEqualsRemovableTimesRate ==
    \A input \in AllInputs :
        Classify(input) = "priced" =>
            SavingsOf(input) = Removable(input) * RateOfFixed(input)
    /\ SavingsOf(TpPriced) = 686
    /\ SavingsOf(IopsPriced) = 33000
    /\ SavingsOf(TpBoundary) = 2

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
    /\ (public_result.classification = "no-finding" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "no-economic-claim" => publication = <<>>)
    /\ (public_result.classification = "priced" =>
          publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(TpPriced)
    /\ history[2] = Result(IopsPriced)
    /\ history[1].classification = "priced"
    /\ history[1].removable = 343
    /\ history[1].savings = 686
    /\ history[2].classification = "priced"
    /\ history[2].removable = 11000
    /\ history[2].savings = 33000
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<33000>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(TpPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 686
    /\ history[2] = Result(TpMissingObs)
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
    /\ history[1] = Result(TpBoundary)
    /\ history[1].classification = "priced"
    /\ history[1].removable = 1
    /\ history[1].savings = 2
    /\ history[2] = Result(TpNoFinding)
    /\ history[2].classification = "no-finding"
    /\ history[2].removable = 0
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====