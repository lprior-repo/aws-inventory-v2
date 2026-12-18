---------------- MODULE AssessmentAio10 ----------------
EXTENDS FiniteSets, Integers, Sequences

CONSTANT MaxHistory
ASSUME MaxHistory \in {1, 2, 3, 4, 8}

MaxIdentityBytes == 4096
MaxSourceBytes == 4096
MaxTimestampBytes == 256
MaxBatchRows == 4
DayMillis == 86400000
MinRFC3339Day == -719528
MaxRFC3339Day == 2932896
MinCalendarDay == -4371587
MaxCalendarDay == 2932896

LocalInstant(record) == <<record.localDay, record.localTickMillis>>

ShiftInstant(instant, offsetMinutes) ==
    LET shiftedTick == instant[2] + (offsetMinutes * 60000)
        tick == shiftedTick % DayMillis
    IN <<instant[1] + ((shiftedTick - tick) \div DayMillis), tick>>

UTCExpiry(record) == ShiftInstant(LocalInstant(record), -record.offsetMinutes)

NonnegativeInstant(instant) ==
    instant[1] > 0 \/ (instant[1] = 0 /\ instant[2] >= 0)

RFC3339DateRepresentable(day) == day \in MinRFC3339Day..MaxRFC3339Day

TimestampWithinRFC3339Range(record) == RFC3339DateRepresentable(record.localDay)

CertificateEpochAdmissible(instant) == NonnegativeInstant(instant)

CalendarForNormalizedDay(day) ==
    IF day \in MinCalendarDay..MaxCalendarDay
    THEN "dated" ELSE "unrepresentable_instant"

FractionalNanos(record) == record.fractionNanos

TimestampRFC3339Valid(record) ==
    /\ record.timestampValid
    /\ record.timestampBytes > 0
    /\ record.timestampBytes <= MaxTimestampBytes
    /\ record.precisionOK
    /\ TimestampWithinRFC3339Range(record)

TimestampMillisRepresentable(record) == FractionalNanos(record) % 1000000 = 0

TimestampUsable(record) ==
    /\ TimestampRFC3339Valid(record)
    /\ TimestampMillisRepresentable(record)
    /\ CertificateEpochAdmissible(UTCExpiry(record))

Evidence(certificate, identityValid, identityBytes, source, sourceValid, sourceBytes,
         expiryPresent, timestampValid, timestampBytes, precisionOK,
         localDay, localTickMillis, offsetMinutes) ==
    [certificate |-> certificate,
     identityValid |-> identityValid,
     identityBytes |-> identityBytes,
     source |-> source,
     sourceValid |-> sourceValid,
     sourceBytes |-> sourceBytes,
     expiryPresent |-> expiryPresent,
     timestampValid |-> timestampValid,
     timestampBytes |-> timestampBytes,
     precisionOK |-> precisionOK,
     fractionNanos |-> 0,
     localDay |-> localDay,
     localTickMillis |-> localTickMillis,
     offsetMinutes |-> offsetMinutes]
EpochMinusOneRecord ==
    Evidence("cert-epoch-minus-one", TRUE, 20, "acm:certificate:cert-epoch-minus-one", TRUE, 36, TRUE, TRUE, 24, TRUE, -1, 86399999, 0)

EpochZeroRecord ==
    Evidence("cert-epoch-zero", TRUE, 15, "acm:certificate:cert-epoch-zero", TRUE, 31, TRUE, TRUE, 20, TRUE, 0, 0, 0)

RFC3339YearZeroRecord ==
    Evidence("cert-rfc3339-year-zero", TRUE, 24, "acm:certificate:cert-rfc3339-year-zero", TRUE, 40, TRUE, TRUE, 24, TRUE, MinRFC3339Day, 0, 0)

PreRFC3339Record ==
    Evidence("cert-pre-rfc3339", TRUE, 19, "acm:certificate:cert-pre-rfc3339", TRUE, 35, TRUE, TRUE, 24, TRUE, MinRFC3339Day - 1, 0, 0)

MidnightOffsetRecord ==
    Evidence("cert-1", TRUE, 6, "acm:certificate:cert-1", TRUE, 22, TRUE, TRUE, 25, TRUE, 22374, 1800000, 60)
FractionalMillisecondRecord ==
    [Evidence("cert-1", TRUE, 6, "acm:certificate:cert-1", TRUE, 22,
              TRUE, TRUE, 32, TRUE, 22374, 1800000, 60)
     EXCEPT !.fractionNanos = 125000]


UpperOffsetRecord ==
    Evidence("cert-upper-offset", TRUE, 17, "acm:certificate:cert-upper-offset", TRUE, 33, TRUE, TRUE, 25, TRUE, 2932896, 82800000, -60)

SignedUTCFirstRecord ==
    [MidnightOffsetRecord EXCEPT !.localTickMillis = 0, !.offsetMinutes = -60]

Year10000Record ==
    [UpperOffsetRecord EXCEPT !.timestampBytes = 21, !.localDay = 2932897,
                              !.localTickMillis = 0, !.offsetMinutes = 0]

DatedEpochOffsetRecord ==
    Evidence("cert-4", TRUE, 6, "acm:certificate:cert-4", TRUE, 22, TRUE, TRUE, 29, TRUE, 0, 3600125, 60)

SignedUTCAdverseRecord == [MidnightOffsetRecord EXCEPT !.timestampValid = FALSE]

MixedUnknownExpiryRecord ==
    [EpochZeroRecord EXCEPT !.source = "acm:unknown:cert-epoch-zero", !.sourceBytes = 27,
                           !.expiryPresent = FALSE, !.timestampValid = FALSE,
                           !.timestampBytes = 0, !.precisionOK = FALSE]

TransactionalEpochRecord ==
    Evidence("cert-1", TRUE, 6, "acm:certificate:cert-1", TRUE, 22, TRUE, TRUE, 20, TRUE, 0, 0, 0)

TransactionalAbsentRecord ==
    [TransactionalEpochRecord EXCEPT !.expiryPresent = FALSE, !.timestampValid = FALSE,
                                     !.timestampBytes = 0, !.precisionOK = FALSE]

TransactionalStagedKnownRecord ==
    Evidence("cert-staged-known", TRUE, 17, "acm:certificate:staged-known", TRUE, 28,
             TRUE, TRUE, 20, TRUE, 22375, 43200000, 0)

TransactionalStagedUnknownRecord ==
    Evidence("cert-staged-unknown", TRUE, 19, "acm:certificate:staged-unknown", TRUE, 30,
             FALSE, FALSE, 0, FALSE, 0, 0, 0)

TransactionalStagedPrefix == <<TransactionalStagedKnownRecord, TransactionalStagedUnknownRecord>>

IdleAllocationCursor == -2
BatchReserveCursor == -1
BatchReserveFailure == "batch_reserve"
FirstRowCompactionFailure == "first_row_compaction"
SecondRowCompactionFailure == "second_row_compaction"
CalendarReserveFailure == "calendar_reserve"
AllocationFailureStages ==
    <<BatchReserveFailure, FirstRowCompactionFailure, SecondRowCompactionFailure, CalendarReserveFailure>>
AllocationFailureValues == {AllocationFailureStages[i] : i \in DOMAIN AllocationFailureStages}
FirstCompactionOnly == <<FirstRowCompactionFailure>>
SecondCompactionOnly == <<SecondRowCompactionFailure>>

AllocationFailureAt(cursor) ==
    CASE cursor = BatchReserveCursor -> BatchReserveFailure
      [] cursor = 0 -> FirstRowCompactionFailure
      [] cursor = 1 -> SecondRowCompactionFailure
      [] cursor = Len(TransactionalStagedPrefix) -> CalendarReserveFailure
      [] OTHER -> "none"

TransactionalEmptyRecord ==
    Evidence("cert-empty-timestamp", TRUE, 20, "acm:certificate:empty-timestamp", TRUE, 31,
             TRUE, FALSE, 0, FALSE, 0, 0, 0)

TransactionalInvalidDateRecord ==
    Evidence("cert-invalid-date", TRUE, 17, "acm:certificate:invalid-date", TRUE, 28,
             TRUE, FALSE, 20, TRUE, 0, 0, 0)

TransactionalRecoveredRecord ==
    Evidence("cert-recovered", TRUE, 14, "acm:certificate:recovered", TRUE, 25,
             TRUE, TRUE, 20, TRUE, 1, 0, 0)

TiedCalendarEarlyRecord ==
    Evidence("cert-a", TRUE, 6, "same-source", TRUE, 11, TRUE, TRUE, 24, TRUE, 22374, 43200125, 0)
TiedCalendarLateRecord == [TiedCalendarEarlyRecord EXCEPT !.localTickMillis = 43200126]
TiedCalendarTargetRecord == [TiedCalendarEarlyRecord EXCEPT !.certificate = "cert-z"]
TiedCalendarSourceRecord ==
    [TiedCalendarTargetRecord EXCEPT !.source = "other-source", !.sourceBytes = 12,
                                     !.timestampBytes = 25, !.localDay = 22375,
                                     !.localTickMillis = 1800000, !.offsetMinutes = 60]

TiedCalendarForwardBatch ==
    <<TiedCalendarTargetRecord, TiedCalendarLateRecord, TiedCalendarSourceRecord, TiedCalendarEarlyRecord>>
ReverseBatch(input) == [i \in DOMAIN input |-> input[Len(input) + 1 - i]]
TiedCalendarReverseBatch == ReverseBatch(TiedCalendarForwardBatch)

UndatedShiftedEarlyRecord ==
    [TiedCalendarEarlyRecord EXCEPT !.certificate = "cert-b", !.timestampBytes = 25,
                                    !.localDay = MaxRFC3339Day, !.localTickMillis = 82800000,
                                    !.offsetMinutes = -60]
UndatedShiftedMiddleRecord ==
    [UndatedShiftedEarlyRecord EXCEPT !.certificate = "cert-a", !.localTickMillis = 79200000,
                                    !.offsetMinutes = -121]
UndatedShiftedLateRecord ==
    [UndatedShiftedMiddleRecord EXCEPT !.localTickMillis = 77400000, !.offsetMinutes = -180]
UndatedUnknownRecord ==
    Evidence("cert-z", TRUE, 6, "same-source", TRUE, 11, FALSE, FALSE, 0, FALSE, 0, 0, 0)

UndatedCalendarForwardBatch ==
    <<UndatedShiftedEarlyRecord, UndatedShiftedLateRecord, UndatedUnknownRecord, UndatedShiftedMiddleRecord>>
UndatedCalendarReplayInputs == <<UndatedCalendarForwardBatch, ReverseBatch(UndatedCalendarForwardBatch)>>

Records == <<
    MidnightOffsetRecord,
    FractionalMillisecondRecord,
    Evidence("cert-1", TRUE, 6, "acm:certificate:cert-1", TRUE, 22, TRUE, TRUE, 20, TRUE, 22373, 84600000, 0),
    Evidence("cert-1", TRUE, 6, "acm:certificate:cert-1", TRUE, 22, TRUE, TRUE, 29, TRUE, 0, 3660125, 61),
    Evidence("cert-1", TRUE, 6, "acm:certificate:cert-1", TRUE, 22, TRUE, FALSE, 20, TRUE, 0, 3600250, 60),
    Evidence("cert-1", TRUE, 6, "acm:certificate:cert-1", TRUE, 22, TRUE, TRUE, 20, FALSE, 0, 3600125, 60),
    Evidence("cert-1", TRUE, 6, "acm:certificate:cert-1", TRUE, 22, TRUE, FALSE, 20, FALSE, 0, 3600125, 60),
    Evidence("cert-2", TRUE, 6, "acm:certificate:cert-2", TRUE, 22, TRUE, TRUE, 29, TRUE, 0, 125, -60),
    Evidence("cert-leap", TRUE, 9, "acm:certificate:cert-leap", TRUE, 25, TRUE, FALSE, 20, TRUE, 1, 125, 0),
    Evidence("cert-unknown-expiry", TRUE, 19, "acm:certificate:cert-unknown-expiry", TRUE, 35, FALSE, FALSE, 0, FALSE, 0, 0, 0),
    Evidence("cert-empty-expiry", TRUE, 17, "acm:certificate:cert-empty-expiry", TRUE, 33, TRUE, TRUE, 0, TRUE, 0, 3600125, 60),
    Evidence("cert-upper-tick", TRUE, 15, "acm:certificate:cert-upper-tick", TRUE, 31, TRUE, TRUE, 24, TRUE, 2932896, 86399999, 0),
    UpperOffsetRecord,
    SignedUTCFirstRecord,
    SignedUTCAdverseRecord,
    Year10000Record,
    DatedEpochOffsetRecord,
    Evidence("", FALSE, 0, "acm:certificate:cert-5", TRUE, 22, TRUE, TRUE, 20, TRUE, 0, 3600125, 60),
    Evidence("", FALSE, 0, "acm:certificate:cert-6", TRUE, 22, TRUE, FALSE, 20, TRUE, 0, 3600125, 60),
    Evidence("cert-source-empty", TRUE, 18, "", FALSE, 0, TRUE, TRUE, 20, TRUE, 0, 3600125, 60),
    Evidence("cert-source-oversize", TRUE, 21, "source-over-limit", FALSE, 4097, TRUE, TRUE, 20, TRUE, 0, 3600125, 60),
    Evidence("identity-over-limit", FALSE, 4097, "acm:certificate:identity-over-limit", TRUE, 35, TRUE, TRUE, 20, TRUE, 0, 3600125, 60),
    Evidence("cert-timestamp-oversize", TRUE, 23, "acm:certificate:cert-timestamp-oversize", TRUE, 39, TRUE, TRUE, 257, TRUE, 0, 3600125, 60),
    Evidence("cert-source-max", TRUE, 14, "acm:certificate:maximum-source", TRUE, 4096, TRUE, TRUE, 20, TRUE, 0, 3600125, 60),
    Evidence("cert-identity-max", TRUE, 4096, "acm:certificate:identity-max", TRUE, 31, TRUE, TRUE, 20, TRUE, 0, 3600125, 60),
    Evidence("cert-timestamp-max", TRUE, 18, "acm:certificate:cert-timestamp-max", TRUE, 34, TRUE, TRUE, 256, TRUE, 0, 3600125, 60),
    Evidence("cert-identity-max-unknown", TRUE, 4096, "acm:certificate:identity-max-unknown", TRUE, 40, FALSE, FALSE, 0, FALSE, 0, 0, 0),
    EpochMinusOneRecord,
    EpochZeroRecord,
    RFC3339YearZeroRecord,
    PreRFC3339Record
>>

SingleRecordInputs == {Records[i] : i \in 1..Len(Records)}
RecordValues == SingleRecordInputs
    \cup {MixedUnknownExpiryRecord, TransactionalEpochRecord, TransactionalAbsentRecord,
          TransactionalEmptyRecord, TransactionalInvalidDateRecord, TransactionalRecoveredRecord}
    \cup {TransactionalStagedPrefix[i] : i \in DOMAIN TransactionalStagedPrefix}
    \cup {TiedCalendarForwardBatch[i] : i \in DOMAIN TiedCalendarForwardBatch}
    \cup {UndatedCalendarForwardBatch[i] : i \in DOMAIN UndatedCalendarForwardBatch}
LeapSecondValues == {record \in RecordValues : record.certificate = "cert-leap"}

EmptyRecord == Evidence("", FALSE, 0, "", FALSE, 0, FALSE, FALSE, 0, FALSE, 0, 0, 0)

NoParsed == [kind |-> "none", instant |-> <<0, 0>>]
NoInstant == [present |-> FALSE, value |-> <<0, 0>>]

NoPublication ==
    [present |-> FALSE,
     certificate |-> "",
     source |-> "",
     instant |-> NoInstant,
     calendar |-> "none"]

EvidenceSizesAreConsistent ==
    \A record \in RecordValues:
        /\ ((record.certificate = "") <=> (record.identityBytes = 0))
        /\ ((record.source = "") <=> (record.sourceBytes = 0))
        /\ (record.identityValid <=>
              (record.certificate # "" /\ record.identityBytes > 0 /\ record.identityBytes <= MaxIdentityBytes))
        /\ (record.sourceValid <=>
              (record.source # "" /\ record.sourceBytes > 0 /\ record.sourceBytes <= MaxSourceBytes))
        /\ record.identityBytes \in 0..(MaxIdentityBytes + 1)
        /\ record.sourceBytes \in 0..(MaxSourceBytes + 1)
        /\ record.timestampBytes \in 0..(MaxTimestampBytes + 1)
        /\ FractionalNanos(record) \in 0..999999999
        /\ record.localDay \in (MinRFC3339Day - 1)..(MaxRFC3339Day + 1)
        /\ record.localTickMillis \in 0..(DayMillis - 1)
        /\ record.offsetMinutes \in (-1439)..1439
        /\ (~record.expiryPresent => record.timestampBytes = 0)

ParsedExpiry(record) ==
        IF ~record.expiryPresent THEN [kind |-> "absent", instant |-> <<0, 0>>]
        ELSE IF TimestampUsable(record)
             THEN [kind |-> "parsed", instant |-> UTCExpiry(record)]
             ELSE [kind |-> "invalid", instant |-> <<0, 0>>]

ParsedValues == {ParsedExpiry(record) : record \in RecordValues}

NoRejection == [kind |-> "none"]
BatchAllocationRejection == [kind |-> "allocation"]
CalendarAllocationRejection == [kind |-> "calendar_allocation"]

AllocationRejection(stage) ==
    IF stage = CalendarReserveFailure THEN CalendarAllocationRejection ELSE BatchAllocationRejection

InvalidTimestampRejection == [kind |-> "invalid_timestamp"]
EmptyIdentityRejection == [kind |-> "empty_identity"]
IdentityTooLongRejection == [kind |-> "identity_too_long"]
EmptySourceRejection == [kind |-> "empty_source"]
SourceTooLongRejection == [kind |-> "source_too_long"]
RejectionValues ==
    {NoRejection, BatchAllocationRejection, CalendarAllocationRejection, InvalidTimestampRejection,
     EmptyIdentityRejection, IdentityTooLongRejection, EmptySourceRejection, SourceTooLongRejection}

IdentityRejection(record) ==
    IF record.certificate = "" THEN EmptyIdentityRejection
    ELSE IdentityTooLongRejection

SourceRejection(record) ==
    IF record.source = "" THEN EmptySourceRejection
    ELSE SourceTooLongRejection

Rejection(record, parsed) ==
    IF ~record.sourceValid THEN SourceRejection(record)
    ELSE IF parsed.kind = "invalid" THEN InvalidTimestampRejection
    ELSE IF ~record.identityValid THEN IdentityRejection(record)
    ELSE NoRejection

ExpectedInvalidRFC3339Timestamp(record) ==
    \/ record.timestampBytes \notin 1..MaxTimestampBytes
    \/ ~record.timestampValid
    \/ ~record.precisionOK
    \/ ~TimestampWithinRFC3339Range(record)

ExpectedInvalidTimestamp(record) ==
    \/ ExpectedInvalidRFC3339Timestamp(record)
    \/ ~TimestampMillisRepresentable(record)
    \/ ~CertificateEpochAdmissible(UTCExpiry(record))

ExpectedRejection(record) ==
    IF record.source = "" THEN EmptySourceRejection
    ELSE IF record.sourceBytes > MaxSourceBytes THEN SourceTooLongRejection
    ELSE IF record.expiryPresent /\ ExpectedInvalidTimestamp(record) THEN InvalidTimestampRejection
    ELSE IF record.certificate = "" THEN EmptyIdentityRejection
    ELSE IF record.identityBytes > MaxIdentityBytes THEN IdentityTooLongRejection
    ELSE NoRejection

Outcome(record, parsed) ==
    IF Rejection(record, parsed) # NoRejection THEN "rejected"
    ELSE IF record.expiryPresent THEN "known"
    ELSE "unknown"

ExpectedOutcome(record) ==
    IF ExpectedRejection(record) # NoRejection THEN "rejected"
    ELSE IF record.expiryPresent THEN "known"
    ELSE "unknown"

KnownPublication(record, parsed) ==
    [present |-> TRUE,
     certificate |-> record.certificate,
     source |-> record.source,
     instant |-> [present |-> TRUE, value |-> parsed.instant],
     calendar |-> CalendarForNormalizedDay(parsed.instant[1])]

UndatedPublication(record) ==
    [present |-> TRUE,
     certificate |-> record.certificate,
     source |-> record.source,
     instant |-> NoInstant,
     calendar |-> "unknown_expiry"]

PublishedFor(record, parsed) ==
    IF Outcome(record, parsed) = "known" THEN KnownPublication(record, parsed)
    ELSE IF Outcome(record, parsed) = "unknown" THEN UndatedPublication(record)
    ELSE NoPublication

ExpiryAdmissible(record) ==
    ~record.expiryPresent \/ ~ExpectedInvalidTimestamp(record)

InputsAtLimitAreAccepted ==
    \A record \in RecordValues:
        /\ (record.identityBytes = MaxIdentityBytes
            /\ record.sourceValid
            /\ ExpiryAdmissible(record))
           => /\ record.identityValid
              /\ Outcome(record, ParsedExpiry(record))
                    = (IF record.expiryPresent THEN "known" ELSE "unknown")
              /\ PublishedFor(record, ParsedExpiry(record)).present
              /\ PublishedFor(record, ParsedExpiry(record)).instant.present
                    = record.expiryPresent
        /\ (record.sourceBytes = MaxSourceBytes
            /\ record.identityValid
            /\ ExpiryAdmissible(record))
           => /\ record.sourceValid
              /\ Outcome(record, ParsedExpiry(record))
                    = (IF record.expiryPresent THEN "known" ELSE "unknown")
              /\ PublishedFor(record, ParsedExpiry(record)).present
              /\ PublishedFor(record, ParsedExpiry(record)).instant.present
                    = record.expiryPresent
        /\ (record.expiryPresent
            /\ record.timestampBytes = MaxTimestampBytes
            /\ record.identityValid
            /\ record.sourceValid
            /\ ~ExpectedInvalidTimestamp(record))
           => /\ Outcome(record, ParsedExpiry(record)) = "known"
              /\ PublishedFor(record, ParsedExpiry(record)).present
              /\ PublishedFor(record, ParsedExpiry(record)).instant.present

EpochBoundarySemantics ==
    LET minusOne == ParsedExpiry(EpochMinusOneRecord)
        zero == ParsedExpiry(EpochZeroRecord)
        zeroPublication == PublishedFor(EpochZeroRecord, zero)
    IN  /\ TimestampRFC3339Valid(EpochMinusOneRecord)
        /\ ~CertificateEpochAdmissible(UTCExpiry(EpochMinusOneRecord))
        /\ UTCExpiry(EpochMinusOneRecord) = <<-1, DayMillis - 1>>
        /\ minusOne.kind = "invalid"
        /\ minusOne.instant = <<0, 0>>
        /\ Outcome(EpochMinusOneRecord, minusOne) = "rejected"
        /\ Rejection(EpochMinusOneRecord, minusOne) = InvalidTimestampRejection
        /\ PublishedFor(EpochMinusOneRecord, minusOne) = NoPublication
        /\ zero.kind = "parsed"
        /\ zero.instant = <<0, 0>>
        /\ CertificateEpochAdmissible(UTCExpiry(EpochZeroRecord))
        /\ Outcome(EpochZeroRecord, zero) = "known"
        /\ Rejection(EpochZeroRecord, zero) = NoRejection
        /\ zeroPublication.instant = [present |-> TRUE, value |-> <<0, 0>>]
        /\ zeroPublication.calendar = "dated"

Observation(record, expiry) ==
    [record |-> record,
     parsed |-> expiry,
     outcome |-> Outcome(record, expiry),
     rejection |-> Rejection(record, expiry),
     publication |-> PublishedFor(record, expiry)]

ObservationFor(record) == Observation(record, ParsedExpiry(record))
ObservationValues == {ObservationFor(record) : record \in RecordValues}
PublicationValues == {event.publication : event \in
    {observation \in ObservationValues : observation.rejection = NoRejection}}

RejectedLifecycleRow ==
    [source |-> "", kind |-> "unknown_lifecycle_block", cause |-> "missing_source_id",
     target |-> "runtime:rejected"]

VARIABLES history, batchAttempts, currentRecord, parsed, result, rejection, published,
          committedCalendar, committedRejected, phase, allocationCursor
vars == <<history, batchAttempts, currentRecord, parsed, result, rejection, published,
          committedCalendar, committedRejected, phase, allocationCursor>>

LatestRecord == IF Len(history) = 0 THEN EmptyRecord ELSE history[Len(history)].record

CalendarProjections(dated, undated, rejected) ==
    [dated |-> dated, undated |-> undated, rejected |-> rejected]

CommittedProjections ==
    CalendarProjections(SelectSeq(committedCalendar, LAMBDA row : row.calendar = "dated"),
                        SelectSeq(committedCalendar, LAMBDA row : row.calendar # "dated"),
                        committedRejected)

Init ==
    /\ history = <<>>
    /\ batchAttempts = <<>>
    /\ currentRecord = EmptyRecord
    /\ parsed = NoParsed
    /\ result = "none"
    /\ rejection = NoRejection
    /\ published = <<>>
    /\ committedCalendar = <<>>
    /\ committedRejected = <<>>
    /\ phase = "ready"
    /\ allocationCursor = IdleAllocationCursor

Begin(record) ==
    /\ phase = "ready"
    /\ allocationCursor = IdleAllocationCursor
    /\ Len(history) < MaxHistory
    /\ currentRecord' = record
    /\ parsed' = NoParsed
    /\ result' = "none"
    /\ rejection' = NoRejection
    /\ published' = <<>>
    /\ phase' = "parsing"
    /\ UNCHANGED <<history, batchAttempts, committedCalendar, committedRejected, allocationCursor>>

ParseCurrent ==
    /\ phase = "parsing"
    /\ parsed' = ParsedExpiry(currentRecord)
    /\ phase' = "parsed"
    /\ UNCHANGED <<history, batchAttempts, currentRecord, result, rejection, published,
                   committedCalendar, committedRejected, allocationCursor>>

ConsumeCurrent ==
    LET event == Observation(currentRecord, parsed)
        rows == IF event.publication.present THEN <<event.publication>> ELSE <<>>
    IN /\ phase = "parsed"
       /\ result' = event.outcome
       /\ rejection' = event.rejection
       /\ published' = rows
       /\ committedCalendar' = IF event.rejection = NoRejection THEN rows ELSE committedCalendar
       /\ committedRejected' = IF event.rejection = NoRejection THEN <<>> ELSE committedRejected
       /\ history' = Append(history, event)
       /\ phase' = IF Len(history) + 1 = MaxHistory THEN "stopped" ELSE "ready"
       /\ UNCHANGED <<batchAttempts, currentRecord, parsed, allocationCursor>>

Stutter ==
    /\ phase = "stopped"
    /\ UNCHANGED vars

Advance == ParseCurrent \/ ConsumeCurrent \/ Stutter

ReplayFrom(choices) ==
    \/ Advance
    \/ IF Len(history) < Len(choices)
       THEN \E record \in choices[Len(history) + 1]: Begin(record)
       ELSE FALSE

ReplayNext(certificates) ==
    ReplayFrom([i \in DOMAIN certificates |->
        {record \in SingleRecordInputs : record.certificate = certificates[i]}])

RecordReplayNext(records) ==
    ReplayFrom([i \in DOMAIN records |-> {records[i]}])

HappyReplayNext == ReplayNext(<<"cert-1", "cert-1">>)
ExactReplayNext == RecordReplayNext(<<MidnightOffsetRecord, MidnightOffsetRecord>>)
FractionalMillisecondReplayNext ==
    RecordReplayNext(<<MidnightOffsetRecord, FractionalMillisecondRecord>>)

FailureReplayNext == ReplayNext(<<"cert-1", "cert-1", "cert-1">>)
EdgeReplayNext == ReplayNext(<<"cert-unknown-expiry">>)
SourceReplayNext == ReplayNext(<<"cert-4", "cert-source-empty", "cert-source-oversize">>)
OversizeReplayNext == ReplayNext(<<"cert-4", "identity-over-limit", "cert-source-oversize", "cert-timestamp-oversize">>)
BoundaryReplayNext == ReplayNext(<<"cert-4", "cert-empty-expiry", "cert-unknown-expiry", "cert-upper-tick">>)
UpperOffsetReplayNext == RecordReplayNext(<<DatedEpochOffsetRecord, UpperOffsetRecord>>)
DuplicateSignedUTCNext == RecordReplayNext(<<SignedUTCFirstRecord, SignedUTCFirstRecord>>)
SignedUTCReversalNext == RecordReplayNext(<<SignedUTCFirstRecord, SignedUTCFirstRecord, MidnightOffsetRecord>>)
SignedUTCReversalControlNext == RecordReplayNext(<<SignedUTCFirstRecord, MidnightOffsetRecord>>)
SignedUTCForwardBatch == <<SignedUTCFirstRecord, MidnightOffsetRecord>>
SignedUTCReverseBatch == <<MidnightOffsetRecord, SignedUTCFirstRecord>>
SignedUTCRejectedBatch == <<EpochZeroRecord, SignedUTCAdverseRecord>>
MixedUnknownFirstBatch == <<MixedUnknownExpiryRecord, EpochZeroRecord>>
MixedKnownFirstBatch == <<EpochZeroRecord, MixedUnknownExpiryRecord>>
OrdinaryCalendarBatches ==
    {SignedUTCForwardBatch, SignedUTCReverseBatch, SignedUTCRejectedBatch,
     MixedUnknownFirstBatch, MixedKnownFirstBatch}

TransactionalMixedBatch == <<TransactionalEpochRecord, TransactionalAbsentRecord>>
TransactionalMalformedBatch ==
    TransactionalStagedPrefix \o <<TransactionalEmptyRecord, TransactionalInvalidDateRecord>>
TransactionalLeadingMalformedBatch ==
    <<TransactionalEmptyRecord>> \o TransactionalStagedPrefix \o <<TransactionalInvalidDateRecord>>
TransactionalRecoveryBatch == <<TransactionalRecoveredRecord>>
CalendarBatchInputs == OrdinaryCalendarBatches \cup
    {TransactionalMixedBatch, TransactionalMalformedBatch, TransactionalLeadingMalformedBatch,
     TransactionalStagedPrefix, TransactionalRecoveryBatch,
     TiedCalendarForwardBatch, TiedCalendarReverseBatch} \cup
    {UndatedCalendarReplayInputs[i] : i \in DOMAIN UndatedCalendarReplayInputs}

NoBatchFailureIndex == -1

FirstBatchFailureIndex(input) ==
    LET indices == {i \in DOMAIN input : Rejection(input[i], ParsedExpiry(input[i])) # NoRejection}
    IN IF indices = {} THEN NoBatchFailureIndex
       ELSE (CHOOSE i \in indices : \A j \in indices : i <= j) - 1

BatchAttempt(input, prior, through, failureIndex, withRejectedLifecycle) ==
    [input |-> input, prior |-> prior, through |-> through, failureIndex |-> failureIndex,
     withRejectedLifecycle |-> withRejectedLifecycle, allocationFailure |-> "none"]

AllocationBatchAttempt(input, prior, withRejectedLifecycle, stage) ==
    [BatchAttempt(input, prior, prior, NoBatchFailureIndex, withRejectedLifecycle)
     EXCEPT !.allocationFailure = stage]

CompletedBatchAttempts == {i \in DOMAIN batchAttempts : batchAttempts[i].allocationFailure = "none"}

CurrentAllocationFailure ==
    IF Len(batchAttempts) = 0 \/ phase \notin {"ready", "stopped"} THEN "none"
    ELSE LET last == batchAttempts[Len(batchAttempts)]
         IN IF last.through = Len(history) THEN last.allocationFailure ELSE "none"

PublicationDay(row) == row.instant.value[1]

CalendarSourceRank(source) ==
    CASE source = "other-source" -> 0
      [] source = "same-source" -> 1

CalendarTargetRank(certificate) ==
    CASE certificate = "cert-a" -> 0
      [] certificate = "cert-b" -> 1
      [] certificate = "cert-z" -> 2

CalendarUndatedCauseRank(calendar) ==
    CASE calendar = "unknown_expiry" -> 1
      [] calendar = "unrepresentable_instant" -> 2

CalendarRowBefore(left, right) ==
    LET leftDated == left.calendar = "dated"
        rightDated == right.calendar = "dated"
        leftDay == PublicationDay(left)
        rightDay == PublicationDay(right)
    IN IF leftDated # rightDated THEN leftDated
       ELSE IF leftDated /\ leftDay # rightDay THEN leftDay < rightDay
       ELSE IF left.source # right.source THEN CalendarSourceRank(left.source) < CalendarSourceRank(right.source)
       ELSE IF ~leftDated /\ left.calendar # right.calendar THEN
           CalendarUndatedCauseRank(left.calendar) < CalendarUndatedCauseRank(right.calendar)
       ELSE IF left.certificate # right.certificate THEN
           CalendarTargetRank(left.certificate) < CalendarTargetRank(right.certificate)
       ELSE IF ~leftDated /\ leftDay # rightDay THEN leftDay < rightDay
       ELSE left.instant.value[2] < right.instant.value[2]

OrderedCalendarEvents(events) ==
    LET indices == DOMAIN events
        ranks == [i \in indices |->
            LET row == events[i].publication
            IN 1 + Cardinality({j \in indices :
                IF j < i THEN ~CalendarRowBefore(row, events[j].publication)
                ELSE j > i /\ CalendarRowBefore(events[j].publication, row)})]
    IN [rank \in indices |-> events[CHOOSE i \in indices : ranks[i] = rank]]

BatchEvents(input, failureIndex) ==
    IF failureIndex # NoBatchFailureIndex THEN <<ObservationFor(input[failureIndex + 1])>>
    ELSE LET events == [i \in DOMAIN input |-> ObservationFor(input[i])]
         IN IF Len(input) = 1 THEN events ELSE OrderedCalendarEvents(events)

BatchResult(events) ==
    LET last == events[Len(events)].outcome
    IN IF \E i \in DOMAIN events : events[i].outcome # last THEN "mixed" ELSE last

CommitCalendarBatch(input, withRejectedLifecycle) ==
    /\ phase = "ready"
    /\ LET failureIndex == FirstBatchFailureIndex(input)
           succeeded == failureIndex = NoBatchFailureIndex
           events == BatchEvents(input, failureIndex)
           last == events[Len(events)]
           through == Len(history) + Len(events)
           rows == IF succeeded THEN [i \in DOMAIN events |-> events[i].publication] ELSE <<>>
       IN /\ through <= MaxHistory
          /\ history' = history \o events
          /\ batchAttempts' = Append(batchAttempts,
                 BatchAttempt(input, Len(history), through, failureIndex, withRejectedLifecycle))
          /\ currentRecord' = last.record
          /\ parsed' = last.parsed
          /\ result' = BatchResult(events)
          /\ rejection' = last.rejection
          /\ published' = rows
          /\ committedCalendar' = IF succeeded THEN rows ELSE committedCalendar
          /\ committedRejected' = IF ~succeeded THEN committedRejected
                                  ELSE IF withRejectedLifecycle THEN <<RejectedLifecycleRow>> ELSE <<>>
          /\ phase' = IF through = MaxHistory THEN "stopped" ELSE "ready"

ConsumeCalendarBatch(input, withRejectedLifecycle) ==
    /\ allocationCursor = IdleAllocationCursor
    /\ CommitCalendarBatch(input, withRejectedLifecycle)
    /\ UNCHANGED allocationCursor

RefuseCalendarBatchAllocation(input, stage) ==
    /\ stage # "none"
    /\ stage = AllocationFailureAt(allocationCursor)
    /\ batchAttempts' = Append(batchAttempts, AllocationBatchAttempt(input, Len(history), FALSE, stage))
    /\ allocationCursor' = IdleAllocationCursor
    /\ currentRecord' = EmptyRecord
    /\ parsed' = NoParsed
    /\ result' = "rejected"
    /\ rejection' = AllocationRejection(stage)
    /\ published' = <<>>
    /\ UNCHANGED <<history, committedCalendar, committedRejected, phase>>

AdvanceAllocationCursor(input) ==
    /\ allocationCursor < Len(input)
    /\ IF allocationCursor = BatchReserveCursor THEN Len(input) <= MaxBatchRows
       ELSE LET row == input[allocationCursor + 1]
            IN Rejection(row, ParsedExpiry(row)) = NoRejection
    /\ allocationCursor' = allocationCursor + 1
    /\ UNCHANGED <<history, batchAttempts, currentRecord, parsed, result, rejection, published,
                   committedCalendar, committedRejected, phase>>

TransactionalStart ==
    /\ Len(history) = 0
    /\ ConsumeCalendarBatch(TransactionalMixedBatch, TRUE)

TransactionalCalendarSteps(malformed) ==
    \/ TransactionalStart
    \/ /\ Len(history) = 2
       /\ Len(batchAttempts) = 1
       /\ batchAttempts[1].input = TransactionalMixedBatch
       /\ ConsumeCalendarBatch(malformed, FALSE)
    \/ /\ Len(history) = 3
       /\ Len(batchAttempts) = 2
       /\ batchAttempts[1].input = TransactionalMixedBatch
       /\ batchAttempts[2].input = malformed
       /\ ConsumeCalendarBatch(TransactionalRecoveryBatch, FALSE)

AllocationCalendarSteps(failures) ==
    /\ phase = "ready"
    /\ Len(history) = 2
    /\ Len(batchAttempts) \in 1..(Len(failures) + 1)
    /\ batchAttempts[1] = BatchAttempt(TransactionalMixedBatch, 0, 2, NoBatchFailureIndex, TRUE)
    /\ LET attempt == Len(batchAttempts)
           failure == IF attempt \in DOMAIN failures THEN failures[attempt] ELSE "none"
       IN IF allocationCursor = IdleAllocationCursor
          THEN /\ allocationCursor' = BatchReserveCursor
               /\ UNCHANGED <<history, batchAttempts, currentRecord, parsed, result, rejection, published,
                              committedCalendar, committedRejected, phase>>
          ELSE IF failure # "none" /\ failure = AllocationFailureAt(allocationCursor)
               THEN RefuseCalendarBatchAllocation(TransactionalStagedPrefix, failure)
               ELSE IF allocationCursor = Len(TransactionalStagedPrefix)
                    THEN /\ failure = "none"
                         /\ CommitCalendarBatch(TransactionalStagedPrefix, FALSE)
                         /\ allocationCursor' = IdleAllocationCursor
                    ELSE AdvanceAllocationCursor(TransactionalStagedPrefix)

Next ==
    \/ \E record \in SingleRecordInputs : Begin(record)
    \/ \E input \in OrdinaryCalendarBatches : ConsumeCalendarBatch(input, FALSE)
    \/ \E malformed \in {TransactionalMalformedBatch, TransactionalLeadingMalformedBatch} :
           TransactionalCalendarSteps(malformed)
    \/ AllocationCalendarSteps(AllocationFailureStages)
    \/ Advance

Spec == Init /\ [][Next]_vars

TransactionalCalendarNext == TransactionalCalendarSteps(TransactionalMalformedBatch) \/ Stutter
TransactionalCalendarSpec == Init /\ [][TransactionalCalendarNext]_vars /\ WF_vars(TransactionalCalendarNext)
FirstMalformedCalendarNext == TransactionalCalendarSteps(TransactionalLeadingMalformedBatch) \/ Stutter
AllocationCalendarScenarioNext(failures) == TransactionalStart \/ AllocationCalendarSteps(failures) \/ Stutter
AllocationCalendarNext == AllocationCalendarScenarioNext(AllocationFailureStages)
AllocationCalendarSpec == Init /\ [][AllocationCalendarNext]_vars /\ WF_vars(AllocationCalendarNext)
FirstCompactionCalendarNext == AllocationCalendarScenarioNext(FirstCompactionOnly)
SecondCompactionCalendarNext == AllocationCalendarScenarioNext(SecondCompactionOnly)

SignedUTCForwardBatchWitnessNext == ConsumeCalendarBatch(SignedUTCForwardBatch, FALSE) \/ Advance
SignedUTCReverseBatchWitnessNext == ConsumeCalendarBatch(SignedUTCReverseBatch, FALSE) \/ Advance

MixedCalendarReplayNext ==
    \/ /\ Len(history) = 0
       /\ ConsumeCalendarBatch(MixedUnknownFirstBatch, FALSE)
    \/ /\ Len(history) = 2
       /\ ConsumeCalendarBatch(MixedKnownFirstBatch, FALSE)
    \/ Stutter

MixedCalendarReplaySpec ==
    Init /\ [][MixedCalendarReplayNext]_vars /\ WF_vars(MixedCalendarReplayNext)

TiedCalendarReplayNext ==
    \/ /\ Len(history) = 0
       /\ ConsumeCalendarBatch(TiedCalendarForwardBatch, FALSE)
    \/ /\ Len(history) = MaxBatchRows
       /\ ConsumeCalendarBatch(TiedCalendarReverseBatch, FALSE)
    \/ Stutter

TiedCalendarReplaySpec ==
    Init /\ [][TiedCalendarReplayNext]_vars /\ WF_vars(TiedCalendarReplayNext)

UndatedCalendarReplayNext ==
    \/ LET i == Len(batchAttempts) + 1
       IN IF i \in DOMAIN UndatedCalendarReplayInputs
          THEN ConsumeCalendarBatch(UndatedCalendarReplayInputs[i], FALSE)
          ELSE FALSE
    \/ Stutter

UndatedCalendarReplaySpec ==
    Init /\ [][UndatedCalendarReplayNext]_vars /\ WF_vars(UndatedCalendarReplayNext)

SignedUTCRecoveryNext(input) ==
    \/ /\ Len(history) = 0
       /\ ConsumeCalendarBatch(input, FALSE)
    \/ /\ Len(history) = 2
       /\ ConsumeCalendarBatch(SignedUTCRejectedBatch, FALSE)
    \/ /\ Len(history) = 3
       /\ Begin(DatedEpochOffsetRecord)
    \/ Advance

SignedUTCForwardRecoveryNext == SignedUTCRecoveryNext(SignedUTCForwardBatch)
SignedUTCReverseRecoveryNext == SignedUTCRecoveryNext(SignedUTCReverseBatch)
UpperOffsetRecoveryNext ==
    RecordReplayNext(<<UpperOffsetRecord, UpperOffsetRecord, Year10000Record, UpperOffsetRecord>>)
UpperOffsetNext == RecordReplayNext(<<UpperOffsetRecord>>)
UpperCalendarTickNext == ReplayNext(<<"cert-upper-tick">>)
Year10000Next == RecordReplayNext(<<Year10000Record>>)
EmptyPresentTimestampNext == ReplayNext(<<"cert-empty-expiry">>)

TypeOK ==
    /\ phase \in {"ready", "parsing", "parsed", "stopped"}
    /\ Len(history) <= MaxHistory
    /\ \A i \in DOMAIN history : history[i] \in ObservationValues
    /\ currentRecord \in RecordValues \cup {EmptyRecord}
    /\ parsed \in ParsedValues \cup {NoParsed}
    /\ result \in {"none", "known", "unknown", "mixed", "rejected"}
    /\ ((result = "none") <=>
            (phase \in {"parsing", "parsed"} \/ (Len(history) = 0 /\ Len(batchAttempts) = 0)))
    /\ rejection \in RejectionValues
    /\ (result = "none" => rejection = NoRejection)
    /\ Len(published) <= MaxBatchRows
    /\ \A i \in DOMAIN published : published[i] \in PublicationValues
    /\ Len(committedCalendar) <= MaxBatchRows
    /\ \A i \in DOMAIN committedCalendar : committedCalendar[i] \in PublicationValues
    /\ committedRejected \in {<<>>, <<RejectedLifecycleRow>>}
    /\ allocationCursor \in IdleAllocationCursor..Len(TransactionalStagedPrefix)
    /\ (allocationCursor # IdleAllocationCursor => phase = "ready")
    /\ Len(batchAttempts) <= Len(history) + Len(AllocationFailureStages)
    /\ \A i \in DOMAIN batchAttempts :
        LET attempt == batchAttempts[i]
        IN /\ attempt \in [input : CalendarBatchInputs, prior : 0..MaxHistory,
                            through : 0..MaxHistory, failureIndex : NoBatchFailureIndex..(MaxBatchRows - 1),
                            withRejectedLifecycle : BOOLEAN,
                            allocationFailure : {"none"} \cup AllocationFailureValues]
           /\ IF attempt.allocationFailure # "none"
              THEN /\ attempt.prior = attempt.through
                   /\ attempt.failureIndex = NoBatchFailureIndex
              ELSE attempt.prior < attempt.through
           /\ attempt.through <= Len(history)
           /\ (i > 1 => batchAttempts[i - 1].through <= attempt.prior)
    /\ (phase = "parsing" => /\ currentRecord \in RecordValues
                              /\ parsed = NoParsed)
    /\ (phase = "parsed" => /\ currentRecord \in RecordValues
                             /\ parsed = ParsedExpiry(currentRecord))
    /\ (phase = "stopped" => Len(history) = MaxHistory)
    /\ (Len(history) = MaxHistory => phase = "stopped")

HistoryIntegrity ==
    \A i \in 1..Len(history):
        /\ history[i].parsed = ParsedExpiry(history[i].record)
        /\ history[i].outcome = Outcome(history[i].record, history[i].parsed)
        /\ history[i].rejection = Rejection(history[i].record, history[i].parsed)
        /\ history[i].publication = PublishedFor(history[i].record, history[i].parsed)

AttemptEndingAt(through) ==
    LET matches == {i \in CompletedBatchAttempts : batchAttempts[i].through = through}
    IN IF matches = {} THEN 0 ELSE CHOOSE i \in matches : TRUE

AttemptStart(through) ==
    LET i == AttemptEndingAt(through)
    IN IF i = 0 THEN through ELSE batchAttempts[i].prior + 1

ReturnedBatchFailureIndex ==
    IF result # "rejected" \/ CurrentAllocationFailure # "none" THEN NoBatchFailureIndex
    ELSE LET i == AttemptEndingAt(Len(history))
         IN IF i = 0 THEN NoBatchFailureIndex ELSE batchAttempts[i].failureIndex

HistoryRows(start, through) ==
    [i \in 1..(through - start + 1) |-> history[start + i - 1].publication]

IndependentOutput ==
    IF CurrentAllocationFailure # "none"
    THEN /\ result = "rejected"
         /\ rejection = AllocationRejection(CurrentAllocationFailure)
         /\ published = <<>>
    ELSE IF phase \in {"parsing", "parsed"} \/ Len(history) = 0
    THEN /\ result = "none"
         /\ rejection = NoRejection
         /\ published = <<>>
    ELSE LET last == history[Len(history)]
             start == AttemptStart(Len(history))
             mixed == \E i \in start..Len(history) : history[i].outcome # last.outcome
         IN /\ result = (IF mixed THEN "mixed" ELSE last.outcome)
            /\ rejection = last.rejection
            /\ published = IF last.outcome = "rejected" THEN <<>>
                           ELSE HistoryRows(start, Len(history))

CommittedCalendarMatchesLastSuccess ==
    LET successful == {i \in DOMAIN history : history[i].rejection = NoRejection}
    IN IF successful = {} THEN /\ committedCalendar = <<>>
                               /\ committedRejected = <<>>
       ELSE LET through == CHOOSE i \in successful : \A j \in successful : j <= i
                attemptIndex == AttemptEndingAt(through)
                withRejectedLifecycle == IF attemptIndex = 0 THEN FALSE
                                         ELSE batchAttempts[attemptIndex].withRejectedLifecycle
            IN /\ committedCalendar = HistoryRows(AttemptStart(through), through)
               /\ committedRejected = IF withRejectedLifecycle THEN <<RejectedLifecycleRow>> ELSE <<>>

BatchShouldSucceed(input) ==
    \A i \in DOMAIN input : ExpectedRejection(input[i]) = NoRejection

CalendarBatchConservation ==
    \A i \in CompletedBatchAttempts:
        LET attempt == batchAttempts[i]
            inputs == DOMAIN attempt.input
            rows == (attempt.prior + 1)..attempt.through
        IN BatchShouldSucceed(attempt.input) =>
               /\ attempt.failureIndex = NoBatchFailureIndex
               /\ attempt.through = attempt.prior + Len(attempt.input)
               /\ \A j \in inputs :
                      LET record == attempt.input[j]
                      IN Cardinality({k \in inputs : attempt.input[k] = record})
                         = Cardinality({row \in rows : history[row].record = record})
               /\ \A row \in rows :
                      LET event == history[row]
                      IN /\ event.outcome = ExpectedOutcome(event.record)
                         /\ event.rejection = NoRejection
                         /\ event.publication.present
                         /\ (event.publication.instant.present <=> event.record.expiryPresent)
                         /\ (~event.record.expiryPresent => event.publication.calendar = "unknown_expiry")

CalendarBatchReversalSemantics ==
    \A i \in CompletedBatchAttempts:
        LET attempt == batchAttempts[i]
            first == history[attempt.prior + 1].publication
            last == history[attempt.through].publication
        IN BatchShouldSucceed(attempt.input) =>
               /\ \A j \in (attempt.prior + 1)..(attempt.through - 1) :
                      ~CalendarRowBefore(history[j + 1].publication, history[j].publication)
               /\ (attempt.input \in {SignedUTCForwardBatch, SignedUTCReverseBatch} =>
                       /\ first.calendar = "dated"
                       /\ last.calendar = "dated"
                       /\ PublicationDay(first) < PublicationDay(last))

CalendarBatchRejection ==
    \A i \in CompletedBatchAttempts:
        LET attempt == batchAttempts[i]
            refused == attempt.failureIndex + 1
            event == history[attempt.through]
        IN ~BatchShouldSucceed(attempt.input) =>
               /\ attempt.through = attempt.prior + 1
               /\ refused \in DOMAIN attempt.input
               /\ \A j \in 1..(refused - 1) : ExpectedRejection(attempt.input[j]) = NoRejection
               /\ event.record = attempt.input[refused]
               /\ event.outcome = "rejected"
               /\ event.rejection = ExpectedRejection(attempt.input[refused])
               /\ (event.rejection = InvalidTimestampRejection =>
                       event.parsed = [kind |-> "invalid", instant |-> <<0, 0>>])
               /\ event.publication = NoPublication
               /\ (attempt.through = Len(history) => published = <<>>)

PublicationIsFunctionOfInput ==
    \A i, j \in 1..Len(history):
        history[i].record = history[j].record =>
            /\ history[i].parsed = history[j].parsed
            /\ history[i].outcome = history[j].outcome
            /\ history[i].rejection = history[j].rejection
            /\ history[i].publication = history[j].publication

InstantAgreement ==
    \A i, j \in 1..Len(history):
        /\ history[i].outcome = "known"
        /\ history[j].outcome = "known"
        /\ history[i].record.certificate = history[j].record.certificate
        /\ UTCExpiry(history[i].record) = UTCExpiry(history[j].record)
        => history[i].publication.instant = history[j].publication.instant

ParseFirstTypedRejection ==
    /\ \A i \in 1..Len(history):
           /\ history[i].rejection = ExpectedRejection(history[i].record)
           /\ history[i].outcome = ExpectedOutcome(history[i].record)
    /\ \A i \in 1..Len(history):
           ( /\ history[i].record.sourceValid
             /\ history[i].record.expiryPresent
             /\ ExpectedInvalidTimestamp(history[i].record)
             /\ ~history[i].record.identityValid)
           => history[i].rejection = InvalidTimestampRejection
    /\ (phase \in {"parsing", "parsed"} => rejection = NoRejection)
    /\ (phase \in {"ready", "stopped"} =>
           IF CurrentAllocationFailure # "none" THEN rejection = AllocationRejection(CurrentAllocationFailure)
           ELSE IF Len(history) = 0 THEN rejection = NoRejection
           ELSE rejection = ExpectedRejection(LatestRecord))

TypedRejectionMatchesOutcome ==
    /\ \A i \in 1..Len(history):
           (history[i].outcome = "rejected") <=>
               (history[i].rejection # NoRejection)
    /\ (result = "rejected") <=> (rejection # NoRejection)

AbsenceIsUnknownNotRejected ==
    \A i \in 1..Len(history):
        (/\ history[i].record.identityValid
         /\ history[i].record.sourceValid
         /\ ~history[i].record.expiryPresent)
        => /\ history[i].parsed.kind = "absent"
           /\ history[i].outcome = "unknown"
           /\ history[i].rejection = NoRejection
           /\ history[i].publication.present
           /\ ~history[i].publication.instant.present
           /\ history[i].publication.calendar = "unknown_expiry"

FractionalMillisecondIsRejected ==
    \A i \in 1..Len(history):
        (FractionalNanos(history[i].record) % 1000000 # 0)
        => /\ history[i].record.expiryPresent
           /\ history[i].parsed = [kind |-> "invalid", instant |-> <<0, 0>>]
           /\ history[i].outcome = "rejected"
           /\ history[i].rejection = InvalidTimestampRejection
           /\ history[i].publication = NoPublication

InvalidTimestampIsRejectedWithoutExpiry ==
    \A i \in 1..Len(history):
        ( /\ history[i].record.sourceValid
          /\ history[i].record.expiryPresent
          /\ ExpectedInvalidTimestamp(history[i].record))
        => /\ history[i].outcome = "rejected"
           /\ history[i].rejection = InvalidTimestampRejection
           /\ history[i].publication = NoPublication

LeapSecondIsAdverse ==
    \A record \in LeapSecondValues:
        /\ Outcome(record, ParsedExpiry(record)) = "rejected"
        /\ PublishedFor(record, ParsedExpiry(record)) = NoPublication
OversizedInputsRejectedWithoutPublication ==
    \A i \in 1..Len(history):
        (history[i].record.identityBytes > MaxIdentityBytes
         \/ history[i].record.sourceBytes > MaxSourceBytes
         \/ history[i].record.timestampBytes > MaxTimestampBytes
         \/ (history[i].record.expiryPresent /\ ExpectedInvalidTimestamp(history[i].record)))
        => /\ history[i].outcome = "rejected"
           /\ history[i].rejection = ExpectedRejection(history[i].record)
           /\ history[i].publication = NoPublication
InvalidSourceIsRejectedWithoutPublication ==
    \A i \in 1..Len(history):
        ~history[i].record.sourceValid
        => /\ history[i].outcome = "rejected"
           /\ history[i].rejection = SourceRejection(history[i].record)
           /\ history[i].publication = NoPublication

FailureAfterSuccess ==
    \A i \in 1..(Len(history) - 1):
        (/\ history[i].outcome = "known"
         /\ history[i + 1].outcome = "rejected"
         /\ history[i].record.certificate = history[i + 1].record.certificate
         /\ history[i].record.source = history[i + 1].record.source)
        => /\ history[i + 1].publication = NoPublication
           /\ history[i + 1].publication # history[i].publication

PostSuccessAdverseIsClean ==
    \A i \in 1..(Len(history) - 1):
        (history[i].outcome = "known" /\ history[i + 1].outcome = "rejected")
        => /\ history[i + 1].publication = NoPublication
           /\ ~history[i + 1].publication.present

NoStaleFailure ==
    /\ \A i \in 1..Len(history):
           history[i].outcome = "rejected" => history[i].publication = NoPublication
    /\ (result = "rejected" => published = <<>>)

UnknownExpiryIsNotInvented ==
    /\ \A i \in 1..Len(history):
           history[i].outcome = "unknown" => ~history[i].publication.instant.present
    /\ \A i \in DOMAIN published :
           published[i].calendar = "unknown_expiry" => ~published[i].instant.present

KnownExpiryMatchesEvidence ==
    \A i \in 1..Len(history):
        history[i].outcome = "known" =>
        /\ history[i].publication.present
        /\ history[i].publication.instant.present
        /\ history[i].publication.certificate = history[i].record.certificate
        /\ history[i].publication.source = history[i].record.source

NormalizedDayDeterminesCalendar ==
    \A i \in 1..Len(history):
        history[i].outcome = "known" =>
            history[i].publication.calendar =
                IF UTCExpiry(history[i].record)[1] \in MinCalendarDay..MaxCalendarDay
                THEN "dated" ELSE "unrepresentable_instant"

NormalizedDayRangeClassification ==
    \A day \in {MinCalendarDay - 1, MinCalendarDay,
                 MaxCalendarDay, MaxCalendarDay + 1}:
        (CalendarForNormalizedDay(day) = "dated")
            <=> day \in MinCalendarDay..MaxCalendarDay

CalendarAndRFC3339BoundsAreDistinct ==
    /\ MinCalendarDay = -4371587
    /\ MinRFC3339Day = -719528
    /\ MinCalendarDay < MinRFC3339Day
    /\ MaxCalendarDay = MaxRFC3339Day
    /\ CalendarForNormalizedDay(MinCalendarDay) = "dated"
    /\ CalendarForNormalizedDay(MinCalendarDay - 1) = "unrepresentable_instant"
    /\ CalendarForNormalizedDay(MinRFC3339Day - 1) = "dated"
    /\ ~RFC3339DateRepresentable(MinRFC3339Day - 1)
    /\ RFC3339DateRepresentable(MinRFC3339Day)
    /\ CalendarForNormalizedDay(MinRFC3339Day) = "dated"

RFC3339AndCertificateEpochFloorsAreDistinct ==
    /\ TimestampRFC3339Valid(RFC3339YearZeroRecord)
    /\ ~CertificateEpochAdmissible(UTCExpiry(RFC3339YearZeroRecord))
    /\ CalendarForNormalizedDay(UTCExpiry(RFC3339YearZeroRecord)[1]) = "dated"
    /\ ExpectedInvalidTimestamp(RFC3339YearZeroRecord)
    /\ ParsedExpiry(RFC3339YearZeroRecord).kind = "invalid"
    /\ PublishedFor(RFC3339YearZeroRecord, ParsedExpiry(RFC3339YearZeroRecord)) = NoPublication
    /\ ExpectedInvalidRFC3339Timestamp(PreRFC3339Record)
    /\ ~TimestampRFC3339Valid(PreRFC3339Record)

ExactUTC(record, instant) ==
    LET dayDelta == instant[1] - record.localDay
    IN  /\ dayDelta \in (-1)..1
        /\ instant[2] \in 0..(DayMillis - 1)
        /\ (dayDelta * DayMillis) + instant[2]
              = record.localTickMillis - (record.offsetMinutes * 60000)

UTCNormalizationIsExact ==
    \A i \in DOMAIN history:
        LET event == history[i]
        IN event.outcome = "known" => ExactUTC(event.record, event.publication.instant.value)

UTCOffsetCrossesMidnight ==
    \A i \in 1..Len(history):
        ( /\ history[i].record.localDay = 22374
          /\ history[i].record.localTickMillis = 1800000
          /\ history[i].record.offsetMinutes = 60
          /\ history[i].outcome = "known")
        => history[i].publication.instant.value = <<22373, 84600000>>

RejectedHasNoInstant ==
    \A i \in 1..Len(history):
        history[i].outcome = "rejected" =>
            /\ ~history[i].publication.present
            /\ ~history[i].publication.instant.present

NoPartialPublication ==
    /\ (phase \in {"parsing", "parsed"} =>
            /\ result = "none"
            /\ rejection = NoRejection)
    /\ IF result \in {"none", "rejected"} THEN published = <<>>
       ELSE LET start == AttemptStart(Len(history))
            IN /\ Len(published) = Len(history) - start + 1
               /\ \A i \in DOMAIN published :
                      LET row == published[i]
                          record == history[start + i - 1].record
                      IN /\ row.present
                         /\ row.certificate # ""
                         /\ row.source # ""
                         /\ row.certificate = record.certificate
                         /\ row.source = record.source
                         /\ (row.instant.present <=> record.expiryPresent)

CalendarRejectionIsAtomic ==
    [][result' = "rejected" =>
           /\ published' = <<>>
           /\ UNCHANGED <<committedCalendar, committedRejected>>]_vars

CalendarBatchAllocationIsAtomic ==
    [][rejection' \in {BatchAllocationRejection, CalendarAllocationRejection} =>
           UNCHANGED <<history, committedCalendar, committedRejected>>]_vars

AllocationStagesAreExact ==
    [][IF Len(batchAttempts') = Len(batchAttempts)
       THEN /\ allocationCursor' = allocationCursor + 1
            /\ UNCHANGED <<history, currentRecord, parsed, result, rejection, published,
                           committedCalendar, committedRejected, phase>>
       ELSE /\ Len(batchAttempts') = Len(batchAttempts) + 1
            /\ allocationCursor' = IdleAllocationCursor
            /\ IF Len(batchAttempts) = 0 THEN allocationCursor = IdleAllocationCursor
               ELSE LET attempt == batchAttempts'[Len(batchAttempts')]
                    IN CASE attempt.allocationFailure = BatchReserveFailure ->
                                allocationCursor = BatchReserveCursor /\ rejection' = BatchAllocationRejection
                         [] attempt.allocationFailure = FirstRowCompactionFailure ->
                                allocationCursor = 0 /\ rejection' = BatchAllocationRejection
                         [] attempt.allocationFailure = SecondRowCompactionFailure ->
                                allocationCursor = 1 /\ rejection' = BatchAllocationRejection
                         [] attempt.allocationFailure = CalendarReserveFailure ->
                                allocationCursor = Len(attempt.input) /\ rejection' = CalendarAllocationRejection
                         [] attempt.allocationFailure = "none" ->
                                allocationCursor = Len(attempt.input) /\ rejection' = NoRejection
                         [] OTHER -> FALSE]_vars

Terminal ==
    /\ Len(history) <= MaxHistory
    /\ (phase = "stopped" <=> Len(history) = MaxHistory)

SameArtifact(a, b) ==
    /\ a.record.certificate = b.record.certificate
    /\ a.record.source = b.record.source

RepeatSuccess(events, i) ==
    /\ events[i].outcome = "known"
    /\ events[i + 1].outcome = "known"
    /\ SameArtifact(events[i], events[i + 1])
    /\ UTCExpiry(events[i].record) = UTCExpiry(events[i + 1].record)
    /\ events[i].publication.instant.present
    /\ events[i + 1].publication.instant.present

RepeatSuccessAgreement ==
    \A i \in 1..(Len(history) - 1):
        RepeatSuccess(history, i)
        => /\ history[i].publication = history[i + 1].publication
           /\ history[i].outcome = history[i + 1].outcome

RepeatedSuccessThenAdverse(events, i) ==
    /\ RepeatSuccess(events, i)
    /\ events[i].publication = events[i + 1].publication
    /\ events[i].rejection = NoRejection
    /\ events[i + 1].rejection = NoRejection
    /\ SameArtifact(events[i], events[i + 2])
    /\ events[i + 2].outcome = "rejected"
    /\ events[i + 2].publication = NoPublication

EdgeIsAbsentExpiryBoundary ==
    \A i \in 1..Len(history):
        history[i].outcome = "unknown" =>
        /\ history[i].record.expiryPresent = FALSE
        /\ history[i].record.identityValid
        /\ history[i].record.sourceValid
        /\ history[i].publication.present
        /\ ~history[i].publication.instant.present
        /\ history[i].publication.certificate # ""
        /\ history[i].publication.certificate = history[i].record.certificate
        /\ history[i].publication.source = history[i].record.source

HappyWitness ==
    /\ Len(history) = 2
    /\ history[1].rejection = NoRejection
    /\ history[2].rejection = NoRejection
    /\ RepeatSuccess(history, 1)
    /\ history[1].record.offsetMinutes # history[2].record.offsetMinutes
    /\ history[1].parsed.kind = "parsed"
    /\ history[1].parsed.instant = history[1].publication.instant.value
    /\ history[1].publication = history[2].publication
    /\ history[1].publication.instant.present
    /\ history[1].publication.calendar = "dated"
    /\ history[1].record.localDay = 22374
    /\ history[1].publication.instant.value = <<22373, 84600000>>
    /\ result = "known"
    /\ published = <<history[2].publication>>
    /\ CommittedProjections = CalendarProjections(<<history[1].publication>>, <<>>, <<>>)

ExactReplayWitness ==
    /\ Len(history) = 2
    /\ history[1].record = MidnightOffsetRecord
    /\ history[1].parsed = [kind |-> "parsed", instant |-> <<22373, 84600000>>]
    /\ history[1].outcome = "known"
    /\ history[1].rejection = NoRejection
    /\ history[1].publication.present
    /\ history[1].publication.instant = [present |-> TRUE, value |-> <<22373, 84600000>>]
    /\ history[1].publication.calendar = "dated"
    /\ history[2] = history[1]
    /\ result = "known"
    /\ published = <<history[2].publication>>
    /\ CommittedProjections = CalendarProjections(<<history[1].publication>>, <<>>, <<>>)

NotReachedExactReplay == ~ExactReplayWitness

FailureWitness ==
    /\ Len(history) = 3
    /\ RepeatedSuccessThenAdverse(history, 1)
    /\ history[1].publication.instant = history[2].publication.instant
    /\ history[1].publication.instant.value # <<0, 0>>
    /\ history[3].parsed.kind = "invalid"
    /\ history[3].parsed.instant = <<0, 0>>
    /\ history[3].rejection = InvalidTimestampRejection
    /\ result = "rejected"
    /\ rejection = InvalidTimestampRejection
    /\ published = <<>>
    /\ CommittedProjections = CalendarProjections(<<history[2].publication>>, <<>>, <<>>)

FractionalMillisecondReplayWitness ==
    /\ Len(history) = 2
    /\ history[1].record = MidnightOffsetRecord
    /\ history[1].record.offsetMinutes = 60
    /\ history[1].parsed = [kind |-> "parsed", instant |-> <<22373, 84600000>>]
    /\ history[1].outcome = "known"
    /\ history[1].parsed.instant = history[1].publication.instant.value
    /\ history[1].publication.instant.value = <<22373, 84600000>>
    /\ history[2].record = FractionalMillisecondRecord
    /\ history[2].record.offsetMinutes = 60
    /\ history[2].record.timestampValid
    /\ history[2].record.timestampBytes = 32
    /\ history[2].record.precisionOK
    /\ history[2].record.localTickMillis = 1800000
    /\ FractionalNanos(history[2].record) = 125000
    /\ ~TimestampMillisRepresentable(history[2].record)
    /\ history[2].parsed = [kind |-> "invalid", instant |-> <<0, 0>>]
    /\ history[2].parsed = ParsedExpiry(history[2].record)
    /\ history[2].outcome = "rejected"
    /\ history[2].rejection = InvalidTimestampRejection
    /\ history[2].publication = NoPublication
    /\ result = "rejected"
    /\ rejection = InvalidTimestampRejection
    /\ published = <<>>

EdgeWitness ==
    /\ Len(history) = 1
    /\ history[1].record.expiryPresent = FALSE
    /\ history[1].record.identityValid
    /\ history[1].record.certificate # ""
    /\ history[1].record.sourceValid
    /\ history[1].record.source # ""
    /\ history[1].parsed.kind = "absent"
    /\ history[1].parsed.instant = <<0, 0>>
    /\ history[1].outcome = "unknown"
    /\ history[1].rejection = NoRejection
    /\ result = "unknown"
    /\ history[1].publication.present
    /\ ~history[1].publication.instant.present
    /\ history[1].publication.calendar = "unknown_expiry"
    /\ history[1].publication.certificate = history[1].record.certificate
    /\ history[1].publication.source = history[1].record.source
    /\ published = <<history[1].publication>>
    /\ CommittedProjections = CalendarProjections(<<>>, <<history[1].publication>>, <<>>)

EmptyPresentTimestampIsInvalid ==
    \A i \in 1..Len(history):
        (/\ history[i].record.expiryPresent
         /\ history[i].record.identityValid
         /\ history[i].record.sourceValid
         /\ history[i].record.timestampBytes = 0)
        => /\ history[i].parsed.kind = "invalid"
           /\ history[i].outcome = "rejected"
           /\ history[i].rejection = InvalidTimestampRejection
           /\ history[i].publication = NoPublication

EmptyPresentTimestampWitness ==
    /\ Len(history) = 1
    /\ history[1].record.expiryPresent
    /\ history[1].record.timestampBytes = 0
    /\ history[1].parsed.kind = "invalid"
    /\ result = "rejected"
    /\ rejection = InvalidTimestampRejection
    /\ published = <<>>

UpperCalendarTickIsAccepted ==
    \A i \in 1..Len(history):
        history[i].record.certificate = "cert-upper-tick"
        => /\ history[i].record.localDay = MaxCalendarDay
           /\ history[i].record.localTickMillis = DayMillis - 1
           /\ history[i].outcome = "known"
           /\ history[i].publication.instant.present
           /\ history[i].publication.instant.value = <<MaxCalendarDay, DayMillis - 1>>
           /\ history[i].publication.calendar = "dated"

UpperCalendarTickWitness ==
    /\ Len(history) = 1
    /\ history[1].record.certificate = "cert-upper-tick"
    /\ history[1].parsed.kind = "parsed"
    /\ result = "known"
    /\ Len(published) = 1
    /\ published[1].instant = [present |-> TRUE, value |-> <<MaxCalendarDay, DayMillis - 1>>]
    /\ published[1].calendar = "dated"

Year10000Rejection(event) ==
    /\ event.record.localDay = MaxCalendarDay + 1
    /\ event.parsed = [kind |-> "invalid", instant |-> <<0, 0>>]
    /\ event.outcome = "rejected"
    /\ event.rejection = InvalidTimestampRejection
    /\ event.publication = NoPublication

Year10000IsRejected ==
    \A i \in DOMAIN history:
        history[i].record = Year10000Record => Year10000Rejection(history[i])

Year10000Witness ==
    /\ Len(history) = 1
    /\ history[1].record = Year10000Record
    /\ Year10000Rejection(history[1])

UpperOffsetAcceptance(event) ==
    LET instant == <<MaxCalendarDay + 1, 0>>
    IN  /\ event.record.localDay = MaxCalendarDay
        /\ event.record.localTickMillis = 82800000
        /\ event.record.offsetMinutes = -60
        /\ event.parsed = [kind |-> "parsed", instant |-> instant]
        /\ event.outcome = "known"
        /\ event.rejection = NoRejection
        /\ event.publication = [present |-> TRUE,
                                certificate |-> event.record.certificate,
                                source |-> event.record.source,
                                instant |-> [present |-> TRUE, value |-> instant],
                                calendar |-> "unrepresentable_instant"]

UpperOffsetWitness ==
    /\ Len(history) = 1
    /\ history[1].record = UpperOffsetRecord
    /\ UpperOffsetAcceptance(history[1])

NotReachedUpperOffset == ~UpperOffsetWitness

UpperOffsetCrossesCalendarBoundary ==
    \A i \in DOMAIN history:
        history[i].record = UpperOffsetRecord => UpperOffsetAcceptance(history[i])

UpperOffsetAccepted ==
    /\ TimestampUsable(UpperOffsetRecord)
    /\ UTCExpiry(UpperOffsetRecord) = <<MaxCalendarDay + 1, 0>>

NotReachedYear10000 == ~Year10000Witness

UpperOffsetReplayWitness ==
    /\ Len(history) = 2
    /\ history[1].record = DatedEpochOffsetRecord
    /\ history[1].outcome = "known"
    /\ history[1].publication.instant.present
    /\ history[1].publication.instant.value = <<0, 125>>
    /\ history[1].publication.calendar = "dated"
    /\ history[2].record = UpperOffsetRecord
    /\ UpperOffsetAcceptance(history[2])
    /\ published = <<history[2].publication>>

DuplicateSignedUTCWitness ==
    /\ Len(history) = 2
    /\ history[1].record = SignedUTCFirstRecord
    /\ history[2] = history[1]
    /\ history[1].parsed = [kind |-> "parsed", instant |-> <<22374, 3600000>>]
    /\ history[1].outcome = "known"
    /\ history[1].publication = history[2].publication
    /\ history[1].publication.instant.value = <<22374, 3600000>>
    /\ history[1].publication.calendar = "dated"
    /\ result = "known"
    /\ published = <<history[2].publication>>

ExpectedKnownRow(record, instant, classification) ==
    [present |-> TRUE,
     certificate |-> record.certificate,
     source |-> record.source,
     instant |-> [present |-> TRUE, value |-> instant],
     calendar |-> classification]

ExpectedDatedRow(record, instant) == ExpectedKnownRow(record, instant, "dated")

SignedUTCExpectedRows ==
    <<ExpectedDatedRow(MidnightOffsetRecord, <<22373, 84600000>>),
      ExpectedDatedRow(SignedUTCFirstRecord, <<22374, 3600000>>)>>

SignedUTCBatchWitness(input) ==
    /\ Len(history) = 2
    /\ batchAttempts = <<BatchAttempt(input, 0, 2, NoBatchFailureIndex, FALSE)>>
    /\ result = "known"
    /\ rejection = NoRejection
    /\ published = SignedUTCExpectedRows
    /\ committedCalendar = SignedUTCExpectedRows

SignedUTCForwardBatchWitness == SignedUTCBatchWitness(SignedUTCForwardBatch)
SignedUTCReverseBatchWitness == SignedUTCBatchWitness(SignedUTCReverseBatch)

MixedCalendarProjection ==
    LET dated == ExpectedDatedRow(EpochZeroRecord, <<0, 0>>)
        undated == [present |-> TRUE, certificate |-> MixedUnknownExpiryRecord.certificate,
                    source |-> MixedUnknownExpiryRecord.source,
                    instant |-> NoInstant, calendar |-> "unknown_expiry"]
    IN /\ result = "mixed"
       /\ rejection = NoRejection
       /\ published = <<dated, undated>>
       /\ CommittedProjections = CalendarProjections(<<dated>>, <<undated>>, <<>>)

EventuallyMixedCalendarFirstProjection ==
    <>(/\ Len(history) = 2
       /\ batchAttempts = <<BatchAttempt(MixedUnknownFirstBatch, 0, 2, NoBatchFailureIndex, FALSE)>>
       /\ MixedCalendarProjection)

EventuallyMixedCalendarReplayProjection ==
    <>(/\ Len(history) = 4
       /\ batchAttempts = <<BatchAttempt(MixedUnknownFirstBatch, 0, 2, NoBatchFailureIndex, FALSE),
                            BatchAttempt(MixedKnownFirstBatch, 2, 4, NoBatchFailureIndex, FALSE)>>
       /\ MixedCalendarProjection)

TiedCalendarExpectedRows ==
    <<ExpectedDatedRow(TiedCalendarSourceRecord, <<22374, 84600000>>),
      ExpectedDatedRow(TiedCalendarEarlyRecord, <<22374, 43200125>>),
      ExpectedDatedRow(TiedCalendarLateRecord, <<22374, 43200126>>),
      ExpectedDatedRow(TiedCalendarTargetRecord, <<22374, 43200125>>)>>

TiedCalendarProjection ==
    /\ result = "known"
    /\ rejection = NoRejection
    /\ published = TiedCalendarExpectedRows
    /\ CommittedProjections = CalendarProjections(TiedCalendarExpectedRows, <<>>, <<>>)

TiedCalendarFirstAttempt == BatchAttempt(TiedCalendarForwardBatch, 0, MaxBatchRows, NoBatchFailureIndex, FALSE)

EventuallyTiedCalendarFirstProjection ==
    <>(/\ batchAttempts = <<TiedCalendarFirstAttempt>>
       /\ TiedCalendarProjection)

EventuallyTiedCalendarReplayProjection ==
    <>(/\ batchAttempts = <<TiedCalendarFirstAttempt,
                           BatchAttempt(TiedCalendarReverseBatch, MaxBatchRows, 2 * MaxBatchRows,
                                        NoBatchFailureIndex, FALSE)>>
       /\ TiedCalendarProjection)

UndatedShiftedEarlyRow ==
    ExpectedKnownRow(UndatedShiftedEarlyRecord, <<MaxCalendarDay + 1, 0>>, "unrepresentable_instant")
UndatedShiftedMiddleRow ==
    ExpectedKnownRow(UndatedShiftedMiddleRecord, <<MaxCalendarDay + 1, 60000>>, "unrepresentable_instant")
UndatedShiftedLateRow ==
    ExpectedKnownRow(UndatedShiftedLateRecord, <<MaxCalendarDay + 1, 1800000>>, "unrepresentable_instant")
UndatedUnknownRow ==
    [present |-> TRUE, certificate |-> UndatedUnknownRecord.certificate,
     source |-> UndatedUnknownRecord.source,
     instant |-> [present |-> FALSE, value |-> <<0, 0>>], calendar |-> "unknown_expiry"]

UndatedCalendarRows ==
    <<UndatedUnknownRow, UndatedShiftedMiddleRow, UndatedShiftedLateRow, UndatedShiftedEarlyRow>>

UndatedCalendarProjection(i) ==
    /\ Len(batchAttempts) = i
    /\ result = "mixed"
    /\ rejection = NoRejection
    /\ published = UndatedCalendarRows
    /\ CommittedProjections = CalendarProjections(<<>>, UndatedCalendarRows, <<>>)

UndatedCalendarReplayIsExact ==
    \A i \in DOMAIN batchAttempts:
        LET width == Len(UndatedCalendarForwardBatch)
            through == width * i
            prior == through - width
        IN /\ batchAttempts[i] =
                  BatchAttempt(UndatedCalendarReplayInputs[i], prior, through, NoBatchFailureIndex, FALSE)
           /\ HistoryRows(prior + 1, through) = UndatedCalendarRows
           /\ (i = Len(batchAttempts) => UndatedCalendarProjection(i))

EventuallyUndatedCalendarReplay ==
    /\ <>UndatedCalendarProjection(1)
    /\ <>UndatedCalendarProjection(2)

TransactionalDatedRow == ExpectedDatedRow(TransactionalEpochRecord, <<0, 0>>)
TransactionalUndatedRow ==
    [present |-> TRUE, certificate |-> TransactionalAbsentRecord.certificate,
     source |-> TransactionalAbsentRecord.source,
     instant |-> NoInstant, calendar |-> "unknown_expiry"]

TransactionalMixedRows == <<TransactionalDatedRow, TransactionalUndatedRow>>
TransactionalRecoveredRows == <<ExpectedDatedRow(TransactionalRecoveredRecord, <<1, 0>>)>>

TransactionalMixedSnapshot ==
    CommittedProjections = CalendarProjections(<<TransactionalDatedRow>>, <<TransactionalUndatedRow>>,
                                               <<RejectedLifecycleRow>>)

TransactionalInitialAttempt == BatchAttempt(TransactionalMixedBatch, 0, 2, NoBatchFailureIndex, TRUE)

TransactionalCommitWitness ==
    /\ Len(history) = 2
    /\ batchAttempts = <<TransactionalInitialAttempt>>
    /\ result = "mixed"
    /\ rejection = NoRejection
    /\ ReturnedBatchFailureIndex = NoBatchFailureIndex
    /\ published = TransactionalMixedRows
    /\ TransactionalMixedSnapshot

TransactionalRefusalWitness(input, index) ==
    /\ Len(history) = 3
    /\ batchAttempts = <<TransactionalInitialAttempt, BatchAttempt(input, 2, 3, index, FALSE)>>
    /\ result = "rejected"
    /\ ReturnedBatchFailureIndex = index
    /\ rejection = InvalidTimestampRejection
    /\ history[3].record = TransactionalEmptyRecord
    /\ history[3].parsed = [kind |-> "invalid", instant |-> <<0, 0>>]
    /\ history[3].publication = NoPublication
    /\ published = <<>>
    /\ TransactionalMixedSnapshot

TransactionalRollbackIsExact ==
    Len(batchAttempts) = 2 => TransactionalRefusalWitness(TransactionalMalformedBatch, 2)

TransactionalRecoveryWitness ==
    /\ Len(history) = 4
    /\ batchAttempts = <<TransactionalInitialAttempt,
                         BatchAttempt(TransactionalMalformedBatch, 2, 3, 2, FALSE),
                         BatchAttempt(TransactionalRecoveryBatch, 3, 4, NoBatchFailureIndex, FALSE)>>
    /\ result = "known"
    /\ rejection = NoRejection
    /\ ReturnedBatchFailureIndex = NoBatchFailureIndex
    /\ published = TransactionalRecoveredRows
    /\ CommittedProjections = CalendarProjections(TransactionalRecoveredRows, <<>>, <<>>)

EventuallyTransactionalCommit == <>TransactionalCommitWitness
EventuallyTransactionalRefusal == <>TransactionalRefusalWitness(TransactionalMalformedBatch, 2)
EventuallyTransactionalRecovery == <>TransactionalRecoveryWitness
NotReachedFirstMalformedCalendar == ~TransactionalRefusalWitness(TransactionalLeadingMalformedBatch, 0)

AllocationRefusedAttempts(failures) ==
    <<TransactionalInitialAttempt>> \o
    [i \in DOMAIN failures |-> AllocationBatchAttempt(TransactionalStagedPrefix, 2, FALSE, failures[i])]

AllocationCalendarRefusalWitness(failures, i) ==
    /\ Len(history) = 2
    /\ batchAttempts = SubSeq(AllocationRefusedAttempts(failures), 1, i + 1)
    /\ result = "rejected"
    /\ rejection = AllocationRejection(failures[i])
    /\ ReturnedBatchFailureIndex = NoBatchFailureIndex
    /\ currentRecord = EmptyRecord
    /\ parsed = NoParsed
    /\ published = <<>>
    /\ TransactionalMixedSnapshot

AllocationCalendarRecoveryWitness(failures) ==
    LET dated == ExpectedDatedRow(TransactionalStagedKnownRecord, <<22375, 43200000>>)
        undated == [present |-> TRUE, certificate |-> TransactionalStagedUnknownRecord.certificate,
                    source |-> TransactionalStagedUnknownRecord.source,
                    instant |-> NoInstant, calendar |-> "unknown_expiry"]
    IN /\ Len(history) = 4
       /\ batchAttempts = Append(AllocationRefusedAttempts(failures),
                                 BatchAttempt(TransactionalStagedPrefix, 2, 4, NoBatchFailureIndex, FALSE))
       /\ allocationCursor = IdleAllocationCursor
       /\ result = "mixed"
       /\ rejection = NoRejection
       /\ ReturnedBatchFailureIndex = NoBatchFailureIndex
       /\ published = <<dated, undated>>
       /\ CommittedProjections = CalendarProjections(<<dated>>, <<undated>>, <<>>)

AllocationCalendarRollbackIsExactFor(failures) ==
    LET count == Len(batchAttempts)
    IN CASE count = 0 -> TRUE
          [] count = 1 -> TransactionalCommitWitness
          [] count <= Len(failures) + 1 -> AllocationCalendarRefusalWitness(failures, count - 1)
          [] OTHER -> AllocationCalendarRecoveryWitness(failures)

AllocationCalendarRollbackIsExact == AllocationCalendarRollbackIsExactFor(AllocationFailureStages)
FirstCompactionRollbackIsExact == AllocationCalendarRollbackIsExactFor(FirstCompactionOnly)
SecondCompactionRollbackIsExact == AllocationCalendarRollbackIsExactFor(SecondCompactionOnly)

EventuallyAllocationCalendarRefusal ==
    \A i \in DOMAIN AllocationFailureStages :
        <>(/\ allocationCursor = IdleAllocationCursor
           /\ AllocationCalendarRefusalWitness(AllocationFailureStages, i))
EventuallyAllocationCalendarRecovery == <>AllocationCalendarRecoveryWitness(AllocationFailureStages)

NotReachedFirstCompactionRecovery == ~AllocationCalendarRecoveryWitness(FirstCompactionOnly)
NotReachedSecondCompactionRecovery == ~AllocationCalendarRecoveryWitness(SecondCompactionOnly)

SignedUTCReversalControlWitness ==
    /\ Len(history) = 2
    /\ history[1].record = SignedUTCFirstRecord
    /\ history[2].record = MidnightOffsetRecord
    /\ history[1].record.localDay = history[2].record.localDay
    /\ history[1].record.localTickMillis < history[2].record.localTickMillis
    /\ history[1].record.offsetMinutes = -60
    /\ UTCExpiry(history[1].record) = <<22374, 3600000>>
    /\ history[2].record.offsetMinutes = 60
    /\ UTCExpiry(history[2].record) = <<22373, 84600000>>
    /\ (UTCExpiry(history[1].record)[1] > UTCExpiry(history[2].record)[1]
        \/ (UTCExpiry(history[1].record)[1] = UTCExpiry(history[2].record)[1]
            /\ UTCExpiry(history[1].record)[2] > UTCExpiry(history[2].record)[2]))
    /\ history[1].outcome = "known"
    /\ history[2].outcome = "known"
    /\ result = "known"
    /\ published = <<history[2].publication>>

SignedUTCReversalWitness ==
    /\ Len(history) = 3
    /\ history[1].record = SignedUTCFirstRecord
    /\ history[2] = history[1]
    /\ history[1].publication = history[2].publication
    /\ history[1].publication.instant.value = <<22374, 3600000>>
    /\ history[1].record.localDay = history[3].record.localDay
    /\ history[1].record.localTickMillis < history[3].record.localTickMillis
    /\ history[1].record.offsetMinutes = -60
    /\ UTCExpiry(history[1].record) = <<22374, 3600000>>
    /\ history[1].parsed = [kind |-> "parsed", instant |-> <<22374, 3600000>>]
    /\ history[1].outcome = "known"
    /\ history[1].publication.calendar = "dated"
    /\ history[3].record = MidnightOffsetRecord
    /\ history[3].record.offsetMinutes = 60
    /\ UTCExpiry(history[3].record) = <<22373, 84600000>>
    /\ (UTCExpiry(history[1].record)[1] > UTCExpiry(history[3].record)[1]
        \/ (UTCExpiry(history[1].record)[1] = UTCExpiry(history[3].record)[1]
            /\ UTCExpiry(history[1].record)[2] > UTCExpiry(history[3].record)[2]))
    /\ history[3].parsed = [kind |-> "parsed", instant |-> <<22373, 84600000>>]
    /\ history[3].outcome = "known"
    /\ history[3].publication.instant.value = <<22373, 84600000>>
    /\ history[3].publication.calendar = "dated"
    /\ result = "known"
    /\ published = <<history[3].publication>>

SignedUTCRecoveryAttempts(input) ==
    <<BatchAttempt(input, 0, 2, NoBatchFailureIndex, FALSE),
      BatchAttempt(SignedUTCRejectedBatch, 2, 3, 1, FALSE)>>

SignedUTCForwardRollbackWitness ==
    /\ Len(history) = 3
    /\ batchAttempts = SignedUTCRecoveryAttempts(SignedUTCForwardBatch)
    /\ result = "rejected"
    /\ ReturnedBatchFailureIndex = 1
    /\ rejection = InvalidTimestampRejection
    /\ published = <<>>
    /\ committedCalendar = SignedUTCExpectedRows

SignedUTCRecoveryWitness(input) ==
    LET rows == <<ExpectedDatedRow(DatedEpochOffsetRecord, <<0, 125>>)>>
    IN /\ Len(history) = 4
       /\ batchAttempts = SignedUTCRecoveryAttempts(input)
       /\ <<history[1].publication, history[2].publication>> = SignedUTCExpectedRows
       /\ history[3].record = SignedUTCAdverseRecord
       /\ history[3].outcome = "rejected"
       /\ history[3].rejection = InvalidTimestampRejection
       /\ history[3].publication = NoPublication
       /\ history[4].record = DatedEpochOffsetRecord
       /\ result = "known"
       /\ ReturnedBatchFailureIndex = NoBatchFailureIndex
       /\ rejection = NoRejection
       /\ published = rows
       /\ committedCalendar = rows

SignedUTCForwardRecoveryWitness == SignedUTCRecoveryWitness(SignedUTCForwardBatch)
SignedUTCReverseRecoveryWitness == SignedUTCRecoveryWitness(SignedUTCReverseBatch)

UpperOffsetRecoveryWitness ==
    /\ Len(history) = 4
    /\ history[1].record = UpperOffsetRecord
    /\ UpperOffsetAcceptance(history[1])
    /\ history[2] = history[1]
    /\ history[3].record = Year10000Record
    /\ Year10000Rejection(history[3])
    /\ history[4] = history[1]
    /\ result = "known"
    /\ rejection = NoRejection
    /\ published = <<history[4].publication>>

NotReachedUpperOffsetReplay == ~UpperOffsetReplayWitness
NotReachedDuplicateSignedUTC == ~DuplicateSignedUTCWitness
NotReachedSignedUTCReversal == ~SignedUTCReversalWitness
NotReachedSignedUTCReversalControl == ~SignedUTCReversalControlWitness
NotReachedSignedUTCForwardBatch == ~SignedUTCForwardBatchWitness
NotReachedSignedUTCReverseBatch == ~SignedUTCReverseBatchWitness
NotReachedSignedUTCForwardRollback == ~SignedUTCForwardRollbackWitness
NotReachedSignedUTCForwardRecovery == ~SignedUTCForwardRecoveryWitness
NotReachedSignedUTCReverseRecovery == ~SignedUTCReverseRecoveryWitness
NotReachedUpperOffsetRecovery == ~UpperOffsetRecoveryWitness


NotReachedUpperCalendarTick == ~UpperCalendarTickWitness

SourceWitness ==
    /\ Len(history) = 3
    /\ history[1].outcome = "known"
    /\ history[1].publication.instant.present
    /\ history[2].record.source = ""
    /\ history[2].rejection = EmptySourceRejection
    /\ history[3].record.sourceBytes = MaxSourceBytes + 1
    /\ history[3].rejection = SourceTooLongRejection
    /\ \A i \in 2..3:
           /\ history[i].record.expiryPresent
           /\ history[i].record.identityValid
           /\ history[i].record.sourceValid = FALSE
           /\ history[i].outcome = "rejected"
           /\ history[i].publication = NoPublication
    /\ result = "rejected"
    /\ published = <<>>

OversizeWitness ==
    /\ Len(history) = 4
    /\ history[1].outcome = "known"
    /\ history[1].publication.instant.present
    /\ history[2].record.identityBytes = MaxIdentityBytes + 1
    /\ history[2].rejection = IdentityTooLongRejection
    /\ history[3].record.sourceBytes = MaxSourceBytes + 1
    /\ history[3].rejection = SourceTooLongRejection
    /\ history[4].record.timestampBytes = MaxTimestampBytes + 1
    /\ history[4].rejection = InvalidTimestampRejection
    /\ \A i \in 2..4:
           /\ history[i].outcome = "rejected"
           /\ history[i].publication = NoPublication
    /\ result = "rejected"
    /\ published = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedFractionalMillisecondReplay == ~FractionalMillisecondReplayWitness
NotReachedEdge == ~EdgeWitness
NotReachedSource == ~SourceWitness
NotReachedOversize == ~OversizeWitness

BoundaryReplayWitness ==
    /\ Len(history) = 4
    /\ history[1].record.certificate = "cert-4"
    /\ history[1].outcome = "known"
    /\ history[1].publication.instant.present
    /\ history[1].publication.instant.value = <<0, 125>>
    /\ history[2].record.certificate = "cert-empty-expiry"
    /\ history[2].record.expiryPresent
    /\ history[2].record.timestampBytes = 0
    /\ history[2].parsed.kind = "invalid"
    /\ history[2].outcome = "rejected"
    /\ history[2].rejection = InvalidTimestampRejection
    /\ history[2].publication = NoPublication
    /\ history[3].record.certificate = "cert-unknown-expiry"
    /\ ~history[3].record.expiryPresent
    /\ history[3].parsed.kind = "absent"
    /\ history[3].outcome = "unknown"
    /\ history[3].rejection = NoRejection
    /\ history[3].publication.present
    /\ ~history[3].publication.instant.present
    /\ history[3].publication.calendar = "unknown_expiry"
    /\ history[4].record.certificate = "cert-upper-tick"
    /\ history[4].parsed.kind = "parsed"
    /\ history[4].outcome = "known"
    /\ history[4].rejection = NoRejection
    /\ history[4].publication.instant.present
    /\ history[4].publication.instant.value = <<MaxCalendarDay, DayMillis - 1>>
    /\ history[4].publication.calendar = "dated"
    /\ result = "known"
    /\ rejection = NoRejection
    /\ published = <<history[4].publication>>

NotReachedBoundaryReplay == ~BoundaryReplayWitness
NotReachedEmptyPresentTimestamp == ~EmptyPresentTimestampWitness


=============================================================
