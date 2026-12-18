---- MODULE AssessmentAio14 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT RepeatLimit

Nothing == [tag |-> "None"]
Just(value) == [tag |-> "Some", value |-> value]
Date(year, ordinal) == [year |-> year, ordinal |-> ordinal]

Dates == {Date(2031, 95), Date(2031, 96), Date(2031, 156), Date(2031, 278)}
StartMillis == [rank |-> 0, utcDate |-> Just(Date(2031, 95))]
EndMillis == [rank |-> 1, utcDate |-> Just(Date(2031, 95))]
LaterDeadlineMillis == [rank |-> 2, utcDate |-> Just(Date(2031, 96))]
OutsideCalendarInstant == [rank |-> 3, utcDate |-> Nothing]
Instants == {Nothing, Just(StartMillis), Just(EndMillis), Just(LaterDeadlineMillis),
             Just(OutsideCalendarInstant)}
InstantDate(instant) == IF instant = Nothing THEN Nothing ELSE instant.value.utcDate
Sources == 0..20
Kinds == 1..10
Targets == 10..99

CertificateSource == 1
EksSource == 2
LambdaBlockSource == 3
LambdaDeprecationSource == 4
RdsSource == 5
RetirementSource == 6
ScheduleSource == 7
LifecycleMissingSource == 8
UndatedRetirementSource == 9
HealthSource == 10
UndatedHealthSource == 11
RecoverySource == 12
DeliverySource == 13
AggregateFirstSource == 14
AggregateSecondSource == 15
AggregateUndatedSource == 16
AggregateRecoverySource == 17
AggregateRecoveryUndatedSource == 18
AggregateOverflowSource == 19
UnknownPrefixSource == 20

HealthKind == 1
LambdaDeprecationKind == 2
LambdaBlockKind == 3
RdsStandardKind == 4
EksStandardKind == 5
EksExtendedKind == 6
UnknownDeprecationKind == 7
UnknownLifecycleKind == 8
CertificateKind == 9
RetirementKind == 10
IsUnknownKind(kind) == kind \in {UnknownDeprecationKind, UnknownLifecycleKind}

CertificateTarget == 10
EksTarget == 20
LambdaNodeTarget == 30
LambdaPythonTarget == 31
RdsTargetA == 40
RdsTargetB == 41
RetirementTarget == 50
LargeRetirementTarget == 51
OverCapUndatedRetirementTarget == 52
RecoveryTarget == 98
UnknownTarget == 99
HealthTarget == 70
HealthRegionEast == 1
HealthRegionWest == 2
MaxSourceIdBytes == 4096
TooLongSourceIdBytes == MaxSourceIdBytes + 1
RepeatedByte(byte, length) == [position \in 1..length |-> byte]
OverlongSourceId(firstByte, secondByte) ==
    [position \in 1..TooLongSourceIdBytes |->
        IF position = 1 THEN firstByte
        ELSE IF position = 2 THEN secondByte ELSE 120]
OverlongSourceIdAt(position, byte) ==
    [index \in 1..TooLongSourceIdBytes |-> IF index = position THEN byte ELSE 120]
SourceIdFor(source) == <<96 + source>>
MaxSourceIdIdentity == RepeatedByte(122, MaxSourceIdBytes)
RejectedIdOrderPosition == TooLongSourceIdBytes
RejectedIdOrderLower == OverlongSourceIdAt(RejectedIdOrderPosition, 97)
RejectedIdOrderHigher == OverlongSourceIdAt(RejectedIdOrderPosition, 122)
SourceIds == {<<>>, <<97>>, <<122>>, MaxSourceIdIdentity,
              OverlongSourceId(122, 120), RejectedIdOrderLower, RejectedIdOrderHigher}
           \cup {SourceIdFor(source) : source \in Sources}
AggregateUndatedTarget == 90
AggregateRejectedTarget == 91
AggregateRecoveryUndatedTarget == 92
AggregateRecoveryRejectedTarget == 93
OversizedUnknownTarget == 94

DatedSignal(source, date, kind, target, instant, endInstant) ==
    [source |-> source, sourceId |-> SourceIdFor(source), sourceIdBytes |-> 1,
     date |-> Just(date), kind |-> kind, target |-> target,
     instant |-> instant, endInstant |-> endInstant, cause |-> Nothing, health |-> Nothing]

CauseFor(kind, instant) ==
    CASE kind = HealthKind -> "UnrepresentableInstant"
      [] kind = CertificateKind ->
           IF instant = Nothing THEN "UnknownExpiry" ELSE "UnrepresentableInstant"
      [] OTHER -> "UnknownDate"

CauseRank(cause) ==
    CASE cause = "UnknownDate" -> 0
      [] cause = "UnknownExpiry" -> 1
      [] OTHER -> 2

UndatedSignal(source, kind, target) ==
    [source |-> source, sourceId |-> SourceIdFor(source), sourceIdBytes |-> 1,
     date |-> Nothing, kind |-> kind, target |-> target,
     instant |-> Nothing, endInstant |-> Nothing,
     cause |-> Just(CauseFor(kind, Nothing)), health |-> Nothing]

CertificateSignal(expiry) ==
    LET date == InstantDate(expiry)
    IN [source |-> CertificateSource, sourceId |-> SourceIdFor(CertificateSource),
        sourceIdBytes |-> 1,
        date |-> date, kind |-> CertificateKind,
        target |-> CertificateTarget, instant |-> expiry, endInstant |-> Nothing,
        cause |-> IF date = Nothing THEN Just(CauseFor(CertificateKind, expiry)) ELSE Nothing,
        health |-> Nothing]

SourceIdRejection(sourceIdBytes) ==
    IF sourceIdBytes = 0 THEN Just("MissingSourceId")
    ELSE IF sourceIdBytes > MaxSourceIdBytes THEN Just("SourceIdTooLong")
    ELSE Nothing

RejectedSignal(kind, target, sourceId) ==
    [source |-> 0, sourceId |-> sourceId, sourceIdBytes |-> Len(sourceId),
     date |-> Just(Date(2031, 95)), kind |-> kind,
     target |-> target, instant |-> Nothing, endInstant |-> Nothing,
     cause |-> SourceIdRejection(sourceIdBytes), health |-> Nothing]

ExpectedAdverseRejectedLifecycle ==
    RejectedSignal(UnknownLifecycleKind, UnknownTarget, <<>>)
ExpectedAdverseRejectedTooLongLifecycle ==
    RejectedSignal(UnknownLifecycleKind, UnknownTarget, OverlongSourceId(122, 120))
RejectedIdTieHigher ==
    RejectedSignal(UnknownDeprecationKind, AggregateRejectedTarget, RejectedIdOrderHigher)
RejectedIdTieLower ==
    RejectedSignal(UnknownDeprecationKind, UnknownTarget, RejectedIdOrderLower)

UndatedIdentitySignals ==
    <<[UndatedSignal(UnknownPrefixSource, UnknownLifecycleKind, UnknownTarget)
        EXCEPT !.sourceId = <<122>>],
      UndatedSignal(RecoverySource, UnknownLifecycleKind, UnknownTarget)>>

HealthByteCap == 16 * 1024 * 1024
RetirementByteCap == 4096 * 4096
UnknownByteCap == 2 * 4096

ResourceKey(account, region, kind, id) ==
    [account |-> account, region |-> region, kind |-> kind, id |-> id]

ResourceRun(key, idBytes, count) ==
    [key |-> key, accountBytes |-> 12, regionBytes |-> 9, kindBytes |-> 15,
     idBytes |-> idBytes, count |-> count]

SharedResource == ResourceRun(ResourceKey(1, 1, 1, 6), 1, 1)
TiedResources(account, region, kind, id) ==
    Just(<<SharedResource, ResourceRun(ResourceKey(account, region, kind, id), 1, 1)>>)
ResourcesA == TiedResources(1, 2, 3, 5)
ResourcesB == TiedResources(2, 1, 2, 4)
ResourcesC == TiedResources(2, 2, 1, 3)
ResourcesD == TiedResources(2, 2, 2, 1)
ResourcesE == TiedResources(2, 2, 2, 2)
EmptyResources == Just(<<>>)
BudgetResources(extra) ==
    Just(<<ResourceRun(ResourceKey(1, 1, 1, 7), 4059, 64),
           ResourceRun(ResourceKey(1, 1, 1, 8), 4060, 1984 - extra)>>
         \o (IF extra = 0 THEN <<>> ELSE <<ResourceRun(ResourceKey(1, 1, 1, 9), 4061, 1)>>))

ScheduledStatus == 0
UpcomingStatus == 1
OngoingStatus == 2
CompletedStatus == 3
UnknownStatus == 4
OpenCode == Just(0)
UpcomingCode == Just(1)
ClosedCode == Just(2)
Page(number, total) == Just([number |-> number, total |-> total])
Delivery(statusCode, page) == [statusCode |-> statusCode, page |-> page]

HealthEvidence(resources) == HealthEvidenceInRegion(resources, HealthRegionEast)

HealthEvidenceInRegion(resources, eventRegion) ==
    [sourceIdBytes |-> 11, eventArnBytes |-> 44, eventRegionBytes |-> 9,
     eventRegion |-> eventRegion, resources |-> resources, status |-> UnknownStatus,
     delivery |-> Delivery(Nothing, Nothing)]

AggregateEvidence(sourceBytes, resources) ==
    [HealthEvidence(resources) EXCEPT !.sourceIdBytes = sourceBytes, !.eventArnBytes = 105]

AggregateRun(id, bytes, count) == ResourceRun(ResourceKey(1, 1, 1, id), bytes, count)
AggregateLongRun(count) == AggregateRun(9, 4060, count)
AggregateResources(extra) ==
    Just(<<AggregateLongRun(1775 + extra), AggregateRun(8, 4059, 273 - extra)>>)

HealthSignal(source, resources, start, endInstant) ==
    HealthSignalInRegion(source, resources, start, endInstant, HealthRegionEast)

HealthSignalInRegion(source, resources, start, endInstant, eventRegion) ==
    LET instant == Just(start)
        date == InstantDate(instant)
    IN [source |-> source, sourceId |-> SourceIdFor(source), sourceIdBytes |-> 1,
        date |-> date, kind |-> HealthKind,
        target |-> HealthTarget, instant |-> instant, endInstant |-> endInstant,
        cause |-> IF date = Nothing THEN Just(CauseFor(HealthKind, instant)) ELSE Nothing,
        health |-> Just(HealthEvidenceInRegion(resources, eventRegion))]

DatedHealthSignal(source, resources, endInstant) ==
    HealthSignal(source, resources, StartMillis, endInstant)

DatedHealthSignalInRegion(source, resources, endInstant, eventRegion) ==
    HealthSignalInRegion(source, resources, StartMillis, endInstant, eventRegion)

UndatedHealthSignal(extra) ==
    HealthSignal(UndatedHealthSource, BudgetResources(extra), OutsideCalendarInstant, Nothing)

AggregateChanges(extra) ==
    LET first == Just(<<AggregateLongRun(2048)>>)
        second == AggregateResources(extra)
    IN <<[DatedHealthSignal(AggregateFirstSource, first, Just(EndMillis))
              EXCEPT !.health = Just(AggregateEvidence(22, first))],
         [DatedHealthSignal(AggregateSecondSource, second, Just(EndMillis))
              EXCEPT !.health = Just(AggregateEvidence(23, second))]>>

AggregateOversizedUnknown ==
    UndatedSignal(AggregateOverflowSource, UnknownLifecycleKind, OversizedUnknownTarget)

AggregateAtCapSignals ==
    AggregateChanges(0)
    \o <<         UndatedSignal(AggregateUndatedSource, UnknownLifecycleKind, AggregateUndatedTarget),
         RejectedSignal(UnknownDeprecationKind, AggregateRejectedTarget, <<>>)>>

AggregateBothOverSignals == Append(AggregateChanges(1), AggregateOversizedUnknown)

UnknownPrefixSignal ==
    [DatedSignal(RecoverySource, Date(2031, 95), UnknownLifecycleKind,
                 UnknownTarget, Nothing, Nothing)
        EXCEPT !.sourceId = MaxSourceIdIdentity,
               !.sourceIdBytes = MaxSourceIdBytes]
UnknownAfterValidPrefixSignals == <<UnknownPrefixSignal, AggregateOversizedUnknown>>

AggregateRecoverySignals ==
    <<[DatedHealthSignal(AggregateRecoverySource, EmptyResources, Just(EndMillis))
           EXCEPT !.health = Just(AggregateEvidence(25, EmptyResources))],
      UndatedSignal(AggregateRecoveryUndatedSource, UnknownLifecycleKind,
                    AggregateRecoveryUndatedTarget),
      RejectedSignal(UnknownDeprecationKind, AggregateRecoveryRejectedTarget, <<>>)>>

DeliveryResources(page) == IF page = Page(1, 3) THEN Nothing ELSE EmptyResources

DeliveryEvidence(status, statusCode, page) ==
    [HealthEvidence(DeliveryResources(page)) EXCEPT !.status = status,
                                                   !.delivery = Delivery(statusCode, page)]

DeliverySignal(status, statusCode, page) ==
    [DatedHealthSignal(DeliverySource, DeliveryResources(page), Just(EndMillis))
        EXCEPT !.health = Just(DeliveryEvidence(status, statusCode, page))]

DeliverySignals ==
    <<DeliverySignal(UnknownStatus, ClosedCode, Nothing),
      DeliverySignal(UnknownStatus, OpenCode, Page(2, 2)),
      DeliverySignal(UnknownStatus, UpcomingCode, Nothing),
      DeliverySignal(OngoingStatus, ClosedCode, Page(2, 2)),
      DeliverySignal(ScheduledStatus, ClosedCode, Page(2, 2)),
      DeliverySignal(UpcomingStatus, ClosedCode, Page(2, 2)),
      DeliverySignal(UnknownStatus, OpenCode, Page(1, 3)),
      DeliverySignal(UnknownStatus, Nothing, Page(2, 2)),
      DeliverySignal(CompletedStatus, ClosedCode, Page(2, 2)),
      DeliverySignal(UnknownStatus, OpenCode, Nothing),
      DeliverySignal(UnknownStatus, OpenCode, Page(1, 2))>>

Reverse(sequence) ==
    [index \in DOMAIN sequence |-> sequence[Len(sequence) + 1 - index]]

RankTieSignals ==
    <<HealthSignal(ScheduleSource, Nothing, StartMillis, Just(LaterDeadlineMillis)),
      HealthSignal(ScheduleSource, Nothing, EndMillis, Just(EndMillis)),
      HealthSignal(ScheduleSource, Nothing, StartMillis, Just(EndMillis))>>

HealthTieInput ==
    <<[resources |-> ResourcesB, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesE, eventRegion |-> HealthRegionEast],
      [resources |-> Nothing, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesD, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesA, eventRegion |-> HealthRegionWest],
      [resources |-> EmptyResources, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesC, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesA, eventRegion |-> HealthRegionEast]>>
HealthTieExpected ==
    <<[resources |-> Nothing, eventRegion |-> HealthRegionEast],
      [resources |-> EmptyResources, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesA, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesB, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesC, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesD, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesE, eventRegion |-> HealthRegionEast],
      [resources |-> ResourcesA, eventRegion |-> HealthRegionWest]>>

AcceptedBatch(ties, rankTies, deliveryRows) ==
    rankTies
    \o <<HealthSignal(ScheduleSource, Nothing, LaterDeadlineMillis, Just(LaterDeadlineMillis)),
         DatedHealthSignal(ScheduleSource, Nothing, Nothing)>>
    \o [index \in DOMAIN ties |->
        DatedHealthSignalInRegion(HealthSource, ties[index].resources, Just(EndMillis),
                                  ties[index].eventRegion)]
    \o deliveryRows
    \o <<DatedSignal(EksSource, Date(2031, 95), EksStandardKind,
                     EksTarget, Nothing, Nothing),
         DatedSignal(EksSource, Date(2031, 278), EksExtendedKind,
                     EksTarget, Nothing, Nothing),
         DatedSignal(RdsSource, Date(2031, 95), RdsStandardKind,
                     RdsTargetB, Nothing, Nothing),
         DatedSignal(RdsSource, Date(2031, 95), RdsStandardKind,
                     RdsTargetA, Nothing, Nothing),
         DatedSignal(LambdaBlockSource, Date(2031, 278), LambdaBlockKind,
                     LambdaPythonTarget, Nothing, Nothing),
         DatedSignal(LambdaBlockSource, Date(2031, 156), LambdaBlockKind,
                     LambdaNodeTarget, Nothing, Nothing),
         DatedSignal(LambdaDeprecationSource, Date(2031, 95), LambdaDeprecationKind,
                     LambdaPythonTarget, Nothing, Nothing),
         CertificateSignal(Just(StartMillis)),
         DatedSignal(RetirementSource, Date(2031, 95), RetirementKind,
                     RetirementTarget, Nothing, Nothing)>>

AcceptedSignals == AcceptedBatch(HealthTieInput, RankTieSignals, DeliverySignals)
ReverseAcceptedSignals ==
    AcceptedBatch(Reverse(HealthTieInput), Reverse(RankTieSignals), Reverse(DeliverySignals))

DatedRetirementFixture ==
    DatedSignal(RetirementSource, Date(2031, 95), RetirementKind,
                LargeRetirementTarget, Nothing, Nothing)

AdverseLifecycleSignals ==
    <<UndatedSignal(UndatedRetirementSource, RetirementKind, RetirementTarget),
      DatedSignal(EksSource, Date(2031, 95), EksStandardKind,
                  EksTarget, Nothing, Nothing),
      UndatedSignal(EksSource, EksExtendedKind, EksTarget),
      ExpectedAdverseRejectedLifecycle,
      ExpectedAdverseRejectedTooLongLifecycle,
      UndatedSignal(LifecycleMissingSource, UnknownLifecycleKind, UnknownTarget),
      CertificateSignal(Just(OutsideCalendarInstant)),
      CertificateSignal(Nothing)>>

HealthBudgetBatch(extra, undatedFirst) ==
    LET changes == <<DatedHealthSignal(HealthSource, BudgetResources(0), Just(EndMillis)),
                     UndatedHealthSignal(extra)>>
    IN (IF undatedFirst THEN Reverse(changes) ELSE changes) \o AdverseLifecycleSignals

AdverseSignals == HealthBudgetBatch(0, FALSE)
RetirementAtCapSignals == Append(AdverseSignals, DatedRetirementFixture)
RetirementPlusOneSignals ==
    [position \in DOMAIN RetirementAtCapSignals |->
        LET signal == RetirementAtCapSignals[position]
        IN IF signal.source = UndatedRetirementSource
           THEN [signal EXCEPT !.target = OverCapUndatedRetirementTarget]
           ELSE signal]
MaxAcceptedSignals == 33
MaxCallSignals == MaxAcceptedSignals + 1
MaxAdverseSignals == 10
MaxInvocations == 4
SignalBudget == MaxAcceptedSignals
OverBudgetSignals == Append(AcceptedSignals, AcceptedSignals[Len(AcceptedSignals)])

RetirementAndRowAtCapSignals ==
    LET ordinary == DatedSignal(RdsSource, Date(2031, 95), RdsStandardKind,
                                RdsTargetA, Nothing, Nothing)
    IN [position \in 1..(SignalBudget - 4) |-> ordinary]
       \o <<UndatedSignal(UndatedRetirementSource, RetirementKind, RetirementTarget),
            ExpectedAdverseRejectedLifecycle, ExpectedAdverseRejectedTooLongLifecycle,
            DatedRetirementFixture>>

RetirementAndRowPlusOneSignals ==
    Append(RetirementAndRowAtCapSignals,
           DatedSignal(RetirementSource, Date(2031, 95), RetirementKind,
                       RetirementTarget, Nothing, Nothing))

RecoverySignals ==
    <<RejectedIdTieHigher, UnknownPrefixSignal, RejectedIdTieLower,
      [DatedSignal(UnknownPrefixSource, Date(2031, 95), UnknownLifecycleKind,
                   RecoveryTarget, Nothing, Nothing)
          EXCEPT !.sourceId = <<97>>],
      [DatedSignal(DeliverySource, Date(2031, 95), UnknownLifecycleKind,
                   RecoveryTarget, Nothing, Nothing)
          EXCEPT !.sourceId = <<122>>],
      UndatedIdentitySignals[1], UndatedIdentitySignals[2]>>

RECURSIVE ResourceBytes(_), HealthBytes(_), Preflight(_, _, _, _), PreflightCounts(_, _, _, _, _, _)
ResourceBytes(resources) ==
    IF resources = <<>> THEN 0
    ELSE LET resource == Head(resources)
         IN resource.count * (resource.accountBytes + resource.regionBytes
                              + resource.kindBytes + resource.idBytes)
            + ResourceBytes(Tail(resources))

HealthCharge(signal) ==
    IF signal.health = Nothing THEN 0
    ELSE LET evidence == signal.health.value
             resources == evidence.resources
         IN evidence.sourceIdBytes + evidence.eventArnBytes + evidence.eventRegionBytes
            + (IF resources = Nothing THEN 0 ELSE ResourceBytes(resources.value))

HealthBytes(signals) ==
    IF signals = <<>> THEN 0
    ELSE HealthCharge(Head(signals)) + HealthBytes(Tail(signals))

RetirementCharge(signal) ==
    IF signal.kind # RetirementKind THEN 0
    ELSE LET noticeIdBytes == IF signal.source = UndatedRetirementSource THEN 7 ELSE 5
             serviceBytes == 7
             featureVersionBytes == 2
             resourceBytes ==
                 CASE signal.target = LargeRetirementTarget -> RetirementByteCap - 31
                   [] signal.target = OverCapUndatedRetirementTarget -> 2
                   [] signal.source = UndatedRetirementSource -> 1
                   [] OTHER -> 0
         IN noticeIdBytes + serviceBytes + featureVersionBytes + resourceBytes

UnknownCharge(signal) ==
    IF ~IsUnknownKind(signal.kind) THEN 0
    ELSE LET sourceBytes == IF IsRejected(signal) THEN signal.sourceIdBytes
                            ELSE CASE signal.source = AggregateUndatedSource -> 24
                                      [] signal.source = AggregateOverflowSource -> 25
                                      [] signal.source = AggregateRecoveryUndatedSource -> 33
                                      [] OTHER -> 1
             targetBytes == CASE signal.target = OversizedUnknownTarget -> UnknownByteCap
                               [] signal.target = AggregateUndatedTarget -> 25
                               [] signal.target = AggregateRejectedTarget -> 26
                               [] signal.target = AggregateRecoveryUndatedTarget -> 24
                               [] signal.target = AggregateRecoveryRejectedTarget -> 25
                               [] OTHER -> 1
         IN sourceBytes + targetBytes

Preflight(signals, rows, healthBytes, retirementBytes) ==
    IF signals = <<>> THEN "None"
    ELSE LET signal == Head(signals)
             chargedRetirement == retirementBytes + RetirementCharge(signal)
             chargedHealth == healthBytes + HealthCharge(signal)
         IN IF chargedRetirement > RetirementByteCap THEN "RetirementBytes"
            ELSE IF UnknownCharge(signal) > UnknownByteCap THEN "UnknownBytes"
            ELSE IF rows = SignalBudget THEN "Rows"
            ELSE IF chargedHealth > HealthByteCap THEN "HealthBytes"
            ELSE Preflight(Tail(signals), rows + 1, chargedHealth, chargedRetirement)

IsDated(signal) == signal.source # 0 /\ signal.date.tag = "Some"
IsUndated(signal) == signal.source # 0 /\ signal.date.tag = "None"
IsRejected(signal) == signal.source = 0

PreflightCounts(signals, dated, undated, rejected, retirementBytes, healthBytes) ==
    IF signals = <<>>
    THEN [rows |-> dated + undated + rejected,
          dated |-> dated, undated |-> undated, rejected |-> rejected,
          retirementBytes |-> retirementBytes, healthBytes |-> healthBytes]
    ELSE LET signal == Head(signals)
         IN PreflightCounts(Tail(signals),
                            dated + IF IsDated(signal) THEN 1 ELSE 0,
                            undated + IF IsUndated(signal) THEN 1 ELSE 0,
                            rejected + IF IsRejected(signal) THEN 1 ELSE 0,
                            retirementBytes + RetirementCharge(signal),
                            healthBytes + HealthCharge(signal))
PreflightPlan(signals) == PreflightCounts(signals, 0, 0, 0, 0, 0)
RetirementBytes(signals) == PreflightPlan(signals).retirementBytes
PreflightPlanWellFormed(plan) ==
    /\ plan.rows \in 0..MaxCallSignals
    /\ plan.dated \in 0..MaxCallSignals
    /\ plan.undated \in 0..MaxCallSignals
    /\ plan.rejected \in 0..MaxCallSignals
    /\ plan.retirementBytes \in 0..RetirementByteCap
    /\ plan.healthBytes \in 0..HealthByteCap
    /\ plan.rows = plan.dated + plan.undated + plan.rejected

PlanMatchesCompletion(plan, completion) ==
    /\ plan.rows = Len(completion.dated) + Len(completion.undated) + Len(completion.rejected)
    /\ plan.dated = Len(completion.dated)
    /\ plan.undated = Len(completion.undated)
    /\ plan.rejected = Len(completion.rejected)

BudgetFailure(signals) == Preflight(signals, 0, 0, 0)

CallSignals(index) ==
    IF index <= RepeatLimit THEN AcceptedSignals ELSE AdverseSignals

CompletionSignals(completion) ==
    CASE completion.case = "RetirementAtCap" -> RetirementAtCapSignals
      [] completion.case = "RetirementAndRowAtCap" -> RetirementAndRowAtCapSignals
      [] completion.case = "AggregateAtCap" -> AggregateAtCapSignals
      [] completion.case = "AggregateRecovery" -> AggregateRecoverySignals
      [] completion.case = "Recovery" -> RecoverySignals
      [] OTHER -> CallSignals(completion.invocation)

CompletionMatchesPreflight(completion) ==
    PlanMatchesCompletion(PreflightPlan(CompletionSignals(completion)), completion)

BatchSignals(index, selection, reverseHealthOrder) ==
    CASE selection = "Scheduled" ->
           IF index = 1 /\ reverseHealthOrder THEN ReverseAcceptedSignals
           ELSE IF index > RepeatLimit /\ reverseHealthOrder THEN HealthBudgetBatch(0, TRUE)
           ELSE CallSignals(index)
      [] selection = "RowPlusOne" -> OverBudgetSignals
      [] selection = "HealthPlusOne" -> HealthBudgetBatch(1, FALSE)
      [] selection = "ReverseHealthPlusOne" -> HealthBudgetBatch(1, TRUE)
      [] selection = "RetirementAtCap" -> RetirementAtCapSignals
      [] selection = "RetirementPlusOne" -> RetirementPlusOneSignals
      [] selection = "RetirementAndRowAtCap" -> RetirementAndRowAtCapSignals
      [] selection = "RetirementAndRowPlusOne" -> RetirementAndRowPlusOneSignals
      [] selection = "AggregateAtCap" -> AggregateAtCapSignals
      [] selection = "AggregateBothOver" -> AggregateBothOverSignals
      [] selection = "UnknownAfterValidPrefix" -> UnknownAfterValidPrefixSignals
      [] selection = "AggregateRecovery" -> AggregateRecoverySignals
      [] selection = "Recovery" -> RecoverySignals
      [] selection = "None" -> <<>>

SeqSet(sequence) == {sequence[index] : index \in DOMAIN sequence}

HealthResources == {Nothing, EmptyResources, ResourcesA, ResourcesB, ResourcesC,
                    ResourcesD, ResourcesE, BudgetResources(0), BudgetResources(1)}

HealthWellFormed(kind, health) ==
    IF kind # HealthKind THEN health = Nothing
    ELSE /\ health.tag = "Some"
         /\ LET evidence == health.value
                delivery == evidence.delivery
            IN /\ evidence.eventRegion \in {HealthRegionEast, HealthRegionWest}
               /\ evidence.status \in ScheduledStatus..UnknownStatus
               /\ delivery.statusCode \in {Nothing, OpenCode, UpcomingCode, ClosedCode}
               /\ delivery.page \in {Nothing, Page(1, 2), Page(1, 3), Page(2, 2)}
               /\ IF evidence.eventArnBytes = 44
                  THEN /\ evidence.sourceIdBytes = 11
                       /\ evidence.eventRegionBytes = 9
                       /\ evidence.resources \in HealthResources
                  ELSE evidence \in {AggregateEvidence(22, Just(<<AggregateLongRun(2048)>>)),
                                      AggregateEvidence(23, AggregateResources(0)),
                                      AggregateEvidence(23, AggregateResources(1)),
                                      AggregateEvidence(25, EmptyResources)}

SignalWellFormed(signal) ==
    /\ signal.source \in Sources
    /\ signal.date \in {Nothing} \cup {Just(date) : date \in Dates}
    /\ signal.kind \in Kinds
    /\ signal.target \in Targets
    /\ signal.instant \in Instants
    /\ signal.endInstant \in Instants
    /\ HealthWellFormed(signal.kind, signal.health)
    /\ signal.sourceId \in SourceIds
    /\ signal.sourceIdBytes = Len(signal.sourceId)
    /\ signal.sourceIdBytes \in 0..TooLongSourceIdBytes
    /\ (~IsRejected(signal) => signal.sourceIdBytes \in 1..MaxSourceIdBytes)
    /\ signal.cause \in {Nothing, Just(CauseFor(signal.kind, signal.instant)),
                           SourceIdRejection(signal.sourceIdBytes)}
    /\ (IsDated(signal) => signal.cause = Nothing)
    /\ (IsUndated(signal) => signal.cause = Just(CauseFor(signal.kind, signal.instant)))
    /\ (signal.kind = CertificateKind =>
        /\ signal.date = InstantDate(signal.instant)
        /\ signal.endInstant = Nothing)
    /\ (signal.kind = HealthKind =>
        /\ signal.instant # Nothing
        /\ IF signal.endInstant = Nothing THEN TRUE
           ELSE signal.instant.value.rank <= signal.endInstant.value.rank)
    /\ (IsRejected(signal) =>
        /\ signal.sourceIdBytes \in {0} \cup (MaxSourceIdBytes + 1..TooLongSourceIdBytes)
        /\ signal.date.tag = "Some"
        /\ signal.cause = SourceIdRejection(signal.sourceIdBytes)
        /\ signal.cause # Nothing)
    /\ (IsDated(signal) \/ IsUndated(signal) \/ IsRejected(signal))
    /\ (IsRejected(signal) => IsUnknownKind(signal.kind))
    /\ (IsRejected(signal) => signal.target \in {UnknownTarget, AggregateRejectedTarget,
                                                  AggregateRecoveryRejectedTarget})

EntryOf(signal) ==
    [date |-> signal.date.value, instant |-> signal.instant,
     endInstant |-> signal.endInstant, source |-> signal.source,
     sourceId |-> signal.sourceId,
     kind |-> signal.kind, target |-> signal.target, health |-> signal.health]

DatedEntry(source, date, kind, target, instant, endInstant) ==
    [date |-> date, instant |-> instant, endInstant |-> endInstant,
     source |-> source, sourceId |-> SourceIdFor(source),
     kind |-> kind, target |-> target, health |-> Nothing]

MaxSourceIdEntry ==
    [DatedEntry(RecoverySource, Date(2031, 95), UnknownLifecycleKind,
                UnknownTarget, Nothing, Nothing)
        EXCEPT !.sourceId = MaxSourceIdIdentity]

DatedHealthEntry(source, date, resources, start, endInstant) ==
    DatedHealthEntryInRegion(source, date, resources, start, endInstant, HealthRegionEast)

DatedHealthEntryInRegion(source, date, resources, start, endInstant, eventRegion) ==
    [DatedEntry(source, date, HealthKind, HealthTarget, Just(start), endInstant)
        EXCEPT !.health = Just(HealthEvidenceInRegion(resources, eventRegion))]

UndatedRecord(source, kind, cause, target, instant, endInstant, health) ==
    [source |-> source, sourceId |-> SourceIdFor(source), kind |-> kind,
     cause |-> cause, target |-> target,
     instant |-> instant, endInstant |-> endInstant, health |-> health]

UndatedOf(signal) ==
    [UndatedRecord(signal.source, signal.kind, signal.cause.value, signal.target,
                   signal.instant, signal.endInstant, signal.health)
        EXCEPT !.sourceId = signal.sourceId]

RejectedOf(signal) ==
    [source |-> signal.source, sourceId |-> signal.sourceId,
     sourceIdBytes |-> signal.sourceIdBytes,
     kind |-> signal.kind, cause |-> signal.cause.value, target |-> signal.target]

DateLess(left, right) ==
    left.year < right.year \/ (left.year = right.year /\ left.ordinal < right.ordinal)

OptionalIntLess(left, right) ==
    IF left.tag # right.tag
    THEN left.tag = "None"
    ELSE IF left.tag = "Some" THEN left.value.rank < right.value.rank ELSE FALSE

ResourceKeyLess(left, right) ==
    IF left.account # right.account THEN left.account < right.account
    ELSE IF left.region # right.region THEN left.region < right.region
    ELSE IF left.kind # right.kind THEN left.kind < right.kind
    ELSE left.id < right.id

RECURSIVE SourceIdLess(_, _)
SourceIdLess(left, right) ==
    IF left = right THEN FALSE
    ELSE IF left = <<>> THEN TRUE
    ELSE IF right = <<>> THEN FALSE
    ELSE IF Head(left) # Head(right) THEN Head(left) < Head(right)
    ELSE SourceIdLess(Tail(left), Tail(right))
RECURSIVE ResourcesLess(_, _)
ResourcesLess(left, right) ==
    IF right = <<>> THEN FALSE
    ELSE IF left = <<>> THEN TRUE
    ELSE
        LET l == Head(left)
            r == Head(right)
        IN IF l.key # r.key THEN ResourceKeyLess(l.key, r.key)
           ELSE IF l.count = r.count THEN ResourcesLess(Tail(left), Tail(right))
           ELSE IF l.count < r.count THEN
               ResourcesLess(Tail(left), <<[r EXCEPT !.count = @ - l.count]>> \o Tail(right))
           ELSE ResourcesLess(<<[l EXCEPT !.count = @ - r.count]>> \o Tail(left), Tail(right))

HealthResourcesLess(left, right) ==
    IF left.tag # right.tag THEN left.tag = "None"
    ELSE IF left.tag = "Some" THEN ResourcesLess(left.value, right.value)
    ELSE FALSE

StatusCodeLess(left, right) ==
    IF left = Nothing THEN right # Nothing
    ELSE IF right = Nothing THEN FALSE
    ELSE left.value < right.value

PageLess(left, right) ==
    IF left = Nothing THEN right # Nothing
    ELSE IF right = Nothing THEN FALSE
    ELSE IF left.value.number # right.value.number
         THEN left.value.number < right.value.number
         ELSE left.value.total < right.value.total

DeliveryLess(left, right) ==
    IF left.statusCode # right.statusCode THEN StatusCodeLess(left.statusCode, right.statusCode)
    ELSE PageLess(left.page, right.page)

KindKey(row) ==
    IF row.kind = HealthKind THEN <<row.kind, row.health.value.status, row.health.value.delivery>>
    ELSE <<row.kind>>

KindLess(left, right) ==
    IF left[1] # right[1] THEN left[1] < right[1]
    ELSE IF left[1] # HealthKind THEN FALSE
    ELSE IF left[2] # right[2] THEN left[2] < right[2]
    ELSE DeliveryLess(left[3], right[3])

TargetResources(row) ==
    IF row.kind = HealthKind THEN row.health.value.resources ELSE Nothing

TargetEventRegion(row) ==
    IF row.kind = HealthKind THEN row.health.value.eventRegion ELSE 0

TargetAndTimeLess(left, right) ==
    IF left.target # right.target THEN left.target < right.target
    ELSE IF TargetEventRegion(left) # TargetEventRegion(right) THEN
        TargetEventRegion(left) < TargetEventRegion(right)
    ELSE IF TargetResources(left) # TargetResources(right) THEN
        HealthResourcesLess(TargetResources(left), TargetResources(right))
    ELSE IF left.instant # right.instant THEN OptionalIntLess(left.instant, right.instant)
    ELSE OptionalIntLess(left.endInstant, right.endInstant)

EntryLess(left, right) ==
    IF left.date # right.date THEN DateLess(left.date, right.date)
    ELSE IF left.sourceId # right.sourceId THEN SourceIdLess(left.sourceId, right.sourceId)
    ELSE IF KindKey(left) # KindKey(right) THEN KindLess(KindKey(left), KindKey(right))
    ELSE TargetAndTimeLess(left, right)

UndatedLess(left, right) ==
    IF left.sourceId # right.sourceId THEN SourceIdLess(left.sourceId, right.sourceId)
    ELSE IF KindKey(left) # KindKey(right) THEN KindLess(KindKey(left), KindKey(right))
    ELSE IF left.cause # right.cause THEN CauseRank(left.cause) < CauseRank(right.cause)
    ELSE TargetAndTimeLess(left, right)

RejectedIdLess(left, right) == SourceIdLess(left.sourceId, right.sourceId)

RejectedLess(left, right) ==
    IF RejectedIdLess(left, right) THEN TRUE
    ELSE IF RejectedIdLess(right, left) THEN FALSE
    ELSE IF left.kind # right.kind THEN left.kind < right.kind
    ELSE left.target < right.target

SortBy(sequence, less(_, _)) ==
    LET rank(position) ==
            Cardinality({other \in DOMAIN sequence :
                IF other < position THEN ~less(sequence[position], sequence[other])
                ELSE less(sequence[other], sequence[position])})
        ranked == {<<rank(position), position>> : position \in DOMAIN sequence}
    IN [slot \in 1..Len(sequence) |->
        LET item == CHOOSE pair \in ranked : pair[1] = slot - 1
        IN sequence[item[2]]]

SequenceOrdered(sequence, less(_, _)) ==
    \A left, right \in DOMAIN sequence:
        left < right => less(sequence[left], sequence[right])
                       \/ sequence[left] = sequence[right]

ExpectedScheduleSameDayDated ==
    <<DatedHealthEntry(ScheduleSource, Date(2031, 95), Nothing, StartMillis, Nothing),
      DatedHealthEntry(ScheduleSource, Date(2031, 95), Nothing, StartMillis, Just(EndMillis)),
      DatedHealthEntry(ScheduleSource, Date(2031, 95), Nothing, StartMillis, Just(LaterDeadlineMillis)),
      DatedHealthEntry(ScheduleSource, Date(2031, 95), Nothing, EndMillis, Just(EndMillis))>>

ExpectedScheduleNextDayDated ==
    DatedHealthEntry(ScheduleSource, Date(2031, 96), Nothing,
                     LaterDeadlineMillis, Just(LaterDeadlineMillis))

ExpectedDeliveryEntry(status, statusCode, page) ==
    [DatedHealthEntry(DeliverySource, Date(2031, 95), DeliveryResources(page),
                      StartMillis, Just(EndMillis))
        EXCEPT !.health = Just(DeliveryEvidence(status, statusCode, page))]

ExpectedDeliveryDated ==
    <<ExpectedDeliveryEntry(ScheduledStatus, ClosedCode, Page(2, 2)),
      ExpectedDeliveryEntry(UpcomingStatus, ClosedCode, Page(2, 2)),
      ExpectedDeliveryEntry(OngoingStatus, ClosedCode, Page(2, 2)),
      ExpectedDeliveryEntry(CompletedStatus, ClosedCode, Page(2, 2)),
      ExpectedDeliveryEntry(UnknownStatus, Nothing, Page(2, 2)),
      ExpectedDeliveryEntry(UnknownStatus, OpenCode, Nothing),
      ExpectedDeliveryEntry(UnknownStatus, OpenCode, Page(1, 2)),
      ExpectedDeliveryEntry(UnknownStatus, OpenCode, Page(1, 3)),
      ExpectedDeliveryEntry(UnknownStatus, OpenCode, Page(2, 2)),
      ExpectedDeliveryEntry(UnknownStatus, UpcomingCode, Nothing),
      ExpectedDeliveryEntry(UnknownStatus, ClosedCode, Nothing)>>

ExpectedAcceptedDated ==
    <<DatedEntry(CertificateSource, Date(2031, 95), CertificateKind,
                 CertificateTarget, Just(StartMillis), Nothing),
      DatedEntry(EksSource, Date(2031, 95), EksStandardKind,
                 EksTarget, Nothing, Nothing),
      DatedEntry(LambdaDeprecationSource, Date(2031, 95), LambdaDeprecationKind,
                 LambdaPythonTarget, Nothing, Nothing),
      DatedEntry(RdsSource, Date(2031, 95), RdsStandardKind,
                 RdsTargetA, Nothing, Nothing),
      DatedEntry(RdsSource, Date(2031, 95), RdsStandardKind,
                 RdsTargetB, Nothing, Nothing),
      DatedEntry(RetirementSource, Date(2031, 95), RetirementKind,
                 RetirementTarget, Nothing, Nothing)>>
    \o ExpectedScheduleSameDayDated
    \o [index \in DOMAIN HealthTieExpected |->
        DatedHealthEntryInRegion(HealthSource, Date(2031, 95),
                                 HealthTieExpected[index].resources, StartMillis,
                                 Just(EndMillis), HealthTieExpected[index].eventRegion)]
    \o ExpectedDeliveryDated
    \o <<ExpectedScheduleNextDayDated,
         DatedEntry(LambdaBlockSource, Date(2031, 156), LambdaBlockKind,
                     LambdaNodeTarget, Nothing, Nothing),
         DatedEntry(EksSource, Date(2031, 278), EksExtendedKind,
                     EksTarget, Nothing, Nothing),
         DatedEntry(LambdaBlockSource, Date(2031, 278), LambdaBlockKind,
                     LambdaPythonTarget, Nothing, Nothing)>>

ExpectedAcceptedUndated == <<>>

ExpectedAdverseEksEntry ==
    DatedEntry(EksSource, Date(2031, 95), EksStandardKind, EksTarget, Nothing, Nothing)

ExpectedAdverseHealthEntry ==
    DatedHealthEntry(HealthSource, Date(2031, 95), BudgetResources(0), StartMillis, Just(EndMillis))

ExpectedAdverseDated == <<ExpectedAdverseEksEntry, ExpectedAdverseHealthEntry>>

ExpectedAdverseUndated ==
    <<UndatedRecord(CertificateSource, CertificateKind, "UnknownExpiry", CertificateTarget,
                    Nothing, Nothing, Nothing),
      UndatedRecord(CertificateSource, CertificateKind, "UnrepresentableInstant", CertificateTarget,
                    Just(OutsideCalendarInstant), Nothing, Nothing),
      UndatedRecord(EksSource, EksExtendedKind, "UnknownDate", EksTarget,
                    Nothing, Nothing, Nothing),
      UndatedRecord(LifecycleMissingSource, UnknownLifecycleKind, "UnknownDate", UnknownTarget,
                    Nothing, Nothing, Nothing),
      UndatedRecord(UndatedRetirementSource, RetirementKind, "UnknownDate", RetirementTarget,
                    Nothing, Nothing, Nothing),
      UndatedRecord(UndatedHealthSource, HealthKind, "UnrepresentableInstant", HealthTarget,
                    Just(OutsideCalendarInstant), Nothing, Just(HealthEvidence(BudgetResources(0))))>>

ExpectedAdverseRejected ==
    <<[source |-> 0, sourceId |-> <<>>, sourceIdBytes |-> 0,
       kind |-> UnknownLifecycleKind, cause |-> "MissingSourceId", target |-> UnknownTarget],
       [source |-> 0, sourceId |-> OverlongSourceId(122, 120),
        sourceIdBytes |-> TooLongSourceIdBytes,
        kind |-> UnknownLifecycleKind, cause |-> "SourceIdTooLong", target |-> UnknownTarget]>>

ExpectedDated(index) ==
    IF index <= RepeatLimit THEN ExpectedAcceptedDated ELSE ExpectedAdverseDated
ExpectedUndated(index) ==
    IF index <= RepeatLimit THEN ExpectedAcceptedUndated ELSE ExpectedAdverseUndated
ExpectedRejected(index) ==
    IF index <= RepeatLimit THEN <<>> ELSE ExpectedAdverseRejected

ExpectedCompletion(index) ==
    [invocation |-> index,
     case |-> IF index <= RepeatLimit THEN "Accepted" ELSE "Adverse",
     dated |-> ExpectedDated(index), undated |-> ExpectedUndated(index),
     rejected |-> ExpectedRejected(index)]

ExpectedRetirementCompletion ==
    [ExpectedCompletion(RepeatLimit + 1) EXCEPT
        !.case = "RetirementAtCap",
        !.dated = <<ExpectedAdverseEksEntry,
                    DatedEntry(RetirementSource, Date(2031, 95), RetirementKind,
                               LargeRetirementTarget, Nothing, Nothing),
                    ExpectedAdverseHealthEntry>>]

ExpectedRetirementAndRowCompletion ==
    LET ordinary == DatedEntry(RdsSource, Date(2031, 95), RdsStandardKind,
                               RdsTargetA, Nothing, Nothing)
        notice == DatedEntry(RetirementSource, Date(2031, 95), RetirementKind,
                             LargeRetirementTarget, Nothing, Nothing)
    IN [invocation |-> RepeatLimit + 1, case |-> "RetirementAndRowAtCap",
        dated |-> [position \in 1..(SignalBudget - 4) |-> ordinary] \o <<notice>>,
        undated |-> <<UndatedRecord(UndatedRetirementSource, RetirementKind, "UnknownDate",
                                    RetirementTarget, Nothing, Nothing, Nothing)>>,
        rejected |-> ExpectedAdverseRejected]

ExpectedAggregateHealthEntry(source, sourceBytes, resources) ==
    [DatedHealthEntry(source, Date(2031, 95), resources, StartMillis, Just(EndMillis))
        EXCEPT !.health = Just(AggregateEvidence(sourceBytes, resources))]

ExpectedAggregateUndated(source, target) ==
    <<UndatedRecord(source, UnknownLifecycleKind, "UnknownDate", target,
                    Nothing, Nothing, Nothing)>>

ExpectedAggregateRejected(target) ==
    <<[source |-> 0, sourceId |-> <<>>, sourceIdBytes |-> 0,
       kind |-> UnknownDeprecationKind, cause |-> "MissingSourceId", target |-> target]>>

ExpectedAggregateCompletion ==
    [invocation |-> RepeatLimit + 1, case |-> "AggregateAtCap",
     dated |-> <<ExpectedAggregateHealthEntry(AggregateFirstSource, 22,
                                              Just(<<AggregateLongRun(2048)>>)),
                 ExpectedAggregateHealthEntry(AggregateSecondSource, 23, AggregateResources(0))>>,
     undated |-> ExpectedAggregateUndated(AggregateUndatedSource, AggregateUndatedTarget),
     rejected |-> ExpectedAggregateRejected(AggregateRejectedTarget)]

ExpectedAggregateRecovery ==
    [invocation |-> RepeatLimit + 2, case |-> "AggregateRecovery",
     dated |-> <<ExpectedAggregateHealthEntry(AggregateRecoverySource, 25, EmptyResources)>>,
     undated |-> ExpectedAggregateUndated(AggregateRecoveryUndatedSource,
                                         AggregateRecoveryUndatedTarget),
     rejected |-> ExpectedAggregateRejected(AggregateRecoveryRejectedTarget)]

ExpectedRecoveryRejected ==
    <<[source |-> 0, sourceId |-> RejectedIdOrderLower,
       sourceIdBytes |-> TooLongSourceIdBytes,
       kind |-> UnknownDeprecationKind, cause |-> "SourceIdTooLong",
       target |-> UnknownTarget],
       [source |-> 0, sourceId |-> RejectedIdOrderHigher,
        sourceIdBytes |-> TooLongSourceIdBytes,
        kind |-> UnknownDeprecationKind, cause |-> "SourceIdTooLong",
        target |-> AggregateRejectedTarget]>>

ExpectedRecoveryCompletion ==
    [invocation |-> RepeatLimit + 2,
     case |-> "Recovery",
     dated |-> <<[DatedEntry(UnknownPrefixSource, Date(2031, 95), UnknownLifecycleKind,
                            RecoveryTarget, Nothing, Nothing)
                    EXCEPT !.sourceId = <<97>>],
                [DatedEntry(DeliverySource, Date(2031, 95), UnknownLifecycleKind,
                            RecoveryTarget, Nothing, Nothing)
                    EXCEPT !.sourceId = <<122>>],
                MaxSourceIdEntry>>,
     undated |-> <<[UndatedRecord(RecoverySource, UnknownLifecycleKind, "UnknownDate",
                                  UnknownTarget, Nothing, Nothing, Nothing)
                     EXCEPT !.sourceId = SourceIdFor(RecoverySource)],
                  [UndatedRecord(UnknownPrefixSource, UnknownLifecycleKind, "UnknownDate",
                                 UnknownTarget, Nothing, Nothing, Nothing)
                     EXCEPT !.sourceId = <<122>>>>>,
     rejected |-> ExpectedRecoveryRejected]

ExpectedResult(completion) ==
    CASE completion.case = "RetirementAtCap" -> ExpectedRetirementCompletion
      [] completion.case = "RetirementAndRowAtCap" -> ExpectedRetirementAndRowCompletion
      [] completion.case = "AggregateAtCap" -> ExpectedAggregateCompletion
      [] completion.case = "AggregateRecovery" -> ExpectedAggregateRecovery
      [] completion.case = "Recovery" -> ExpectedRecoveryCompletion
      [] OTHER -> ExpectedCompletion(completion.invocation)

EntryWellFormed(entry) ==
    /\ entry.date \in Dates
    /\ entry.instant \in Instants
    /\ entry.endInstant \in Instants
    /\ entry.source \in Sources \ {0}
    /\ entry.sourceId \in SourceIds
    /\ Len(entry.sourceId) \in 1..MaxSourceIdBytes
    /\ entry.kind \in Kinds
    /\ entry.target \in Targets
    /\ HealthWellFormed(entry.kind, entry.health)

UndatedWellFormed(record) ==
    /\ record.source \in Sources \ {0}
    /\ record.sourceId \in SourceIds
    /\ Len(record.sourceId) \in 1..MaxSourceIdBytes
    /\ record.kind \in Kinds
    /\ record.target \in Targets
    /\ record.instant \in Instants
    /\ record.endInstant \in Instants
    /\ record.cause = CauseFor(record.kind, record.instant)
    /\ HealthWellFormed(record.kind, record.health)

RejectedWellFormed(record) ==
    /\ record.source = 0
    /\ record.sourceId \in SourceIds
    /\ record.sourceIdBytes = Len(record.sourceId)
    /\ record.sourceIdBytes \in 0..TooLongSourceIdBytes
    /\ record.kind \in Kinds
    /\ SourceIdRejection(record.sourceIdBytes) = Just(record.cause)
    /\ record.target \in Targets

CompletionWellFormed(completion) ==
    /\ completion.invocation \in 1..(RepeatLimit + 2)
    /\ completion.case \in {"Accepted", "Adverse", "RetirementAtCap", "RetirementAndRowAtCap",
                            "AggregateAtCap", "Recovery", "AggregateRecovery"}
    /\ (completion.case \in {"RetirementAtCap", "RetirementAndRowAtCap", "AggregateAtCap"}

        => completion.invocation = RepeatLimit + 1)
    /\ (completion.case \in {"Recovery", "AggregateRecovery"}
        <=> completion.invocation = RepeatLimit + 2)
    /\ \A entry \in SeqSet(completion.dated): EntryWellFormed(entry)
    /\ \A record \in SeqSet(completion.undated): UndatedWellFormed(record)
    /\ \A record \in SeqSet(completion.rejected): RejectedWellFormed(record)

VARIABLES callIndex, signalIndex, phase, workDated, workUndated,
          workRejected, publication, history, budgetRefused, batchKind, reverseHealthOrder,
          healthRefusalOrders, preflightPlan, preflightHistory
vars == <<callIndex, signalIndex, phase, workDated, workUndated,
          workRejected, publication, history, budgetRefused, batchKind, reverseHealthOrder,
          healthRefusalOrders, preflightPlan, preflightHistory>>

SelectedSignals == BatchSignals(callIndex, batchKind, reverseHealthOrder)

HealthRefusalOrdersAfter(refusal) ==
    IF refusal = "HealthBytes"
    THEN healthRefusalOrders \cup {IsUndated(Head(SelectedSignals))}
    ELSE healthRefusalOrders

ModelBounds ==
    /\ RepeatLimit \in 1..(MaxInvocations - 2)
    /\ Len(AcceptedSignals) = SignalBudget
    /\ Len(ReverseAcceptedSignals) = SignalBudget
    /\ HealthBytes(ReverseAcceptedSignals) = HealthBytes(AcceptedSignals)
    /\ Len(OverBudgetSignals) = MaxCallSignals
    /\ Len(OverBudgetSignals) > SignalBudget
    /\ HealthBytes(AcceptedSignals) < HealthByteCap
    /\ HealthBytes(OverBudgetSignals) < HealthByteCap
    /\ RetirementBytes(AcceptedSignals) < RetirementByteCap
    /\ RetirementBytes(OverBudgetSignals) < RetirementByteCap
    /\ BudgetFailure(OverBudgetSignals) = "Rows"
    /\ \A undatedFirst \in BOOLEAN:
        LET exact == HealthBudgetBatch(0, undatedFirst)
            over == HealthBudgetBatch(1, undatedFirst)
        IN /\ Len(exact) = MaxAdverseSignals
           /\ Len(over) = MaxAdverseSignals
           /\ MaxAdverseSignals < SignalBudget
           /\ HealthBytes(exact) = HealthByteCap
           /\ HealthBytes(over) = HealthByteCap + 1
           /\ BudgetFailure(exact) = "None"
           /\ BudgetFailure(over) = "HealthBytes"
    /\ Len(RetirementAtCapSignals) = MaxAdverseSignals + 1
    /\ Len(RetirementAtCapSignals) < SignalBudget
    /\ HealthBytes(RetirementAtCapSignals) = HealthByteCap
    /\ RetirementBytes(AdverseSignals) < RetirementByteCap
    /\ RetirementBytes(RetirementAtCapSignals) = RetirementByteCap
    /\ BudgetFailure(RetirementAtCapSignals) = "None"
    /\ Len(RetirementPlusOneSignals) = Len(RetirementAtCapSignals)
    /\ HealthBytes(RetirementPlusOneSignals) = HealthByteCap
    /\ \A signal \in SeqSet(RetirementPlusOneSignals):
        signal.kind = RetirementKind => RetirementCharge(signal) \in 1..(RetirementByteCap - 1)
    /\ RetirementBytes(RetirementPlusOneSignals) = RetirementByteCap + 1
    /\ BudgetFailure(RetirementPlusOneSignals) = "RetirementBytes"
    /\ Len(RetirementAndRowAtCapSignals) = SignalBudget
    /\ RetirementBytes(RetirementAndRowAtCapSignals) = RetirementByteCap
    /\ BudgetFailure(RetirementAndRowAtCapSignals) = "None"
    /\ Len(RetirementAndRowPlusOneSignals) = MaxCallSignals
    /\ LET extra == RetirementAndRowPlusOneSignals[MaxCallSignals]
       IN /\ IsDated(extra)
          /\ extra.kind = RetirementKind
          /\ RetirementCharge(extra) > 0
    /\ SubSeq(RetirementAndRowPlusOneSignals, 1, SignalBudget) = RetirementAndRowAtCapSignals
    /\ BudgetFailure(RetirementAndRowPlusOneSignals) = "RetirementBytes"
    /\ Len(AggregateAtCapSignals) = 4
    /\ Len(AggregateBothOverSignals) = 3
    /\ HealthBytes(AggregateAtCapSignals) = HealthByteCap
    /\ BudgetFailure(AggregateAtCapSignals) = "None"
    /\ HealthBytes(AggregateBothOverSignals) = HealthByteCap + 1
    /\ UnknownCharge(AggregateOversizedUnknown) = UnknownByteCap + 25
    /\ BudgetFailure(AggregateBothOverSignals) = "HealthBytes"
    /\ BudgetFailure(<<UnknownPrefixSignal>>) = "None"
    /\ BudgetFailure(UnknownAfterValidPrefixSignals) = "UnknownBytes"
    /\ Len(AggregateRecoverySignals) = 3
    /\ BudgetFailure(AggregateRecoverySignals) = "None"
    /\ Len(RecoverySignals) = 7
    /\ BudgetFailure(RecoverySignals) = "None"
    /\ \A index \in 1..(RepeatLimit + 2):
        Len(CallSignals(index)) <= MaxCallSignals
    /\ callIndex \in 1..(MaxInvocations + 1)
    /\ signalIndex \in 0..MaxCallSignals
    /\ budgetRefused \in {"None", "Rows", "HealthBytes", "RetirementBytes", "UnknownBytes"}
    /\ Len(workDated) <= MaxAcceptedSignals
    /\ Len(workUndated) <= MaxAdverseSignals
    /\ Len(workRejected) <= MaxAdverseSignals
    /\ Len(history) <= MaxInvocations
    /\ \A completion \in SeqSet(history):
        /\ Len(completion.dated) <= MaxAcceptedSignals
        /\ Len(completion.undated) <= MaxAdverseSignals
        /\ Len(completion.rejected) <= MaxAdverseSignals
    /\ IF publication = Nothing
          THEN TRUE
          ELSE /\ Len(publication.value.dated) <= MaxAcceptedSignals
               /\ Len(publication.value.undated) <= MaxAdverseSignals
               /\ Len(publication.value.rejected) <= MaxAdverseSignals

Init ==
    /\ callIndex = 1
    /\ signalIndex = 0
    /\ phase = "Ready"
    /\ workDated = <<>>
    /\ workUndated = <<>>
    /\ workRejected = <<>>
    /\ publication = Nothing
    /\ history = <<>>
    /\ budgetRefused = "None"
    /\ batchKind = "None"
    /\ reverseHealthOrder \in BOOLEAN
    /\ healthRefusalOrders = {}
    /\ preflightPlan = Nothing
    /\ preflightHistory = <<>>

OfferBatch(choices) ==
    /\ batchKind' \in choices
    /\ phase' = "Admitting"
    /\ UNCHANGED <<callIndex, signalIndex, workDated, workUndated,
                   workRejected, publication, history, budgetRefused, reverseHealthOrder,
                   healthRefusalOrders, preflightPlan, preflightHistory>>

OfferCall ==
    /\ phase = "Ready"
    /\ OfferBatch(IF callIndex = RepeatLimit + 1
                  THEN {"Scheduled", "RowPlusOne", "HealthPlusOne", "RetirementAndRowAtCap",
                        "AggregateAtCap"}
                  ELSE {"Scheduled"})

OfferAfterMixedBuild ==
    /\ phase = "Done"
    /\ callIndex = RepeatLimit + 2
    /\ OfferBatch(CASE publication.value.case = "AggregateAtCap" ->
                           {"AggregateBothOver", "UnknownAfterValidPrefix"}
                       [] publication.value.case = "RetirementAndRowAtCap" ->
                           {"RetirementAndRowPlusOne"}
                       [] OTHER -> {"RowPlusOne"})

StartCall ==
    /\ phase = "Admitting"
    /\ LET refusal == BudgetFailure(SelectedSignals)
       IN /\ phase' = IF refusal = "None" THEN "Processing" ELSE "Refused"
          /\ budgetRefused' = IF refusal = "None" THEN budgetRefused ELSE refusal
          /\ healthRefusalOrders' = HealthRefusalOrdersAfter(refusal)
          /\ preflightPlan' = IF refusal = "None"
                              THEN Just(PreflightPlan(SelectedSignals))
                              ELSE Nothing
    /\ UNCHANGED <<callIndex, signalIndex, workDated, workUndated,
                   workRejected, publication, history, batchKind, reverseHealthOrder,
                   preflightHistory>>

RefusedAfterMixedBuild ==
    /\ phase = "Refused"
    /\ callIndex = RepeatLimit + 2

OfferRetirementAfterRowRefusal ==
    /\ RefusedAfterMixedBuild
    /\ batchKind = "RowPlusOne"
    /\ budgetRefused = "Rows"
    /\ publication.value.case = "RetirementAtCap"
    /\ OfferBatch({"RetirementPlusOne"})

RefusedSimultaneously ==
    /\ RefusedAfterMixedBuild
    /\ batchKind = "RetirementAndRowPlusOne"
    /\ budgetRefused = "RetirementBytes"

RefusedAggregateBothOver ==
    /\ RefusedAfterMixedBuild
    /\ batchKind = "AggregateBothOver"
    /\ budgetRefused = "HealthBytes"

RefusedUnknownAfterValidPrefix ==
    /\ RefusedAfterMixedBuild
    /\ batchKind = "UnknownAfterValidPrefix"
    /\ budgetRefused = "UnknownBytes"

RefusedAggregate == RefusedAggregateBothOver \/ RefusedUnknownAfterValidPrefix

RetryCall ==
    /\ phase = "Refused"
    /\ (~RefusedAfterMixedBuild \/ RefusedSimultaneously \/ RefusedAggregate)
    /\ phase' = "Admitting"
    /\ batchKind' \in CASE RefusedSimultaneously -> {"Recovery"}
                       [] RefusedAggregate -> {"AggregateRecovery"}
                       [] batchKind = "HealthPlusOne" -> {"ReverseHealthPlusOne"}
                       [] batchKind = "ReverseHealthPlusOne" /\ ~reverseHealthOrder ->
                              {"Scheduled", "RetirementAtCap"}
                       [] OTHER -> {"Scheduled"}
    /\ UNCHANGED <<callIndex, signalIndex, workDated, workUndated,
                   workRejected, publication, history, budgetRefused, reverseHealthOrder,
                   healthRefusalOrders, preflightPlan, preflightHistory>>

ConsumeSignal ==
    /\ phase = "Processing"
    /\ signalIndex < Len(SelectedSignals)
    /\ LET signal == SelectedSignals[signalIndex + 1]
       IN /\ workDated' =
              IF IsDated(signal) THEN Append(workDated, EntryOf(signal)) ELSE workDated
          /\ workUndated' =
              IF IsUndated(signal) THEN Append(workUndated, UndatedOf(signal)) ELSE workUndated
          /\ workRejected' =
              IF IsRejected(signal) THEN Append(workRejected, RejectedOf(signal)) ELSE workRejected
    /\ signalIndex' = signalIndex + 1
    /\ UNCHANGED <<callIndex, phase, publication, history, budgetRefused, batchKind, reverseHealthOrder,
                   healthRefusalOrders, preflightPlan, preflightHistory>>

FinishCall ==
    /\ phase = "Processing"
    /\ signalIndex = Len(SelectedSignals)
    /\ LET result ==
              [invocation |-> callIndex,
               case |-> CASE batchKind \in {"RetirementAtCap", "RetirementAndRowAtCap", "AggregateAtCap",
                                           "Recovery", "AggregateRecovery"} -> batchKind
                          [] callIndex <= RepeatLimit -> "Accepted"
                          [] OTHER -> "Adverse",
               dated |-> SortBy(workDated, EntryLess),
               undated |-> SortBy(workUndated, UndatedLess),
               rejected |-> SortBy(workRejected, RejectedLess)]
       IN /\ history' = Append(history, result)
          /\ publication' = Just(result)
          /\ preflightHistory' = Append(preflightHistory, preflightPlan.value)
          /\ preflightPlan' = Nothing
    /\ callIndex' = callIndex + 1
    /\ signalIndex' = 0
    /\ phase' = IF callIndex >= RepeatLimit + 1 THEN "Done" ELSE "Ready"
    /\ workDated' = <<>>
    /\ workUndated' = <<>>
    /\ workRejected' = <<>>
    /\ batchKind' = "None"
    /\ UNCHANGED <<budgetRefused, reverseHealthOrder, healthRefusalOrders>>

PreflightPublicationEquality ==
    /\ Len(preflightHistory) = Len(history)
    /\ \A position \in DOMAIN history:
        /\ PlanMatchesCompletion(preflightHistory[position], history[position])
        /\ preflightHistory[position] = PreflightPlan(CompletionSignals(history[position]))
    /\ IF phase = "Processing"
          THEN /\ preflightPlan = Just(PreflightPlan(SelectedSignals))
               /\ Len(workDated) <= preflightPlan.value.dated
               /\ Len(workUndated) <= preflightPlan.value.undated
               /\ Len(workRejected) <= preflightPlan.value.rejected
               /\ Len(workDated) + Len(workUndated) + Len(workRejected) = signalIndex
          ELSE preflightPlan = Nothing
    /\ IF publication = Nothing
          THEN TRUE
          ELSE /\ CompletionMatchesPreflight(publication.value)
               /\ Len(history) > 0
               /\ PlanMatchesCompletion(preflightHistory[Len(history)], publication.value)

Drained ==
    /\ \/ phase = "Done"
       \/ RefusedAfterMixedBuild /\ ~RefusedSimultaneously /\ ~RefusedAggregate
    /\ UNCHANGED vars
Next == OfferCall \/ OfferAfterMixedBuild \/ OfferRetirementAfterRowRefusal
        \/ StartCall \/ RetryCall \/ ConsumeSignal \/ FinishCall \/ Drained
Spec == Init /\ [][Next]_vars
       /\ WF_vars(OfferCall)
       /\ WF_vars(StartCall)
       /\ WF_vars(RetryCall)
       /\ WF_vars(ConsumeSignal)
       /\ WF_vars(FinishCall)

InputsWellFormed ==
    /\ RepeatLimit \in 1..2
    /\ \A signals \in {AcceptedSignals, ReverseAcceptedSignals, OverBudgetSignals,
                      RetirementAtCapSignals, RetirementPlusOneSignals,
                      RetirementAndRowAtCapSignals, RetirementAndRowPlusOneSignals,
                      AggregateAtCapSignals, AggregateBothOverSignals,
                      UnknownAfterValidPrefixSignals, AggregateRecoverySignals, RecoverySignals}
                     \cup {HealthBudgetBatch(extra, order) : extra \in 0..1, order \in BOOLEAN}:
        \A signal \in SeqSet(signals): SignalWellFormed(signal)

TypeOK ==
    /\ InputsWellFormed
    /\ reverseHealthOrder \in BOOLEAN
    /\ healthRefusalOrders \subseteq BOOLEAN
    /\ callIndex \in 1..(RepeatLimit + 3)
    /\ phase \in {"Ready", "Admitting", "Processing", "Done", "Refused"}
    /\ batchKind \in {"None", "Scheduled", "RowPlusOne", "HealthPlusOne", "ReverseHealthPlusOne",
                     "RetirementAtCap", "RetirementPlusOne", "RetirementAndRowAtCap",
                     "RetirementAndRowPlusOne", "AggregateAtCap", "AggregateBothOver",
                     "UnknownAfterValidPrefix", "Recovery", "AggregateRecovery"}
    /\ (batchKind = "None" <=> phase \in {"Ready", "Done"})
    /\ signalIndex \in 0..Len(SelectedSignals)
    /\ \A entry \in SeqSet(workDated): EntryWellFormed(entry)
    /\ \A record \in SeqSet(workUndated): UndatedWellFormed(record)
    /\ \A record \in SeqSet(workRejected): RejectedWellFormed(record)
    /\ IF publication = Nothing
          THEN TRUE
          ELSE /\ publication.tag = "Some"
               /\ CompletionWellFormed(publication.value)
    /\ \A completion \in SeqSet(history): CompletionWellFormed(completion)
    /\ Len(history) <= RepeatLimit + 2
    /\ (preflightPlan = Nothing \/
       /\ preflightPlan.tag = "Some"
       /\ PreflightPlanWellFormed(preflightPlan.value))
    /\ (phase = "Processing" <=> preflightPlan # Nothing)
    /\ (phase = "Refused" => preflightPlan = Nothing)
    /\ \A plan \in SeqSet(preflightHistory): PreflightPlanWellFormed(plan)
    /\ Len(preflightHistory) <= RepeatLimit + 2

WorkClearedWhenIdle ==
    phase = "Processing"
    \/ /\ workDated = <<>>
       /\ workUndated = <<>>
       /\ workRejected = <<>>
       /\ signalIndex = 0

ConservedWork ==
    phase # "Processing"
    \/ Len(workDated) + Len(workUndated) + Len(workRejected) = signalIndex

PublicationIsLatest ==
    publication = (IF Len(history) = 0 THEN Nothing ELSE Just(history[Len(history)]))

NoStagedPublication ==
    IF publication = Nothing THEN TRUE
    ELSE publication.value.invocation < callIndex

ResultOf(completion) ==
    [dated |-> completion.dated, undated |-> completion.undated,
     rejected |-> completion.rejected]

NoPartialPublication ==
    /\ \A position \in DOMAIN history:
        /\ history[position].invocation = position
        /\ history[position] = ExpectedResult(history[position])
    /\ IF publication = Nothing
          THEN TRUE
          ELSE publication.value = history[Len(history)]

OverBudgetTransition ==
    IF phase = "Admitting"
    THEN LET refusal == BudgetFailure(SelectedSignals)
         IN refusal # "None" =>
             /\ phase' = "Refused"
             /\ budgetRefused' = refusal
             /\ healthRefusalOrders' = HealthRefusalOrdersAfter(refusal)
             /\ UNCHANGED <<callIndex, signalIndex, workDated, workUndated,
                            workRejected, publication, history, batchKind, reverseHealthOrder,
                            preflightPlan, preflightHistory>>
    ELSE TRUE

OverBudgetTransitionSafe == [][OverBudgetTransition]_vars

MixedPublicationIntact ==
    /\ Len(history) = RepeatLimit + 1
    /\ publication \in {Just(ExpectedCompletion(RepeatLimit + 1)),
                        Just(ExpectedRetirementCompletion), Just(ExpectedRetirementAndRowCompletion),
                        Just(ExpectedAggregateCompletion)}
    /\ publication.value.dated # <<>>
    /\ publication.value.undated # <<>>
    /\ publication.value.rejected # <<>>

PublishedExactCap(completion, signals) ==
    /\ MixedPublicationIntact
    /\ publication = Just(completion)
    /\ Len(preflightHistory) = Len(history)
    /\ preflightHistory[Len(history)] = PreflightPlan(signals)

OverBudgetRefusalSafe ==
    /\ (phase = "Processing" =>
        /\ Len(SelectedSignals) <= SignalBudget
        /\ HealthBytes(SelectedSignals) <= HealthByteCap
        /\ RetirementBytes(SelectedSignals) <= RetirementByteCap
        /\ \A signal \in SeqSet(SelectedSignals): UnknownCharge(signal) <= UnknownByteCap)
    /\ (phase = "Refused" =>
        /\ CASE budgetRefused = "HealthBytes" ->
                  /\ Len(SelectedSignals) <= SignalBudget
                  /\ HealthBytes(SelectedSignals) = HealthByteCap + 1
                  /\ RetirementBytes(SelectedSignals) <= RetirementByteCap
             [] budgetRefused = "UnknownBytes" ->
                  /\ batchKind = "UnknownAfterValidPrefix"
                  /\ UnknownCharge(AggregateOversizedUnknown) > UnknownByteCap
                  /\ BudgetFailure(<<Head(SelectedSignals)>>) = "None"
             [] budgetRefused = "RetirementBytes" ->
                  /\ HealthBytes(SelectedSignals) <= HealthByteCap
                  /\ IF batchKind = "RetirementAndRowPlusOne"
                     THEN /\ Len(SelectedSignals) = MaxCallSignals
                          /\ RetirementBytes(SelectedSignals) > RetirementByteCap
                     ELSE /\ batchKind = "RetirementPlusOne"
                          /\ Len(SelectedSignals) < SignalBudget
                          /\ RetirementBytes(SelectedSignals) = RetirementByteCap + 1
             [] OTHER ->
                  /\ budgetRefused = "Rows"
                  /\ Len(SelectedSignals) = SignalBudget + 1
                  /\ HealthBytes(SelectedSignals) < HealthByteCap
                  /\ RetirementBytes(SelectedSignals) < RetirementByteCap
        /\ signalIndex = 0
        /\ workDated = <<>>
        /\ workUndated = <<>>
        /\ workRejected = <<>>
        /\ IF RefusedAfterMixedBuild
           THEN CASE batchKind = "AggregateBothOver" ->
                         /\ budgetRefused = "HealthBytes"
                         /\ UnknownCharge(SelectedSignals[Len(SelectedSignals)]) > UnknownByteCap
                         /\ PublishedExactCap(ExpectedAggregateCompletion, AggregateAtCapSignals)
                     [] batchKind = "UnknownAfterValidPrefix" ->
                         /\ budgetRefused = "UnknownBytes"
                         /\ PublishedExactCap(ExpectedAggregateCompletion, AggregateAtCapSignals)
                     [] batchKind = "RetirementAndRowPlusOne" ->
                         /\ budgetRefused = "RetirementBytes"
                         /\ PublishedExactCap(ExpectedRetirementAndRowCompletion,
                                               RetirementAndRowAtCapSignals)
                     [] batchKind = "RetirementPlusOne" ->
                         /\ budgetRefused = "RetirementBytes"
                         /\ PublishedExactCap(ExpectedRetirementCompletion, RetirementAtCapSignals)
                     [] OTHER -> budgetRefused = "Rows" /\ MixedPublicationIntact
           ELSE /\ Len(history) = RepeatLimit
                /\ callIndex = RepeatLimit + 1
                /\ publication = Just(ExpectedCompletion(RepeatLimit)))

PublicationTransition ==
    ~(phase = "Processing" /\ signalIndex = Len(SelectedSignals)) =>
        UNCHANGED <<publication, history, preflightHistory>>

PublicationTransitionSafe == [][PublicationTransition]_vars

RecoveryAdmission ==
    /\ ((phase' = "Admitting" /\ batchKind' = "Recovery") => RefusedSimultaneously)
    /\ ((phase' = "Admitting" /\ batchKind' = "AggregateRecovery") => RefusedAggregate)

RecoveryAdmissionSafe == [][RecoveryAdmission]_vars

NoInvalidPublication ==
    /\ \A completion \in SeqSet(history):
        /\ completion.dated = ExpectedResult(completion).dated
        /\ \A entry \in SeqSet(completion.dated): entry.source # 0
    /\ IF publication = Nothing
          THEN TRUE
          ELSE /\ publication.value.dated = ExpectedResult(publication.value).dated
               /\ \A entry \in SeqSet(publication.value.dated): entry.source # 0

MaxSourceIdPublished(completion) ==
    /\ completion.case = "Recovery"
    /\ \E signal \in SeqSet(CompletionSignals(completion)):
        /\ signal = UnknownPrefixSignal
        /\ signal.source = RecoverySource
        /\ IsDated(signal)
        /\ signal.sourceId = MaxSourceIdIdentity
        /\ signal.sourceIdBytes = MaxSourceIdBytes
        /\ SignalWellFormed(signal)
        /\ EntryOf(signal) = MaxSourceIdEntry
    /\ MaxSourceIdEntry \in SeqSet(completion.dated)

DatedOriginsRetained ==
    /\ \A completion \in SeqSet(history):
        /\ completion.dated = ExpectedResult(completion).dated
        /\ (completion.case = "Recovery" => MaxSourceIdPublished(completion))
    /\ (publication = Nothing
       \/ publication.value.case # "Recovery"
       \/ MaxSourceIdPublished(publication.value))

UndatedOriginsRetained ==
    \A completion \in SeqSet(history):
        completion.undated = ExpectedResult(completion).undated

HealthSignalCount(signals) ==
    Cardinality({position \in DOMAIN signals :
        IsDated(signals[position]) /\ signals[position].source = HealthSource})

HealthEntryCount(entries) ==
    Cardinality({position \in DOMAIN entries :
        entries[position].source = HealthSource})

HealthIntervalsRetained(entries) ==
    \A position \in DOMAIN entries:
        entries[position].source = HealthSource
        /\ entries[position].kind = HealthKind
        /\ entries[position].target = HealthTarget
        => /\ entries[position].instant = Just(StartMillis)
           /\ entries[position].endInstant = Just(EndMillis)

HealthIntervalsRetainedInResults ==
    /\ HealthIntervalsRetained(ExpectedAcceptedDated)
    /\ \A completion \in SeqSet(history):
        HealthIntervalsRetained(completion.dated)
    /\ IF publication = Nothing
          THEN TRUE
          ELSE HealthIntervalsRetained(publication.value.dated)

RepeatedHealthRowsRetained ==
    /\ HealthSignalCount(AcceptedSignals) = 8
    /\ HealthEntryCount(ExpectedAcceptedDated) = 8
    /\ \A completion \in SeqSet(history):
        HealthEntryCount(completion.dated) =
            HealthSignalCount(CompletionSignals(completion))
    /\ IF publication = Nothing
          THEN TRUE
          ELSE HealthEntryCount(publication.value.dated) =
               HealthSignalCount(CompletionSignals(publication.value))

EksDatedRowCount(entries, kind) ==
    Cardinality({position \in DOMAIN entries :
        entries[position].source = EksSource
        /\ entries[position].kind = kind})

EksUndatedRowCount(records, kind) ==
    Cardinality({position \in DOMAIN records :
        records[position].source = EksSource
        /\ records[position].kind = kind})

ExtendedSupportDatedRetained(completion) ==
    \E entry \in SeqSet(completion.dated):
        /\ entry.source = EksSource
        /\ entry.kind = EksExtendedKind
        /\ entry.date = Date(2031, 278)
        /\ entry.target = EksTarget

EksRowsRetained(completion) ==
    /\ EksDatedRowCount(completion.dated, EksStandardKind) = 1
    /\ EksUndatedRowCount(completion.undated, EksStandardKind) = 0
    /\ \E entry \in SeqSet(completion.dated):
        /\ entry.source = EksSource
        /\ entry.kind = EksStandardKind
        /\ entry.date = Date(2031, 95)
        /\ entry.target = EksTarget
    /\ IF completion.case # "Accepted"
          THEN /\ EksDatedRowCount(completion.dated, EksExtendedKind) = 0
               /\ EksUndatedRowCount(completion.undated, EksExtendedKind) = 1
               /\ \E record \in SeqSet(completion.undated):
                    /\ record.source = EksSource
                    /\ record.kind = EksExtendedKind
                    /\ record.cause = "UnknownDate"
                    /\ record.target = EksTarget
          ELSE /\ EksDatedRowCount(completion.dated, EksExtendedKind) = 1
               /\ EksUndatedRowCount(completion.undated, EksExtendedKind) = 0
               /\ ExtendedSupportDatedRetained(completion)

HasEksRows(completion) == completion.case \in {"Accepted", "Adverse", "RetirementAtCap"}

EksRowsRetainedInResults ==
    /\ \A completion \in SeqSet(history):
        HasEksRows(completion) => EksRowsRetained(completion)
    /\ IF publication = Nothing
          THEN TRUE
          ELSE HasEksRows(publication.value) => EksRowsRetained(publication.value)

DatedSourcesSorted ==
    /\ \A completion \in SeqSet(history):
        /\ SequenceOrdered(completion.dated, EntryLess)
        /\ (completion.case = "Recovery" => DatedIdentityOrderWitness(completion))
    /\ (publication = Nothing
       \/ publication.value.case # "Recovery"
       \/ DatedIdentityOrderWitness(publication.value))

RejectedSourcesSorted ==
    /\ \A completion \in SeqSet(history):
        /\ SequenceOrdered(completion.rejected, RejectedLess)
        /\ (completion.case = "Recovery" =>
            /\ completion.rejected = ExpectedRecoveryRejected
            /\ RejectedSourceIdOrderWitness(completion)
            /\ RejectedSourceIdentityWitness(completion))
    /\ (publication = Nothing
       \/ publication.value.case # "Recovery"
       \/ /\ publication.value.rejected = ExpectedRecoveryRejected
          /\ RejectedSourceIdOrderWitness(publication.value)
          /\ RejectedSourceIdentityWitness(publication.value))

UndatedSourceIdOrderWitness(completion) ==
    /\ completion.case = "Recovery"
    /\ completion.undated = ExpectedRecoveryCompletion.undated
    /\ completion.undated[1].sourceId = SourceIdFor(RecoverySource)
    /\ completion.undated[2].sourceId = <<122>>
    /\ completion.undated[1].source > completion.undated[2].source
    /\ SourceIdLess(completion.undated[1].sourceId, completion.undated[2].sourceId)

UndatedSourcesSorted ==
    /\ \A completion \in SeqSet(history):
        /\ SequenceOrdered(completion.undated, UndatedLess)
        /\ (completion.case = "Recovery" => UndatedSourceIdOrderWitness(completion))
    /\ (publication = Nothing
       \/ publication.value.case # "Recovery"
       \/ UndatedSourceIdOrderWitness(publication.value))

RejectedSourceIdOrderWitness(completion) ==
    /\ completion.case = "Recovery"
    /\ completion.rejected = ExpectedRecoveryRejected
    /\ Len(completion.rejected) = 2
    /\ completion.rejected[1].sourceIdBytes = completion.rejected[2].sourceIdBytes
    /\ completion.rejected[1].sourceId[RejectedIdOrderPosition] = 97
    /\ completion.rejected[2].sourceId[RejectedIdOrderPosition] = 122
    /\ completion.rejected[1].sourceId[RejectedIdOrderPosition] <
       completion.rejected[2].sourceId[RejectedIdOrderPosition]
    /\ \A position \in 1..TooLongSourceIdBytes:
        position # RejectedIdOrderPosition =>
            completion.rejected[1].sourceId[position] =
            completion.rejected[2].sourceId[position]
    /\ completion.rejected[1].target > completion.rejected[2].target
    /\ RejectedIdLess(completion.rejected[1], completion.rejected[2])
    /\ ~RejectedIdLess(completion.rejected[2], completion.rejected[1])
DatedIdentityOrderWitness(completion) ==
    /\ completion.case = "Recovery"
    /\ Len(completion.dated) = 3
    /\ completion.dated[1].sourceId = <<97>>
    /\ completion.dated[2].sourceId = <<122>>
    /\ completion.dated[3].sourceId = MaxSourceIdIdentity
    /\ completion.dated[1].sourceId <> SourceIdFor(completion.dated[1].source)
    /\ completion.dated[2].sourceId <> SourceIdFor(completion.dated[2].source)
    /\ completion.dated[3].source = RecoverySource
    /\ completion.dated[3].sourceId = MaxSourceIdIdentity
    /\ Len(completion.dated[3].sourceId) = MaxSourceIdBytes
    /\ Len(completion.dated[3].sourceId) > Len(completion.dated[2].sourceId)
    /\ SourceIdLess(completion.dated[1].sourceId, completion.dated[2].sourceId)
    /\ SourceIdLess(completion.dated[2].sourceId, completion.dated[3].sourceId)
    /\ completion.dated[1].source > completion.dated[2].source
    /\ completion.dated[2].source > completion.dated[3].source

RejectedSourceIdentityWitness(completion) ==
    /\ completion.case = "Recovery"
    /\ Len(completion.rejected) = 2
    /\ completion.rejected[1].sourceId = RejectedIdOrderLower
    /\ completion.rejected[2].sourceId = RejectedIdOrderHigher
    /\ Len(completion.rejected[1].sourceId) = TooLongSourceIdBytes
    /\ Len(completion.rejected[2].sourceId) = TooLongSourceIdBytes
    /\ completion.rejected[1].sourceId[RejectedIdOrderPosition] = 97
    /\ completion.rejected[2].sourceId[RejectedIdOrderPosition] = 122
    /\ completion.rejected[1].target > completion.rejected[2].target
    /\ SourceIdLess(completion.rejected[1].sourceId,
                    completion.rejected[2].sourceId)
    /\ RejectedLess(completion.rejected[1], completion.rejected[2])


VisiblePublicationImmutable ==
    /\ PublicationIsLatest
    /\ NoStagedPublication
    /\ RepeatedHealthRowsRetained

PublicationMatchesHistory == PublicationIsLatest

OrderedCompositionPreserved ==
    \A completion \in SeqSet(history):
        completion = ExpectedResult(completion)

AdverseKeepsEksStandardDatedAndExtendedUndated ==
    \A completion \in SeqSet(history):
        completion.case = "Adverse" =>
            /\ completion.dated = ExpectedAdverseDated
            /\ completion.undated = ExpectedAdverseUndated
            /\ completion.rejected = ExpectedAdverseRejected

AdverseRejectsUnknownLifecycle ==
    \A completion \in SeqSet(history):
        completion.case \in {"Adverse", "RetirementAtCap"} =>
            completion.rejected = ExpectedAdverseRejected

ConsumedSignalsConserved ==
    /\ ConservedWork
    /\ \A completion \in SeqSet(history):
        LET signals == CompletionSignals(completion)
        IN /\ Len(completion.dated) =
                  Cardinality({position \in DOMAIN signals : IsDated(signals[position])})
           /\ Len(completion.undated) =
                  Cardinality({position \in DOMAIN signals : IsUndated(signals[position])})
           /\ Len(completion.rejected) =
                  Cardinality({position \in DOMAIN signals : IsRejected(signals[position])})

ScheduleRankAndDateOrder(entries) ==
    SelectSeq(entries, LAMBDA entry : entry.source = ScheduleSource)
        = ExpectedScheduleSameDayDated \o <<ExpectedScheduleNextDayDated>>

NoStaleResult ==
    /\ Len(history) = callIndex - 1
    /\ (publication = Nothing \/ publication.value.invocation = callIndex - 1)
DeadlineTieBreakPreserved ==
    /\ \A completion \in SeqSet(history):
        completion.case # "Accepted"
        \/ ScheduleRankAndDateOrder(completion.dated)
    /\ IF publication = Nothing
          THEN TRUE
          ELSE publication.value.case # "Accepted"
               \/ ScheduleRankAndDateOrder(publication.value.dated)

AcceptedCompletionCount ==
    Cardinality({position \in DOMAIN history : history[position].case = "Accepted"})

AcceptedPrefixComplete ==
    /\ Len(history) >= RepeatLimit
    /\ \A position \in 1..RepeatLimit:
        history[position] = ExpectedCompletion(position)

AcceptedRepeatsIdentical ==
    \A left, right \in DOMAIN history:
        /\ history[left].case = "Accepted"
        /\ history[right].case = "Accepted"
        => ResultOf(history[left]) = ResultOf(history[right])

AdverseReplacesAccepted ==
    /\ Len(history) = RepeatLimit + 1
    /\ history[Len(history)].case = "Adverse"
    /\ AcceptedCompletionCount = RepeatLimit
    /\ \A position \in 1..RepeatLimit:
        history[position] = ExpectedCompletion(position)
    /\ AcceptedRepeatsIdentical
    /\ ResultOf(history[Len(history)]) # ResultOf(history[1])

SameDateDistinctOrigins(entries) ==
    \E left, right \in DOMAIN entries:
        /\ left < right
        /\ entries[left].date = entries[right].date
        /\ entries[left].sourceId # entries[right].sourceId

SameOriginDistinctTargets(entries) ==
    \E left, right \in DOMAIN entries:
        /\ left < right
        /\ entries[left].date = entries[right].date
        /\ entries[left].sourceId = entries[right].sourceId
        /\ entries[left].kind = entries[right].kind
        /\ entries[left].target # entries[right].target

SameDateIdentityOrder(entries) ==
    \A left, right \in DOMAIN entries:
        left < right /\ entries[left].date = entries[right].date =>
            SourceIdLess(entries[left].sourceId, entries[right].sourceId)
            \/ (entries[left].sourceId = entries[right].sourceId
                /\ (KindLess(KindKey(entries[left]), KindKey(entries[right]))
                    \/ (KindKey(entries[left]) = KindKey(entries[right])
                        /\ (TargetAndTimeLess(entries[left], entries[right])
                            \/ entries[left] = entries[right]))))

ExtendedSupportUndatedRetained(completion) ==
    /\ \E record \in SeqSet(completion.undated):
        /\ record.source = EksSource
        /\ record.kind = EksExtendedKind
        /\ record.cause = "UnknownDate"
        /\ record.target = EksTarget
    /\ \A entry \in SeqSet(completion.dated):
        ~(entry.source = EksSource /\ entry.kind = EksExtendedKind)

HealthResourceTieOrder(entries) ==
    LET tied == SelectSeq(entries, LAMBDA entry :
        /\ entry.date = Date(2031, 95)
        /\ entry.source = HealthSource
        /\ entry.kind = HealthKind
        /\ entry.target = HealthTarget
        /\ entry.instant = Just(StartMillis)
        /\ entry.endInstant = Just(EndMillis))
    IN [index \in DOMAIN tied |->
        [resources |-> tied[index].health.value.resources,
         eventRegion |-> tied[index].health.value.eventRegion]] = HealthTieExpected

HealthResourceTieBreakPreserved ==
    \A completion \in SeqSet(history):
        completion.case = "Accepted" => HealthResourceTieOrder(completion.dated)

HealthDeliveryOrder(entries) ==
    SelectSeq(entries, LAMBDA entry : entry.source = DeliverySource) = ExpectedDeliveryDated

HealthDeliveryOrderPreserved ==
    \A completion \in SeqSet(history):
        completion.case = "Accepted" => HealthDeliveryOrder(completion.dated)

EdgeWitness(completion) ==
    /\ completion = ExpectedCompletion(1)
    /\ SameDateDistinctOrigins(completion.dated)
    /\ SameOriginDistinctTargets(completion.dated)
    /\ ScheduleRankAndDateOrder(completion.dated)
    /\ HealthResourceTieOrder(completion.dated)
    /\ HealthDeliveryOrder(completion.dated)
    /\ HealthIntervalsRetained(completion.dated)
    /\ EksRowsRetained(completion)
    /\ SameDateIdentityOrder(completion.dated)
    /\ ExtendedSupportDatedRetained(completion)

HappyWitnessReached ==
    /\ ~reverseHealthOrder
    /\ publication # Nothing
    /\ Len(CallSignals(RepeatLimit)) = SignalBudget
    /\ Len(history) >= RepeatLimit
    /\ publication.value.invocation = RepeatLimit
    /\ publication.value = ExpectedCompletion(RepeatLimit)
    /\ PublicationIsLatest
    /\ HealthIntervalsRetained(publication.value.dated)
    /\ EksRowsRetained(publication.value)
    /\ phase = "Ready"
    /\ callIndex = RepeatLimit + 1
    /\ Len(history) = RepeatLimit
    /\ AcceptedPrefixComplete
    /\ AcceptedRepeatsIdentical

NotReachedHappy == ~HappyWitnessReached

SourceIdRejectionWitness(completion) ==
    /\ completion.rejected = ExpectedAdverseRejected
    /\ {record.cause : record \in SeqSet(completion.rejected)}
       = {"MissingSourceId", "SourceIdTooLong"}
    /\ SourceIdRejection(0) = Just("MissingSourceId")
    /\ SourceIdRejection(MaxSourceIdBytes) = Nothing
    /\ SourceIdRejection(TooLongSourceIdBytes) = Just("SourceIdTooLong")
    /\ IsDated(UnknownPrefixSignal)
    /\ Len(UnknownPrefixSignal.sourceId) = MaxSourceIdBytes
    /\ UnknownPrefixSignal.sourceId = MaxSourceIdIdentity
    /\ UnknownPrefixSignal.sourceIdBytes = MaxSourceIdBytes
    /\ SignalWellFormed(UnknownPrefixSignal)
    /\ IsRejected(RejectedSignal(UnknownLifecycleKind, UnknownTarget, <<>>))
    /\ SignalWellFormed(RejectedSignal(UnknownLifecycleKind, UnknownTarget, <<>>))
    /\ IsRejected(RejectedSignal(UnknownLifecycleKind, UnknownTarget,
                                OverlongSourceId(122, 120)))
    /\ SignalWellFormed(RejectedSignal(UnknownLifecycleKind, UnknownTarget,
                                      OverlongSourceId(122, 120)))

FailureWitnessReached ==
    /\ reverseHealthOrder
    /\ publication # Nothing
    /\ Len(history) >= RepeatLimit + 1
    /\ publication.value.invocation = RepeatLimit + 1
    /\ publication.value = ExpectedCompletion(RepeatLimit + 1)
    /\ PublicationIsLatest
    /\ phase = "Done"
    /\ Len(history) = RepeatLimit + 1
    /\ AcceptedPrefixComplete
    /\ AcceptedCompletionCount = RepeatLimit
    /\ AcceptedRepeatsIdentical
    /\ budgetRefused = "None"
    /\ ResultOf(publication.value) # ResultOf(history[RepeatLimit])
    /\ publication.value.dated = ExpectedAdverseDated
    /\ publication.value.undated = ExpectedAdverseUndated
    /\ publication.value.rejected = ExpectedAdverseRejected
    /\ SourceIdRejectionWitness(publication.value)
    /\ ExtendedSupportUndatedRetained(publication.value)
    /\ EksRowsRetained(publication.value)
    /\ AdverseKeepsEksStandardDatedAndExtendedUndated
    /\ AdverseRejectsUnknownLifecycle
    /\ AdverseReplacesAccepted

NotReachedFailure == ~FailureWitnessReached

EdgeWitnessReached ==
    /\ reverseHealthOrder
    /\ publication # Nothing
    /\ Len(history) >= 1
    /\ publication.value.invocation = 1
    /\ publication.value = ExpectedCompletion(1)
    /\ PublicationIsLatest
    /\ phase = "Ready"
    /\ callIndex = 2
    /\ Len(history) = 1
    /\ EdgeWitness(publication.value)

NotReachedEdge == ~EdgeWitnessReached

RetirementRefusalAfterAtCap ==
    /\ ~reverseHealthOrder
    /\ healthRefusalOrders = BOOLEAN
    /\ RefusedAfterMixedBuild
    /\ budgetRefused = "RetirementBytes"
    /\ MixedPublicationIntact
    /\ publication = Just(ExpectedRetirementCompletion)
    /\ Len(preflightHistory) = Len(history)
    /\ preflightHistory[Len(history)].retirementBytes = RetirementByteCap

BudgetRefusalWitnessReached ==
    /\ RetirementRefusalAfterAtCap
    /\ batchKind = "RetirementPlusOne"
    /\ RetirementBytes(SelectedSignals) = RetirementByteCap + 1

NotReachedBudgetRefusal == ~BudgetRefusalWitnessReached

SimultaneousRefusalWitnessReached ==
    /\ RefusedSimultaneously
    /\ PublishedExactCap(ExpectedRetirementAndRowCompletion, RetirementAndRowAtCapSignals)
    /\ Len(SelectedSignals) = MaxCallSignals
    /\ RetirementBytes(SelectedSignals) > RetirementByteCap

NotReachedSimultaneousRefusal == ~SimultaneousRefusalWitnessReached

RecoveredFromExactCap(prior, priorSignals, recovery, recoverySignals) ==
    /\ phase = "Done"
    /\ publication = Just(recovery)
    /\ PublicationIsLatest
    /\ Len(history) = RepeatLimit + 2
    /\ AcceptedPrefixComplete
    /\ history[RepeatLimit + 1] = prior
    /\ Len(preflightHistory) = Len(history)
    /\ preflightHistory[RepeatLimit + 1] = PreflightPlan(priorSignals)
    /\ preflightHistory[Len(history)] = PreflightPlan(recoverySignals)

RetirementAndRowRecoveryReached ==
    /\ budgetRefused = "RetirementBytes"
    /\ RecoveredFromExactCap(ExpectedRetirementAndRowCompletion, RetirementAndRowAtCapSignals,
                             ExpectedRecoveryCompletion, RecoverySignals)

NotReachedRetirementAndRowRecovery == ~RetirementAndRowRecoveryReached

AggregateRecoveryReached ==
    RecoveredFromExactCap(ExpectedAggregateCompletion, AggregateAtCapSignals,
                          ExpectedAggregateRecovery, AggregateRecoverySignals)

NotReachedSimultaneousRecovery ==
    ~(budgetRefused = "HealthBytes" /\ AggregateRecoveryReached)

SimultaneousRefusalRecovery == RefusedSimultaneously ~> RetirementAndRowRecoveryReached
AggregateRefusalRecovery ==
    /\ (RefusedAggregateBothOver ~> (budgetRefused = "HealthBytes" /\ AggregateRecoveryReached))
    /\ (RefusedUnknownAfterValidPrefix ~> (budgetRefused = "UnknownBytes" /\ AggregateRecoveryReached))

RefusedHealthCall == phase = "Refused" /\ budgetRefused = "HealthBytes"
RecoveredHealthCall == phase = "Done" /\ budgetRefused = "HealthBytes"
HealthBudgetRecovery == RefusedHealthCall ~> RecoveredHealthCall
RefusedAfterPriorBuild ==
    /\ phase = "Refused"
    /\ budgetRefused # "None"
    /\ callIndex = RepeatLimit + 1
    /\ Len(history) = RepeatLimit
    /\ publication = Just(ExpectedCompletion(RepeatLimit))
    /\ Len(preflightHistory) = RepeatLimit

RecoveredAfterPriorBuild ==
    /\ phase = "Done"
    /\ budgetRefused # "None"
    /\ callIndex = RepeatLimit + 2
    /\ MixedPublicationIntact
    /\ Len(preflightHistory) = RepeatLimit + 1

BudgetRefusalRecovery == RefusedAfterPriorBuild ~> RecoveredAfterPriorBuild
Liveness == <> (phase = "Done")

====
