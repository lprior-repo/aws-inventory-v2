---- MODULE AssessmentWml01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "rejected", "publication-safe", "publication-violation"}
ASSUME Scenario \in Scenarios

Checks == {"ml.idle_sagemaker_endpoint", "ml.oversized_inference_minimum"}
EndpointKind == "AWS::SageMaker::Endpoint"
Missing == -1
Productions == {"missing", "true", "false"}
ZeroDays == 0..29

RequiredMinimum(p95) == (5 * p95 + 3) \div 4

AllZero == [day \in ZeroDays |-> 0]
AllTwo == [day \in ZeroDays |-> 2]
AllThree == [day \in ZeroDays |-> 3]
MissingLast == [day \in 0..28 |-> 0]
MixedP95Two == [day \in ZeroDays |-> IF day = 29 THEN 3 ELSE 2]
MixedP95Three == [day \in ZeroDays |-> IF day = 0 THEN 2 ELSE 3]

\* production: "true" or "false" when the endpoint's production-or-scheduled
\* status is known, "missing" when it is not. Only the idle check consults it.
\* quoted: a paired rate quote was priced. bound: the quote binding matches the
\* deployed endpoint and finding (the publication gate).
Base(check, invocation_days, p95_days, standby, configured, quoted, baseline, alternative) ==
    [check |-> check, kind |-> EndpointKind, invocation_days |-> invocation_days,
     p95_days |-> p95_days, standby |-> standby, production |-> "false",
     configured |-> configured, quoted |-> quoted, bound |-> TRUE,
     baseline |-> baseline, alternative |-> alternative]

IdleOK == Base("ml.idle_sagemaker_endpoint", AllZero, AllZero, FALSE, 4, TRUE, 4000, 0)
IdleActive == [IdleOK EXCEPT !.invocation_days = [AllZero EXCEPT ![29] = 1]]
IdleMissingDay == [IdleOK EXCEPT !.invocation_days = MissingLast]
IdleStandby == [IdleOK EXCEPT !.standby = TRUE]
IdleProduction == [IdleOK EXCEPT !.production = "true"]
IdleMissingProduction == [IdleOK EXCEPT !.production = "missing"]
MinimumP95Two == Base("ml.oversized_inference_minimum", AllZero, AllTwo, FALSE, 4, TRUE, 4000, 3000)
MinimumOneMicros == [MinimumP95Two EXCEPT !.alternative = 3999]
MinimumP95Three == [MinimumP95Two EXCEPT !.p95_days = AllThree, !.alternative = 4000]
MinimumMixedP95Two == [MinimumP95Two EXCEPT !.p95_days = MixedP95Two]
MinimumMixedP95Three == [MinimumP95Two EXCEPT !.p95_days = MixedP95Three, !.alternative = 4000]
MinimumMissingP95 == [MinimumP95Two EXCEPT !.p95_days = MissingLast]
WrongKind == [IdleOK EXCEPT !.kind = "other"]
NoQuote == [MinimumP95Two EXCEPT !.quoted = FALSE]
PublicationUnbound == [MinimumP95Two EXCEPT !.bound = FALSE]

Input == CASE Scenario = "failure" -> IdleMissingDay
           [] Scenario = "edge" -> MinimumP95Three
           [] Scenario = "rejected" -> IdleProduction
           [] Scenario = "publication-violation" -> PublicationUnbound
           [] OTHER -> MinimumP95Two

Inputs == {IdleOK, IdleActive, IdleMissingDay, IdleStandby, IdleProduction,
           IdleMissingProduction, MinimumP95Two, MinimumOneMicros, MinimumP95Three,
           MinimumMixedP95Two, MinimumMixedP95Three, MinimumMissingP95, WrongKind,
           NoQuote, PublicationUnbound}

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
        ELSE IF input.production = "missing" THEN "not-assessed"
        ELSE IF input.production = "true" THEN "not-eligible"
        ELSE DailyInvocations(input.invocation_days)
    ELSE IF input.check = "ml.oversized_inference_minimum" THEN
        IF ~CompleteDaily(input.p95_days) THEN "not-assessed"
        ELSE IF input.configured > RequiredMinimum(P95Value(input.p95_days)) THEN "eligible"
        ELSE "not-eligible"
    ELSE "not-eligible"

\* A priced delta needs a quote and a non-negative paired difference. Equal
\* baseline and alternative price to zero, matching the Rust quantity check.
PairedDelta(input) ==
    IF input.quoted /\ input.baseline >= input.alternative
    THEN input.baseline - input.alternative ELSE Missing

Result(input) == [signal |-> SignalResult(input), delta |-> PairedDelta(input), input |-> input]

VARIABLES phase, result, publication
vars == <<phase, result, publication>>

\* The publication-violation scenario models a publisher that skips the binding
\* gate; the safe scenario publishes only bound evidence.
Publishes ==
    /\ Scenario \in {"publication-safe", "publication-violation"}
    /\ SignalResult(Input) = "eligible" /\ PairedDelta(Input) # Missing
    /\ (Scenario = "publication-violation" \/ Input.bound)

Init ==
    /\ phase = "ready"
    /\ result = [signal |-> "not-assessed", delta |-> Missing, input |-> IdleMissingDay]
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ result' = Result(Input)
    /\ publication' =
        IF Publishes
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
        /\ input.production \in Productions
        /\ input.configured \in 0..4
        /\ DOMAIN input.invocation_days \subseteq ZeroDays
        /\ DOMAIN input.p95_days \subseteq ZeroDays
        /\ {input.invocation_days[day] : day \in DOMAIN input.invocation_days} \subseteq {0, 1}
        /\ {input.p95_days[day] : day \in DOMAIN input.p95_days} \subseteq {0, 2, 3}
        /\ input.quoted \in BOOLEAN
        /\ input.bound \in BOOLEAN
        /\ input.baseline \in 0..4000
        /\ input.alternative \in 0..4000

ContractExamples ==
    /\ RequiredMinimum(2) = 3
    /\ RequiredMinimum(3) = 4
    /\ SignalResult(IdleOK) = "eligible"
    /\ SignalResult(IdleActive) = "not-eligible"
    /\ SignalResult(IdleMissingDay) = "not-assessed"
    /\ SignalResult(IdleStandby) = "not-eligible"
    /\ SignalResult(IdleProduction) = "not-eligible"
    /\ SignalResult(IdleMissingProduction) = "not-assessed"
    /\ SignalResult(MinimumP95Two) = "eligible"
    /\ SignalResult(MinimumP95Three) = "not-eligible"
    /\ SignalResult(MinimumMixedP95Two) = "eligible"
    /\ SignalResult(MinimumMixedP95Three) = "not-eligible"
    /\ SignalResult(MinimumMissingP95) = "not-assessed"
    /\ SignalResult(WrongKind) = "not-eligible"
    /\ SignalResult(NoQuote) = "eligible"
    /\ SignalResult(PublicationUnbound) = "eligible"
    /\ PairedDelta(MinimumP95Two) = 1000
    /\ SignalResult(MinimumOneMicros) = "eligible"
    /\ PairedDelta(MinimumOneMicros) = 1
    /\ PairedDelta(MinimumP95Three) = 0
    /\ PairedDelta(NoQuote) = Missing

\* Publication requires bound evidence. A publication, if any, is the single
\* evaluated input and must carry a matching quote binding.
NoUnverifiedPublication ==
    publication = <<>> \/ (Len(publication) = 1 /\ publication[1].input.bound)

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

RejectedWitness ==
    /\ Scenario = "rejected" /\ phase = "done"
    /\ result.input = IdleProduction
    /\ result.signal = "not-eligible" /\ publication = <<>>

PublicationSafeWitness ==
    /\ Scenario = "publication-safe" /\ phase = "done"
    /\ Len(publication) = 1 /\ result.signal = "eligible"

PublicationViolationWitness ==
    /\ Scenario = "publication-violation" /\ phase = "done"
    /\ publication # <<>>
    /\ publication[1].input.bound = FALSE

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRejected == ~RejectedWitness
NotReachedPublicationSafe == ~PublicationSafeWitness
NotReachedUnverifiedPublication == ~PublicationViolationWitness
====
