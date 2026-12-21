---- MODULE AssessmentWrds04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "binding"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwrds04"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"wrds04.oversized_serverless_minimum", "wrds04.provisioned_iops_headroom"}
Classes == {"serverless", "provisioned"}
Kinds == {"AWS::RDS::DBCluster", "AWS::RDS::DBInstance", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible", "protected", "invalid-query", "unpriced"}
Missing == -1
UtilDomain == {Missing, 0, 2, 3, 4, 5, 8000, 12000, 47617}
LookbackDomain == {Missing, 0, 744}
RateDomain == {Missing, 1, 1000, 100000}
ConfiguredDomain == {Missing, 0, 2, 4, 5, 8, 64, 4000}
Threshold == 2

Base(check, kind, observed, lookback, configured, protected, rate, threshold) ==
    [check |-> check, kind |-> kind,
     observed |-> observed, lookback |-> lookback, configured |-> configured,
     protected |-> protected, rate |-> rate, threshold |-> threshold,
     deployed_resource_digest |-> 7,
     subject |-> "db-0abc1234", evidence |-> check, period |-> 7,
     product_dimensions_match |-> TRUE, observed_day |-> 31, observed_hour |-> 12,
     source_day |-> 31, effective_day |-> 1, effective_hour |-> 0]

Serverless == Base("wrds04.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                   4, 744, 64, FALSE, 1000, Threshold)
AtThreshold == Base("wrds04.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                    2, 744, 4, FALSE, 1000, Threshold)
NoLookback == Base("wrds04.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                   2, Missing, 8, FALSE, 1000, Threshold)
NoConfigured == Base("wrds04.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                     2, 744, Missing, FALSE, 1000, Threshold)
Iops == Base("wrds04.provisioned_iops_headroom", "AWS::RDS::DBInstance",
             4, 744, 64, FALSE, 1000, Threshold)
IopsAtThreshold == Base("wrds04.provisioned_iops_headroom", "AWS::RDS::DBInstance",
                        2, 744, 4, FALSE, 1000, Threshold)
NoRate == Base("wrds04.oversized_serverless_minimum", "AWS::RDS::DBCluster",
               2, 744, 8, FALSE, Missing, Threshold)
Protected == Base("wrds04.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                  2, 744, 8, TRUE, 1000, Threshold)
NoDeployed == [Serverless EXCEPT !.deployed_resource_digest = Missing]
WrongKind == [Serverless EXCEPT !.kind = "AWS::RDS::DBInstance"]
OtherKind == [Serverless EXCEPT !.kind = "other"]
ZeroLookback == [Serverless EXCEPT !.lookback = 0]
ZeroConfigured == [Serverless EXCEPT !.configured = 0]
OverInterval == [Serverless EXCEPT !.observed = 47617]
\* High observations remain valid quantities; they produce negative headroom instead of
\* relying on a product-independent physical-capacity bound.
NegativeObserved == [Serverless EXCEPT !.observed = -1]
BigObserved == [Iops EXCEPT !.observed = 1000000000]
WrongProductDimensions == [Serverless EXCEPT !.product_dimensions_match = FALSE]
LateSameDayOffer == [Serverless EXCEPT !.effective_day = 31, !.effective_hour = 18]
EarlySameDayOffer == [Serverless EXCEPT !.effective_day = 31, !.effective_hour = 11]

AllInputs == {Serverless, AtThreshold, NoLookback, NoConfigured, Iops,
              IopsAtThreshold, NoRate, Protected, NoDeployed, WrongKind,
              OtherKind, ZeroLookback, ZeroConfigured, OverInterval,
              NegativeObserved, BigObserved, WrongProductDimensions,
              LateSameDayOffer, EarlySameDayOffer}
Calls == CASE Scenario = "happy" -> <<Serverless, Iops>>
          [] Scenario = "failure" ->
              <<Serverless, NoLookback, Serverless, NoConfigured, Protected,
                NoDeployed, Iops>>
          [] Scenario = "edge" -> <<AtThreshold, IopsAtThreshold>>
          [] Scenario = "binding" -> <<WrongProductDimensions, Serverless,
                                         LateSameDayOffer, EarlySameDayOffer>>
CallLimit == Len(Calls)

Eligible(input) ==
    /\ input.kind # "other"
    /\ IF input.check = "wrds04.oversized_serverless_minimum"
       THEN input.kind = "AWS::RDS::DBCluster"
       ELSE input.kind = "AWS::RDS::DBInstance"

RequiredPresent(input) ==
    /\ input.rate >= 0
    /\ input.deployed_resource_digest >= 0
    /\ input.lookback > 0
    /\ input.configured > 0
    /\ input.observed >= 0

Excess(input) == input.configured - input.observed * input.threshold

Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.protected THEN "protected"
    ELSE IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF input.threshold <= 0 THEN "not-assessed"
    ELSE IF Excess(input) > 0 THEN "priced" ELSE "below-threshold"

ProjectionClass(input) ==
    IF ~input.product_dimensions_match THEN "invalid-query"
    ELSE IF input.source_day > input.observed_day
         \/ (input.source_day = input.observed_day
             /\ input.effective_day = input.observed_day
             /\ input.effective_hour > input.observed_hour)
         THEN "unpriced"
    ELSE Classify(input)

Savings(input) ==
    IF ProjectionClass(input) = "priced" THEN Excess(input) * input.rate ELSE 0
Result(input) == [classification |-> ProjectionClass(input), savings |-> Savings(input), input |-> input]
NoResult == [classification |-> "not-eligible", savings |-> 0, input |-> OtherKind]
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
        /\ input.observed \in UtilDomain \cup {1000000000}
        /\ input.lookback \in LookbackDomain
        /\ input.configured \in ConfiguredDomain
        /\ input.rate \in RateDomain
        /\ input.threshold = Threshold
        /\ input.protected \in BOOLEAN
        /\ input.deployed_resource_digest \in {Missing, 7}
        /\ input.product_dimensions_match \in BOOLEAN
        /\ input.observed_day \in {31}
        /\ input.observed_hour \in {11, 12}
        /\ input.source_day \in {31}
        /\ input.effective_day \in {1, 31}
        /\ input.effective_hour \in {0, 11, 18}
        /\ input.subject = "db-0abc1234"
        /\ input.period = 7

EvidenceTypes ==
    /\ WrongProductDimensions.product_dimensions_match = FALSE
    /\ Serverless.threshold = Threshold
    /\ Iops.threshold = Threshold
    /\ Serverless.check = "wrds04.oversized_serverless_minimum"
    /\ Iops.check = "wrds04.provisioned_iops_headroom"
    /\ LateSameDayOffer.observed_hour = 12
    /\ LateSameDayOffer.effective_day = 31
    /\ LateSameDayOffer.effective_hour = 18
    /\ EarlySameDayOffer.observed_hour = 12
    /\ EarlySameDayOffer.effective_day = 31
    /\ EarlySameDayOffer.effective_hour = 11
    /\ Serverless.product_dimensions_match
    /\ Serverless.check # Iops.check
    /\ Serverless.evidence # Iops.evidence
    /\ Serverless.subject = Iops.subject
    /\ Serverless.period = Iops.period
    /\ Serverless.lookback = 744 /\ Iops.lookback = 744
    /\ NoLookback.lookback = Missing
    /\ NoConfigured.configured = Missing
    /\ NoRate.rate = Missing
    /\ Protected.protected
    /\ NoDeployed.deployed_resource_digest = Missing
    /\ WrongKind.kind = "AWS::RDS::DBInstance"
    /\ OtherKind.kind = "other"
    /\ ZeroLookback.lookback = 0
    /\ ZeroConfigured.configured = 0
    /\ OverInterval.observed = 47617
    /\ OverInterval.configured = 64
    /\ OverInterval.threshold = 2
    /\ OverInterval.configured - OverInterval.observed * OverInterval.threshold = -95170
    /\ Classify(OverInterval) = "below-threshold"
    /\ Savings(OverInterval) = 0
    /\ NegativeObserved.observed = -1
    /\ BigObserved.observed = 1000000000

EligibilityIsolatesCheck ==
    /\ Classify(Serverless) = "priced"
    /\ Classify(Iops) = "priced"
    /\ Classify(WrongKind) = "not-eligible"
    /\ Classify(OtherKind) = "not-eligible"
    /\ Serverless.check # Iops.check

ThresholdEitherSide ==
    /\ \A input \in AllInputs:
        Classify(input) = "priced" <=>
            (Eligible(input) /\ ~input.protected /\ RequiredPresent(input)
             /\ Excess(input) > 0)
    /\ Classify(AtThreshold) = "below-threshold"
    /\ Classify(IopsAtThreshold) = "below-threshold"
    /\ Classify([Serverless EXCEPT !.observed = 4, !.configured = 4]) = "below-threshold"
    /\ Classify([Iops EXCEPT !.observed = 4, !.configured = 4]) = "below-threshold"
    /\ Classify([Serverless EXCEPT !.observed = 2, !.configured = 8]) = "priced"
    /\ Classify([Iops EXCEPT !.observed = 2, !.configured = 8]) = "priced"
    /\ Excess(AtThreshold) = 0 /\ Excess(IopsAtThreshold) = 0

NotAssessedHasNoSavings ==
    /\ Classify(NoLookback) = "not-assessed"
    /\ Classify(NoConfigured) = "not-assessed"
    /\ Classify(NoRate) = "not-assessed"
    /\ Classify(NoDeployed) = "not-assessed"
    /\ Classify(ZeroLookback) = "not-assessed"
    /\ Classify(ZeroConfigured) = "not-assessed"
    /\ Classify(OverInterval) = "below-threshold"
    /\ Savings(OverInterval) = 0
    /\ Classify(NegativeObserved) = "not-assessed"
    /\ Classify(BigObserved) = "below-threshold"
    /\ Savings(BigObserved) = 0
    /\ \A input \in AllInputs: Classify(input) = "not-assessed" => Savings(input) = 0
    /\ \A input \in AllInputs: Classify(input) = "protected" => Savings(input) = 0

PricedSavingsEqualsExcessTimesRate ==
    \A input \in AllInputs:
        ProjectionClass(input) = "priced" => Savings(input) = Excess(input) * input.rate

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

NoInvalidQueryOrFutureOfferSavings ==
    \A input \in AllInputs:
        (ProjectionClass(input) = "invalid-query" \/ ProjectionClass(input) = "unpriced")
            => Savings(input) = 0

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(Serverless) /\ history[1].savings = 56000
    /\ history[2] = Result(Iops) /\ history[2].savings = 56000
    /\ public_result = history[2] /\ consumer_result = history[2]
    /\ publication = <<56000>>

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 7
    /\ history[1] = Result(Serverless) /\ history[1].classification = "priced"
    /\ history[2] = Result(NoLookback) /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(Serverless) /\ history[3].classification = "priced"
    /\ history[4] = Result(NoConfigured) /\ history[4].classification = "not-assessed"
    /\ history[5] = Result(Protected) /\ history[5].classification = "protected"
    /\ history[5].savings = 0
    /\ history[6] = Result(NoDeployed) /\ history[6].classification = "not-assessed"
    /\ history[7] = Result(Iops) /\ history[7].classification = "priced"
    /\ history[7].savings = 56000
    /\ public_result = history[7] /\ consumer_result = history[7]
    /\ publication = <<56000>>

BindingWitness ==
    /\ Scenario = "binding" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(WrongProductDimensions)
    /\ history[1].classification = "invalid-query" /\ history[1].savings = 0
    /\ history[2] = Result(Serverless) /\ history[2].classification = "priced"
    /\ history[2].savings = 56000
    /\ history[3] = Result(LateSameDayOffer)
    /\ history[3].classification = "unpriced" /\ history[3].savings = 0
    /\ history[4] = Result(EarlySameDayOffer)
    /\ history[4].classification = "priced" /\ history[4].savings = 56000
    /\ public_result = history[4] /\ consumer_result = history[4]
    /\ publication = <<56000>>

NotReachedBinding == ~BindingWitness

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(AtThreshold)
    /\ history[1].classification = "below-threshold" /\ history[1].savings = 0
    /\ history[2] = Result(IopsAtThreshold)
    /\ history[2].classification = "below-threshold" /\ history[2].savings = 0
    /\ public_result = history[2] /\ consumer_result = history[2]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
