---- MODULE AssessmentWec204 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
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
NoResult == [classification |-> "empty", savings |-> NoSavings,
             subject |-> "", period |-> 0, check |-> ""]
Horizon == 30
RequiredMinDays == 14

RiInput ==
    [subject |-> "ri-1", period |-> 70, check |-> ReservedID,
     kind |-> "reserved-capacity", end_days |-> 10, count |-> 2,
     reserved |-> 50000, on_demand |-> 60000, hours |-> Missing,
     utilization |-> Missing, utilization_lookback |-> Missing,
     host_cost |-> Missing, lookback |-> 30, scope |-> 1, exclusion |-> "none"]

BoundaryInput ==
    [subject |-> "edge-at", period |-> 72, check |-> ReservedID,
     kind |-> "reserved-capacity", end_days |-> 10, count |-> 1,
     reserved |-> 11000, on_demand |-> 12000, hours |-> Missing,
     utilization |-> Missing, utilization_lookback |-> Missing,
     host_cost |-> Missing, lookback |-> 30, scope |-> 1, exclusion |-> "none"]

BoundaryBelowInput ==
    [BoundaryInput EXCEPT !.subject = "edge-below", !.period = 71,
     !.on_demand = 11999]

BoundaryAboveInput ==
    [BoundaryInput EXCEPT !.subject = "edge-above", !.period = 73,
     !.on_demand = 12001]

OtherPeriodInput == [BoundaryInput EXCEPT !.period = 75]

MissingEndInput ==
    [RiInput EXCEPT !.end_days = Missing]

MissingScopeInput ==
    [RiInput EXCEPT !.scope = Missing]

MissingSubjectInput ==
    [RiInput EXCEPT !.subject = ""]

InvalidCountInput ==
    [RiInput EXCEPT !.subject = "invalid-count", !.count = -1]

HostInput ==
    [subject |-> "host-1", period |-> 74, check |-> HostID,
     kind |-> "dedicated-host", end_days |-> Missing, count |-> 1,
     reserved |-> Missing, on_demand |-> Missing, hours |-> 0,
     utilization |-> 0, utilization_lookback |-> 30,
     host_cost |-> 30000, lookback |-> 30, scope |-> 1, exclusion |-> "none"]

ExcludedInput ==
    [RiInput EXCEPT !.subject = "excluded-1", !.exclusion = "protection"]

ShortLookbackInput ==
    [RiInput EXCEPT !.subject = "short-1", !.lookback = 7]

ActiveHostInput ==
    [HostInput EXCEPT !.subject = "active-host", !.hours = 1]

MismatchedHostWindowInput ==
    [HostInput EXCEPT !.subject = "mismatched-host", !.utilization_lookback = 13]

RiAsHost == [RiInput EXCEPT !.check = HostID]
HostAsRi == [HostInput EXCEPT !.check = ReservedID]

AllInputs == {RiInput, BoundaryInput, BoundaryBelowInput, BoundaryAboveInput, OtherPeriodInput,
              MissingEndInput, MissingScopeInput, MissingSubjectInput, InvalidCountInput,
              HostInput, ExcludedInput, ShortLookbackInput, ActiveHostInput,
              MismatchedHostWindowInput, RiAsHost, HostAsRi}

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

PricedSavings(input) == NoSavings

Result(input) ==
    [classification |-> Classify(input), savings |-> PricedSavings(input),
     subject |-> input.subject, period |-> input.period, check |-> input.check,
     input |-> input]

Calls ==
    CASE Scenario = "happy" -> <<RiInput, RiInput, HostInput>>
      [] Scenario = "failure" -> <<RiInput, MissingEndInput>>
      [] Scenario = "edge" -> <<BoundaryBelowInput, BoundaryInput, OtherPeriodInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, outcomes, publication
vars == <<phase, call, public_result, consumer_result, history, outcomes, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ outcomes = <<>>
    /\ publication = <<>>

Advance ==
    IF call < CallLimit
    THEN /\ phase' = "ready"
         /\ call' = call + 1
    ELSE /\ phase' = "done"
         /\ call' = call

SameFinding(left, right) ==
    left.subject = right.subject /\ left.period = right.period /\ left.check = right.check

Accept(result) ==
    /\ outcomes' = Append(outcomes, result)
    /\ publication' = publication
    /\ public_result' = result
    /\ consumer_result' = result
    /\ Advance

Duplicate(result) ==
    /\ UNCHANGED <<outcomes, publication>>
    /\ public_result' = result
    /\ consumer_result' = result
    /\ Advance

Reject ==
    /\ phase' = "rejected"
    /\ call' = call
    /\ public_result' = NoResult
    /\ consumer_result' = NoResult
    /\ outcomes' = <<>>
    /\ publication' = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
           matches == {i \in 1..Len(outcomes) : SameFinding(outcomes[i], result)}
       IN /\ history' = Append(history, result)
          /\ IF matches = {}
             THEN Accept(result)
             ELSE LET prior == outcomes[CHOOSE i \in matches : TRUE]
                  IN IF prior = result THEN Duplicate(result) ELSE Reject

Terminal ==
    /\ phase \in {"done", "rejected"}
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done", "rejected"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ outcomes \in Seq(ResultDomain)
    /\ publication \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ Len(outcomes) <= Len(history)
    /\ Len(publication) <= Len(outcomes)

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.kind \in ResourceKinds
         /\ input.exclusion \in Exclusions
         /\ input.subject \in {"", "ri-1", "edge-at", "edge-below", "edge-above",
                              "host-1", "excluded-1", "short-1", "active-host", "invalid-count",
                              "mismatched-host"}
         /\ input.period \in 70..75
         /\ input.end_days \in {Missing, -2, 10, 31}
         /\ input.count \in -1..10
         /\ input.reserved \in {Missing, -2, 11000, 50000}
         /\ input.on_demand \in {Missing, -2, 11999, 12000, 12001, 60000}
         /\ input.hours \in {Missing, -2, 0, 1}
         /\ input.utilization \in {Missing, -2, 0, 5, 6, 100}
         /\ input.utilization_lookback \in {Missing, -2, 13, 30}
         /\ input.host_cost \in {Missing, -2, 30000}
         /\ input.lookback \in {Missing, -2, 7, 30}
         /\ input.scope \in {Missing, 1}

Bound(result) ==
    /\ result.subject = result.input.subject
    /\ result.period = result.input.period
    /\ result.check = result.input.check
    /\ result.savings = PricedSavings(result.input)

EligibilityIsolatesCheck ==
    /\ Classify(RiInput) = "not-assessed"
    /\ Classify(HostInput) = "not-assessed"
    /\ Classify(RiAsHost) = "not-eligible"
    /\ Classify(HostAsRi) = "not-eligible"
    /\ \A input \in AllInputs : Classify(input) = "not-assessed" => PricedSavings(input) = NoSavings

MatchingSignalsRemainUnpriced ==
    /\ Classify(BoundaryBelowInput) = "not-assessed"
    /\ Classify(BoundaryInput) = "not-assessed"
    /\ Classify(BoundaryAboveInput) = "not-assessed"
    /\ PricedSavings(BoundaryBelowInput) = NoSavings
    /\ PricedSavings(BoundaryInput) = NoSavings
    /\ PricedSavings(BoundaryAboveInput) = NoSavings
    /\ Classify(BoundaryInput) = Classify([BoundaryInput EXCEPT !.reserved = Missing, !.on_demand = Missing])
    /\ Classify(BoundaryInput) = Classify([BoundaryInput EXCEPT !.reserved = -2, !.on_demand = 12001])
    /\ Classify(RiInput) = Classify([RiInput EXCEPT !.reserved = Missing, !.on_demand = Missing])
    /\ Classify(RiInput) = Classify([RiInput EXCEPT !.reserved = -2, !.on_demand = 60000])
    /\ Classify(HostInput) = Classify([HostInput EXCEPT !.host_cost = Missing])
    /\ Classify(HostInput) = Classify([HostInput EXCEPT !.host_cost = -2])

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

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase \in {"done", "rejected"} => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)

ConsumerBoundaryMatchesPublic == consumer_result = public_result

PublicationDeduplicates ==
    /\ \A i \in 1..Len(outcomes) :
         \A j \in 1..Len(outcomes) : SameFinding(outcomes[i], outcomes[j]) => i = j
    /\ \A i \in 1..Len(publication) :
         \A j \in 1..Len(publication) : SameFinding(publication[i], publication[j]) => i = j

NoUnverifiedPublication ==
    /\ \A i \in 1..Len(outcomes) : Bound(outcomes[i])
    /\ \A i \in 1..Len(outcomes) : outcomes[i].savings = NoSavings
    /\ publication = <<>>
    /\ (phase = "rejected" =>
         /\ outcomes = <<>>
         /\ publication = <<>>
         /\ public_result = NoResult
         /\ consumer_result = NoResult)
    /\ (phase = "ready" /\ call = 1 => outcomes = <<>> /\ publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = history[2]
    /\ history[1] = Result(RiInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = NoSavings
    /\ history[3] = Result(HostInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = NoSavings
    /\ Len(outcomes) = 2
    /\ outcomes[1] = Result(RiInput)
    /\ outcomes[2] = Result(HostInput)
    /\ publication = <<>>
    /\ public_result = Result(HostInput)
    /\ consumer_result = Result(HostInput)

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "rejected"
    /\ call = 2
    /\ Len(history) = 2
    /\ history[1] = Result(RiInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = NoSavings
    /\ history[2] = Result(MissingEndInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = NoSavings
    /\ outcomes = <<>>
    /\ publication = <<>>
    /\ public_result = NoResult
    /\ consumer_result = NoResult

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(BoundaryBelowInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = NoSavings
    /\ history[2] = Result(BoundaryInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = NoSavings
    /\ history[3] = Result(OtherPeriodInput)
    /\ history[3].classification = "not-assessed"
    /\ Len(outcomes) = 3
    /\ publication = <<>>
    /\ public_result = Result(OtherPeriodInput)
    /\ consumer_result = Result(OtherPeriodInput)

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
