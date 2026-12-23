---- MODULE AssessmentWrds07 ----
EXTENDS Integers, FiniteSets, Sequences

CONSTANT Scenario
Scenarios == {"happy", "adverse", "boundary", "binding-fault"}
FindingKeys == {"wrds07.unmatched_reserved_db", "wrds07.stopped_retained_capacity", "historical-reserved", "stale-finding"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwrds07"
ConsumerID == "aws-inventory-v2-aitsavings"
IDs == {"wrds07.unmatched_reserved_db", "wrds07.stopped_retained_capacity"}
RequiredFindingID(status) ==
    IF status = "available" THEN "wrds07.unmatched_reserved_db"
    ELSE IF status = "stopped" THEN "wrds07.stopped_retained_capacity"
    ELSE "invalid-lifecycle"
Missing == -999
NoConsumer == <<>>
FlagFalse == 0
FlagTrue == 1
UnmatchedThreshold == 720
StoppedThreshold == 720
StoppedAgeThreshold == StoppedThreshold + 1
Input(id, kind, status, age, scope, observed, lookback, continuous, reserved, active, gib, protection, retention) ==
    [id |-> id, kind |-> kind, status |-> status, age |-> age, scope |-> scope,
     observed |-> observed, lookback |-> lookback, continuous |-> continuous,
     reserved |-> reserved, active |-> active, gib |-> gib,
     protection |-> protection, retention |-> retention,
     finding_id |-> id, finding_key |-> id, current_findings |-> <<id>>,
     historical_findings |-> <<>>, subject_digest |-> "resource-key",
     evidence_source_digest |-> "source", evidence_reference |-> "reference", period |-> 1]
Reserved == Input("wrds07.unmatched_reserved_db", "RDS", "available", 720, 1, 720, 720, FlagTrue, 2, 1, 100, FlagFalse, FlagFalse)
Stopped == Input("wrds07.stopped_retained_capacity", "RDS", "stopped", StoppedAgeThreshold, 1, StoppedThreshold, StoppedThreshold, FlagTrue, 0, 0, 100, FlagFalse, FlagFalse)
MissingLookback == [Stopped EXCEPT !.lookback = Missing]
ZeroLookback == [Stopped EXCEPT !.lookback = 0]
InvalidLookback == [Stopped EXCEPT !.lookback = -1]
MissingScope == [Stopped EXCEPT !.scope = Missing]
MissingProtection == [Stopped EXCEPT !.protection = Missing]
MissingStatusAge == [Stopped EXCEPT !.age = Missing]
InvalidStatusAge == [Stopped EXCEPT !.age = -1]
NegativeStorage == [Stopped EXCEPT !.gib = -1]
MissingUnmatchedScope == [Reserved EXCEPT !.scope = Missing]
MissingUnmatchedContinuity == [Reserved EXCEPT !.continuous = Missing]
UnmatchedMissingProtection == [Reserved EXCEPT !.protection = Missing, !.retention = Missing]
MatchedReservation == [Reserved EXCEPT !.continuous = FlagFalse]
MismatchedReservationScope == [Reserved EXCEPT !.scope = 2]
UnmatchedLookbackBelowThreshold == [Reserved EXCEPT !.lookback = 719]
UnmatchedObservedBelowThreshold == [Reserved EXCEPT !.observed = 719]
UnmatchedExactThreshold == Reserved
UnmatchedMissingLookbackFalseContinuity == [Reserved EXCEPT !.lookback = Missing, !.continuous = FlagFalse]
UnmatchedMissingQuantityMismatchedScope == [Reserved EXCEPT !.scope = 2, !.reserved = Missing]
UnmatchedNegativeReserved == [Reserved EXCEPT !.reserved = -1]
Active == [Stopped EXCEPT !.status = "available", !.id = "wrds07.unmatched_reserved_db", !.finding_id = "wrds07.unmatched_reserved_db"]
BelowThreshold == [Stopped EXCEPT !.observed = StoppedThreshold - 1]
BelowStatusAge == [Stopped EXCEPT !.age = StoppedThreshold]
ExactThreshold == Stopped
Protected == [Stopped EXCEPT !.protection = FlagTrue]
WrongFindingBinding == [Reserved EXCEPT !.finding_key = "stale-finding"]
HistoricalFindingBinding == [Reserved EXCEPT !.finding_key = "historical-reserved", !.current_findings = <<>>, !.historical_findings = <<"historical-reserved">>]
DuplicateCurrentFindingBinding == [Reserved EXCEPT !.current_findings = <<"wrds07.unmatched_reserved_db", "wrds07.unmatched_reserved_db">>]
CurrentAndHistoricalFindingBinding == [Reserved EXCEPT !.finding_key = "historical-reserved", !.current_findings = <<"historical-reserved">>, !.historical_findings = <<"historical-reserved">>]
DuplicateBatchProbe == Reserved
ConflictingBatchProbe == Reserved
ConflictingBatchRow == [Reserved EXCEPT !.gib = 200]
Inputs == {Reserved, Stopped, WrongFindingBinding, HistoricalFindingBinding, DuplicateCurrentFindingBinding, CurrentAndHistoricalFindingBinding, DuplicateBatchProbe, ConflictingBatchProbe, ConflictingBatchRow, MissingLookback, ZeroLookback, InvalidLookback, MissingScope, MissingProtection, MissingStatusAge, InvalidStatusAge, NegativeStorage, MissingUnmatchedScope, MissingUnmatchedContinuity, UnmatchedMissingProtection, MatchedReservation, MismatchedReservationScope, UnmatchedLookbackBelowThreshold, UnmatchedObservedBelowThreshold, UnmatchedExactThreshold, UnmatchedMissingLookbackFalseContinuity, UnmatchedMissingQuantityMismatchedScope, UnmatchedNegativeReserved, Active, BelowThreshold, BelowStatusAge, ExactThreshold, Protected}
Calls == CASE Scenario = "happy" -> <<Reserved, Stopped, Reserved, Stopped>>
          [] Scenario = "binding-fault" -> <<Reserved, WrongFindingBinding, HistoricalFindingBinding, DuplicateCurrentFindingBinding, CurrentAndHistoricalFindingBinding, Stopped>>
          [] Scenario = "adverse" -> <<Reserved, MissingUnmatchedScope, MissingUnmatchedContinuity, UnmatchedMissingProtection, MatchedReservation, MismatchedReservationScope, Stopped, MissingLookback, MissingScope, MissingProtection, MissingStatusAge, Active, ZeroLookback, InvalidLookback, Stopped, InvalidStatusAge, Stopped, NegativeStorage>>
          [] Scenario = "boundary" -> <<UnmatchedLookbackBelowThreshold, UnmatchedObservedBelowThreshold, UnmatchedExactThreshold, BelowThreshold, BelowStatusAge, ExactThreshold, Protected, DuplicateBatchProbe, ConflictingBatchProbe>>
CallsLimit == Len(Calls)

Eligible(i) == i.kind = "RDS" /\ ((i.id = "wrds07.unmatched_reserved_db" /\ i.status = "available") \/ (i.id = "wrds07.stopped_retained_capacity" /\ i.status = "stopped"))
Classify(i) ==
    IF ~Eligible(i) THEN "not-eligible"
    ELSE IF i.id = "wrds07.unmatched_reserved_db" THEN
        IF i.scope = Missing THEN "not-assessed"
        ELSE IF i.lookback = Missing \/ i.observed = Missing \/ i.continuous = Missing THEN "not-assessed"
        ELSE IF i.lookback < 0 \/ i.observed < 0 THEN "not-assessed"
        ELSE IF i.lookback < UnmatchedThreshold \/ i.observed < UnmatchedThreshold THEN "not-assessed"
        ELSE IF i.continuous = FlagFalse THEN "not-eligible"
        ELSE IF i.reserved = Missing \/ i.active = Missing THEN "not-assessed"
        ELSE IF i.scope # 1 THEN "not-eligible"
        ELSE IF i.reserved < 0 \/ i.active < 0 THEN "not-assessed"
        ELSE IF i.reserved > i.active THEN "unpriced" ELSE "not-eligible"
    ELSE IF i.scope = Missing \/ i.lookback = Missing \/ i.observed = Missing \/ i.age = Missing \/ i.continuous = Missing \/ i.protection = Missing \/ i.retention = Missing THEN "not-assessed"
    ELSE IF i.lookback < 0 \/ i.observed < 0 \/ i.age < 0 THEN "not-assessed"
    ELSE IF i.lookback < StoppedThreshold \/ i.observed < StoppedThreshold THEN "not-assessed"
    ELSE IF i.continuous = FlagFalse \/ i.age < StoppedAgeThreshold THEN "not-eligible"
    ELSE IF i.protection = Missing \/ i.retention = Missing THEN "not-assessed"
    ELSE IF i.gib = Missing THEN "not-assessed"
    ELSE IF i.gib < 0 THEN "not-assessed-invalid-quantity"
    ELSE IF i.gib > 0 THEN "unpriced" ELSE "not-eligible"
Cleanup(i) == IF i.id # "wrds07.stopped_retained_capacity" THEN "not-applicable" ELSE IF Classify(i) = "not-eligible" THEN "not-applicable" ELSE IF Classify(i) = "not-assessed" \/ Classify(i) = "not-assessed-invalid-quantity" THEN "blocked" ELSE IF i.protection = FlagTrue \/ i.retention = FlagTrue THEN "blocked" ELSE "review-only"
Result(i) == [id |-> i.id, classification |-> Classify(i), amount |-> 0, cleanup |-> Cleanup(i), input |-> i,
              finding_id |-> i.finding_id, finding_key |-> i.finding_key,
              current_findings |-> i.current_findings, historical_findings |-> i.historical_findings,
              subject_digest |-> i.subject_digest, evidence_source_digest |-> i.evidence_source_digest,
              evidence_reference |-> i.evidence_reference, period |-> i.period]
DuplicateBatchRows == <<Reserved, Reserved>>
ConflictingBatchRows == <<ConflictingBatchProbe, ConflictingBatchRow>>

Published(result) == result.classification # "not-eligible"
FindingOccurrences(findings, key) == Cardinality({index \in 1..Len(findings) : findings[index] = key})
CurrentFindingBinding(result) ==
    result.finding_id = result.id
    /\ result.id = RequiredFindingID(result.input.status)
    /\ result.subject_digest = "resource-key"
    /\ result.evidence_source_digest = "source"
    /\ result.evidence_reference = "reference"
    /\ result.period = 1
    /\ FindingOccurrences(result.current_findings, result.finding_key) = 1
    /\ FindingOccurrences(result.historical_findings, result.finding_key) = 0
NormalConsumer(result) ==
    IF CurrentFindingBinding(result) /\ Published(result) THEN <<result>> ELSE NoConsumer
NormalPublication(result) ==
    IF CurrentFindingBinding(result) /\ Published(result) THEN <<result>> ELSE <<>>

VARIABLES phase, call, public, consumer, history, publication, consumer_binding_valid, batch_history
vars == <<phase, call, public, consumer, history, publication, consumer_binding_valid, batch_history>>
Init == /\ phase = "ready" /\ call = 1 /\ public = Result(Reserved) /\ consumer = NoConsumer /\ history = <<>> /\ publication = <<>> /\ consumer_binding_valid = TRUE /\ batch_history = <<>>
EvaluateNormal == /\ phase = "ready" /\ (Scenario # "boundary" \/ call < 8 \/ call > 9) /\ public' = Result(Calls[call]) /\ consumer' = NormalConsumer(Result(Calls[call])) /\ history' = Append(history, Result(Calls[call])) /\ publication' = NormalPublication(Result(Calls[call])) /\ consumer_binding_valid' = CurrentFindingBinding(Result(Calls[call])) /\ phase' = "consume" /\ UNCHANGED <<call, batch_history>>
EvaluateDuplicateBatch == /\ phase = "ready" /\ Scenario = "boundary" /\ call = 8 /\ DuplicateBatchRows = <<Calls[call], Calls[call]>> /\ public' = Result(Calls[call]) /\ consumer' = <<Result(Calls[call])>> /\ history' = Append(history, Result(Calls[call])) /\ publication' = <<Result(Calls[call])>> /\ consumer_binding_valid' = TRUE /\ batch_history' = Append(batch_history, <<Result(Calls[call])>>) /\ phase' = "consume" /\ UNCHANGED call
EvaluateConflictingBatch == /\ phase = "ready" /\ Scenario = "boundary" /\ call = 9 /\ ConflictingBatchRows = <<Calls[call], ConflictingBatchRow>> /\ ConflictingBatchRows[1] # ConflictingBatchRows[2] /\ public' = Result(Calls[call]) /\ consumer' = NoConsumer /\ history' = Append(history, Result(Calls[call])) /\ publication' = <<>> /\ consumer_binding_valid' = TRUE /\ batch_history' = Append(batch_history, <<NoConsumer>>) /\ phase' = "consume" /\ UNCHANGED call
Evaluate == EvaluateNormal \/ EvaluateDuplicateBatch \/ EvaluateConflictingBatch
Consume == /\ phase = "consume" /\ phase' = (IF call = CallsLimit THEN "done" ELSE "ready") /\ call' = (IF call = CallsLimit THEN call ELSE call + 1) /\ UNCHANGED <<public, consumer, history, publication, consumer_binding_valid, batch_history>>
Next == Evaluate \/ Consume \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars /\ WF_vars(Evaluate) /\ WF_vars(Consume)
ConsumerValues == {NoConsumer} \cup {<<Result(i)>> : i \in Inputs}
TypeOK == /\ phase \in {"ready", "consume", "done"} /\ call \in 1..CallsLimit /\ public \in {Result(i) : i \in Inputs} /\ public.finding_key \in FindingKeys /\ public.current_findings \in Seq(FindingKeys) /\ public.historical_findings \in Seq(FindingKeys) /\ consumer \in ConsumerValues /\ Len(history) \in 0..CallsLimit /\ Len(publication) \in 0..CallsLimit /\ consumer_binding_valid \in BOOLEAN /\ Len(batch_history) \in 0..2
NoUnverifiedBilling == \A index \in 1..Len(publication) : publication[index].amount = 0
UnmatchedNativePrecedence == Classify(UnmatchedMissingLookbackFalseContinuity) = "not-assessed" /\ Classify(UnmatchedMissingQuantityMismatchedScope) = "not-assessed" /\ Classify(UnmatchedNegativeReserved) = "not-assessed"
NegativeStorageIsUnknown == Classify(NegativeStorage) = "not-assessed-invalid-quantity" /\ Result(NegativeStorage).cleanup = "blocked"
BindingFaultHandled == Scenario = "binding-fault" /\ phase = "done" => history = <<Result(Reserved), Result(WrongFindingBinding), Result(HistoricalFindingBinding), Result(DuplicateCurrentFindingBinding), Result(CurrentAndHistoricalFindingBinding), Result(Stopped)>> /\ history[1].finding_id = history[1].id /\ history[1].classification = "unpriced" /\ history[2].finding_id = history[2].id /\ history[2].finding_key # history[2].id /\ history[2].current_findings = <<history[2].id>> /\ history[3].finding_id = history[3].id /\ history[3].finding_key = "historical-reserved" /\ history[3].current_findings = <<>> /\ history[3].historical_findings = <<"historical-reserved">> /\ history[4].finding_id = history[4].id /\ history[4].current_findings = <<history[4].finding_key, history[4].finding_key>> /\ history[4].historical_findings = <<>> /\ history[5].finding_id = history[5].id /\ history[5].finding_key = "historical-reserved" /\ history[5].current_findings = <<"historical-reserved">> /\ history[5].historical_findings = <<"historical-reserved">> /\ history[6].finding_id = history[6].id /\ consumer_binding_valid = TRUE /\ consumer = <<Result(Stopped)>> /\ publication = <<Result(Stopped)>>
RejectedBindingDoesNotRetainPriorPublication == Scenario = "binding-fault" /\ Len(history) = 2 => history[1] = Result(Reserved) /\ public = Result(WrongFindingBinding) /\ consumer = NoConsumer /\ publication = <<>> /\ history[2] = Result(WrongFindingBinding)
RejectedHistoricalBindingDoesNotRetainPriorPublication == Scenario = "binding-fault" /\ Len(history) = 3 => history[1] = Result(Reserved) /\ public = Result(HistoricalFindingBinding) /\ consumer = NoConsumer /\ publication = <<>> /\ history[3] = Result(HistoricalFindingBinding)
RejectedDuplicateBindingDoesNotRetainPriorPublication == Scenario = "binding-fault" /\ Len(history) = 4 => history[1] = Result(Reserved) /\ public = Result(DuplicateCurrentFindingBinding) /\ consumer = NoConsumer /\ publication = <<>> /\ history[4] = Result(DuplicateCurrentFindingBinding)
RejectedMixedBindingDoesNotRetainPriorPublication == Scenario = "binding-fault" /\ Len(history) = 5 => history[1] = Result(Reserved) /\ public = Result(CurrentAndHistoricalFindingBinding) /\ consumer = NoConsumer /\ publication = <<>> /\ history[5] = Result(CurrentAndHistoricalFindingBinding)
RejectedBindingClears == Scenario = "binding-fault" /\ Len(history) = 2 => ~consumer_binding_valid /\ consumer = NoConsumer /\ publication = <<>> /\ history[2].current_findings = <<"wrds07.unmatched_reserved_db">> /\ history[1] = Result(Reserved) /\ public = Result(WrongFindingBinding) /\ history[2] = Result(WrongFindingBinding)
RejectedHistoricalBindingClears == Scenario = "binding-fault" /\ Len(history) = 3 => ~consumer_binding_valid /\ consumer = NoConsumer /\ publication = <<>> /\ history[3].current_findings = <<>> /\ history[3].historical_findings = <<history[3].finding_key>> /\ history[1] = Result(Reserved) /\ public = Result(HistoricalFindingBinding) /\ history[3] = Result(HistoricalFindingBinding)
RejectedDuplicateCurrentBindingClears == Scenario = "binding-fault" /\ Len(history) = 4 => ~consumer_binding_valid /\ consumer = NoConsumer /\ publication = <<>> /\ history[4].current_findings = <<history[4].finding_key, history[4].finding_key>> /\ history[1] = Result(Reserved) /\ public = Result(DuplicateCurrentFindingBinding) /\ history[4] = Result(DuplicateCurrentFindingBinding)
RejectedCurrentAndHistoricalBindingClears == Scenario = "binding-fault" /\ Len(history) = 5 => ~consumer_binding_valid /\ consumer = NoConsumer /\ publication = <<>> /\ history[5].current_findings = <<history[5].finding_key>> /\ history[5].historical_findings = <<history[5].finding_key>> /\ history[1] = Result(Reserved) /\ public = Result(CurrentAndHistoricalFindingBinding) /\ history[5] = Result(CurrentAndHistoricalFindingBinding)
NotReachedBindingFault == Scenario = "binding-fault" => ~(phase = "done" /\ BindingFaultHandled)
ConsumerMatches ==
    IF Len(history) = 0 THEN
        consumer = NoConsumer /\ publication = <<>>
    ELSE IF Scenario = "boundary" /\ Len(batch_history) > 0 THEN
        batch_history[1] = <<Result(Reserved)>> /\
        (IF Len(batch_history) = 1 THEN
            consumer = <<Result(Reserved)>> /\ publication = <<Result(Reserved)>>
        ELSE
            batch_history[2] = <<NoConsumer>> /\ consumer = NoConsumer /\ publication = <<>>)
    ELSE
        consumer_binding_valid = CurrentFindingBinding(public) /\
        consumer = NormalConsumer(public) /\
        publication = NormalPublication(public)
SuccessfulRepeat == Scenario = "happy" /\ phase = "done" => history = <<Result(Reserved), Result(Stopped), Result(Reserved), Result(Stopped)>> /\ history[1].id = "wrds07.unmatched_reserved_db" /\ history[2].id = "wrds07.stopped_retained_capacity" /\ history[3] = history[1] /\ history[4] = history[2] /\ history[1].finding_id = history[1].id /\ history[2].finding_id = history[2].id /\ history[1].evidence_reference = "reference" /\ history[2].period = 1 /\ history[1].classification = "unpriced" /\ history[2].classification = "unpriced" /\ history[1].amount = 0 /\ history[2].amount = 0
AdverseFailsClosed == Scenario = "adverse" /\ phase = "done" => history = <<Result(Reserved), Result(MissingUnmatchedScope), Result(MissingUnmatchedContinuity), Result(UnmatchedMissingProtection), Result(MatchedReservation), Result(MismatchedReservationScope), Result(Stopped), Result(MissingLookback), Result(MissingScope), Result(MissingProtection), Result(MissingStatusAge), Result(Active), Result(ZeroLookback), Result(InvalidLookback), Result(Stopped), Result(InvalidStatusAge), Result(Stopped), Result(NegativeStorage)>> /\ history[1].classification = "unpriced" /\ history[2].classification = "not-assessed" /\ history[3].classification = "not-assessed" /\ history[4].classification = "unpriced" /\ history[5].classification = "not-eligible" /\ history[6].classification = "not-eligible" /\ history[7].classification = "unpriced" /\ history[8].classification = "not-assessed" /\ history[9].classification = "not-assessed" /\ history[10].classification = "not-assessed" /\ history[11].classification = "not-assessed" /\ history[12].classification = "not-eligible" /\ history[13].classification = "not-assessed" /\ history[14].classification = "not-assessed" /\ history[15].classification = "unpriced" /\ history[16].classification = "not-assessed" /\ history[17].classification = "unpriced" /\ history[18].classification = "not-assessed-invalid-quantity" /\ history[8].cleanup = "blocked" /\ history[9].cleanup = "blocked" /\ history[10].cleanup = "blocked" /\ history[11].cleanup = "blocked" /\ history[12].cleanup = "not-applicable" /\ history[13].cleanup = "blocked" /\ history[14].cleanup = "blocked" /\ history[15].cleanup = "review-only" /\ history[16].cleanup = "blocked" /\ history[17].cleanup = "review-only" /\ history[18].cleanup = "blocked" /\ publication = <<Result(NegativeStorage)>> /\ public = Result(NegativeStorage) /\ consumer = <<Result(NegativeStorage)>> /\ publication[1].amount = 0 /\ history[18].amount = 0
BoundaryExact == Scenario = "boundary" /\ phase = "done" => Len(history) = 9 /\ history[1].classification = "not-assessed" /\ history[2].classification = "not-assessed" /\ history[3].classification = "unpriced" /\ history[4].classification = "not-assessed" /\ history[5].classification = "not-eligible" /\ history[6].classification = "unpriced" /\ history[4].cleanup = "blocked" /\ history[5].cleanup = "not-applicable" /\ history[6].cleanup = "review-only" /\ history[7].amount = history[6].amount /\ history[7].cleanup = "blocked" /\ batch_history = <<<<Result(Reserved)>>, <<NoConsumer>>>> /\ Len(batch_history[1]) = 1 /\ batch_history[1][1].id = "wrds07.unmatched_reserved_db"
BoundaryDuplicateCount == Scenario = "boundary" /\ Len(batch_history) >= 1 => Len(batch_history[1]) = 1 /\ batch_history[1][1].id = "wrds07.unmatched_reserved_db"
BoundaryConflictRejected == Scenario = "boundary" /\ Len(batch_history) = 2 => batch_history[2] = <<NoConsumer>> /\ consumer = NoConsumer /\ publication = <<>>
UnmatchedReservationPolicyBoundary == Scenario = "adverse" /\ phase = "done" => history[1].classification = "unpriced" /\ history[2].classification = "not-assessed" /\ history[3].classification = "not-assessed" /\ history[4].classification = "unpriced" /\ history[5].classification = "not-eligible" /\ history[6].classification = "not-eligible" /\ history[7].id = "wrds07.stopped_retained_capacity" /\ history[7].classification = "unpriced" /\ history[18].classification = "not-assessed-invalid-quantity" /\ history[18].cleanup = "blocked" /\ publication = <<Result(NegativeStorage)>> /\ consumer = <<Result(NegativeStorage)>> /\ history[7].amount = 0
WitnessReached == phase = "done" /\ IF Scenario = "happy" THEN Len(history) = CallsLimit /\ history[2].classification = "unpriced" /\ history[1].amount = 0 ELSE IF Scenario = "binding-fault" THEN Len(history) = CallsLimit /\ history[2].finding_id = history[2].id /\ history[2].finding_key # history[2].id /\ history[2].current_findings = <<history[2].id>> /\ history[3].finding_id = history[3].id /\ history[3].current_findings = <<>> /\ history[3].historical_findings = <<history[3].finding_key>> /\ history[4].finding_id = history[4].id /\ history[4].current_findings = <<history[4].finding_key, history[4].finding_key>> /\ history[4].historical_findings = <<>> /\ consumer_binding_valid /\ consumer = <<Result(Stopped)>> /\ publication = <<Result(Stopped)>> /\ Len(history) = 6 /\ history[1].finding_id = history[1].id ELSE IF Scenario = "adverse" THEN Len(history) = CallsLimit /\ history[2].classification = "not-assessed" /\ history[3].classification = "not-assessed" /\ history[4].classification = "unpriced" /\ history[5].classification = "not-eligible" /\ history[6].classification = "not-eligible" /\ history[11].classification = "not-assessed" /\ history[12].classification = "not-eligible" /\ history[13].classification = "not-assessed" /\ history[14].classification = "not-assessed" /\ history[15].classification = "unpriced" /\ history[16].classification = "not-assessed" /\ history[17].classification = "unpriced" /\ history[18].classification = "not-assessed-invalid-quantity" /\ history[8].cleanup = "blocked" /\ history[9].cleanup = "blocked" /\ history[10].cleanup = "blocked" /\ history[11].cleanup = "blocked" /\ history[12].cleanup = "not-applicable" /\ history[13].cleanup = "blocked" /\ history[14].cleanup = "blocked" /\ history[15].cleanup = "review-only" /\ history[16].cleanup = "blocked" /\ history[17].cleanup = "review-only" /\ history[18].cleanup = "blocked" /\ publication = <<Result(NegativeStorage)>> /\ consumer = <<Result(NegativeStorage)>> ELSE Len(history) = CallsLimit /\ history[1].classification = "not-assessed" /\ history[2].classification = "not-assessed" /\ history[3].classification = "unpriced" /\ history[4].classification = "not-assessed" /\ history[5].classification = "not-eligible" /\ history[4].cleanup = "blocked" /\ history[5].cleanup = "not-applicable" /\ history[6].classification = "unpriced" /\ history[6].cleanup = "review-only" /\ history[7].cleanup = "blocked"
EventuallyWitness == <>WitnessReached
NotReachedWitness == ~WitnessReached
NoUnknownSavings == \A index \in 1..Len(history) : (history[index].classification = "not-assessed" => history[index].amount = 0)
====
