---- MODULE AssessmentWrds04 ----
EXTENDS Integers, Naturals, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "binding"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwrds04"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"rds.oversized_serverless_minimum", "rds.provisioned_iops_headroom"}
Classes == {"serverless", "provisioned"}
Kinds == {"AWS::RDS::DBCluster", "AWS::RDS::DBInstance", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible", "protected", "invalid-query", "unpriced", "not-current-finding"}
UtilDomain == {-1, 0, 40, 96, 120, 121, 2500, 3200, 7999, 8000, 8001, 47617, 1000000000}
LookbackDomain == {-1, 0, 1, 719, 720}
ScaledRateDomain == {0, 1, 10000000}
RateDomain == {-1, 0, 720000, 1000}

ConfiguredDomain == {-1, 0, 4, 8, 16, 10000}
Threshold(check) == IF check = "rds.oversized_serverless_minimum" THEN 16 ELSE 10000

MonthlyUnitRate(scaled, serverless) ==
    IF scaled <= 0 THEN -1

    ELSE IF serverless
         THEN LET whole == scaled \div 10000
                  remainder == scaled % 10000
                  partial == remainder * 720
              IN IF partial % 10000 = 0
                 THEN whole * 720 + partial \div 10000
                 ELSE -1
         ELSE IF scaled % 10000 = 0
              THEN scaled \div 10000
              ELSE -1

Base(check, kind, observed, lookback, configured, protected, scaled_rate) ==
    [check |-> check, kind |-> kind,
     observed |-> observed, lookback |-> lookback, configured |-> configured,
     protected |-> protected, scaled_rate |-> scaled_rate,
     rate |-> MonthlyUnitRate(scaled_rate,
                              check = "rds.oversized_serverless_minimum"),
     threshold |-> Threshold(check),
     deployed_resource_digest |-> 7,
     subject |-> "db-0abc1234", evidence |-> check, period |-> 7,
     product_dimensions_match |-> TRUE, aws_source_bound |-> TRUE,
     dependency_scope_bound |-> TRUE,
     observation_evidence_reference |-> 7, provenance_evidence_reference |-> 7,
     observation_timestamp |-> 12, provenance_timestamp |-> 12,
     observed_day |-> 31, observed_hour |-> 12,
     source_day |-> 31, effective_day |-> 1, effective_hour |-> 0,
     report_current |-> TRUE]

Serverless == Base("rds.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                   40, 720, 16, FALSE, 10000000)
NoServerlessHeadroom == [Serverless EXCEPT !.observed = 96]
AtThreshold == Base("rds.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                    120, 720, 16, FALSE, 10000000)
BelowServerlessThreshold == [AtThreshold EXCEPT !.observed = 121]
NoLookback == Base("rds.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                   40, -1, 16, FALSE, 10000000)
WrongLookback == [Serverless EXCEPT !.lookback = 719]
NoConfigured == Base("rds.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                     40, 720, -1, FALSE, 10000000)
Iops == Base("rds.provisioned_iops_headroom", "AWS::RDS::DBInstance",
             2500, 720, 10000, FALSE, 10000000)
IopsAtThreshold == Base("rds.provisioned_iops_headroom", "AWS::RDS::DBInstance",
                        8000, 720, 10000, FALSE, 10000000)
IopsBoundary == [Iops EXCEPT !.observed = 7999]
IopsAboveBoundary == [Iops EXCEPT !.observed = 8001]
NoRate == Base("rds.oversized_serverless_minimum", "AWS::RDS::DBCluster",
               40, 720, 16, FALSE, 0)
Protected == Base("rds.oversized_serverless_minimum", "AWS::RDS::DBCluster",
                  40, 720, 16, TRUE, 10000000)
NoDeployed == [Serverless EXCEPT !.deployed_resource_digest = -1]
WrongKind == [Serverless EXCEPT !.kind = "AWS::RDS::DBInstance"]
OtherKind == [Serverless EXCEPT !.kind = "other"]
ZeroLookback == [Serverless EXCEPT !.lookback = 0]
ZeroConfigured == [Serverless EXCEPT !.configured = 0]
OverInterval == [Serverless EXCEPT !.observed = 47617]
NegativeObserved == [Serverless EXCEPT !.observed = -1]
BigObserved == [Iops EXCEPT !.observed = 1000000000]
WrongProductDimensions == [Serverless EXCEPT !.product_dimensions_match = FALSE]
LateSameDayOffer == [Serverless EXCEPT !.effective_day = 31, !.effective_hour = 18]
EarlySameDayOffer == [Serverless EXCEPT !.effective_day = 31, !.effective_hour = 11]
NotCurrentFinding == [Serverless EXCEPT !.report_current = FALSE]
NoAwsSource == [Serverless EXCEPT !.aws_source_bound = FALSE]
NoDependencyScope == [Serverless EXCEPT !.dependency_scope_bound = FALSE]
NoObservation == [Serverless EXCEPT !.observation_evidence_reference = -1,
                                    !.observation_timestamp = -1]
StaleObservationReference ==
    [Serverless EXCEPT !.observation_evidence_reference = 8]
StaleObservationTimestamp ==
    [Serverless EXCEPT !.observation_timestamp = 11]

UnrepresentableServerless ==
    [Serverless EXCEPT !.scaled_rate = 1, !.rate = -1]

AllInputs == {Serverless, AtThreshold, NoLookback, WrongLookback, NoConfigured, Iops,
              IopsAtThreshold, IopsBoundary, IopsAboveBoundary, NoServerlessHeadroom, BelowServerlessThreshold, NoRate, Protected, NoDeployed, WrongKind,
              OtherKind, ZeroLookback, ZeroConfigured, OverInterval,
              NegativeObserved, BigObserved, WrongProductDimensions,
              LateSameDayOffer, EarlySameDayOffer, NoAwsSource,
              NoDependencyScope, NoObservation, StaleObservationReference,
              StaleObservationTimestamp, NotCurrentFinding}
Calls == CASE Scenario = "happy" -> <<Serverless, Iops>>
          [] Scenario = "failure" ->
              <<Serverless, NoLookback, Serverless, NoConfigured, Serverless,
                Protected, Serverless, NoDeployed, Serverless, NoAwsSource,
                Serverless, NoDependencyScope, Serverless, NoObservation,
                Serverless, Iops, StaleObservationReference, Serverless,
                StaleObservationTimestamp, Serverless>>
          [] Scenario = "edge" -> <<AtThreshold, IopsAtThreshold, IopsBoundary>>
          [] Scenario = "binding" -> <<WrongProductDimensions, Serverless,
                                         LateSameDayOffer, EarlySameDayOffer,
                                         NotCurrentFinding, Serverless>>
CallLimit == Len(Calls)

Eligible(input) ==
    /\ input.kind # "other"
    /\ IF input.check = "rds.oversized_serverless_minimum"
       THEN input.kind = "AWS::RDS::DBCluster"
       ELSE input.kind = "AWS::RDS::DBInstance"

RequiredPresent(input) ==
    IF input.rate < 0 \/ input.deployed_resource_digest < 0
        \/ input.lookback < 0 \/ input.configured < 0
        \/ input.observed < 0
    THEN FALSE
    ELSE input.rate >= 0
        /\ input.deployed_resource_digest >= 0
        /\ input.lookback > 0
        /\ input.configured > 0
        /\ input.observed >= 0

RequiredCapacity(input) ==
    IF input.check = "rds.oversized_serverless_minimum"
    THEN IF ((input.observed + 7) \div 8) > 4
         THEN (input.observed + 7) \div 8 ELSE 4
    ELSE (input.observed * 5 + 3) \div 4

Excess(input) == input.configured - RequiredCapacity(input)

Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.protected THEN "protected"
    ELSE IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF input.threshold <= 0 THEN "not-assessed"
    ELSE IF Excess(input) > 0 THEN "priced" ELSE "below-threshold"

ConsumerPriceClass(input) ==
    IF ~input.product_dimensions_match THEN "invalid-query"
    ELSE IF input.source_day > input.observed_day
         \/ (input.source_day = input.observed_day
             /\ input.effective_day = input.observed_day
             /\ input.effective_hour > input.observed_hour)
         THEN "unpriced"
    ELSE Classify(input)

ConsumerPriceAllowed(input) ==
    /\ input.product_dimensions_match
    /\ input.source_day <= input.observed_day
    /\ (input.source_day # input.observed_day
       \/ input.effective_day # input.observed_day
       \/ input.effective_hour <= input.observed_hour)

ObservationBound(input) ==
    /\ input.observation_evidence_reference >= 0
    /\ input.observation_timestamp >= 0
    /\ input.observation_evidence_reference = input.provenance_evidence_reference
    /\ input.observation_timestamp = input.provenance_timestamp

ProjectionClass(input) ==
    IF ~input.report_current THEN "not-current-finding"
    ELSE IF ~input.aws_source_bound \/ ~input.dependency_scope_bound \/ ~ObservationBound(input)
       THEN "not-assessed"
    ELSE IF input.lookback # 720 THEN "not-assessed"
    ELSE ConsumerPriceClass(input)

BoundaryClass(input) ==
    IF ~input.report_current THEN "not-current-finding"
    ELSE ProjectionClass(input)

BoundarySavings(input) ==
    IF BoundaryClass(input) = "priced" THEN Excess(input) * input.rate ELSE 0

Savings(input) ==
    IF ProjectionClass(input) = "priced" THEN Excess(input) * input.rate ELSE 0

BoundaryResult(input) ==
    [classification |-> BoundaryClass(input), savings |-> BoundarySavings(input), input |-> input]

Result(input) == [classification |-> ProjectionClass(input), savings |-> Savings(input), input |-> input]
NoResult == [classification |-> "not-eligible", savings |-> 0, input |-> OtherKind]
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
ConsumerResultDomain == {NoResult} \cup {BoundaryResult(i) : i \in AllInputs}
PublicationDomain == {<<>>} \cup {<<BoundarySavings(i)>> : i \in AllInputs}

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
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = BoundaryResult(Calls[call])
          /\ history' = Append(history, result)
          /\ consumer_history' = Append(consumer_history, consumer_result')
          /\ publication' = IF consumer_result'.classification = "priced"
                            THEN <<consumer_result'.savings>> ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED <<phase, call, public_result, consumer_result, history, consumer_history, publication>>
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(history) <= CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ConsumerResultDomain
    /\ history \in Seq(ResultDomain)
    /\ consumer_history \in Seq(ConsumerResultDomain)
    /\ Len(consumer_history) = Len(history)
    /\ Len(history) <= CallLimit
    /\ publication \in PublicationDomain
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.observed \in UtilDomain \cup {1000000000}
        /\ input.lookback \in LookbackDomain
        /\ input.configured \in ConfiguredDomain
        /\ input.rate \in RateDomain
        /\ input.scaled_rate \in ScaledRateDomain
        /\ input.threshold = Threshold(input.check)
        /\ input.protected \in BOOLEAN
        /\ input.deployed_resource_digest \in {-1, 7}
        /\ input.product_dimensions_match \in BOOLEAN
        /\ input.aws_source_bound \in BOOLEAN
        /\ input.dependency_scope_bound \in BOOLEAN
        /\ input.observation_evidence_reference \in {-1, 7, 8}
        /\ input.provenance_evidence_reference \in {7}
        /\ input.observation_timestamp \in {-1, 11, 12}
        /\ input.provenance_timestamp \in {12}
        /\ input.observed_day \in {31}
        /\ input.observed_hour \in {11, 12}
        /\ input.source_day \in {31}
        /\ input.effective_day \in {1, 31}
        /\ input.effective_hour \in {0, 11, 18}
        /\ input.subject = "db-0abc1234"
        /\ input.period = 7
        /\ input.report_current \in BOOLEAN

EvidenceTypes ==
    /\ WrongProductDimensions.product_dimensions_match = FALSE
    /\ Serverless.threshold = Threshold(Serverless.check)
    /\ Iops.threshold = Threshold(Iops.check)
    /\ Serverless.check = "rds.oversized_serverless_minimum"
    /\ Iops.check = "rds.provisioned_iops_headroom"
    /\ LateSameDayOffer.observed_hour = 12
    /\ LateSameDayOffer.effective_day = 31
    /\ LateSameDayOffer.effective_hour = 18
    /\ EarlySameDayOffer.observed_hour = 12
    /\ EarlySameDayOffer.effective_day = 31
    /\ EarlySameDayOffer.effective_hour = 11
    /\ Serverless.product_dimensions_match
    /\ Serverless.check # Iops.check
    /\ Serverless.evidence # Iops.evidence
    /\ Serverless.report_current
    /\ ~NotCurrentFinding.report_current
    /\ Serverless.subject = Iops.subject
    /\ Serverless.period = Iops.period
    /\ Serverless.lookback = 720 /\ Iops.lookback = 720
    /\ Serverless.scaled_rate = 10000000 /\ Iops.scaled_rate = 10000000
    /\ Serverless.rate = 720000 /\ Iops.rate = 1000
    /\ Serverless.rate = MonthlyUnitRate(Serverless.scaled_rate, TRUE)
    /\ Iops.rate = MonthlyUnitRate(Iops.scaled_rate, FALSE)
    /\ UnrepresentableServerless.rate = -1
    /\ Classify(UnrepresentableServerless) = "not-assessed"
    /\ Savings(UnrepresentableServerless) = 0
    /\ BoundaryClass(UnrepresentableServerless) = "not-assessed"
    /\ BoundarySavings(UnrepresentableServerless) = 0
    /\ NoLookback.lookback = -1
    /\ NoConfigured.configured = -1
    /\ NoRate.rate = -1
    /\ Protected.protected
    /\ NoDeployed.deployed_resource_digest = -1
    /\ NoAwsSource.aws_source_bound = FALSE
    /\ NoDependencyScope.dependency_scope_bound = FALSE
    /\ NoObservation.observation_evidence_reference = -1
    /\ NoObservation.observation_timestamp = -1
    /\ StaleObservationReference.observation_evidence_reference #
        StaleObservationReference.provenance_evidence_reference
    /\ StaleObservationTimestamp.observation_timestamp #
        StaleObservationTimestamp.provenance_timestamp
    /\ WrongKind.kind = "AWS::RDS::DBInstance"
    /\ OtherKind.kind = "other"
    /\ ZeroLookback.lookback = 0
    /\ ZeroConfigured.configured = 0
    /\ OverInterval.observed = 47617
    /\ OverInterval.configured = 64
    /\ OverInterval.threshold = Threshold(OverInterval.check)
    /\ Excess(OverInterval) < 0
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
    /\ Classify(NoServerlessHeadroom) = "below-threshold"
    /\ Classify(BelowServerlessThreshold) = "below-threshold"
    /\ Classify(IopsAtThreshold) = "below-threshold"
    /\ Classify(IopsAboveBoundary) = "below-threshold"
    /\ Classify(AtThreshold) = "priced"
    /\ Classify(IopsBoundary) = "priced"
    /\ Excess(NoServerlessHeadroom) = 0 /\ Excess(IopsAtThreshold) = 0
    /\ Excess(AtThreshold) = 1 /\ Excess(IopsBoundary) = 1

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
    /\ \A i \in 1..Len(consumer_history):
        consumer_history[i] = BoundaryResult(Calls[i])
    /\ (Len(consumer_history) = 0 => consumer_result = NoResult)
    /\ (Len(consumer_history) > 0 =>
        consumer_result = consumer_history[Len(consumer_history)])

NoCurrentFindingPublication ==
    /\ \A input \in AllInputs:
        ~input.report_current
        => /\ ProjectionClass(input) = "not-current-finding"
           /\ BoundaryClass(input) = "not-current-finding"
           /\ Savings(input) = 0
           /\ BoundarySavings(input) = 0

BoundaryRequiredEvidenceHasNoSavings ==
    /\ \A input \in AllInputs:
        /\ (~input.report_current
            => /\ BoundaryClass(input) = "not-current-finding"
               /\ BoundarySavings(input) = 0)
        /\ ( (~input.protected /\ ~RequiredPresent(input))
          => /\ BoundaryClass(input) = "not-assessed"
             /\ BoundarySavings(input) = 0)
        /\ (~input.aws_source_bound \/ ~input.dependency_scope_bound \/ ~ObservationBound(input)
           \/ input.lookback # 720)
           => /\ BoundaryClass(input) = "not-assessed"
              /\ BoundarySavings(input) = 0

ConsumerBoundaryMatchesPublic ==
    /\ (call = 1 => consumer_result = NoResult)
    /\ (Len(history) > 0 => consumer_result = BoundaryResult(Calls[Len(history)]))
    /\ Len(consumer_history) = Len(history)
    /\ \A i \in 1..Len(consumer_history):
        consumer_history[i] = BoundaryResult(Calls[i])
    /\ (Len(consumer_history) > 0 =>
        publication = IF consumer_history[Len(consumer_history)].classification = "priced"
                      THEN <<consumer_history[Len(consumer_history)].savings>> ELSE <<>>)
    /\ \A input \in AllInputs:
        /\ (~input.report_current
            => /\ BoundaryClass(input) = "not-current-finding"
               /\ BoundarySavings(input) = 0)
        /\ (input.report_current
            /\ (~input.aws_source_bound \/ ~input.dependency_scope_bound \/ ~ObservationBound(input)))
           => /\ BoundaryClass(input) = "not-assessed"
              /\ BoundarySavings(input) = 0

NoUnverifiedPublication ==
    /\ (consumer_result.classification # "priced" => publication = <<>>)
    /\ (consumer_result.classification = "priced" => publication = <<consumer_result.savings>>)
    /\ \A i \in 1..Len(consumer_history):
        (consumer_history[i].classification # "priced" =>
            (i = Len(consumer_history) => publication = <<>>))
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

NoInvalidQueryOrFutureOfferSavings ==
    /\ \A input \in AllInputs:
        (ConsumerPriceClass(input) = "invalid-query" \/ ConsumerPriceClass(input) = "unpriced")
            => BoundarySavings(input) = 0
    /\ \A input \in AllInputs:
        ~ConsumerPriceAllowed(input) => BoundarySavings(input) = 0
    /\ \A input \in AllInputs:
        input.lookback # 720 => BoundarySavings(input) = 0
    /\ BoundaryClass(WrongProductDimensions) = "invalid-query"
    /\ BoundarySavings(WrongProductDimensions) = 0
    /\ BoundaryClass(LateSameDayOffer) = "unpriced"
    /\ BoundarySavings(LateSameDayOffer) = 0
    /\ BoundarySavings(EarlySameDayOffer) = Excess(EarlySameDayOffer) * EarlySameDayOffer.rate
    /\ BoundaryClass(WrongLookback) = "not-assessed"
    /\ BoundarySavings(WrongLookback) = 0

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(Serverless) /\ history[1].savings = 7920000
    /\ history[2] = Result(Iops) /\ history[2].savings = 6875000
    /\ public_result = history[2]
    /\ consumer_result = BoundaryResult(Iops)
    /\ consumer_history = <<BoundaryResult(Serverless), BoundaryResult(Iops)>>
    /\ publication = <<6875000>>

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 20
    /\ history[1] = Result(Serverless) /\ history[1].classification = "priced"
    /\ history[2] = Result(NoLookback) /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(Serverless) /\ history[3].classification = "priced"
    /\ history[4] = Result(NoConfigured) /\ history[4].classification = "not-assessed"
    /\ history[5] = Result(Serverless) /\ history[5].classification = "priced"
    /\ history[6] = Result(Protected) /\ history[6].classification = "protected"
    /\ history[6].savings = 0
    /\ history[7] = Result(Serverless) /\ history[7].classification = "priced"
    /\ history[8] = Result(NoDeployed) /\ history[8].classification = "not-assessed"
    /\ history[9] = Result(Serverless) /\ history[9].classification = "priced"
    /\ history[10] = Result(NoAwsSource) /\ history[10].classification = "not-assessed"
    /\ history[10].savings = 0
    /\ consumer_history[10] = BoundaryResult(NoAwsSource)
    /\ consumer_history[10].classification = "not-assessed"
    /\ consumer_history[10].savings = 0
    /\ history[11] = Result(Serverless) /\ history[11].classification = "priced"
    /\ history[12] = Result(NoDependencyScope) /\ history[12].classification = "not-assessed"
    /\ history[12].savings = 0
    /\ consumer_history[12] = BoundaryResult(NoDependencyScope)
    /\ consumer_history[12].classification = "not-assessed"
    /\ consumer_history[12].savings = 0
    /\ history[13] = Result(Serverless) /\ history[13].classification = "priced"
    /\ history[14] = Result(NoObservation) /\ history[14].classification = "not-assessed"
    /\ history[14].savings = 0
    /\ consumer_history[14] = BoundaryResult(NoObservation)
    /\ consumer_history[14].classification = "not-assessed"
    /\ consumer_history[14].savings = 0
    /\ history[15] = Result(Serverless) /\ history[15].classification = "priced"
    /\ history[16] = Result(Iops) /\ history[16].classification = "priced"
    /\ history[16].savings = 6875000
    /\ history[17] = Result(StaleObservationReference) /\ history[17].classification = "not-assessed"
    /\ history[17].savings = 0
    /\ consumer_history[17] = BoundaryResult(StaleObservationReference)
    /\ consumer_history[17].classification = "not-assessed"
    /\ consumer_history[17].savings = 0
    /\ history[18] = Result(Serverless) /\ history[18].classification = "priced"
    /\ history[19] = Result(StaleObservationTimestamp) /\ history[19].classification = "not-assessed"
    /\ history[19].savings = 0
    /\ consumer_history[19] = BoundaryResult(StaleObservationTimestamp)
    /\ consumer_history[19].classification = "not-assessed"
    /\ consumer_history[19].savings = 0
    /\ history[20] = Result(Serverless) /\ history[20].classification = "priced"
    /\ public_result = history[20]
    /\ consumer_result = BoundaryResult(Serverless)
    /\ consumer_history[20] = BoundaryResult(Serverless)
    /\ consumer_history[11] = BoundaryResult(Serverless)
    /\ consumer_history[13] = BoundaryResult(Serverless)
    /\ consumer_history[15] = BoundaryResult(Serverless)
    /\ consumer_history[10].classification = "not-assessed"
    /\ consumer_history[10].savings = 0
    /\ consumer_history[10].input.aws_source_bound = FALSE
    /\ consumer_history[11].input = Serverless
    /\ consumer_history[11].savings = Excess(Serverless) * Serverless.rate
    /\ consumer_history[12].classification = "not-assessed"
    /\ consumer_history[12].savings = 0
    /\ consumer_history[12].input.dependency_scope_bound = FALSE
    /\ consumer_history[13].input = Serverless
    /\ consumer_history[13].savings = Excess(Serverless) * Serverless.rate
    /\ consumer_history[14].classification = "not-assessed"
    /\ consumer_history[14].savings = 0
    /\ consumer_history[17].classification = "not-assessed"
    /\ consumer_history[17].savings = 0
    /\ consumer_history[17].input.observation_evidence_reference #
        consumer_history[17].input.provenance_evidence_reference
    /\ consumer_history[18].input = Serverless
    /\ consumer_history[18].savings = Excess(Serverless) * Serverless.rate
    /\ consumer_history[19].classification = "not-assessed"
    /\ consumer_history[19].savings = 0
    /\ consumer_history[19].input.observation_timestamp #
        consumer_history[19].input.provenance_timestamp
    /\ consumer_history[20].input = Serverless
    /\ consumer_history[20].savings = Excess(Serverless) * Serverless.rate
    /\ consumer_history[18].classification = "priced"
    /\ consumer_history[20].classification = "priced"
    /\ publication = <<Excess(Serverless) * Serverless.rate>>

BindingWitness ==
    /\ Scenario = "binding" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 6
    /\ history[1] = Result(WrongProductDimensions)
    /\ history[1].classification = "invalid-query" /\ history[1].savings = 0
    /\ consumer_history[1] = BoundaryResult(WrongProductDimensions)
    /\ consumer_history[1].classification = "invalid-query"
    /\ consumer_history[1].savings = 0
    /\ history[2] = Result(Serverless) /\ history[2].classification = "priced"
    /\ history[2].savings = 7920000
    /\ consumer_history[2] = BoundaryResult(Serverless)
    /\ consumer_history[2].classification = "priced"
    /\ consumer_history[2].savings = 7920000
    /\ history[3] = Result(LateSameDayOffer)
    /\ history[3].classification = "unpriced" /\ history[3].savings = 0
    /\ consumer_history[3] = BoundaryResult(LateSameDayOffer)
    /\ consumer_history[3].classification = "unpriced"
    /\ consumer_history[3].savings = 0
    /\ history[4] = Result(EarlySameDayOffer)
    /\ history[4].classification = "priced" /\ history[4].savings = 7920000
    /\ consumer_history[4] = BoundaryResult(EarlySameDayOffer)
    /\ consumer_history[4].classification = "priced"
    /\ consumer_history[4].savings = 7920000
    /\ history[5] = Result(NotCurrentFinding)
    /\ history[5].classification = "not-current-finding" /\ history[5].savings = 0
    /\ consumer_history[5] = BoundaryResult(NotCurrentFinding)
    /\ consumer_history[5].classification = "not-current-finding"
    /\ consumer_history[5].savings = 0
    /\ consumer_history[5].input.report_current = FALSE
    /\ history[6] = Result(Serverless)
    /\ history[6].classification = "priced" /\ history[6].savings = 7920000
    /\ consumer_history[6] = BoundaryResult(Serverless)
    /\ consumer_history[6].classification = "priced"
    /\ consumer_history[6].savings = 7920000
    /\ public_result = history[6]
    /\ consumer_result = BoundaryResult(Serverless)
    /\ publication = <<7920000>>

NotReachedBinding == ~BindingWitness


CurrentFindingWitness ==
    /\ Scenario = "binding" /\ phase = "done" /\ call = CallLimit
    /\ Len(consumer_history) = 6
    /\ consumer_history[5] = BoundaryResult(NotCurrentFinding)
    /\ consumer_history[5].classification = "not-current-finding"
    /\ consumer_history[5].savings = 0
    /\ consumer_history[5].input.report_current = FALSE

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(AtThreshold)
    /\ history[1].classification = "priced" /\ history[1].savings = Excess(AtThreshold) * AtThreshold.rate
    /\ history[2] = Result(IopsAtThreshold)
    /\ history[2].classification = "below-threshold" /\ history[2].savings = 0
    /\ history[3] = Result(IopsBoundary)
    /\ history[3].classification = "priced" /\ history[3].savings = 1000
    /\ consumer_history[1].classification = "priced"
    /\ consumer_history[2].classification = "below-threshold"
    /\ consumer_history[2].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = BoundaryResult(IopsBoundary)
    /\ publication = <<1000>>

EventuallyCurrentFinding == <>CurrentFindingWitness
NotReachedCurrentFinding == ~CurrentFindingWitness
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
