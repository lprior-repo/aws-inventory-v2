---------------- MODULE AssessmentAio01 ----------------
EXTENDS Integers, Sequences, FiniteSets

EndEvidence(present, valid, value, wire) ==
    [present |-> present, valid |-> valid, value |-> value, wire |-> wire]
NoEnd == EndEvidence(FALSE, FALSE, 0, "")
InvalidCalendarEnd == EndEvidence(TRUE, FALSE, 0, "2031-02-30T13:00:00Z")

ResourceKey(account, region, kind, id) ==
    [account |-> account, region |-> region, kind |-> kind, id |-> id]
OrdinaryResource(id) == ResourceKey("123456789012", "us-west-2", "AWS::Test::Node", id)

NoAffected == [present |-> FALSE, resources |-> <<>>]
SuppliedAffected(resources) == [present |-> TRUE, resources |-> resources]
AffectedWellFormed(affected) ==
    /\ affected.present \in BOOLEAN
    /\ (~affected.present => affected = NoAffected)

NoPage == <<>>
ReportedPage(number, total) == <<[number |-> number, total |-> total]>>
ValidPage(number, total) == 1 <= number /\ number <= total
HealthEventPage(number, total) ==
    IF ValidPage(number, total)
    THEN [reason |-> "none", page |-> ReportedPage(number, total)]
    ELSE [reason |-> "invalidPage"]
PageWellFormed(page) ==
    IF page = NoPage THEN TRUE
    ELSE Len(page) = 1 /\ ValidPage(page[1].number, page[1].total)
PageCoverage(page) ==
    IF page = NoPage THEN "unknown" ELSE IF page[1].total > 1 THEN "partial" ELSE "complete"
HealthEventDelivery(statusCode, page) == [statusCode |-> statusCode, page |-> page]
NoDelivery == HealthEventDelivery("none", NoPage)
StatusCodeOrder == <<"none", "open", "upcoming", "closed">>
DeliveryWellFormed(delivery) ==
    /\ delivery.statusCode \in {StatusCodeOrder[i] : i \in DOMAIN StatusCodeOrder}
    /\ PageWellFormed(delivery.page)

InputRecords == <<
    [sourceId |-> "source-e1", category |-> "scheduled", status |-> "scheduled", delivery |-> HealthEventDelivery("open", NoPage), region |-> "us-west-2", arn |-> "arn:aws:health:::event/x/y/e1", affected |-> SuppliedAffected(<<OrdinaryResource("n1")>>), startValid |-> TRUE, end |-> EndEvidence(TRUE, TRUE, 13, "1970-01-01T00:00:13Z"), startUtc |-> 12],
    [sourceId |-> "source-e1", category |-> "scheduled", status |-> "scheduled", delivery |-> HealthEventDelivery("open", NoPage), region |-> "us-west-2", arn |-> "arn:aws:health:::event/x/y/e1", affected |-> SuppliedAffected(<<OrdinaryResource("n1")>>), startValid |-> TRUE, end |-> EndEvidence(TRUE, TRUE, 13, "1970-01-01T00:00:13Z"), startUtc |-> 12],
    [sourceId |-> "source-e1-malformed", category |-> "scheduled", status |-> "ongoing", delivery |-> NoDelivery, region |-> "us-west-2", arn |-> "arn:aws:health:::event/x/y/e1", affected |-> SuppliedAffected(<<OrdinaryResource("n1")>>), startValid |-> TRUE, end |-> InvalidCalendarEnd, startUtc |-> 12],
    [sourceId |-> "source-e2", category |-> "scheduled", status |-> "upcoming", delivery |-> NoDelivery, region |-> "us-east-1", arn |-> "arn:aws:health:::event/x/y/e2", affected |-> NoAffected, startValid |-> TRUE, end |-> EndEvidence(TRUE, TRUE, 14, "1970-01-01T00:00:14Z"), startUtc |-> 14],
    [sourceId |-> "source-e6", category |-> "scheduled", status |-> "completed", delivery |-> HealthEventDelivery("closed", NoPage), region |-> "eu-west-1", arn |-> "arn:aws:health:::event/x/y/e6", affected |-> SuppliedAffected(<<>>), startValid |-> TRUE, end |-> EndEvidence(TRUE, TRUE, 18, "1970-01-01T00:00:18Z"), startUtc |-> 16],
    [sourceId |-> "source-e3", category |-> "other", status |-> "unknown", delivery |-> NoDelivery, region |-> "eu-west-1", arn |-> "arn:aws:health:::event/x/y/e3", affected |-> SuppliedAffected(<<OrdinaryResource("n3")>>), startValid |-> FALSE, end |-> InvalidCalendarEnd, startUtc |-> 0],
    [sourceId |-> "source-e4", category |-> "scheduled", status |-> "completed", delivery |-> NoDelivery, region |-> "eu-west-1", arn |-> "arn:aws:health:::event/x/y/e4", affected |-> SuppliedAffected(<<>>), startValid |-> FALSE, end |-> EndEvidence(TRUE, TRUE, 16, "1970-01-01T00:00:16Z"), startUtc |-> 17],
    [sourceId |-> "source-e5", category |-> "scheduled", status |-> "scheduled", delivery |-> NoDelivery, region |-> "ap-southeast-2", arn |-> "arn:aws:health:::event/x/y/e5", affected |-> SuppliedAffected(<<OrdinaryResource("n5")>>), startValid |-> TRUE, end |-> EndEvidence(TRUE, TRUE, 19, "1970-01-01T00:00:19Z"), startUtc |-> 20],
    [sourceId |-> "source-e7", category |-> "scheduled", status |-> "upcoming", delivery |-> HealthEventDelivery("upcoming", NoPage), region |-> "ca-central-1", arn |-> "arn:aws:health:::event/x/y/e7", affected |-> SuppliedAffected(<<OrdinaryResource("n7")>>), startValid |-> TRUE, end |-> NoEnd, startUtc |-> 22],
    [sourceId |-> "source-e7", category |-> "scheduled", status |-> "upcoming", delivery |-> HealthEventDelivery("upcoming", NoPage), region |-> "ca-central-1", arn |-> "arn:aws:health:::event/x/y/e7", affected |-> SuppliedAffected(<<OrdinaryResource("n7")>>), startValid |-> TRUE, end |-> NoEnd, startUtc |-> 22]
>>

ExpectedOutcomes == <<"scheduled", "scheduled", "invalidTimestamp", "scheduled", "scheduled", "ignored", "invalidTimestamp", "invalidInterval", "scheduled", "scheduled">>

ScheduledPositions(history) == {i \in 1..Len(history) : history[i] = "scheduled"}

VARIABLES phase, cursor, current, result, recordError, eventArn, eventSourceIndex, eventSourceId, eventRegion, eventStatus, eventDelivery, eventAffected, eventStart, eventEnd, successCount, evaluated, restartCount, restartSourceId, restartPending, restartAccepted
VARIABLES batchPhase, batchAttempt, constructionCursor, constructionRejectReason, batchCursor, batchPulled, batchStaged, batchPublished, batchSeen, batchAggregateBytes, batchAggregateTargets, batchError, batchFailureReason, calendarRows, callerReplayRows, setterPhase, setterRecord, setterSecondResources, setterSecondPulls, setterCalls, setterRejectReason
recordVars == <<phase, cursor, current, result, recordError, eventArn, eventSourceIndex, eventSourceId, eventRegion, eventStatus, eventDelivery, eventAffected, eventStart, eventEnd, successCount, evaluated, restartCount, restartSourceId, restartPending, restartAccepted>>
setterVars == <<setterPhase, setterRecord, setterSecondResources, setterSecondPulls, setterCalls, setterRejectReason>>
constructionVars == <<constructionCursor, constructionRejectReason>>
batchInputVars == <<constructionVars, batchCursor, batchPulled, batchSeen>>
batchOutputVars == <<batchPublished, calendarRows, callerReplayRows>>
BatchSetterWorkVars == <<batchPhase, batchAttempt, batchInputVars, batchStaged, batchOutputVars, batchAggregateBytes, batchAggregateTargets, batchError, batchFailureReason>>
batchVars == <<BatchSetterWorkVars, setterVars>>
vars == <<recordVars, batchVars>>
TimestampModel == INSTANCE AssessmentAio01Timestamp

RecordValues == {InputRecords[i] : i \in 1..Len(InputRecords)}
NoCurrent == [present |-> FALSE, data |-> InputRecords[1]]
CurrentValues == { [present |-> TRUE, data |-> record] : record \in RecordValues }
RecordArns == {record.arn : record \in RecordValues}
RecordSourceIds == {record.sourceId : record \in RecordValues}
RecordRegions == {record.region : record \in RecordValues}
RecordStatuses == {record.status : record \in RecordValues}
RecordAffectedValues == {record.affected : record \in RecordValues}
Target(affected) == IF Len(affected.resources) = 0 THEN <<>> ELSE <<affected.resources[1]>>
RecordTargets == {Target(record.affected) : record \in RecordValues}
NoTime == [present |-> FALSE, value |-> 0]
WithEnd == {r \in RecordValues : r.end.present /\ r.end.valid}
RecordTimes ==
    { [present |-> TRUE, value |-> record.startUtc] : record \in RecordValues }
    \cup { [present |-> TRUE, value |-> record.end.value] : record \in WithEnd }
NoDuration == [present |-> FALSE, value |-> 0]
Duration(start, end) ==
    IF start.present /\ end.present THEN [present |-> TRUE, value |-> end.value - start.value] ELSE NoDuration

eventTarget == Target(eventAffected)
eventDuration == Duration(eventStart, eventEnd)

HasMalformedEnd(record) == record.end.present /\ ~record.end.valid
TimestampErrorField(record) ==
    IF ~record.startValid THEN "Start" ELSE IF HasMalformedEnd(record) THEN "End" ELSE "none"

RecordError(reason, field) == [reason |-> reason, field |-> field]
NoRecordError == RecordError("none", "none")
rejectReason == recordError.reason

EndIsReversed(record) == IF record.end.present /\ record.end.valid THEN record.startUtc > record.end.value ELSE FALSE
EndOutput(record) == IF record.end.present /\ record.end.valid THEN [present |-> TRUE, value |-> record.end.value] ELSE NoTime

Outcome(record) ==
    IF record.category # "scheduled" THEN "ignored"
    ELSE IF TimestampErrorField(record) # "none" THEN "invalidTimestamp"
    ELSE IF EndIsReversed(record) THEN "invalidInterval"
    ELSE "scheduled"

MaxBatchRecords == 4096
MaxEventTargets == 4096
MaxAggregateTargets == 4096
MaxRawEventBytes == 16 * 1024 * 1024
MaxRawBatchBytes == 16 * 1024 * 1024
MaxNormalizedEventBytes == 16 * 1024 * 1024
MaxCalendarKeyBytes == 16 * 1024 * 1024
MaxCalendarEntries == 4096
MaxSourceBytes == 4096

PageTargetIds == <<"lambda-1", "lambda-2", "lambda-3", "lambda-4">>
OrderValues(order) == {order[i] : i \in DOMAIN order}
ResourceAccountOrder == <<"111111111111", "123456789012">>
ResourceRegionOrder == <<"us-east-1", "us-west-2">>
ResourceKindOrder == <<"AWS::Test::Node", "AWS::Zulu::Node">>
ResourceIdOrder == PageTargetIds \o <<"n1", "n3", "n5", "n7">>
ExplicitResourceKey(key) ==
    /\ key.account \in OrderValues(ResourceAccountOrder)
    /\ key.region \in OrderValues(ResourceRegionOrder)
    /\ key.kind \in OrderValues(ResourceKindOrder)
    /\ key.id \in OrderValues(ResourceIdOrder)
OrdinaryTargetBytes == 12 + 9 + 15 + 2
PageTargetBytes == 12 + 9 + 15 + 8
ExplicitTargetBytes(key) == IF key.id \in OrderValues(PageTargetIds) THEN PageTargetBytes ELSE OrdinaryTargetBytes
TargetRun(count, evidenceBytes, key) == [count |-> count, evidenceBytes |-> evidenceBytes, key |-> key]
ExplicitTarget(key) == TargetRun(1, ExplicitTargetBytes(key), key)
OrdinaryTarget(id) == ExplicitTarget(OrdinaryResource(id))
OrdinalRunFirstKey == OrdinaryResource("target-1")
OrdinalTargets(count, evidenceBytes) == TargetRun(count, evidenceBytes, OrdinalRunFirstKey)
Rfc3339WholeSecondUtcBytes == 20
EpochFirstMinuteTimestamp(seconds, bytes) ==
    seconds \in 0..59 /\ bytes = Rfc3339WholeSecondUtcBytes
BatchBaseRecords == [i \in 1..Len(InputRecords) |->
    LET record == InputRecords[i]
        resources == record.affected.resources
    IN [record EXCEPT !.affected.resources =
            [j \in DOMAIN resources |-> ExplicitTarget(resources[j])]]]
WithTargetRuns(record, runs) == [record EXCEPT !.affected = SuppliedAffected(runs)]
BatchTarget(affected) == IF Len(affected.resources) = 0 THEN <<>> ELSE <<affected.resources[1].key>>

Unrelated == [BatchBaseRecords[6] EXCEPT !.arn = "", !.sourceId = "", !.affected = NoAffected]
AggregateBoundaryFixtures == {2, 11, 23}
AtSourceLimit == "source-2048-e-acute"
OverSourceLimit == "source-2048-e-acute-plus-x"
AtSourceLimitRecord == [BatchBaseRecords[4] EXCEPT !.sourceId = AtSourceLimit]
Utf8Width(codePoint) ==
    CASE codePoint <= 127 -> 1
      [] codePoint <= 2047 -> 2
      [] codePoint <= 65535 -> 3
      [] OTHER -> 4
SourceAtLimitText == [codePoint |-> 233, repeats |-> 2048, suffix |-> <<>>]
SourceOverLimitText == [SourceAtLimitText EXCEPT !.suffix = <<120>>]
SourceTexts == [id \in {AtSourceLimit, OverSourceLimit} |->
    IF id = AtSourceLimit THEN SourceAtLimitText ELSE SourceOverLimitText]
SourceTextBytes(text) ==
    text.repeats * Utf8Width(text.codePoint) +
        (IF Len(text.suffix) = 0 THEN 0 ELSE Utf8Width(text.suffix[1]))
SourceTextCharacters(text) == text.repeats + Len(text.suffix)
BadArnRegion == "arn:aws:health:us west::event/EC2/TYPE/ID"
BadArnAccount == "arn:aws:health:us-west-2:bogus:event/EC2/TYPE/ID"
ValidArnFields == "arn:aws:health:us-west-2:123456789012:event/EC2/TYPE/ID"
LambdaEventArn == "arn:aws:health:us-west-2::event/AWS_LAMBDA_PLANNED_LIFECYCLE_EVENT_90353408594353980"
LambdaSourceId == "health:lambda:page-delivery"
LambdaReplaySourceId == "health:lambda:planned-lifecycle"
LambdaStartWire == TimestampModel!AwsDoubleDayEnd.text
LambdaStartWireBytes == 29
LambdaStartSeconds == 1787836743
ArnFields(arn) ==
    CASE arn = BadArnRegion -> [shape |-> TRUE, region |-> "us west", account |-> ""]
      [] arn = BadArnAccount -> [shape |-> TRUE, region |-> "us-west-2", account |-> "bogus"]
      [] arn = ValidArnFields -> [shape |-> TRUE, region |-> "us-west-2", account |-> "123456789012"]
      [] arn = LambdaEventArn -> [shape |-> TRUE, region |-> "us-west-2", account |-> ""]
      [] OTHER -> [shape |-> arn \in RecordArns, region |-> "", account |-> ""]
AdmittedArnRegions == {"", "us-west-2"}
AdmittedArnAccounts == {"", "123456789012"}
TargetsAtEventLimit == <<OrdinalTargets(MaxEventTargets, OrdinaryTargetBytes)>>
TargetsAboveEventLimit == <<OrdinalTargets(MaxEventTargets + 1, OrdinaryTargetBytes)>>
TargetsAtCountByteTie == <<OrdinalTargets(MaxEventTargets + 1, 4095)>>
TargetsAtAggregateHalf == <<OrdinalTargets(MaxAggregateTargets \div 2, 4095)>>
TargetsAtAggregateHalfPlusOne == <<OrdinalTargets(MaxAggregateTargets \div 2 - 1, 4095), OrdinalTargets(1, 4096)>>
LargeTargetPrefix == OrdinalTargets(MaxEventTargets - 1, 4095)
TargetsAtResourceByteLimit == <<LargeTargetPrefix, OrdinalTargets(1, 4017)>>
TargetsAboveBothEventLimits == <<LargeTargetPrefix, OrdinalTargets(2, 4018)>>
N1TargetRuns == <<OrdinaryTarget("n1")>>
ObservedTargetRuns == <<OrdinaryTarget("n3"), OrdinaryTarget("n1"), OrdinaryTarget("n3")>>
ZuluN1 == [OrdinaryResource("n1") EXCEPT !.kind = "AWS::Zulu::Node"]
LowerAccountN1Runs == <<ExplicitTarget([ZuluN1 EXCEPT !.account = "111111111111"])>>
EastZuluN1Runs == <<ExplicitTarget([ZuluN1 EXCEPT !.region = "us-east-1"])>>
WestZuluN1Runs == <<ExplicitTarget(ZuluN1)>>
OrderedTieRuns == <<OrdinaryTarget("n1"), OrdinaryTarget("n1"), OrdinaryTarget("n3")>>
PermutedTieRuns == <<OrdinaryTarget("n1"), OrdinaryTarget("n3"), OrdinaryTarget("n1")>>
ReverseSeq(seq) == [i \in DOMAIN seq |-> seq[Len(seq) + 1 - i]]
PageTargetRuns == [i \in DOMAIN PageTargetIds |-> OrdinaryTarget(PageTargetIds[i])]
ReversedPageTargetRuns == ReverseSeq(PageTargetRuns)
CalendarTieDelivery == HealthEventDelivery("open", ReportedPage(1, 2))
TieEnd16 == EndEvidence(TRUE, TRUE, 16, "1970-01-01T00:00:16Z")
TieEnd18 == EndEvidence(TRUE, TRUE, 18, "1970-01-01T00:00:18Z")
TieEnd20 == EndEvidence(TRUE, TRUE, 20, "1970-01-01T00:00:20Z")
CalendarTieRecord(runs, start, end) ==
    [WithTargetRuns(BatchBaseRecords[4], runs) EXCEPT
        !.delivery = CalendarTieDelivery, !.startUtc = start, !.end = end]
LambdaRecord(source, delivery, affected) ==
    [BatchBaseRecords[1] EXCEPT !.sourceId = source, !.arn = LambdaEventArn,
        !.delivery = delivery, !.affected = affected, !.startUtc = LambdaStartSeconds, !.end = NoEnd]
PageRecord(page, runs) ==
    LambdaRecord(LambdaSourceId, HealthEventDelivery("open", page), SuppliedAffected(runs))
StatusCodeRecord(arn, statusCode) ==
    [BatchBaseRecords[1] EXCEPT !.arn = arn, !.delivery.statusCode = statusCode]
PageRecordIndexes == 33..36
LambdaReplayIndex == 37
LambdaRecordIndexes == PageRecordIndexes \cup {LambdaReplayIndex}
BatchRecords == [i \in 1..48 |->
    CASE i = 2 -> WithTargetRuns(BatchBaseRecords[1], TargetsAtAggregateHalf)
      [] i = 6 -> Unrelated
      [] i = 11 -> WithTargetRuns([BatchBaseRecords[3] EXCEPT !.sourceId = "source-e1-over-aggregate"], TargetsAtAggregateHalfPlusOne)
      [] i = 12 -> [BatchBaseRecords[3] EXCEPT !.arn = "bad-arn", !.sourceId = ""]
      [] i = 13 -> [BatchBaseRecords[3] EXCEPT !.sourceId = ""]
      [] i = 14 -> WithTargetRuns(BatchBaseRecords[4], TargetsAtEventLimit)
      [] i = 15 -> WithTargetRuns(BatchBaseRecords[4], TargetsAboveEventLimit)
      [] i = 16 -> [BatchBaseRecords[4] EXCEPT !.startValid = FALSE]
      [] i = 17 -> WithTargetRuns([BatchBaseRecords[4] EXCEPT !.startValid = FALSE], <<OrdinalTargets(MaxEventTargets, 4096)>>)
      [] i = 18 -> [AtSourceLimitRecord EXCEPT !.startValid = FALSE]
      [] i = 19 -> WithTargetRuns(AtSourceLimitRecord, TargetsAtResourceByteLimit)
      [] i = 20 -> [BatchBaseRecords[4] EXCEPT !.sourceId = OverSourceLimit]
      [] i = 21 -> WithTargetRuns(AtSourceLimitRecord, TargetsAboveBothEventLimits)
      [] i = 22 -> WithTargetRuns(BatchBaseRecords[4], TargetsAtCountByteTie)
      [] i = 23 -> WithTargetRuns([BatchBaseRecords[3] EXCEPT !.sourceId = "source-e1-over-aggregate-plus-one"], TargetsAtAggregateHalfPlusOne)
      [] i = 24 -> [BatchBaseRecords[4] EXCEPT !.arn = BadArnRegion]
      [] i = 25 -> [BatchBaseRecords[4] EXCEPT !.arn = BadArnAccount]
      [] i = 26 -> [BatchBaseRecords[4] EXCEPT !.arn = ValidArnFields]
      [] i = 27 -> [BatchBaseRecords[5] EXCEPT !.sourceId = BatchBaseRecords[4].sourceId,
                                             !.status = BatchBaseRecords[4].status,
                                             !.delivery = BatchBaseRecords[4].delivery,
                                             !.startUtc = BatchBaseRecords[1].startUtc]
      [] i = 28 -> [BatchBaseRecords[5] EXCEPT !.sourceId = BatchBaseRecords[9].sourceId, !.delivery = NoDelivery]
      [] i = 29 -> WithTargetRuns(BatchBaseRecords[4], <<>>)
      [] i = 30 -> WithTargetRuns(BatchBaseRecords[4], N1TargetRuns)
      [] i = 31 -> [WithTargetRuns(BatchBaseRecords[4], <<>>) EXCEPT !.status = "unknown"]
      [] i = 32 -> [WithTargetRuns(BatchBaseRecords[4], ObservedTargetRuns) EXCEPT !.status = "unknown"]
      [] i = 33 -> PageRecord(HealthEventPage(1, 10).page, PageTargetRuns)
      [] i = 34 -> PageRecord(HealthEventPage(1, 1).page, ReversedPageTargetRuns)
      [] i = 35 -> PageRecord(HealthEventPage(2, 2).page, ReversedPageTargetRuns)
      [] i = 36 -> PageRecord(NoPage, PageTargetRuns)
      [] i = LambdaReplayIndex -> LambdaRecord(LambdaReplaySourceId, NoDelivery, NoAffected)
      [] i = 38 -> StatusCodeRecord(BatchBaseRecords[1].arn, "closed")
      [] i = 39 -> StatusCodeRecord(BatchBaseRecords[4].arn, "upcoming")
      [] i = 40 -> StatusCodeRecord(BatchBaseRecords[5].arn, "open")
      [] i = 41 -> CalendarTieRecord(LowerAccountN1Runs, 16, TieEnd20)
      [] i = 42 -> CalendarTieRecord(EastZuluN1Runs, 15, TieEnd20)
      [] i = 43 -> CalendarTieRecord(N1TargetRuns, 14, TieEnd20)
      [] i = 44 -> CalendarTieRecord(WestZuluN1Runs, 13, TieEnd20)
      [] i = 45 -> CalendarTieRecord(OrderedTieRuns, 16, TieEnd20)
      [] i = 46 -> CalendarTieRecord(PermutedTieRuns, 12, TieEnd20)
      [] i = 47 -> CalendarTieRecord(PermutedTieRuns, 13, TieEnd16)
      [] i = 48 -> CalendarTieRecord(PermutedTieRuns, 13, TieEnd18)
      [] OTHER -> BatchBaseRecords[i]]

PartialPageAttempt == 25
FullPageAttempt == 26
MalformedPageAttempts == 27..29
MalformedPages == <<<<0, 10>>, <<1, 0>>, <<11, 10>>>>
RawPageInput == 0
RawPageFor(attempt) == MalformedPages[attempt - FullPageAttempt]
ObservedResourcesAttempt == 30
StatusCodeAttempt == 31
AbsentPageAttempt == 32
LambdaInitialAttempt == 33
LambdaReplayAttempt == 34
ResourceIdentityAttempt == 35
OrderedTargetAttempt == 36
BatchInputs == <<
    <<1, 6, 4>>, <<1, 6, 4>>, <<1, 3, 4, 6, 6>>, <<4>>, <<2, 11>>, <<4>>,
    <<1, 6, 6, 6, 6, 4>>, <<1, 12, 4>>, <<13>>, <<8>>, <<14, 1>>, <<15>>, <<16>>, <<17>>,
    <<27, 6, 4>>, <<18>>, <<19>>, <<20>>, <<21>>, <<22>>, <<2, 23>>,
    <<1, 24, 4>>, <<1, 25, 4>>, <<26>>, <<30, 29, 4>>,
    <<33>>, <<34, 35, 33>>, <<33, RawPageInput, 34>>, <<33, RawPageInput, 34>>, <<33, RawPageInput, 34>>,
    <<32, 31, 29>>, <<38, 39, 40>>, <<36>>, <<LambdaReplayIndex>>, <<LambdaReplayIndex>>,
    <<44, 43, 42, 41>>, <<48, 47, 46, 45>>, <<28, 6, 6, 9>>
>>
ExpectedBatchOutcomes == <<
    <<"scheduled", "ignored", "scheduled">>,
    <<"scheduled", "ignored", "scheduled">>,
    <<"scheduled", "invalidTimestamp">>,
    <<"scheduled">>,
    <<"scheduled", "aggregateLimit">>,
    <<"scheduled">>,
    <<"scheduled", "ignored", "ignored", "ignored", "recordLimit">>,
    <<>>,
    <<>>,
    <<"invalidInterval">>,
    <<"scheduled", "aggregateTargetLimit">>,
    <<>>,
    <<"eventEvidenceLimit">>,
    <<>>,
    <<"scheduled", "ignored", "scheduled">>,
    <<"invalidTimestamp">>,
    <<"scheduled">>,
    <<>>,
    <<>>,
    <<>>,
    <<"scheduled", "aggregateLimit">>,
    <<>>,
    <<>>,
    <<"scheduled">>,
    <<"scheduled", "scheduled", "scheduled">>,
    <<"scheduled">>,
    <<"scheduled", "scheduled", "scheduled">>,
    <<>>, <<>>, <<>>,
    <<"scheduled", "scheduled", "scheduled">>,
    <<"scheduled", "scheduled", "scheduled">>,
    <<"scheduled">>, <<"scheduled">>, <<"scheduled">>,
    <<"scheduled", "scheduled", "scheduled", "scheduled">>,
    <<"scheduled", "scheduled", "scheduled", "scheduled">>,
    <<"scheduled", "ignored", "ignored", "scheduled">>
>>
ExpectedConstruction(attempt) ==
    CASE attempt \in {7, 21, 22} -> [position |-> 2, reason |-> "invalidArn"]
      [] attempt \in {8, 17} -> [position |-> 1, reason |-> "invalidSource"]
      [] attempt \in {11, 19} -> [position |-> 1, reason |-> "eventTargetLimit"]
      [] attempt \in {13, 18} -> [position |-> 1, reason |-> "resourceEvidenceLimit"]
      [] attempt \in MalformedPageAttempts -> [position |-> 2, reason |-> "invalidPage"]
      [] OTHER -> [position |-> 0, reason |-> "none"]
LastBatchAttempt == Len(BatchInputs) - 1
LazyBatch(attempt) == attempt \in {2, 6, LastBatchAttempt}
BatchInput(attempt) == BatchInputs[attempt + 1]
BatchLength(attempt) == Len(BatchInput(attempt))
BatchIndex(attempt, position) == BatchInput(attempt)[position]
BatchInputPrefix(attempt, count) == SubSeq(BatchInput(attempt), 1, count)
ExpandedIgnoredRun(attempt) == CASE attempt = 2 -> 5 [] attempt = 6 -> 4 [] attempt = LastBatchAttempt -> 3 [] OTHER -> 0
BatchRecordPosition(attempt, position) ==
    LET run == ExpandedIgnoredRun(attempt)
    IN position + (IF run # 0 /\ position >= run THEN MaxBatchRecords - 4 ELSE 0)
BatchExpected(attempt) == ExpectedBatchOutcomes[attempt + 1]
ExpectedBatchErrorField(attempt) ==
    CASE attempt = 2 -> "End" [] attempt = 15 -> "Start" [] OTHER -> "none"
BatchOutcomeIndexes(attempt, count, outcome) ==
    LET positions == SelectSeq([p \in 1..count |-> p], LAMBDA p: BatchExpected(attempt)[p] = outcome)
    IN [k \in 1..Len(positions) |-> BatchIndex(attempt, positions[k])]

BoundaryArnBytes == 1600
BoundarySourceBytes == 2048 - BoundaryArnBytes - 9 - 2 * Rfc3339WholeSecondUtcBytes
BatchMetadataBytes(sourceIndex) ==
    LET sourceId == BatchRecords[sourceIndex].sourceId
    IN [ arn |-> CASE sourceIndex = 6 -> 0 [] sourceIndex = 12 -> 7
                     [] sourceIndex \in AggregateBoundaryFixtures -> BoundaryArnBytes
                     [] sourceIndex = 24 -> 41 [] sourceIndex = 25 -> 48
                     [] sourceIndex = 26 -> 55
                     [] sourceIndex \in LambdaRecordIndexes -> 84 [] OTHER -> 29,
      source |-> CASE sourceIndex \in {6, 12, 13} -> 0
                    [] sourceIndex \in {2, 23} -> BoundarySourceBytes
                    [] sourceIndex = 11 -> BoundarySourceBytes + 1
                    [] sourceId \in DOMAIN SourceTexts -> SourceTextBytes(SourceTexts[sourceId])
                    [] sourceIndex = 3 -> 19
                    [] sourceIndex \in PageRecordIndexes -> 27
                    [] sourceIndex = LambdaReplayIndex -> 31
                    [] OTHER -> 9,
      region |-> CASE sourceIndex = 8 -> 14 [] sourceIndex \in {9, 10} -> 12 [] OTHER -> 9,
      start |-> CASE sourceIndex \in {6, 16} -> MaxRawEventBytes
                  [] sourceIndex = 18 -> MaxRawEventBytes - (29 + MaxSourceBytes + 9 + Rfc3339WholeSecondUtcBytes)
                  [] sourceIndex \in LambdaRecordIndexes -> LambdaStartWireBytes
                  [] OTHER -> Rfc3339WholeSecondUtcBytes,
      end |-> IF BatchRecords[sourceIndex].end.present THEN Rfc3339WholeSecondUtcBytes ELSE 0 ]
BatchMetadataTotal(sourceIndex) ==
    LET bytes == BatchMetadataBytes(sourceIndex)
    IN bytes.arn + bytes.source + bytes.region + bytes.start + bytes.end
RECURSIVE TargetTotals(_, _)
TargetTotals(runs, i) ==
    IF i > Len(runs) THEN [count |-> 0, bytes |-> 0]
    ELSE LET run == runs[i]
             rest == TargetTotals(runs, i + 1)
         IN [count |-> run.count + rest.count, bytes |-> run.count * run.evidenceBytes + rest.bytes]
BatchTargetTotals == [i \in DOMAIN BatchRecords |-> TargetTotals(BatchRecords[i].affected.resources, 1)]
BatchTargetCount(sourceIndex) == BatchTargetTotals[sourceIndex].count
BatchTargetBytes(sourceIndex) == BatchTargetTotals[sourceIndex].bytes
BatchRecordBytes(sourceIndex) == BatchMetadataTotal(sourceIndex) + BatchTargetBytes(sourceIndex)
BatchKeyMetadataBytes(sourceIndex) ==
    LET bytes == BatchMetadataBytes(sourceIndex) IN bytes.arn + bytes.source + bytes.region
BatchKeyBytes(sourceIndex) == BatchKeyMetadataBytes(sourceIndex) + BatchTargetBytes(sourceIndex)

RECURSIVE DecimalBytes(_)
DecimalBytes(value) ==
    IF value < 0 THEN 1 + DecimalBytes(-value)
    ELSE IF value < 10 THEN 1 ELSE 1 + DecimalBytes(value \div 10)
WholeSecondEpochMillisBytes(seconds) == IF seconds = 0 THEN 1 ELSE DecimalBytes(seconds) + 3
NormalizedMetadataBytes(sourceIndex) ==
    LET record == BatchRecords[sourceIndex]
    IN BatchKeyMetadataBytes(sourceIndex) + WholeSecondEpochMillisBytes(record.startUtc) +
       (IF record.end.present THEN WholeSecondEpochMillisBytes(record.end.value) ELSE 0)
NormalizedEventBudget(sourceIndex, runs) ==
    LET metadata == NormalizedMetadataBytes(sourceIndex)
        targets == TargetTotals(runs, 1)
    IN IF metadata > MaxNormalizedEventBytes THEN "eventEvidenceLimit"
       ELSE IF targets.count > MaxEventTargets THEN "eventTargetLimit"
       ELSE IF metadata + targets.bytes > MaxNormalizedEventBytes THEN "resourceEvidenceLimit"
       ELSE "none"

RECURSIVE PullTargetRuns(_, _, _, _)
PullTargetRuns(runs, i, accepted, bytes) ==
    IF i > Len(runs) THEN [reason |-> "none", pulled |-> accepted]
    ELSE LET run == runs[i]
             countHeadroom == MaxEventTargets - accepted
             byteHeadroom == (MaxRawEventBytes - bytes) \div run.evidenceBytes
             safePulls == IF countHeadroom <= byteHeadroom THEN countHeadroom ELSE byteHeadroom
         IN IF run.count <= safePulls
               THEN PullTargetRuns(runs, i + 1, accepted + run.count, bytes + run.count * run.evidenceBytes)
               ELSE [reason |-> IF countHeadroom <= byteHeadroom THEN "eventTargetLimit" ELSE "resourceEvidenceLimit",
                     pulled |-> accepted + safePulls + 1]

ConstructionAdmission(sourceIndex) ==
    LET record == BatchRecords[sourceIndex]
        arn == ArnFields(record.arn)
        sourceBytes == BatchMetadataBytes(sourceIndex).source
        metadata == BatchMetadataTotal(sourceIndex)
        BeforeTargets(reason) == [reason |-> reason, pulled |-> 0]
    IN IF record.category # "scheduled" THEN BeforeTargets("none")
       ELSE IF ~arn.shape \/ arn.region \notin AdmittedArnRegions \/ arn.account \notin AdmittedArnAccounts
               THEN BeforeTargets("invalidArn")
       ELSE IF sourceBytes = 0 \/ sourceBytes > MaxSourceBytes THEN BeforeTargets("invalidSource")
       ELSE IF ~record.affected.present THEN BeforeTargets("none")
       ELSE IF metadata > MaxRawEventBytes THEN BeforeTargets("eventEvidenceLimit")
       ELSE PullTargetRuns(record.affected.resources, 1, 0, metadata)
ConstructionError(sourceIndex) == ConstructionAdmission(sourceIndex).reason
BatchConstructionError(attempt, position) ==
    LET input == BatchIndex(attempt, position)
    IN IF input = RawPageInput
       THEN LET raw == RawPageFor(attempt) IN HealthEventPage(raw[1], raw[2]).reason
       ELSE ConstructionError(input)

BatchOutcome(position, sourceIndex, accumulatedBytes, accumulatedTargets) ==
    LET record == BatchRecords[sourceIndex]
        targets == BatchTargetCount(sourceIndex)
        bytes == BatchRecordBytes(sourceIndex)
    IN IF position > MaxBatchRecords THEN "recordLimit"
       ELSE IF record.category # "scheduled" THEN "ignored"
       ELSE IF targets > MaxEventTargets THEN "eventTargetLimit"
       ELSE IF targets > MaxAggregateTargets - accumulatedTargets THEN "aggregateTargetLimit"
       ELSE IF BatchMetadataTotal(sourceIndex) > MaxRawEventBytes THEN "eventEvidenceLimit"
       ELSE IF bytes > MaxRawEventBytes THEN "resourceEvidenceLimit"
       ELSE IF bytes > MaxRawBatchBytes - accumulatedBytes THEN "aggregateLimit"
       ELSE Outcome(record)

BatchErrorStage(reason) ==
    CASE reason = "recordLimit" -> "RecordAdmission"
      [] reason \in {"eventTargetLimit", "resourceEvidenceLimit"} -> "AffectedResources"
      [] reason = "eventEvidenceLimit" -> "EvidenceBudget"
      [] reason \in {"aggregateTargetLimit", "aggregateLimit"} -> "BatchBudget"
      [] reason = "invalidTimestamp" -> "Timestamp"
      [] reason = "invalidInterval" -> "Interval"

BatchErrorAt(recordIndex, reason, field) ==
    [recordIndex |-> recordIndex, stage |-> BatchErrorStage(reason), reason |-> reason, field |-> field]
NoBatchError == [recordIndex |-> -1, stage |-> "none", reason |-> "none", field |-> "none"]

BatchTime(seconds) ==
    [present |-> TRUE, value |-> <<seconds \div 86400, (seconds % 86400) * 1000>>]
BatchNoTime == TimestampModel!NoTime
BatchDuration(start, end) ==
    IF start.present /\ end.present
    THEN [present |-> TRUE, value |-> TimestampModel!Elapsed(start.value, end.value)]
    ELSE BatchNoTime

BatchItem(sourceIndex) ==
    LET record == BatchRecords[sourceIndex]
    IN [ sourceIndex |-> sourceIndex,
         sourceId |-> record.sourceId,
         arn |-> record.arn,
         region |-> record.region,
         status |-> record.status,
         delivery |-> record.delivery,
         affected |-> record.affected,
         targetCount |-> BatchTargetCount(sourceIndex),
         evidenceBytes |-> BatchRecordBytes(sourceIndex),
         start |-> BatchTime(record.startUtc),
         end |-> IF record.end.present /\ record.end.valid THEN BatchTime(record.end.value) ELSE BatchNoTime ]
BatchItemIndexes(items) == [i \in 1..Len(items) |-> items[i].sourceIndex]
RECURSIVE BatchTotalBytes(_), BatchTotalTargets(_)
BatchTotalBytes(indexes) ==
    IF Len(indexes) = 0 THEN 0
    ELSE BatchRecordBytes(indexes[Len(indexes)]) + BatchTotalBytes(SubSeq(indexes, 1, Len(indexes) - 1))
BatchTotalTargets(indexes) ==
    IF Len(indexes) = 0 THEN 0
    ELSE BatchTargetCount(indexes[Len(indexes)]) + BatchTotalTargets(SubSeq(indexes, 1, Len(indexes) - 1))

RECURSIVE CalendarKeyTotal(_)
CalendarKeyTotal(indexes) ==
    IF Len(indexes) = 0 THEN 0
    ELSE BatchKeyBytes(indexes[Len(indexes)]) + CalendarKeyTotal(SubSeq(indexes, 1, Len(indexes) - 1))

CalendarDay(start) == start.value[1]
CalendarSourceOrder == <<LambdaSourceId, LambdaReplaySourceId, "source-e1", "source-e2", "source-e6", "source-e7", AtSourceLimit>>
CalendarStatusOrder == <<"scheduled", "upcoming", "ongoing", "completed", "unknown">>
CalendarArnOrder == <<"arn:aws:health:::event/x/y/e1", "arn:aws:health:::event/x/y/e2",
                      "arn:aws:health:::event/x/y/e6", "arn:aws:health:::event/x/y/e7", LambdaEventArn, ValidArnFields>>
CalendarRegionOrder == <<"ap-southeast-2", "ca-central-1", "eu-west-1", "us-east-1", "us-west-2">>
MaxModeledCalendarRows == 4
Rank(order, value) == CHOOSE i \in DOMAIN order : order[i] = value
NumberPrecedes(left, right) == left < right
LexPrecedes(left, right, Precedes(_, _)) ==
    LET shared == DOMAIN left \cap DOMAIN right
    IN \/ (Len(left) < Len(right) /\ (\A i \in shared : left[i] = right[i]))
       \/ \E i \in shared :
              (\A j \in 1..(i - 1) : left[j] = right[j]) /\ Precedes(left[i], right[i])
CalendarKeyPrecedes(left, right) == LexPrecedes(left, right, NumberPrecedes)
CalendarObservedShape(affected) ==
    IF ~affected.present THEN 0 ELSE IF affected.resources = <<>> THEN 1 ELSE 2
CalendarPageKey(page) == IF page = NoPage THEN <<0, 0>> ELSE <<page[1].number, page[1].total>>
CalendarTargetPrefix(item) ==
    <<CalendarDay(item.start), Rank(CalendarSourceOrder, item.sourceId),
      Rank(CalendarStatusOrder, item.status), Rank(StatusCodeOrder, item.delivery.statusCode)>>
    \o CalendarPageKey(item.delivery.page)
    \o <<Rank(CalendarArnOrder, item.arn), Rank(CalendarRegionOrder, item.region),
         CalendarObservedShape(item.affected)>>
CalendarTimeKey(item) == item.start.value \o <<IF item.end.present THEN 1 ELSE 0>> \o item.end.value
CalendarExplicitRuns(runs) ==
    \A i \in DOMAIN runs : ExplicitResourceKey(runs[i].key) /\ runs[i] = ExplicitTarget(runs[i].key)
CalendarResourceKey(key) ==
    <<Rank(ResourceAccountOrder, key.account), Rank(ResourceRegionOrder, key.region),
      Rank(ResourceKindOrder, key.kind), Rank(ResourceIdOrder, key.id)>>
CalendarResourcePrecedes(left, right) ==
    CalendarKeyPrecedes(CalendarResourceKey(left.key), CalendarResourceKey(right.key))
CalendarPrecedes(left, right) ==
    LET leftPrefix == CalendarTargetPrefix(left)
        rightPrefix == CalendarTargetPrefix(right)
        leftRuns == left.affected.resources
        rightRuns == right.affected.resources
    IN IF leftPrefix # rightPrefix THEN CalendarKeyPrecedes(leftPrefix, rightPrefix)
       ELSE IF leftRuns # rightRuns THEN LexPrecedes(leftRuns, rightRuns, CalendarResourcePrecedes)
       ELSE CalendarKeyPrecedes(CalendarTimeKey(left), CalendarTimeKey(right))
CalendarRow(item) ==
    [day |-> CalendarDay(item.start), sourceId |-> item.sourceId, arn |-> item.arn,
     region |-> item.region, status |-> item.status, delivery |-> item.delivery, affected |-> item.affected,
     start |-> item.start, end |-> item.end]
RECURSIVE CalendarPositions(_, _)
CalendarPositions(items, count) ==
    IF count = 0 THEN <<>>
    ELSE LET sorted == CalendarPositions(items, count - 1)
             later == {i \in 1..Len(sorted) : CalendarPrecedes(items[count], items[sorted[i]])}
             at == IF later = {} THEN count ELSE CHOOSE i \in later : \A j \in later : i <= j
         IN SubSeq(sorted, 1, at - 1) \o <<count>> \o SubSeq(sorted, at, Len(sorted))
CalendarRows(items) ==
    LET positions == CalendarPositions(items, Len(items))
    IN [i \in 1..Len(positions) |-> CalendarRow(items[positions[i]])]
CalendarAdmits(items) ==
    /\ Len(items) <= MaxCalendarEntries
    /\ CalendarKeyTotal(BatchItemIndexes(items)) <= MaxCalendarKeyBytes

MissingTargetCalendarRow ==
    [day |-> 0, sourceId |-> "source-e2", arn |-> "arn:aws:health:::event/x/y/e2",
     region |-> "us-east-1", status |-> "upcoming", delivery |-> NoDelivery, affected |-> NoAffected,
     start |-> BatchTime(14), end |-> BatchTime(14)]

AcceptedFixtureCalendarRows == <<
    [day |-> 0, sourceId |-> "source-e1", arn |-> "arn:aws:health:::event/x/y/e1",
     region |-> "us-west-2", status |-> "scheduled", delivery |-> HealthEventDelivery("open", NoPage),
     affected |-> SuppliedAffected(N1TargetRuns),
     start |-> BatchTime(12), end |-> BatchTime(13)],
    MissingTargetCalendarRow
>>
LambdaExactStart == [present |-> TRUE, value |-> <<20692, 47943000>>]
LambdaReplayCalendarRows == <<
    [day |-> 20692, sourceId |-> LambdaReplaySourceId, arn |-> LambdaEventArn,
     region |-> "us-west-2", status |-> "scheduled", delivery |-> NoDelivery, affected |-> NoAffected,
     start |-> LambdaExactStart, end |-> BatchNoTime]
>>

NoSetterRecord == <<>>
SetterRecord(affected) == <<affected>>

InitRecord ==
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

recordFrame == <<eventSourceIndex, eventRegion, eventStatus, eventDelivery, eventAffected,
                 successCount, restartCount, restartSourceId, restartPending, restartAccepted>>
InitRecordFrame ==
    /\ eventSourceIndex = 0
    /\ eventRegion = "none"
    /\ eventStatus = "none"
    /\ eventDelivery = NoDelivery
    /\ eventAffected = NoAffected
    /\ successCount = 0
    /\ restartCount = 0
    /\ restartSourceId = "none"
    /\ restartPending = FALSE
    /\ restartAccepted = FALSE

InitBatch ==
    /\ batchPhase = "ready"
    /\ batchAttempt = 0
    /\ constructionCursor = 1
    /\ constructionRejectReason = "none"
    /\ calendarRows = <<>>
    /\ callerReplayRows = <<>>
    /\ batchCursor = 1
    /\ batchPulled = 0
    /\ batchStaged = <<>>
    /\ batchPublished = <<>>
    /\ batchSeen = <<>>
    /\ batchAggregateBytes = 0
    /\ batchAggregateTargets = 0
    /\ batchError = NoBatchError
    /\ batchFailureReason = "none"
    /\ setterPhase = "pending"
    /\ setterRecord = SetterRecord(NoAffected)
    /\ setterSecondResources = <<>>
    /\ setterSecondPulls = 0
    /\ setterCalls = 0
    /\ setterRejectReason = "none"

Init == InitRecord /\ InitRecordFrame /\ InitBatch

TimestampNext == TimestampModel!Next /\ UNCHANGED <<recordFrame, batchVars>>
TimestampVars == TimestampModel!vars
TimestampSpec ==
    /\ TimestampModel!Init /\ InitRecordFrame /\ InitBatch
    /\ [][TimestampNext]_<<TimestampVars, recordFrame, batchVars>>
    /\ WF_TimestampVars(TimestampModel!Load)
    /\ WF_TimestampVars(TimestampModel!Evaluate)
TimestampTypeOK == TimestampModel!TypeOK
TimestampInputFixturesAreWellFormed == TimestampModel!TimestampInputFixturesAreWellFormed
TimestampEvaluationsMatchFixtures == TimestampModel!TimestampEvaluationsMatchFixtures
TimestampNoStaleFailure == TimestampModel!TimestampNoStaleFailure
TimestampNoPartialPublication == TimestampModel!TimestampNoPartialPublication
TimestampPublishedFromInput == TimestampModel!TimestampPublishedFromInput
TimestampOutcomeConsistent == TimestampModel!TimestampOutcomeConsistent
TimestampTermination == TimestampModel!TimestampTermination
EventuallyTimestampHappy == TimestampModel!EventuallyTimestampHappy
EventuallyTimestampFailure == TimestampModel!EventuallyTimestampFailure
EventuallyTimestampMalformedEnd == TimestampModel!EventuallyTimestampMalformedEnd
EventuallyTimestampRecovery == TimestampModel!EventuallyTimestampRecovery

ObservedOutcome == IF result = "rejected" THEN rejectReason ELSE result

ClearItem ==
    /\ eventArn' = "none"
    /\ eventSourceIndex' = 0
    /\ eventSourceId' = "none"
    /\ eventRegion' = "none"
    /\ eventStatus' = "none"
    /\ eventDelivery' = NoDelivery
    /\ eventAffected' = NoAffected
    /\ eventStart' = NoTime
    /\ eventEnd' = NoTime

ClearOutput ==
    /\ result' = "none"
    /\ recordError' = NoRecordError
    /\ ClearItem

NoStaleItemOutput ==
    /\ eventArn = "none"
    /\ eventSourceIndex = 0
    /\ eventSourceId = "none"
    /\ eventRegion = "none"
    /\ eventStatus = "none"
    /\ eventDelivery = NoDelivery
    /\ eventTarget = <<>>
    /\ eventAffected = NoAffected
    /\ eventStart = NoTime
    /\ eventEnd = NoTime
    /\ eventDuration = NoDuration

NoPublishedResult ==
    /\ result = "none"
    /\ recordError = NoRecordError
    /\ NoStaleItemOutput

Publish(record, sourceIndex) ==
    /\ result' = "scheduled"
    /\ recordError' = NoRecordError
    /\ eventArn' = record.arn
    /\ eventSourceIndex' = sourceIndex
    /\ eventSourceId' = record.sourceId
    /\ eventRegion' = record.region
    /\ eventStatus' = record.status
    /\ eventDelivery' = record.delivery
    /\ eventAffected' = record.affected
    /\ eventStart' = [present |-> TRUE, value |-> record.startUtc]
    /\ eventEnd' = EndOutput(record)

Reject(error) ==
    /\ result' = "rejected"
    /\ recordError' = error
    /\ ClearItem

Restart ==
    /\ phase = "load"
    /\ cursor = 2
    /\ current.present
    /\ current.data = InputRecords[1]
    /\ result = "scheduled"
    /\ eventSourceId = current.data.sourceId
    /\ restartCount = 0
    /\ phase' = "load"
    /\ cursor' = 1
    /\ current' = NoCurrent
    /\ ClearOutput
    /\ UNCHANGED batchVars
    /\ successCount' = 0
    /\ evaluated' = <<>>
    /\ restartCount' = 1
    /\ restartSourceId' = eventSourceId
    /\ restartPending' = TRUE
    /\ restartAccepted' = FALSE

Ignore ==
    /\ result' = "ignored"
    /\ recordError' = NoRecordError
    /\ ClearItem

Load ==
    /\ phase = "load"
    /\ cursor <= Len(InputRecords)
    /\ current' = [present |-> TRUE, data |-> InputRecords[cursor]]
    /\ phase' = "evaluate"
    /\ ClearOutput
    /\ UNCHANGED <<cursor, successCount, evaluated, restartCount, restartSourceId, restartPending, restartAccepted>>
    /\ UNCHANGED batchVars

Evaluate ==
    /\ phase = "evaluate"
    /\ LET outcome == Outcome(current.data)
           replayAccepted == restartPending /\ outcome = "scheduled" /\ current.data.sourceId = restartSourceId
       IN /\ IF outcome = "scheduled"
                THEN Publish(current.data, cursor)
                ELSE IF outcome = "invalidTimestamp"
                     THEN Reject(RecordError(outcome, TimestampErrorField(current.data)))
                     ELSE IF outcome = "invalidInterval"
                          THEN Reject(RecordError(outcome, "none"))
                          ELSE Ignore
          /\ successCount' = successCount + (IF outcome = "scheduled" THEN 1 ELSE 0)
          /\ evaluated' = Append(evaluated, outcome)
          /\ restartAccepted' = (restartAccepted \/ replayAccepted)
    /\ phase' = IF cursor = Len(InputRecords) THEN "done" ELSE "load"
    /\ cursor' = cursor + 1
    /\ current' = current
    /\ restartPending' = FALSE
    /\ UNCHANGED <<restartCount, restartSourceId>>
    /\ UNCHANGED batchVars

Terminated ==
    /\ phase = "done"
    /\ UNCHANGED vars

BatchClear ==
    /\ batchStaged' = <<>>
    /\ batchAggregateBytes' = 0
    /\ batchAggregateTargets' = 0

BatchOpen(attempt) ==
    /\ batchPhase' = IF LazyBatch(attempt) THEN "staging" ELSE "constructing"
    /\ constructionCursor' = 1
    /\ constructionRejectReason' = "none"
    /\ batchError' = NoBatchError
    /\ batchCursor' = 1
    /\ batchPulled' = 0
    /\ batchPublished' = <<>>
    /\ batchSeen' = <<>>
    /\ calendarRows' = <<>>
    /\ BatchClear
    /\ UNCHANGED recordVars
    /\ UNCHANGED <<batchFailureReason, callerReplayRows, setterVars>>

BatchBegin ==
    /\ batchPhase = "ready"
    /\ BatchOpen(batchAttempt)
    /\ UNCHANGED batchAttempt

BatchConstructionUnchanged ==
    /\ UNCHANGED recordVars
    /\ UNCHANGED <<batchAttempt, batchCursor, batchPulled, batchSeen, batchStaged, batchOutputVars,
                  batchAggregateBytes, batchAggregateTargets, batchError,
                  batchFailureReason, setterVars>>

BatchConstructPrebuilt ==
    /\ batchPhase = "constructing"
    /\ constructionCursor <= BatchLength(batchAttempt)
    /\ LET reason == BatchConstructionError(batchAttempt, constructionCursor)
       IN IF reason = "none"
          THEN /\ constructionCursor' = constructionCursor + 1
               /\ UNCHANGED <<batchPhase, constructionRejectReason>>
          ELSE /\ batchPhase' = "constructorRejected"
               /\ constructionRejectReason' = reason
               /\ UNCHANGED constructionCursor
    /\ BatchConstructionUnchanged

BatchStart ==
    /\ batchPhase = "constructing"
    /\ constructionCursor = BatchLength(batchAttempt) + 1
    /\ batchPhase' = "staging"
    /\ UNCHANGED recordVars
    /\ UNCHANGED <<batchAttempt, batchInputVars, batchStaged, batchOutputVars,
                  batchAggregateBytes, batchAggregateTargets, batchError,
                  batchFailureReason, setterVars>>

BatchPull ==
    /\ batchPhase = "staging"
    /\ batchCursor <= BatchLength(batchAttempt)
    /\ batchPulled' = BatchRecordPosition(batchAttempt, batchCursor)
    /\ batchPhase' = IF LazyBatch(batchAttempt) THEN "pulled" ELSE "admitting"
    /\ UNCHANGED recordVars
    /\ UNCHANGED <<batchAttempt, constructionVars, batchCursor, batchStaged, batchOutputVars,
                  batchSeen, batchAggregateBytes, batchAggregateTargets, batchError,
                  batchFailureReason, setterVars>>

BatchConstructPulled ==
    /\ batchPhase = "pulled"
    /\ BatchConstructionError(batchAttempt, constructionCursor) = "none"
    /\ constructionCursor' = constructionCursor + 1
    /\ batchPhase' = "admitting"
    /\ UNCHANGED constructionRejectReason
    /\ BatchConstructionUnchanged

BatchAdvance ==
    /\ batchPhase' = "staging"
    /\ batchCursor' = batchCursor + 1
    /\ UNCHANGED <<batchError, batchFailureReason, setterVars>>

BatchStage(sourceIndex) ==
    /\ batchStaged' = Append(batchStaged, BatchItem(sourceIndex))
    /\ batchAggregateBytes' = batchAggregateBytes + BatchRecordBytes(sourceIndex)
    /\ batchAggregateTargets' = batchAggregateTargets + BatchTargetCount(sourceIndex)
    /\ BatchAdvance

BatchSkip ==
    /\ BatchAdvance
    /\ UNCHANGED <<batchStaged, batchAggregateBytes, batchAggregateTargets>>

BatchReject(error) ==
    /\ BatchClear
    /\ batchPhase' = "failed"
    /\ batchError' = error
    /\ batchFailureReason' = error.reason
    /\ UNCHANGED <<batchCursor, setterVars>>

BatchProcess ==
    /\ batchPhase = "admitting"
    /\ LET sourceIndex == BatchIndex(batchAttempt, batchCursor)
           position == BatchRecordPosition(batchAttempt, batchCursor)
           outcome == BatchOutcome(position, sourceIndex, batchAggregateBytes, batchAggregateTargets)
       IN /\ batchSeen' = Append(batchSeen, sourceIndex)
          /\ CASE outcome = "scheduled" -> BatchStage(sourceIndex)
               [] outcome = "ignored" -> BatchSkip
               [] OTHER ->
                    LET field == IF outcome = "invalidTimestamp"
                                 THEN TimestampErrorField(BatchRecords[sourceIndex]) ELSE "none"
                    IN BatchReject(BatchErrorAt(position - 1, outcome, field))
    /\ UNCHANGED recordVars
    /\ UNCHANGED <<batchAttempt, constructionVars, batchPulled, batchOutputVars>>

CompleteBatchPhases == {"published", "replayed", "recovered"}
NormalizedBatchPhases == CompleteBatchPhases \cup {"normalized"}
BatchCompletion(attempt) ==
    CASE attempt \in {1, LambdaReplayAttempt} -> "replayed"
      [] attempt \in {3, 5} -> "recovered"
      [] OTHER -> "published"

BatchCommit ==
    /\ batchPhase = "staging"
    /\ batchCursor = BatchLength(batchAttempt) + 1
    /\ batchPublished' = batchStaged
    /\ batchPhase' = "normalized"
    /\ UNCHANGED recordVars
    /\ UNCHANGED <<batchAttempt, batchInputVars, batchStaged,
                  batchAggregateBytes, batchAggregateTargets, batchError,
                  batchFailureReason, calendarRows, callerReplayRows, setterVars>>

BatchConsume ==
    /\ batchPhase = "normalized"
    /\ CalendarAdmits(batchPublished)
    /\ LET rows == CalendarRows(batchPublished)
       IN /\ calendarRows' = rows
          /\ callerReplayRows' = IF batchAttempt \in {0, LambdaInitialAttempt} THEN rows ELSE callerReplayRows
    /\ batchPhase' = BatchCompletion(batchAttempt)
    /\ UNCHANGED recordVars
    /\ UNCHANGED <<batchAttempt, batchInputVars, batchStaged, batchPublished,
                  batchAggregateBytes, batchAggregateTargets, batchError, batchFailureReason, setterVars>>

BatchNextAttempt ==
    /\ batchPhase \in CompleteBatchPhases \cup {"failed", "constructorRejected"}
    /\ batchAttempt < LastBatchAttempt
    /\ batchAttempt' = batchAttempt + 1
    /\ BatchOpen(batchAttempt + 1)

BatchDone == batchPhase = "published" /\ batchAttempt = LastBatchAttempt
BatchTerminated == BatchDone /\ UNCHANGED vars

Next == Load \/ Evaluate \/ Restart \/ Terminated
Spec == Init /\ [][Next]_vars /\ WF_vars(Load) /\ WF_vars(Evaluate)
Termination == <>[](phase = "done")

SetterAdmission(ownedRecord, proposed) ==
    IF ownedRecord[1].present
    THEN [returned |-> NoSetterRecord, pulled |-> 0, reason |-> "AffectedResourcesAlreadySet"]
    ELSE [returned |-> SetterRecord(SuppliedAffected(proposed)), pulled |-> Len(proposed), reason |-> "none"]

BatchSetterFirstEmpty ==
    /\ setterPhase = "pending"
    /\ setterPhase' = "firstEmpty"
    /\ LET admission == SetterAdmission(setterRecord, <<>>)
       IN /\ setterRecord' = admission.returned
          /\ setterRejectReason' = admission.reason
    /\ setterCalls' = 1
    /\ UNCHANGED recordVars
    /\ UNCHANGED <<BatchSetterWorkVars, setterSecondResources, setterSecondPulls>>

BatchSetterSecondAfterEmpty ==
    /\ setterPhase = "firstEmpty"
    /\ setterCalls = 1
    /\ setterPhase' = "rejected"
    /\ LET proposed == <<OrdinaryResource("n1")>>
           admission == SetterAdmission(setterRecord, proposed)
       IN /\ setterRecord' = admission.returned
          /\ setterSecondResources' = proposed
          /\ setterSecondPulls' = admission.pulled
          /\ setterRejectReason' = admission.reason
    /\ setterCalls' = 2
    /\ UNCHANGED recordVars
    /\ UNCHANGED BatchSetterWorkVars

BatchNext ==
    \/ BatchBegin \/ BatchConstructPrebuilt \/ BatchStart \/ BatchPull \/ BatchConstructPulled
    \/ BatchProcess \/ BatchCommit \/ BatchConsume
    \/ BatchNextAttempt \/ BatchSetterFirstEmpty \/ BatchSetterSecondAfterEmpty \/ BatchTerminated
BatchSpec ==
    /\ Init /\ [][BatchNext]_vars
    /\ WF_vars(BatchBegin) /\ WF_vars(BatchConstructPrebuilt) /\ WF_vars(BatchStart)
    /\ WF_vars(BatchPull) /\ WF_vars(BatchConstructPulled) /\ WF_vars(BatchProcess)
    /\ WF_vars(BatchCommit) /\ WF_vars(BatchConsume)
    /\ WF_vars(BatchNextAttempt) /\ WF_vars(BatchSetterFirstEmpty) /\ WF_vars(BatchSetterSecondAfterEmpty)
BatchTermination == <>BatchDone

TypeOK ==
    /\ phase \in {"load", "evaluate", "done"}
    /\ cursor \in 1..(Len(InputRecords) + 1)
    /\ current \in {NoCurrent} \cup CurrentValues
    /\ result \in {"none", "scheduled", "rejected", "ignored"}
    /\ recordError \in {NoRecordError, RecordError("invalidTimestamp", "Start"),
                         RecordError("invalidTimestamp", "End"), RecordError("invalidInterval", "none")}
    /\ eventArn \in {"none"} \cup RecordArns
    /\ eventSourceIndex \in 0..Len(InputRecords)
    /\ eventSourceId \in {"none"} \cup RecordSourceIds
    /\ eventRegion \in {"none"} \cup RecordRegions
    /\ eventStatus \in {"none"} \cup RecordStatuses
    /\ DeliveryWellFormed(eventDelivery)
    /\ \A record \in RecordValues : DeliveryWellFormed(record.delivery)
    /\ eventTarget \in {<<>>} \cup RecordTargets
    /\ eventAffected \in {NoAffected} \cup RecordAffectedValues
    /\ AffectedWellFormed(eventAffected)
    /\ \A record \in RecordValues : AffectedWellFormed(record.affected)
    /\ eventStart \in {NoTime} \cup RecordTimes
    /\ eventEnd \in {NoTime} \cup RecordTimes
    /\ successCount \in 0..Len(InputRecords)
    /\ \A i \in 1..Len(evaluated) : evaluated[i] \in {"scheduled", "ignored", "invalidTimestamp", "invalidInterval"}
    /\ restartCount \in 0..1
    /\ restartSourceId \in {"none"} \cup RecordSourceIds
    /\ restartPending \in BOOLEAN
    /\ restartAccepted \in BOOLEAN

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
    /\ (result = "scheduled" => Outcome(current.data) = "scheduled")
    /\ (result = "rejected" =>
           /\ rejectReason = Outcome(current.data)
           /\ recordError.field = TimestampErrorField(current.data))
    /\ (result = "ignored" => Outcome(current.data) = "ignored")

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
AcceptedResultClearsStaleError == result = "scheduled" => recordError = NoRecordError
SourceIdentityRetained == (phase \in {"load", "done"}) /\ result = "scheduled" =>
    /\ eventSourceIndex = cursor - 1
    /\ eventSourceIndex \in 1..Len(InputRecords)
    /\ current.present
    /\ current.data = InputRecords[eventSourceIndex]
    /\ eventSourceId = current.data.sourceId
NoPartialPublicationDuringEvaluation == phase = "evaluate" => NoPublishedResult
ExactDurationAndIdentity == (phase \in {"load", "done"}) /\ result = "scheduled" =>
    /\ eventArn = current.data.arn
    /\ eventSourceIndex = cursor - 1
    /\ eventSourceId = current.data.sourceId
    /\ eventRegion = current.data.region
    /\ eventStatus = current.data.status
    /\ eventDelivery = current.data.delivery
    /\ eventAffected = current.data.affected
    /\ eventTarget = (IF current.data.affected.resources = <<>> THEN <<>> ELSE <<current.data.affected.resources[1]>>)
    /\ current.data.startValid
    /\ eventStart = [present |-> TRUE, value |-> current.data.startUtc]
    /\ IF current.data.end.present
          THEN /\ current.data.end.valid
               /\ eventEnd = [present |-> TRUE, value |-> current.data.end.value]
               /\ current.data.startUtc <= current.data.end.value
               /\ eventDuration = [present |-> TRUE, value |-> current.data.end.value - current.data.startUtc]
          ELSE eventEnd = NoTime /\ eventDuration = NoDuration
    /\ cursor > 1
    /\ ExpectedOutcomes[cursor - 1] = "scheduled"
UnknownEndRemainsAbsent == (phase \in {"load", "done"}) /\ result = "scheduled" /\ ~current.data.end.present =>
    /\ eventEnd = NoTime
    /\ eventDuration = NoDuration

MissingTargetIsNotInvented == (phase \in {"load", "done"}) /\ result = "scheduled" /\ current.data.affected = NoAffected =>
    /\ eventTarget = <<>>
    /\ eventAffected = NoAffected
ObservedEmptyAffectedListPreserved == (phase \in {"load", "done"}) /\ result = "scheduled" /\ current.data.affected = SuppliedAffected(<<>>) =>
    /\ eventTarget = <<>>
    /\ eventAffected = current.data.affected
MalformedAndReversedUsesTimestampRejection ==
    (result = "rejected" /\ ~current.data.startValid /\ EndIsReversed(current.data)) =>
        recordError = RecordError("invalidTimestamp", "Start")
RestartLifecycleConsistent ==
    /\ (restartCount = 0 => restartSourceId = "none" /\ ~restartPending /\ ~restartAccepted)
    /\ (restartCount = 1 => restartSourceId \in RecordSourceIds /\ (restartPending \/ restartAccepted))
    /\ (restartPending => ~restartAccepted)
    /\ (restartAccepted => ~restartPending)

RestartAcceptedIdentityRetained == restartAccepted =>
    \E i \in 1..Len(evaluated) :
        /\ evaluated[i] = "scheduled"
        /\ InputRecords[i].sourceId = restartSourceId

BatchErrors == {"recordLimit", "eventTargetLimit", "aggregateTargetLimit", "eventEvidenceLimit", "resourceEvidenceLimit", "aggregateLimit", "invalidTimestamp", "invalidInterval"}
ConstructionErrors == {"invalidArn", "invalidSource", "eventEvidenceLimit", "eventTargetLimit", "resourceEvidenceLimit", "invalidPage"}
BatchTypeOK ==
    /\ batchPhase \in NormalizedBatchPhases \cup {"ready", "constructing", "staging", "pulled", "admitting", "failed", "constructorRejected"}
    /\ batchAttempt \in 0..LastBatchAttempt
    /\ constructionCursor \in 1..(BatchLength(batchAttempt) + 1)
    /\ constructionRejectReason \in {"none"} \cup ConstructionErrors
    /\ batchCursor \in 1..(BatchLength(batchAttempt) + 1)
    /\ batchPulled \in 0..(MaxBatchRecords + 1)
    /\ batchAggregateBytes \in 0..MaxRawBatchBytes
    /\ batchAggregateTargets \in 0..MaxAggregateTargets
    /\ batchError.recordIndex \in (-1)..MaxBatchRecords
    /\ batchError.reason \in {"none"} \cup BatchErrors
    /\ batchError.stage \in {"none"} \cup {BatchErrorStage(reason) : reason \in BatchErrors}
    /\ IF batchError.reason = "invalidTimestamp"
          THEN batchError.field \in {"Start", "End"}
          ELSE batchError.field = "none"
    /\ batchFailureReason \in {"none"} \cup BatchErrors
    /\ setterPhase \in {"pending", "firstEmpty", "rejected"}
    /\ setterRecord \in {NoSetterRecord, SetterRecord(NoAffected), SetterRecord(SuppliedAffected(<<>>))}
    /\ setterSecondResources \in {<<>>, <<OrdinaryResource("n1")>>}
    /\ setterSecondPulls \in 0..1
    /\ setterCalls \in 0..2
    /\ setterRejectReason \in {"none", "AffectedResourcesAlreadySet"}
    /\ Len(batchStaged) <= BatchLength(batchAttempt)
    /\ Len(batchPublished) <= BatchLength(batchAttempt)
    /\ Len(batchSeen) <= BatchLength(batchAttempt)
    /\ Len(calendarRows) <= MaxModeledCalendarRows
    /\ Len(callerReplayRows) \in {0, Len(AcceptedFixtureCalendarRows), Len(LambdaReplayCalendarRows)}
    /\ \A i \in 1..Len(batchSeen) : batchSeen[i] \in DOMAIN BatchRecords

BatchPhaseConsistent ==
    /\ (batchPhase = "ready" => batchAttempt = 0 /\ constructionCursor = 1 /\ batchFailureReason = "none")
    /\ (batchPhase # "failed" => batchError = NoBatchError)
    /\ (batchPhase # "constructorRejected" => constructionRejectReason = "none")
    /\ (batchPhase = "failed" => batchError.reason \in BatchErrors /\ batchFailureReason = batchError.reason)
    /\ (batchPhase \in CompleteBatchPhases => batchPhase = BatchCompletion(batchAttempt))
    /\ (batchAttempt \in {0, 1} => batchFailureReason = "none")

BatchSetterLifecycle ==
    /\ setterSecondPulls = 0
    /\ (setterPhase = "pending" =>
           /\ setterCalls = 0
           /\ setterRecord = SetterRecord(NoAffected)
           /\ setterSecondResources = <<>>
           /\ setterRejectReason = "none")
    /\ (setterPhase = "firstEmpty" =>
           /\ setterCalls = 1
           /\ setterRecord = SetterRecord(SuppliedAffected(<<>>))
           /\ setterSecondResources = <<>>
           /\ setterRejectReason = "none")
    /\ (setterPhase = "rejected" =>
           /\ setterCalls = 2
           /\ setterRecord = NoSetterRecord
           /\ setterSecondResources = <<OrdinaryResource("n1")>>
           /\ setterRejectReason = "AffectedResourcesAlreadySet")

BatchConstructionBoundary ==
    /\ \A sourceIndex \in DOMAIN BatchRecords :
           LET record == BatchRecords[sourceIndex]
               affected == record.affected
               runs == affected.resources
               bytes == BatchMetadataBytes(sourceIndex)
           IN /\ IF sourceIndex \in LambdaRecordIndexes
                 THEN /\ record.startValid
                      /\ LambdaStartWire = "Thu, 27 Aug 2026 13:19:03 GMT"
                      /\ bytes.start = 29
                      /\ BatchTime(record.startUtc) = LambdaExactStart
                      /\ ~record.end.present
                 ELSE record.startValid => EpochFirstMinuteTimestamp(record.startUtc, bytes.start)
              /\ (record.end.valid => EpochFirstMinuteTimestamp(record.end.value, bytes.end))
              /\ DeliveryWellFormed(record.delivery)
              /\ AffectedWellFormed(affected)
              /\ Len(runs) <= Len(PageTargetIds)
              /\ BatchTargetCount(sourceIndex) <= MaxEventTargets + 1
              /\ \A i \in 1..Len(runs) :
                     LET run == runs[i]
                     IN /\ run.count \in 1..(MaxEventTargets + 1)
                        /\ IF run.key = OrdinalRunFirstKey
                              THEN run.evidenceBytes \in {OrdinaryTargetBytes, 4095, 4096, 4017, 4018}
                              ELSE /\ run.count = 1
                                   /\ ExplicitResourceKey(run.key)
                                   /\ run.evidenceBytes = ExplicitTargetBytes(run.key)
                                   /\ (run.key.id \in OrderValues(PageTargetIds)) = (sourceIndex \in PageRecordIndexes)
    /\ LET expected == ExpectedConstruction(batchAttempt)
       IN /\ IF LazyBatch(batchAttempt)
             THEN /\ batchPhase \notin {"constructing", "constructorRejected"}
                  /\ constructionCursor = batchCursor + (IF batchPhase \in {"admitting", "failed"} THEN 1 ELSE 0)
                  /\ (batchPhase = "pulled" => BatchConstructionError(batchAttempt, constructionCursor) = "none")
             ELSE /\ batchPhase # "pulled"
                  /\ (batchPhase \in {"ready", "constructing", "constructorRejected"} =>
                          batchCursor = 1 /\ batchSeen = <<>>)
                  /\ (batchPhase \in NormalizedBatchPhases \cup {"staging", "admitting", "failed"} =>
                          constructionCursor = BatchLength(batchAttempt) + 1 /\ expected.position = 0)
          /\ (batchPhase = "constructorRejected" =>
                  /\ constructionRejectReason \in ConstructionErrors
                  /\ constructionCursor = expected.position
                  /\ constructionRejectReason = expected.reason
                  /\ BatchExpected(batchAttempt) = <<>>
                  /\ BatchConstructionError(batchAttempt, constructionCursor) = expected.reason)
          /\ \A i \in 1..(constructionCursor - 1) :
                 BatchConstructionError(batchAttempt, i) = "none"

BatchNoPartialPublication ==
    /\ (batchPhase \notin NormalizedBatchPhases => batchPublished = <<>>)
    /\ (batchPhase \notin CompleteBatchPhases => calendarRows = <<>>)
    /\ (batchPhase \in {"ready", "constructing", "failed", "constructorRejected"} =>
           batchStaged = <<>> /\ batchAggregateBytes = 0 /\ batchAggregateTargets = 0)
    /\ callerReplayRows =
           (IF batchAttempt > LambdaInitialAttempt \/
               (batchAttempt = LambdaInitialAttempt /\ batchPhase = "published")
            THEN LambdaReplayCalendarRows
            ELSE IF batchAttempt > 0 \/ batchPhase = "published" THEN AcceptedFixtureCalendarRows ELSE <<>>)

BatchItemPreserves(item) ==
    LET record == BatchRecords[item.sourceIndex]
    IN /\ item.arn = record.arn
       /\ item.sourceId = record.sourceId
       /\ item.region = record.region
       /\ item.status = record.status
       /\ item.delivery = record.delivery
       /\ DeliveryWellFormed(item.delivery)
       /\ item.affected = record.affected
       /\ item.targetCount = BatchTargetCount(item.sourceIndex)
       /\ item.evidenceBytes = BatchRecordBytes(item.sourceIndex)
       /\ record.startValid
       /\ item.start = BatchTime(record.startUtc)
       /\ IF record.end.present
             THEN /\ record.end.valid
                  /\ item.end = BatchTime(record.end.value)
                  /\ record.startUtc <= record.end.value
                  /\ BatchDuration(item.start, item.end) = BatchTime(record.end.value - record.startUtc)
             ELSE item.end = BatchNoTime /\ BatchDuration(item.start, item.end) = BatchNoTime

CalendarComparisonInBounds(items) ==
    /\ Len(items) <= MaxModeledCalendarRows
    /\ \A i \in 1..Len(items) :
           /\ items[i].sourceId \in OrderValues(CalendarSourceOrder)
           /\ items[i].status \in OrderValues(CalendarStatusOrder)
           /\ items[i].arn \in OrderValues(CalendarArnOrder)
           /\ items[i].region \in OrderValues(CalendarRegionOrder)
    /\ \A i \in 1..Len(items) :
           \A j \in (i + 1)..Len(items) :
               LET left == items[i]
                   right == items[j]
               IN (CalendarTargetPrefix(left) = CalendarTargetPrefix(right) /\
                   left.affected.resources # right.affected.resources) =>
                      CalendarExplicitRuns(left.affected.resources) /\ CalendarExplicitRuns(right.affected.resources)

CalendarEvidence(item) ==
    <<item.sourceId, item.arn, item.region, item.status, item.delivery, item.affected, item.start, item.end>>
CalendarRetainsOrderedBatch(items, rows) ==
    /\ Len(rows) = Len(items)
    /\ \A i \in 1..Len(items) :
           LET evidence == CalendarEvidence(items[i])
           IN Cardinality({j \in 1..Len(rows) : CalendarEvidence(rows[j]) = evidence}) =
              Cardinality({j \in 1..Len(items) : CalendarEvidence(items[j]) = evidence})
    /\ \A i \in 1..Len(rows) :
           /\ rows[i].day = CalendarDay(rows[i].start)
           /\ \A j \in (i + 1)..Len(rows) : ~CalendarPrecedes(rows[j], rows[i])

BatchPublishedFromCompleteAttempt ==
    batchPhase \in NormalizedBatchPhases =>
        /\ batchCursor = BatchLength(batchAttempt) + 1
        /\ Len(BatchExpected(batchAttempt)) = BatchLength(batchAttempt)
        /\ \A outcome \in {BatchExpected(batchAttempt)[i] : i \in 1..BatchLength(batchAttempt)} :
               outcome \in {"scheduled", "ignored"}
        /\ batchPublished = batchStaged
        /\ \A i \in 1..Len(batchPublished) : BatchItemPreserves(batchPublished[i])
        /\ CalendarAdmits(batchPublished)
        /\ CalendarComparisonInBounds(batchPublished)
        /\ (batchPhase \in CompleteBatchPhases => CalendarRetainsOrderedBatch(batchPublished, calendarRows))

BatchOrderedConservation ==
    LET processed == IF batchPhase = "failed" THEN batchCursor ELSE batchCursor - 1
        expected == BatchExpected(batchAttempt)
        acceptedPrefix == IF batchPhase = "failed" THEN processed - 1 ELSE processed
        expanded == ExpandedIgnoredRun(batchAttempt)
        pulledPosition == IF batchPhase \in {"pulled", "admitting", "failed"} THEN batchCursor ELSE batchCursor - 1
    IN /\ processed <= Len(expected)
       /\ batchPulled = BatchRecordPosition(batchAttempt, pulledPosition)
       /\ batchSeen = BatchInputPrefix(batchAttempt, processed)
       /\ (batchPhase = "failed" => expected[processed] = batchError.reason)
       /\ (expanded # 0 =>
               /\ expanded \in 1..BatchLength(batchAttempt)
               /\ BatchRecords[BatchIndex(batchAttempt, expanded)].category = "other"
               /\ BatchRecordPosition(batchAttempt, expanded) <= MaxBatchRecords + 1)
       /\ BatchRecordPosition(batchAttempt, acceptedPrefix) <= MaxBatchRecords
       /\ \A i \in 1..acceptedPrefix : expected[i] \in {"scheduled", "ignored"}
       /\ (batchPhase # "failed" =>
               LET staged == BatchOutcomeIndexes(batchAttempt, processed, "scheduled")
               IN /\ BatchItemIndexes(batchStaged) = staged
                  /\ \A i \in 1..Len(batchStaged) : BatchItemPreserves(batchStaged[i])
                  /\ batchAggregateBytes = BatchTotalBytes(staged)
                  /\ batchAggregateTargets = BatchTotalTargets(staged))

BatchFailureClearsPrefix ==
    batchPhase = "failed" =>
        LET expected == BatchExpected(batchAttempt)
        IN /\ batchCursor = Len(expected)
           /\ batchError = BatchErrorAt(BatchRecordPosition(batchAttempt, batchCursor) - 1,
                                        expected[batchCursor], ExpectedBatchErrorField(batchAttempt))
           /\ batchFailureReason = expected[batchCursor]
           /\ batchStaged = <<>>
           /\ batchPublished = <<>>
           /\ batchAggregateBytes = 0
           /\ batchAggregateTargets = 0

BatchFreshMissingTarget(previousFailure) ==
    /\ batchSeen = <<4>>
    /\ batchPublished = batchStaged
    /\ BatchItemIndexes(batchPublished) = <<4>>
    /\ batchError = NoBatchError
    /\ batchFailureReason = previousFailure
    /\ batchPublished[1].sourceId = "source-e2"
    /\ batchPublished[1].affected = NoAffected
    /\ BatchTarget(batchPublished[1].affected) = <<>>
    /\ batchPublished[1].start = BatchTime(14)
    /\ batchPublished[1].end = BatchTime(14)
    /\ BatchDuration(batchPublished[1].start, batchPublished[1].end) = BatchTime(0)
    /\ calendarRows = <<MissingTargetCalendarRow>>
    /\ batchAggregateBytes = 87
    /\ batchAggregateTargets = 0

BatchRecoveryIsFresh ==
    batchPhase = "recovered" /\ batchAttempt = 3 => BatchFreshMissingTarget("invalidTimestamp")
BatchAggregateRecoveryIsFresh ==
    batchPhase = "recovered" /\ batchAttempt = 5 => BatchFreshMissingTarget("aggregateLimit")

BatchExactAcceptedFixture ==
    /\ batchSeen = <<1, 6, 4>>
    /\ BatchItemIndexes(batchPublished) = <<1, 4>>
    /\ batchPublished[1].arn = "arn:aws:health:::event/x/y/e1"
    /\ batchPublished[1].sourceId = "source-e1"
    /\ BatchTarget(batchPublished[1].affected) = <<OrdinaryResource("n1")>>
    /\ batchPublished[1].affected = SuppliedAffected(N1TargetRuns)
    /\ batchPublished[1].start = BatchTime(12)
    /\ batchPublished[1].end = BatchTime(13)
    /\ BatchDuration(batchPublished[1].start, batchPublished[1].end) = BatchTime(1)
    /\ batchPublished[2].arn = "arn:aws:health:::event/x/y/e2"
    /\ BatchTarget(batchPublished[2].affected) = <<>>
    /\ batchPublished[2].affected = NoAffected
    /\ batchPublished[2].start = BatchTime(14)
    /\ batchPublished[2].end = BatchTime(14)
    /\ batchPublished[1].evidenceBytes = 125
    /\ batchPublished[2].evidenceBytes = 87
    /\ calendarRows = AcceptedFixtureCalendarRows
    /\ PageCoverage(calendarRows[1].delivery.page) = "unknown"
    /\ PageCoverage(calendarRows[2].delivery.page) = "unknown"
    /\ batchAggregateBytes = 212
    /\ batchAggregateTargets = 1

ReachedBatchHappy ==
    /\ batchPhase = "published"
    /\ batchAttempt = 0
    /\ BatchExactAcceptedFixture

ReachedBatchReplay ==
    /\ batchPhase = "replayed"
    /\ batchAttempt = 1
    /\ BatchExactAcceptedFixture
    /\ callerReplayRows = calendarRows

ReachedBatchEmptyFirstSetterRejection ==
    /\ setterPhase = "rejected"
    /\ setterRecord = NoSetterRecord
    /\ setterSecondResources = <<OrdinaryResource("n1")>>
    /\ setterSecondPulls = 0
    /\ setterCalls = 2
    /\ setterRejectReason = "AffectedResourcesAlreadySet"

ReachedBatchFailure ==
    /\ batchPhase = "failed"
    /\ batchAttempt = 2
    /\ LazyBatch(batchAttempt)
    /\ constructionCursor = 3
    /\ batchCursor = 2
    /\ batchPulled = 2
    /\ batchSeen = <<1, 3>>
    /\ batchError = [recordIndex |-> 1, stage |-> "Timestamp", reason |-> "invalidTimestamp", field |-> "End"]
    /\ BatchRecords[3].startValid
    /\ BatchRecords[3].end.wire = "2031-02-30T13:00:00Z"
    /\ HasMalformedEnd(BatchRecords[3])
    /\ BatchIndex(2, 3) = 4
    /\ BatchRecordPosition(2, BatchLength(2)) = MaxBatchRecords + 1
    /\ callerReplayRows = AcceptedFixtureCalendarRows
    /\ BatchNoPartialPublication

ReachedBatchRecovery ==
    /\ batchPhase = "recovered"
    /\ batchAttempt = 3
    /\ BatchFreshMissingTarget("invalidTimestamp")

ReachedBatchMissingTarget ==
    /\ batchPhase = "published"
    /\ batchAttempt = 14
    /\ batchSeen = <<27, 6, 4>>
    /\ BatchItemIndexes(batchPublished) = <<27, 4>>
    /\ batchPublished[1].affected = SuppliedAffected(<<>>)
    /\ batchPublished[2].affected = NoAffected
    /\ BatchTarget(batchPublished[1].affected) = <<>>
    /\ BatchTarget(batchPublished[2].affected) = <<>>
    /\ batchPublished[2].start = BatchTime(14)
    /\ batchPublished[2].end = BatchTime(14)
    /\ calendarRows[1].sourceId = "source-e2"
    /\ calendarRows[1].affected = NoAffected
    /\ calendarRows[2].sourceId = "source-e2"
    /\ calendarRows[2].affected = SuppliedAffected(<<>>)
    /\ batchAggregateBytes = 174

ReachedCalendarArnTieBreak ==
    /\ ReachedBatchMissingTarget
    /\ \A i \in 1..2 : calendarRows[i].day = 0 /\ calendarRows[i].status = "upcoming"
    /\ calendarRows[1].arn = "arn:aws:health:::event/x/y/e2"
    /\ calendarRows[2].arn = "arn:aws:health:::event/x/y/e6"
    /\ TimestampModel!InstantPrecedes(calendarRows[2].start.value, calendarRows[1].start.value)
    /\ CalendarRows(<<batchPublished[2], batchPublished[1]>>) = calendarRows

SameArnCalendarRows(observations) ==
    [i \in 1..Len(observations) |-> [MissingTargetCalendarRow EXCEPT !.affected = observations[i]]]

ReachedCalendarAffectedPresenceOrder ==
    /\ batchPhase = "published"
    /\ batchAttempt = 24
    /\ BatchItemIndexes(batchPublished) = <<30, 29, 4>>
    /\ calendarRows = SameArnCalendarRows(<<NoAffected, SuppliedAffected(<<>>), SuppliedAffected(N1TargetRuns)>>)
    /\ CalendarRows(<<batchPublished[2], batchPublished[3], batchPublished[1]>>) = calendarRows

CalendarTieRow(runs, start, end) ==
    [MissingTargetCalendarRow EXCEPT !.delivery = CalendarTieDelivery,
        !.affected = SuppliedAffected(runs), !.start = BatchTime(start), !.end = BatchTime(end)]

ReachedCalendarResourceIdentity ==
    /\ batchPhase = "published"
    /\ batchAttempt = ResourceIdentityAttempt
    /\ BatchItemIndexes(batchPublished) = <<44, 43, 42, 41>>
    /\ batchAggregateTargets = 4
    /\ batchAggregateBytes = 500
    /\ calendarRows = <<CalendarTieRow(LowerAccountN1Runs, 16, 20),
                        CalendarTieRow(EastZuluN1Runs, 15, 20),
                        CalendarTieRow(N1TargetRuns, 14, 20),
                        CalendarTieRow(WestZuluN1Runs, 13, 20)>>
    /\ CalendarRows(ReverseSeq(batchPublished)) = calendarRows

ReachedCalendarSameArnTargetOrder ==
    /\ batchPhase = "published"
    /\ batchAttempt = OrderedTargetAttempt
    /\ BatchItemIndexes(batchPublished) = <<48, 47, 46, 45>>
    /\ batchAggregateTargets = 12
    /\ batchAggregateBytes = 804
    /\ calendarRows = <<CalendarTieRow(OrderedTieRuns, 16, 20),
                        CalendarTieRow(PermutedTieRuns, 12, 20),
                        CalendarTieRow(PermutedTieRuns, 13, 16),
                        CalendarTieRow(PermutedTieRuns, 13, 18)>>
    /\ CalendarRows(ReverseSeq(batchPublished)) = calendarRows

ResourceIds(affected) == [i \in DOMAIN affected.resources |-> affected.resources[i].key.id]
LambdaEvidence(item) ==
    /\ item.arn = LambdaEventArn
    /\ item.region = "us-west-2"
    /\ item.status = "scheduled"
    /\ item.start = LambdaExactStart
    /\ item.end = BatchNoTime

LambdaPageEvidence(item, page, runs) ==
    /\ LambdaEvidence(item)
    /\ item.sourceId = LambdaSourceId
    /\ item.delivery = HealthEventDelivery("open", page)
    /\ item.affected = SuppliedAffected(runs)

LambdaByteEvidence(item, wireBytes, normalizedBytes, keyBytes) ==
    LET index == item.sourceIndex
    IN /\ item.evidenceBytes = wireBytes
       /\ NormalizedMetadataBytes(index) + BatchTargetBytes(index) = normalizedBytes
       /\ BatchKeyBytes(index) = keyBytes

ReachedLambdaPage(attempt, sourceIndex, page, coverage) ==
    /\ batchPhase = "published"
    /\ batchAttempt = attempt
    /\ BatchItemIndexes(batchPublished) = <<sourceIndex>>
    /\ batchPublished[1].targetCount = 4
    /\ LambdaByteEvidence(batchPublished[1], 325, 309, 296)
    /\ batchAggregateBytes = 325
    /\ batchAggregateTargets = 4
    /\ LambdaPageEvidence(batchPublished[1], page, PageTargetRuns)
    /\ Len(calendarRows) = 1
    /\ LambdaPageEvidence(calendarRows[1], page, PageTargetRuns)
    /\ calendarRows[1].day = 20692
    /\ PageCoverage(calendarRows[1].delivery.page) = coverage

ReachedCalendarPartialPage == ReachedLambdaPage(PartialPageAttempt, 33, ReportedPage(1, 10), "partial")
ReachedCalendarAbsentPage == ReachedLambdaPage(AbsentPageAttempt, 36, NoPage, "unknown")

ReachedCalendarFullPageAndOrder ==
    /\ batchPhase = "published"
    /\ batchAttempt = FullPageAttempt
    /\ BatchItemIndexes(batchPublished) = <<34, 35, 33>>
    /\ \A i \in 1..3 : LambdaByteEvidence(batchPublished[i], 325, 309, 296)
    /\ batchAggregateBytes = 975
    /\ batchAggregateTargets = 12
    /\ LambdaPageEvidence(batchPublished[1], ReportedPage(1, 1), ReversedPageTargetRuns)
    /\ LambdaPageEvidence(batchPublished[2], ReportedPage(2, 2), ReversedPageTargetRuns)
    /\ LambdaPageEvidence(batchPublished[3], ReportedPage(1, 10), PageTargetRuns)
    /\ Len(calendarRows) = 3
    /\ LambdaPageEvidence(calendarRows[1], ReportedPage(1, 1), ReversedPageTargetRuns)
    /\ LambdaPageEvidence(calendarRows[2], ReportedPage(1, 10), PageTargetRuns)
    /\ LambdaPageEvidence(calendarRows[3], ReportedPage(2, 2), ReversedPageTargetRuns)
    /\ [i \in 1..3 |-> PageCoverage(calendarRows[i].delivery.page)] = <<"complete", "partial", "partial">>
    /\ CalendarRows(ReverseSeq(batchPublished)) = calendarRows

ReachedLambdaReplay ==
    /\ batchPhase = "replayed"
    /\ batchAttempt = LambdaReplayAttempt
    /\ BatchItemIndexes(batchPublished) = <<LambdaReplayIndex>>
    /\ LambdaEvidence(batchPublished[1])
    /\ batchPublished[1].sourceId = LambdaReplaySourceId
    /\ batchPublished[1].affected = NoAffected
    /\ batchPublished[1].delivery = NoDelivery
    /\ LambdaByteEvidence(batchPublished[1], 153, 137, 124)
    /\ batchAggregateBytes = 153
    /\ batchAggregateTargets = 0
    /\ calendarRows = LambdaReplayCalendarRows
    /\ calendarRows = callerReplayRows

ReachedCalendarStatusCodeOrder ==
    /\ batchPhase = "published"
    /\ batchAttempt = StatusCodeAttempt
    /\ BatchItemIndexes(batchPublished) = <<38, 39, 40>>
    /\ [i \in 1..3 |-> batchPublished[i].delivery.statusCode] = <<"closed", "upcoming", "open">>
    /\ Len(calendarRows) = 3
    /\ \A i \in 1..3 : calendarRows[i].status = "scheduled" /\ calendarRows[i].delivery.page = NoPage
    /\ [i \in 1..3 |-> calendarRows[i].delivery.statusCode] = <<"open", "upcoming", "closed">>
    /\ [i \in 1..3 |-> calendarRows[i].arn] =
           <<"arn:aws:health:::event/x/y/e6", "arn:aws:health:::event/x/y/e2", "arn:aws:health:::event/x/y/e1">>
    /\ CalendarRows(<<batchPublished[3], batchPublished[2], batchPublished[1]>>) = calendarRows

ReachedCalendarObservedResources ==
    LET empty == [MissingTargetCalendarRow EXCEPT !.affected = SuppliedAffected(<<>>)]
        unknownEmpty == [empty EXCEPT !.status = "unknown"]
        observed == [unknownEmpty EXCEPT !.affected = SuppliedAffected(ObservedTargetRuns)]
    IN /\ batchPhase = "published"
       /\ batchAttempt = ObservedResourcesAttempt
       /\ BatchItemIndexes(batchPublished) = <<32, 31, 29>>
       /\ batchPublished[1].status = "unknown"
       /\ batchPublished[1].delivery = NoDelivery
       /\ batchPublished[1].affected = observed.affected
       /\ batchPublished[1].targetCount = 3
       /\ BatchTarget(batchPublished[1].affected) = <<OrdinaryResource("n3")>>
       /\ batchPublished[2].affected = empty.affected
       /\ batchPublished[2].status = "unknown"
       /\ calendarRows = <<empty, unknownEmpty, observed>>
       /\ PageCoverage(calendarRows[3].delivery.page) = "unknown"
       /\ ResourceIds(calendarRows[3].affected) = <<"n3", "n1", "n3">>

ReachedBatchAdmissionFailure(attempt, position, reason) ==
    /\ batchPhase = "failed"
    /\ batchAttempt = attempt
    /\ batchCursor = position
    /\ batchError.reason = reason
    /\ BatchNoPartialPublication

ReachedBatchAggregateRejection ==
    /\ ReachedBatchAdmissionFailure(4, 2, "aggregateLimit")
    /\ batchSeen = <<2, 11>>
    /\ \A i \in {2, 11} :
           ConstructionError(i) = "none" /\ BatchRecordBytes(i) <= MaxRawEventBytes
    /\ Outcome(BatchRecords[11]) = "invalidTimestamp"
    /\ BatchRecords[2].affected.resources = TargetsAtAggregateHalf
    /\ BatchRecords[11].affected.resources = TargetsAtAggregateHalfPlusOne
    /\ BatchRecords[11].affected.resources[2].evidenceBytes = 4096
    /\ BatchMetadataBytes(11).end = 20
    /\ BatchMetadataTotal(11) = 2049
    /\ BatchRecordBytes(2) = MaxRawBatchBytes \div 2
    /\ BatchRecordBytes(11) = MaxRawBatchBytes \div 2 + 2
    /\ BatchTargetCount(2) + BatchTargetCount(11) = MaxAggregateTargets
    /\ BatchRecordBytes(2) + BatchRecordBytes(11) = MaxRawBatchBytes + 2
    /\ HasMalformedEnd(BatchRecords[11])

ReachedBatchAggregatePlusOne ==
    /\ ReachedBatchAdmissionFailure(20, 2, "aggregateLimit")
    /\ batchSeen = <<2, 23>>
    /\ \A i \in {2, 23} :
           ConstructionError(i) = "none" /\ BatchRecordBytes(i) <= MaxRawEventBytes
    /\ Outcome(BatchRecords[23]) = "invalidTimestamp"
    /\ HasMalformedEnd(BatchRecords[23])
    /\ BatchTargetCount(2) + BatchTargetCount(23) = MaxAggregateTargets
    /\ BatchMetadataTotal(23) = 2048
    /\ BatchTargetBytes(23) = MaxRawBatchBytes \div 2 - BatchMetadataTotal(23) + 1
    /\ BatchRecordBytes(2) = MaxRawBatchBytes \div 2
    /\ BatchRecordBytes(23) = MaxRawBatchBytes \div 2 + 1
    /\ BatchRecordBytes(2) + BatchRecordBytes(23) = MaxRawBatchBytes + 1

ReachedBatchAggregateRecovery ==
    /\ batchPhase = "recovered"
    /\ batchAttempt = 5
    /\ BatchFreshMissingTarget("aggregateLimit")

ReachedBatchRecordLimit ==
    /\ ReachedBatchAdmissionFailure(6, 5, "recordLimit")
    /\ LazyBatch(batchAttempt)
    /\ batchSeen = <<1, 6, 6, 6, 6>>
    /\ BatchRecords[6].category = "other"
    /\ constructionCursor = 6
    /\ batchPulled = MaxBatchRecords + 1
    /\ batchError.recordIndex = MaxBatchRecords
    /\ batchError.stage = "RecordAdmission"
    /\ BatchRecordPosition(6, 6) = MaxBatchRecords + 2

ReachedConstructionRejection(attempt, reason) ==
    /\ batchPhase = "constructorRejected"
    /\ batchAttempt = attempt
    /\ constructionCursor = ExpectedConstruction(attempt).position
    /\ constructionRejectReason = reason
    /\ ~LazyBatch(batchAttempt)
    /\ batchCursor = 1
    /\ batchPulled = 0
    /\ batchError = NoBatchError
    /\ batchSeen = <<>>
    /\ BatchNoPartialPublication

ReachedConstructionPageRejection(attempt, raw) ==
    /\ ReachedConstructionRejection(attempt, "invalidPage")
    /\ BatchInput(attempt) = <<33, RawPageInput, 34>>
    /\ constructionCursor = 2
    /\ RawPageFor(attempt) = raw
    /\ RawPageInput \notin DOMAIN BatchRecords
    /\ HealthEventPage(raw[1], raw[2]) = [reason |-> "invalidPage"]

ReachedConstructionSourceLengthRejection ==
    LET text == SourceTexts[BatchRecords[20].sourceId]
    IN /\ ReachedConstructionRejection(17, "invalidSource")
       /\ BatchRecords[20].sourceId = OverSourceLimit
       /\ text = [SourceAtLimitText EXCEPT !.suffix = <<120>>]
       /\ SourceTextCharacters(text) = 2049
       /\ SourceTextCharacters(text) < MaxSourceBytes
       /\ BatchMetadataBytes(20).source = MaxSourceBytes + 1
       /\ ConstructionAdmission(20).pulled = 0

ReachedConstructionArnFieldRejection(attempt, sourceIndex) ==
    /\ ReachedConstructionRejection(attempt, "invalidArn")
    /\ BatchInput(attempt) = <<1, sourceIndex, 4>>
    /\ constructionCursor = 2
    /\ ConstructionError(1) = "none"
    /\ ConstructionAdmission(sourceIndex).pulled = 0
    /\ ArnFields(BatchRecords[sourceIndex].arn).shape

NormalizedEventByteBoundary ==
    LET atLimit == <<LargeTargetPrefix, OrdinalTargets(1, 4047)>>
        overLimit == <<LargeTargetPrefix, OrdinalTargets(1, 4048)>>
        record == BatchRecords[19]
        wire == BatchMetadataBytes(19)
        normalized == NormalizedMetadataBytes(19)
    IN /\ Outcome(record) = "scheduled"
       /\ record.startUtc = 14
       /\ record.end.value = 14
       /\ EpochFirstMinuteTimestamp(record.startUtc, wire.start)
       /\ EpochFirstMinuteTimestamp(record.end.value, wire.end)
       /\ normalized + TargetTotals(atLimit, 1).bytes = MaxNormalizedEventBytes
       /\ normalized + TargetTotals(overLimit, 1).bytes = MaxNormalizedEventBytes + 1
       /\ NormalizedEventBudget(19, atLimit) = "none"
       /\ NormalizedEventBudget(19, overLimit) = "resourceEvidenceLimit"
       /\ BatchMetadataTotal(19) + TargetTotals(atLimit, 1).bytes = MaxRawEventBytes + 30
       /\ PullTargetRuns(atLimit, 1, 0, BatchMetadataTotal(19)).reason = "resourceEvidenceLimit"

ReachedBatchAtMetadataByteLimit ==
    /\ ReachedBatchAdmissionFailure(15, 1, "invalidTimestamp")
    /\ batchError = [recordIndex |-> 0, stage |-> "Timestamp", reason |-> "invalidTimestamp", field |-> "Start"]
    /\ batchSeen = <<18>>
    /\ BatchMetadataTotal(18) = MaxRawEventBytes
    /\ BatchTargetCount(18) = 0
    /\ ~BatchRecords[18].startValid

ReachedBatchAtResourceByteLimit ==
    /\ batchPhase = "published"
    /\ batchAttempt = 16
    /\ batchSeen = <<19>>
    /\ BatchItemIndexes(batchPublished) = <<19>>
    /\ batchPublished[1].sourceId = AtSourceLimit
    /\ calendarRows[1].sourceId = AtSourceLimit
    /\ SourceTexts[calendarRows[1].sourceId] = [codePoint |-> 233, repeats |-> 2048, suffix |-> <<>>]
    /\ SourceTextCharacters(SourceTexts[calendarRows[1].sourceId]) = 2048
    /\ BatchMetadataBytes(19).source = MaxSourceBytes
    /\ batchPublished[1].evidenceBytes = MaxRawEventBytes
    /\ batchPublished[1].targetCount = MaxEventTargets
    /\ batchPublished[1].affected = SuppliedAffected(TargetsAtResourceByteLimit)
    /\ BatchTarget(batchPublished[1].affected) = <<OrdinaryResource("target-1")>>
    /\ BatchRecords[19].affected.resources[2].evidenceBytes = 4017
    /\ BatchTargetBytes(19) = (MaxEventTargets - 1) * 4095 + 4017
    /\ batchAggregateBytes = MaxRawBatchBytes
    /\ batchAggregateTargets = MaxAggregateTargets
    /\ BatchKeyBytes(19) = MaxRawEventBytes - 40
    /\ NormalizedMetadataBytes(19) + BatchTargetBytes(19) = MaxNormalizedEventBytes - 30

ReachedConstructionByteLimitBeforeCount ==
    /\ ReachedConstructionRejection(18, "resourceEvidenceLimit")
    /\ BatchIndex(batchAttempt, constructionCursor) = 21
    /\ BatchTargetCount(21) = MaxEventTargets + 1
    /\ ConstructionAdmission(21).pulled = MaxEventTargets
    /\ BatchMetadataTotal(21) + (MaxEventTargets - 1) * 4095 + 4018 = MaxRawEventBytes + 1

ReachedConstructionCountByteTie ==
    /\ ReachedConstructionRejection(19, "eventTargetLimit")
    /\ BatchTargetCount(22) = MaxEventTargets + 1
    /\ BatchTargetBytes(22) = (MaxEventTargets + 1) * 4095
    /\ BatchMetadataTotal(22) = 87
    /\ (MaxRawEventBytes - BatchMetadataTotal(22)) \div 4095 = MaxEventTargets
    /\ BatchMetadataTotal(22) + MaxEventTargets * 4095 <= MaxRawEventBytes
    /\ BatchMetadataTotal(22) + (MaxEventTargets + 1) * 4095 > MaxRawEventBytes
    /\ ConstructionAdmission(22).reason = "eventTargetLimit"
    /\ ConstructionAdmission(22).pulled = MaxEventTargets + 1

ReachedBatchOrderedAtRecordLimit ==
    /\ BatchDone
    /\ batchSeen = <<28, 6, 6, 9>>
    /\ BatchItemIndexes(batchPublished) = <<28, 9>>
    /\ batchPublished[1].affected = SuppliedAffected(<<>>)
    /\ BatchTarget(batchPublished[1].affected) = <<>>
    /\ batchPublished[2].end = BatchNoTime
    /\ BatchDuration(batchPublished[2].start, batchPublished[2].end) = BatchNoTime
    /\ BatchRecordPosition(batchAttempt, BatchLength(batchAttempt)) = MaxBatchRecords
    /\ batchPulled = MaxBatchRecords
    /\ batchAggregateBytes = 195

ReachedCalendarStatusTieBreak ==
    /\ ReachedBatchOrderedAtRecordLimit
    /\ \A i \in 1..2 : calendarRows[i].day = 0 /\ calendarRows[i].sourceId = "source-e7"
    /\ calendarRows[1].status = "upcoming"
    /\ calendarRows[1].delivery = HealthEventDelivery("upcoming", NoPage)
    /\ calendarRows[1].arn = "arn:aws:health:::event/x/y/e7"
    /\ calendarRows[1].end = BatchNoTime
    /\ calendarRows[2].status = "completed"
    /\ calendarRows[2].delivery = NoDelivery
    /\ calendarRows[2].arn = "arn:aws:health:::event/x/y/e6"
    /\ calendarRows[2].affected = SuppliedAffected(<<>>)
    /\ TimestampModel!InstantPrecedes(calendarRows[2].start.value, calendarRows[1].start.value)
    /\ CalendarRows(<<batchPublished[2], batchPublished[1]>>) = calendarRows

IgnoredCategoryHasNoResult == (phase \in {"load", "done"}) /\ result = "ignored" =>
    /\ NoStaleItemOutput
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
    /\ eventArn = "arn:aws:health:::event/x/y/e1"
    /\ eventSourceIndex = 2
    /\ eventRegion = "us-west-2"
    /\ eventStatus = "scheduled"
    /\ eventDelivery = HealthEventDelivery("open", NoPage)
    /\ eventTarget = <<OrdinaryResource("n1")>>
    /\ eventAffected = SuppliedAffected(<<OrdinaryResource("n1")>>)
    /\ eventStart = [present |-> TRUE, value |-> 12]
    /\ eventEnd = [present |-> TRUE, value |-> 13]
    /\ eventDuration = [present |-> TRUE, value |-> 1]
ReachedImmediateTimestampRejection ==
    /\ phase = "load"
    /\ cursor = 4
    /\ InputRecords[1] = InputRecords[2]
    /\ ExpectedOutcomes[1] = "scheduled"
    /\ ExpectedOutcomes[2] = "scheduled"
    /\ ExpectedOutcomes[3] = "invalidTimestamp"
    /\ InputRecords[3].startValid
    /\ InputRecords[3].end.present
    /\ InputRecords[3].end.wire = "2031-02-30T13:00:00Z"
    /\ ~InputRecords[3].end.valid
    /\ InputRecords[1].arn = InputRecords[3].arn
    /\ InputRecords[1].region = InputRecords[3].region
    /\ InputRecords[1].affected = InputRecords[3].affected
    /\ InputRecords[3].category = "scheduled"
    /\ result = "rejected"
    /\ recordError = RecordError("invalidTimestamp", "End")
    /\ eventSourceIndex = 0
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
    /\ eventArn = "arn:aws:health:::event/x/y/e7"
    /\ eventSourceIndex = 10
    /\ eventRegion = "ca-central-1"
    /\ eventStatus = "upcoming"
    /\ eventTarget = <<OrdinaryResource("n7")>>
    /\ eventAffected = SuppliedAffected(<<OrdinaryResource("n7")>>)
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
    /\ eventArn = "arn:aws:health:::event/x/y/e2"
    /\ eventSourceIndex = 4
    /\ eventRegion = "us-east-1"
    /\ eventStatus = "upcoming"
    /\ eventDelivery = NoDelivery
    /\ eventTarget = <<>>
    /\ eventAffected = NoAffected
    /\ eventStart = [present |-> TRUE, value |-> 14]
    /\ eventEnd = [present |-> TRUE, value |-> 14]
    /\ eventDuration = [present |-> TRUE, value |-> 0]
ReachedAcceptedRecovery ==
    /\ phase = "load"
    /\ cursor = 5
    /\ evaluated = <<"scheduled", "scheduled", "invalidTimestamp", "scheduled">>
    /\ InputRecords[3].category = "scheduled"
    /\ HasMalformedEnd(InputRecords[3])
    /\ InputRecords[4].category = "scheduled"
    /\ InputRecords[4].startValid
    /\ ~HasMalformedEnd(InputRecords[4])
    /\ current = [present |-> TRUE, data |-> InputRecords[4]]
    /\ result = "scheduled"
    /\ rejectReason = "none"
    /\ successCount = 3
    /\ eventArn = InputRecords[4].arn
    /\ eventSourceIndex = 4
    /\ eventRegion = InputRecords[4].region
    /\ eventStatus = InputRecords[4].status
    /\ eventTarget = <<>>
    /\ eventAffected = NoAffected
    /\ eventStart = [present |-> TRUE, value |-> InputRecords[4].startUtc]
    /\ eventEnd = [present |-> TRUE, value |-> InputRecords[4].end.value]
    /\ eventDuration = [present |-> TRUE, value |-> InputRecords[4].end.value - InputRecords[4].startUtc]
NotReachedHappy == ~ReachedRepeatedSuccess
NotReachedFailure == ~ReachedImmediateTimestampRejection
NotReachedEdge == ~ReachedAbsentTargetRecord
NotReachedUnknownEnd == ~ReachedRepeatedUnknownEnd
ReachedRestartReplay ==
    /\ phase = "load"
    /\ cursor = 2
    /\ restartCount = 1
    /\ ~restartPending
    /\ restartAccepted
    /\ restartSourceId = "source-e1"
    /\ result = "scheduled"
    /\ rejectReason = "none"
    /\ evaluated = <<"scheduled">>
    /\ successCount = 1
    /\ current = [present |-> TRUE, data |-> InputRecords[1]]
    /\ eventSourceIndex = 1
    /\ eventSourceId = restartSourceId
    /\ eventArn = "arn:aws:health:::event/x/y/e1"
    /\ eventTarget = <<OrdinaryResource("n1")>>
    /\ eventStart = [present |-> TRUE, value |-> 12]
    /\ eventEnd = [present |-> TRUE, value |-> 13]
    /\ eventDuration = [present |-> TRUE, value |-> 1]

NotReachedRestartReplay == ~ReachedRestartReplay
NotReachedRecovery == ~ReachedAcceptedRecovery
NotReachedBatchHappy == ~ReachedBatchHappy
NotReachedBatchFailure == ~ReachedBatchFailure
NotReachedBatchRecovery == ~ReachedBatchRecovery
NotReachedBatchMissingTarget == ~ReachedBatchMissingTarget
NotReachedBatchReplay == ~ReachedBatchReplay
NotReachedBatchEmptyFirstSetterRejection == ~ReachedBatchEmptyFirstSetterRejection
NotReachedConstructionCountByteTie == ~ReachedConstructionCountByteTie
NotReachedBatchAggregatePlusOne == ~ReachedBatchAggregatePlusOne
NotReachedCalendarSameArnTargetOrder == ~ReachedCalendarSameArnTargetOrder
NotReachedCalendarPartialPage == ~ReachedCalendarPartialPage
NotReachedCalendarObservedResources == ~ReachedCalendarObservedResources

EventuallyRepeatedSuccess == <>ReachedRepeatedSuccess
EventuallyImmediateTimestampRejection == <>ReachedImmediateTimestampRejection
EventuallyAbsentTargetRecord == <>ReachedAbsentTargetRecord
EventuallyAcceptedRecovery == <>ReachedAcceptedRecovery
EventuallyRepeatedUnknownEnd == <>ReachedRepeatedUnknownEnd
EventuallyBatchHappy == <>ReachedBatchHappy
EventuallyBatchReplay == <>ReachedBatchReplay
EventuallyBatchEmptyFirstSetterRejection == <>ReachedBatchEmptyFirstSetterRejection
EventuallyConstructionCountByteTie == <>ReachedConstructionCountByteTie
EventuallyBatchFailure == <>ReachedBatchFailure
EventuallyBatchRecovery == <>ReachedBatchRecovery
EventuallyBatchMissingTarget == <>ReachedBatchMissingTarget
EventuallyBatchAggregateRejection == <>ReachedBatchAggregateRejection
EventuallyBatchAggregatePlusOne == <>ReachedBatchAggregatePlusOne
EventuallyBatchAggregateRecovery == <>ReachedBatchAggregateRecovery
EventuallyBatchRecordLimit == <>ReachedBatchRecordLimit
EventuallyConstructionArnRejection ==
    <>(ReachedConstructionRejection(7, "invalidArn") /\ constructionCursor = 2 /\
       BatchInput(7) = <<1, 12, 4>> /\ ConstructionAdmission(12).pulled = 0 /\
       batchFailureReason = "recordLimit")
EventuallyConstructionArnRegionRejection ==
    <>(ReachedConstructionArnFieldRejection(21, 24) /\
       ArnFields(BadArnRegion).region = "us west" /\ ArnFields(BadArnRegion).account = "")
EventuallyConstructionArnAccountRejection ==
    <>(ReachedConstructionArnFieldRejection(22, 25) /\
       ArnFields(BadArnAccount).region = "us-west-2" /\ ArnFields(BadArnAccount).account = "bogus")
EventuallyCalendarRetainsArnFields ==
    <>(batchPhase = "published" /\ batchAttempt = 23 /\ calendarRows[1].arn = ValidArnFields)
EventuallyConstructionSourceRejection == <>ReachedConstructionRejection(8, "invalidSource")
EventuallyBatchIntervalRejection == <>ReachedBatchAdmissionFailure(9, 1, "invalidInterval")
EventuallyBatchAggregateTargetLimit == <>ReachedBatchAdmissionFailure(10, 2, "aggregateTargetLimit")
EventuallyConstructionEventTargetLimit ==
    <>(ReachedConstructionRejection(11, "eventTargetLimit") /\ ConstructionAdmission(15).pulled = MaxEventTargets + 1)
EventuallyBatchEventEvidenceLimit == <>ReachedBatchAdmissionFailure(12, 1, "eventEvidenceLimit")
EventuallyConstructionResourceEvidenceLimit ==
    <>(ReachedConstructionRejection(13, "resourceEvidenceLimit") /\ ConstructionAdmission(17).pulled = MaxEventTargets)
EventuallyConstructionByteLimitBeforeCount == <>ReachedConstructionByteLimitBeforeCount
EventuallyBatchAtMetadataByteLimit == <>ReachedBatchAtMetadataByteLimit
EventuallyBatchAtResourceByteLimit == <>ReachedBatchAtResourceByteLimit
EventuallyConstructionSourceLengthRejection == <>ReachedConstructionSourceLengthRejection
EventuallyBatchOrderedAtRecordLimit == <>ReachedBatchOrderedAtRecordLimit
EventuallyCalendarArnTieBreak == <>ReachedCalendarArnTieBreak
EventuallyCalendarStatusTieBreak == <>ReachedCalendarStatusTieBreak
EventuallyCalendarAffectedPresenceOrder == <>ReachedCalendarAffectedPresenceOrder
EventuallyCalendarResourceIdentity == <>ReachedCalendarResourceIdentity
EventuallyCalendarSameArnTargetOrder == <>ReachedCalendarSameArnTargetOrder
EventuallyCalendarPartialPage == <>ReachedCalendarPartialPage
EventuallyCalendarFullPageAndOrder == <>ReachedCalendarFullPageAndOrder
EventuallyCalendarAbsentPage == <>ReachedCalendarAbsentPage
EventuallyLambdaReplay == <>ReachedLambdaReplay
EventuallyMalformedPagesRejected ==
    /\ <>ReachedConstructionPageRejection(27, <<0, 10>>)
    /\ <>ReachedConstructionPageRejection(28, <<1, 0>>)
    /\ <>ReachedConstructionPageRejection(29, <<11, 10>>)
EventuallyCalendarStatusCodeOrder == <>ReachedCalendarStatusCodeOrder
EventuallyCalendarObservedResources == <>ReachedCalendarObservedResources

=============================================================================
