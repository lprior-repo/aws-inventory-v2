---- MODULE AssessmentFactRecovery ----
EXTENDS Integers, FiniteSets, Sequences

PeriodOne == "period-one"
PeriodTwo == "period-two"
ObservationKey(period) == <<"observation", period>>
Primary == ObservationKey(PeriodOne)
Occupied == ObservationKey(PeriodTwo)
Overflow == <<"overflow", "capacity-probe">>
Keys == {Primary, Occupied, Overflow}
RecoveryKeys == {Primary, Occupied}
ValidTimes == 0..4
InvalidTime == 5
ObservedTimes == ValidTimes \cup {InvalidTime}
NoTime == -1
NoWatermark == -2
LogValues == {"empty", "gross", "zero"}
AlternateSource == "alternate-gross"
GrossSource == "gross"
SecondarySource == "secondary-gross"
SourcesByLexOrder == <<AlternateSource, GrossSource, SecondarySource>>
SourceRank(source) == CHOOSE rank \in DOMAIN SourcesByLexOrder : SourcesByLexOrder[rank] = source
ValidEvidence == {SourcesByLexOrder[rank] : rank \in DOMAIN SourcesByLexOrder} \X ValidTimes
GrossEvidence(timestamp) == <<GrossSource, timestamp>>
MalformedAbsence(timestamp) == <<"malformed-absent", timestamp>>
MalformedReplay == MalformedAbsence(InvalidTime)
SecondMalformedReplay == <<"second-malformed-absent", InvalidTime>>
ThirdMalformedReplay == <<"third-malformed-absent", InvalidTime>>
SaturatingMarkers == {MalformedReplay, SecondMalformedReplay}
InvalidClockMarkers == SaturatingMarkers \cup {ThirdMalformedReplay}
NoAttempt == <<"none", NoTime>>
RecoveredStages == {"recovered", "recovery-observed", "invalid-replay-rejected",
                    "blank-source-replay-rejected", "recovery-replayed", "selected-replayed"}
CapacityStages == RecoveredStages \cup {"capacity-rejected", "recovery-exhausted"}
SameKeyReplayStages == {"occupied-recovered", "second-marker-revoked", "saturated-recovered",
                        "new-marker-rejected", "recovered-after-marker-capacity", "saturated-marker-replayed"}
GlobalReplayStages == {"neighbor-marker-recorded", "neighbor-recovered", "global-overflow-rejected",
                       "global-overflow-recovered", "global-overflow-replay-revoked",
                       "fail-closed-recovered"}
ReplaySaturationStages == SameKeyReplayStages \cup GlobalReplayStages
Stages == CapacityStages \cup ReplaySaturationStages
          \cup {"initial", "happy-deduplicated", "blank-source-rejected", "revoked", "occupied-rejected", "both-rejected"}
Outcomes == {"initial", "blank-source-rejected", "invalid-time-rejected", "malformed-rejected", "capacity-rejected", "recovered", "stale-rejected", "recovery-exhausted", "malformed-replay-rejected", "deduplicated", "provenance-retained", "reselected", "replay-capacity-rejected"}
LogCapacity == 2
ReplayCapacityPerKey == 2
ReplayCapacityGlobal == 3
RuntimeReplayCapacityPerKey == 8
RuntimeReplayCapacityGlobal == 1024
ReplayCapacityAbstraction ==
    /\ ReplayCapacityPerKey <= RuntimeReplayCapacityPerKey
    /\ ReplayCapacityGlobal <= RuntimeReplayCapacityGlobal
    /\ ReplayCapacityPerKey < ReplayCapacityGlobal
    /\ RuntimeReplayCapacityPerKey < RuntimeReplayCapacityGlobal

MaxTime(left, right) == IF left >= right THEN left ELSE right
MaxTimeIn(times) == CHOOSE timestamp \in times : \A other \in times : other <= timestamp
VARIABLES log, selected, provenance, published, watermark, replay, stage, outcome, step,
          rejectedAt, capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission,
          revocationPriorTimes

StoredKeys == {key \in Keys : log[key] # "empty" \/ watermark[key] # NoWatermark}
StoredCount == Cardinality(StoredKeys)
ReplayEntryCount == Cardinality(UNION {{<<key, pair>> : pair \in replay[key]} : key \in Keys})
NoReplay == [key \in Keys |-> {}]

vars == <<log, selected, provenance, published, watermark, replay, stage, outcome, step,
          rejectedAt, capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission,
          revocationPriorTimes>>
LedgerUnchanged == UNCHANGED <<log, selected, provenance, published, watermark, replay,
                               revocationPriorTimes>>

PreferredRecoveryObservation(candidate, incumbent) ==
    \/ candidate[2] > incumbent[2]
    \/ /\ candidate[2] = incumbent[2]
       /\ SourceRank(candidate[1]) < SourceRank(incumbent[1])

logTime == [key \in Keys |-> selected[key][2]]
EvidenceTimes(pairs) == {pair[2] : pair \in pairs}
provenanceTimes == [key \in Keys |-> EvidenceTimes(provenance[key])]
PriorValidTimes(key) == provenanceTimes[key] \cup
    (IF watermark[key] = NoWatermark THEN {} ELSE {watermark[key]})
RejectionValidTimes(key, pair) == PriorValidTimes(key) \cup
    (IF pair[2] \in ValidTimes THEN {pair[2]} ELSE {})
RejectionWatermark(key, pair) ==
    IF RejectionValidTimes(key, pair) = {} THEN NoWatermark
    ELSE MaxTimeIn(RejectionValidTimes(key, pair))
RetainedWatermark(key) ==
    IF revocationPriorTimes[key] = {} THEN NoWatermark
    ELSE MaxTimeIn(revocationPriorTimes[key])

InitialLog == [key \in Keys |-> IF key = Overflow THEN "empty" ELSE "gross"]
InitialSelected == [key \in Keys |-> IF key = Overflow THEN NoAttempt ELSE GrossEvidence(0)]
InitialProvenance == [key \in Keys |->
    IF key = Primary THEN {GrossEvidence(0), <<SecondarySource, 1>>}
    ELSE IF key = Occupied THEN {GrossEvidence(0)} ELSE {}]
InitialProvenanceTimes == [key \in Keys |-> EvidenceTimes(InitialProvenance[key])]
InitialPublished == [key \in Keys |-> key # Overflow]
InitialWatermark == [key \in Keys |-> NoWatermark]

Init ==
    /\ log = InitialLog
    /\ selected = InitialSelected
    /\ provenance = InitialProvenance
    /\ published = InitialPublished
    /\ watermark = InitialWatermark
    /\ replay = NoReplay
    /\ revocationPriorTimes = [key \in Keys |-> {}]
    /\ stage = "initial"
    /\ outcome = "initial"
    /\ step = 0
    /\ rejectedAt = NoTime
    /\ capacityAt = NoTime
    /\ recoveryAt = NoTime
    /\ attempted = NoAttempt
    /\ replayAt = NoTime
    /\ unrelatedAdmission = "not-attempted"

RejectBlankSourceAbsence ==
    /\ stage = "initial"
    /\ step = 0
    /\ log[Primary] \in {"gross", "zero"}
    /\ published[Primary]
    /\ stage' = "blank-source-rejected"
    /\ outcome' = "blank-source-rejected"
    /\ step' = 1
    /\ LedgerUnchanged
    /\ UNCHANGED <<rejectedAt, capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

MalformedRejectionResult(key, pair) ==
    IF pair[2] \in ValidTimes THEN "malformed-rejected"
    ELSE IF pair \in replay[key] THEN "malformed-replay-rejected"
    ELSE IF Cardinality(replay[key]) >= ReplayCapacityPerKey \/ ReplayEntryCount >= ReplayCapacityGlobal
         THEN "replay-capacity-rejected"
    ELSE "invalid-time-rejected"

RevokeFinding(key, pair) ==
    /\ published[key]
    /\ log' = [log EXCEPT ![key] = "empty"]
    /\ selected' = [selected EXCEPT ![key] = NoAttempt]
    /\ provenance' = [provenance EXCEPT ![key] = {}]
    /\ published' = [published EXCEPT ![key] = FALSE]
    /\ watermark' = [watermark EXCEPT ![key] = RejectionWatermark(key, pair)]
    /\ revocationPriorTimes' =
        [revocationPriorTimes EXCEPT ![key] = RejectionValidTimes(key, pair)]

RejectMalformedObservation(key, pair, result) ==
    IF result = "malformed-replay-rejected" THEN LedgerUnchanged
    ELSE /\ RevokeFinding(key, pair)
         /\ replay' = IF result = "invalid-time-rejected"
                      THEN [replay EXCEPT ![key] = @ \cup {pair}] ELSE replay

RejectMalformedAbsence(timestamp) ==
    LET pair == MalformedAbsence(timestamp)
        result == MalformedRejectionResult(Primary, pair)
    IN
    /\ stage = "initial"
    /\ RejectMalformedObservation(Primary, pair, result)
    /\ stage' = "revoked"
    /\ outcome' = result
    /\ step' = 1
    /\ rejectedAt' = timestamp
    /\ UNCHANGED <<capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

RejectOccupiedAtInvalidTime ==
    LET result == MalformedRejectionResult(Occupied, MalformedReplay) IN
    /\ stage = "initial"
    /\ RejectMalformedObservation(Occupied, MalformedReplay, result)
    /\ stage' = "occupied-rejected"
    /\ outcome' = result
    /\ step' = 1
    /\ rejectedAt' = InvalidTime
    /\ UNCHANGED <<capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

RejectPrimaryAfterOccupiedAtInvalidTime ==
    LET result == MalformedRejectionResult(Primary, MalformedReplay) IN
    /\ stage = "occupied-rejected"
    /\ MalformedReplay \in replay[Occupied]
    /\ RejectMalformedObservation(Primary, MalformedReplay, result)
    /\ stage' = "both-rejected"
    /\ outcome' = result
    /\ step' = 2
    /\ UNCHANGED <<rejectedAt, capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

AdmissionResult(key, pair) ==
    IF watermark[key] # NoWatermark /\ pair[2] <= watermark[key] THEN "stale-rejected"
    ELSE IF pair \in provenance[key] THEN "deduplicated"
    ELSE IF log[key] # "empty"
         THEN IF PreferredRecoveryObservation(pair, selected[key]) THEN "reselected" ELSE "provenance-retained"
    ELSE IF key \notin StoredKeys /\ StoredCount >= LogCapacity THEN "capacity-rejected"
    ELSE "added"

RecordEvidence(key, pair, result) ==
    /\ IF result = "added"
       THEN /\ log' = [log EXCEPT ![key] = "gross"]
            /\ published' = [published EXCEPT ![key] = TRUE]
       ELSE UNCHANGED <<log, published>>
    /\ selected' = IF result \in {"added", "reselected"}
                   THEN [selected EXCEPT ![key] = pair]
                   ELSE selected
    /\ provenance' = IF result \in {"added", "provenance-retained", "reselected"}
                     THEN [provenance EXCEPT ![key] = @ \cup {pair}]
                     ELSE provenance
    /\ UNCHANGED <<watermark, replay, revocationPriorTimes>>

DeduplicateExistingEvidence ==
    LET pair == GrossEvidence(0)
        primaryResult == AdmissionResult(Primary, pair)
        occupiedResult == AdmissionResult(Occupied, pair)
    IN
    /\ stage = "initial"
    /\ primaryResult = "deduplicated"
    /\ occupiedResult = "deduplicated"
    /\ RecordEvidence(Primary, pair, primaryResult)
    /\ RecordEvidence(Occupied, pair, occupiedResult)
    /\ stage' = "happy-deduplicated"
    /\ outcome' = primaryResult
    /\ step' = 1
    /\ UNCHANGED <<rejectedAt, capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

RecoverOccupiedFinding(from, to) ==
    /\ stage = from
    /\ LET pair == GrossEvidence(watermark[Occupied] + 1)
           result == AdmissionResult(Occupied, pair)
       IN /\ pair \in ValidEvidence
          /\ result = "added"
          /\ RecordEvidence(Occupied, pair, result)
    /\ stage' = to
    /\ outcome' = "recovered"
    /\ step' = step + 1
    /\ UNCHANGED <<rejectedAt, capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

RejectMarker(key, from, pair, to) ==
    /\ stage = from
    /\ LET result == MalformedRejectionResult(key, pair) IN
        /\ RejectMalformedObservation(key, pair, result)
        /\ outcome' = result
    /\ stage' = to
    /\ attempted' = pair
    /\ step' = step + 1
    /\ UNCHANGED <<rejectedAt, capacityAt, recoveryAt, replayAt, unrelatedAdmission>>

RecoverPrimaryAfterReplayCapacity(from, to) ==
    /\ stage = from
    /\ LET pair == GrossEvidence(watermark[Primary] + 1)
           result == AdmissionResult(Primary, pair)
       IN /\ pair \in ValidEvidence
          /\ result = "added"
          /\ RecordEvidence(Primary, pair, result)
    /\ stage' = to
    /\ outcome' = "recovered"
    /\ step' = step + 1
    /\ UNCHANGED <<rejectedAt, capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

RejectNewFindingAtCapacity(timestamp) ==
    LET pair == GrossEvidence(timestamp)
        result == AdmissionResult(Overflow, pair)
    IN
    /\ stage = "revoked"
    /\ result = "capacity-rejected"
    /\ RecordEvidence(Overflow, pair, result)
    /\ stage' = "capacity-rejected"
    /\ outcome' = "capacity-rejected"
    /\ step' = 2
    /\ capacityAt' = timestamp
    /\ UNCHANGED <<rejectedAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

RecoverRevokedFinding(timestamp) ==
    LET pair == GrossEvidence(timestamp)
        result == AdmissionResult(Primary, pair)
    IN
    /\ stage = "capacity-rejected"
    /\ log[Primary] = "empty"
    /\ result = "added"
    /\ RecordEvidence(Primary, pair, result)
    /\ stage' = "recovered"
    /\ outcome' = "recovered"
    /\ step' = 3
    /\ recoveryAt' = timestamp
    /\ UNCHANGED <<rejectedAt, capacityAt, attempted, replayAt, unrelatedAdmission>>

AdmitUnrelatedDuplicate ==
    LET pair == GrossEvidence(0)
        result == AdmissionResult(Occupied, pair)
    IN
    /\ stage = "capacity-rejected"
    /\ unrelatedAdmission = "not-attempted"
    /\ unrelatedAdmission' = result
    /\ RecordEvidence(Occupied, pair, result)
    /\ UNCHANGED <<stage, outcome, step, rejectedAt, capacityAt, recoveryAt, attempted, replayAt>>

ObserveAfterRecovery(pair) ==
    /\ stage \in {"recovered", "invalid-replay-rejected", "recovery-replayed"}
    /\ IF pair = MalformedReplay
       THEN LET result == MalformedRejectionResult(Primary, pair) IN
            /\ stage = "recovered"
            /\ result = "malformed-replay-rejected"
            /\ outcome' = result
            /\ stage' = "invalid-replay-rejected"
            /\ replayAt' = pair[2]
            /\ RejectMalformedObservation(Primary, pair, result)
            /\ UNCHANGED attempted
       ELSE LET result == AdmissionResult(Primary, pair) IN
            /\ outcome' = result
            /\ RecordEvidence(Primary, pair, result)
            /\ stage' = IF stage = "invalid-replay-rejected" /\ pair = GrossEvidence(recoveryAt)
                        THEN "recovery-replayed" ELSE "recovery-observed"
            /\ attempted' = pair
            /\ UNCHANGED replayAt
    /\ step' = step + 1
    /\ UNCHANGED <<rejectedAt, capacityAt, recoveryAt, unrelatedAdmission>>

ReplaySelectedObservation ==
    /\ stage = "recovery-observed"
    /\ outcome = "reselected"
    /\ LET result == AdmissionResult(Primary, attempted) IN
        /\ outcome' = result
        /\ RecordEvidence(Primary, attempted, result)
    /\ stage' = "selected-replayed"
    /\ step' = step + 1
    /\ UNCHANGED <<rejectedAt, capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

RejectBlankSourceReplayAfterRecovery ==
    /\ stage = "recovered"
    /\ rejectedAt = InvalidTime
    /\ MalformedReplay \in replay[Primary]
    /\ log[Primary] = "gross"
    /\ logTime[Primary] = recoveryAt
    /\ published[Primary]
    /\ stage' = "blank-source-replay-rejected"
    /\ outcome' = "blank-source-rejected"
    /\ step' = 4
    /\ LedgerUnchanged
    /\ UNCHANGED <<rejectedAt, capacityAt, recoveryAt, attempted, replayAt, unrelatedAdmission>>

ExhaustRecoveryTimeDomain ==
    /\ stage = "capacity-rejected"
    /\ rejectedAt = MaxTimeIn(ValidTimes)
    /\ watermark[Primary] = MaxTimeIn(ValidTimes)
    /\ log[Primary] = "empty"
    /\ ~published[Primary]
    /\ LedgerUnchanged
    /\ UNCHANGED <<unrelatedAdmission, rejectedAt, capacityAt, recoveryAt, attempted, replayAt>>
    /\ stage' = "recovery-exhausted"
    /\ step' = 3
    /\ outcome' = "recovery-exhausted"

Next ==
    \/ DeduplicateExistingEvidence
    \/ RejectBlankSourceAbsence
    \/ (\E timestamp \in ObservedTimes : RejectMalformedAbsence(timestamp))
    \/ RejectOccupiedAtInvalidTime
    \/ RejectPrimaryAfterOccupiedAtInvalidTime
    \/ RecoverOccupiedFinding("occupied-rejected", "occupied-recovered")
    \/ RejectMarker(Occupied, "occupied-recovered", SecondMalformedReplay, "second-marker-revoked")
    \/ RecoverOccupiedFinding("second-marker-revoked", "saturated-recovered")
    \/ RejectMarker(Occupied, "saturated-recovered", ThirdMalformedReplay, "new-marker-rejected")
    \/ RejectMarker(Primary, "saturated-recovered", MalformedReplay, "neighbor-marker-recorded")
    \/ RecoverOccupiedFinding("new-marker-rejected", "recovered-after-marker-capacity")
    \/ (\E pair \in SaturatingMarkers :
        RejectMarker(Occupied, "recovered-after-marker-capacity", pair, "saturated-marker-replayed"))
    \/ RecoverPrimaryAfterReplayCapacity("neighbor-marker-recorded", "neighbor-recovered")
    \/ RejectMarker(Primary, "neighbor-recovered", ThirdMalformedReplay, "global-overflow-rejected")
    \/ RecoverPrimaryAfterReplayCapacity("global-overflow-rejected", "global-overflow-recovered")
    \/ RejectMarker(Primary, "global-overflow-recovered", ThirdMalformedReplay,
                    "global-overflow-replay-revoked")
    \/ RecoverPrimaryAfterReplayCapacity("global-overflow-replay-revoked", "fail-closed-recovered")
    \/ (\E timestamp \in ValidTimes : RejectNewFindingAtCapacity(timestamp))
    \/ (\E timestamp \in ValidTimes : RecoverRevokedFinding(timestamp))
    \/ AdmitUnrelatedDuplicate
    \/ (\E pair \in ValidEvidence \cup {MalformedReplay} : ObserveAfterRecovery(pair))
    \/ ReplaySelectedObservation
    \/ RejectBlankSourceReplayAfterRecovery
    \/ ExhaustRecoveryTimeDomain
    \/ (stage \in {"happy-deduplicated", "blank-source-rejected", "recovery-observed",
                  "selected-replayed", "blank-source-replay-rejected", "occupied-rejected", "both-rejected",
                  "recovery-exhausted", "neighbor-marker-recorded", "saturated-marker-replayed",
                  "fail-closed-recovered"}
        /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ log \in [Keys -> LogValues]
    /\ selected \in [Keys -> ValidEvidence \cup {NoAttempt}]
    /\ provenance \in [Keys -> SUBSET ValidEvidence]
    /\ \A key \in Keys : Cardinality(provenance[key]) <= 2
    /\ published \in [Keys -> BOOLEAN]
    /\ watermark \in [Keys -> ValidTimes \cup {NoWatermark}]
    /\ revocationPriorTimes \in [Keys -> SUBSET ValidTimes]
    /\ replay \in [Keys -> SUBSET InvalidClockMarkers]
    /\ stage \in Stages
    /\ outcome \in Outcomes
    /\ step \in 0..10
    /\ rejectedAt \in ObservedTimes \cup {NoTime}
    /\ capacityAt \in ValidTimes \cup {NoTime}
    /\ recoveryAt \in ValidTimes \cup {NoTime}
    /\ attempted \in ValidEvidence \cup InvalidClockMarkers \cup {NoAttempt}
    /\ replayAt \in {NoTime, InvalidTime}
    /\ unrelatedAdmission \in {"not-attempted", "deduplicated"}

LogTimeMatchesEntry ==
    \A key \in Keys :
        IF log[key] = "empty" THEN selected[key] = NoAttempt
        ELSE /\ selected[key] \in provenance[key]
             /\ \A pair \in provenance[key] :
                 /\ IF watermark[key] = NoWatermark
                    THEN logTime[key] <= pair[2]
                    ELSE logTime[key] >= pair[2]
                 /\ logTime[key] = pair[2] => SourceRank(selected[key][1]) <= SourceRank(pair[1])

ProvenanceTimesMatchEntry ==
    \A key \in Keys :
        /\ (log[key] = "empty") <=> (provenanceTimes[key] = {})
        /\ watermark[key] # NoWatermark =>
            \A timestamp \in provenanceTimes[key] : timestamp > watermark[key]

PublicationMatchesEntry ==
    \A key \in Keys : published[key] <=> log[key] \in {"gross", "zero"}

AbsenceRejectionRevokesPublication ==
    stage \in {"revoked", "capacity-rejected", "recovery-exhausted"} =>
        /\ log[Primary] = "empty"
        /\ selected[Primary] = NoAttempt
        /\ provenance[Primary] = {}
        /\ ~published[Primary]

CapacityBounded == StoredCount <= LogCapacity

InvalidTimeUsesOnlyPriorValidTime ==
    /\ \A key \in Keys : watermark[key] = RetainedWatermark(key)
    /\ (MalformedReplay \in replay[Primary] =>
        watermark[Primary] = RetainedWatermark(Primary))

OccupiedInvalidTimeUsesOnlyPriorValidTime ==
    MalformedReplay \in replay[Occupied] =>
        watermark[Occupied] = RetainedWatermark(Occupied)

RevocationUsesMaximumActualValidTime ==
    stage \in {"revoked", "capacity-rejected"} =>
        watermark[Primary] = RetainedWatermark(Primary)

WatermarkRetainedAfterRecovery ==
    stage \in RecoveredStages =>
        /\ watermark[Primary] # NoWatermark
        /\ watermark[Primary] = RetainedWatermark(Primary)

RecoveryIsStrictlyNewer ==
    stage \in RecoveredStages =>
        /\ recoveryAt \in ValidTimes
        /\ recoveryAt > watermark[Primary]
        /\ GrossEvidence(recoveryAt) \in provenance[Primary]
        /\ logTime[Primary] > watermark[Primary]
        /\ published[Primary]
        /\ stage = "recovered" =>
            /\ logTime[Primary] = recoveryAt
            /\ provenance[Primary] = {GrossEvidence(recoveryAt)}

CapacityRejectionPreservesState ==
    stage \in CapacityStages =>
        /\ StoredCount = LogCapacity
        /\ \A key \in Keys \ {Primary} :
            /\ log[key] = InitialLog[key]
            /\ selected[key] = InitialSelected[key]
            /\ provenance[key] = InitialProvenance[key]
            /\ watermark[key] = InitialWatermark[key]
            /\ replay[key] = NoReplay[key]
            /\ published[key] = InitialPublished[key]
            /\ revocationPriorTimes[key] = {}

RecoveryAdmissionMatchesInput ==
    LET recovered == GrossEvidence(recoveryAt)
        stale == attempted[2] <= watermark[Primary]
        preferred == ~stale /\ PreferredRecoveryObservation(attempted, recovered)
    IN
    /\ stage \in {"recovery-observed", "recovery-replayed"} =>
        /\ attempted \in ValidEvidence
        /\ outcome = IF stale THEN "stale-rejected"
                     ELSE IF attempted = recovered THEN "deduplicated"
                     ELSE IF preferred THEN "reselected" ELSE "provenance-retained"
        /\ provenance[Primary] = IF stale THEN {recovered} ELSE {recovered, attempted}
        /\ log[Primary] = "gross"
        /\ selected[Primary] = IF preferred THEN attempted ELSE recovered
        /\ published[Primary]
    /\ stage = "recovery-replayed" =>
        /\ replayAt = InvalidTime
        /\ rejectedAt = InvalidTime
        /\ step = 5
        /\ attempted = recovered
    /\ stage = "selected-replayed" =>
        /\ attempted \in ValidEvidence
        /\ preferred
        /\ outcome = "deduplicated"
        /\ provenance[Primary] = {recovered, attempted}
        /\ log[Primary] = "gross"
        /\ selected[Primary] = attempted
        /\ published[Primary]

MalformedReplayAfterRecoveryPreservesFinding ==
    stage = "invalid-replay-rejected" =>
        /\ outcome = "malformed-replay-rejected"
        /\ rejectedAt = InvalidTime
        /\ replayAt = InvalidTime
        /\ recoveryAt \in ValidTimes
        /\ recoveryAt > watermark[Primary]
        /\ log[Primary] = "gross"
        /\ logTime[Primary] = recoveryAt
        /\ provenance[Primary] = {GrossEvidence(recoveryAt)}
        /\ published[Primary]

RecoveryTimeDomainExhaustionIsExplicit ==
    stage = "recovery-exhausted" =>
        /\ outcome = "recovery-exhausted"
        /\ rejectedAt = MaxTimeIn(ValidTimes)
        /\ watermark[Primary] = MaxTimeIn(ValidTimes)
        /\ ~\E timestamp \in ValidTimes : timestamp > watermark[Primary]
        /\ log[Primary] = "empty"
        /\ ~published[Primary]

ReplayStorageBounded ==
    /\ \A key \in Keys \ RecoveryKeys : replay[key] = {}
    /\ \A key \in RecoveryKeys : Cardinality(replay[key]) <= ReplayCapacityPerKey
    /\ ReplayEntryCount <= ReplayCapacityGlobal
    /\ ReplayCapacityAbstraction

ReplayMarkerRetainedAfterRecovery ==
    stage \in CapacityStages \cup {"revoked"} =>
        replay[Primary] = (IF rejectedAt = InvalidTime THEN {MalformedReplay} ELSE {})

RevokedAt(key, timestamp) ==
    /\ log[key] = "empty"
    /\ selected[key] = NoAttempt
    /\ provenance[key] = {}
    /\ ~published[key]
    /\ watermark[key] = timestamp

OccupiedRecoveredAt(timestamp) ==
    /\ log[Occupied] = "gross"
    /\ selected[Occupied] = GrossEvidence(timestamp)
    /\ provenance[Occupied] = {GrossEvidence(timestamp)}
    /\ published[Occupied]
    /\ watermark[Occupied] = timestamp - 1

SameKeyReplaySaturation ==
    stage \in SameKeyReplayStages =>
        /\ \A key \in Keys \ {Occupied} :
            /\ log[key] = InitialLog[key]
            /\ selected[key] = InitialSelected[key]
            /\ provenance[key] = InitialProvenance[key]
            /\ published[key] = InitialPublished[key]
            /\ watermark[key] = InitialWatermark[key]
            /\ replay[key] = NoReplay[key]
        /\ replay[Occupied] = (IF stage = "occupied-recovered" THEN {MalformedReplay} ELSE SaturatingMarkers)
        /\ CASE stage = "occupied-recovered" -> outcome = "recovered" /\ OccupiedRecoveredAt(1)
             [] stage = "second-marker-revoked" ->
                    /\ attempted = SecondMalformedReplay
                    /\ outcome = "invalid-time-rejected"
                    /\ RevokedAt(Occupied, 1)
             [] stage = "saturated-recovered" -> outcome = "recovered" /\ OccupiedRecoveredAt(2)
             [] stage = "new-marker-rejected" ->
                    /\ attempted = ThirdMalformedReplay
                    /\ outcome = "replay-capacity-rejected"
                    /\ RevokedAt(Occupied, 2)
             [] stage = "recovered-after-marker-capacity" -> outcome = "recovered" /\ OccupiedRecoveredAt(3)
             [] stage = "saturated-marker-replayed" ->
                    /\ attempted \in SaturatingMarkers
                    /\ outcome = "malformed-replay-rejected"
                    /\ OccupiedRecoveredAt(3)

GlobalReplayMarkers ==
    /\ replay[Primary] = {MalformedReplay}
    /\ replay[Occupied] = SaturatingMarkers
    /\ replay[Overflow] = {}

RecoveredPrimaryAt(timestamp, watermarkTime) ==
    /\ log[Primary] = "gross"
    /\ selected[Primary] = GrossEvidence(timestamp)
    /\ provenance[Primary] = {GrossEvidence(timestamp)}
    /\ published[Primary]
    /\ watermark[Primary] = watermarkTime

GlobalReplayCapacityPath ==
    stage \in GlobalReplayStages =>
        /\ GlobalReplayMarkers
        /\ ReplayEntryCount = ReplayCapacityGlobal
        /\ CASE stage = "neighbor-marker-recorded" ->
                /\ attempted = MalformedReplay
                /\ outcome = "invalid-time-rejected"
                /\ RevokedAt(Primary, 1)
                /\ OccupiedRecoveredAt(2)
             [] stage = "neighbor-recovered" ->
                /\ attempted = MalformedReplay
                /\ outcome = "recovered"
                /\ RecoveredPrimaryAt(2, 1)
                /\ OccupiedRecoveredAt(2)
             [] stage = "global-overflow-rejected" ->
                /\ attempted = ThirdMalformedReplay
                /\ outcome = "replay-capacity-rejected"
                /\ RevokedAt(Primary, 2)
                /\ OccupiedRecoveredAt(2)
             [] stage = "global-overflow-recovered" ->
                /\ attempted = ThirdMalformedReplay
                /\ outcome = "recovered"
                /\ RecoveredPrimaryAt(3, 2)
                /\ OccupiedRecoveredAt(2)
             [] stage = "global-overflow-replay-revoked" ->
                /\ attempted = ThirdMalformedReplay
                /\ outcome = "replay-capacity-rejected"
                /\ RevokedAt(Primary, 3)
                /\ OccupiedRecoveredAt(2)
             [] stage = "fail-closed-recovered" ->
                /\ attempted = ThirdMalformedReplay
                /\ outcome = "recovered"
                /\ RecoveredPrimaryAt(4, 3)
                /\ OccupiedRecoveredAt(2)

NeighborRetainsMarkerRoom ==
    stage = "saturated-recovered" =>
        /\ replay[Occupied] = SaturatingMarkers
        /\ replay[Primary] = {}
        /\ ReplayEntryCount = ReplayCapacityPerKey
        /\ ReplayEntryCount < ReplayCapacityGlobal

FailClosedRecoveryPreservesMarkers ==
    stage = "fail-closed-recovered" =>
        /\ GlobalReplayMarkers
        /\ ReplayEntryCount = ReplayCapacityGlobal
        /\ ThirdMalformedReplay \notin replay[Primary]
        /\ RecoveredPrimaryAt(4, 3)

ReplayCapacityRejectionDoesNotRecordMarker ==
    /\ stage = "new-marker-rejected" =>
        /\ outcome = "replay-capacity-rejected"
        /\ ThirdMalformedReplay \notin replay[Occupied]
        /\ Cardinality(replay[Occupied]) = ReplayCapacityPerKey
    /\ stage = "global-overflow-rejected" =>
        /\ outcome = "replay-capacity-rejected"
        /\ ThirdMalformedReplay \notin replay[Primary]
        /\ Cardinality(replay[Primary]) < ReplayCapacityPerKey
        /\ ReplayEntryCount = ReplayCapacityGlobal

GlobalReplayBoundWitness ==
    /\ stage = "neighbor-marker-recorded"
    /\ GlobalReplayCapacityPath
    /\ GlobalReplayMarkers
    /\ ReplayEntryCount = ReplayCapacityGlobal

GlobalReplayBoundPlusOneWitness ==
    /\ GlobalReplayCapacityPath
    /\ stage = "global-overflow-rejected"
    /\ attempted = ThirdMalformedReplay
    /\ outcome = "replay-capacity-rejected"
    /\ ReplayEntryCount = ReplayCapacityGlobal
    /\ ThirdMalformedReplay \notin replay[Primary]
    /\ Cardinality(replay[Primary]) < ReplayCapacityPerKey

ExactPerKeyReplayBoundWitness ==
    /\ stage = "saturated-recovered"
    /\ outcome = "recovered"
    /\ Cardinality(replay[Occupied]) = ReplayCapacityPerKey
    /\ replay[Occupied] = SaturatingMarkers
    /\ log[Occupied] = "gross"
    /\ published[Occupied]
    /\ provenance[Occupied] = {GrossEvidence(2)}

PerKeyReplayBoundPlusOneWitness ==
    /\ stage = "new-marker-rejected"
    /\ attempted = ThirdMalformedReplay
    /\ outcome = "replay-capacity-rejected"
    /\ Cardinality(replay[Occupied]) = ReplayCapacityPerKey
    /\ replay[Occupied] = SaturatingMarkers
    /\ ReplayEntryCount < ReplayCapacityGlobal
    /\ ThirdMalformedReplay \notin replay[Occupied]

MarkerCapacityRecoveryWitness ==
    /\ stage = "recovered-after-marker-capacity"
    /\ attempted = ThirdMalformedReplay
    /\ outcome = "recovered"
    /\ replay[Occupied] = SaturatingMarkers
    /\ Cardinality(replay[Occupied]) = ReplayCapacityPerKey
    /\ log[Occupied] = "gross"
    /\ published[Occupied]
    /\ provenance[Occupied] = {GrossEvidence(3)}

FailClosedRecoverabilityWitness ==
    /\ stage = "fail-closed-recovered"
    /\ FailClosedRecoveryPreservesMarkers
    /\ attempted = ThirdMalformedReplay
    /\ ThirdMalformedReplay \notin replay[Primary]

MarkerSaturationPath ==
    <<"initial", "occupied-rejected", "occupied-recovered", "second-marker-revoked",
      "saturated-recovered", "new-marker-rejected", "recovered-after-marker-capacity">>

SameKeyReplaySaturationIsEnabled ==
    /\ \A i \in 1..(Cardinality(DOMAIN MarkerSaturationPath) - 1) :
        stage = MarkerSaturationPath[i] => ENABLED (Next /\ stage' = MarkerSaturationPath[i + 1])
    /\ stage = "saturated-recovered" => ENABLED (Next /\ stage' = "neighbor-marker-recorded")
    /\ stage = "recovered-after-marker-capacity" =>
        \A pair \in SaturatingMarkers :
            ENABLED (Next /\ stage' = "saturated-marker-replayed" /\ attempted' = pair)
    /\ stage = "neighbor-marker-recorded" =>
        ENABLED (Next /\ stage' = "neighbor-recovered")
    /\ stage = "global-overflow-rejected" =>
        ENABLED (Next /\ stage' = "global-overflow-recovered")
    /\ stage = "global-overflow-replay-revoked" =>
        ENABLED (Next /\ stage' = "fail-closed-recovered")

GlobalReplayCapacityPathIsEnabled ==
    LET path == <<"initial", "occupied-rejected", "occupied-recovered",
                 "second-marker-revoked", "saturated-recovered", "neighbor-marker-recorded",
                 "neighbor-recovered", "global-overflow-rejected", "global-overflow-recovered",
                 "global-overflow-replay-revoked", "fail-closed-recovered">>
    IN /\ \A i \in 1..(Len(path) - 1) :
            stage = path[i] => ENABLED (Next /\ stage' = path[i + 1])
       /\ stage = "saturated-recovered" =>
            ENABLED (Next /\ stage' = "neighbor-marker-recorded")

BlankSourceDoesNotMutateLedger ==
    stage = "blank-source-rejected" =>
        /\ log = InitialLog
        /\ selected = InitialSelected
        /\ provenance = InitialProvenance
        /\ published = InitialPublished
        /\ watermark = InitialWatermark
        /\ replay = NoReplay
        /\ revocationPriorTimes = [key \in Keys |-> {}]

BlankSourceReplayDoesNotRevokeRecovery ==
    stage = "blank-source-replay-rejected" =>
        /\ MalformedReplay \in replay[Primary]
        /\ log[Primary] = "gross"
        /\ logTime[Primary] = recoveryAt
        /\ provenance[Primary] = {GrossEvidence(recoveryAt)}
        /\ published[Primary]
        /\ watermark[Primary] = MaxTimeIn(InitialProvenanceTimes[Primary])

UnrelatedAdmissionPreservesFullLog ==
    unrelatedAdmission = "deduplicated" =>
        /\ stage \in CapacityStages
        /\ StoredCount = LogCapacity
        /\ log[Occupied] = "gross"
        /\ provenance[Occupied] = InitialProvenance[Occupied]
        /\ published[Occupied]
        /\ log[Overflow] = "empty"

MultipleKeyReplayMarkersAreIndependent ==
    stage = "both-rejected" =>
        /\ replay[Primary] = {MalformedReplay}
        /\ replay[Occupied] = {MalformedReplay}
        /\ StoredCount = LogCapacity
        /\ log[Primary] = "empty"
        /\ log[Occupied] = "empty"
        /\ ~published[Primary]
        /\ ~published[Occupied]

FullLogUnrelatedAdmissionWitness ==
    /\ unrelatedAdmission = "deduplicated"
    /\ outcome = "capacity-rejected"
    /\ stage = "capacity-rejected"
    /\ StoredCount = LogCapacity
    /\ log[Primary] = "empty"
    /\ log[Occupied] = "gross"
    /\ log[Overflow] = "empty"
    /\ MalformedReplay \in replay[Primary]

RecoveryAfterUnrelatedAdmission ==
    /\ stage = "invalid-replay-rejected"
    /\ outcome = "malformed-replay-rejected"
    /\ unrelatedAdmission = "deduplicated"
    /\ rejectedAt = InvalidTime
    /\ recoveryAt = 2
    /\ MalformedReplay \in replay[Primary]
    /\ StoredCount = LogCapacity
    /\ logTime[Primary] = 2
    /\ published[Primary]
    /\ log[Primary] = "gross"
    /\ log[Occupied] = "gross"

RecoveryAfterBlankSourceReplay ==
    /\ stage = "blank-source-replay-rejected"
    /\ outcome = "blank-source-rejected"
    /\ rejectedAt = InvalidTime
    /\ recoveryAt = 2
    /\ MalformedReplay \in replay[Primary]
    /\ watermark[Primary] = 1
    /\ logTime[Primary] = 2
    /\ provenanceTimes[Primary] = {2}
    /\ published[Primary]

InvalidClockRecoveryWitnessState(timestamp) ==
    /\ rejectedAt = InvalidTime
    /\ capacityAt \in ValidTimes
    /\ recoveryAt = timestamp
    /\ MalformedReplay \in replay[Primary]
    /\ watermark[Primary] = 1
    /\ log[Primary] = "gross"
    /\ published[Primary]
    /\ log[Overflow] = "empty"
    /\ watermark[Overflow] = NoWatermark

RecoveredAtTwoWitnessState ==
    /\ InvalidClockRecoveryWitnessState(2)
    /\ logTime[Primary] = 2
    /\ provenance[Primary] = {GrossEvidence(2)}

RecoveryAfterMalformedReplay ==
    /\ stage = "invalid-replay-rejected"
    /\ outcome = "malformed-replay-rejected"
    /\ replayAt = InvalidTime
    /\ RecoveredAtTwoWitnessState

StaleReplayWitnessState ==
    /\ stage = "recovery-observed"
    /\ outcome = "stale-rejected"
    /\ attempted = <<SecondarySource, 1>>
    /\ attempted \in InitialProvenance[Primary]
    /\ RecoveredAtTwoWitnessState

RecoveryAfterCapacityAndStaleRejection ==
    /\ StaleReplayWitnessState
    /\ step = 4
    /\ replayAt = NoTime

StaleReplayAfterMalformedReplay ==
    /\ StaleReplayWitnessState
    /\ step = 5
    /\ replayAt = InvalidTime

ExactReplayAfterMalformedReplay ==
    /\ stage = "selected-replayed"
    /\ outcome = "deduplicated"
    /\ step = 6
    /\ attempted = GrossEvidence(3)
    /\ replayAt = InvalidTime
    /\ InvalidClockRecoveryWitnessState(2)
    /\ logTime[Primary] = 3
    /\ provenance[Primary] = {GrossEvidence(3), GrossEvidence(2)}

EqualTimeReselectionAfterMalformedReplay ==
    LET winner == <<AlternateSource, 2>> IN
    /\ stage = "selected-replayed"
    /\ outcome = "deduplicated"
    /\ step = 6
    /\ attempted = winner
    /\ replayAt = InvalidTime
    /\ InvalidClockRecoveryWitnessState(2)
    /\ selected[Primary] = winner
    /\ provenance[Primary] = {GrossEvidence(2), winner}

RecoveryExhaustionWitness ==
    /\ stage = "recovery-exhausted"
    /\ rejectedAt = MaxTimeIn(ValidTimes)
    /\ capacityAt \in ValidTimes
    /\ watermark[Primary] = MaxTimeIn(ValidTimes)
    /\ log[Primary] = "empty"
    /\ ~published[Primary]
    /\ outcome = "recovery-exhausted"

HappyDeduplicationWitness ==
    /\ stage = "happy-deduplicated"
    /\ outcome = "deduplicated"
    /\ log[Primary] = InitialLog[Primary]
    /\ selected[Primary] = InitialSelected[Primary]
    /\ provenance[Primary] = InitialProvenance[Primary]
    /\ published[Primary] = InitialPublished[Primary]

DistinctPeriodsRemainSeparateWitness ==
    /\ HappyDeduplicationWitness
    /\ PeriodOne # PeriodTwo
    /\ Primary = ObservationKey(PeriodOne)
    /\ Occupied = ObservationKey(PeriodTwo)
    /\ Primary # Occupied
    /\ StoredKeys = {Primary, Occupied}
    /\ AdmissionResult(Primary, GrossEvidence(0)) = "deduplicated"
    /\ AdmissionResult(Occupied, GrossEvidence(0)) = "deduplicated"
    /\ log[Primary] = "gross"
    /\ selected[Primary] = GrossEvidence(0)
    /\ provenance[Primary] = InitialProvenance[Primary]
    /\ GrossEvidence(0) \in provenance[Primary]
    /\ published[Primary]
    /\ log[Occupied] = "gross"
    /\ selected[Occupied] = GrossEvidence(0)
    /\ provenance[Occupied] = InitialProvenance[Occupied]
    /\ GrossEvidence(0) \in provenance[Occupied]
    /\ published[Occupied]

AdverseThenRecoveryWitness ==
    /\ stage = "recovered"
    /\ outcome = "recovered"
    /\ step = 3
    /\ rejectedAt = InvalidTime
    /\ MalformedReplay \in replay[Primary]
    /\ recoveryAt \in ValidTimes
    /\ recoveryAt > watermark[Primary]
    /\ published[Primary]
    /\ log[Primary] = "gross"
    /\ logTime[Primary] = recoveryAt
    /\ provenance[Primary] = {GrossEvidence(recoveryAt)}

NotReachedHappyDeduplicationWitness ==
    ~HappyDeduplicationWitness

NotReachedAdverseThenRecoveryWitness ==
    ~AdverseThenRecoveryWitness

NotReachedDistinctPeriodsRemainSeparateWitness ==
    ~DistinctPeriodsRemainSeparateWitness

NotReachedRecoveryAfterCapacityAndStaleRejection ==
    ~RecoveryAfterCapacityAndStaleRejection

NotReachedStaleReplayAfterMalformedReplay ==
    ~StaleReplayAfterMalformedReplay

NotReachedExactReplayAfterMalformedReplay ==
    ~ExactReplayAfterMalformedReplay

NotReachedEqualTimeReselectionAfterMalformedReplay ==
    ~EqualTimeReselectionAfterMalformedReplay

NotReachedRecoveryAfterUnrelatedAdmission ==
    ~RecoveryAfterUnrelatedAdmission

NotReachedRecoveryAfterBlankSourceReplay ==
    ~RecoveryAfterBlankSourceReplay

NotReachedRecoveryAfterMalformedReplay ==
    ~RecoveryAfterMalformedReplay

NotReachedRecoveryExhaustionWitness ==
    ~RecoveryExhaustionWitness

NotReachedFullLogUnrelatedAdmissionWitness ==
    ~FullLogUnrelatedAdmissionWitness

NotReachedGlobalReplayBoundWitness ==
    ~GlobalReplayBoundWitness

NotReachedGlobalReplayBoundPlusOneWitness ==
    ~GlobalReplayBoundPlusOneWitness

NotReachedExactPerKeyReplayBoundWitness ==
    ~ExactPerKeyReplayBoundWitness

NotReachedPerKeyReplayBoundPlusOneWitness ==
    ~PerKeyReplayBoundPlusOneWitness

NotReachedMarkerCapacityRecoveryWitness ==
    ~MarkerCapacityRecoveryWitness

NotReachedFailClosedRecoverabilityWitness ==
    ~FailClosedRecoverabilityWitness

NotReachedBlankSourceWitness ==
    ~(stage = "blank-source-rejected"
      /\ outcome = "blank-source-rejected"
      /\ log = InitialLog
      /\ published = InitialPublished
      /\ replay = NoReplay)

NotReachedMultipleKeyReplayWitness ==
    ~(MultipleKeyReplayMarkersAreIndependent /\ stage = "both-rejected")

NotReachedBlankSourceReplayWitness ==
    ~(stage = "blank-source-replay-rejected"
      /\ outcome = "blank-source-rejected"
      /\ MalformedReplay \in replay[Primary]
      /\ log[Primary] = "gross"
      /\ published[Primary])
====
