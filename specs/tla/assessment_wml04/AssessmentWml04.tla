---- MODULE AssessmentWml04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwml04"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"gpu-inference-headroom", "idle-async-endpoint"}
Kinds == {"gpu-inference", "async-endpoint", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1
HoursDomain == {Missing, 0, 20, 99, 100, 744, 745}
InvocationDomain == {Missing, 0, 1}
RateDomain == {Missing, 10000, 10000000, 1000000000}
PctDomain == {Missing, 0, 30, 90, 99, 100}
Threshold == 100

Base(check, kind, hours, lookback, gpu_obs, peak, min, ep_obs, retention, rate, threshold) ==
    [check |-> check, kind |-> kind,
     instance_type_digest |-> 11, deployed_resource_digest |-> 7,
     hours |-> hours, lookback |-> lookback,
     gpu_observed |-> gpu_obs, peak |-> peak, min |-> min,
     endpoint_observed |-> ep_obs, invocations |-> Missing, retention |-> retention,
     rate |-> rate, threshold |-> threshold,
     subject |-> "i-0abc1234", evidence |-> check, period |-> 7]

Gpu == [Base("gpu-inference-headroom", "gpu-inference", Missing, 744,
            TRUE, 30, 0, FALSE, FALSE, 10000, Threshold) EXCEPT !.invocations = 1]
AtThreshold == [Base("gpu-inference-headroom", "gpu-inference", Missing, 100,
                    TRUE, 100, 0, FALSE, FALSE, 10000, Threshold) EXCEPT !.invocations = 1]
JustBelow == [Base("gpu-inference-headroom", "gpu-inference", Missing, 100,
                  TRUE, 99, 0, FALSE, FALSE, 10000, Threshold) EXCEPT !.invocations = 1]
Endpoint == [Base("idle-async-endpoint", "async-endpoint", 20, 744,
                 FALSE, Missing, Missing, TRUE, FALSE, 10000, 20)
             EXCEPT !.invocations = 0, !.instance_type_digest = Missing]
ActiveEndpoint == [Endpoint EXCEPT !.endpoint_observed = TRUE, !.invocations = 1]
ActiveEndpointNoObs == [ActiveEndpoint EXCEPT !.endpoint_observed = FALSE]
EndpointAtThreshold == [Endpoint EXCEPT !.hours = 20, !.threshold = 20]
NoGpuObs == [Gpu EXCEPT !.gpu_observed = FALSE, !.peak = Missing, !.min = Missing]
NoLookback == [Gpu EXCEPT !.lookback = Missing]
NoRate == [Gpu EXCEPT !.rate = Missing]
EndpointNoObs == [Endpoint EXCEPT !.endpoint_observed = FALSE]
EndpointMissingInvocations == [Endpoint EXCEPT !.invocations = Missing]
EndpointRetention == [Endpoint EXCEPT !.retention = TRUE]
EndpointNoHours == [Endpoint EXCEPT !.hours = Missing]
PartialEndpoint == [Endpoint EXCEPT !.hours = Missing, !.lookback = Missing]
NoInstance == [Gpu EXCEPT !.instance_type_digest = Missing]
NoDeployed == [Endpoint EXCEPT !.deployed_resource_digest = Missing]
WrongKind == [Gpu EXCEPT !.kind = "async-endpoint"]

AllInputs == {Gpu, AtThreshold, JustBelow, Endpoint, ActiveEndpoint, EndpointAtThreshold,
              NoGpuObs, NoLookback, NoRate, EndpointNoObs, EndpointMissingInvocations, EndpointRetention,
              ActiveEndpointNoObs,
              EndpointNoHours, PartialEndpoint, NoInstance, NoDeployed, WrongKind}
Calls == CASE Scenario = "happy" -> <<Gpu, Endpoint>>
          [] Scenario = "failure" ->
              <<Gpu, NoGpuObs, NoLookback, Gpu, Endpoint, EndpointNoObs,
                PartialEndpoint, Endpoint, NoDeployed, EndpointAtThreshold,
                EndpointMissingInvocations, EndpointNoHours, EndpointNoObs, ActiveEndpoint>>
          [] Scenario = "edge" -> <<AtThreshold>>
CallLimit == Len(Calls)

Eligible(input) ==
    /\ ((input.check = "gpu-inference-headroom" /\ input.kind = "gpu-inference")
        \/ (input.check = "idle-async-endpoint" /\ input.kind = "async-endpoint"))
    /\ input.retention = FALSE
Active(input) == input.kind = "async-endpoint" /\ input.endpoint_observed /\ input.invocations # Missing /\ input.invocations > 0

RequiredPresent(input) ==
    /\ input.rate >= 0
    /\ input.deployed_resource_digest >= 0
    /\ IF input.check = "gpu-inference-headroom"
       THEN input.instance_type_digest >= 0
            /\ input.invocations >= 0 /\ input.lookback >= 0 /\ input.gpu_observed
            /\ input.peak >= 0 /\ input.min >= 0 /\ input.min <= input.peak
       ELSE input.endpoint_observed /\ input.hours >= 0
            /\ input.lookback >= 0 /\ input.hours <= input.lookback
            /\ input.invocations = 0

Delta(input) ==
    IF input.check = "gpu-inference-headroom"
    THEN LET headroom == input.peak - input.min
             scaled == headroom * input.lookback
         IN (((scaled \div 100) * input.rate) \div 10000)
    ELSE (input.hours * input.rate) \div 10000

Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.invocations = Missing THEN "not-assessed"
    ELSE IF Active(input) THEN "not-eligible"
    ELSE IF input.kind = "async-endpoint" /\ ~input.endpoint_observed THEN "not-assessed"
    ELSE IF input.deployed_resource_digest = Missing THEN "not-assessed"
    ELSE IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
         THEN "priced" ELSE "below-threshold"

Savings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
Result(input) == [classification |-> Classify(input), savings |-> Savings(input), input |-> input]
ConsumerResult(input) ==
    IF input.kind = "async-endpoint"
       /\ (Classify(input) = "priced" \/ Classify(input) = "below-threshold")
    THEN [classification |-> "not-assessed", savings |-> 0,
          reason |-> "missing-endpoint-rate-binding", input |-> input]
    ELSE Result(input)
NoResult == [classification |-> "not-eligible", savings |-> 0, input |-> WrongKind]
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
ConsumerResultDomain == ResultDomain \cup {ConsumerResult(i) : i \in AllInputs}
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
          /\ consumer_result' = ConsumerResult(Calls[call])
          /\ history' = Append(history, result)
          /\ publication' = IF ConsumerResult(Calls[call]).classification = "priced"
                            THEN <<ConsumerResult(Calls[call]).savings>> ELSE <<>>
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
    /\ consumer_result \in ConsumerResultDomain
    /\ history \in Seq(ResultDomain)
    /\ publication \in PublicationDomain
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.hours \in HoursDomain
        /\ input.invocations \in InvocationDomain
        /\ input.lookback \in HoursDomain
        /\ input.peak \in PctDomain
        /\ input.min \in PctDomain
        /\ input.rate \in RateDomain
        /\ input.instance_type_digest \in {Missing, 11}
        /\ input.deployed_resource_digest \in {Missing, 7}
        /\ input.gpu_observed \in BOOLEAN
        /\ input.endpoint_observed \in BOOLEAN
        /\ input.retention \in BOOLEAN
        /\ input.threshold \in {20, Threshold, 500}
        /\ input.subject = "i-0abc1234"
        /\ input.period = 7

EvidenceTypes ==
    /\ Gpu.check # Endpoint.check
    /\ Gpu.evidence # Endpoint.evidence
    /\ Gpu.subject = Endpoint.subject
    /\ Gpu.period = Endpoint.period
    /\ Gpu.kind = "gpu-inference" /\ Endpoint.kind = "async-endpoint"
    /\ NoGpuObs.gpu_observed = FALSE /\ NoGpuObs.peak = Missing
    /\ NoLookback.lookback = Missing
    /\ EndpointNoObs.endpoint_observed = FALSE
    /\ Classify(EndpointNoObs) = "not-assessed"
    /\ ActiveEndpointNoObs.endpoint_observed = FALSE
    /\ ActiveEndpointNoObs.invocations = 1
    /\ Classify(ActiveEndpointNoObs) = "not-assessed"
    /\ Classify(EndpointMissingInvocations) = "not-assessed"
    /\ Classify(EndpointNoHours) = "not-assessed"
    /\ EndpointMissingInvocations.invocations = Missing
    /\ Classify(EndpointMissingInvocations) = "not-assessed"
    /\ EndpointRetention.retention = TRUE
    /\ Classify(EndpointRetention) = "not-eligible"
    /\ ActiveEndpoint.invocations = 1
    /\ ActiveEndpoint.endpoint_observed = TRUE
    /\ Classify(ActiveEndpoint) = "not-eligible"
    /\ Classify(ActiveEndpointNoObs) = "not-assessed"
    /\ PartialEndpoint.hours = Missing /\ PartialEndpoint.lookback = Missing
    /\ NoInstance.instance_type_digest = Missing
    /\ NoDeployed.deployed_resource_digest = Missing
    /\ AtThreshold.peak = 100 /\ AtThreshold.lookback = 100
    /\ JustBelow.peak = 99 /\ JustBelow.lookback = 100
    /\ Endpoint.threshold = 20
    /\ EndpointAtThreshold.hours = 20
    /\ EndpointAtThreshold.threshold = 20
    /\ EndpointAtThreshold.rate = 10000

EligibilityIsolatesCheck ==
    /\ Classify(Gpu) = "priced"
    /\ Classify(Endpoint) = "priced"
    /\ Classify(WrongKind) = "not-eligible"
    /\ Classify(EndpointRetention) = "not-eligible"
    /\ Gpu.check # Endpoint.check

ThresholdEitherSide ==
    /\ Classify(AtThreshold) = "priced" /\ Delta(AtThreshold) = Threshold
    /\ Classify(JustBelow) = "below-threshold" /\ Delta(JustBelow) = Threshold - 1
    /\ Classify(EndpointAtThreshold) = "priced"
    /\ Delta(EndpointAtThreshold) = (EndpointAtThreshold.threshold * EndpointAtThreshold.rate) \div 10000
    /\ Classify(ActiveEndpoint) = "not-eligible"
    /\ \A input \in AllInputs:
        Classify(input) = "priced" <=>
             (Eligible(input) /\ ~Active(input) /\ RequiredPresent(input)
              /\ Delta(input) > 0 /\ Delta(input) >= input.threshold)

NotAssessedHasNoSavings ==
    /\ Classify(NoGpuObs) = "not-assessed"
    /\ Classify(NoLookback) = "not-assessed"
    /\ Classify(NoRate) = "not-assessed"
    /\ Classify(EndpointNoObs) = "not-assessed"
    /\ Classify(EndpointMissingInvocations) = "not-assessed"
    /\ Classify(EndpointNoHours) = "not-assessed"
    /\ Classify(PartialEndpoint) = "not-assessed"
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
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => consumer_result = ConsumerResult(history[Len(history)].input))

NoUnverifiedPublication ==
    /\ (consumer_result.classification # "priced" => publication = <<>>)
    /\ (consumer_result.classification = "priced" => publication = <<consumer_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(Gpu) /\ history[1].savings = 223
    /\ history[2] = Result(Endpoint) /\ history[2].classification = "priced"
    /\ history[2].savings = 20
    /\ Delta(Endpoint) = (Endpoint.hours * Endpoint.rate) \div 10000
    /\ public_result = history[2]
    /\ consumer_result = ConsumerResult(Endpoint)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.savings = 0
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 14
    /\ history[1] = Result(Gpu) /\ history[1].classification = "priced"
    /\ history[2] = Result(NoGpuObs) /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(NoLookback) /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(Gpu) /\ history[4].classification = "priced"
    /\ history[5] = Result(Endpoint) /\ history[5].classification = "priced"
    /\ history[5].savings = 20
    /\ history[6] = Result(EndpointNoObs) /\ history[6].classification = "not-assessed"
    /\ history[7] = Result(PartialEndpoint) /\ history[7].classification = "not-assessed"
    /\ history[7].savings = 0
    /\ history[8] = Result(Endpoint) /\ history[8].classification = "priced"
    /\ history[8].savings = 20
    /\ history[9] = Result(NoDeployed) /\ history[9].classification = "not-assessed"
    /\ history[9].savings = 0
    /\ history[10] = Result(EndpointAtThreshold) /\ history[10].classification = "priced"
    /\ history[10].savings = 20
    /\ history[11] = Result(EndpointMissingInvocations)
    /\ history[11].classification = "not-assessed"
    /\ history[11].savings = 0
    /\ history[12] = Result(EndpointNoHours)
    /\ history[12].classification = "not-assessed"
    /\ history[12].savings = 0
    /\ history[13] = Result(EndpointNoObs)
    /\ history[13].classification = "not-assessed"
    /\ history[13].savings = 0
    /\ history[14] = Result(ActiveEndpoint)
    /\ history[14].classification = "not-eligible"
    /\ history[14].savings = 0
    /\ publication = <<>>
    /\ consumer_result = ConsumerResult(ActiveEndpoint)
    /\ consumer_result.classification = "not-eligible"
    /\ consumer_result.savings = 0

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(AtThreshold) /\ history[1].savings = Threshold
    /\ Delta(AtThreshold) = Threshold
    /\ public_result = history[1] /\ consumer_result = ConsumerResult(AtThreshold)
    /\ publication = <<Threshold>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
