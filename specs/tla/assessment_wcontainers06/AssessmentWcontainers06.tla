---- MODULE AssessmentWcontainers06 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "precedence", "scope", "period", "observation"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers06"
CurInputID == "aws-inventory-v2-aiwcontainers06"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"memory", "desired"}
Kinds == {"EcsService", "EcsCluster"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}

Missing == -1
ArithmeticLimit == 1000
RateDomain == {Missing, 1, 10, ArithmeticLimit}
QuantDomain == 0..100
ThresholdMemory == 10
ThresholdDesired == 20
RetentionDays == 30
AgeDomain == {28, 29, 30}

Evidence(kind, mem_obs, prov, peak_mem, task_obs, desired, peak_tasks, age, prot) ==
    [kind |-> kind, mem_obs |-> mem_obs, prov |-> prov, peak_mem |-> peak_mem,
     task_obs |-> task_obs, desired |-> desired, peak_tasks |-> peak_tasks,
     age |-> age, prot |-> prot, scope_known |-> TRUE, period |-> 17,
     observation_started_at_days |-> 0, observation_ended_at_days|-> 30,
     evidence_reference |-> "observation-A"]

Rates(mem, task) == [mem |-> mem, task |-> task]
FullRates == Rates(1, 10)
NoRates == Rates(Missing, Missing)
OverflowRates == Rates(ArithmeticLimit, 10)

Input(check, ev, rates) ==
    [check |-> check, ev |-> ev, rates |-> rates, finding_period |-> ev.period,
     finding_reference |-> ev.evidence_reference,
     th_mem |-> ThresholdMemory, th_des |-> ThresholdDesired,
     retention |-> RetentionDays]
InputAtPeriod(check, ev, rates, finding_period) ==
    [Input(check, ev, rates) EXCEPT !.finding_period = finding_period]
InputAtReference(check, ev, rates, finding_reference) ==
    [Input(check, ev, rates) EXCEPT !.finding_reference = finding_reference]

PublicInput(input) == input


SvcMemPriced == Evidence("EcsService", TRUE, 100, 90, TRUE, 1, 1, 30, FALSE)
SvcDesiredPriced == Evidence("EcsService", TRUE, 100, 100, TRUE, 3, 1, 30, FALSE)
SvcBoundary == Evidence("EcsService", TRUE, 100, 90, TRUE, 1, 1, 29, FALSE)
SvcOverflow == Evidence("EcsService", TRUE, 2, 0, TRUE, 1, 1, 30, FALSE)
SvcNoMemObs == Evidence("EcsService", FALSE, 100, 90, TRUE, 1, 1, 30, FALSE)
SvcNoTaskObs == Evidence("EcsService", TRUE, 100, 100, FALSE, 3, 1, 30, FALSE)
SvcShortWindow == [SvcMemPriced EXCEPT ! .observation_ended_at_days = 29]
ClusterActive == Evidence("EcsCluster", TRUE, 100, 0, TRUE, 10, 0, 30, FALSE)
SvcProtected == Evidence("EcsService", TRUE, 100, 0, TRUE, 10, 0, 30, TRUE)
SvcProtectedMissingObservation == Evidence("EcsService", FALSE, 100, 0, TRUE, 10, 0, 30, TRUE)
SvcYoung == Evidence("EcsService", TRUE, 100, 90, TRUE, 1, 1, 28, FALSE)
SvcThresholdBelow == Evidence("EcsService", TRUE, 100, 100, TRUE, 2, 1, 30, FALSE)
SvcThresholdExact == Evidence("EcsService", TRUE, 100, 100, TRUE, 3, 1, 30, FALSE)
SvcThresholdAbove == Evidence("EcsService", TRUE, 100, 100, TRUE, 4, 1, 30, FALSE)
SvcUnknownScope == [SvcMemPriced EXCEPT !.scope_known = FALSE]
SvcOtherPeriod == [SvcMemPriced EXCEPT !.period = 18]

RawInputs ==
    {Input("memory", SvcMemPriced, FullRates),
     Input("desired", SvcDesiredPriced, FullRates),
     Input("desired", SvcThresholdBelow, FullRates),
     Input("desired", SvcThresholdExact, FullRates),
     Input("desired", SvcThresholdAbove, FullRates),
     Input("memory", SvcBoundary, FullRates),
     Input("memory", SvcOverflow, OverflowRates),
     Input("memory", SvcNoMemObs, FullRates),
     Input("desired", SvcNoTaskObs, FullRates),
     Input("memory", ClusterActive, FullRates),
     Input("memory", SvcProtected, FullRates),
     Input("memory", SvcProtectedMissingObservation, FullRates),
     Input("memory", SvcYoung, FullRates),
     Input("memory", SvcMemPriced, NoRates),
     Input("desired", SvcDesiredPriced, NoRates),
     Input("memory", SvcUnknownScope, FullRates),
     Input("memory", SvcOtherPeriod, FullRates),
     InputAtPeriod("memory", SvcOtherPeriod, FullRates, 17),
     InputAtReference("memory", SvcMemPriced, FullRates, "observation-B")}

PublicInputs == {PublicInput(input) : input \in RawInputs}
Inputs == RawInputs \cup PublicInputs

NoResult ==
    [classification |-> "not-eligible", savings |-> 0, period |-> 0,
     input |-> Input("memory", Evidence("EcsService", FALSE, 0, 0, FALSE, 0, 0, 0, TRUE), NoRates)]

Quantity(input) ==
    IF input.check = "memory" THEN input.ev.prov - input.ev.peak_mem
    ELSE input.ev.desired - input.ev.peak_tasks

Rate(check, rates) == IF check = "memory" THEN rates.mem ELSE rates.task

Threshold(input) == IF input.check = "memory" THEN input.th_mem ELSE input.th_des

ObservationPresent(input) ==
    IF input.check = "memory" THEN input.ev.mem_obs ELSE input.ev.task_obs

Eligible(input) ==
    /\ input.ev.kind = "EcsService"
    /\ input.ev.age >= input.retention
    /\ input.ev.prot = FALSE

RatesPresent(input) == Rate(input.check, input.rates) # Missing

ValidQuantity(input) ==
    /\ input.ev.age >= 0
    /\ input.retention >= 0
ObservationCovers(input) ==
    /\ input.ev.observation_started_at_days >= 0
    /\ input.ev.observation_ended_at_days >= input.ev.observation_started_at_days
    /\ input.ev.observation_ended_at_days - input.ev.observation_started_at_days >= input.retention

Classify(input) ==
    IF ~ValidQuantity(input) THEN "not-assessed"
    ELSE IF ~Eligible(input) THEN "not-eligible"
     ELSE IF ~ObservationPresent(input) \/ ~ObservationCovers(input)
         THEN "not-assessed"
    ELSE IF (input.check = "memory" /\ (input.ev.prov < 0 \/ input.ev.peak_mem < 0))
         \/ (input.check = "desired" /\ (input.ev.desired < 0 \/ input.ev.peak_tasks < 0))
         THEN "not-assessed"
    ELSE IF Threshold(input) < 0 THEN "not-assessed"
    ELSE IF Quantity(input) < 0 THEN "not-assessed"
    ELSE IF ~RatesPresent(input) THEN "not-assessed"
    ELSE IF Rate(input.check, input.rates) < 0 THEN "not-assessed"
    ELSE IF Quantity(input) * Rate(input.check, input.rates) > ArithmeticLimit
            \/ Quantity(input) * Rate(input.check, input.rates) < -ArithmeticLimit - 1
         THEN "not-assessed"
    ELSE IF Quantity(input) * Rate(input.check, input.rates) > 0
            /\ Quantity(input) * Rate(input.check, input.rates) >= Threshold(input)
         THEN "priced"
         ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Quantity(input) * Rate(input.check, input.rates) ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     period |-> input.ev.period,
     input |-> input]

Calls ==
    CASE Scenario = "happy" -> <<PublicInput(Input("memory", SvcMemPriced, FullRates)),
                                 PublicInput(Input("desired", SvcDesiredPriced, FullRates))>>
      [] Scenario = "failure" -> <<PublicInput(Input("desired", SvcDesiredPriced, FullRates)),
                                   PublicInput(Input("desired", SvcNoTaskObs, FullRates)),
                                   PublicInput(Input("desired", SvcDesiredPriced, FullRates))>>
      [] Scenario = "edge" -> <<PublicInput(Input("memory", SvcBoundary, FullRates))>>
      [] Scenario = "precedence" -> <<PublicInput(Input("memory", SvcNoMemObs, FullRates)),
                                        PublicInput(Input("memory", SvcProtectedMissingObservation, FullRates))>>
      [] Scenario = "scope" -> <<PublicInput(Input("memory", SvcUnknownScope, FullRates)),
                                  PublicInput(Input("memory", SvcMemPriced, FullRates))>>
      [] Scenario = "period" -> <<PublicInput(InputAtPeriod("memory", SvcOtherPeriod, FullRates, 17)),
                                   PublicInput(Input("memory", SvcMemPriced, FullRates))>>
      [] Scenario = "observation" -> <<PublicInput(InputAtReference("memory", SvcMemPriced, FullRates,
                                                                     "observation-B")),
                                        PublicInput(Input("memory", SvcMemPriced, FullRates))>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in Inputs}
PublicResult(input) == Result(PublicInput(input))

PublicationFor(result) ==
    IF result.classification = "priced"
       /\ result.input.ev.scope_known
       /\ result.period = result.input.finding_period
       /\ result.input.ev.evidence_reference = result.input.finding_reference
    THEN <<result.savings>> ELSE <<>>

VARIABLES phase, call, public_result, consumer_result, history, publication, publication_history
vars == <<phase, call, public_result, consumer_result, history, publication, publication_history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
           /\ consumer_result' = IF result.input.ev.scope_known
                                     /\ result.period = result.input.finding_period
                                     /\ result.input.ev.evidence_reference = result.input.finding_reference
                                   THEN result ELSE NoResult
          /\ history' = Append(history, result)
           /\ publication' = PublicationFor(result)
          /\ publication_history' = Append(publication_history, PublicationFor(result))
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
    /\ Calls \in Seq(Inputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..1000} \cup {<<>>}
    /\ publication_history \in Seq({<<n>> : n \in 0..1000} \cup {<<>>})
    /\ Len(publication_history) <= CallLimit

EvidenceTypes ==
    /\ \A input \in Inputs :
         /\ input.check \in Checks
         /\ input.ev.kind \in Kinds
         /\ input.ev.prov \in QuantDomain
         /\ input.ev.peak_mem \in QuantDomain
         /\ input.ev.desired \in QuantDomain
         /\ input.ev.peak_tasks \in QuantDomain
         /\ input.ev.age \in AgeDomain
         /\ input.ev.evidence_reference \in {"observation-A"}
         /\ input.finding_reference \in {"observation-A", "observation-B"}
         /\ input.rates.mem \in RateDomain
         /\ input.rates.task \in RateDomain

UnknownScopeWithheldByConsumer ==
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => publication = PublicationFor(history[Len(history)]))
    /\ (Len(history) > 0 =>
         consumer_result = IF history[Len(history)].input.ev.scope_known
                               /\ history[Len(history)].period =
                                   history[Len(history)].input.finding_period
                               /\ history[Len(history)].input.ev.evidence_reference =
                                   history[Len(history)].input.finding_reference
                           THEN history[Len(history)] ELSE NoResult)
    /\ \A i \in 1..Len(history) :
        ~history[i].input.ev.scope_known => publication_history[i] = <<>>

UnknownScopeClassifiesButConsumerWithholds ==
    /\ Classify(Input("memory", SvcUnknownScope, FullRates)) = "priced"
    /\ PricedSavings(Input("memory", SvcUnknownScope, FullRates)) = 10
    /\ PublicationFor(Result(Input("memory", SvcUnknownScope, FullRates))) = <<>>
    /\ UnknownScopeWithheldByConsumer

ProtectedMissingObservationOrdering ==
    /\ Classify(Input("memory", SvcNoMemObs, FullRates)) = "not-assessed"
    /\ Classify(Input("memory", SvcProtectedMissingObservation, FullRates)) = "not-eligible"

OverflowFailsClosed ==
    /\ Quantity(Input("memory", SvcOverflow, OverflowRates)) = 2
    /\ Quantity(Input("memory", SvcOverflow, OverflowRates)) * Rate("memory", OverflowRates) > ArithmeticLimit
    /\ Classify(Input("memory", SvcOverflow, OverflowRates)) = "not-assessed"

EligibilityIsolatesCheck ==
    \A input \in Inputs :
        (ValidQuantity(input) => (Eligible(input) <=> Classify(input) # "not-eligible"))
    /\ Classify(Input("memory", ClusterActive, FullRates)) = "not-eligible"
    /\ Classify(Input("memory", SvcProtected, FullRates)) = "not-eligible"
    /\ Classify(Input("memory", SvcProtectedMissingObservation, FullRates)) = "not-eligible"
    /\ Classify(Input("memory", SvcYoung, FullRates)) = "not-eligible"
    /\ Classify(Input("memory", SvcMemPriced, FullRates)) = "priced"
    /\ Classify(Input("desired", SvcDesiredPriced, FullRates)) = "priced"

ThresholdEitherSide ==
    /\ Classify(Input("desired", SvcDesiredPriced, NoRates)) = "not-assessed"
    /\ PricedSavings(Input("desired", SvcDesiredPriced, NoRates)) = 0
    /\ Classify(Input("desired", SvcDesiredPriced, FullRates)) = "priced"
    /\ Classify(Input("desired", SvcThresholdBelow, FullRates)) = "below-threshold"
    /\ Classify(Input("desired", SvcThresholdExact, FullRates)) = "priced"
    /\ Classify(Input("desired", SvcThresholdAbove, FullRates)) = "priced"
    /\ \A input \in Inputs :
        (input.check = "desired" /\ ValidQuantity(input) /\ Eligible(input) /\ ObservationPresent(input) /\ RatesPresent(input)
            /\ Quantity(input) >= 0 /\ Threshold(input) >= 0 /\ Rate(input.check, input.rates) >= 0 =>
            (Classify(input) = "priced" <=>
                 Quantity(input) * Rate(input.check, input.rates) <= ArithmeticLimit
                 /\ Quantity(input) * Rate(input.check, input.rates) >= -ArithmeticLimit - 1
                 /\ Quantity(input) * Rate(input.check, input.rates) > 0
                 /\ Quantity(input) * Rate(input.check, input.rates) >= Threshold(input))
            /\ (Classify(input) = "below-threshold" <=>
                 Quantity(input) * Rate(input.check, input.rates) <= ArithmeticLimit
                 /\ Quantity(input) * Rate(input.check, input.rates) >= -ArithmeticLimit - 1
                 /\ (Quantity(input) * Rate(input.check, input.rates) <= 0
                     \/ Quantity(input) * Rate(input.check, input.rates) < Threshold(input))))
    /\ Classify(Input("memory", SvcBoundary, FullRates)) = "not-eligible"
    /\ Classify(Input("memory", SvcNoMemObs, FullRates)) = "not-assessed"
    /\ Classify(Input("desired", SvcNoTaskObs, FullRates)) = "not-assessed"
    /\ OverflowFailsClosed
    /\ ProtectedMissingObservationOrdering

NotAssessedHasNoSavings ==
    /\ \A input \in Inputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ (Len(history) = 0 => publication = <<>>)
    /\ \A index \in 1..Len(history) :
        history[index].classification = "not-assessed" =>
            /\ history[index].savings = 0
            /\ publication_history[index] = <<>>
    /\ Classify(Input("memory", SvcMemPriced, NoRates)) = "not-assessed"
    /\ PricedSavings(Input("memory", SvcMemPriced, NoRates)) = 0
    /\ Classify(Input("desired", SvcDesiredPriced, NoRates)) = "not-assessed"

PricedSavingsEqualsQuantity ==
    /\ \A input \in Inputs :
        Classify(input) = "priced" => PricedSavings(input) = Quantity(input) * Rate(input.check, input.rates)
    /\ PricedSavings(Input("memory", SvcMemPriced, FullRates)) = 10

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 =>
         consumer_result = IF history[Len(history)].input.ev.scope_known
                               /\ history[Len(history)].period =
                                   history[Len(history)].input.finding_period
                               /\ history[Len(history)].input.ev.evidence_reference =
                                   history[Len(history)].input.finding_reference
                           THEN history[Len(history)] ELSE NoResult)

ObservationReferenceGatesConsumerProjection ==
    /\ (Len(history) > 0 =>
        ((consumer_result # NoResult)
            <=> (history[Len(history)].input.ev.evidence_reference =
                 history[Len(history)].input.finding_reference
                 /\ history[Len(history)].input.ev.scope_known
                 /\ history[Len(history)].period = history[Len(history)].input.finding_period)))
    /\ \A i \in 1..Len(history) :
        (history[i].input.ev.evidence_reference # history[i].input.finding_reference
            => publication_history[i] = <<>>)

ScopeGatesConsumerProjection ==
    /\ Len(history) = Len(publication_history)
    /\ \A i \in 1..Len(history) :
         (history[i].classification = "priced"
             /\ history[i].input.ev.scope_known
             /\ history[i].period = history[i].input.finding_period
             /\ history[i].input.ev.evidence_reference = history[i].input.finding_reference
             => publication_history[i] = <<history[i].savings>>)
         /\ ((~history[i].input.ev.scope_known
             \/ history[i].period # history[i].input.finding_period
             \/ history[i].input.ev.evidence_reference # history[i].input.finding_reference)
             => publication_history[i] = <<>>)

NoUnverifiedPublication ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "priced"
        /\ public_result.input.ev.scope_known
        /\ public_result.period = public_result.input.finding_period
        /\ public_result.input.ev.evidence_reference = public_result.input.finding_reference
        => publication = <<public_result.savings>>)
    /\ ((~public_result.input.ev.scope_known
        \/ public_result.period # public_result.input.finding_period
        \/ public_result.input.ev.evidence_reference # public_result.input.finding_reference
        \/ public_result.classification # "priced")
        => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

RawFailureTrace ==
    <<Result(Input("desired", SvcDesiredPriced, FullRates)),
      Result(Input("desired", SvcNoTaskObs, FullRates)),
      Result(Input("desired", SvcDesiredPriced, FullRates))>>

RawClassifierObligations ==
    /\ RawFailureTrace[1].classification = "priced"
    /\ RawFailureTrace[1].savings = 20
    /\ RawFailureTrace[2].classification = "not-assessed"
    /\ RawFailureTrace[2].savings = 0
    /\ RawFailureTrace[3].classification = "priced"
    /\ RawFailureTrace[3].savings = 20
    /\ Result(Input("memory", SvcMemPriced, FullRates)).classification = "priced"
    /\ Result(Input("desired", SvcDesiredPriced, FullRates)).classification = "priced"
    /\ Result(Input("desired", SvcDesiredPriced, FullRates)).savings = 20

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = PublicResult(Input("memory", SvcMemPriced, FullRates))
    /\ history[1].classification = "priced"
    /\ history[1].savings = 10
    /\ history[2] = PublicResult(Input("desired", SvcDesiredPriced, FullRates))
    /\ history[2].classification = "priced"
    /\ history[2].savings = 20
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication_history = << <<10>>, <<20>> >>
    /\ publication = <<20>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = PublicResult(Input("desired", SvcDesiredPriced, FullRates))
    /\ history[1].classification = "priced"
    /\ history[1].input.finding_period = 17
    /\ history[1].input.ev.period = 17
    /\ history[1].savings = 20
    /\ history[2] = PublicResult(Input("desired", SvcNoTaskObs, FullRates))
    /\ history[2].classification = "not-assessed"
    /\ history[2].input.ev.task_obs = FALSE
    /\ history[2].savings = 0
    /\ publication_history[2] = <<>>
    /\ history[3] = PublicResult(Input("desired", SvcDesiredPriced, FullRates))
    /\ history[3].classification = "priced"
    /\ history[3].savings = 20
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication_history = << <<20>>, <<>>, <<20>> >>
    /\ publication = <<20>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = PublicResult(Input("memory", SvcBoundary, FullRates))
    /\ history[1].classification = "not-eligible"
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication_history = << <<>> >>
    /\ publication = <<>>

ProtectedMissingObservationWitness ==
    /\ Scenario = "precedence"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = PublicResult(Input("memory", SvcNoMemObs, FullRates))
    /\ history[1].classification = "not-assessed"
    /\ history[2] = PublicResult(Input("memory", SvcProtectedMissingObservation, FullRates))
    /\ history[2].classification = "not-eligible"
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication_history = << <<>>, <<>> >>
    /\ publication = <<>>

ScopeWitness ==
    /\ Scenario = "scope"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = PublicResult(Input("memory", SvcUnknownScope, FullRates))
    /\ history[1].classification = "priced"
    /\ history[1].savings = 10
    /\ history[2] = PublicResult(Input("memory", SvcMemPriced, FullRates))
    /\ history[2].classification = "priced"
    /\ history[2].savings = 10
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<10>>
    /\ publication_history = << <<>>, <<10>> >>
    /\ UnknownScopeClassifiesButConsumerWithholds


ResultPeriodComesFromEvidence ==
    /\ \A input \in Inputs : Result(input).period = input.ev.period
    /\ Result(InputAtPeriod("memory", SvcOtherPeriod, FullRates, 17)).period = 18
    /\ PublicResult(InputAtPeriod("memory", SvcOtherPeriod, FullRates, 17)).period = 18
    /\ InputAtPeriod("memory", SvcOtherPeriod, FullRates, 17).finding_period = 17

PeriodWitness ==
    /\ Scenario = "period"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = PublicResult(InputAtPeriod("memory", SvcOtherPeriod, FullRates, 17))
    /\ history[1].period = 18
    /\ history[1].input.finding_period = 17
    /\ history[1].input.ev.period = 18
    /\ history[1].classification = "priced"
    /\ publication_history[1] = <<>>
    /\ history[2] = PublicResult(Input("memory", SvcMemPriced, FullRates))
    /\ history[2].period = 17
    /\ history[2].input.finding_period = 17
    /\ history[2].input.ev.period = 17
    /\ history[2].classification = "priced"
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication_history = << <<>>, <<10>> >>
    /\ publication = <<10>>

ObservationWitness ==
    /\ Scenario = "observation"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = PublicResult(InputAtReference("memory", SvcMemPriced, FullRates,
                                                 "observation-B"))
    /\ history[1].classification = "priced"
    /\ history[1].savings = 10
    /\ history[1].input.ev.evidence_reference = "observation-A"
    /\ history[1].input.finding_reference = "observation-B"
    /\ history[1].period = history[1].input.finding_period
    /\ publication_history[1] = <<>>
    /\ history[2] = PublicResult(Input("memory", SvcMemPriced, FullRates))
    /\ history[2].classification = "priced"
    /\ history[2].savings = 10
    /\ history[2].input.ev.evidence_reference = "observation-A"
    /\ history[2].input.finding_reference = "observation-A"
    /\ history[2].period = history[2].input.finding_period
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication_history = << <<>>, <<10>> >>
    /\ publication = <<10>>

FailureWitnessExecutes == FailureWitness
ObservationWitnessExecutes == ObservationWitness
ScopeWitnessExecutes == ScopeWitness

NotReachedObservation == ~ObservationWitness
NotReachedPeriod == ~PeriodWitness
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedPrecedence == ~ProtectedMissingObservationWitness
NotReachedScope == ~ScopeWitness
====
