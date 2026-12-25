---- MODULE AssessmentWec204 ----
EXTENDS Integers, Sequences, FiniteSets


CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "scope-collision"}
ASSUME Scenario \in Scenarios

VARIABLES phase, call, public_result, consumer_result, history, outcomes, price_rejections,
          finding_rejections, conflicts, publication
vars == <<phase, call, public_result, consumer_result, history, outcomes, price_rejections,
          finding_rejections, conflicts, publication>>

RECURSIVE DeduplicateBatch(_, _), FlattenBatches(_), AppendSequence(_, _)

AssessmentID == "aws-inventory-v2-aiwec204"
ConsumerID == "aws-inventory-v2-aitsavings"
ReservedID == "wec204.expiring_reserved_capacity"
HostID == "wec204.idle_dedicated_host"
Checks == {ReservedID, HostID}
ResourceKinds == {"reserved-capacity", "dedicated-host", "instance"}
Exclusions == {"none", "protection", "retention"}
Missing == -1
NoSavings == -2
NoResult == [classification |-> "empty", savings |-> NoSavings,
             subject |-> "", period |-> 0, check |-> ""]
Horizon == 30
RequiredMinDays == 30
MissingBool == [present |-> FALSE, value |-> FALSE]
KnownBool(value) == [present |-> TRUE, value |-> value]


RiInput ==
    [subject |-> "ri-1", period |-> 70, check |-> ReservedID, reference |-> 70,
     kind |-> "reserved-capacity", end_days |-> 10, count |-> 1,
     reserved |-> 50000, on_demand |-> 60000, host_cost |-> Missing,
     price_source |-> Missing, currency |-> Missing, price_unit |-> Missing,
     effective_date |-> Missing, authoritative_savings |-> Missing,
     hours |-> Missing, utilization |-> Missing, utilization_lookback |-> Missing,
     lookback |-> 30, scope |-> 1, account |-> "123456789012", region |-> "us-east-1",
     exclusion |-> "none", forecast |-> 0, renewal |-> FALSE, renewal_present |-> TRUE,
     term |-> 365, coverage |-> TRUE, coverage_present |-> TRUE,
     host_allocated |-> MissingBool, host_allocated_present |-> FALSE,
     running_instances |-> Missing, assignment_history |-> Missing,
     compliance_exception |-> FALSE, compliance_exception_present |-> FALSE,
     dr_exception |-> FALSE, dr_exception_present |-> FALSE]

BoundaryInput ==
    [subject |-> "edge-at", period |-> 72, check |-> ReservedID, reference |-> 72,
     kind |-> "reserved-capacity", end_days |-> 30, count |-> 1,
     reserved |-> 11000, on_demand |-> 12000, hours |-> Missing,
     utilization |-> Missing, utilization_lookback |-> Missing,
     host_cost |-> Missing, price_source |-> Missing, currency |-> Missing,
     price_unit |-> Missing, effective_date |-> Missing, authoritative_savings |-> Missing,
     lookback |-> 30, scope |-> 1, account |-> "123456789012", region |-> "us-east-1",
     exclusion |-> "none", forecast |-> 0, renewal |-> FALSE, renewal_present |-> TRUE,
     term |-> 365, coverage |-> TRUE, coverage_present |-> TRUE,
     host_allocated |-> MissingBool, host_allocated_present |-> FALSE,
     running_instances |-> Missing, assignment_history |-> Missing,
     compliance_exception |-> FALSE, compliance_exception_present |-> FALSE,
     dr_exception |-> FALSE, dr_exception_present |-> FALSE]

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

HostInput ==
    [subject |-> "host-1", period |-> 74, check |-> HostID, reference |-> 74,
     kind |-> "dedicated-host", end_days |-> Missing, count |-> 1,
     reserved |-> Missing, on_demand |-> Missing, hours |-> 0,
     utilization |-> 0, utilization_lookback |-> 30,
     host_cost |-> 30000,
     host_allocated |-> KnownBool(TRUE), host_allocated_present |-> TRUE,
     running_instances |-> 0, assignment_history |-> 30,
     compliance_exception |-> FALSE, compliance_exception_present |-> TRUE,
     dr_exception |-> FALSE, dr_exception_present |-> TRUE,
     price_source |-> Missing, currency |-> Missing, price_unit |-> Missing,
     effective_date |-> Missing, authoritative_savings |-> Missing,
     lookback |-> 30, scope |-> 1, account |-> "123456789012", region |-> "us-east-1",
     exclusion |-> "none", forecast |-> 0, renewal |-> FALSE, renewal_present |-> TRUE,
     term |-> 365, coverage |-> TRUE, coverage_present |-> TRUE]

MissingEndInput ==
    [RiInput EXCEPT !.end_days = Missing]

MissingForecastInput == [RiInput EXCEPT !.forecast = Missing]
MissingRenewalInput == [RiInput EXCEPT !.renewal_present = FALSE]
MissingComplianceInput == [HostInput EXCEPT !.compliance_exception_present = FALSE]
MissingDrInput == [HostInput EXCEPT !.dr_exception_present = FALSE]
ActiveForecastInput == [BoundaryInput EXCEPT !.forecast = 1]
ActiveRenewalInput == [BoundaryInput EXCEPT !.renewal = TRUE]
ActiveComplianceInput == [HostInput EXCEPT !.compliance_exception = TRUE]
ActiveDrInput == [HostInput EXCEPT !.dr_exception = TRUE]

MissingScopeInput ==
    [RiInput EXCEPT !.scope = Missing]

MissingHostScopeInput ==
    [HostInput EXCEPT !.scope = Missing]

MissingHostWindowInput ==
    [HostInput EXCEPT !.assignment_history = 13]

MissingSubjectInput ==
    [RiInput EXCEPT !.subject = ""]

InvalidCountInput ==
    [RiInput EXCEPT !.subject = "invalid-count", !.count = -1]

SecondAccountHostInput ==
    [HostInput EXCEPT !.account = "210987654321"]

HostAdverseInput ==
    [HostInput EXCEPT !.host_allocated = KnownBool(FALSE), !.reference = 75]

HostConflictingInput ==
    [HostInput EXCEPT !.host_allocated = KnownBool(FALSE)]


ExcludedInput ==
    [RiInput EXCEPT !.subject = "excluded-1", !.exclusion = "protection"]

ShortLookbackInput ==
    [RiInput EXCEPT !.subject = "short-1", !.lookback = 7]

ActiveSameHostInput ==
    [HostInput EXCEPT !.running_instances = 1]

MismatchedHostWindowInput ==
    [HostInput EXCEPT !.subject = "mismatched-host", !.assignment_history = 13]

UnboundHostInput ==
    [HostInput EXCEPT !.subject = "host-no-finding", !.reference = 77]

RiAsHost == [RiInput EXCEPT !.check = HostID]
HostAsRi == [HostInput EXCEPT !.check = ReservedID]

AllInputs == {RiInput, BoundaryInput, ActiveReservationInput, BoundaryBelowInput, BoundaryAboveInput,
              OtherPeriodInput, MissingEndInput, MissingScopeInput, MissingHostScopeInput,
              MissingHostWindowInput, MissingSubjectInput, InvalidCountInput, HostInput,
              ExcludedInput, ShortLookbackInput, ActiveSameHostInput, MismatchedHostWindowInput,
              RiAsHost, HostAsRi, SecondAccountHostInput, HostAdverseInput,
              UnboundHostInput, MissingForecastInput, MissingRenewalInput,
              MissingComplianceInput, MissingDrInput, ActiveForecastInput,
              ActiveRenewalInput, ActiveComplianceInput, ActiveDrInput}

Eligible(input) ==
    CASE input.check = ReservedID ->
             input.kind = "reserved-capacity" /\ input.count > 0
      [] input.check = HostID -> input.kind = "dedicated-host" /\ input.count > 0
      [] OTHER -> FALSE

SignalPresent(input) ==
    IF input.check = ReservedID THEN input.end_days # Missing
         /\ input.forecast # Missing /\ input.renewal_present
         /\ input.term # Missing /\ input.coverage_present
    ELSE input.host_allocated_present /\ input.host_allocated.present
         /\ input.running_instances # Missing
         /\ input.assignment_history # Missing
         /\ input.compliance_exception_present /\ input.dr_exception_present

SignalValid(input) ==
    IF input.check = ReservedID THEN input.end_days >= 0
    ELSE input.running_instances >= 0 /\ input.assignment_history >= 0

SignalWindowMatches(input) ==
    IF input.check = ReservedID THEN TRUE
    ELSE input.assignment_history >= RequiredMinDays

SignalGate(input) ==
    IF input.check = ReservedID THEN input.end_days <= Horizon /\ input.count = 1
         /\ input.forecast = 0 /\ input.renewal = FALSE
         /\ input.term > 0 /\ input.coverage = TRUE
    ELSE input.host_allocated.value /\ input.running_instances = 0 /\ SignalWindowMatches(input)
         /\ input.compliance_exception = FALSE /\ input.dr_exception = FALSE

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

PriceAuthority(input) ==
    input.price_source # Missing /\ input.currency # Missing
    /\ input.price_unit # Missing /\ input.effective_date # Missing
    /\ input.authoritative_savings # Missing /\ input.authoritative_savings > 0

PricedSavings(input) ==
    IF Classify(input) = "not-assessed" /\ ConsumerReason(input) = "unpriced-cost"
       /\ PriceAuthority(input)
    THEN input.authoritative_savings
    ELSE NoSavings

Result(input) ==
    [classification |-> Classify(input), savings |-> PricedSavings(input),
     subject |-> input.subject, period |-> input.period, check |-> input.check,
     account |-> input.account, region |-> input.region,
     reference |-> input.reference, input |-> input]

ConsumerOutcome(input) ==
    [kind |-> "unpriced", reason |-> ConsumerReason(input), savings |-> NoSavings,
     subject |-> input.subject, period |-> input.period, check |-> input.check,
     resource_kind |-> input.kind, account |-> input.account, region |-> input.region,
     reference |-> input.reference, evidence |-> input]

Observe(input) == [kind |-> "observation", input |-> input]

DuplicateObservationBatch(input) ==
    [kind |-> "duplicate-observation-batch", input |-> input,
     inputs |-> <<input, input>>]

PublicationBatch(inputs) ==
    [kind |-> "publication-batch", inputs |-> inputs]

PublicationBatchDomain == {PublicationBatch(inputs) : inputs \in {
    <<HostInput, HostInput, SecondAccountHostInput>>,
    <<HostInput, HostAdverseInput>>,
    <<HostAdverseInput, HostInput>>,
    <<HostInput, HostConflictingInput>>,
    <<HostInput>>}}

DuplicateBatchDomain == {DuplicateObservationBatch(input) : input \in AllInputs}

FindingKey(input) ==
    <<input.subject, input.period, input.check, input.kind, input.reference,
      input.account, input.region>>

FreshDeployedFindingKeys ==
    {FindingKey(input) : input \in {
        RiInput, BoundaryInput, ActiveReservationInput, BoundaryBelowInput,
        BoundaryAboveInput, OtherPeriodInput, MissingEndInput, MissingScopeInput,
        InvalidCountInput, ExcludedInput, ShortLookbackInput, HostInput,
        MissingHostScopeInput, MissingHostWindowInput, ActiveSameHostInput,
        MismatchedHostWindowInput, SecondAccountHostInput, HostAdverseInput,
        HostConflictingInput}}

CurrentFindingMatches(input) == FindingKey(input) \in FreshDeployedFindingKeys

AcceptedOutcome(input) ==
    IF CurrentFindingMatches(input) THEN ConsumerOutcome(input) ELSE NoResult

PublicationOutcome(input) ==
    IF CurrentFindingMatches(input) /\ Classify(input) # "not-eligible"
    THEN ConsumerOutcome(input)
    ELSE NoResult

CurrentPublicationBatchMatches(batch) ==
    IF batch.kind = "publication-batch"
    THEN \A index \in 1..Len(batch.inputs) : CurrentFindingMatches(batch.inputs[index])
    ELSE CurrentFindingMatches(batch.input)

FindingRejection(input) ==
    [kind |-> "unbound-finding", reason |-> "unbound-finding", input |-> input,
     subject |-> input.subject, period |-> input.period, check |-> input.check,
     reference |-> input.reference]

FirstUnboundInput(inputs) ==
    CHOOSE index \in 1..Len(inputs) : ~CurrentFindingMatches(inputs[index])

BatchAccepted(batch) ==
    [kind |-> "accepted-publication-batch", inputs |-> batch.inputs,
     publications |-> DeduplicateBatch(batch.inputs, <<>>)]

BatchRejected(batch) ==
    [kind |-> "conflicting-publication", reason |-> "conflicting-publication",
     inputs |-> batch.inputs]

ConflictDomain == {BatchRejected(batch) : batch \in PublicationBatchDomain}

UnboundPriceAttempt(input) ==
    [kind |-> "unbound-priced-publication", input |-> input,
     subject |-> input.subject, period |-> input.period, check |-> input.check,
     reference |-> input.reference, monthly_savings |-> "positive-scalar-without-authority"]

Calls ==
    CASE Scenario = "happy" -> <<DuplicateObservationBatch(RiInput), Observe(HostInput)>>
      [] Scenario = "scope-collision" ->
          <<PublicationBatch(<<HostInput, HostInput, SecondAccountHostInput>>),
            PublicationBatch(<<HostInput, HostAdverseInput>>),
            PublicationBatch(<<HostAdverseInput, HostInput>>),
            PublicationBatch(<<HostInput, HostConflictingInput>>),
            PublicationBatch(<<HostInput>>)>>
      [] Scenario = "failure" -> <<Observe(HostInput), Observe(MissingHostScopeInput),
                                    Observe(MissingHostWindowInput), Observe(ActiveSameHostInput),
                                    UnboundPriceAttempt(HostInput), Observe(HostInput),
                                    Observe(UnboundHostInput)>>
      [] Scenario = "edge" -> <<Observe(BoundaryInput), Observe(ActiveReservationInput),
                                   Observe(BoundaryBelowInput), Observe(BoundaryAboveInput),
                                   Observe(OtherPeriodInput)>>
CallLimit == Len(Calls)

CallDomain == {Observe(input) : input \in AllInputs} \cup
              {DuplicateObservationBatch(input) : input \in AllInputs} \cup
              PublicationBatchDomain \cup
              {UnboundPriceAttempt(input) : input \in AllInputs}
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
ConsumerOutcomeDomain == {ConsumerOutcome(i) : i \in AllInputs}
FindingRejectionDomain == {FindingRejection(input) : input \in AllInputs}

PriceRejection(attempt) ==
    [kind |-> "rejected", reason |-> "missing-price-authority",
     subject |-> attempt.subject, period |-> attempt.period, check |-> attempt.check,
     reference |-> attempt.reference, input |-> attempt.input,
     attempted_amount |-> attempt.monthly_savings]

PriceRejectionDomain == {PriceRejection(attempt) : attempt \in
    {UnboundPriceAttempt(input) : input \in AllInputs}}

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ outcomes = <<>>
    /\ price_rejections = <<>>
    /\ finding_rejections = <<>>
    /\ conflicts = <<>>
    /\ publication = <<>>

Advance ==
    IF call < CallLimit
    THEN /\ phase' = "ready"
         /\ call' = call + 1
    ELSE /\ phase' = "done"
         /\ call' = call

SameFinding(left, right) ==
    left.subject = right.subject /\ left.period = right.period /\ left.check = right.check
    /\ left.resource_kind = right.resource_kind
    /\ left.account = right.account /\ left.region = right.region

InSequence(value, sequence) ==
    \/ \E index \in 1..Len(sequence) : sequence[index] = value

ExactRetry(left, right) == left = right

DeduplicateBatch(inputs, accepted) ==
    IF Len(inputs) = 0 THEN accepted
    ELSE LET current == PublicationOutcome(Head(inputs))
         IN IF (current = NoResult) \/ InSequence(current, accepted)
            THEN DeduplicateBatch(Tail(inputs), accepted)
            ELSE DeduplicateBatch(Tail(inputs), Append(accepted, current))

BatchConflicts(candidates) ==
    \E i, j \in 1..Len(candidates) :
        /\ i < j
        /\ SameFinding(ConsumerOutcome(candidates[i]), ConsumerOutcome(candidates[j]))
        /\ ConsumerOutcome(candidates[i]).reference = ConsumerOutcome(candidates[j]).reference
        /\ ConsumerOutcome(candidates[i]) # ConsumerOutcome(candidates[j])

Accept(result) ==
    /\ CurrentFindingMatches(result.input)
    /\ outcomes' = Append(outcomes, ConsumerOutcome(result.input))
    /\ price_rejections' = price_rejections
    /\ finding_rejections' = finding_rejections
    /\ conflicts' = conflicts
    /\ publication' = <<>>
    /\ consumer_result' = ConsumerOutcome(result.input)
    /\ UNCHANGED <<public_result, history>>
    /\ Advance

AcceptBatch(batch) ==
    /\ batch.kind = "duplicate-observation-batch"
    /\ CurrentFindingMatches(batch.input)
    /\ batch.inputs = <<batch.input, batch.input>>
    /\ ExactRetry(batch.inputs[1], batch.inputs[2])
    /\ outcomes' = outcomes \o DeduplicateBatch(batch.inputs, <<>>)
    /\ price_rejections' = price_rejections
    /\ finding_rejections' = finding_rejections
    /\ conflicts' = conflicts
    /\ publication' = DeduplicateBatch(batch.inputs, <<>>)
    /\ consumer_result' = BatchAccepted(batch)
    /\ UNCHANGED <<public_result, history>>
    /\ Advance

AcceptPublicationBatch(batch) ==
    /\ batch.kind = "publication-batch"
    /\ Len(batch.inputs) > 0
    /\ \A finding_index \in 1..Len(batch.inputs) : CurrentFindingMatches(batch.inputs[finding_index])
    /\ ~BatchConflicts(batch.inputs)
    /\ LET accepted == DeduplicateBatch(batch.inputs, <<>>)
       IN     /\ outcomes' = outcomes \o accepted
          /\ publication' = accepted
    /\ price_rejections' = price_rejections
    /\ finding_rejections' = finding_rejections
    /\ conflicts' = conflicts
    /\ consumer_result' = BatchAccepted(batch)
    /\ UNCHANGED <<public_result, history>>
    /\ Advance

RejectConflictingBatch(batch) ==
    /\ batch.kind = "publication-batch"
    /\ BatchConflicts(batch.inputs)
    /\ outcomes' = outcomes
    /\ price_rejections' = price_rejections
    /\ finding_rejections' = finding_rejections
    /\ conflicts' = Append(conflicts, BatchRejected(batch))
    /\ publication' = <<>>
    /\ consumer_result' = BatchRejected(batch)
    /\ UNCHANGED <<public_result, history>>
    /\ Advance

RejectUnboundPrice(attempt) ==
    /\ price_rejections' = Append(price_rejections, PriceRejection(attempt))
    /\ finding_rejections' = finding_rejections
    /\ outcomes' = outcomes
    /\ conflicts' = conflicts
    /\ publication' = publication
    /\ consumer_result' = PriceRejection(attempt)
    /\ public_result' = NoResult
    /\ history' = history
    /\ Advance

RejectUnboundFinding(input) ==
    /\ ~CurrentFindingMatches(input)
    /\ finding_rejections' = Append(finding_rejections, FindingRejection(input))
    /\ outcomes' = outcomes
    /\ price_rejections' = price_rejections
    /\ conflicts' = conflicts
    /\ history' = history
    /\ publication' = publication
    /\ consumer_result' = FindingRejection(input)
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
          /\ publication' = <<>>
          /\ UNCHANGED <<outcomes, price_rejections, finding_rejections, conflicts>>

Consume ==
    /\ phase = "consuming"
    /\ IF Calls[call].kind = "observation"
             THEN IF CurrentFindingMatches(Calls[call].input)
                  THEN Accept(public_result)
                  ELSE RejectUnboundFinding(Calls[call].input)
        ELSE IF Calls[call].kind = "duplicate-observation-batch"
             THEN IF CurrentFindingMatches(Calls[call].input)
                  THEN AcceptBatch(Calls[call])
                  ELSE RejectUnboundFinding(Calls[call].input)
        ELSE IF Calls[call].kind = "publication-batch"
             THEN IF BatchConflicts(Calls[call].inputs)
                  THEN RejectConflictingBatch(Calls[call])
                  ELSE IF \E finding_index \in 1..Len(Calls[call].inputs) :
                               ~CurrentFindingMatches(Calls[call].inputs[finding_index])
                       THEN RejectUnboundFinding(FirstUnboundInput(Calls[call].inputs))
                       ELSE AcceptPublicationBatch(Calls[call])
        ELSE IF Calls[call].kind = "unbound-priced-publication"
             THEN RejectUnboundPrice(Calls[call])
             ELSE RejectUnboundFinding(Calls[call].input)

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
         \cup FindingRejectionDomain
         \cup {BatchAccepted(batch) : batch \in PublicationBatchDomain \cup DuplicateBatchDomain}
         \cup {BatchRejected(batch) : batch \in PublicationBatchDomain}
    /\ history \in Seq(CallDomain)
    /\ outcomes \in Seq(ConsumerOutcomeDomain)
    /\ price_rejections \in Seq(PriceRejectionDomain)
    /\ finding_rejections \in Seq(FindingRejectionDomain)
    /\ conflicts \in Seq(ConflictDomain)
    /\ publication \in Seq(ConsumerOutcomeDomain)
    /\ Len(history) <= CallLimit
    /\ Len(outcomes) <= 3 * Len(history)
    /\ Len(price_rejections) <= Len(history)
    /\ Len(finding_rejections) <= Len(history)
    /\ Len(conflicts) <= Len(history)
    /\ Len(publication) <= Len(outcomes)

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.kind \in ResourceKinds
         /\ input.region = "us-east-1"
         /\ input.exclusion \in Exclusions
         /\ input.reference \in 70..77
         /\ input.subject \in {"", "ri-1", "edge-at", "edge-above-horizon", "edge-below", "edge-above",
                              "host-1", "host-no-finding", "excluded-1", "short-1", "active-host",
                              "invalid-count", "mismatched-host"}
         /\ input.period \in 70..76
         /\ input.price_source = Missing
         /\ input.currency = Missing
         /\ input.price_unit = Missing
         /\ input.effective_date = Missing
         /\ input.authoritative_savings = Missing
         /\ input.reserved \in {Missing, -2, 11000, 50000}
         /\ input.on_demand \in {Missing, -2, 11999, 12000, 12001, 60000}
         /\ input.host_cost \in {Missing, -2, 30000}
         /\ input.end_days \in {Missing, -2, 10, 30, 31}
         /\ input.count \in -1..10
         /\ input.hours \in {Missing, -2, 0, 1}
         /\ input.utilization \in {Missing, -2, 0, 5, 6, 100}
         /\ input.utilization_lookback \in {Missing, -2, 13, 30}
         /\ input.host_allocated \in {MissingBool, KnownBool(FALSE), KnownBool(TRUE)}
         /\ input.host_allocated_present \in BOOLEAN
         /\ input.running_instances \in {Missing, -2, 0, 1}
         /\ input.assignment_history \in {Missing, -2, 13, 30}
         /\ input.lookback \in {Missing, -2, 7, 30}
         /\ input.scope \in {Missing, 1}
         /\ input.account \in {"123456789012", "210987654321"}
         /\ input.region = "us-east-1"
         /\ input.forecast \in {Missing, -2, 0, 1}
         /\ input.renewal \in {FALSE, TRUE}
         /\ input.renewal_present \in BOOLEAN
         /\ input.term \in {Missing, -2, 365}
         /\ input.coverage \in {FALSE, TRUE}
         /\ input.coverage_present \in BOOLEAN
         /\ input.compliance_exception \in {FALSE, TRUE}
         /\ input.compliance_exception_present \in BOOLEAN
         /\ input.dr_exception \in {FALSE, TRUE}
         /\ input.dr_exception_present \in BOOLEAN
         /\ input.forecast \in {Missing, -2, 0, 1}
         /\ input.renewal \in {FALSE, TRUE}
         /\ input.renewal_present \in BOOLEAN
         /\ input.term \in {Missing, -2, 365}
         /\ input.coverage \in {FALSE, TRUE}
         /\ input.coverage_present \in BOOLEAN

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
     resource_kind |-> input.kind, account |-> input.account, region |-> input.region]

ConsumerBound(result) ==
    /\ result.kind = "unpriced"
    /\ result.subject = result.evidence.subject
    /\ result.period = result.evidence.period
    /\ result.check = result.evidence.check
    /\ result.reference = result.evidence.reference
    /\ result.resource_kind = result.evidence.kind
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
    /\ \E input \in AllInputs :
         Classify(input) = "not-assessed" /\ ConsumerReason(input) = "unpriced-cost"
         /\ input.reserved > 0 /\ input.on_demand > input.reserved
         /\ ~PriceAuthority(input) /\ PricedSavings(input) = NoSavings
    /\ \A input \in AllInputs :
         ~PriceAuthority(input) => PricedSavings(input) = NoSavings
    /\ \A input \in AllInputs :
         ConsumerReason(input) = "unpriced-cost" /\ CurrentFindingMatches(input)
         => \A index \in 1..Len(DeduplicateBatch(<<input, input>>, <<>>)) :
              DeduplicateBatch(<<input, input>>, <<>>)[index].savings = NoSavings

MatchingUnpricedPublicationBindsPerID ==
    /\ \A input \in AllInputs :
         CurrentFindingMatches(input) /\ ConsumerReason(input) = "unpriced-cost" =>
             LET outcome == AcceptedOutcome(input)
             IN /\ outcome # NoResult
                /\ outcome.kind = "unpriced"
                /\ outcome.reason = "unpriced-cost"
                /\ outcome.subject = input.subject
                /\ outcome.period = input.period
                /\ outcome.check = input.check
                /\ outcome.resource_kind = input.kind
                /\ outcome.account = input.account
                /\ outcome.region = input.region
                /\ outcome.reference = input.reference
                /\ outcome.evidence = input
                /\ outcome.savings = NoSavings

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
         /\ input.authoritative_savings = Missing
         /\ PricedSavings(input) = NoSavings
         /\ ConsumerOutcome(input).savings = NoSavings

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "consuming" => Len(history) = call)
    /\ (phase = "done" => Len(history) = CallLimit)
    /\ \A i \in 1..Len(history) : history[i] = Calls[i]
    /\ (Len(history) = 0 => public_result = NoResult)



RequestOutcome(request) ==
    IF request.kind = "observation"
    THEN IF ~CurrentFindingMatches(request.input)
         THEN FindingRejection(request.input)
         ELSE AcceptedOutcome(request.input)
    ELSE IF request.kind = "duplicate-observation-batch"
         THEN IF ~CurrentFindingMatches(request.input)
              THEN FindingRejection(request.input)
              ELSE BatchAccepted(request)
         ELSE IF request.kind = "publication-batch"
              THEN IF BatchConflicts(request.inputs)
                   THEN BatchRejected(request)
                   ELSE IF \E finding_index \in 1..Len(request.inputs) :
                                ~CurrentFindingMatches(request.inputs[finding_index])
                        THEN FindingRejection(FirstUnboundInput(request.inputs))
                        ELSE BatchAccepted(request)
              ELSE PriceRejection(request)

ConsumerBoundaryMatchesPublic ==
    /\ (phase = "consuming" => consumer_result = NoResult)
    /\ (phase = "ready" /\ call > 1 /\ Calls[call - 1].kind = "observation"
            /\ CurrentFindingMatches(Calls[call - 1].input) =>
         consumer_result = ConsumerOutcome(Calls[call - 1].input))
    /\ (phase = "done" /\ Calls[call].kind = "observation"
            /\ CurrentFindingMatches(Calls[call].input) =>
         consumer_result = ConsumerOutcome(Calls[call].input))
    /\ (phase = "ready" /\ call > 1 /\ Calls[call - 1].kind = "publication-batch"
            /\ CurrentPublicationBatchMatches(Calls[call - 1])
            /\ ~BatchConflicts(Calls[call - 1].inputs) =>
         consumer_result = BatchAccepted(Calls[call - 1]))
    /\ (phase = "done" /\ Calls[call].kind = "publication-batch"
            /\ CurrentPublicationBatchMatches(Calls[call])
            /\ ~BatchConflicts(Calls[call].inputs) =>
         consumer_result = BatchAccepted(Calls[call]))
    /\ (phase = "consuming" /\ Calls[call].kind = "observation" =>
         public_result = Result(Calls[call].input))
    /\ (phase = "consuming" /\ Calls[call].kind = "duplicate-observation-batch" =>
         public_result = Result(Calls[call].input))
    /\ (phase = "consuming" /\ Calls[call].kind \in {"publication-batch", "unbound-priced-publication"} =>
         public_result = NoResult)
    /\ (phase = "ready" /\ call = 1 => consumer_result = NoResult /\ public_result = NoResult)
    /\ (phase = "ready" /\ call > 1 =>
         consumer_result = RequestOutcome(Calls[call - 1]) /\
         public_result = IF Calls[call - 1].kind \in {"observation", "duplicate-observation-batch"}
                         /\ CurrentFindingMatches(Calls[call - 1].input)
                         THEN Result(Calls[call - 1].input) ELSE NoResult)
    /\ (phase = "done" =>
         consumer_result = RequestOutcome(Calls[call]) /\
         public_result = IF Calls[call].kind \in {"observation", "duplicate-observation-batch"}
                         /\ CurrentFindingMatches(Calls[call].input)
                         THEN Result(Calls[call].input) ELSE NoResult)

ExpectedPublication(batch) ==
    IF batch.kind \in {"publication-batch", "duplicate-observation-batch"}
       /\ CurrentPublicationBatchMatches(batch)
       /\ (batch.kind = "duplicate-observation-batch" \/ ~BatchConflicts(batch.inputs))
    THEN DeduplicateBatch(batch.inputs, <<>>)
    ELSE <<>>

PublicationDeduplicates ==
    /\ \A i \in 1..Len(publication) :
         \A j \in 1..Len(publication) : SameFinding(publication[i], publication[j]) => i = j
    /\ (phase = "consuming" => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
    /\ (phase = "ready" /\ call > 1 =>
         publication = IF Calls[call - 1].kind \in {"publication-batch", "duplicate-observation-batch"}
                       THEN ExpectedPublication(Calls[call - 1])
                       ELSE <<>>)
    /\ (phase = "done" =>
         publication = IF Calls[call].kind \in {"publication-batch", "duplicate-observation-batch"}
                       THEN ExpectedPublication(Calls[call])
                       ELSE <<>>)

CompletedHistory ==
    IF phase = "consuming" THEN SubSeq(history, 1, Len(history) - 1) ELSE history

ObservationEvents(events) == SelectSeq(events, LAMBDA event:
    event.kind \in {"observation", "duplicate-observation-batch", "publication-batch"})
DuplicateObservationEvents(events) == SelectSeq(events, LAMBDA event:
    event.kind = "duplicate-observation-batch")
PriceAttempts(events) == SelectSeq(events, LAMBDA event: event.kind = "unbound-priced-publication")
ConflictEvents(events) == SelectSeq(events, LAMBDA event:
    event.kind = "publication-batch" /\ BatchConflicts(event.inputs))

ConflictOutcomes(events) == [i \in 1..Len(ConflictEvents(events)) |->
    BatchRejected(ConflictEvents(events)[i])]

AcceptedBatchOutcomes(event) ==
    IF event.kind = "observation"
    THEN IF CurrentFindingMatches(event.input) THEN <<ConsumerOutcome(event.input)>> ELSE <<>>
         ELSE IF event.kind = "duplicate-observation-batch"
              /\ event.inputs = <<event.input, event.input>>
              /\ ExactRetry(event.inputs[1], event.inputs[2])
              /\ CurrentFindingMatches(event.input)
         THEN DeduplicateBatch(event.inputs, <<>>)
         ELSE IF event.kind = "publication-batch" /\ ~BatchConflicts(event.inputs)
                   /\ \A index \in 1..Len(event.inputs) : CurrentFindingMatches(event.inputs[index])
              THEN DeduplicateBatch(event.inputs, <<>>)
              ELSE <<>>


AppendSequence(prefix, suffix) ==
    IF Len(prefix) = 0 THEN suffix
    ELSE <<Head(prefix)>> \o AppendSequence(Tail(prefix), suffix)

FlattenBatches(events) ==
    IF Len(events) = 0 THEN <<>>
    ELSE IF Head(events).kind = "observation"
              /\ CurrentFindingMatches(Head(events).input)
         THEN <<ConsumerOutcome(Head(events).input)>>
              \o FlattenBatches(Tail(events))
         ELSE IF Head(events).kind = "duplicate-observation-batch"
                    /\ CurrentFindingMatches(Head(events).input)
              THEN LET current == AcceptedBatchOutcomes(Head(events))
                   IN AppendSequence(current, FlattenBatches(Tail(events)))
              ELSE IF Head(events).kind = "publication-batch"
                    /\ ~BatchConflicts(Head(events).inputs)
                    /\ \A index \in 1..Len(Head(events).inputs) :
                         CurrentFindingMatches(Head(events).inputs[index])
                   THEN LET current == AcceptedBatchOutcomes(Head(events))
                        IN AppendSequence(current, FlattenBatches(Tail(events)))
                   ELSE FlattenBatches(Tail(events))

PriceRejectionMatchesAttempt ==
    price_rejections = [i \in 1..Len(PriceAttempts(CompletedHistory)) |->
        PriceRejection(PriceAttempts(CompletedHistory)[i])]


FindingRejectionInput(event) ==
    IF event.kind \in {"observation", "duplicate-observation-batch"}
    THEN event.input
    ELSE FirstUnboundInput(event.inputs)

FindingRejectionEvents(events) == SelectSeq(events, LAMBDA event:
    IF event.kind = "observation"
    THEN ~CurrentFindingMatches(event.input)
    ELSE IF event.kind = "duplicate-observation-batch"
    THEN ~CurrentFindingMatches(event.input)
    ELSE IF event.kind = "publication-batch"
    THEN ~BatchConflicts(event.inputs)
         /\ \E index \in 1..Len(event.inputs) : ~CurrentFindingMatches(event.inputs[index])
    ELSE FALSE)

FindingRejectionMatchesAttempt ==
    finding_rejections = [i \in 1..Len(FindingRejectionEvents(CompletedHistory)) |->
        FindingRejection(FindingRejectionInput(FindingRejectionEvents(CompletedHistory)[i]))]

ResourceScopeBinding ==
    /\ \A input \in AllInputs :
         Result(input).account = input.account /\ Result(input).region = input.region
    /\ \A input \in AllInputs :
         ConsumerOutcome(input).account = input.account
         /\ ConsumerOutcome(input).region = input.region
    /\ SameFinding(ScopeIdentity(HostInput), ScopeIdentity(SecondAccountHostInput)) = FALSE

ExplicitUnpricedOutcomes ==
    /\ \A input \in AllInputs :
         ConsumerReason(input) = "unpriced-cost" =>
             /\ ConsumerOutcome(input).kind = "unpriced"
             /\ ConsumerOutcome(input).reason = "unpriced-cost"
             /\ ConsumerOutcome(input).savings = NoSavings
             /\ ConsumerOutcome(input).subject = input.subject
             /\ ConsumerOutcome(input).period = input.period
             /\ ConsumerOutcome(input).check = input.check
             /\ ConsumerOutcome(input).resource_kind = input.kind
             /\ ConsumerOutcome(input).account = input.account
             /\ ConsumerOutcome(input).region = input.region
             /\ ConsumerOutcome(input).reference = input.reference
             /\ ConsumerOutcome(input).evidence = input
    /\ \A outcome_index \in 1..Len(outcomes) :
         outcomes[outcome_index].reason = "unpriced-cost" => outcomes[outcome_index].savings = NoSavings
    /\ \A publication_index \in 1..Len(publication) :
         publication[publication_index].reason = "unpriced-cost" => publication[publication_index].savings = NoSavings
    /\ (phase = "ready" /\ call > 1 /\ Calls[call - 1].kind = "observation"
            /\ CurrentFindingMatches(Calls[call - 1].input)
            /\ ConsumerReason(Calls[call - 1].input) = "unpriced-cost" =>
         consumer_result = ConsumerOutcome(Calls[call - 1].input)
         /\ public_result = Result(Calls[call - 1].input))
    /\ (phase = "done" /\ Calls[call].kind = "observation"
            /\ CurrentFindingMatches(Calls[call].input)
            /\ ConsumerReason(Calls[call].input) = "unpriced-cost" =>
         consumer_result = ConsumerOutcome(Calls[call].input)
         /\ public_result = Result(Calls[call].input))

NoUnverifiedPublication ==
    /\ outcomes = FlattenBatches(CompletedHistory)
    /\ finding_rejections = [i \in 1..Len(FindingRejectionEvents(CompletedHistory)) |->
         FindingRejection(FindingRejectionInput(FindingRejectionEvents(CompletedHistory)[i]))]
    /\ FindingRejectionMatchesAttempt
    /\ \A index \in 1..Len(DuplicateObservationEvents(CompletedHistory)) :
         LET event == DuplicateObservationEvents(CompletedHistory)[index]
         IN /\ Len(event.inputs) = 2
            /\ event.inputs[1] = event.inputs[2]
    /\ conflicts = ConflictOutcomes(CompletedHistory)
    /\ \A i \in 1..Len(outcomes) : ConsumerBound(outcomes[i])
    /\ \A i \in 1..Len(price_rejections) :
         /\ price_rejections[i].kind = "rejected"
         /\ price_rejections[i].reason = "missing-price-authority"
         /\ price_rejections[i].subject = price_rejections[i].input.subject
         /\ price_rejections[i].period = price_rejections[i].input.period
         /\ price_rejections[i].check = price_rejections[i].input.check
         /\ price_rejections[i].reference = price_rejections[i].input.reference
         /\ price_rejections[i].attempted_amount = "positive-scalar-without-authority"
    /\ \A i \in 1..Len(publication) : ConsumerBound(publication[i])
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
    /\ history[1].inputs[1] = history[1].inputs[2]
    /\ AcceptedBatchOutcomes(history[1]) = <<ConsumerOutcome(RiInput)>>
    /\ history[2] = Observe(HostInput)
    /\ Len(outcomes) = 2
    /\ outcomes[1] = ConsumerOutcome(RiInput)
    /\ outcomes[1].subject = RiInput.subject
    /\ outcomes[1].check = ReservedID
    /\ outcomes[1].reference = RiInput.reference
    /\ outcomes[1].evidence = RiInput
    /\ outcomes[1].reason = "unpriced-cost"
    /\ outcomes[1].savings = NoSavings
    /\ outcomes[2] = ConsumerOutcome(HostInput)
    /\ outcomes[2].subject = HostInput.subject
    /\ outcomes[2].check = HostID
    /\ outcomes[2].reference = HostInput.reference
    /\ outcomes[2].evidence = HostInput
    /\ outcomes[2].account = HostInput.account
    /\ outcomes[2].region = HostInput.region
    /\ outcomes[2].reason = "unpriced-cost"
    /\ outcomes[2].savings = NoSavings
    /\ price_rejections = <<>>
    /\ publication = <<>>
    /\ public_result = Result(HostInput)
    /\ consumer_result = ConsumerOutcome(HostInput)

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ consumer_result = FindingRejection(UnboundHostInput)
    /\ Len(history) = 7
    /\ history[1] = Observe(HostInput)
    /\ history[2] = Observe(MissingHostScopeInput)
    /\ history[3] = Observe(MissingHostWindowInput)
    /\ history[4] = Observe(ActiveSameHostInput)
    /\ history[5] = UnboundPriceAttempt(HostInput)
    /\ history[6] = Observe(HostInput)
    /\ history[7] = Observe(UnboundHostInput)
    /\ Len(outcomes) = 5
    /\ outcomes[1] = ConsumerOutcome(HostInput)
    /\ outcomes[1].reason = "unpriced-cost"
    /\ outcomes[1].savings = NoSavings
    /\ outcomes[2] = ConsumerOutcome(MissingHostScopeInput)
    /\ outcomes[2].reason = "missing-dependency-scope"
    /\ outcomes[2].savings = NoSavings
    /\ outcomes[3] = ConsumerOutcome(MissingHostWindowInput)
    /\ outcomes[3].reason = "mismatched-observation-window"
    /\ outcomes[3].savings = NoSavings
    /\ outcomes[4] = ConsumerOutcome(ActiveSameHostInput)
    /\ outcomes[4].reason = "not-eligible"
    /\ outcomes[4].savings = NoSavings
    /\ outcomes[5] = ConsumerOutcome(HostInput)
    /\ outcomes[5].reason = "unpriced-cost"
    /\ outcomes[5].savings = NoSavings
    /\ price_rejections = <<PriceRejection(UnboundPriceAttempt(HostInput))>>
    /\ price_rejections[1].reason = "missing-price-authority"
    /\ price_rejections[1].attempted_amount = "positive-scalar-without-authority"
    /\ publication = <<>>
    /\ public_result = NoResult
    /\ consumer_result = FindingRejection(UnboundHostInput)
    /\ finding_rejections = <<FindingRejection(UnboundHostInput)>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = Observe(BoundaryInput)
    /\ history[2] = Observe(ActiveReservationInput)
    /\ history[3] = Observe(BoundaryBelowInput)
    /\ history[4] = Observe(BoundaryAboveInput)
    /\ history[5] = Observe(OtherPeriodInput)
    /\ Len(outcomes) = 5
    /\ outcomes[1] = ConsumerOutcome(BoundaryInput)
    /\ outcomes[1].subject = BoundaryInput.subject
    /\ outcomes[1].check = ReservedID
    /\ outcomes[1].reference = BoundaryInput.reference
    /\ outcomes[1].evidence = BoundaryInput
    /\ outcomes[1].reason = "unpriced-cost"
    /\ outcomes[1].savings = NoSavings
    /\ outcomes[2] = ConsumerOutcome(ActiveReservationInput)
    /\ outcomes[2].subject = ActiveReservationInput.subject
    /\ outcomes[2].check = ReservedID
    /\ outcomes[2].reference = ActiveReservationInput.reference
    /\ outcomes[2].evidence = ActiveReservationInput
    /\ outcomes[2].reason = "not-eligible"
    /\ outcomes[2].savings = NoSavings
    /\ outcomes[3] = ConsumerOutcome(BoundaryBelowInput)
    /\ outcomes[3].subject = BoundaryBelowInput.subject
    /\ outcomes[3].check = ReservedID
    /\ outcomes[3].reference = BoundaryBelowInput.reference
    /\ outcomes[3].evidence = BoundaryBelowInput
    /\ outcomes[3].reason = "unpriced-cost"
    /\ outcomes[3].savings = NoSavings
    /\ outcomes[4] = ConsumerOutcome(BoundaryAboveInput)
    /\ outcomes[4].subject = BoundaryAboveInput.subject
    /\ outcomes[4].check = ReservedID
    /\ outcomes[4].reference = BoundaryAboveInput.reference
    /\ outcomes[4].evidence = BoundaryAboveInput
    /\ outcomes[4].reason = "unpriced-cost"
    /\ outcomes[4].savings = NoSavings
    /\ outcomes[5] = ConsumerOutcome(OtherPeriodInput)
    /\ outcomes[5].subject = OtherPeriodInput.subject
    /\ outcomes[5].check = ReservedID
    /\ outcomes[5].reference = OtherPeriodInput.reference
    /\ outcomes[5].evidence = OtherPeriodInput
    /\ price_rejections = <<>>
    /\ publication = <<>>
    /\ public_result = Result(OtherPeriodInput)
    /\ consumer_result = ConsumerOutcome(OtherPeriodInput)

ScopeCollisionWitness ==
    /\ Scenario = "scope-collision"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = PublicationBatch(<<HostInput, HostInput, SecondAccountHostInput>>)
    /\ history[2] = PublicationBatch(<<HostInput, HostAdverseInput>>)
    /\ history[3] = PublicationBatch(<<HostAdverseInput, HostInput>>)
    /\ history[4] = PublicationBatch(<<HostInput, HostConflictingInput>>)
    /\ history[5] = PublicationBatch(<<HostInput>>)
    /\ RequestOutcome(history[1]) = BatchAccepted(history[1])
    /\ RequestOutcome(history[2]) = BatchAccepted(history[2])
    /\ RequestOutcome(history[3]) = BatchAccepted(history[3])
    /\ RequestOutcome(history[5]) = BatchAccepted(history[5])
    /\ RequestOutcome(history[4]) = BatchRejected(history[4])
    /\ AcceptedBatchOutcomes(history[1]) =
         <<ConsumerOutcome(HostInput), ConsumerOutcome(SecondAccountHostInput)>>
    /\ AcceptedBatchOutcomes(history[2]) = <<ConsumerOutcome(HostInput)>>
    /\ AcceptedBatchOutcomes(history[3]) = <<ConsumerOutcome(HostInput)>>
    /\ AcceptedBatchOutcomes(history[5]) = <<ConsumerOutcome(HostInput)>>
    /\ Len(outcomes) = 5
    /\ outcomes[1] = ConsumerOutcome(HostInput)
    /\ outcomes[2] = ConsumerOutcome(SecondAccountHostInput)
    /\ outcomes[3] = ConsumerOutcome(HostInput)
    /\ outcomes[4] = ConsumerOutcome(HostInput)
    /\ outcomes[5] = ConsumerOutcome(HostInput)
    /\ Len(conflicts) = 1
    /\ conflicts[1].reason = "conflicting-publication"
    /\ conflicts[1] = BatchRejected(history[4])
    /\ outcomes[1].subject = HostInput.subject
    /\ outcomes[1].check = HostID
    /\ outcomes[1].reference = HostInput.reference
    /\ outcomes[1].evidence = HostInput
    /\ outcomes[1].account = HostInput.account
    /\ outcomes[1].region = HostInput.region
    /\ outcomes[2].subject = SecondAccountHostInput.subject
    /\ outcomes[2].check = HostID
    /\ outcomes[2].reference = SecondAccountHostInput.reference
    /\ outcomes[2].evidence = SecondAccountHostInput
    /\ outcomes[2].account = SecondAccountHostInput.account
    /\ outcomes[2].region = SecondAccountHostInput.region
    /\ outcomes[1].account # outcomes[2].account
    /\ publication = <<ConsumerOutcome(HostInput)>>
    /\ consumer_result = BatchAccepted(history[5])

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedScopeCollision == ~ScopeCollisionWitness
====
