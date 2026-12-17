---- MODULE AssessmentMeter ----
EXTENDS Integers, FiniteSets, Sequences

VARIABLES phase, request, drafts, currentRows, committedRows, committedWatermark,
          committedPolicy, runs, rejections
vars == <<phase, request, drafts, currentRows, committedRows, committedWatermark,
          committedPolicy, runs, rejections>>

BucketMs == 2
SecondMs == 1000
MinuteMs == 60 * SecondMs
FiveMinuteMs == 5 * MinuteMs
HourMs == 60 * MinuteMs
DayMs == 24 * HourMs
BoundaryStart == 4
WindowEnd == BoundaryStart + 1
LateWatermark == WindowEnd + 3
ClockMax == DayMs
ClockMin == -ClockMax
ClockInRange(t) == ClockMin <= t /\ t <= ClockMax
BelowClockMin == ClockMin - 1
NoEpoch == BelowClockMin - 1
MaxPoints == 4
MaxRuns == 4
Conflict == 2
Statuses == {"Unverified", "Delayed", "Missing", "Partial", "Active", "IdleZero"}
Artifacts == {"meter-A", "meter-B", "meter-B-remaining", "meter-A-recovered", "meter-B-recovered"}
TimestampUnits == {"Millis", "Seconds"}
DefaultProvenance == "original-source-evidence"
AlternateProvenance == "alternate-source-evidence"
ValidAlarmProvenance == "arn:aws:cloudwatch:us-east-1:123456789012:alarm:test"
MalformedAlarmProvenance == "arn:aws:cloudwatch:us-east-1:123456789012:alarm"
MetricData == "cloudwatch:GetMetricData"
MetricStatistics == "cloudwatch:GetMetricStatistics"
MetricSources == {MetricData, MetricStatistics}
LocalSources == {DefaultProvenance, AlternateProvenance}
ProvenanceIds == LocalSources \cup MetricSources \cup {ValidAlarmProvenance, MalformedAlarmProvenance}
ObservedOrigin == <<0>>
DerivedOrigin == <<1>>
UnknownOrigin == <<2>>
AbsentOrigin == <<>>
NamedOrigins == {ObservedOrigin, DerivedOrigin, UnknownOrigin}
MetricOrigin(start, days, ms) == <<3, start, <<days + (ms \div DayMs), ms % DayMs>>>>
IsMetricOrigin(origin) == IF Len(origin) = 3 THEN origin[1] = 3 ELSE FALSE
OriginAge(origin) ==
    LET at == origin[3]
        start == origin[2]
        days == at[1] - (start \div DayMs)
        delta == at[2] - (start % DayMs)
    IN IF delta < 0 THEN <<days - 1, delta + DayMs>> ELSE <<days, delta>>
AgeBefore(age, day, ms) == age[1] < day \/ (age[1] = day /\ age[2] < ms)
GeneralWatermarks == {0, BoundaryStart - 1, BoundaryStart, WindowEnd, LateWatermark}
ClockRejections == {"InvalidWatermark", "StaleWatermark", "WatermarkConflict"}
SourceRejections == {"InvalidProvenance", "BucketMs", "UnalignedStart", "Malformed"}
AttemptRejections == {"InvalidWindow"} \cup SourceRejections \cup ClockRejections
SampleRejections == {"WindowStart", "WindowEnd", "FutureSample", "SecondsNotAligned"}

Window(first, last, width) == [start |-> first, end |-> last, width |-> width]
Policy(w, lagBound) == [window |-> w, lag |-> lagBound]
DefaultWindow == Window(0, WindowEnd - 1, BucketMs)
DefaultPolicy == Policy(DefaultWindow, 2)
NoPolicy == Policy(DefaultWindow, -1)
BucketFor(w, t) == (t - w.start) \div w.width
BucketIds(w) == 0..BucketFor(w, w.end)
BucketIndex(t) == BucketFor(DefaultWindow, t)
BoundaryBucket == BucketIndex(BoundaryStart)
WindowAdmitted(w) == w.end < ClockMax
WindowClose(w) == w.end + 1
WindowClosedAt(w, clock) == clock >= WindowClose(w)
InsideWindow(w, t) == w.start <= t /\ t <= w.end
ClippedMetricTail(w, origin) == IsMetricOrigin(origin) /\ (WindowClose(w) - w.start) % w.width # 0

Point(t, v) == [timestamp |-> t, value |-> v]
Zero(t) == Point(t, 0)
ZeroSequence == <<Zero(0), Zero(2), Zero(BoundaryStart)>>
HappySequence == Append(ZeroSequence, Zero(BoundaryStart))
PermutedSequence == <<Zero(2), Zero(BoundaryStart), Zero(0), Zero(BoundaryStart)>>
BoundarySequence == <<Zero(BoundaryStart - 1), Zero(BoundaryStart), Zero(BoundaryStart)>>
TailSequence == <<Zero(BoundaryStart)>>
EndPoint == Zero(WindowEnd)
GeneralPoints == {Point(t, v) : t \in {0, 2, BoundaryStart}, v \in {0, 1}}
                 \cup {Zero(1), Zero(BoundaryStart - 1), EndPoint}

Source(artifact, sourceTrusted, points) ==
    [artifact |-> artifact, timestamp_unit |-> "Millis", provenance |-> DefaultProvenance,
     origin |-> ObservedOrigin, trusted |-> sourceTrusted, points |-> points]
Frame(series, clock, policy) == [series |-> series, watermark |-> clock, policy |-> policy]
Fixture(artifact, sourceTrusted, clock, points) ==
    Frame(<<Source(artifact, sourceTrusted, points)>>, clock, DefaultPolicy)
LegacyFixtures == <<Fixture("meter-A", TRUE, WindowEnd, ZeroSequence),
                    Fixture("meter-A", TRUE, WindowEnd + 1, HappySequence),
                    Fixture("meter-A", TRUE, WindowEnd + 1, PermutedSequence),
                    Fixture("meter-A", TRUE, WindowEnd + 1, TailSequence),
                    Fixture("meter-B", FALSE, WindowEnd + 1, ZeroSequence),
                    Fixture("meter-B", TRUE, WindowEnd, <<EndPoint>>),
                    Fixture("meter-B", TRUE, WindowEnd + 1, ZeroSequence),
                    Fixture("meter-A", TRUE, WindowEnd + 1, Append(BoundarySequence, EndPoint)),
                    Fixture("meter-A", TRUE, BoundaryStart - 1, ZeroSequence),
                    Fixture("meter-A", TRUE, WindowEnd, <<>>),
                    Fixture("meter-A", TRUE, LateWatermark, ZeroSequence),
                    Fixture("meter-A", TRUE, WindowEnd + 1, <<Zero(0), Zero(2), Point(BoundaryStart, 1)>>),
                    Fixture("meter-A", TRUE, WindowEnd - 1, ZeroSequence),
                    Fixture("meter-A", TRUE, WindowEnd, HappySequence),
                    Fixture("meter-A", TRUE, WindowEnd, PermutedSequence),
                    Fixture("meter-A", TRUE, WindowEnd - 1, HappySequence)>>

MixedFrame(clock, first, second) == Frame(<<first, second>>, clock, Policy(DefaultWindow, 3))
MissingBucketSequence == <<Zero(0), Zero(BoundaryStart)>>
MixedFixtures == <<MixedFrame(WindowEnd, Source("meter-A", TRUE, ZeroSequence),
                                         Source("meter-B", TRUE, ZeroSequence)),
                   MixedFrame(WindowEnd + 1, Source("meter-A", TRUE, MissingBucketSequence),
                                             Source("meter-B-remaining", TRUE, ZeroSequence)),
                   MixedFrame(WindowEnd, Source("meter-A", TRUE, ZeroSequence),
                                         Source("meter-B", TRUE, Append(ZeroSequence, EndPoint))),
                   MixedFrame(LateWatermark, Source("meter-A-recovered", TRUE, ZeroSequence),
                                        Source("meter-B-recovered", TRUE, ZeroSequence))>>

ReplayFrame(clock, p) == Frame(<<Source("meter-A", TRUE, <<Zero(2)>>)>>, clock, p)
ReplayWindow == Window(1, 2, 4)
ReplayPolicy == Policy(ReplayWindow, 4)
StartChanged == [ReplayPolicy EXCEPT !.window.start = 0]
EndChanged == [ReplayPolicy EXCEPT !.window.end = 3]
WidthChanged == [ReplayPolicy EXCEPT !.window.width = 5]
LagChanged == [ReplayPolicy EXCEPT !.lag = 5]
LaterPolicy == [StartChanged EXCEPT !.lag = 5]
ReplayFixtures == <<ReplayFrame(WindowEnd + 1, ReplayPolicy),
                    ReplayFrame(WindowEnd + 1, StartChanged),
                    ReplayFrame(WindowEnd + 1, EndChanged),
                    ReplayFrame(WindowEnd + 1, WidthChanged),
                    ReplayFrame(WindowEnd + 1, LagChanged),
                    ReplayFrame(LateWatermark, LaterPolicy)>>

MaximumFrame(last, clock) ==
    Frame(<<Source("meter-A", TRUE, <<Zero(last)>>)>>, clock, Policy(Window(last, last, 1), 0))
MaximumFixtures == <<MaximumFrame(ClockMax - 1, ClockMax - 1),
                     MaximumFrame(ClockMax, ClockMax),
                     MaximumFrame(ClockMax - 1, ClockMax)>>

SuccessFixture == 1
BaseFixtures == LegacyFixtures \o MixedFixtures \o ReplayFixtures \o MaximumFixtures
MissingConflictFixture == Len(BaseFixtures) + 1
EmptySuccessFixture == MissingConflictFixture + 1
EmptyFixture == EmptySuccessFixture + 1
StandardFixtures == BaseFixtures \o <<Fixture("meter-A", TRUE, WindowEnd, MissingBucketSequence),
                                      LegacyFixtures[SuccessFixture],
                                      Frame(<<>>, WindowEnd + 1, DefaultPolicy)>>
IdentityReplayFrame ==
    Frame(<<Source("meter-A", TRUE, <<Zero(0)>>)>>, BucketMs, Policy(Window(0, 1, BucketMs), BucketMs))
IdentitySuccessFixture == Len(StandardFixtures) + 1
TimestampUnitFixture == IdentitySuccessFixture + 1
ProvenanceFixture == TimestampUnitFixture + 1
ReplayRecoveryFrame ==
    LET idle == IdentityReplayFrame.series[1]
        active == [idle EXCEPT !.points = <<Point(0, 1)>>]
    IN [IdentityReplayFrame EXCEPT !.series = <<active, idle>>]
ReplayRecoverySuccessFixture == ProvenanceFixture + 1
ReorderedFixture == ReplayRecoverySuccessFixture + 1
EmptyConflictFixture == ReorderedFixture + 1
AlignedSecondsFixture == EmptyConflictFixture + 1
MisalignedSecondsFixture == AlignedSecondsFixture + 1
SecondsFixtures ==
    LET aligned == [Source("meter-A", TRUE, <<Zero(SecondMs)>>) EXCEPT !.timestamp_unit = "Seconds"]
        millis == Source("meter-B", TRUE, <<Zero(SecondMs + 1)>>)
        w == Window(SecondMs, SecondMs + 1, BucketMs)
        accepted == Frame(<<aligned, millis>>, WindowClose(w), Policy(w, 1))
    IN <<accepted, [accepted EXCEPT !.watermark = @ + 1, !.series[2].timestamp_unit = "Seconds"]>>
NegativeEpochFixture == MisalignedSecondsFixture + 1
BelowMinimumFixture == NegativeEpochFixture + 1
AboveMaximumFixture == BelowMinimumFixture + 1
ClockFixtures ==
    LET w == Window(-3, -2, BucketMs)
        accepted == Frame(<<Source("meter-A", TRUE, <<Zero(w.end)>>)>>, WindowClose(w), Policy(w, 0))
    IN <<accepted, [accepted EXCEPT !.watermark = BelowClockMin],
                   [accepted EXCEPT !.watermark = ClockMax + 1]>>
ValidAlarmFixture == AboveMaximumFixture + 1
MalformedAlarmFixture == ValidAlarmFixture + 1
AlarmFixtures ==
    LET width == 10 * SecondMs
        w == Window(1, width, width)
        source == [Source("meter-A", TRUE, <<Zero(w.start)>>) EXCEPT !.provenance = ValidAlarmProvenance]
        accepted == Frame(<<source>>, WindowClose(w), Policy(w, width))
    IN <<accepted, [accepted EXCEPT !.watermark = @ + 1, !.series[1].provenance = MalformedAlarmProvenance]>>
PrecedenceSuccessFixture == MalformedAlarmFixture + 1
DirectEarlyFutureFixture == PrecedenceSuccessFixture + 1
WireEarlyFutureFixture == DirectEarlyFutureFixture + 1
DirectBadEmptyFixture == WireEarlyFutureFixture + 1
WireBadEmptyFixture == DirectBadEmptyFixture + 1
DirectBadSourceWithFutureFixture == WireBadEmptyFixture + 1
WireBadSourceWithFutureFixture == DirectBadSourceWithFutureFixture + 1
BeforeBoundarySequence == <<Zero(0), Zero(2)>>
PrecedenceFixtures ==
    LET first == Source("meter-A", TRUE, ZeroSequence)
        prefix == [first EXCEPT !.points = BeforeBoundarySequence]
        bad == [Source("meter-B", TRUE, <<>>) EXCEPT !.provenance = MalformedAlarmProvenance]
        earlyFuture == Frame(<<first, bad>>, BoundaryStart - 1, DefaultPolicy)
        badEmpty == Frame(<<first, bad>>, WindowEnd, DefaultPolicy)
        sameSeries == Frame(<<prefix, [bad EXCEPT !.points = TailSequence]>>,
                            BoundaryStart - 1, DefaultPolicy)
    IN <<LegacyFixtures[SuccessFixture], earlyFuture, earlyFuture, badEmpty, badEmpty, sameSeries, sameSeries>>

MetricFrame(w, origin, points) ==
    LET source == [Source("meter-A", TRUE, points) EXCEPT !.provenance = MetricData, !.origin = origin]
    IN Frame(<<source>>, WindowClose(w), Policy(w, w.width))
MetricZeroFrame(start, width, requestedStart, day, ms) ==
    MetricFrame(Window(start, start + width - 1, width),
                MetricOrigin(requestedStart, day, ms), <<Zero(start)>>)
AfterMetricFrame(before, after) ==
    IF before.watermark < after.watermark THEN after
    ELSE [after EXCEPT !.watermark = before.watermark + 1]
MetricCase(name, before, after, outcome) ==
    [name |-> name, frames |-> <<before, AfterMetricFrame(before, after)>>, outcome |-> outcome, missing |-> 0]
OriginCase(name, raw, origin, outcome) ==
    MetricCase(name, raw, [raw EXCEPT !.series[1].origin = origin], outcome)
CutoverCase(name, day, ms, start, width, nextStart, nextWidth, outcome) ==
    LET requestedStart == start + SecondMs
        before == MetricZeroFrame(start, width, requestedStart, day, start + ms + SecondMs - 1)
        after == MetricZeroFrame(nextStart, nextWidth, requestedStart, day, start + ms + SecondMs)
    IN MetricCase(name, before, after, outcome)
MetricCases ==
    LET raw == MetricZeroFrame(0, MinuteMs, SecondMs, 0, MinuteMs)
        older == MetricOrigin(2 * MinuteMs, 20, 2 * MinuteMs)
        tail == <<Zero(FiveMinuteMs)>>
        truncated == MetricFrame(Window(2 * MinuteMs, 7 * MinuteMs - 1, FiveMinuteMs), older, tail)
        corrected == [truncated EXCEPT !.policy.window.start = 0,
                         !.policy.window.end = 2 * FiveMinuteMs - 1, !.watermark = 2 * FiveMinuteMs]
        full == MetricZeroFrame(0, 10 * SecondMs, 0, 0, 0)
        clipped == MetricFrame(Window(0, 7 * SecondMs - 1, 10 * SecondMs), full.series[1].origin, <<Zero(0)>>)
        statistics == [MetricZeroFrame(0, 20 * SecondMs, 0, 0, 3 * HourMs - 1)
                       EXCEPT !.series[1].provenance = MetricStatistics]
        expired == [statistics EXCEPT !.series[1].origin = MetricOrigin(0, 0, 3 * HourMs)]
        cutover == MetricCase("statistics-20s-cutover", statistics, expired, "BucketMs")
        recovered == [MetricZeroFrame(0, MinuteMs, 0, 0, 3 * HourMs) EXCEPT !.series[1].provenance = MetricStatistics]
    IN <<OriginCase("filled", raw, DerivedOrigin, "Unverified"),
         OriginCase("unknown", raw, UnknownOrigin, "Unverified"),
         OriginCase("observed", raw, ObservedOrigin, "InvalidProvenance"),
         OriginCase("legacy-wire", raw, AbsentOrigin, "Malformed"),
         CutoverCase("3h-period", 0, 3 * HourMs, 30 * SecondMs, 30 * SecondMs,
                     30 * SecondMs, 30 * SecondMs, "BucketMs"),
         CutoverCase("3h-corrected", 0, 3 * HourMs, 30 * SecondMs, 30 * SecondMs,
                     0, MinuteMs, "IdleZero"),
         CutoverCase("15d-start", 15, 0, 2 * MinuteMs, FiveMinuteMs,
                     2 * MinuteMs, FiveMinuteMs, "UnalignedStart"),
         CutoverCase("15d-period", 15, 0, 0, 6 * MinuteMs, 0, 6 * MinuteMs, "BucketMs"),
         CutoverCase("15d-corrected", 15, 0, 2 * MinuteMs, FiveMinuteMs, 0, FiveMinuteMs, "IdleZero"),
         CutoverCase("63d-start", 63, 0, 2 * FiveMinuteMs, HourMs,
                     2 * FiveMinuteMs, HourMs, "UnalignedStart"),
         CutoverCase("63d-period", 63, 0, 0, 65 * MinuteMs, 0, 65 * MinuteMs, "BucketMs"),
         CutoverCase("63d-corrected", 63, 0, 2 * FiveMinuteMs, HourMs, 0, HourMs, "IdleZero"),
         MetricCase("20d-truncated", raw, truncated, "UnalignedStart"),
         [MetricCase("20d-corrected", raw, corrected, "Partial") EXCEPT !.missing = 1],
         MetricCase("10s-clipped-tail", full, clipped, "Partial"),
         [cutover EXCEPT !.frames = Append(@, recovered)]>>
RECURSIVE MetricStepsThrough(_)
MetricStepsThrough(n) ==
    IF n = 0 THEN <<>>
    ELSE MetricStepsThrough(n - 1) \o [j \in 1..Len(MetricCases[n].frames) |-> <<n, j>>]
MetricSteps == MetricStepsThrough(Len(MetricCases))
MetricFixtures == [i \in DOMAIN MetricSteps |-> MetricCases[MetricSteps[i][1]].frames[MetricSteps[i][2]]]
MetricFirst == WireBadSourceWithFutureFixture + 1
MetricWireFirst == MetricFirst + Len(MetricFixtures)
MetricIds == MetricFirst..(MetricWireFirst + Len(MetricFixtures) - 1)
MetricStepAt(k) == MetricSteps[1 + ((k - MetricFirst) % Len(MetricFixtures))]
MetricCaseAt(k) == MetricCases[MetricStepAt(k)[1]]
MetricStage(k) == MetricStepAt(k)[2]
MetricStartIds == {k \in MetricIds : MetricStage(k) = 1 /\
    (k >= MetricWireFirst \/ MetricCaseAt(k).name # "legacy-wire")}

Fixtures == StandardFixtures \o <<IdentityReplayFrame,
                                 [IdentityReplayFrame EXCEPT !.series[1].timestamp_unit = "Seconds"],
                                 [IdentityReplayFrame EXCEPT !.series[1].provenance = AlternateProvenance],
                                 ReplayRecoveryFrame,
                                 [ReplayRecoveryFrame EXCEPT !.series = <<@[2], @[1]>>],
                                 [ReplayRecoveryFrame EXCEPT !.series = <<>>]>>
            \o SecondsFixtures \o ClockFixtures \o AlarmFixtures \o PrecedenceFixtures \o MetricFixtures
FixtureAt(k) == Fixtures[IF k >= MetricWireFirst THEN k - Len(MetricFixtures) ELSE k]
LegacyLast == Len(LegacyFixtures)
MixedLast == LegacyLast + Len(MixedFixtures)
ReplayLast == MixedLast + Len(ReplayFixtures)
LegacyIds == (1..LegacyLast) \cup {MissingConflictFixture}
MixedIds == (LegacyLast + 1)..MixedLast
ReplayIds == (MixedLast + 1)..ReplayLast
MaximumIds == (ReplayLast + 1)..Len(BaseFixtures)
EmptyReplacementIds == {EmptySuccessFixture, EmptyFixture}
IdentityReplayIds == IdentitySuccessFixture..ProvenanceFixture
ReplayRecoveryIds == ReplayRecoverySuccessFixture..EmptyConflictFixture
SecondsAlignmentIds == AlignedSecondsFixture..MisalignedSecondsFixture
ClockRangeIds == NegativeEpochFixture..AboveMaximumFixture
AlarmProvenanceIds == ValidAlarmFixture..MalformedAlarmFixture
PrecedenceIds == PrecedenceSuccessFixture..WireBadSourceWithFutureFixture
WireIds == {PrecedenceSuccessFixture, WireEarlyFutureFixture, WireBadEmptyFixture, WireBadSourceWithFutureFixture}
           \cup {k \in MetricIds : k >= MetricWireFirst}
FixtureFamily(k) ==
    CASE k \in LegacyIds -> LegacyIds
      [] k \in MixedIds -> MixedIds
      [] k \in ReplayIds -> ReplayIds
      [] k \in MaximumIds -> MaximumIds
      [] k \in EmptyReplacementIds -> EmptyReplacementIds
      [] k \in IdentityReplayIds -> IdentityReplayIds
      [] k \in ReplayRecoveryIds -> ReplayRecoveryIds
      [] k \in SecondsAlignmentIds -> SecondsAlignmentIds
      [] k \in ClockRangeIds -> ClockRangeIds
      [] k \in AlarmProvenanceIds -> AlarmProvenanceIds
      [] k \in PrecedenceIds -> PrecedenceIds
      [] k \in MetricIds -> IF MetricStage(k) < Len(MetricCaseAt(k).frames) THEN {k + 1} ELSE {}
Request(sourceTrusted, clock, policy, fixture) ==
    [trusted |-> sourceTrusted, watermark |-> clock, policy |-> policy, fixture |-> fixture]
FixtureRequest(k) ==
    LET f == FixtureAt(k)
        trusted == IF Len(f.series) = 0 THEN FALSE ELSE f.series[1].trusted
    IN Request(trusted, f.watermark, f.policy, k)
FixtureRequests(ids) == {FixtureRequest(k) : k \in ids}
GeneralRequests == {Request(sourceTrusted, clock, DefaultPolicy, 0) :
                       sourceTrusted \in BOOLEAN, clock \in GeneralWatermarks}
StandardRequests == GeneralRequests \cup FixtureRequests(1..Len(StandardFixtures))
Requests == StandardRequests \cup FixtureRequests((Len(StandardFixtures) + 1)..(MetricWireFirst + Len(MetricFixtures) - 1))
ClosedFixture == SuccessFixture
ConflictFixture == 14

Sources(r) == IF r.fixture = 0 THEN <<Source("meter-A", r.trusted, <<>>)>> ELSE FixtureAt(r.fixture).series
SeriesIds(r) == DOMAIN Sources(r)
Workflow == request.fixture # 0
WireInput == request.fixture \in WireIds
AttemptLimit == CASE ~Workflow -> 1
                  [] request.fixture \in MetricIds -> Len(MetricCaseAt(request.fixture).frames)
                  [] request.fixture \in SecondsAlignmentIds \cup AlarmProvenanceIds \cup PrecedenceIds -> 2
                  [] request.fixture \in MixedIds -> MaxRuns
                  [] OTHER -> 3
Attempts == Len(runs) + Len(rejections)
Collecting == phase \in {"ready", "collect"}
policy == request.policy
window == policy.window
watermark == request.watermark
WindowClosed == WindowClosedAt(window, watermark)
Buckets == BucketIds(window)
ExpectedBuckets == Cardinality(Buckets)
primary == drafts[1]
inputArtifact == IF 1 \in SeriesIds(request) THEN Sources(request)[1].artifact ELSE "None"
samples == primary.samples
slots == primary.slots
latest == primary.latest
present == primary.present
count == Len(samples)
duplicates == primary.duplicates
conflicts == primary.conflicts
boundaryHits == primary.boundaryHits
boundaryDuplicates == primary.boundaryDuplicates

Empty(w) == [i \in BucketIds(w) |-> -1]
TailOnlyZero == [Empty(DefaultWindow) EXCEPT ![BoundaryBucket] = 0]
EmptyDraft(w) == [slots |-> Empty(w), samples |-> <<>>, latest |-> NoEpoch, present |-> 0,
                  duplicates |-> 0, conflicts |-> 0, boundaryHits |-> 0, boundaryDuplicates |-> 0]
EmptyDrafts(r) == [k \in SeriesIds(r) |-> EmptyDraft(r.policy.window)]
BoundaryAt(w, i) == w = DefaultWindow /\ i = BoundaryBucket

Initial ==
    /\ phase = "ready"
    /\ drafts = EmptyDrafts(request)
    /\ currentRows = <<>>
    /\ committedRows = <<>>
    /\ committedWatermark = NoEpoch
    /\ committedPolicy = NoPolicy
    /\ runs = <<>>
    /\ rejections = <<>>

ReplayRecoveryInit == request = FixtureRequest(ReplayRecoverySuccessFixture) /\ Initial
WorkflowInit == request \in FixtureRequests(LegacyIds) /\ Initial
MixedInit == request \in FixtureRequests(MixedIds) /\ Initial
ReplayInit == request \in FixtureRequests(ReplayIds) /\ Initial
MaximumInit == request \in FixtureRequests(MaximumIds) /\ Initial
MissingConflictInit == request = FixtureRequest(SuccessFixture) /\ Initial
EmptyReplacementInit == request = FixtureRequest(EmptySuccessFixture) /\ Initial
IdentityReplayInit == request = FixtureRequest(IdentitySuccessFixture) /\ Initial
SecondsAlignmentInit == request = FixtureRequest(AlignedSecondsFixture) /\ Initial
NegativeEpochInit == request = FixtureRequest(NegativeEpochFixture) /\ Initial
MalformedArnInit == request = FixtureRequest(ValidAlarmFixture) /\ Initial
PrecedenceInit == request = FixtureRequest(PrecedenceSuccessFixture) /\ Initial
MetricInit == request \in FixtureRequests(MetricStartIds) /\ Initial
MetricTailAndPeriodInit ==
    /\ request \in FixtureRequests({k \in MetricStartIds :
        MetricCaseAt(k).name \in {"10s-clipped-tail", "statistics-20s-cutover"}})
    /\ Initial
Init == \/ (request \in StandardRequests /\ Initial)
        \/ ReplayRecoveryInit
        \/ IdentityReplayInit
        \/ SecondsAlignmentInit
        \/ NegativeEpochInit
        \/ MalformedArnInit
        \/ PrecedenceInit
        \/ MetricInit

Observe(k, s) ==
    LET d == drafts[k]
        t == s.timestamp
        i == BucketFor(window, t)
        prior == d.slots[i]
        newBucket == prior = -1
        newConflict == prior \in {0, 1} /\ prior # s.value
        boundary == BoundaryAt(window, i)
    IN /\ Len(d.samples) < MaxPoints
       /\ phase' = "collect"
       /\ drafts' = [drafts EXCEPT ![k] = [d EXCEPT
             !.slots[i] = IF newBucket THEN s.value ELSE IF newConflict THEN Conflict ELSE prior,
             !.present = @ + (IF newBucket THEN 1 ELSE 0),
             !.duplicates = @ + (IF newBucket THEN 0 ELSE 1),
             !.conflicts = @ + (IF newConflict THEN 1 ELSE 0),
             !.boundaryHits = @ + (IF boundary THEN 1 ELSE 0),
             !.boundaryDuplicates = @ + (IF boundary /\ ~newBucket THEN 1 ELSE 0),
             !.samples = Append(@, s),
             !.latest = IF @ < t THEN t ELSE @]]
       /\ UNCHANGED <<request, currentRows, committedRows, committedWatermark, committedPolicy, runs, rejections>>

Reject(t, reason, series, candidateRows) ==
    /\ phase' = "rejected"
    /\ currentRows' = <<>>
    /\ rejections' = Append(rejections,
         [inputArtifact |-> inputArtifact, priorRows |-> committedRows,
          priorWatermark |-> committedWatermark, priorPolicy |-> committedPolicy, priorRuns |-> Len(runs),
          policy |-> policy, timestamp |-> t, watermark |-> watermark, reason |-> reason,
          series |-> series, candidateRows |-> candidateRows])
    /\ UNCHANGED <<request, drafts, committedRows, committedWatermark, committedPolicy, runs>>

RejectAttempt(reason) == Reject(NoEpoch, reason, 0, <<>>)
BaseAlignment(width, provenance) ==
    CASE width > 0 /\ width % MinuteMs = 0 -> MinuteMs
      [] width \in {10 * SecondMs, 20 * SecondMs, 30 * SecondMs} -> width
      [] width \in {SecondMs, 5 * SecondMs} /\ provenance \in MetricSources -> width
      [] OTHER -> 0
MetricError(w, origin, base) ==
    LET age == OriginAge(origin)
    IN IF age[1] < 0 \/ origin[2] > w.end THEN "InvalidProvenance"
       ELSE IF base = 0 THEN "BucketMs"
       ELSE LET alignment == IF AgeBefore(age, 0, 3 * HourMs) THEN base
                             ELSE IF AgeBefore(age, 15, 0) THEN MinuteMs
                             ELSE IF AgeBefore(age, 63, 0) THEN FiveMinuteMs
                             ELSE HourMs
            IN IF w.width % alignment # 0 THEN "BucketMs"
               ELSE IF w.start # origin[2] - (origin[2] % alignment) THEN "UnalignedStart"
               ELSE "None"
SourceError(source, w) ==
    LET id == source.provenance
        origin == source.origin
        metric == id \in MetricSources
        base == BaseAlignment(w.width, id)
    IN IF origin = AbsentOrigin THEN "Malformed"
       ELSE IF id = MalformedAlarmProvenance THEN "InvalidProvenance"
       ELSE IF IsMetricOrigin(origin) THEN
            IF metric THEN MetricError(w, origin, base) ELSE "InvalidProvenance"
       ELSE IF metric /\ origin = ObservedOrigin THEN "InvalidProvenance"
       ELSE IF id \in LocalSources THEN "None"
       ELSE IF base = 0 THEN "BucketMs"
       ELSE IF metric /\ w.start % base # 0 THEN "UnalignedStart"
       ELSE "None"
SourceAdmitted(source, w) == SourceError(source, w) = "None"
TrustedSource(source) ==
    /\ source.trusted
    /\ IF source.provenance \in MetricSources THEN IsMetricOrigin(source.origin) ELSE source.origin = ObservedOrigin
WindowSampleError(t) ==
    IF t < window.start THEN "WindowStart"
    ELSE IF t > window.end THEN "WindowEnd"
    ELSE IF t > watermark THEN "FutureSample"
    ELSE "None"
Receive(k, s) ==
    LET t == s.timestamp
        reason == IF Sources(request)[k].timestamp_unit = "Seconds" /\ t % SecondMs # 0
                  THEN "SecondsNotAligned" ELSE WindowSampleError(t)
    IN IF reason = "None" THEN Observe(k, s) ELSE Reject(t, reason, k, <<>>)

SeriesComplete(k) ==
    LET source == Sources(request)[k]
        seen == Len(drafts[k].samples)
    IN IF Len(source.points) = 0 THEN SourceAdmitted(source, window) ELSE seen = Len(source.points)
PendingSeries == {k \in SeriesIds(request) : ~SeriesComplete(k)}
ReceiveNext ==
    IF Workflow
    THEN LET pending == PendingSeries
         IN \E k \in pending :
             /\ \A j \in pending : k <= j
             /\ LET source == Sources(request)[k]
                    seen == Len(drafts[k].samples)
                    error == SourceError(source, window)
                IN IF seen = 0 /\ error # "None" THEN Reject(NoEpoch, error, k, <<>>)
                   ELSE Receive(k, source.points[seen + 1])
    ELSE \E s \in GeneralPoints : Receive(1, s)

Late(d) ==
    IF d.present = ExpectedBuckets THEN watermark - WindowClose(window) > policy.lag
    ELSE d.latest # NoEpoch /\ watermark - d.latest > policy.lag
Nonzero(d) == \E i \in Buckets : d.slots[i] \in {1, Conflict}
Evidence(d, source) ==
    LET result == IF ~TrustedSource(source) THEN "Unverified"
                  ELSE IF Late(d) THEN "Delayed"
                  ELSE IF d.present = 0 THEN "Missing"
                  ELSE IF d.present < ExpectedBuckets THEN "Partial"
                  ELSE IF Nonzero(d) THEN "Active"
                  ELSE IF WindowClosed /\ ~ClippedMetricTail(window, source.origin) THEN "IdleZero" ELSE "Partial"
    IN [status |-> result, expected_buckets |-> ExpectedBuckets,
        present_buckets |-> d.present, missing_buckets |-> ExpectedBuckets - d.present,
        deduped_duplicates |-> d.duplicates, conflicting_buckets |-> d.conflicts]
Results ==
    [k \in SeriesIds(request) |->
        LET source == Sources(request)[k]
        IN [artifact |-> source.artifact, timestamp_unit |-> source.timestamp_unit,
            provenance |-> source.provenance, origin |-> source.origin, trusted |-> source.trusted,
            samples |-> drafts[k].samples, evidence |-> Evidence(drafts[k], source)]]
IdleRow(index, artifact, unit, provenance, origin, evidence) ==
    [series_index |-> index, artifact |-> artifact, timestamp_unit |-> unit,
     provenance |-> provenance, origin |-> origin, evidence |-> evidence]
DefaultIdleRow(index, artifact, evidence) ==
    IdleRow(index, artifact, "Millis", DefaultProvenance, ObservedOrigin, evidence)
IdleRows(series) ==
    LET positions == [k \in 1..Len(series) |-> k]
        kept == SelectSeq(positions, LAMBDA i : series[i].evidence.status = "IdleZero")
    IN [k \in 1..Len(kept) |->
        LET i == kept[k]
            row == series[i]
        IN IdleRow(i - 1, row.artifact, row.timestamp_unit, row.provenance, row.origin, row.evidence)]

Publish(results, rows) ==
    /\ phase' = "classified"
    /\ currentRows' = rows
    /\ committedRows' = rows
    /\ committedWatermark' = watermark
    /\ committedPolicy' = policy
    /\ runs' = Append(runs, [watermark |-> watermark, policy |-> policy, series |-> results])
    /\ UNCHANGED <<request, drafts, rejections>>

Classify ==
    /\ (~Workflow \/ PendingSeries = {})
    /\ IF watermark < committedWatermark THEN RejectAttempt("StaleWatermark")
       ELSE LET results == Results
                rows == IdleRows(results)
            IN IF watermark = committedWatermark /\ (policy # committedPolicy \/ rows # committedRows)
               THEN Reject(NoEpoch, "WatermarkConflict", 0, rows)
               ELSE Publish(results, rows)

DecodeError(reason, k, t) == [reason |-> reason, series |-> k, timestamp |-> t]
RECURSIVE FirstDecodeError(_, _)
FirstDecodeError(k, i) ==
    LET sources == Sources(request)
    IN IF k > Len(sources) THEN DecodeError("None", 0, NoEpoch)
       ELSE LET source == sources[k]
            IN IF i > Len(source.points)
               THEN LET error == SourceError(source, window)
                    IN IF error = "None" THEN FirstDecodeError(k + 1, 1) ELSE DecodeError(error, k, NoEpoch)
               ELSE LET t == source.points[i].timestamp
                        reason == WindowSampleError(t)
                    IN IF reason = "None" THEN FirstDecodeError(k, i + 1)
                       ELSE DecodeError(reason, k, t)

PrevalidateWire ==
    LET failure == FirstDecodeError(1, 1)
    IN IF failure.reason = "None" THEN (ReceiveNext \/ Classify)
       ELSE Reject(failure.timestamp, failure.reason, failure.series, <<>>)
AttemptStep ==
    /\ Collecting
    /\ IF ~WindowAdmitted(window) THEN RejectAttempt("InvalidWindow")
       ELSE IF ~ClockInRange(watermark) THEN RejectAttempt("InvalidWatermark")
       ELSE IF WireInput /\ phase = "ready" THEN PrevalidateWire
       ELSE (ReceiveNext \/ Classify)

Restart ==
    /\ ~Collecting
    /\ Attempts < AttemptLimit
    /\ request' \in FixtureRequests(FixtureFamily(request.fixture))
    /\ phase' = "ready"
    /\ drafts' = EmptyDrafts(request')
    /\ currentRows' = <<>>
    /\ UNCHANGED <<runs, committedRows, committedWatermark, committedPolicy, rejections>>

Next == AttemptStep \/ Restart \/ (~Collecting /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars



LastPublication == runs[Len(runs)]
LastRejection == rejections[Len(rejections)]
RowIds(rows) == [k \in 1..Len(rows) |-> rows[k].artifact]
OnlyArtifact(rows) == IF Len(rows) = 1 THEN rows[1].artifact ELSE "None"
idleArtifact == OnlyArtifact(currentRows)
committedArtifact == OnlyArtifact(committedRows)
Primary(run) ==
    LET row == run.series[1]
    IN [inputArtifact |-> row.artifact, trusted |-> row.trusted, samples |-> row.samples,
        evidence |-> row.evidence, watermark |-> run.watermark, idleArtifact |-> OnlyArtifact(IdleRows(run.series))]
LastRun == Primary(LastPublication)
CompleteZero ==
    [status |-> "IdleZero", expected_buckets |-> 3, present_buckets |-> 3,
     missing_buckets |-> 0, deduped_duplicates |-> 0, conflicting_buckets |-> 0]
SingleZero == [CompleteZero EXCEPT !.expected_buckets = 1, !.present_buckets = 1]

SeqToSet(seq) == {seq[k] : k \in 1..Len(seq)}

SampleSequence(points) ==
    /\ Len(points) \in 0..MaxPoints
    /\ \A k \in 1..Len(points) : ClockInRange(points[k].timestamp) /\ points[k].value \in {0, 1}
EvidenceType(e, w) ==
    LET n == Cardinality(BucketIds(w))
    IN e \in [status: Statuses, expected_buckets: {n}, present_buckets: 0..n,
              missing_buckets: 0..n, deduped_duplicates: 0..MaxPoints, conflicting_buckets: 0..n]
DraftType(d) ==
    /\ SampleSequence(d.samples)
    /\ d.slots \in [Buckets -> -1..Conflict]
    /\ (ClockInRange(d.latest) \/ d.latest = NoEpoch)
    /\ d.present \in 0..ExpectedBuckets
    /\ d.duplicates \in 0..Len(d.samples)
    /\ d.conflicts \in 0..d.present
    /\ d.boundaryHits \in 0..Len(d.samples)
    /\ d.boundaryDuplicates \in 0..d.boundaryHits
RowIdentityType(row) ==
    /\ row.artifact \in Artifacts
    /\ row.timestamp_unit \in TimestampUnits
    /\ row.provenance \in ProvenanceIds
    /\ IF IsMetricOrigin(row.origin)
       THEN /\ row.origin[2] \in 0..HourMs
            /\ row.origin[3][1] \in 0..63
            /\ row.origin[3][2] \in 0..(DayMs - 1)
       ELSE row.origin \in NamedOrigins
RowSequence(rows, p) ==
    IF Len(rows) = 0 THEN TRUE
    ELSE /\ Len(rows) \in 1..2
         /\ \A k \in 1..Len(rows) :
             /\ rows[k].series_index \in 0..1
             /\ k > 1 => rows[k - 1].series_index < rows[k].series_index
             /\ RowIdentityType(rows[k])
             /\ EvidenceType(rows[k].evidence, p.window)
             /\ rows[k].evidence.status = "IdleZero"
Policies == {r.policy : r \in Requests}
RejectionType(r) ==
    /\ r.inputArtifact \in Artifacts \cup {"None"}
    /\ r.priorRuns \in 0..MaxRuns
    /\ (ClockInRange(r.priorWatermark) \/ r.priorWatermark = NoEpoch)
    /\ r.priorPolicy \in Policies \cup {NoPolicy}
    /\ r.policy \in Policies
    /\ (ClockInRange(r.timestamp) \/ r.timestamp = NoEpoch)
    /\ (ClockInRange(r.watermark) \/ r.watermark \in {BelowClockMin, ClockMax + 1})
    /\ r.reason \in AttemptRejections \cup SampleRejections
    /\ r.series \in 0..2
    /\ RowSequence(r.priorRows, r.priorPolicy)
    /\ RowSequence(r.candidateRows, r.policy)
RunType(run) ==
    /\ run.policy \in Policies
    /\ ClockInRange(run.watermark)
    /\ Len(run.series) \in 0..2
    /\ \A k \in 1..Len(run.series) :
        LET row == run.series[k]
        IN /\ RowIdentityType(row)
           /\ row.trusted \in BOOLEAN
           /\ SampleSequence(row.samples)
           /\ EvidenceType(row.evidence, run.policy.window)

TypeOK ==
    /\ phase \in {"ready", "collect", "classified", "rejected"}
    /\ request \in Requests
    /\ DOMAIN drafts = SeriesIds(request)
    /\ \A k \in DOMAIN drafts : DraftType(drafts[k])
    /\ (ClockInRange(committedWatermark) \/ committedWatermark = NoEpoch)
    /\ committedPolicy \in Policies \cup {NoPolicy}
    /\ RowSequence(currentRows, policy)
    /\ RowSequence(committedRows, committedPolicy)
    /\ Attempts \in 0..AttemptLimit
    /\ Collecting => Attempts < AttemptLimit
    /\ \A k \in 1..Len(runs) : RunType(runs[k])
    /\ \A k \in 1..Len(rejections) : RejectionType(rejections[k])

ResetConsistent == (phase = "ready") => drafts = EmptyDrafts(request)

EarlierSeriesComplete(k) ==
    \A j \in 1..(k - 1) :
        LET source == Sources(request)[j]
        IN SourceAdmitted(source, window) /\ drafts[j].samples = source.points

PriorityConsistent ==
    /\ (phase = "collect") => (\E k \in DOMAIN drafts : Len(drafts[k].samples) > 0)
    /\ (phase = "classified" /\ Workflow) => PendingSeries = {}
    /\ Workflow => \A k \in DOMAIN drafts :
        LET source == Sources(request)[k]
            points == drafts[k].samples
        IN /\ Len(points) <= Len(source.points)
           /\ \A i \in 1..Len(points) : points[i] = source.points[i]
           /\ Len(points) > 0 => (SourceAdmitted(source, window) /\ EarlierSeriesComplete(k))

InBucket(points, w, i) == {k \in 1..Len(points) : BucketFor(w, points[k].timestamp) = i}
SampleValues(points, w, i) == {points[k].value : k \in InBucket(points, w, i)}
SampleSlot(points, w, i) ==
    CASE SampleValues(points, w, i) = {} -> -1
      [] SampleValues(points, w, i) = {0} -> 0
      [] SampleValues(points, w, i) = {1} -> 1
      [] OTHER -> Conflict
BoundaryOnce == \A k \in DOMAIN drafts :
    LET d == drafts[k] IN Len(d.samples) = d.present + d.duplicates
CountersConsistent ==
    /\ \A k \in DOMAIN drafts :
        LET d == drafts[k]
        IN /\ d.present = Cardinality({i \in Buckets : d.slots[i] # -1})
           /\ d.conflicts = Cardinality({i \in Buckets : d.slots[i] = Conflict})
           /\ \A i \in Buckets : d.slots[i] = SampleSlot(d.samples, window, i)
    /\ \A run \in SeqToSet(runs) : \A row \in SeqToSet(run.series) :
        LET w == run.policy.window
            occupied == {i \in BucketIds(w) : InBucket(row.samples, w, i) # {}}
            conflicted == {i \in occupied : SampleValues(row.samples, w, i) = {0, 1}}
            e == row.evidence
        IN /\ e.present_buckets = Cardinality(occupied)
           /\ e.missing_buckets + e.present_buckets = Cardinality(BucketIds(w))
           /\ e.deduped_duplicates + e.present_buckets = Len(row.samples)
           /\ e.conflicting_buckets = Cardinality(conflicted)

BoundaryDistinct == window = DefaultWindow => \A k \in DOMAIN drafts :
    LET d == drafts[k] IN (d.latest = BoundaryStart) <=> (d.slots[BoundaryBucket] # -1)
EndpointObserved == \A k \in DOMAIN drafts :
    LET d == drafts[k]
    IN IF window = DefaultWindow
       THEN /\ (d.slots[BoundaryBucket] # -1) <=> (d.boundaryHits > 0)
            /\ d.boundaryHits = Cardinality(InBucket(d.samples, window, BoundaryBucket))
       ELSE d.boundaryHits = 0
ObservedNothing == \A k \in DOMAIN drafts :
    LET d == drafts[k]
    IN /\ (Len(d.samples) = 0) <=> (d.latest = NoEpoch)
       /\ Len(d.samples) > 0 => \E s \in SeqToSet(d.samples) : s.timestamp = d.latest
       /\ \A s \in SeqToSet(d.samples) : s.timestamp <= d.latest
BoundaryRepeatConsistent == \A k \in DOMAIN drafts :
    LET d == drafts[k]
    IN d.boundaryDuplicates = (IF d.boundaryHits = 0 THEN 0 ELSE d.boundaryHits - 1)
EndRejectionConsistent ==
    \A r \in SeqToSet(rejections) :
        r.reason # "SecondsNotAligned" =>
            LET w == r.policy.window
            IN /\ (r.reason = "WindowEnd") <=> (r.timestamp > w.end)
               /\ (r.reason = "WindowStart") <=> (r.reason \in SampleRejections /\ r.timestamp < w.start)

AdmittedSamples(points, unit, w, clock) == \A s \in SeqToSet(points) :
    /\ InsideWindow(w, s.timestamp)
    /\ s.timestamp <= clock
    /\ (unit = "Millis" \/ s.timestamp % SecondMs = 0)
WatermarkConsistent ==
    /\ \A k \in DOMAIN drafts :
        AdmittedSamples(drafts[k].samples, Sources(request)[k].timestamp_unit, window, watermark)
    /\ \A run \in SeqToSet(runs) : \A row \in SeqToSet(run.series) :
        AdmittedSamples(row.samples, row.timestamp_unit, run.policy.window, run.watermark)
    /\ \A r \in SeqToSet(rejections) :
        r.reason = "FutureSample" => InsideWindow(r.policy.window, r.timestamp) /\ r.timestamp > r.watermark
WindowAdmissionConsistent ==
    /\ ~WindowAdmitted(window) => phase \in {"ready", "rejected"} /\ drafts = EmptyDrafts(request)
    /\ \A run \in SeqToSet(runs) : run.policy.window.end < ClockMax
    /\ \A r \in SeqToSet(rejections) :
        (r.reason = "InvalidWindow") <=> (r.policy.window.end >= ClockMax)
ClockRejectionConsistent ==
    /\ ~ClockInRange(watermark) => (drafts = EmptyDrafts(request) /\ phase \in {"ready", "rejected"})
    /\ \A r \in SeqToSet(rejections) :
        /\ (r.reason = "InvalidWatermark") <=> (WindowAdmitted(r.policy.window) /\ ~ClockInRange(r.watermark))
        /\ (r.reason \in AttemptRejections) <=> (r.timestamp = NoEpoch)
        /\ (r.reason \in SampleRejections \cup SourceRejections) <=> (r.series # 0)
        /\ r.reason = "StaleWatermark" => (r.priorRuns > 0 /\ r.watermark < r.priorWatermark)
        /\ r.reason = "WatermarkConflict" =>
              /\ r.priorRuns > 0
              /\ r.watermark = r.priorWatermark
              /\ (r.policy # r.priorPolicy \/ r.candidateRows # r.priorRows)
PublicationWatermarksMonotonic ==
    \A k \in 2..Len(runs) :
        LET prior == runs[k - 1]
            next == runs[k]
        IN /\ prior.watermark <= next.watermark
           /\ prior.watermark = next.watermark =>
                (prior.policy = next.policy /\ IdleRows(prior.series) = IdleRows(next.series))

LateRow(run, row) ==
    LET w == run.policy.window
        cutoff == run.watermark - run.policy.lag
    IN IF \A i \in BucketIds(w) : InBucket(row.samples, w, i) # {}
       THEN w.end + 1 < cutoff
       ELSE Len(row.samples) > 0 /\ \A s \in SeqToSet(row.samples) : s.timestamp < cutoff
ZeroRow(row) == \A s \in SeqToSet(row.samples) : s.value = 0
DelayedConsistent == \A run \in SeqToSet(runs) : \A row \in SeqToSet(run.series) :
    (row.evidence.status = "Delayed") <=> (TrustedSource(row) /\ LateRow(run, row))
MissingConsistent == \A run \in SeqToSet(runs) : \A row \in SeqToSet(run.series) :
    (row.evidence.status = "Missing") <=> (TrustedSource(row) /\ Len(row.samples) = 0)
PartialConsistent == \A run \in SeqToSet(runs) : \A row \in SeqToSet(run.series) :
    LET e == row.evidence
        w == run.policy.window
    IN (e.status = "Partial") <=> (TrustedSource(row) /\ ~LateRow(run, row) /\
       ((e.present_buckets > 0 /\ e.missing_buckets > 0) \/
        ((run.watermark <= w.end \/ ClippedMetricTail(w, row.origin)) /\ e.missing_buckets = 0 /\ ZeroRow(row))))
ActiveConsistent == \A run \in SeqToSet(runs) : \A row \in SeqToSet(run.series) :
    (row.evidence.status = "Active") <=>
        (TrustedSource(row) /\ ~LateRow(run, row) /\ row.evidence.missing_buckets = 0 /\ ~ZeroRow(row))
IdleComplete == \A run \in SeqToSet(runs) : \A row \in SeqToSet(run.series) :
    (row.evidence.status = "IdleZero") <=>
        (TrustedSource(row) /\ ~LateRow(run, row) /\ row.evidence.missing_buckets = 0 /\ ZeroRow(row) /\
         run.watermark > run.policy.window.end /\ ~ClippedMetricTail(run.policy.window, row.origin))
IdleRequiresClosedWindow ==
    /\ Len(currentRows) > 0 => WindowClosed
    /\ Len(committedRows) > 0 => committedWatermark > committedPolicy.window.end
    /\ \A run \in SeqToSet(runs) :
        Len(IdleRows(run.series)) > 0 => run.watermark > run.policy.window.end
UnverifiedConsistent == \A run \in SeqToSet(runs) : \A row \in SeqToSet(run.series) :
    (row.evidence.status = "Unverified") <=> ~TrustedSource(row)
OriginAdmissionConsistent == \A run \in SeqToSet(runs) :
    /\ \A row \in SeqToSet(run.series) :
        /\ row.origin \in {DerivedOrigin, UnknownOrigin} => row.evidence.status = "Unverified"
        /\ row.provenance \in MetricSources => row.origin # ObservedOrigin
    /\ \A row \in SeqToSet(IdleRows(run.series)) :
        IF row.provenance \in MetricSources THEN IsMetricOrigin(row.origin) ELSE row.origin = ObservedOrigin
ArtifactConsistent == \A run \in SeqToSet(runs) :
    LET selected == IdleRows(run.series)
        idle == SelectSeq(run.series, LAMBDA row : TrustedSource(row) /\ row.evidence.status = "IdleZero")
    IN RowIds(selected) = RowIds(idle)
CommittedPublicationConsistent ==
    LET n == Len(runs)
    IN /\ committedRows = IF n = 0 THEN <<>> ELSE IdleRows(LastPublication.series)
       /\ committedWatermark = IF n = 0 THEN NoEpoch ELSE LastPublication.watermark
       /\ committedPolicy = IF n = 0 THEN NoPolicy ELSE LastPublication.policy
RejectionPublicationConsistent ==
    \A r \in SeqToSet(rejections) :
        LET n == r.priorRuns
        IN /\ n <= Len(runs)
           /\ r.priorRows = IF n = 0 THEN <<>> ELSE IdleRows(runs[n].series)
           /\ r.priorWatermark = IF n = 0 THEN NoEpoch ELSE runs[n].watermark
           /\ r.priorPolicy = IF n = 0 THEN NoPolicy ELSE runs[n].policy
RejectedPublicationConsistent == (phase = "rejected") =>
    /\ Len(rejections) > 0
    /\ currentRows = <<>>
    /\ LastRejection.inputArtifact = inputArtifact
    /\ LastRejection.watermark = watermark
    /\ LastRejection.policy = policy
    /\ LastRejection.priorRuns = Len(runs)
    /\ LastRejection.priorRows = committedRows
    /\ LastRejection.priorWatermark = committedWatermark
    /\ LastRejection.priorPolicy = committedPolicy
    /\ LastRejection.reason \in SampleRejections =>
        LET k == LastRejection.series
            source == Sources(request)[k]
        IN /\ (LastRejection.reason = "SecondsNotAligned") <=>
                 (source.timestamp_unit = "Seconds" /\ LastRejection.timestamp % SecondMs # 0)
           /\ Workflow /\ ~WireInput =>
                LET i == Len(drafts[k].samples) + 1
                IN /\ SourceAdmitted(source, window)
                   /\ EarlierSeriesComplete(k)
                   /\ i \in DOMAIN source.points
                   /\ LastRejection.timestamp = source.points[i].timestamp
    /\ LastRejection.reason = "WatermarkConflict" => LastRejection.candidateRows = IdleRows(Results)
ProvenanceAdmissionConsistent ==
    /\ (phase = "rejected" /\ LastRejection.reason \in SourceRejections) =>
        LET k == LastRejection.series
            sources == Sources(request)
        IN /\ WindowAdmitted(window)
           /\ ClockInRange(watermark)
           /\ k \in DOMAIN sources
           /\ SourceError(sources[k], window) = LastRejection.reason
           /\ \A j \in 1..(k - 1) : SourceAdmitted(sources[j], window)
           /\ IF WireInput THEN drafts = EmptyDrafts(request)
              ELSE /\ EarlierSeriesComplete(k)
                   /\ \A j \in k..Len(sources) : drafts[j] = EmptyDraft(window)
    /\ \A run \in SeqToSet(runs) : \A row \in SeqToSet(run.series) : SourceAdmitted(row, run.policy.window)
WirePointsAdmitted(points) == \A s \in SeqToSet(points) : WindowSampleError(s.timestamp) = "None"
WireSeriesAdmitted(source) == SourceAdmitted(source, window) /\ WirePointsAdmitted(source.points)
WireAdmissionConsistent == WireInput =>
    LET sources == Sources(request)
    IN /\ \A source \in SeqToSet(sources) :
            source.timestamp_unit = "Seconds" => \A s \in SeqToSet(source.points) : s.timestamp % SecondMs = 0
       /\ (\E source \in SeqToSet(sources) : ~WireSeriesAdmitted(source)) =>
            /\ phase \in {"ready", "rejected"}
            /\ drafts = EmptyDrafts(request)
            /\ phase = "rejected" /\ WindowAdmitted(window) /\ ClockInRange(watermark) =>
                 LastRejection.series # 0
       /\ phase = "rejected" /\ LastRejection.series # 0 =>
            LET failure == LastRejection
                k == failure.series
                points == sources[k].points
            IN /\ \A j \in 1..(k - 1) : WireSeriesAdmitted(sources[j])
               /\ IF failure.reason \in SourceRejections THEN WirePointsAdmitted(points)
                  ELSE \E i \in DOMAIN points :
                       /\ \A j \in 1..(i - 1) : WindowSampleError(points[j].timestamp) = "None"
                       /\ WindowSampleError(points[i].timestamp) = failure.reason
                       /\ points[i].timestamp = failure.timestamp
OutputAbsent == (phase # "classified") => currentRows = <<>>
OutputMatchesInput == (phase = "classified") => currentRows = IdleRows(Results)
ClassifiedMatches == (phase = "classified") =>
    /\ Len(runs) > 0
    /\ LastPublication.watermark = watermark
    /\ LastPublication.policy = policy
    /\ LastPublication.series = Results
    /\ currentRows = committedRows

SampleBag(points) == [s \in SeqToSet(points) |-> Cardinality({k \in 1..Len(points) : points[k] = s})]
SameSamples(left, right) ==
    left = right \/ (Len(left) = Len(right) /\ SampleBag(left) = SampleBag(right))
SameSource(left, right) ==
    /\ left.artifact = right.artifact
    /\ left.timestamp_unit = right.timestamp_unit
    /\ left.provenance = right.provenance
    /\ left.origin = right.origin
    /\ left.trusted = right.trusted
SameReplay(a, b) ==
    /\ a.policy = b.policy
    /\ a.watermark = b.watermark
    /\ Len(a.series) = Len(b.series)
    /\ \A k \in DOMAIN a.series :
        /\ SameSource(a.series[k], b.series[k])
        /\ SameSamples(a.series[k].samples, b.series[k].samples)
ReplayRequestMatches(r, run) ==
    LET sources == Sources(r)
    IN /\ r.policy = run.policy
       /\ r.watermark = run.watermark
       /\ Len(sources) = Len(run.series)
       /\ \A k \in DOMAIN sources :
           /\ SameSource(sources[k], run.series[k])
           /\ SameSamples(sources[k].points, run.series[k].samples)
ObservableReplayConsistent ==
    /\ \A j \in 1..Len(runs) : \A k \in (j + 1)..Len(runs) :
        LET a == runs[j]
            b == runs[k]
        IN SameReplay(a, b) =>
            /\ IdleRows(a.series) = IdleRows(b.series)
            /\ \A n \in DOMAIN a.series : a.series[n].evidence = b.series[n].evidence
    /\ IF ~Workflow \/ Collecting THEN TRUE
       ELSE LET previous == IF phase = "classified" THEN Len(runs) - 1 ELSE Len(runs)
            IN IF previous < 1 THEN TRUE
               ELSE LET prior == runs[previous]
                    IN ReplayRequestMatches(request, prior) =>
                        /\ phase = "classified"
                        /\ SameReplay(prior, LastPublication)
                        /\ currentRows = IdleRows(prior.series)
                        /\ committedRows = currentRows

InitialSuccess ==
    IF Len(runs) = 0 THEN FALSE
    ELSE IF Len(runs[1].series) # 1 THEN FALSE
    ELSE LET first == Primary(runs[1])
         IN /\ first.inputArtifact = "meter-A"
            /\ first.trusted
            /\ first.watermark = WindowEnd
            /\ first.samples = ZeroSequence
            /\ first.evidence = CompleteZero
            /\ first.idleArtifact = "meter-A"
EndAfterSuccess(artifact) ==
    IF Len(rejections) # 1 THEN FALSE
    ELSE /\ InitialSuccess
         /\ LastRejection.inputArtifact = artifact
         /\ RowIds(LastRejection.priorRows) = <<"meter-A">>
         /\ LastRejection.priorWatermark = WindowEnd
         /\ LastRejection.priorRuns = 1
         /\ LastRejection.reason = "WindowEnd"
         /\ LastRejection.timestamp = WindowEnd

NotReachedHappy ==
    IF phase # "classified" \/ Len(runs) # 3 THEN TRUE
    ELSE LET second == Primary(runs[2])
             third == Primary(runs[3])
         IN ~( /\ InitialSuccess
               /\ second.samples = HappySequence
               /\ second.evidence = [CompleteZero EXCEPT !.deduped_duplicates = 1]
               /\ third.samples = PermutedSequence
               /\ third.evidence = second.evidence
               /\ SameReplay(runs[2], runs[3])
               /\ second.samples # third.samples
               /\ \A r \in {second, third} :
                    /\ r.inputArtifact = "meter-A"
                    /\ r.trusted
                    /\ r.watermark = WindowEnd + 1
                    /\ r.idleArtifact = "meter-A"
               /\ inputArtifact = "meter-A"
               /\ idleArtifact = "meter-A"
               /\ committedArtifact = "meter-A")

NotReachedRejection ==
    ~( /\ phase = "rejected"
       /\ Len(runs) = 1
       /\ EndAfterSuccess("meter-B")
       /\ inputArtifact = "meter-B"
       /\ idleArtifact = "None"
       /\ committedArtifact = "meter-A")

NotReachedRestart ==
    ~( /\ phase = "ready"
       /\ Len(runs) = 1
       /\ EndAfterSuccess("meter-B")
       /\ inputArtifact = "meter-B"
       /\ ResetConsistent
       /\ committedArtifact = "meter-A")

NotReachedRetry ==
    IF phase # "ready" \/ Len(runs) # 2 \/ Len(rejections) # 0 THEN TRUE
    ELSE ~( /\ InitialSuccess
            /\ LastRun.samples = TailSequence
            /\ LastRun.watermark = WindowEnd + 1
            /\ LastRun.evidence = [CompleteZero EXCEPT !.status = "Partial",
                                  !.present_buckets = 1, !.missing_buckets = 2]
            /\ LastRun.idleArtifact = "None"
            /\ ResetConsistent
            /\ committedArtifact = "None"
            /\ committedWatermark = WindowEnd + 1)

NotReachedRecovery ==
    IF phase # "classified" \/ Len(runs) # 2 THEN TRUE
    ELSE ~( /\ EndAfterSuccess("meter-B")
            /\ LastRun.inputArtifact = "meter-B"
            /\ LastRun.samples = ZeroSequence
            /\ LastRun.watermark = WindowEnd + 1
            /\ LastRun.evidence = CompleteZero
            /\ idleArtifact = "meter-B"
            /\ committedArtifact = "meter-B")

NotReachedFailure ==
    IF phase # "classified" \/ Len(runs) # 3 THEN TRUE
    ELSE ~( /\ InitialSuccess
            /\ runs[1] = runs[2]
            /\ Primary(runs[2]).inputArtifact = inputArtifact
            /\ samples = TailSequence
            /\ LastRun.evidence = [CompleteZero EXCEPT !.status = "Partial",
                                  !.present_buckets = 1, !.missing_buckets = 2]
            /\ slots = TailOnlyZero
            /\ idleArtifact = "None"
            /\ committedArtifact = "None")

NotReachedUnverified ==
    IF phase # "classified" \/ Len(runs) # 2 \/ Len(rejections) # 0 THEN TRUE
    ELSE ~( /\ InitialSuccess
            /\ inputArtifact = "meter-B"
            /\ samples = ZeroSequence
            /\ LastRun.evidence = [CompleteZero EXCEPT !.status = "Unverified"]
            /\ idleArtifact = "None"
            /\ committedArtifact = "None")

NotReachedEdge ==
    ~( /\ phase = "rejected"
       /\ Len(runs) = 1
       /\ EndAfterSuccess("meter-A")
       /\ inputArtifact = "meter-A"
       /\ samples = BoundarySequence
       /\ BucketIndex(BoundaryStart - 1) = BoundaryBucket - 1
       /\ BucketIndex(WindowEnd) = BoundaryBucket
       /\ latest = BoundaryStart
       /\ slots[BoundaryBucket - 1] = 0
       /\ slots[BoundaryBucket] = 0
       /\ present = 2
       /\ duplicates = 1
       /\ conflicts = 0
       /\ boundaryHits = 2
       /\ boundaryDuplicates = 1
       /\ idleArtifact = "None"
       /\ committedArtifact = "meter-A")

NotReachedFuture ==
    IF phase # "rejected" \/ Len(runs) # 1 \/ Len(rejections) # 1 THEN TRUE
    ELSE ~( /\ InitialSuccess
            /\ request.fixture = 9
            /\ inputArtifact = "meter-A"
            /\ watermark = BoundaryStart - 1
            /\ LastRejection.timestamp = BoundaryStart
            /\ LastRejection.reason = "FutureSample"
            /\ LastRejection.priorRuns = 1
            /\ RowIds(LastRejection.priorRows) = <<"meter-A">>
            /\ LastRejection.priorWatermark = WindowEnd
            /\ LastRejection.watermark = watermark
            /\ watermark < committedWatermark
            /\ samples = <<Zero(0), Zero(2)>>
            /\ latest = 2
            /\ present = 2
            /\ slots[0] = 0
            /\ slots[1] = 0
            /\ slots[BoundaryBucket] = -1
            /\ idleArtifact = "None"
            /\ committedArtifact = "meter-A")

NotReachedClosure ==
    IF phase # "classified" \/ Len(runs) # 2 \/ Len(rejections) # 0 THEN TRUE
    ELSE LET openRun == Primary(runs[1])
             closedRun == Primary(runs[2])
         IN ~( /\ request.fixture = ClosedFixture
               /\ openRun.inputArtifact = "meter-A"
               /\ openRun.trusted
               /\ openRun.watermark = WindowEnd - 1
               /\ openRun.samples = ZeroSequence
               /\ openRun.evidence = [CompleteZero EXCEPT !.status = "Partial"]
               /\ openRun.idleArtifact = "None"
               /\ closedRun.inputArtifact = openRun.inputArtifact
               /\ closedRun.trusted
               /\ closedRun.watermark = WindowEnd
               /\ closedRun.samples = openRun.samples
               /\ closedRun.evidence = CompleteZero
               /\ idleArtifact = "meter-A"
               /\ committedArtifact = "meter-A"
               /\ committedWatermark = WindowEnd)

NotReachedTemporalOrder ==
    IF phase # "classified" \/ Len(runs) # 3 \/ Len(rejections) # 0 THEN TRUE
    ELSE LET openRun == Primary(runs[1])
             closedRun == Primary(runs[2])
             replay == Primary(runs[3])
         IN ~( /\ openRun.inputArtifact = "meter-A"
               /\ openRun.trusted
               /\ openRun.watermark = WindowEnd - 1
               /\ openRun.samples = HappySequence
               /\ openRun.evidence = [CompleteZero EXCEPT !.status = "Partial", !.deduped_duplicates = 1]
               /\ openRun.idleArtifact = "None"
               /\ closedRun.inputArtifact = "meter-A"
               /\ closedRun.trusted
               /\ closedRun.watermark = WindowEnd
               /\ closedRun.samples = openRun.samples
               /\ closedRun.evidence = [CompleteZero EXCEPT !.deduped_duplicates = 1]
               /\ closedRun.idleArtifact = "meter-A"
               /\ replay.samples = PermutedSequence
               /\ SameReplay(runs[2], runs[3])
               /\ replay.evidence = closedRun.evidence
               /\ idleArtifact = "meter-A"
               /\ committedArtifact = "meter-A"
               /\ committedWatermark = WindowEnd)

NotReachedStaleWatermark ==
    IF phase # "rejected" \/ Len(runs) # 2 \/ Len(rejections) # 1 THEN TRUE
    ELSE ~( /\ InitialSuccess
            /\ LastRun.samples = TailSequence
            /\ LastRun.evidence = [CompleteZero EXCEPT !.status = "Partial",
                                   !.present_buckets = 1, !.missing_buckets = 2]
            /\ LastRun.watermark = WindowEnd + 1
            /\ LastRun.idleArtifact = "None"
            /\ request.fixture = SuccessFixture
            /\ LastRejection.watermark = WindowEnd
            /\ LastRejection.timestamp = NoEpoch
            /\ LastRejection.reason = "StaleWatermark"
            /\ LastRejection.priorRuns = 2
            /\ LastRejection.priorRows = <<>>
            /\ LastRejection.priorWatermark = WindowEnd + 1
            /\ samples = ZeroSequence
            /\ idleArtifact = "None"
            /\ committedArtifact = "None"
            /\ committedWatermark = WindowEnd + 1)

NotReachedWatermarkConflict ==
    IF phase # "rejected" \/ Len(runs) # 1 \/ Len(rejections) # 1 THEN TRUE
    ELSE ~( /\ InitialSuccess
            /\ request.fixture = ConflictFixture
            /\ samples = HappySequence
            /\ duplicates = 1
            /\ LastRejection.reason = "WatermarkConflict"
            /\ LastRejection.watermark = WindowEnd
            /\ LastRejection.priorWatermark = WindowEnd
            /\ RowIds(LastRejection.priorRows) = <<"meter-A">>
            /\ idleArtifact = "None"
            /\ committedArtifact = "meter-A"
            /\ committedWatermark = WindowEnd)
NotReachedSameWatermarkMissingConflict ==
    IF phase # "rejected" \/ request.fixture # MissingConflictFixture \/
       Len(runs) # 1 \/ Len(rejections) # 1 THEN TRUE
    ELSE LET candidate == Results[1]
             failure == LastRejection
         IN ~( /\ InitialSuccess
               /\ candidate.artifact = LastRun.inputArtifact
               /\ candidate.timestamp_unit = LastPublication.series[1].timestamp_unit
               /\ candidate.provenance = LastPublication.series[1].provenance
               /\ candidate.trusted
               /\ candidate.samples = MissingBucketSequence
               /\ candidate.evidence = [CompleteZero EXCEPT !.status = "Partial",
                                            !.present_buckets = 2, !.missing_buckets = 1]
               /\ failure.reason = "WatermarkConflict"
               /\ failure.watermark = WindowEnd
               /\ failure.priorWatermark = WindowEnd
               /\ failure.policy = DefaultPolicy
               /\ failure.priorPolicy = failure.policy
               /\ failure.candidateRows = <<>>
               /\ currentRows = <<>>
               /\ failure.priorRuns = 1
               /\ failure.priorRows = IdleRows(LastPublication.series)
               /\ committedRows = failure.priorRows
               /\ committedWatermark = failure.priorWatermark
               /\ committedPolicy = failure.priorPolicy)

NotReachedEmptyReplacement ==
    IF phase # "rejected" \/ request.fixture # EmptySuccessFixture \/
       Len(runs) # 2 \/ Len(rejections) # 1 THEN TRUE
    ELSE LET replacement == LastPublication
             failure == LastRejection
         IN ~( /\ InitialSuccess
               /\ replacement.series = <<>>
               /\ replacement.watermark = WindowEnd + 1
               /\ replacement.policy = DefaultPolicy
               /\ currentRows = <<>>
               /\ committedRows = <<>>
               /\ committedWatermark = replacement.watermark
               /\ committedPolicy = replacement.policy
               /\ failure.reason = "StaleWatermark"
               /\ failure.watermark = WindowEnd
               /\ failure.priorRuns = 2
               /\ failure.priorRows = <<>>
               /\ failure.priorWatermark = replacement.watermark
               /\ failure.priorPolicy = replacement.policy)

NotReachedInvalidWatermark ==
    IF phase # "rejected" \/ request.fixture # AboveMaximumFixture \/
       Len(runs) # 1 \/ Len(rejections) # 2 THEN TRUE
    ELSE LET success == LastPublication
             expected == <<DefaultIdleRow(0, "meter-A", SingleZero)>>
         IN ~( /\ success.watermark = -1
               /\ success.series[1].samples = <<Zero(-2)>>
               /\ IdleRows(success.series) = expected
               /\ rejections[1].watermark = BelowClockMin
               /\ LastRejection.watermark = ClockMax + 1
               /\ \A failure \in SeqToSet(rejections) :
                    /\ failure.reason = "InvalidWatermark"
                    /\ failure.priorRuns = 1
                    /\ failure.priorWatermark = success.watermark
                    /\ failure.priorRows = expected
               /\ drafts = EmptyDrafts(request)
               /\ currentRows = <<>>
               /\ committedRows = expected
               /\ committedWatermark = success.watermark)

NotReachedMalformedArn ==
    IF phase # "rejected" \/ request.fixture # MalformedAlarmFixture \/
       Len(runs) # 1 \/ Len(rejections) # 1 THEN TRUE
    ELSE LET success == LastPublication
             failure == LastRejection
             expected == <<IdleRow(0, "meter-A", "Millis", ValidAlarmProvenance, ObservedOrigin, SingleZero)>>
             w == success.policy.window
         IN ~( /\ success.watermark = WindowClose(w)
               /\ w.start % w.width # 0
               /\ success.series[1].samples = <<Zero(w.start)>>
               /\ IdleRows(success.series) = expected
               /\ failure.watermark = success.watermark + 1
               /\ failure.policy = success.policy
               /\ failure.reason = "InvalidProvenance"
               /\ drafts = EmptyDrafts(request)
               /\ failure.candidateRows = <<>>
               /\ currentRows = <<>>
               /\ failure.priorRuns = 1
               /\ failure.priorRows = expected
               /\ committedRows = expected
               /\ committedWatermark = success.watermark
               /\ committedPolicy = success.policy)

PrecedenceRejection(fixture, reason, k, t) ==
    IF phase # "rejected" \/ request.fixture # fixture \/ Len(runs) # 1 \/ Len(rejections) # 1 THEN FALSE
    ELSE LET failure == LastRejection
             expected == <<DefaultIdleRow(0, "meter-A", CompleteZero)>>
         IN /\ InitialSuccess
            /\ failure.reason = reason
            /\ failure.series = k
            /\ failure.timestamp = t
            /\ failure.candidateRows = <<>>
            /\ currentRows = <<>>
            /\ failure.priorRows = expected
            /\ committedRows = expected
            /\ committedWatermark = WindowEnd
            /\ committedPolicy = DefaultPolicy

NotReachedDirectEarlyFuture ==
    IF PrecedenceRejection(DirectEarlyFutureFixture, "FutureSample", 1, BoundaryStart)
    THEN ~(samples = BeforeBoundarySequence /\ drafts[2] = EmptyDraft(window))
    ELSE TRUE
NotReachedWireEarlyFuture ==
    ~(PrecedenceRejection(WireEarlyFutureFixture, "FutureSample", 1, BoundaryStart) /\ drafts = EmptyDrafts(request))
NotReachedDirectBadEmpty ==
    IF PrecedenceRejection(DirectBadEmptyFixture, "InvalidProvenance", 2, NoEpoch)
    THEN ~(samples = ZeroSequence /\ Results[1].evidence = CompleteZero /\ drafts[2] = EmptyDraft(window))
    ELSE TRUE
NotReachedWireBadEmpty ==
    ~(PrecedenceRejection(WireBadEmptyFixture, "InvalidProvenance", 2, NoEpoch) /\ drafts = EmptyDrafts(request))
NotReachedDirectBadSourceWithFuture ==
    IF PrecedenceRejection(DirectBadSourceWithFutureFixture, "InvalidProvenance", 2, NoEpoch)
    THEN ~(samples = BeforeBoundarySequence /\ drafts[2] = EmptyDraft(window))
    ELSE TRUE
NotReachedWireBadSourceWithFuture ==
    ~(PrecedenceRejection(WireBadSourceWithFutureFixture, "FutureSample", 2, BoundaryStart) /\ drafts = EmptyDrafts(request))

NotReachedMixedRecovery ==
    IF phase # "classified" \/ Len(runs) # 3 \/ Len(rejections) # 1 THEN TRUE
    ELSE LET first == runs[1]
             mixed == runs[2]
             recovered == runs[3]
             failure == LastRejection
         IN ~( /\ RowIds(IdleRows(first.series)) = <<"meter-A", "meter-B">>
               /\ first.watermark = WindowEnd
               /\ mixed.watermark = WindowEnd + 1
               /\ mixed.series[1].samples = MissingBucketSequence
               /\ mixed.series[1].evidence = [CompleteZero EXCEPT !.status = "Partial",
                                               !.present_buckets = 2, !.missing_buckets = 1]
               /\ IdleRows(mixed.series) = <<DefaultIdleRow(1, "meter-B-remaining", CompleteZero)>>
               /\ failure.priorRuns = 2
               /\ failure.priorRows = IdleRows(mixed.series)
               /\ failure.priorWatermark = mixed.watermark
               /\ failure.watermark < failure.priorWatermark
               /\ failure.reason = "WindowEnd"
               /\ failure.timestamp = WindowEnd
               /\ failure.series = 2
               /\ recovered.watermark = LateWatermark
               /\ currentRows = <<DefaultIdleRow(0, "meter-A-recovered", CompleteZero),
                                   DefaultIdleRow(1, "meter-B-recovered", CompleteZero)>>
               /\ committedRows = currentRows
               /\ committedWatermark = LateWatermark)

ReplayPolicyConflict(changedPolicy) ==
    IF phase # "rejected" \/ Len(runs) # 2 \/ Len(rejections) # 1 THEN FALSE
    ELSE LET base == runs[1]
             replay == runs[2]
             failure == LastRejection
         IN /\ base.policy = ReplayPolicy
            /\ failure.policy = changedPolicy
            /\ SameReplay(base, replay)
            /\ samples = base.series[1].samples
            /\ committedRows = <<DefaultIdleRow(0, "meter-A", SingleZero)>>
            /\ failure.candidateRows = committedRows
            /\ failure.reason = "WatermarkConflict"
            /\ failure.priorRuns = 2
            /\ failure.watermark = base.watermark
            /\ failure.priorWatermark = base.watermark
            /\ failure.priorPolicy = base.policy
            /\ currentRows = <<>>

NotReachedStartConflict == ~ReplayPolicyConflict(StartChanged)
NotReachedEndConflict == ~ReplayPolicyConflict(EndChanged)
NotReachedWidthConflict == ~ReplayPolicyConflict(WidthChanged)
NotReachedLagConflict == ~ReplayPolicyConflict(LagChanged)

ReplayIdentityConflict(fixture, unit, provenance) ==
    IF phase # "rejected" \/ request.fixture # fixture \/ Len(runs) # 1 \/ Len(rejections) # 1 THEN FALSE
    ELSE LET prior == LastPublication
             candidate == Results[1]
             failure == LastRejection
         IN /\ prior.series[1].trusted /\ candidate.trusted
            /\ prior.series[1].samples = <<Zero(0)>>
            /\ candidate.samples = prior.series[1].samples
            /\ failure.priorRows = <<DefaultIdleRow(0, "meter-A", SingleZero)>>
            /\ failure.candidateRows = <<IdleRow(0, "meter-A", unit, provenance, ObservedOrigin, SingleZero)>>
            /\ failure.reason = "WatermarkConflict"
            /\ failure.priorRuns = 1
            /\ failure.watermark = prior.watermark
            /\ failure.priorWatermark = prior.watermark
            /\ failure.policy = prior.policy
            /\ failure.priorPolicy = prior.policy
            /\ currentRows = <<>>
            /\ committedRows = failure.priorRows
            /\ committedWatermark = prior.watermark
            /\ committedPolicy = prior.policy

NotReachedTimestampUnitConflict == ~ReplayIdentityConflict(TimestampUnitFixture, "Seconds", DefaultProvenance)
NotReachedProvenanceConflict == ~ReplayIdentityConflict(ProvenanceFixture, "Millis", AlternateProvenance)

NotReachedSecondsAlignmentRejection ==
    IF phase # "rejected" \/ request.fixture # MisalignedSecondsFixture \/
       Len(runs) # 1 \/ Len(rejections) # 1 THEN TRUE
    ELSE LET success == LastPublication
             failure == LastRejection
             expected == <<IdleRow(0, "meter-A", "Seconds", DefaultProvenance, ObservedOrigin, SingleZero),
                          DefaultIdleRow(1, "meter-B", SingleZero)>>
         IN ~( /\ IdleRows(success.series) = expected
               /\ success.series[1].samples = <<Zero(SecondMs)>>
               /\ success.series[2].samples = <<Zero(SecondMs + 1)>>
               /\ success.watermark = SecondMs + BucketMs
               /\ drafts[1].samples = success.series[1].samples
               /\ Results[1].evidence = SingleZero
               /\ drafts[2] = EmptyDraft(window)
               /\ failure.reason = "SecondsNotAligned"
               /\ failure.series = 2
               /\ failure.timestamp = SecondMs + 1
               /\ InsideWindow(window, failure.timestamp)
               /\ failure.watermark = success.watermark + 1
               /\ failure.policy = success.policy
               /\ failure.priorRuns = 1
               /\ failure.priorRows = expected
               /\ failure.priorWatermark = success.watermark
               /\ failure.priorPolicy = success.policy
               /\ failure.candidateRows = <<>>
               /\ currentRows = <<>>
               /\ committedRows = expected
               /\ committedWatermark = success.watermark
               /\ committedPolicy = success.policy)

SameWatermarkRecovery(input, candidateRows) ==
    IF phase # "classified" \/ request.fixture # ReplayRecoverySuccessFixture \/
       Len(runs) # 2 \/ Len(rejections) # 1 THEN FALSE
    ELSE LET prior == runs[1]
             expected == <<DefaultIdleRow(1, "meter-A", SingleZero)>>
         IN /\ prior.watermark = BucketMs
            /\ prior.policy = IdentityReplayFrame.policy
            /\ Len(prior.series) = 2
            /\ prior.series[2] =
                 [artifact |-> "meter-A", timestamp_unit |-> "Millis", provenance |-> DefaultProvenance,
                  origin |-> ObservedOrigin, trusted |-> TRUE, samples |-> <<Zero(0)>>, evidence |-> SingleZero]
            /\ prior.series[1] =
                 [prior.series[2] EXCEPT !.samples = <<Point(0, 1)>>, !.evidence.status = "Active"]
            /\ LastRejection = [inputArtifact |-> input, priorRows |-> expected,
                                 priorWatermark |-> BucketMs, priorPolicy |-> prior.policy,
                                 priorRuns |-> 1, policy |-> prior.policy, timestamp |-> NoEpoch,
                                 watermark |-> BucketMs, reason |-> "WatermarkConflict",
                                 series |-> 0, candidateRows |-> candidateRows]
            /\ LastPublication = prior
            /\ currentRows = expected
            /\ committedRows = expected
            /\ committedWatermark = BucketMs
            /\ committedPolicy = prior.policy

NotReachedSeriesIndexConflictRecovery ==
    ~SameWatermarkRecovery("meter-A", <<DefaultIdleRow(0, "meter-A", SingleZero)>>)
NotReachedSameWatermarkEmptyConflictRecovery == ~SameWatermarkRecovery("None", <<>>)

NotReachedLaterPolicy ==
    IF phase # "classified" \/ Len(runs) # 2 \/ Len(rejections) # 0 THEN TRUE
    ELSE ~( /\ runs[1].policy = ReplayPolicy
            /\ runs[1].watermark = WindowEnd + 1
            /\ committedPolicy = LaterPolicy
            /\ committedWatermark = LateWatermark
            /\ currentRows = IdleRows(runs[1].series)
            /\ currentRows = <<DefaultIdleRow(0, "meter-A", SingleZero)>>)

NotReachedMaximumEnd ==
    IF phase # "classified" \/ Len(runs) # 2 \/ Len(rejections) # 1 THEN TRUE
    ELSE LET openRun == runs[1]
             closedRun == runs[2]
             invalid == LastRejection
         IN ~( /\ openRun.policy.window.end = ClockMax - 1
               /\ openRun.watermark = ClockMax - 1
               /\ openRun.series[1].evidence = [SingleZero EXCEPT !.status = "Partial"]
               /\ invalid.policy.window.end = ClockMax
               /\ invalid.watermark = ClockMax
               /\ invalid.reason = "InvalidWindow"
               /\ invalid.priorRuns = 1
               /\ invalid.priorRows = <<>>
               /\ invalid.priorWatermark = openRun.watermark
               /\ invalid.priorPolicy = openRun.policy
               /\ closedRun.policy = openRun.policy
               /\ closedRun.watermark = ClockMax
               /\ closedRun.series[1].samples = <<Zero(ClockMax - 1)>>
               /\ committedRows = <<DefaultIdleRow(0, "meter-A", SingleZero)>>
               /\ currentRows = committedRows)

MetricPublication(run, frame, expected) ==
    LET source == frame.series[1]
    IN /\ run.watermark = frame.watermark
       /\ run.policy = frame.policy
       /\ Len(run.series) = 1
       /\ SameSource(run.series[1], source)
       /\ run.series[1].samples = source.points
       /\ run.series[1].evidence = expected

MetricEvidence(status, missing) ==
    [SingleZero EXCEPT !.status = status, !.expected_buckets = @ + missing, !.missing_buckets = missing]
ExpectedMetricIdle(frame) ==
    LET source == frame.series[1]
    IN <<IdleRow(0, source.artifact, source.timestamp_unit, source.provenance, source.origin, SingleZero)>>
MetricPublishedState(frame, status) ==
    /\ phase = "classified"
    /\ currentRows = (IF status = "IdleZero" THEN ExpectedMetricIdle(frame) ELSE <<>>)
    /\ committedRows = currentRows
    /\ committedWatermark = frame.watermark
    /\ committedPolicy = frame.policy
MetricRejectedAttempt(first, second, reason) ==
    /\ Len(rejections) = 1
    /\ LastRejection = [inputArtifact |-> second.series[1].artifact, priorRows |-> ExpectedMetricIdle(first),
                         priorWatermark |-> first.watermark, priorPolicy |-> first.policy, priorRuns |-> 1,
                         policy |-> second.policy, timestamp |-> NoEpoch, watermark |-> second.watermark,
                         reason |-> reason, series |-> 1, candidateRows |-> <<>>]
MetricSequenceMatches(scenario) ==
    LET first == scenario.frames[1]
        second == scenario.frames[2]
        outcome == scenario.outcome
        stage == MetricStage(request.fixture)
    IN /\ Len(runs) >= 1
       /\ MetricPublication(runs[1], first, SingleZero)
       /\ IdleRows(runs[1].series) = ExpectedMetricIdle(first)
       /\ CASE stage = 1 ->
                  /\ Len(runs) = 1 /\ Len(rejections) = 0
                  /\ MetricPublishedState(first, "IdleZero")
            [] stage = 2 /\ outcome \notin Statuses ->
                  /\ phase = "rejected"
                  /\ Len(runs) = 1
                  /\ MetricRejectedAttempt(first, second, outcome)
                  /\ currentRows = <<>>
                  /\ committedRows = ExpectedMetricIdle(first)
                  /\ committedWatermark = first.watermark
                  /\ committedPolicy = first.policy
            [] stage = 2 /\ outcome \in Statuses ->
                  /\ Len(runs) = 2 /\ Len(rejections) = 0
                  /\ MetricPublication(runs[2], second, MetricEvidence(outcome, scenario.missing))
                  /\ MetricPublishedState(second, outcome)
                  /\ scenario.missing > 0 => (slots[0] = -1 /\ slots[1] = 0)
            [] stage = 3 ->
                  LET recovered == scenario.frames[3]
                  IN /\ Len(runs) = 2
                     /\ MetricRejectedAttempt(first, second, outcome)
                     /\ MetricPublication(runs[2], recovered, SingleZero)
                     /\ MetricPublishedState(recovered, "IdleZero")

MetricScenarioConsistent == (request.fixture \in MetricIds /\ ~Collecting) =>
    MetricSequenceMatches(MetricCaseAt(request.fixture))
ReachedMetricStage(name, stage) ==
    /\ request.fixture \in MetricIds
    /\ MetricStage(request.fixture) = stage
    /\ ~Collecting
    /\ MetricCaseAt(request.fixture).name = name
    /\ MetricSequenceMatches(MetricCaseAt(request.fixture))
ReachedMetricCase(name) == ReachedMetricStage(name, 2)
NotReachedDirectFill == ~(~WireInput /\ ReachedMetricCase("filled"))
NotReachedWireFill == ~(WireInput /\ ReachedMetricCase("filled"))
NotReachedUnknownOrigin == ~ReachedMetricCase("unknown")
NotReachedMetricObserved == ~ReachedMetricCase("observed")
NotReachedWireWithoutOrigin == ~ReachedMetricCase("legacy-wire")
NotReachedThreeHourCutover == ~ReachedMetricCase("3h-period")
NotReachedFifteenDayCutover == ~ReachedMetricCase("15d-start")
NotReachedSixtyThreeDayCutover == ~ReachedMetricCase("63d-start")
NotReachedDirectTruncatedStart == ~(~WireInput /\ ReachedMetricCase("20d-truncated"))
NotReachedWireTruncatedStart == ~(WireInput /\ ReachedMetricCase("20d-truncated"))
NotReachedCorrectedStart == ~ReachedMetricCase("20d-corrected")
NotReachedDirectClippedTail == ~(~WireInput /\ ReachedMetricCase("10s-clipped-tail"))
NotReachedWireClippedTail == ~(WireInput /\ ReachedMetricCase("10s-clipped-tail"))
NotReachedDirectStatisticsRecovery == ~(~WireInput /\ ReachedMetricStage("statistics-20s-cutover", 3))
NotReachedWireStatisticsRecovery == ~(WireInput /\ ReachedMetricStage("statistics-20s-cutover", 3))
====
