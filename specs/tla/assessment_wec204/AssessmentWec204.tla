---- MODULE AssessmentWec204 ----
EXTENDS Integers, Sequences, FiniteSets

\* Refinement map: Evaluate abstracts production `classify` in waste/wec204.rs;
\* Consume abstracts `intake_publications` and `consume_publications` in
\* waste/wec204/savings.rs. Scenario inputs assume an observation/evidence binding;
\* this model does not establish the external producer's metric provenance.
\* No authoritative quote is available in these scenarios; observations remain
\* unpriced. The happy case batches exact duplicate observations for one outcome.

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "scope-collision"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec204"
ConsumerID == "aws-inventory-v2-aitsavings"
ReservedID == "wec204.expiring_reserved_capacity"
HostID == "wec204.idle_dedicated_host"
Checks == {ReservedID, HostID}
ResourceKinds == {"reserved-capacity", "dedicated-host", "instance"}
Exclusions == {"none", "protection", "retention"}
Missing == -1
NoSavings == "no-savings"
\* Price inputs are absent: policy matches stay unpriced without authoritative quotes.
NoResult == [classification |-> "empty", savings |-> NoSavings,
             subject |-> "", period |-> 0, check |-> ""]
Horizon == 30
RequiredMinDays == 14

RiInput ==
    [subject |-> "ri-1", period |-> 70, check |-> ReservedID, reference |-> 70,
     kind |-> "reserved-capacity", end_days |-> 10, count |-> 2,
     reserved |-> 50000, on_demand |-> 60000, host_cost |-> Missing,
     price_source |-> Missing, currency |-> Missing, price_unit |-> Missing,
     effective_date |-> Missing,
     hours |-> Missing, utilization |-> Missing, utilization_lookback |-> Missing,
     lookback |-> 30, scope |-> 1, account |-> "123456789012", region |-> "us-east-1",
     exclusion |-> "none"]

BoundaryInput ==
    [subject |-> "edge-at", period |-> 72, check |-> ReservedID, reference |-> 72,
     kind |-> "reserved-capacity", end_days |-> 30, count |-> 1,
     reserved |-> 11000, on_demand |-> 12000, hours |-> Missing,
     utilization |-> Missing, utilization_lookback |-> Missing,
     host_cost |-> Missing, price_source |-> Missing, currency |-> Missing,
     price_unit |-> Missing, effective_date |-> Missing,
     lookback |-> 30, scope |-> 1, account |-> "123456789012", region |-> "us-east-1",
     exclusion |-> "none"]

ActiveReservationInput ==
    [BoundaryInput EXCEPT !.subject = "edge-above-horizon", !.period = 73,
     !.reference = 73, !.end_days = 31]

BoundaryBelowInput ==
    [BoundaryInput EXCEPT !.subject = "edge-below", !.period = 71, !.reference = 71,
     !.on_demand = 11999]

BoundaryAboveInput ==
    [BoundaryInput EXCEPT !.subject = "edge-above", !.period = 73, !.reference = 73,
     !.on_demand = 12001]

OtherPeriodInput == [BoundaryInput EXCEPT !.period = 75, !.reference = 75]

MissingEndInput ==
    [RiInput EXCEPT !.end_days = Missing]

MissingScopeInput ==
    [RiInput EXCEPT !.scope = Missing]

MissingHostScopeInput ==
    [HostInput EXCEPT !.scope = Missing]

MissingHostWindowInput ==
    [HostInput EXCEPT !.utilization_lookback = 13]

MissingSubjectInput ==
    [RiInput EXCEPT !.subject = ""]

InvalidCountInput ==
    [RiInput EXCEPT !.subject = "invalid-count", !.count = -1]

HostInput ==
    [subject |-> "host-1", period |-> 74, check |-> HostID, reference |-> 74,
     kind |-> "dedicated-host", end_days |-> Missing, count |-> 1,
     reserved |-> Missing, on_demand |-> Missing, hours |-> 0,
     utilization |-> 0, utilization_lookback |-> 30,
     host_cost |-> 30000,
     price_source |-> Missing, currency |-> Missing, price_unit |-> Missing,
     effective_date |-> Missing,
     lookback |-> 30, scope |-> 1, account |-> "123456789012", region |-> "us-east-1",
     exclusion |-> "none"]

SecondAccountHostInput ==
    [HostInput EXCEPT !.account = "210987654321"]

ExcludedInput ==
    [RiInput EXCEPT !.subject = "excluded-1", !.exclusion = "protection"]

ShortLookbackInput ==
    [RiInput EXCEPT !.subject = "short-1", !.lookback = 7]

ActiveSameHostInput ==
    [HostInput EXCEPT !.hours = 1]

MismatchedHostWindowInput ==
    [HostInput EXCEPT !.subject = "mismatched-host", !.utilization_lookback = 13]

RiAsHost == [RiInput EXCEPT !.check = HostID]
HostAsRi == [HostInput EXCEPT !.check = ReservedID]

AllInputs == {RiInput, BoundaryInput, ActiveReservationInput, BoundaryBelowInput, BoundaryAboveInput,
              OtherPeriodInput, MissingEndInput, MissingScopeInput, MissingHostScopeInput,
              MissingHostWindowInput, MissingSubjectInput, InvalidCountInput, HostInput,
              ExcludedInput, ShortLookbackInput, ActiveSameHostInput, MismatchedHostWindowInput,
              RiAsHost, HostAsRi, SecondAccountHostInput}

Eligible(input) ==
    CASE input.check = ReservedID ->
             input.kind = "reserved-capacity" /\ input.count > 0
      [] input.check = HostID -> input.kind = "dedicated-host" /\ input.count > 0
      [] OTHER -> FALSE

SignalPresent(input) ==
    IF input.check = ReservedID THEN input.end_days # Missing
    ELSE input.hours # Missing /\ input.utilization # Missing
         /\ input.utilization_lookback # Missing

SignalValid(input) ==
    IF input.check = ReservedID THEN input.end_days >= 0
    ELSE input.hours >= 0 /\ input.utilization \in 0..100
         /\ input.utilization_lookback >= 0

SignalWindowMatches(input) ==
    IF input.check = ReservedID THEN TRUE
    ELSE input.utilization_lookback = input.lookback

SignalGate(input) ==
    IF input.check = ReservedID THEN input.end_days <= Horizon
    ELSE input.hours = 0 /\ input.utilization <= 5 /\ SignalWindowMatches(input)

Classify(input) ==
    IF input.subject = "" THEN "not-assessed"
    ELSE IF input.lookback = Missing \/ input.lookback < 0 THEN "not-assessed"
    ELSE IF input.lookback < RequiredMinDays THEN "not-assessed"
    ELSE IF input.scope = Missing THEN "not-assessed"
    ELSE IF input.exclusion # "none" THEN "excluded"
    ELSE IF input.count < 0 THEN "not-assessed"
    ELSE IF ~Eligible(input) THEN "not-eligible"
    ELSE IF ~SignalPresent(input) THEN "not-assessed"
    ELSE IF ~SignalValid(input) THEN "not-assessed"
    ELSE IF ~SignalWindowMatches(input) THEN "not-assessed"
    ELSE IF ~SignalGate(input) THEN "not-eligible"
    ELSE "not-assessed"

\* Scalar price amounts lack source, currency, unit, and effective-date authority.
PricedSavings(input) == NoSavings

ConsumerReason(input) ==
    IF input.subject = "" THEN "missing-resource-identity"
    ELSE IF input.lookback = Missing THEN "missing-observation"
    ELSE IF input.lookback < 0 THEN "invalid-quantity"
    ELSE IF input.lookback < RequiredMinDays THEN "short-observation-window"
    ELSE IF input.scope = Missing THEN "missing-dependency-scope"
    ELSE IF input.exclusion # "none" THEN "excluded"
    ELSE IF input.count < 0 THEN "invalid-quantity"
    ELSE IF ~Eligible(input) THEN "not-eligible"
    ELSE IF ~SignalPresent(input) THEN "missing-signal"
    ELSE IF ~SignalValid(input) THEN "invalid-quantity"
    ELSE IF ~SignalWindowMatches(input) THEN "mismatched-observation-window"
    ELSE IF ~SignalGate(input) THEN "not-eligible"
    ELSE "unpriced-cost"

Result(input) ==
    [classification |-> Classify(input), savings |-> PricedSavings(input),
     subject |-> input.subject, period |-> input.period, check |-> input.check,
     account |-> input.account, region |-> input.region,
     reference |-> input.reference, input |-> input]

ConsumerOutcome(input) ==
    [kind |-> "unpriced", reason |-> ConsumerReason(input), savings |-> NoSavings,
     subject |-> input.subject, period |-> input.period, check |-> input.check,
     account |-> input.account, region |-> input.region,
     reference |-> input.reference, evidence |-> input]

Observe(input) == [kind |-> "observation", input |-> input]

DuplicateObservationBatch(input) ==
    [kind |-> "duplicate-observation-batch", input |-> input,
     inputs |-> <<input, input>>]

UnboundPriceAttempt(input) ==
    [kind |-> "unbound-priced-publication", input |-> input,
     subject |-> input.subject, period |-> input.period, check |-> input.check,
     reference |-> input.reference, monthly_savings |-> "positive-scalar-without-authority"]

Calls ==
    CASE Scenario = "happy" -> <<DuplicateObservationBatch(RiInput), Observe(HostInput)>>
      [] Scenario = "scope-collision" -> <<Observe(HostInput), Observe(SecondAccountHostInput)>>
      [] Scenario = "failure" -> <<Observe(HostInput), Observe(MissingHostScopeInput),
                                    Observe(MissingHostWindowInput), Observe(ActiveSameHostInput),
                                    UnboundPriceAttempt(HostInput), Observe(HostInput)>>
      [] Scenario = "edge" -> <<Observe(BoundaryInput), Observe(ActiveReservationInput),
                                   Observe(BoundaryBelowInput), Observe(BoundaryAboveInput),
                                   Observe(OtherPeriodInput)>>
CallLimit == Len(Calls)
CallDomain == {Observe(input) : input \in AllInputs} \cup
              {DuplicateObservationBatch(input) : input \in AllInputs} \cup
              {UnboundPriceAttempt(input) : input \in AllInputs}
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
ConsumerOutcomeDomain == {ConsumerOutcome(i) : i \in AllInputs}

PriceRejection(attempt) ==
    [kind |-> "rejected", reason |-> "missing-price-authority",
     subject |-> attempt.subject, period |-> attempt.period, check |-> attempt.check,
     reference |-> attempt.reference, input |-> attempt.input,
     attempted_amount |-> attempt.monthly_savings]

PriceRejectionDomain == {PriceRejection(attempt) : attempt \in
    {UnboundPriceAttempt(input) : input \in AllInputs}}

VARIABLES phase, call, public_result, consumer_result, history, outcomes, price_rejections, publication
vars == <<phase, call, public_result, consumer_result, history, outcomes, price_rejections, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ outcomes = <<>>
    /\ price_rejections = <<>>
    /\ publication = <<>>

Advance ==
    IF call < CallLimit
    THEN /\ phase' = "ready"
         /\ call' = call + 1
    ELSE /\ phase' = "done"
         /\ call' = call

SameFinding(left, right) ==
    left.subject = right.subject /\ left.period = right.period /\ left.check = right.check
    /\ left.account = right.account /\ left.region = right.region

ExactRetry(left, right) == left = right

Accept(result) ==
    /\ outcomes' = Append(outcomes, ConsumerOutcome(result.input))
    /\ price_rejections' = price_rejections
    /\ publication' = publication
    /\ consumer_result' = ConsumerOutcome(result.input)
    /\ UNCHANGED public_result
    /\ Advance

AcceptBatch(batch) ==
    /\ batch.kind = "duplicate-observation-batch"
    /\ batch.inputs = <<batch.input, batch.input>>
    /\ ExactRetry(batch.inputs[1], batch.inputs[2])
    /\ outcomes' = Append(outcomes, ConsumerOutcome(batch.inputs[1]))
    /\ price_rejections' = price_rejections
    /\ publication' = publication
    /\ consumer_result' = ConsumerOutcome(batch.input)
    /\ UNCHANGED public_result
    /\ Advance

RejectUnboundPrice(attempt) ==
    /\ price_rejections' = Append(price_rejections, PriceRejection(attempt))
    /\ outcomes' = outcomes
    /\ publication' = publication
    /\ consumer_result' = PriceRejection(attempt.input)
    /\ public_result' = NoResult
    /\ Advance

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET request == Calls[call]
       IN /\ history' = Append(history, request)
          /\ phase' = "consuming"
          /\ call' = call
          /\ IF request.kind \in {"observation", "duplicate-observation-batch"}
             THEN /\ public_result' = Result(request.input)
             ELSE /\ public_result' = NoResult
          /\ consumer_result' = NoResult
          /\ UNCHANGED <<outcomes, price_rejections, publication>>

Consume ==
    /\ phase = "consuming"
    /\ IF Calls[call].kind = "observation"
       THEN Accept(public_result)
       ELSE IF Calls[call].kind = "duplicate-observation-batch"
            THEN AcceptBatch(Calls[call])
            ELSE RejectUnboundPrice(Calls[call])

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Consume \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "consuming", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(CallDomain)
    /\ Len(Calls) = CallLimit
    /\ \A request \in CallDomain :
         request.kind = "duplicate-observation-batch" =>
             request.inputs = <<request.input, request.input>>
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain \cup ConsumerOutcomeDomain \cup PriceRejectionDomain
    /\ history \in Seq(CallDomain)
    /\ outcomes \in Seq(ConsumerOutcomeDomain)
    /\ price_rejections \in Seq(PriceRejectionDomain)
    /\ publication \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ Len(outcomes) <= 2 * Len(history)
    /\ Len(price_rejections) <= Len(history)
    /\ Len(publication) <= Len(outcomes)

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.kind \in ResourceKinds
         /\ input.region = "us-east-1"
         /\ input.exclusion \in Exclusions
         /\ input.reference \in 70..76
         /\ input.subject \in {"", "ri-1", "edge-at", "edge-above-horizon", "edge-below", "edge-above",
                              "host-1", "excluded-1", "short-1", "active-host", "invalid-count",
                              "mismatched-host"}
         /\ input.period \in 70..76
         /\ input.price_source = Missing
         /\ input.currency = Missing
         /\ input.price_unit = Missing
         /\ input.effective_date = Missing
         /\ input.reserved \in {Missing, -2, 11000, 50000}
         /\ input.on_demand \in {Missing, -2, 11999, 12000, 12001, 60000}
         /\ input.host_cost \in {Missing, -2, 30000}
         /\ input.end_days \in {Missing, -2, 10, 30, 31}
         /\ input.count \in -1..10
         /\ input.hours \in {Missing, -2, 0, 1}
         /\ input.utilization \in {Missing, -2, 0, 5, 6, 100}
         /\ input.utilization_lookback \in {Missing, -2, 13, 30}
         /\ input.lookback \in {Missing, -2, 7, 30}
         /\ input.scope \in {Missing, 1}
         /\ input.account \in {"123456789012", "210987654321"}
         /\ input.region = "us-east-1"

Bound(result) ==
    /\ result.subject = result.input.subject
    /\ result.period = result.input.period
    /\ result.check = result.input.check
    /\ result.reference = result.input.reference
    /\ result.account = result.input.account
    /\ result.region = result.input.region
    /\ result.savings = PricedSavings(result.input)

ScopeIdentity(input) ==
    [subject |-> input.subject, period |-> input.period, check |-> input.check,
     account |-> input.account, region |-> input.region]

ConsumerBound(result) ==
    /\ result.kind = "unpriced"
    /\ result.subject = result.evidence.subject
    /\ result.period = result.evidence.period
    /\ result.check = result.evidence.check
    /\ result.reference = result.evidence.reference
    /\ result.account = result.evidence.account
    /\ result.region = result.evidence.region
    /\ result.reason = ConsumerReason(result.evidence)
    /\ result.savings = NoSavings

EligibilityIsolatesCheck ==
    /\ Classify(RiInput) = "not-assessed"
    /\ Classify(HostInput) = "not-assessed"
    /\ Classify(RiAsHost) = "not-eligible"
    /\ Classify(HostAsRi) = "not-eligible"
    /\ \A input \in AllInputs : Classify(input) = "not-assessed" => PricedSavings(input) = NoSavings

MatchingSignalsRemainUnpriced ==
    /\ Classify(BoundaryInput) = "not-assessed"
    /\ ConsumerReason(BoundaryInput) = "unpriced-cost"
    /\ PricedSavings(BoundaryInput) = NoSavings
    /\ Classify(ActiveReservationInput) = "not-eligible"
    /\ PricedSavings(ActiveReservationInput) = NoSavings
    /\ Classify(BoundaryBelowInput) = "not-assessed"
    /\ Classify(BoundaryInput) = "not-assessed"
    /\ Classify(BoundaryAboveInput) = "not-assessed"
    /\ PricedSavings(BoundaryBelowInput) = NoSavings
    /\ PricedSavings(BoundaryInput) = NoSavings
    /\ PricedSavings(BoundaryAboveInput) = NoSavings
    /\ PricedSavings(RiInput) = NoSavings
    /\ PricedSavings(HostInput) = NoSavings

NotAssessedHasNoSavings ==
    /\ NoSavings # 0
    /\ Classify(MissingEndInput) = "not-assessed"
    /\ Classify(MissingScopeInput) = "not-assessed"
    /\ Classify(MissingSubjectInput) = "not-assessed"
    /\ Classify(InvalidCountInput) = "not-assessed"
    /\ Classify(MismatchedHostWindowInput) = "not-assessed"
    /\ PricedSavings(MissingEndInput) = NoSavings
    /\ PricedSavings(MissingScopeInput) = NoSavings
    /\ PricedSavings(MissingSubjectInput) = NoSavings
    /\ PricedSavings(InvalidCountInput) = NoSavings
    /\ PricedSavings(MismatchedHostWindowInput) = NoSavings
    /\ \A input \in AllInputs :
         Classify(input) = "not-assessed" => PricedSavings(input) = NoSavings

ExclusionBlocksSavings ==
    /\ Classify(ExcludedInput) = "excluded"
    /\ PricedSavings(ExcludedInput) = NoSavings
    /\ \A input \in AllInputs :
         Classify(input) = "excluded" => PricedSavings(input) = NoSavings

NoClassifiedInputCreatesSavings ==
    /\ \A input \in AllInputs : PricedSavings(input) = NoSavings
    /\ \A input \in AllInputs : Classify(input) = "not-assessed" => PricedSavings(input) = NoSavings

NoLegacyScalarPriceAuthority ==
    /\ RiInput.reserved > 0
    /\ RiInput.on_demand > RiInput.reserved
    /\ HostInput.host_cost > 0
    /\ RiInput.price_source = Missing
    /\ RiInput.currency = Missing
    /\ RiInput.price_unit = Missing
    /\ RiInput.effective_date = Missing
    /\ HostInput.price_source = Missing
    /\ HostInput.currency = Missing
    /\ HostInput.price_unit = Missing
    /\ HostInput.effective_date = Missing
    /\ Classify(RiInput) = "not-assessed"
    /\ Classify(HostInput) = "not-assessed"
    /\ ConsumerReason(RiInput) = "unpriced-cost"
    /\ ConsumerReason(HostInput) = "unpriced-cost"
    /\ PricedSavings(RiInput) = NoSavings
    /\ PricedSavings(HostInput) = NoSavings
    /\ \A input \in AllInputs :
         input.price_source = Missing /\ input.currency = Missing
         /\ input.price_unit = Missing /\ input.effective_date = Missing

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "consuming" => Len(history) = call)
    /\ (phase = "done" => Len(history) = CallLimit)
    /\ \A i \in 1..Len(history) : history[i] = Calls[i]
    /\ (Len(history) = 0 => public_result = NoResult)

ConsumerBoundaryMatchesPublic ==
    /\ (phase = "consuming" => consumer_result = NoResult)
    /\ (phase = "consuming" /\ Calls[call].kind \in {"observation", "duplicate-observation-batch"} =>
         public_result = Result(Calls[call].input))
    /\ (phase = "consuming" /\ Calls[call].kind = "unbound-priced-publication" =>
         public_result = NoResult)
    /\ (phase = "ready" /\ call = 1 => public_result = NoResult /\ consumer_result = NoResult)
    /\ (phase = "ready" /\ call > 1 /\ Calls[call - 1].kind \in {"observation", "duplicate-observation-batch"} =>
         /\ public_result = Result(Calls[call - 1].input)
         /\ consumer_result = ConsumerOutcome(Calls[call - 1].input))
    /\ (phase = "ready" /\ call > 1 /\ Calls[call - 1].kind = "unbound-priced-publication" =>
         /\ public_result = NoResult
         /\ consumer_result = PriceRejection(Calls[call - 1].input))
    /\ (phase = "done" /\ Calls[call].kind \in {"observation", "duplicate-observation-batch"} =>
         /\ public_result = Result(Calls[call].input)
         /\ consumer_result = ConsumerOutcome(Calls[call].input))
    /\ (phase = "done" /\ Calls[call].kind = "unbound-priced-publication" =>
         /\ public_result = NoResult
         /\ consumer_result = PriceRejection(Calls[call].input))

PublicationDeduplicates ==
    /\ \A i \in 1..Len(publication) :
         \A j \in 1..Len(publication) : SameFinding(publication[i], publication[j]) => i = j

CompletedHistory ==
    IF phase = "consuming" THEN SubSeq(history, 1, Len(history) - 1) ELSE history

ObservationEvents(events) == SelectSeq(events, LAMBDA event:
    event.kind \in {"observation", "duplicate-observation-batch"})
PriceAttempts(events) == SelectSeq(events, LAMBDA event: event.kind = "unbound-priced-publication")

AcceptedBatchOutcomes(event) ==
    IF event.kind = "observation"
    THEN <<ConsumerOutcome(event.input)>>
    ELSE IF event.kind = "duplicate-observation-batch"
              /\ event.inputs = <<event.input, event.input>>
              /\ ExactRetry(event.inputs[1], event.inputs[2])
         THEN <<ConsumerOutcome(event.input)>>
         ELSE <<>>

FlattenBatches(events) ==
    IF Len(events) = 0
    THEN <<>>
    ELSE IF Head(events).kind \in {"observation", "duplicate-observation-batch"}
         THEN AcceptedBatchOutcomes(Head(events)) \o FlattenBatches(Tail(events))
         ELSE FlattenBatches(Tail(events))

PriceRejectionMatchesAttempt ==
    price_rejections = [i \in 1..Len(PriceAttempts(CompletedHistory)) |->
        PriceRejection(PriceAttempts(CompletedHistory)[i])]

ResourceScopeBinding ==
    /\ \A input \in AllInputs :
         Result(input).account = input.account /\ Result(input).region = input.region
    /\ \A input \in AllInputs :
         ConsumerOutcome(input).account = input.account
         /\ ConsumerOutcome(input).region = input.region
    /\ SameFinding(ScopeIdentity(HostInput), ScopeIdentity(SecondAccountHostInput)) = FALSE

NoUnverifiedPublication ==
    /\ outcomes = FlattenBatches(CompletedHistory)
    /\ \A event \in SeqToSet(ObservationEvents(CompletedHistory)) :
         event.kind = "duplicate-observation-batch" =>
             /\ Len(event.inputs) = 2
             /\ event.inputs[1] = event.inputs[2]
    /\ \A i \in 1..Len(outcomes) : ConsumerBound(outcomes[i])
    /\ \A i \in 1..Len(price_rejections) :
         /\ price_rejections[i].kind = "rejected"
         /\ price_rejections[i].reason = "missing-price-authority"
         /\ price_rejections[i].subject = price_rejections[i].input.subject
         /\ price_rejections[i].period = price_rejections[i].input.period
         /\ price_rejections[i].check = price_rejections[i].input.check
         /\ price_rejections[i].reference = price_rejections[i].input.reference
         /\ price_rejections[i].attempted_amount = "positive-scalar-without-authority"
    /\ publication = <<>>
    /\ (phase = "ready" /\ call = 1 => outcomes = <<>> /\ price_rejections = <<>> /\ publication = <<>>)

ReservationHorizonWitness ==
    /\ Classify(BoundaryInput) = "not-assessed"
    /\ ConsumerReason(BoundaryInput) = "unpriced-cost"
    /\ Classify(ActiveReservationInput) = "not-eligible"
    /\ PricedSavings(BoundaryInput) = NoSavings
    /\ PricedSavings(ActiveReservationInput) = NoSavings

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = DuplicateObservationBatch(RiInput)
    /\ history[1].inputs = <<RiInput, RiInput>>
    /\ Len(history[1].inputs) = 2
    /\ Len(SelectSeq(history[1].inputs, LAMBDA input: input = RiInput)) = 2
    /\ Len(SeqToSet(history[1].inputs)) = 1
    /\ AcceptedBatchOutcomes(history[1]) = <<ConsumerOutcome(RiInput)>>
    /\ history[2] = Observe(HostInput)
    /\ Len(outcomes) = 2
    /\ outcomes[1] = ConsumerOutcome(RiInput)
    /\ outcomes[1].reason = "unpriced-cost"
    /\ outcomes[2] = ConsumerOutcome(HostInput)
    /\ outcomes[2].reason = "unpriced-cost"
    /\ price_rejections = <<>>
    /\ publication = <<>>
    /\ public_result = Result(HostInput)
    /\ consumer_result = ConsumerOutcome(HostInput)

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 6
    /\ history[1] = Observe(HostInput)
    /\ history[2] = Observe(MissingHostScopeInput)
    /\ history[3] = Observe(MissingHostWindowInput)
    /\ history[4] = Observe(ActiveSameHostInput)
    /\ history[5] = UnboundPriceAttempt(HostInput)
    /\ history[6] = Observe(HostInput)
    /\ Len(outcomes) = 5
    /\ outcomes[1] = ConsumerOutcome(HostInput)
    /\ outcomes[1].reason = "unpriced-cost"
    /\ outcomes[2] = ConsumerOutcome(MissingHostScopeInput)
    /\ outcomes[2].reason = "missing-dependency-scope"
    /\ outcomes[2].savings = NoSavings
    /\ outcomes[3] = ConsumerOutcome(MissingHostWindowInput)
    /\ outcomes[3].reason = "mismatched-observation-window"
    /\ outcomes[3].savings = NoSavings
    /\ outcomes[4] = ConsumerOutcome(ActiveSameHostInput)
    /\ outcomes[4].reason = "not-eligible"
    /\ outcomes[4].savings = NoSavings
    /\ outcomes[1].subject = outcomes[4].subject
    /\ outcomes[1].check = outcomes[4].check
    /\ outcomes[1].period = outcomes[4].period
    /\ outcomes[1].reference = outcomes[4].reference
    /\ outcomes[5] = ConsumerOutcome(HostInput)
    /\ outcomes[5].reason = "unpriced-cost"
    /\ price_rejections = <<PriceRejection(UnboundPriceAttempt(HostInput))>>
    /\ price_rejections[1].reason = "missing-price-authority"
    /\ price_rejections[1].attempted_amount = "positive-scalar-without-authority"
    /\ publication = <<>>
    /\ public_result = Result(HostInput)
    /\ consumer_result = ConsumerOutcome(HostInput)

EdgeWitness ==
    /\ outcomes = <<ConsumerOutcome(BoundaryInput),
                     ConsumerOutcome(ActiveReservationInput),
                     ConsumerOutcome(BoundaryBelowInput),
                     ConsumerOutcome(BoundaryAboveInput),
                     ConsumerOutcome(OtherPeriodInput)>>
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = Observe(BoundaryInput)
    /\ history[2] = Observe(ActiveReservationInput)
    /\ history[3] = Observe(BoundaryBelowInput)
    /\ history[4] = Observe(BoundaryAboveInput)
    /\ history[5] = Observe(OtherPeriodInput)
    /\ outcomes[1] = ConsumerOutcome(BoundaryInput)
    /\ outcomes[1].reason = "unpriced-cost"
    /\ outcomes[2] = ConsumerOutcome(ActiveReservationInput)
    /\ outcomes[2].reason = "not-eligible"
    /\ outcomes[2].savings = NoSavings
    /\ outcomes[3] = ConsumerOutcome(BoundaryBelowInput)
    /\ outcomes[4] = ConsumerOutcome(BoundaryAboveInput)
    /\ outcomes[5] = ConsumerOutcome(OtherPeriodInput)
    /\ Len(outcomes) = 5
    /\ price_rejections = <<>>
    /\ publication = <<>>
    /\ public_result = Result(OtherPeriodInput)
    /\ consumer_result = ConsumerOutcome(OtherPeriodInput)

ScopeCollisionWitness ==
    /\ Scenario = "scope-collision"
    /\ phase = "done"
    /\ call = CallLimit
    /\ history = <<Observe(HostInput), Observe(SecondAccountHostInput)>>
    /\ Len(outcomes) = 2
    /\ outcomes = <<ConsumerOutcome(HostInput), ConsumerOutcome(SecondAccountHostInput)>>
    /\ outcomes[1].subject = outcomes[2].subject
    /\ outcomes[1].period = outcomes[2].period
    /\ outcomes[1].check = outcomes[2].check
    /\ outcomes[1].reference = outcomes[2].reference
    /\ outcomes[1].account # outcomes[2].account
    /\ outcomes[1].region = outcomes[2].region
    /\ outcomes[1].evidence = HostInput
    /\ outcomes[2].evidence = SecondAccountHostInput

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedScopeCollision == ~ScopeCollisionWitness
====
