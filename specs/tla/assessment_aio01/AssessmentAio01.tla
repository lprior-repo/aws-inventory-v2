---------------- MODULE AssessmentAio01 ----------------
EXTENDS Integers, Sequences, FiniteSets

NoEnd == [present |-> FALSE, valid |-> FALSE, value |-> "unknown"]

InputRecords == <<
    [category |-> "scheduled", status |-> "scheduled", region |-> "us-west-2", arn |-> "arn:test:health:e1", affected |-> [present |-> TRUE, resources |-> <<"n1">>], startValid |-> TRUE, end |-> [present |-> TRUE, valid |-> TRUE, value |-> 13], startUtc |-> 12],
    [category |-> "scheduled", status |-> "scheduled", region |-> "us-west-2", arn |-> "arn:test:health:e1", affected |-> [present |-> TRUE, resources |-> <<"n1">>], startValid |-> TRUE, end |-> [present |-> TRUE, valid |-> TRUE, value |-> 13], startUtc |-> 12],
    [category |-> "scheduled", status |-> "ongoing", region |-> "us-west-2", arn |-> "arn:test:health:e1", affected |-> [present |-> TRUE, resources |-> <<"n1">>], startValid |-> TRUE, end |-> [present |-> TRUE, valid |-> FALSE, value |-> "malformed"], startUtc |-> 12],
    [category |-> "scheduled", status |-> "upcoming", region |-> "us-east-1", arn |-> "arn:test:health:e2", affected |-> [present |-> FALSE, resources |-> <<>>], startValid |-> TRUE, end |-> [present |-> TRUE, valid |-> TRUE, value |-> 14], startUtc |-> 14],
    [category |-> "scheduled", status |-> "completed", region |-> "eu-west-1", arn |-> "arn:test:health:e6", affected |-> [present |-> TRUE, resources |-> <<>>], startValid |-> TRUE, end |-> [present |-> TRUE, valid |-> TRUE, value |-> 18], startUtc |-> 16],
    [category |-> "other", status |-> "unknown", region |-> "eu-west-1", arn |-> "arn:test:health:e3", affected |-> [present |-> TRUE, resources |-> <<"n3">>], startValid |-> FALSE, end |-> [present |-> TRUE, valid |-> FALSE, value |-> "malformed"], startUtc |-> 0],
    [category |-> "scheduled", status |-> "completed", region |-> "eu-west-1", arn |-> "arn:test:health:e4", affected |-> [present |-> TRUE, resources |-> <<>>], startValid |-> FALSE, end |-> [present |-> TRUE, valid |-> TRUE, value |-> 16], startUtc |-> 15],
    [category |-> "scheduled", status |-> "scheduled", region |-> "ap-southeast-2", arn |-> "arn:test:health:e5", affected |-> [present |-> TRUE, resources |-> <<"n5">>], startValid |-> TRUE, end |-> [present |-> TRUE, valid |-> TRUE, value |-> 19], startUtc |-> 20],
    [category |-> "scheduled", status |-> "upcoming", region |-> "ca-central-1", arn |-> "arn:test:health:e7", affected |-> [present |-> TRUE, resources |-> <<"n7">>], startValid |-> TRUE, end |-> NoEnd, startUtc |-> 22],
    [category |-> "scheduled", status |-> "upcoming", region |-> "ca-central-1", arn |-> "arn:test:health:e7", affected |-> [present |-> TRUE, resources |-> <<"n7">>], startValid |-> TRUE, end |-> NoEnd, startUtc |-> 22]
>>

ExpectedOutcomes == <<"scheduled", "scheduled", "invalidTimestamp", "scheduled", "scheduled", "ignored", "invalidTimestamp", "invalidInterval", "scheduled", "scheduled">>

ScheduledPositions(history) == {i \in 1..Len(history) : history[i] = "scheduled"}

VARIABLES phase, cursor, current, result, rejectReason, eventArn, eventRegion, eventStatus, eventTarget, eventAffected, eventStart, eventEnd, eventDuration, successCount, evaluated
vars == <<phase, cursor, current, result, rejectReason, eventArn, eventRegion, eventStatus, eventTarget, eventAffected, eventStart, eventEnd, eventDuration, successCount, evaluated>>

RecordValues == {InputRecords[i] : i \in 1..Len(InputRecords)}
NoCurrent == [present |-> FALSE, data |-> InputRecords[1]]
CurrentValues == { [present |-> TRUE, data |-> record] : record \in RecordValues }
RecordArns == {record.arn : record \in RecordValues}
RecordRegions == {record.region : record \in RecordValues}
RecordStatuses == {record.status : record \in RecordValues}
NoAffected == [present |-> FALSE, resources |-> <<>>]
RecordAffectedValues == {record.affected : record \in RecordValues}
Target(affected) == IF affected.present /\ Len(affected.resources) > 0 THEN affected.resources[1] ELSE "none"
RecordTargets == {Target(record.affected) : record \in RecordValues}
NoTime == [present |-> FALSE, value |-> 0]
WithEnd == {r \in RecordValues : r.end.present /\ r.end.valid}
RecordTimes ==
    { [present |-> TRUE, value |-> record.startUtc] : record \in RecordValues }
    \cup { [present |-> TRUE, value |-> record.end.value] : record \in WithEnd }
NoDuration == [present |-> FALSE, value |-> 0]
RecordDurations ==
    { [present |-> TRUE, value |-> record.end.value - record.startUtc] : record \in {r \in WithEnd : r.startValid} }

HasMalformedEnd(record) == record.end.present /\ ~record.end.valid
EndIsReversed(record) == IF record.end.present /\ record.end.valid THEN record.startUtc > record.end.value ELSE FALSE
EndOutput(record) == IF record.end.present /\ record.end.valid THEN [present |-> TRUE, value |-> record.end.value] ELSE NoTime
DurationOutput(record) == IF record.startValid /\ record.end.present /\ record.end.valid THEN [present |-> TRUE, value |-> record.end.value - record.startUtc] ELSE NoDuration

Init ==
    /\ phase = "load"
    /\ cursor = 1
    /\ current = NoCurrent
    /\ result = "none"
    /\ rejectReason = "none"
    /\ eventArn = "none"
    /\ eventRegion = "none"
    /\ eventStatus = "none"
    /\ eventTarget = "none"
    /\ eventAffected = NoAffected
    /\ eventStart = NoTime
    /\ eventEnd = NoTime
    /\ eventDuration = NoDuration
    /\ successCount = 0
    /\ evaluated = <<>>

Outcome(record) ==
    IF record.category # "scheduled" THEN "ignored"
    ELSE IF ~record.startValid \/ HasMalformedEnd(record) THEN "invalidTimestamp"
    ELSE IF EndIsReversed(record) THEN "invalidInterval"
    ELSE "scheduled"

ObservedOutcome == IF result = "rejected" THEN rejectReason ELSE result

ClearItem ==
    /\ eventArn' = "none"
    /\ eventRegion' = "none"
    /\ eventStatus' = "none"
    /\ eventTarget' = "none"
    /\ eventAffected' = NoAffected
    /\ eventStart' = NoTime
    /\ eventEnd' = NoTime
    /\ eventDuration' = NoDuration

ClearOutput ==
    /\ result' = "none"
    /\ rejectReason' = "none"
    /\ ClearItem

NoStaleItemOutput ==
    /\ eventArn = "none"
    /\ eventRegion = "none"
    /\ eventStatus = "none"
    /\ eventTarget = "none"
    /\ eventAffected = NoAffected
    /\ eventStart = NoTime
    /\ eventEnd = NoTime
    /\ eventDuration = NoDuration

NoPublishedResult ==
    /\ result = "none"
    /\ rejectReason = "none"
    /\ NoStaleItemOutput

Publish(record) ==
    /\ result' = "scheduled"
    /\ rejectReason' = "none"
    /\ eventArn' = record.arn
    /\ eventRegion' = record.region
    /\ eventStatus' = record.status
    /\ eventTarget' = Target(record.affected)
    /\ eventAffected' = record.affected
    /\ eventStart' = [present |-> TRUE, value |-> record.startUtc]
    /\ eventEnd' = EndOutput(record)
    /\ eventDuration' = DurationOutput(record)

Reject(reason) ==
    /\ result' = "rejected"
    /\ rejectReason' = reason
    /\ ClearItem

Ignore ==
    /\ result' = "ignored"
    /\ rejectReason' = "none"
    /\ ClearItem

Load ==
    /\ phase = "load"
    /\ cursor <= Len(InputRecords)
    /\ current' = [present |-> TRUE, data |-> InputRecords[cursor]]
    /\ phase' = "evaluate"
    /\ ClearOutput
    /\ UNCHANGED <<cursor, successCount, evaluated>>

Evaluate ==
    /\ phase = "evaluate"
    /\ IF Outcome(current.data) = "scheduled"
          THEN Publish(current.data)
          ELSE IF Outcome(current.data) = "invalidTimestamp"
               THEN Reject("invalidTimestamp")
               ELSE IF Outcome(current.data) = "invalidInterval"
                    THEN Reject("invalidInterval")
                    ELSE Ignore
    /\ phase' = IF cursor = Len(InputRecords) THEN "done" ELSE "load"
    /\ cursor' = cursor + 1
    /\ current' = current
    /\ successCount' = successCount + (IF Outcome(current.data) = "scheduled" THEN 1 ELSE 0)
    /\ evaluated' = Append(evaluated, Outcome(current.data))

Terminated ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Load \/ Evaluate \/ Terminated
Spec == Init /\ [][Next]_vars /\ WF_vars(Load) /\ WF_vars(Evaluate)
Termination == <>[](phase = "done")

TypeOK ==
    /\ phase \in {"load", "evaluate", "done"}
    /\ cursor \in 1..(Len(InputRecords) + 1)
    /\ current \in {NoCurrent} \cup CurrentValues
    /\ result \in {"none", "scheduled", "rejected", "ignored"}
    /\ rejectReason \in {"none", "invalidTimestamp", "invalidInterval"}
    /\ eventArn \in {"none"} \cup RecordArns
    /\ eventRegion \in {"none"} \cup RecordRegions
    /\ eventStatus \in {"none"} \cup RecordStatuses
    /\ eventTarget \in {"none"} \cup RecordTargets
    /\ eventAffected \in {NoAffected} \cup RecordAffectedValues
    /\ eventStart \in {NoTime} \cup RecordTimes
    /\ eventEnd \in {NoTime} \cup RecordTimes
    /\ eventDuration \in {NoDuration} \cup RecordDurations
    /\ successCount \in 0..Len(InputRecords)
    /\ \A i \in 1..Len(evaluated) : evaluated[i] \in {"scheduled", "ignored", "invalidTimestamp", "invalidInterval"}

DeclaredOutcomesMatchInputFlags ==
    \A i \in 1..Len(InputRecords) :
        /\ (InputRecords[i].category # "scheduled") => ExpectedOutcomes[i] = "ignored"
        /\ (InputRecords[i].category = "scheduled" /\ (~InputRecords[i].startValid \/ HasMalformedEnd(InputRecords[i]))) => ExpectedOutcomes[i] = "invalidTimestamp"
        /\ (InputRecords[i].category = "scheduled" /\ InputRecords[i].startValid /\ ~HasMalformedEnd(InputRecords[i]) /\ EndIsReversed(InputRecords[i])) => ExpectedOutcomes[i] = "invalidInterval"
        /\ (InputRecords[i].category = "scheduled" /\ InputRecords[i].startValid /\ ~HasMalformedEnd(InputRecords[i]) /\ ~EndIsReversed(InputRecords[i])) => ExpectedOutcomes[i] = "scheduled"

EvaluatedRecordOutcomes ==
    /\ Len(evaluated) = cursor - 1
    /\ \A i \in 1..Len(evaluated) : evaluated[i] = ExpectedOutcomes[i]
    /\ successCount = Cardinality(ScheduledPositions(evaluated))

MalformedTimestampsAreTimestampRejections ==
    \A i \in 1..Len(evaluated) :
        (InputRecords[i].category = "scheduled" /\ (~InputRecords[i].startValid \/ HasMalformedEnd(InputRecords[i]))) => evaluated[i] = "invalidTimestamp"

ReversedIntervalIsIntervalRejection ==
    \A i \in 1..Len(evaluated) :
        (InputRecords[i].category = "scheduled" /\ InputRecords[i].startValid /\ EndIsReversed(InputRecords[i])) => evaluated[i] = "invalidInterval"

CurrentOutcomeConsistent ==
    /\ result = "scheduled" => Outcome(current.data) = "scheduled"
    /\ result = "rejected" => rejectReason = Outcome(current.data)
    /\ result = "ignored" => Outcome(current.data) = "ignored"

PublishedFromJustEvaluatedRecord ==
    (phase \in {"load", "done"} /\ cursor > 1) =>
        /\ cursor = Len(evaluated) + 1
        /\ current.present
        /\ current.data = InputRecords[cursor - 1]
        /\ evaluated[cursor - 1] = ObservedOutcome
        /\ ObservedOutcome = ExpectedOutcomes[cursor - 1]

FailureAfterRepeatedSuccess == result = "rejected" => successCount >= 2
NoStaleFailure == result = "rejected" =>
    /\ NoStaleItemOutput
    /\ rejectReason \in {"invalidTimestamp", "invalidInterval"}
NoPartialPublicationDuringEvaluation == phase = "evaluate" => NoPublishedResult
ExactDurationAndIdentity == (phase \in {"load", "done"}) /\ result = "scheduled" =>
    /\ eventArn = current.data.arn
    /\ eventRegion = current.data.region
    /\ eventStatus = current.data.status
    /\ eventTarget = Target(current.data.affected)
    /\ eventAffected = current.data.affected
    /\ eventStart = [present |-> TRUE, value |-> current.data.startUtc]
    /\ eventEnd = EndOutput(current.data)
    /\ eventDuration = DurationOutput(current.data)
    /\ (current.data.end.present => eventEnd = [present |-> TRUE, value |-> current.data.end.value])
    /\ (current.data.end.present => eventDuration.value = eventEnd.value - eventStart.value)
    /\ current.data.startValid
    /\ ~HasMalformedEnd(current.data)
    /\ ~EndIsReversed(current.data)
    /\ cursor > 1
    /\ ExpectedOutcomes[cursor - 1] = "scheduled"
UnknownEndRemainsAbsent == (phase \in {"load", "done"}) /\ result = "scheduled" /\ ~current.data.end.present =>
    /\ eventEnd = NoTime
    /\ eventDuration = NoDuration

MissingTargetIsNotInvented == (phase \in {"load", "done"}) /\ result = "scheduled" /\ current.data.affected = NoAffected =>
    /\ eventTarget = "none"
    /\ eventAffected = NoAffected
ObservedEmptyAffectedListPreserved == (phase \in {"load", "done"}) /\ result = "scheduled" /\ current.data.affected.present /\ Len(current.data.affected.resources) = 0 =>
    /\ eventTarget = "none"
    /\ eventAffected = current.data.affected
MalformedAndReversedUsesTimestampRejection ==
    /\ (result = "rejected" /\ HasMalformedEnd(current.data)) => rejectReason = "invalidTimestamp"
    /\ (result = "rejected") => rejectReason = ExpectedOutcomes[cursor - 1]
IgnoredCategoryHasNoResult == (phase \in {"load", "done"}) /\ result = "ignored" =>
    /\ eventArn = "none"
    /\ eventRegion = "none"
    /\ eventStatus = "none"
    /\ eventTarget = "none"
    /\ eventAffected = NoAffected
    /\ eventStart = NoTime
    /\ eventEnd = NoTime
    /\ eventDuration = NoDuration
    /\ rejectReason = "none"
    /\ ExpectedOutcomes[cursor - 1] = "ignored"
Terminal == phase = "done" => cursor = Len(InputRecords) + 1
ReachedRepeatedSuccess ==
    /\ phase = "load"
    /\ cursor = 3
    /\ InputRecords[1] = InputRecords[2]
    /\ ExpectedOutcomes[1] = "scheduled"
    /\ ExpectedOutcomes[2] = "scheduled"
    /\ result = "scheduled"
    /\ rejectReason = "none"
    /\ successCount = 2
    /\ evaluated = <<"scheduled", "scheduled">>
    /\ current = [present |-> TRUE, data |-> InputRecords[2]]
    /\ eventArn = "arn:test:health:e1"
    /\ eventRegion = "us-west-2"
    /\ eventStatus = "scheduled"
    /\ eventTarget = "n1"
    /\ eventAffected = [present |-> TRUE, resources |-> <<"n1">>]
    /\ eventStart = [present |-> TRUE, value |-> 12]
    /\ eventEnd = [present |-> TRUE, value |-> 13]
    /\ eventDuration = [present |-> TRUE, value |-> 1]
    /\ eventDuration.value = eventEnd.value - eventStart.value
ReachedImmediateTimestampRejection ==
    /\ phase = "load"
    /\ cursor = 4
    /\ InputRecords[1] = InputRecords[2]
    /\ ExpectedOutcomes[1] = "scheduled"
    /\ ExpectedOutcomes[2] = "scheduled"
    /\ ExpectedOutcomes[3] = "invalidTimestamp"
    /\ InputRecords[3].startValid
    /\ InputRecords[3].end.present
    /\ ~InputRecords[3].end.valid
    /\ InputRecords[1].arn = InputRecords[3].arn
    /\ InputRecords[1].region = InputRecords[3].region
    /\ InputRecords[1].affected = InputRecords[3].affected
    /\ InputRecords[3].category = "scheduled"
    /\ result = "rejected"
    /\ rejectReason = "invalidTimestamp"
    /\ successCount = 2
    /\ evaluated = <<"scheduled", "scheduled", "invalidTimestamp">>
    /\ current = [present |-> TRUE, data |-> InputRecords[3]]
    /\ NoStaleItemOutput
ReachedRepeatedUnknownEnd ==
    /\ phase = "done"
    /\ cursor = 11
    /\ InputRecords[9] = InputRecords[10]
    /\ InputRecords[9].end = NoEnd
    /\ InputRecords[10].end = NoEnd
    /\ ExpectedOutcomes[9] = "scheduled"
    /\ ExpectedOutcomes[10] = "scheduled"
    /\ result = "scheduled"
    /\ rejectReason = "none"
    /\ successCount = 6
    /\ current = [present |-> TRUE, data |-> InputRecords[10]]
    /\ eventArn = "arn:test:health:e7"
    /\ eventRegion = "ca-central-1"
    /\ eventStatus = "upcoming"
    /\ eventTarget = "n7"
    /\ eventAffected = [present |-> TRUE, resources |-> <<"n7">>]
    /\ eventStart = [present |-> TRUE, value |-> 22]
    /\ eventEnd = NoTime
    /\ eventDuration = NoDuration
    /\ evaluated[9] = "scheduled"
    /\ evaluated[10] = "scheduled"

ReachedAbsentTargetRecord ==
    /\ phase = "load"
    /\ cursor = 5
    /\ ExpectedOutcomes[4] = "scheduled"
    /\ result = "scheduled"
    /\ rejectReason = "none"
    /\ successCount = 3
    /\ evaluated = <<"scheduled", "scheduled", "invalidTimestamp", "scheduled">>
    /\ current = [present |-> TRUE, data |-> InputRecords[4]]
    /\ current.data.affected = NoAffected
    /\ eventArn = "arn:test:health:e2"
    /\ eventRegion = "us-east-1"
    /\ eventStatus = "upcoming"
    /\ eventTarget = "none"
    /\ eventAffected = NoAffected
    /\ eventStart = [present |-> TRUE, value |-> 14]
    /\ eventEnd = [present |-> TRUE, value |-> 14]
    /\ eventDuration = [present |-> TRUE, value |-> 0]
    /\ eventDuration.value = eventEnd.value - eventStart.value
NotReachedHappy == ~ReachedRepeatedSuccess
NotReachedFailure == ~ReachedImmediateTimestampRejection
NotReachedEdge == ~ReachedAbsentTargetRecord
NotReachedUnknownEnd == ~ReachedRepeatedUnknownEnd

=============================================================================
