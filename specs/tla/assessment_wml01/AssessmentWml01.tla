---- MODULE AssessmentWml01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "publication-safe", "publication-violation"}
ASSUME Scenario \in Scenarios

Checks == {"ml.idle_sagemaker_endpoint", "ml.oversized_inference_minimum"}
EndpointKind == "AWS::SageMaker::Endpoint"
Missing == -1
QuoteSources == {"synthetic", "catalog"}
ZeroDays == 0..29

RequiredMinimum(p95) == (5 * p95 + 3) \div 4

AllZero == [day \in ZeroDays |-> 0]
AllTwo == [day \in ZeroDays |-> 2]
AllThree == [day \in ZeroDays |-> 3]
MissingLast == [day \in 0..28 |-> 0]
MixedP95Two == [day \in ZeroDays |-> IF day = 29 THEN 3 ELSE 2]
MixedP95Three == [day \in ZeroDays |-> IF day = 0 THEN 2 ELSE 3]

Base(check, invocation_days, p95_days, standby, configured, source, baseline, alternative) ==
    [check |-> check, kind |-> EndpointKind, invocation_days |-> invocation_days,
     p95_days |-> p95_days, standby |-> standby,
     configured |-> configured, source |-> source,
     baseline |-> baseline, alternative |-> alternative]

IdleOK == Base("ml.idle_sagemaker_endpoint", AllZero, AllZero, FALSE, 4, "synthetic", 4000, 0)
IdleActive == [IdleOK EXCEPT !.invocation_days = [AllZero EXCEPT ![29] = 1]]
IdleMissingDay == [IdleOK EXCEPT !.invocation_days = MissingLast]
IdleStandby == [IdleOK EXCEPT !.standby = TRUE]
MinimumP95Two == Base("ml.oversized_inference_minimum", AllZero, AllTwo, FALSE, 4, "catalog", 4000, 3000)
MinimumOneMicros == [MinimumP95Two EXCEPT !.alternative = 3999]
MinimumP95Three == [MinimumP95Two EXCEPT !.p95_days = AllThree, !.alternative = 4000]
MinimumMixedP95Two == [MinimumP95Two EXCEPT !.p95_days = MixedP95Two]
MinimumMixedP95Three == [MinimumP95Two EXCEPT !.p95_days = MixedP95Three, !.alternative = 4000]
MinimumMissingP95 == [MinimumP95Two EXCEPT !.p95_days = MissingLast]
WrongKind == [IdleOK EXCEPT !.kind = "other"]
NoQuote == [MinimumP95Two EXCEPT !.source = "none"]

Input == CASE Scenario = "failure" -> IdleMissingDay
           [] Scenario = "edge" -> MinimumP95Three
           [] OTHER -> MinimumP95Two

Inputs == {IdleOK, IdleActive, IdleMissingDay, IdleStandby, MinimumP95Two,
           MinimumOneMicros, MinimumP95Three, MinimumMixedP95Two, MinimumMixedP95Three,
           MinimumMissingP95, WrongKind, NoQuote}

CompleteDaily(samples) == DOMAIN samples = ZeroDays
DailyInvocations(samples) ==
    IF ~CompleteDaily(samples) THEN "not-assessed"
    ELSE IF {samples[day] : day \in DOMAIN samples} = {0} THEN "eligible" ELSE "not-eligible"

P95Value(samples) ==
    IF Cardinality({day \in DOMAIN samples : samples[day] >= 3}) >= 2 THEN 3
    ELSE IF Cardinality({day \in DOMAIN samples : samples[day] >= 2}) >= 29 THEN 2
    ELSE 0

SignalResult(input) ==
    IF input.kind # EndpointKind THEN "not-eligible"
    ELSE IF input.check = "ml.idle_sagemaker_endpoint" THEN
        IF ~CompleteDaily(input.invocation_days) THEN "not-assessed"
        ELSE IF input.standby THEN "not-eligible"
        ELSE DailyInvocations(input.invocation_days)
    ELSE IF input.check = "ml.oversized_inference_minimum" THEN
        IF ~CompleteDaily(input.p95_days) THEN "not-assessed"
        ELSE IF input.configured > RequiredMinimum(P95Value(input.p95_days)) THEN "eligible"
        ELSE "not-eligible"
    ELSE "not-eligible"

PairedDelta(input) ==
    IF input.source \in QuoteSources /\ input.baseline > input.alternative
    THEN input.baseline - input.alternative ELSE Missing

Result(input) == [signal |-> SignalResult(input), delta |-> PairedDelta(input), input |-> input]

AuthoritativeEvidenceAvailable == Scenario = "publication-safe"

VARIABLES phase, result, publication
vars == <<phase, result, publication>>

Init ==
    /\ phase = "ready"
    /\ result = [signal |-> "not-assessed", delta |-> Missing, input |-> IdleMissingDay]
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ result' = Result(Input)
    /\ publication' =
        IF Scenario \in {"publication-safe", "publication-violation"}
            /\ SignalResult(Input) = "eligible" /\ PairedDelta(Input) # Missing
        THEN <<[input |-> Input, delta |-> PairedDelta(Input)]>> ELSE <<>>
    /\ phase' = "done"

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ result.signal \in {"not-assessed", "not-eligible", "eligible"}
    /\ result.delta \in {-1} \cup 0..4000
    /\ result.input \in Inputs
    /\ publication \in {<<>>, <<[input |-> Input, delta |-> PairedDelta(Input)]>>}
    /\ \A input \in Inputs:
        /\ input.check \in Checks
        /\ input.kind \in {EndpointKind, "other"}
        /\ input.standby \in BOOLEAN
        /\ input.configured \in 0..4
        /\ DOMAIN input.invocation_days \subseteq ZeroDays
        /\ DOMAIN input.p95_days \subseteq ZeroDays
        /\ {input.invocation_days[day] : day \in DOMAIN input.invocation_days} \subseteq {0, 1}
        /\ {input.p95_days[day] : day \in DOMAIN input.p95_days} \subseteq {0, 2, 3}
        /\ input.source \in QuoteSources \cup {"none"}
        /\ input.baseline \in 0..4000
        /\ input.alternative \in 0..4000

ContractExamples ==
    /\ RequiredMinimum(2) = 3
    /\ RequiredMinimum(3) = 4
    /\ SignalResult(IdleOK) = "eligible"
    /\ SignalResult(IdleActive) = "not-eligible"
    /\ SignalResult(IdleMissingDay) = "not-assessed"
    /\ SignalResult(IdleStandby) = "not-eligible"
    /\ SignalResult(MinimumP95Two) = "eligible"
    /\ SignalResult(MinimumP95Three) = "not-eligible"
    /\ SignalResult(MinimumMixedP95Two) = "eligible"
    /\ SignalResult(MinimumMixedP95Three) = "not-eligible"
    /\ SignalResult(MinimumMissingP95) = "not-assessed"
    /\ SignalResult(WrongKind) = "not-eligible"
    /\ SignalResult(NoQuote) = "eligible"
    /\ PairedDelta(MinimumP95Two) = 1000
    /\ SignalResult(MinimumOneMicros) = "eligible"
    /\ PairedDelta(MinimumOneMicros) = 1
    /\ PairedDelta(NoQuote) = Missing

NoUnverifiedPublication ==
    publication = <<>> \/ (AuthoritativeEvidenceAvailable /\ Len(publication) = 1)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done"
    /\ result.input = MinimumP95Two
    /\ result.signal = "eligible" /\ result.delta = 1000

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done"
    /\ result.input = IdleMissingDay
    /\ result.signal = "not-assessed"

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done"
    /\ result.input = MinimumP95Three
    /\ result.signal = "not-eligible"

PublicationSafeWitness ==
    /\ Scenario = "publication-safe" /\ phase = "done"
    /\ Len(publication) = 1 /\ result.signal = "eligible"

PublicationViolationWitness ==
    /\ Scenario = "publication-violation" /\ phase = "done"
    /\ publication # <<>>
    /\ ~AuthoritativeEvidenceAvailable

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedPublicationSafe == ~PublicationSafeWitness
NotReachedUnverifiedPublication == ~PublicationViolationWitness
====
