---------------- MODULE AssessmentAio01Timestamp ----------------
EXTENDS Integers, Sequences, FiniteSets

AwsSingleDayStart ==
    [format |-> "awsGmt", text |-> "Fri, 3 Jun 2022 05:01:10 GMT", dayDigits |-> 1,
     zone |-> "GMT", calendarValid |-> TRUE, weekdayValid |-> TRUE,
     instant |-> <<19146, 18070000>>]
Rfc3339JuneEnd ==
    [format |-> "rfc3339", text |-> "2022-06-03T05:02:10Z", dayDigits |-> 2,
     zone |-> "Z", calendarValid |-> TRUE, weekdayValid |-> TRUE,
     instant |-> <<19146, 18130000>>]
Rfc3339AugustStart ==
    [format |-> "rfc3339", text |-> "2026-08-27T13:18:03Z", dayDigits |-> 2,
     zone |-> "Z", calendarValid |-> TRUE, weekdayValid |-> TRUE,
     instant |-> <<20692, 47883000>>]
AwsDoubleDayEnd ==
    [format |-> "awsGmt", text |-> "Thu, 27 Aug 2026 13:19:03 GMT", dayDigits |-> 2,
     zone |-> "GMT", calendarValid |-> TRUE, weekdayValid |-> TRUE,
     instant |-> <<20692, 47943000>>]
AwsWrongWeekdayEnd ==
    [format |-> "awsGmt", text |-> "Fri, 27 Aug 2026 13:19:03 GMT", dayDigits |-> 2,
     zone |-> "GMT", calendarValid |-> TRUE, weekdayValid |-> FALSE,
     instant |-> <<20692, 47943000>>]
MalformedAwsEnd ==
    [format |-> "awsGmt", text |-> "Thu, 027 Aug 2026 13:19:03 GMT", dayDigits |-> 3,
     zone |-> "GMT", calendarValid |-> FALSE, weekdayValid |-> FALSE,
     instant |-> <<20692, 47943000>>]

KnownTimestampWires ==
    { [format |-> "awsGmt", text |-> "Fri, 3 Jun 2022 05:01:10 GMT", dayDigits |-> 1, zone |-> "GMT"],
      [format |-> "rfc3339", text |-> "2022-06-03T05:02:10Z", dayDigits |-> 2, zone |-> "Z"],
      [format |-> "rfc3339", text |-> "2026-08-27T13:18:03Z", dayDigits |-> 2, zone |-> "Z"],
      [format |-> "awsGmt", text |-> "Thu, 27 Aug 2026 13:19:03 GMT", dayDigits |-> 2, zone |-> "GMT"],
      [format |-> "awsGmt", text |-> "Fri, 27 Aug 2026 13:19:03 GMT", dayDigits |-> 2, zone |-> "GMT"],
      [format |-> "awsGmt", text |-> "Thu, 027 Aug 2026 13:19:03 GMT", dayDigits |-> 3, zone |-> "GMT"] }
KnownTimestampInstants ==
    { [text |-> "Fri, 3 Jun 2022 05:01:10 GMT", instant |-> <<19146, 18070000>>],
      [text |-> "2022-06-03T05:02:10Z", instant |-> <<19146, 18130000>>],
      [text |-> "2026-08-27T13:18:03Z", instant |-> <<20692, 47883000>>],
      [text |-> "Thu, 27 Aug 2026 13:19:03 GMT", instant |-> <<20692, 47943000>>],
      [text |-> "Fri, 27 Aug 2026 13:19:03 GMT", instant |-> <<20692, 47943000>>],
      [text |-> "Thu, 027 Aug 2026 13:19:03 GMT", instant |-> <<20692, 47943000>>] }

MillisPerDay == 86400000
InstantPrecedes(left, right) ==
    left[1] < right[1] \/ (left[1] = right[1] /\ left[2] < right[2])
Elapsed(start, end) ==
    LET days == end[1] - start[1]
        millis == end[2] - start[2]
    IN IF millis < 0 THEN <<days - 1, millis + MillisPerDay>> ELSE <<days, millis>>

TimestampWireShape(timestamp) ==
    /\ [format |-> timestamp.format, text |-> timestamp.text,
        dayDigits |-> timestamp.dayDigits, zone |-> timestamp.zone] \in KnownTimestampWires
    /\ IF timestamp.format = "awsGmt"
          THEN timestamp.dayDigits \in {1, 2} /\ timestamp.zone = "GMT"
          ELSE timestamp.format = "rfc3339" /\ timestamp.dayDigits = 2 /\ timestamp.zone = "Z"
TimestampExactInstant(timestamp) ==
    [text |-> timestamp.text, instant |-> timestamp.instant] \in KnownTimestampInstants
TimestampAccepted(timestamp) ==
    /\ TimestampWireShape(timestamp)
    /\ timestamp.calendarValid
    /\ timestamp.weekdayValid
    /\ TimestampExactInstant(timestamp)

TimestampRecords ==
    << [sourceId |-> "source-gmt-single-day", arn |-> "arn:aws:health:::event/x/y/single-day",
        start |-> AwsSingleDayStart, end |-> Rfc3339JuneEnd],
       [sourceId |-> "source-wrong-weekday-end", arn |-> "arn:aws:health:::event/x/y/wrong-weekday-end",
        start |-> Rfc3339AugustStart, end |-> AwsWrongWeekdayEnd],
       [sourceId |-> "source-malformed-end", arn |-> "arn:aws:health:::event/x/y/malformed-end",
        start |-> Rfc3339AugustStart, end |-> MalformedAwsEnd],
       [sourceId |-> "source-recovery", arn |-> "arn:aws:health:::event/x/y/recovery",
        start |-> Rfc3339AugustStart, end |-> AwsDoubleDayEnd] >>
ExpectedTimestampOutcomes == <<"scheduled", "invalidTimestamp", "invalidTimestamp", "scheduled">>
TimestampRecordValues == {TimestampRecords[i] : i \in 1..Len(TimestampRecords)}
TimestampValues ==
    {record.start : record \in TimestampRecordValues}
    \cup {record.end : record \in TimestampRecordValues}
TimestampRejections == {"invalidTimestamp", "invalidInterval"}
EmittedOutcome(kind, reason) == IF kind = "rejected" THEN reason ELSE kind

TimestampErrorField(record) ==
    IF ~TimestampAccepted(record.start) THEN "Start"
    ELSE IF ~TimestampAccepted(record.end) THEN "End" ELSE "none"

RecordError(reason, field) == [reason |-> reason, field |-> field]
NoRecordError == RecordError("none", "none")

Outcome(record) ==
    IF TimestampErrorField(record) # "none"
    THEN "invalidTimestamp"
    ELSE IF InstantPrecedes(record.end.instant, record.start.instant)
         THEN "invalidInterval"
         ELSE "scheduled"

NoCurrent == [present |-> FALSE, data |-> TimestampRecords[1]]
CurrentValues == {[present |-> TRUE, data |-> record] : record \in TimestampRecordValues}
NoTime == [present |-> FALSE, value |-> <<0, 0>>]
NoDuration == NoTime
OutputTime(timestamp) == [present |-> TRUE, value |-> timestamp.instant]
TimestampTimes == {OutputTime(timestamp) : timestamp \in TimestampValues}

VARIABLES phase, cursor, current, result, recordError, eventArn, eventSourceId,
          eventStart, eventEnd, evaluated
vars == <<phase, cursor, current, result, recordError, eventArn, eventSourceId,
          eventStart, eventEnd, evaluated>>
rejectReason == recordError.reason
eventDuration ==
    IF eventStart.present /\ eventEnd.present
    THEN [present |-> TRUE, value |-> Elapsed(eventStart.value, eventEnd.value)]
    ELSE NoDuration

Init ==
    /\ phase = "load"
    /\ cursor = 1
    /\ current = NoCurrent
    /\ result = "none"
    /\ recordError = NoRecordError
    /\ eventArn = "none"
    /\ eventSourceId = "none"
    /\ eventStart = NoTime
    /\ eventEnd = NoTime
    /\ evaluated = <<>>

ClearItem ==
    /\ eventArn' = "none"
    /\ eventSourceId' = "none"
    /\ eventStart' = NoTime
    /\ eventEnd' = NoTime

ClearOutput ==
    /\ result' = "none"
    /\ recordError' = NoRecordError
    /\ ClearItem

Load ==
    /\ phase = "load"
    /\ cursor <= Len(TimestampRecords)
    /\ phase' = "evaluate"
    /\ current' = [present |-> TRUE, data |-> TimestampRecords[cursor]]
    /\ ClearOutput
    /\ UNCHANGED <<cursor, evaluated>>

Publish(record) ==
    /\ result' = "scheduled"
    /\ recordError' = NoRecordError
    /\ eventArn' = record.arn
    /\ eventSourceId' = record.sourceId
    /\ eventStart' = OutputTime(record.start)
    /\ eventEnd' = OutputTime(record.end)

Reject(error) ==
    /\ result' = "rejected"
    /\ recordError' = error
    /\ ClearItem

Evaluate ==
    /\ phase = "evaluate"
    /\ LET outcome == Outcome(current.data)
       IN IF outcome = "scheduled" THEN Publish(current.data)
          ELSE Reject(RecordError(outcome, TimestampErrorField(current.data)))
    /\ evaluated' = Append(evaluated, EmittedOutcome(result', rejectReason'))
    /\ cursor' = cursor + 1
    /\ phase' = IF cursor = Len(TimestampRecords) THEN "done" ELSE "load"
    /\ UNCHANGED current

Terminated ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Load \/ Evaluate \/ Terminated
TimestampSpec ==
    Init /\ [][Next]_vars /\ WF_vars(Load) /\ WF_vars(Evaluate)
TimestampTermination == <>[](phase = "done")

TypeOK ==
    /\ phase \in {"load", "evaluate", "done"}
    /\ cursor \in 1..(Len(TimestampRecords) + 1)
    /\ current \in {NoCurrent} \cup CurrentValues
    /\ result \in {"none", "scheduled", "rejected"}
    /\ recordError \in {NoRecordError, RecordError("invalidTimestamp", "Start"),
                         RecordError("invalidTimestamp", "End"), RecordError("invalidInterval", "none")}
    /\ eventArn \in {"none"} \cup {record.arn : record \in TimestampRecordValues}
    /\ eventSourceId \in {"none"} \cup {record.sourceId : record \in TimestampRecordValues}
    /\ eventStart \in {NoTime} \cup TimestampTimes
    /\ eventEnd \in {NoTime} \cup TimestampTimes
    /\ Len(evaluated) <= Len(TimestampRecords)
    /\ \A i \in 1..Len(evaluated) : evaluated[i] \in {"scheduled"} \cup TimestampRejections

TimestampInputFixturesAreWellFormed ==
    /\ \A timestamp \in {AwsSingleDayStart, Rfc3339JuneEnd, Rfc3339AugustStart,
                            AwsDoubleDayEnd, AwsWrongWeekdayEnd} :
           TimestampWireShape(timestamp) /\ TimestampExactInstant(timestamp)
    /\ \A timestamp \in TimestampValues :
           /\ TimestampExactInstant(timestamp)
           /\ timestamp.instant[2] \in 0..(MillisPerDay - 1)
    /\ AwsSingleDayStart.dayDigits = 1
    /\ AwsDoubleDayEnd.dayDigits = 2
    /\ AwsWrongWeekdayEnd.weekdayValid = FALSE
    /\ ~TimestampWireShape(MalformedAwsEnd)
    /\ ~TimestampAccepted(MalformedAwsEnd)
    /\ MalformedAwsEnd.dayDigits = 3

TimestampEvaluationsMatchFixtures ==
    /\ Len(evaluated) = cursor - 1
    /\ \A i \in 1..Len(evaluated) : evaluated[i] = ExpectedTimestampOutcomes[i]
    /\ (phase = "evaluate" => current = [present |-> TRUE, data |-> TimestampRecords[cursor]])
    /\ (phase \in {"load", "done"} /\ cursor > 1 =>
           current = [present |-> TRUE, data |-> TimestampRecords[cursor - 1]])

NoPublishedItem ==
    /\ eventArn = "none"
    /\ eventSourceId = "none"
    /\ eventStart = NoTime
    /\ eventEnd = NoTime
    /\ eventDuration = NoDuration

TimestampNoStaleFailure == result = "rejected" => NoPublishedItem

TimestampNoPartialPublication == (phase = "evaluate" \/ cursor = 1) =>
    /\ result = "none"
    /\ recordError = NoRecordError
    /\ NoPublishedItem

TimestampPublishedFromInput ==
    (phase \in {"load", "done"} /\ cursor > 1 /\ result = "scheduled") =>
        /\ Outcome(current.data) = "scheduled"
        /\ eventArn = current.data.arn
        /\ eventSourceId = current.data.sourceId
        /\ eventStart = OutputTime(current.data.start)
        /\ eventEnd = OutputTime(current.data.end)
        /\ eventDuration = [present |-> TRUE, value |-> Elapsed(current.data.start.instant, current.data.end.instant)]

TimestampOutcomeConsistent ==
    /\ (result = "scheduled" => recordError = NoRecordError)
    /\ (result = "rejected" =>
           /\ rejectReason \in TimestampRejections
           /\ recordError.field = TimestampErrorField(current.data))
    /\ (phase \in {"load", "done"} /\ cursor > 1 =>
           LET emitted == EmittedOutcome(result, rejectReason)
           IN /\ result \in {"scheduled", "rejected"}
              /\ emitted = evaluated[cursor - 1]
              /\ emitted = Outcome(current.data))

ReachedTimestampHappy ==
    /\ phase = "load"
    /\ cursor = 2
    /\ result = "scheduled"
    /\ rejectReason = "none"
    /\ evaluated = <<"scheduled">>
    /\ eventSourceId = "source-gmt-single-day"
    /\ eventArn = "arn:aws:health:::event/x/y/single-day"
    /\ eventStart = [present |-> TRUE, value |-> <<19146, 18070000>>]
    /\ eventEnd = [present |-> TRUE, value |-> <<19146, 18130000>>]
    /\ eventDuration = [present |-> TRUE, value |-> <<0, 60000>>]

ReachedTimestampFailure ==
    /\ phase = "load"
    /\ cursor = 3
    /\ result = "rejected"
    /\ recordError = RecordError("invalidTimestamp", "End")
    /\ evaluated = <<"scheduled", "invalidTimestamp">>
    /\ TimestampAccepted(TimestampRecords[2].start)
    /\ TimestampWireShape(TimestampRecords[2].end)
    /\ TimestampExactInstant(TimestampRecords[2].end)
    /\ ~TimestampRecords[2].end.weekdayValid
    /\ TimestampNoStaleFailure

ReachedTimestampMalformedEnd ==
    /\ phase = "load"
    /\ cursor = 4
    /\ result = "rejected"
    /\ recordError = RecordError("invalidTimestamp", "End")
    /\ evaluated = <<"scheduled", "invalidTimestamp", "invalidTimestamp">>
    /\ TimestampAccepted(TimestampRecords[3].start)
    /\ ~TimestampWireShape(TimestampRecords[3].end)
    /\ TimestampRecords[3].end.dayDigits = 3
    /\ TimestampNoStaleFailure

ReachedTimestampRecovery ==
    /\ phase = "done"
    /\ cursor = 5
    /\ result = "scheduled"
    /\ rejectReason = "none"
    /\ evaluated = ExpectedTimestampOutcomes
    /\ eventSourceId = "source-recovery"
    /\ eventArn = "arn:aws:health:::event/x/y/recovery"
    /\ eventStart = [present |-> TRUE, value |-> <<20692, 47883000>>]
    /\ eventEnd = [present |-> TRUE, value |-> <<20692, 47943000>>]
    /\ eventDuration = [present |-> TRUE, value |-> <<0, 60000>>]

NotReachedTimestampHappy == ~ReachedTimestampHappy
NotReachedTimestampFailure == ~ReachedTimestampFailure
NotReachedTimestampMalformedEnd == ~ReachedTimestampMalformedEnd
NotReachedTimestampRecovery == ~ReachedTimestampRecovery
EventuallyTimestampHappy == <>ReachedTimestampHappy
EventuallyTimestampFailure == <>ReachedTimestampFailure
EventuallyTimestampMalformedEnd == <>ReachedTimestampMalformedEnd
EventuallyTimestampRecovery == <>ReachedTimestampRecovery

=============================================================================
