---- MODULE AssessmentWec207 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec207"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"off-hours-nonprod-runtime", "unmatched-reserved-instance"}
Classes == {"nonprod", "other"}
Kinds == {"AWS::EC2::Instance", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1
HoursDomain == {Missing, 0, 160, 200, 744, 745}
RateDomain == {Missing, 10000, 10000000, 1000000000}
Threshold == 40000

Base(check, class, hours, lookback, window, reservation, uncovered, line, rate, threshold) ==
    [check |-> check, class |-> class, kind |-> "AWS::EC2::Instance",
     instance_type_digest |-> 11, deployed_resource_digest |-> 7,
     hours |-> hours, lookback |-> lookback, window |-> window,
     reservation_scope |-> reservation, uncovered_scope |-> uncovered,
     line_observed |-> line, rate |-> rate, threshold |-> threshold,
     subject |-> "i-0abc1234", evidence |-> check, period |-> 7]

OffHours == Base("off-hours-nonprod-runtime", "nonprod", 200, 744, 160,
                 Missing, Missing, FALSE, 10000000, Threshold)
AtThreshold == Base("off-hours-nonprod-runtime", "nonprod", 200, 744, 160,
                    Missing, Missing, FALSE, 10000000, 40000)
NoLookback == Base("off-hours-nonprod-runtime", "nonprod", 200, Missing, 160,
                   Missing, Missing, FALSE, 10000000, Threshold)
Unmatched == Base("unmatched-reserved-instance", "other", 200, 744, Missing,
                  7, 7, TRUE, 10000000, Threshold)
NoRate == Base("off-hours-nonprod-runtime", "nonprod", 200, 744, 160,
               Missing, Missing, FALSE, Missing, Threshold)
NoCoverage == Base("unmatched-reserved-instance", "other", 200, 744, Missing,
                   7, 8, TRUE, 10000000, Threshold)
PartialUnmatched == [Unmatched EXCEPT !.hours = Missing, !.lookback = Missing]
NoInstance == [Unmatched EXCEPT !.instance_type_digest = Missing]
NoDeployed == [Unmatched EXCEPT !.deployed_resource_digest = Missing]
OtherClass == Base("off-hours-nonprod-runtime", "other", 200, 744, 160,
                   Missing, Missing, FALSE, 10000000, Threshold)
OtherKind == [OffHours EXCEPT !.kind = "other"]

AllInputs == {OffHours, AtThreshold, NoLookback, Unmatched, NoRate,
              NoCoverage, PartialUnmatched, NoInstance, NoDeployed,
              OtherClass, OtherKind}
Calls == CASE Scenario = "happy" -> <<OffHours, Unmatched>>
          [] Scenario = "failure" ->
              <<OffHours, NoLookback, OffHours, PartialUnmatched, Unmatched>>
          [] Scenario = "edge" -> <<AtThreshold>>
CallLimit == Len(Calls)

Eligible(input) ==
    input.kind = "AWS::EC2::Instance"
    /\ (input.check = "unmatched-reserved-instance" \/ input.class = "nonprod")

RequiredPresent(input) ==
    /\ input.rate >= 0
    /\ input.deployed_resource_digest >= 0
    /\ IF input.check = "off-hours-nonprod-runtime"
       THEN input.hours >= 0 /\ input.lookback >= 0 /\ input.window >= 0
            /\ input.hours <= input.lookback /\ input.window <= input.lookback
            /\ input.instance_type_digest >= 0
       ELSE input.hours >= 0 /\ input.lookback >= 0
            /\ input.hours <= input.lookback
            /\ input.instance_type_digest >= 0
            /\ input.reservation_scope >= 0
            /\ input.reservation_scope = input.uncovered_scope
            /\ input.line_observed

Delta(input) ==
    IF input.check = "off-hours-nonprod-runtime"
    THEN ((input.hours - input.window) * input.rate) \div 10000
    ELSE (input.hours * input.rate) \div 10000

Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
         THEN "priced" ELSE "below-threshold"

Savings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
Result(input) == [classification |-> Classify(input), savings |-> Savings(input), input |-> input]
NoResult == [classification |-> "not-eligible", savings |-> 0, input |-> OtherClass]
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
PublicationDomain == {<<>>} \cup {<<Savings(i)>> : i \in AllInputs}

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
                            THEN <<result.savings>> ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(history) <= CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ publication \in PublicationDomain
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.class \in Classes
        /\ input.hours \in HoursDomain
        /\ input.lookback \in HoursDomain
        /\ input.window \in HoursDomain
        /\ input.rate \in RateDomain
        /\ input.instance_type_digest \in {Missing, 11}
        /\ input.deployed_resource_digest \in {Missing, 7}
        /\ input.reservation_scope \in {Missing, 7, 8}
        /\ input.uncovered_scope \in {Missing, 7, 8}
        /\ input.line_observed \in BOOLEAN
        /\ input.threshold = Threshold
        /\ input.subject = "i-0abc1234"
        /\ input.period = 7

EvidenceTypes ==
    /\ OffHours.check # Unmatched.check
    /\ OffHours.evidence # Unmatched.evidence
    /\ OffHours.subject = Unmatched.subject
    /\ OffHours.period = Unmatched.period
    /\ OffHours.lookback = 744
    /\ NoLookback.lookback = Missing
    /\ NoCoverage.reservation_scope # NoCoverage.uncovered_scope
    /\ Unmatched.hours = 200 /\ Unmatched.lookback = 744
    /\ Unmatched.instance_type_digest # Missing
    /\ Unmatched.deployed_resource_digest # Missing
    /\ PartialUnmatched.hours = Missing /\ PartialUnmatched.lookback = Missing
    /\ NoInstance.instance_type_digest = Missing
    /\ NoDeployed.deployed_resource_digest = Missing

EligibilityIsolatesCheck ==
    /\ Classify(OffHours) = "priced"
    /\ Classify(Unmatched) = "priced"
    /\ Classify(OtherClass) = "not-eligible"
    /\ Classify(OtherKind) = "not-eligible"
    /\ OffHours.check # Unmatched.check

ThresholdEitherSide ==
    /\ Classify(AtThreshold) = "priced"
    /\ Delta(AtThreshold) = Threshold
    /\ \A input \in AllInputs:
        Classify(input) = "priced" <=>
            (Eligible(input) /\ RequiredPresent(input)
             /\ Delta(input) > 0 /\ Delta(input) >= input.threshold)

NotAssessedHasNoSavings ==
    /\ Classify(NoRate) = "not-assessed"
    /\ Classify(NoLookback) = "not-assessed"
    /\ Classify(NoCoverage) = "not-assessed"
    /\ Classify(PartialUnmatched) = "not-assessed"
    /\ Classify(NoInstance) = "not-assessed"
    /\ Classify(NoDeployed) = "not-assessed"
    /\ \A input \in AllInputs: Classify(input) = "not-assessed" => Savings(input) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs: Classify(input) = "priced" => Savings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history): history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(OffHours) /\ history[1].savings = 40000
    /\ history[2] = Result(Unmatched) /\ history[2].savings = 200000
    /\ Delta(Unmatched) = (Unmatched.hours * Unmatched.rate) \div 10000
    /\ public_result = history[2] /\ consumer_result = history[2]
    /\ publication = <<200000>>

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = Result(OffHours) /\ history[1].classification = "priced"
    /\ history[2] = Result(NoLookback) /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(OffHours) /\ history[3].classification = "priced"
    /\ history[4] = Result(PartialUnmatched)
    /\ history[4].classification = "not-assessed" /\ history[4].savings = 0
    /\ history[5] = Result(Unmatched) /\ history[5].classification = "priced"
    /\ history[5].savings = 200000
    /\ public_result = history[5] /\ consumer_result = history[5]
    /\ publication = <<200000>>

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(AtThreshold) /\ history[1].savings = Threshold
    /\ Delta(AtThreshold) = Threshold
    /\ public_result = history[1] /\ consumer_result = history[1]
    /\ publication = <<Threshold>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
