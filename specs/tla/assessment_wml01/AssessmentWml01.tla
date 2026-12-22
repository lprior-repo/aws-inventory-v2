---- MODULE AssessmentWml01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "publication-violation"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwml01"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"idle-endpoint", "oversized-inference-min"}
Kinds == {"AWS::SageMaker::Endpoint", "other", ""}
Missing == -1
MissingText == "<missing>"
Sources == {MissingText, "cloudwatch-invocations"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
MaxModeledInteger == 1000000
MinutesDomain == {Missing, 0, 10079, 10080}
HoursDomain == {Missing, 0, 1, 2, 167, 168, 169, MaxModeledInteger}
InvocationsDomain == {Missing, 0, 5, 9, 10, 11}
InstancesDomain == {Missing, 1, 2, 3}
RateDomain == {Missing, 0, 1, 999, 1000, 2000, MaxModeledInteger}
PeriodDomain == {Missing, 7}
Threshold == 336000
ThresholdDomain == {1, Threshold}
MIN_OVERSIZED_SAVINGS_MICROS == Threshold
MAX_OVERSIZED_INVOCATIONS_PER_MINUTE == 10

AuthoritativeEvidenceAvailable == FALSE

Base(check, invocations, hours, instances, lookback, line, rate, threshold) ==
    [check |-> check, kind |-> "AWS::SageMaker::Endpoint",
     instance_type_digest |-> 11, deployed_resource_digest |-> 7,
     invocations |-> invocations, instance_hours |-> hours,
     instances |-> instances, lookback |-> lookback, line_observed |-> line,
     dependency_scope_complete |-> TRUE,
     source |-> "cloudwatch-invocations", protection |-> FALSE,
     rate |-> rate, threshold |-> threshold,
     subject |-> "ep-0abc1234", evidence |-> check, period |-> 7]

IdleOK == Base("idle-endpoint", 0, 168, 2, 10080, TRUE, 1000, Threshold)
AtThresholdIdle == Base("idle-endpoint", 0, 168, 2, 10080, TRUE, 1000, Threshold)
NoLookback == [IdleOK EXCEPT !.lookback = Missing]
NoInvocations == [IdleOK EXCEPT !.invocations = Missing]
NoHours == [IdleOK EXCEPT !.instance_hours = Missing]
NoInstances == [IdleOK EXCEPT !.instances = Missing]
NoInstanceType == [IdleOK EXCEPT !.instance_type_digest = Missing]
NoDeployed == [IdleOK EXCEPT !.deployed_resource_digest = Missing]
NoPeriod == [IdleOK EXCEPT !.period = Missing]
MissingKind == [IdleOK EXCEPT !.kind = ""]
NoRate == [IdleOK EXCEPT !.rate = Missing]
NoInstanceLine == [IdleOK EXCEPT !.line_observed = FALSE]
NoDependencyScope == [IdleOK EXCEPT !.dependency_scope_complete = FALSE]
Protected == [IdleOK EXCEPT !.protection = TRUE]
WrongKind == [IdleOK EXCEPT !.kind = "other"]
ShortLookback == [IdleOK EXCEPT !.lookback = 10079]
ZeroHours == [IdleOK EXCEPT !.instance_hours = 0]
TooManyHours == [IdleOK EXCEPT !.instance_hours = 169]
ActiveCounterexample == [IdleOK EXCEPT !.invocations = 5]
SingleInstance == Base("oversized-inference-min", 5, 168, 1, 10080, TRUE, 1000, MIN_OVERSIZED_SAVINGS_MICROS)

BelowThresholdIdle == [IdleOK EXCEPT !.rate = 999]
OverflowIdle == [IdleOK EXCEPT !.instance_hours = 2, !.instances = 1, !.rate = MaxModeledInteger]
OversizedOK == Base("oversized-inference-min", 5, 168, 3, 10080, TRUE, 1000, MIN_OVERSIZED_SAVINGS_MICROS)
AtThresholdOver == Base("oversized-inference-min", 10, 168, 3, 10080, TRUE, 1000, MIN_OVERSIZED_SAVINGS_MICROS)
TrafficAboveMin == Base("oversized-inference-min", 11, 168, 3, 10080, TRUE, 1000, MIN_OVERSIZED_SAVINGS_MICROS)
NoMeter == [OversizedOK EXCEPT !.source = MissingText, !.invocations = Missing, !.lookback = Missing]
NoDependencyScopeOver == [OversizedOK EXCEPT !.dependency_scope_complete = FALSE]
ProtectedOver == [OversizedOK EXCEPT !.protection = TRUE]
OverflowOver == [OversizedOK EXCEPT !.instance_hours = 2, !.instances = 2, !.rate = MaxModeledInteger]
LoweredOversizedFloor == [OversizedOK EXCEPT !.rate = 999, !.threshold = 1]
ZeroTrafficTwoInstancesHighRate == [IdleOK EXCEPT !.rate = 2000]
ZeroTrafficOversizedHighRate ==
    [ZeroTrafficTwoInstancesHighRate EXCEPT
        !.check = "oversized-inference-min",
        !.evidence = "oversized-inference-min"]
NonzeroLowInvocationTwoInstancesHighRate ==
    [ZeroTrafficOversizedHighRate EXCEPT !.invocations = 5]
SameBindingBatch == <<IdleOK, [IdleOK EXCEPT !.evidence = "same-binding"]>>
CrossCheckSameSubjectBatch == <<IdleOK, OversizedOK>>

HasDuplicateBinding(rows) ==
    \E i \in 1..Len(rows): \E j \in 1..Len(rows):
        i # j /\ rows[i].subject = rows[j].subject
        /\ rows[i].check = rows[j].check

AllInputs == {IdleOK, AtThresholdIdle, NoLookback, NoInvocations, NoHours,
              TooManyHours,
              NoInstances, NoInstanceType, NoDeployed, NoPeriod, MissingKind, NoRate, NoInstanceLine,
              NoDependencyScope, Protected,
              WrongKind, ShortLookback, ZeroHours, ActiveCounterexample,
              SingleInstance, BelowThresholdIdle, OverflowIdle, OversizedOK,
              AtThresholdOver, TrafficAboveMin, NoMeter, NoDependencyScopeOver,
              ProtectedOver, OverflowOver,
              LoweredOversizedFloor, ZeroTrafficTwoInstancesHighRate,
              ZeroTrafficOversizedHighRate, NonzeroLowInvocationTwoInstancesHighRate}
Calls == CASE Scenario = "happy" -> <<IdleOK, OversizedOK>>
          [] Scenario = "publication-violation" -> <<IdleOK>>
          [] Scenario = "failure" ->
              <<IdleOK, NoLookback, IdleOK, ActiveCounterexample, NoHours,
                NoDependencyScope, IdleOK, OversizedOK, LoweredOversizedFloor>>
          [] Scenario = "edge" -> <<AtThresholdIdle>>
CallLimit == Len(Calls)

OptNonNeg(value) == value = Missing \/ value >= 0
QuantitiesValid(input) ==
    OptNonNeg(input.invocations) /\ OptNonNeg(input.lookback)
    /\ OptNonNeg(input.instance_hours)
    /\ (input.lookback = Missing \/ input.instance_hours = Missing
        \/ input.instance_hours <= input.lookback \div 60)
ResolvedRate(rate) == IF rate >= 0 THEN rate ELSE Missing
IntervalValid(input) == input.lookback >= 10080
EffectiveThreshold(input) ==
    IF input.check = "oversized-inference-min"
       /\ input.threshold < MIN_OVERSIZED_SAVINGS_MICROS
    THEN MIN_OVERSIZED_SAVINGS_MICROS ELSE input.threshold

BoundedMul(a, b) ==
    IF a < 0 \/ b < 0 THEN Missing
    ELSE IF a = 0 \/ b = 0 THEN 0
    ELSE IF a > MaxModeledInteger \/ b > MaxModeledInteger THEN Missing
    ELSE IF a > MaxModeledInteger \div b THEN Missing
    ELSE a * b

DeltaIdle(input) ==
    BoundedMul(BoundedMul(input.instance_hours, input.instances), input.rate)

DeltaOver(input) ==
    BoundedMul(BoundedMul(input.instance_hours, input.instances - 1), input.rate)

ThresholdClass(delta, threshold) ==
    IF delta > 0 /\ delta >= threshold
    THEN "priced" ELSE "below-threshold"

Classify(input) ==
    IF input.deployed_resource_digest = Missing THEN "not-assessed"
    ELSE IF input.period = Missing THEN "not-assessed"
    ELSE IF input.kind = "" THEN "not-assessed"
    ELSE IF input.kind # "AWS::SageMaker::Endpoint" THEN "not-eligible"
    ELSE IF ~QuantitiesValid(input) THEN "not-assessed"
    ELSE IF input.source = MissingText THEN "not-assessed"
    ELSE IF input.invocations = Missing THEN "not-assessed"
    ELSE IF input.lookback = Missing THEN "not-assessed"
    ELSE IF input.instance_hours = Missing THEN "not-assessed"
    ELSE IF input.instances = Missing THEN "not-assessed"
    ELSE IF input.instance_type_digest = Missing THEN "not-assessed"
    ELSE IF ~input.line_observed THEN "not-assessed"
    ELSE IF ~input.dependency_scope_complete THEN "not-assessed"
    ELSE IF ResolvedRate(input.rate) = Missing THEN "not-assessed"
    ELSE IF input.protection THEN "not-eligible"
    ELSE IF ~IntervalValid(input) THEN "not-assessed"
    ELSE IF input.check = "idle-endpoint"
         THEN IF input.invocations # 0 THEN "not-eligible"
              ELSE IF DeltaIdle(input) = Missing THEN "not-assessed"
              ELSE ThresholdClass(DeltaIdle(input), EffectiveThreshold(input))
    ELSE IF input.invocations <= 0
              \/ input.invocations > MAX_OVERSIZED_INVOCATIONS_PER_MINUTE
         THEN "not-eligible"
    ELSE IF input.instances <= 1 THEN "not-eligible"
    ELSE IF DeltaOver(input) = Missing THEN "not-assessed"
    ELSE ThresholdClass(DeltaOver(input), EffectiveThreshold(input))

DeltaOf(input) == IF input.check = "idle-endpoint" THEN DeltaIdle(input) ELSE DeltaOver(input)
Savings(input) == IF Classify(input) = "priced" THEN DeltaOf(input) ELSE 0
Result(input) == [classification |-> Classify(input), savings |-> Savings(input), input |-> input]
NoResult == [classification |-> "not-eligible", savings |-> 0, input |-> WrongKind]
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

NoConsumerResult == [classification |-> "not-assessed", reason |-> "classifier-rejected", input |-> WrongKind]
ConsumerResult(input) ==
    [classification |-> IF Classify(input) = "priced" THEN "not-assessed" ELSE "not-priced",
     reason |-> IF Classify(input) # "priced" THEN "classifier-rejected"
                ELSE "missing-authoritative-evidence",
     input |-> input]
ConsumerResultDomain == {NoConsumerResult} \cup {ConsumerResult(i) : i \in AllInputs}
PublicationRecord(result) == [input |-> result.input, savings |-> result.savings]
PublicationDomain == {<<>>} \cup {<<PublicationRecord(result)>> : result \in ResultDomain}

VARIABLES phase, call, classifier_result, consumer_result, history, publication
vars == <<phase, call, classifier_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ classifier_result = NoResult
    /\ consumer_result = NoConsumerResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ classifier_result' = result
          /\ consumer_result' = ConsumerResult(Calls[call])
          /\ history' = Append(history, result)
          /\ publication' =
                IF Scenario = "publication-violation" /\ result.classification = "priced"
                THEN <<PublicationRecord(result)>> ELSE <<>>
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
    /\ classifier_result \in ResultDomain
    /\ consumer_result \in ConsumerResultDomain
    /\ history \in Seq(ResultDomain)
    /\ publication \in PublicationDomain
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.source \in Sources
        /\ input.invocations \in InvocationsDomain
        /\ input.instance_hours \in HoursDomain
        /\ input.instances \in InstancesDomain
        /\ input.lookback \in MinutesDomain
        /\ input.rate \in RateDomain
        /\ input.instance_type_digest \in {Missing, 11}
        /\ input.deployed_resource_digest \in {Missing, 7}
        /\ input.line_observed \in BOOLEAN
        /\ input.dependency_scope_complete \in BOOLEAN
        /\ input.protection \in BOOLEAN
        /\ input.threshold \in ThresholdDomain
        /\ input.subject = "ep-0abc1234"
        /\ input.period \in PeriodDomain

EvidenceTypes ==
    /\ \A i \in 1..Len(history):
        history[i] \in ResultDomain
    /\ \A i \in 1..Len(history):
        /\ history[i].input \in AllInputs
        /\ history[i].input.check \in Checks
        /\ history[i].input.kind \in Kinds
        /\ history[i].input.source \in Sources
        /\ history[i].input.invocations \in InvocationsDomain
        /\ history[i].input.instance_hours \in HoursDomain
        /\ history[i].input.instances \in InstancesDomain
        /\ history[i].input.lookback \in MinutesDomain
        /\ history[i].input.rate \in RateDomain
        /\ history[i].input.instance_type_digest \in {Missing, 11}
        /\ history[i].input.deployed_resource_digest \in {Missing, 7}
        /\ history[i].input.line_observed \in BOOLEAN
        /\ history[i].input.dependency_scope_complete \in BOOLEAN
        /\ history[i].input.protection \in BOOLEAN
        /\ history[i].input.threshold \in ThresholdDomain
        /\ history[i].input.period \in PeriodDomain
        /\ history[i].input.evidence = history[i].input.check
        /\ history[i].input.subject = "ep-0abc1234"
    /\ IdleOK.check # OversizedOK.check
    /\ IdleOK.evidence # OversizedOK.evidence
    /\ HasDuplicateBinding(SameBindingBatch)
    /\ ~HasDuplicateBinding(CrossCheckSameSubjectBatch)
    /\ IdleOK.subject = OversizedOK.subject
    /\ IdleOK.invocations = 0 /\ IdleOK.instances = 2 /\ IdleOK.lookback = 10080
    /\ NoLookback.lookback = Missing
    /\ NoInvocations.invocations = Missing
    /\ NoHours.instance_hours = Missing
    /\ NoInstances.instances = Missing
    /\ NoInstanceType.instance_type_digest = Missing
    /\ NoDeployed.deployed_resource_digest = Missing
    /\ NoPeriod.period = Missing
    /\ MissingKind.kind = ""
    /\ NoRate.rate = Missing
    /\ NoInstanceLine.line_observed = FALSE
    /\ NoDependencyScope.dependency_scope_complete = FALSE
    /\ NoDependencyScopeOver.dependency_scope_complete = FALSE
    /\ QuantitiesValid(OverflowIdle)
    /\ QuantitiesValid(OverflowOver)
    /\ Protected.protection = TRUE /\ ProtectedOver.protection = TRUE
    /\ WrongKind.kind = "other"
    /\ ShortLookback.lookback = 10079
    /\ ZeroHours.instance_hours = 0
    /\ TooManyHours.instance_hours = 169
    /\ QuantitiesValid(IdleOK)
    /\ ~QuantitiesValid(TooManyHours)
    /\ Classify(TooManyHours) = "not-assessed"
    /\ Savings(TooManyHours) = 0
    /\ BelowThresholdIdle.rate = 999
    /\ DeltaIdle(BelowThresholdIdle) = 335664
    /\ DeltaIdle(BelowThresholdIdle) < Threshold
    /\ Classify(BelowThresholdIdle) = "below-threshold"
    /\ DeltaIdle(OverflowIdle) = Missing
    /\ DeltaOver(OverflowOver) = Missing
    /\ ActiveCounterexample.invocations = 5
    /\ SingleInstance.instances = 1
    /\ OversizedOK.invocations = 5 /\ OversizedOK.instances = 3
    /\ TrafficAboveMin.invocations = 11
    /\ NoMeter.source = MissingText

EligibilityIsolatesCheck ==
    /\ \A i \in 1..Len(history):
        history[i] \in ResultDomain
        /\ (history[i].classification = "priced" =>
            /\ history[i].input.kind = "AWS::SageMaker::Endpoint"
            /\ (history[i].input.check = "idle-endpoint" => history[i].input.invocations = 0)
            /\ (history[i].input.check = "oversized-inference-min" =>
                history[i].input.invocations > 0
                /\ history[i].input.invocations <= MAX_OVERSIZED_INVOCATIONS_PER_MINUTE
                /\ history[i].input.instances > 1))
    /\ OversizedOK.threshold = MIN_OVERSIZED_SAVINGS_MICROS
    /\ AtThresholdOver.threshold = MIN_OVERSIZED_SAVINGS_MICROS
    /\ Classify(IdleOK) = "priced"
    /\ Classify(OversizedOK) = "priced"
    /\ Classify(WrongKind) = "not-eligible"
    /\ Classify(MissingKind) = "not-assessed"
    /\ Classify(ShortLookback) = "not-assessed"
    /\ ActiveCounterexample.kind = "AWS::SageMaker::Endpoint"
    /\ ActiveCounterexample.invocations = 5
    /\ Classify(ActiveCounterexample) = "not-eligible"
    /\ Classify(TrafficAboveMin) = "not-eligible"
    /\ Classify(SingleInstance) = "not-eligible"
    /\ IdleOK.check # OversizedOK.check

PolicyFloorCannotBeLowered ==
    /\ \A i \in 1..Len(history):
        history[i] \in ResultDomain
        /\ (history[i].input.check = "oversized-inference-min" =>
            EffectiveThreshold(history[i].input) >= MIN_OVERSIZED_SAVINGS_MICROS)
    /\ LoweredOversizedFloor.threshold = 1
    /\ DeltaOver(LoweredOversizedFloor) = 335664
    /\ EffectiveThreshold(LoweredOversizedFloor) = MIN_OVERSIZED_SAVINGS_MICROS
    /\ Classify(LoweredOversizedFloor) = "below-threshold"
    /\ Savings(LoweredOversizedFloor) = 0

NoDoubleCountedZeroTraffic ==
    /\ \A i \in 1..Len(history):
        history[i] \in ResultDomain
        /\ (history[i].input.invocations = 0 =>
            (history[i].input.check = "oversized-inference-min" =>
                history[i].classification # "priced"))
    /\ \A input \in AllInputs:
        input.invocations = 0 =>
            (input.check = "oversized-inference-min" => Classify(input) # "priced")
    /\ ZeroTrafficTwoInstancesHighRate.invocations = 0
    /\ ZeroTrafficTwoInstancesHighRate.instances = 2
    /\ ZeroTrafficTwoInstancesHighRate.rate = 2000
    /\ Classify(ZeroTrafficTwoInstancesHighRate) = "priced"
    /\ Savings(ZeroTrafficTwoInstancesHighRate) = 672000
    /\ Classify(ZeroTrafficOversizedHighRate) = "not-eligible"
    /\ Savings(ZeroTrafficOversizedHighRate) = 0
    /\ NonzeroLowInvocationTwoInstancesHighRate.invocations = 5
    /\ Classify(NonzeroLowInvocationTwoInstancesHighRate) = "priced"
    /\ Savings(NonzeroLowInvocationTwoInstancesHighRate) = 336000

ThresholdEitherSide ==
    /\ \A i \in 1..Len(history):
        history[i] \in ResultDomain
        /\ (history[i].classification = "priced" =>
            DeltaOf(history[i].input) > 0
            /\ DeltaOf(history[i].input) >= EffectiveThreshold(history[i].input))
        /\ (history[i].classification = "below-threshold" =>
            DeltaOf(history[i].input) <= 0
            \/ DeltaOf(history[i].input) < EffectiveThreshold(history[i].input))
    /\ \A input \in AllInputs:
        (Classify(input) = "priced" =>
            DeltaOf(input) > 0 /\ DeltaOf(input) >= EffectiveThreshold(input))
    /\ \A input \in AllInputs:
        (Classify(input) = "below-threshold" =>
            DeltaOf(input) <= 0 \/ DeltaOf(input) < EffectiveThreshold(input))
    /\ Classify(AtThresholdIdle) = "priced"
    /\ DeltaIdle(AtThresholdIdle) = Threshold
    /\ \A input \in AllInputs:
         (Classify(input) = "priced" <=>
             (input.deployed_resource_digest # Missing
              /\ input.period # Missing
              /\ input.kind = "AWS::SageMaker::Endpoint"
              /\ QuantitiesValid(input) /\ input.source # MissingText
              /\ input.invocations # Missing /\ input.lookback # Missing
              /\ input.instance_hours # Missing /\ input.instances # Missing
              /\ input.instance_type_digest # Missing
              /\ input.line_observed
              /\ input.dependency_scope_complete
              /\ ResolvedRate(input.rate) # Missing
              /\ ~input.protection /\ IntervalValid(input)
              /\ DeltaOf(input) > 0
              /\ DeltaOf(input) >= EffectiveThreshold(input)
              /\ (input.check = "idle-endpoint" => input.invocations = 0)
              /\ (input.check # "idle-endpoint" =>
                    input.invocations > 0
                    /\ input.invocations <= MAX_OVERSIZED_INVOCATIONS_PER_MINUTE
                    /\ input.instances > 1)))
    /\ \A input \in AllInputs:
         Classify(input) = "below-threshold" =>
             DeltaOf(input) <= 0 \/ DeltaOf(input) < EffectiveThreshold(input)

NotAssessedHasNoSavings ==
    /\ \A i \in 1..Len(history):
        history[i] \in ResultDomain
        /\ (history[i].classification = "not-assessed" => history[i].savings = 0)
    /\ \A input \in AllInputs:
        Classify(input) = "not-assessed" => Savings(input) = 0
    /\ Classify(NoLookback) = "not-assessed"
    /\ Classify(ShortLookback) = "not-assessed"
    /\ Classify(NoInvocations) = "not-assessed"
    /\ Classify(NoHours) = "not-assessed"
    /\ Classify(TooManyHours) = "not-assessed"
    /\ Classify(NoInstances) = "not-assessed"
    /\ Classify(NoInstanceType) = "not-assessed"
    /\ Classify(NoDeployed) = "not-assessed"
    /\ Classify(NoPeriod) = "not-assessed"
    /\ Classify(MissingKind) = "not-assessed"
    /\ Savings(MissingKind) = 0
    /\ Classify(NoRate) = "not-assessed"
    /\ Classify(NoInstanceLine) = "not-assessed"
    /\ Classify(NoDependencyScope) = "not-assessed"
    /\ Savings(NoDependencyScope) = 0
    /\ Classify(NoDependencyScopeOver) = "not-assessed"
    /\ Savings(NoDependencyScopeOver) = 0
    /\ Classify(NoMeter) = "not-assessed"
    /\ Classify(OverflowIdle) = "not-assessed"
    /\ Classify(OverflowOver) = "not-assessed"
    /\ Savings(OverflowIdle) = 0
    /\ Savings(OverflowOver) = 0
    /\ \A input \in AllInputs: Classify(input) = "not-assessed" => Savings(input) = 0

PricedSavingsEqualsDelta ==
    /\ \A i \in 1..Len(history):
        history[i] \in ResultDomain
        /\ (history[i].classification = "priced" =>
            history[i].savings = DeltaOf(history[i].input))
    /\ \A input \in AllInputs:
        Classify(input) = "priced" => Savings(input) = DeltaOf(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history): history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => classifier_result = NoResult)
    /\ (Len(history) > 0 => classifier_result = history[Len(history)])

ConsumerRejectsUnverifiedEvidence ==
    /\ ~AuthoritativeEvidenceAvailable
    /\ (Len(history) = 0 => consumer_result = NoConsumerResult)
    /\ (Len(history) > 0 =>
        /\ consumer_result = ConsumerResult(Calls[Len(history)])
        /\ consumer_result.classification \in {"not-assessed", "not-priced"}
        /\ consumer_result.reason \in {"missing-authoritative-evidence", "classifier-rejected"}
        /\ (Classify(Calls[Len(history)]) # "priced"
            => consumer_result.reason = "classifier-rejected"))

NoUnverifiedPublication ==
    publication = <<>>
        \/ (AuthoritativeEvidenceAvailable /\ Len(publication) = 1)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IdleOK) /\ history[1].savings = 336000
    /\ history[2] = Result(OversizedOK) /\ history[2].savings = 336000
    /\ DeltaOver(OversizedOK) = OversizedOK.instance_hours * (OversizedOK.instances - 1) * OversizedOK.rate
    /\ classifier_result = history[2]
    /\ consumer_result = ConsumerResult(OversizedOK)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.reason = "missing-authoritative-evidence"
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 9
    /\ history[1] = Result(IdleOK) /\ history[1].classification = "priced"
    /\ history[2] = Result(NoLookback) /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(IdleOK) /\ history[3].classification = "priced"
    /\ history[4] = Result(ActiveCounterexample)
    /\ history[4].classification = "not-eligible" /\ history[4].savings = 0
    /\ history[5] = Result(NoHours)
    /\ history[5].classification = "not-assessed" /\ history[5].savings = 0
    /\ history[6] = Result(NoDependencyScope)
    /\ history[6].classification = "not-assessed" /\ history[6].savings = 0
    /\ history[7] = Result(IdleOK) /\ history[7].classification = "priced"
    /\ history[8] = Result(OversizedOK) /\ history[8].classification = "priced"
    /\ history[8].savings = 336000
    /\ history[9] = Result(LoweredOversizedFloor)
    /\ history[9].classification = "below-threshold" /\ history[9].savings = 0
    /\ classifier_result = history[9]
    /\ consumer_result = ConsumerResult(LoweredOversizedFloor)
    /\ consumer_result.classification = "not-priced"
    /\ consumer_result.reason = "classifier-rejected"
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(AtThresholdIdle) /\ history[1].savings = Threshold
    /\ DeltaIdle(AtThresholdIdle) = Threshold
    /\ classifier_result = history[1]
    /\ consumer_result = ConsumerResult(AtThresholdIdle)
    /\ consumer_result.reason = "missing-authoritative-evidence"
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
UnverifiedPublicationWitness ==
    /\ Scenario = "publication-violation"
    /\ phase = "done"
    /\ publication = <<PublicationRecord(Result(IdleOK))>>
    /\ ~AuthoritativeEvidenceAvailable
    /\ ~NoUnverifiedPublication
NotReachedUnverifiedPublication == ~UnverifiedPublicationWitness
====
