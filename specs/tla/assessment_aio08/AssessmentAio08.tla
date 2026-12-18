---- MODULE AssessmentAio08 ----
EXTENDS Naturals
CONSTANT Scenario
ASSUME Scenario \in {"happy", "failure", "edge", "invalid", "oversize", "ambiguous", "incomplete", "release-unavailable", "release-after-standard", "before-release", "release-boundary"}

ClusterId == "eks-cluster-aio08-01"
ExtendedVersion == "1.32"
StandardOnlyVersion == "1.31"
InvalidWindowVersion == "1.33"
UnknownVersion == "1.77"
Versions == {ExtendedVersion, StandardOnlyVersion, InvalidWindowVersion, UnknownVersion}
BeforeRelease == "2031-03-31"
ReleaseDate == "2031-04-01"
BeforeStandard == "2031-04-04"
StandardBoundary == "2031-04-05"
AfterStandard == "2031-04-06"
ExtendedBoundary == "2031-10-05"
AfterExtended == "2031-10-06"
DateValues == {BeforeRelease, ReleaseDate, BeforeStandard, StandardBoundary,
                AfterStandard, ExtendedBoundary, AfterExtended}
CalendarLimit == 4096
CalendarSizes == 0..(CalendarLimit + 1)
MatchCounts == 0..2
NoValue == "no-value"
NoReleaseDate == "no-release-date"
Unverified == "unverified"
NoResult == [state |-> "no-result",
             reason |-> "no-reason",
             clusterId |-> NoValue,
             version |-> NoValue,
             assessedAt |-> NoValue,
             releaseDate |-> NoReleaseDate,
             standardEnd |-> Unverified,
             extendedEnd |-> Unverified]
NoCalendar == "no-calendar-entry"
NoExtension == "no-extended-support-end"
NoUnknownReason == "none"
VersionNotInCalendarReason == "version-not-in-calendar"
AmbiguousCalendarVersionReason == "ambiguous-calendar-version"
CalendarLimitExceededReason == "calendar-limit-exceeded"
InvalidSupportWindowReason == "invalid-support-window"
IncompleteSupportCalendarReason == "incomplete-support-calendar"
ReleaseDateUnavailableReason == "release-date-unavailable"
VersionNotYetReleasedReason == "version-not-yet-released"
Statuses == {"standard-support", "extended-support", "end-of-support", "unknown"}
UnknownReasons == {NoUnknownReason, VersionNotInCalendarReason,
                   AmbiguousCalendarVersionReason, CalendarLimitExceededReason,
                   InvalidSupportWindowReason, IncompleteSupportCalendarReason,
                   ReleaseDateUnavailableReason, VersionNotYetReleasedReason}

DayRank(day) == CASE day = BeforeRelease -> 0
                     [] day = ReleaseDate -> 1
                     [] day = BeforeStandard -> 2
                     [] day = StandardBoundary -> 3
                     [] day = AfterStandard -> 4
                     [] day = ExtendedBoundary -> 5
                     [] day = AfterExtended -> 6
                     [] OTHER -> 0

CalendarEntry(version) ==
    IF version = ExtendedVersion
    THEN [standardEnd |-> StandardBoundary, extendedEnd |-> ExtendedBoundary]
    ELSE IF version = StandardOnlyVersion
         THEN [standardEnd |-> StandardBoundary, extendedEnd |-> NoExtension]
         ELSE IF version = InvalidWindowVersion
              THEN [standardEnd |-> StandardBoundary, extendedEnd |-> StandardBoundary]
              ELSE NoCalendar

ExpectedReason(version, day, calendarSize, matchCount, releaseDate) ==
    IF calendarSize > CalendarLimit
    THEN CalendarLimitExceededReason
    ELSE IF matchCount = 0
         THEN VersionNotInCalendarReason
         ELSE IF matchCount > 1
              THEN AmbiguousCalendarVersionReason
              ELSE IF version = UnknownVersion
                   THEN VersionNotInCalendarReason
                   ELSE IF releaseDate = NoReleaseDate
                        THEN ReleaseDateUnavailableReason
                        ELSE IF version = InvalidWindowVersion
                                 \/ DayRank(releaseDate) > DayRank(StandardBoundary)
                                 \/ (version = ExtendedVersion
                                     /\ DayRank(ExtendedBoundary) <= DayRank(StandardBoundary))
                             THEN InvalidSupportWindowReason
                             ELSE IF DayRank(releaseDate) > DayRank(day)
                                  THEN VersionNotYetReleasedReason
                                  ELSE IF version = StandardOnlyVersion
                                           /\ DayRank(day) > DayRank(StandardBoundary)
                                       THEN IncompleteSupportCalendarReason
                                       ELSE NoUnknownReason

ExpectedState(version, day, calendarSize, matchCount, releaseDate) ==
    IF ExpectedReason(version, day, calendarSize, matchCount, releaseDate) # NoUnknownReason
    THEN "unknown"
    ELSE IF DayRank(day) <= DayRank(StandardBoundary)
         THEN "standard-support"
         ELSE IF version = StandardOnlyVersion
              THEN "unknown"
              ELSE IF DayRank(day) <= DayRank(ExtendedBoundary)
                   THEN "extended-support"
                   ELSE "end-of-support"

ExpectedStandardEnd(version, day, calendarSize, matchCount, releaseDate) ==
    IF ExpectedState(version, day, calendarSize, matchCount, releaseDate) = "unknown"
    THEN Unverified
    ELSE StandardBoundary

ExpectedExtendedEnd(version, day, calendarSize, matchCount, releaseDate) ==
    IF ExpectedState(version, day, calendarSize, matchCount, releaseDate) = "unknown"
    THEN Unverified
    ELSE IF ExpectedState(version, day, calendarSize, matchCount, releaseDate)
              \in {"extended-support", "end-of-support"}
         THEN ExtendedBoundary
         ELSE NoExtension

ResultFor(version, day, calendarSize, matchCount, releaseDate) ==
    LET entry == CalendarEntry(version)
        reason == ExpectedReason(version, day, calendarSize, matchCount, releaseDate)
        status == ExpectedState(version, day, calendarSize, matchCount, releaseDate)
    IN [state |-> status,
        reason |-> reason,
        clusterId |-> ClusterId,
        version |-> version,
        assessedAt |-> day,
        releaseDate |-> releaseDate,
        standardEnd |-> IF status = "unknown" THEN Unverified ELSE entry.standardEnd,
        extendedEnd |-> IF status = "unknown"
                         THEN Unverified
                         ELSE IF status \in {"extended-support", "end-of-support"}
                              THEN entry.extendedEnd ELSE NoExtension]

VARIABLES phase, requestNo, requestCluster, requestVersion, assessmentDate,
          requestCalendarSize, requestMatchCount, requestReleaseDate,
          result, firstResult, witnessCounts
vars == <<phase, requestNo, requestCluster, requestVersion, assessmentDate,
          requestCalendarSize, requestMatchCount, requestReleaseDate,
          result, firstResult, witnessCounts>>

WitnessCountsType ==
    [happy : 0..1, failure : 0..1, recovery : 0..1,
     edge : 0..2, invalid : 0..1, oversize : 0..1,
     ambiguous : 0..1, incomplete : 0..1, releaseUnavailable : 0..1,
     releaseAfterStandard : 0..1, beforeRelease : 0..1, releaseBoundary : 0..1]

Init ==
    /\ phase = "ready"
    /\ requestNo = 0
    /\ requestCluster = NoValue
    /\ requestVersion = NoValue
    /\ assessmentDate = NoValue
    /\ requestCalendarSize = 0
    /\ requestMatchCount = 0
    /\ requestReleaseDate = NoReleaseDate
    /\ result = NoResult
    /\ firstResult = NoResult
    /\ witnessCounts = [happy |-> 0, failure |-> 0, recovery |-> 0,
                        edge |-> 0, invalid |-> 0, oversize |-> 0,
                        ambiguous |-> 0, incomplete |-> 0,
                        releaseUnavailable |-> 0, releaseAfterStandard |-> 0,
                        beforeRelease |-> 0, releaseBoundary |-> 0]

SubmitFirst ==
    /\ phase = "ready"
    /\ requestNo = 0
    /\ requestNo' = 1
    /\ phase' = "pending"
    /\ requestCluster' = ClusterId
    /\ requestVersion' = ExtendedVersion
    /\ assessmentDate' = IF Scenario = "edge" THEN StandardBoundary ELSE BeforeStandard
    /\ requestCalendarSize' = 3
    /\ requestMatchCount' = 1
    /\ requestReleaseDate' = ReleaseDate
    /\ result' = NoResult
    /\ UNCHANGED <<firstResult, witnessCounts>>

SubmitAdverse(version, day, calendarSize, matchCount, releaseDate) ==
    /\ phase = "published"
    /\ requestNo = 1
    /\ result.state = "standard-support"
    /\ requestNo' = 2
    /\ phase' = "pending"
    /\ requestCluster' = ClusterId
    /\ requestVersion' = version
    /\ assessmentDate' = day
    /\ requestCalendarSize' = calendarSize
    /\ requestMatchCount' = matchCount
    /\ requestReleaseDate' = releaseDate
    /\ result' = NoResult
    /\ UNCHANGED <<firstResult, witnessCounts>>

SubmitUnknownVersion ==
    /\ Scenario = "failure"
    /\ SubmitAdverse(UnknownVersion, BeforeStandard, 3, 0, ReleaseDate)

SubmitInvalidWindow ==
    /\ Scenario = "invalid"
    /\ SubmitAdverse(InvalidWindowVersion, BeforeStandard, 3, 1, ReleaseDate)

SubmitOversizedCalendar ==
    /\ Scenario = "oversize"
    /\ SubmitAdverse(ExtendedVersion, BeforeStandard, CalendarLimit + 1, 1, ReleaseDate)

SubmitAmbiguousCalendar ==
    /\ Scenario = "ambiguous"
    /\ SubmitAdverse(ExtendedVersion, BeforeStandard, 4, 2, ReleaseDate)

SubmitIncompleteCalendar ==
    /\ Scenario = "incomplete"
    /\ SubmitAdverse(StandardOnlyVersion, ExtendedBoundary, 3, 1, ReleaseDate)

SubmitReleaseDateUnavailable ==
    /\ Scenario = "release-unavailable"
    /\ SubmitAdverse(ExtendedVersion, BeforeStandard, 3, 1, NoReleaseDate)

SubmitReleaseAfterStandard ==
    /\ Scenario = "release-after-standard"
    /\ SubmitAdverse(ExtendedVersion, BeforeStandard, 3, 1, AfterStandard)

SubmitBeforeRelease ==
    /\ Scenario = "before-release"
    /\ SubmitAdverse(ExtendedVersion, BeforeRelease, 3, 1, ReleaseDate)

SubmitReleaseBoundary ==
    /\ Scenario = "release-boundary"
    /\ phase = "published"
    /\ requestNo = 1
    /\ result.state = "standard-support"
    /\ requestNo' = 2
    /\ phase' = "pending"
    /\ requestCluster' = ClusterId
    /\ requestVersion' = ExtendedVersion
    /\ assessmentDate' = ReleaseDate
    /\ requestCalendarSize' = 3
    /\ requestMatchCount' = 1
    /\ requestReleaseDate' = ReleaseDate
    /\ result' = NoResult
    /\ UNCHANGED <<firstResult, witnessCounts>>

SubmitExtendedBoundary ==
    /\ Scenario = "edge"
    /\ phase = "published"
    /\ requestNo = 1
    /\ result.state = "standard-support"
    /\ requestNo' = 2
    /\ phase' = "pending"
    /\ requestCluster' = ClusterId
    /\ requestVersion' = ExtendedVersion
    /\ assessmentDate' = ExtendedBoundary
    /\ requestCalendarSize' = 3
    /\ requestMatchCount' = 1
    /\ requestReleaseDate' = ReleaseDate
    /\ result' = NoResult
    /\ UNCHANGED <<firstResult, witnessCounts>>

SubmitRecovery ==
    /\ Scenario = "failure"
    /\ phase = "published"
    /\ requestNo = 2
    /\ result.state = "unknown"
    /\ result.reason = VersionNotInCalendarReason
    /\ requestNo' = 3
    /\ phase' = "pending"
    /\ requestCluster' = ClusterId
    /\ requestVersion' = ExtendedVersion
    /\ assessmentDate' = StandardBoundary
    /\ requestCalendarSize' = 3
    /\ requestMatchCount' = 1
    /\ requestReleaseDate' = ReleaseDate
    /\ result' = NoResult
    /\ UNCHANGED <<firstResult, witnessCounts>>

Evaluate ==
    LET evaluatedResult == ResultFor(requestVersion, assessmentDate,
                                     requestCalendarSize, requestMatchCount,
                                     requestReleaseDate)
    IN /\ phase = "pending"
       /\ phase' = "published"
       /\ result' = evaluatedResult
       /\ firstResult' = IF requestNo = 1 THEN evaluatedResult ELSE firstResult
       /\ witnessCounts' =
            [happy |-> witnessCounts.happy +
                (IF Scenario = "happy" /\ requestNo = 1
                    /\ evaluatedResult.state = "standard-support"
                    /\ evaluatedResult.assessedAt = BeforeStandard
                    /\ evaluatedResult.standardEnd = StandardBoundary
                    /\ evaluatedResult.extendedEnd = NoExtension
                 THEN 1 ELSE 0),
             failure |-> witnessCounts.failure +
                (IF Scenario = "failure" /\ requestNo = 2
                    /\ evaluatedResult.state = "unknown"
                    /\ evaluatedResult.reason = VersionNotInCalendarReason
                 THEN 1 ELSE 0),
             recovery |-> witnessCounts.recovery +
                (IF Scenario = "failure" /\ requestNo = 3
                    /\ evaluatedResult.state = "standard-support"
                    /\ evaluatedResult.assessedAt = StandardBoundary
                 THEN 1 ELSE 0),
             edge |-> witnessCounts.edge +
                (IF Scenario = "edge" /\ requestNo = 1
                    /\ evaluatedResult.state = "standard-support"
                    /\ evaluatedResult.assessedAt = StandardBoundary
                 THEN 1 ELSE 0) +
                (IF Scenario = "edge" /\ requestNo = 2
                    /\ evaluatedResult.state = "extended-support"
                    /\ evaluatedResult.assessedAt = ExtendedBoundary
                 THEN 1 ELSE 0),
             invalid |-> witnessCounts.invalid +
                (IF Scenario = "invalid" /\ requestNo = 2
                    /\ evaluatedResult.state = "unknown"
                    /\ evaluatedResult.reason = InvalidSupportWindowReason
                 THEN 1 ELSE 0),
             oversize |-> witnessCounts.oversize +
                (IF Scenario = "oversize" /\ requestNo = 2
                    /\ evaluatedResult.state = "unknown"
                    /\ evaluatedResult.reason = CalendarLimitExceededReason
                 THEN 1 ELSE 0),
             ambiguous |-> witnessCounts.ambiguous +
                (IF Scenario = "ambiguous" /\ requestNo = 2
                    /\ evaluatedResult.state = "unknown"
                    /\ evaluatedResult.reason = AmbiguousCalendarVersionReason
                 THEN 1 ELSE 0),
             incomplete |-> witnessCounts.incomplete +
                (IF Scenario = "incomplete" /\ requestNo = 2
                    /\ evaluatedResult.state = "unknown"
                    /\ evaluatedResult.reason = IncompleteSupportCalendarReason
                 THEN 1 ELSE 0),
             releaseUnavailable |-> witnessCounts.releaseUnavailable +
                (IF Scenario = "release-unavailable" /\ requestNo = 2
                    /\ evaluatedResult.state = "unknown"
                    /\ evaluatedResult.reason = ReleaseDateUnavailableReason
                 THEN 1 ELSE 0),
             releaseAfterStandard |-> witnessCounts.releaseAfterStandard +
                (IF Scenario = "release-after-standard" /\ requestNo = 2
                    /\ evaluatedResult.state = "unknown"
                    /\ evaluatedResult.reason = InvalidSupportWindowReason
                 THEN 1 ELSE 0),
             beforeRelease |-> witnessCounts.beforeRelease +
                (IF Scenario = "before-release" /\ requestNo = 2
                    /\ evaluatedResult.state = "unknown"
                    /\ evaluatedResult.reason = VersionNotYetReleasedReason
                 THEN 1 ELSE 0),
             releaseBoundary |-> witnessCounts.releaseBoundary +
                (IF Scenario = "release-boundary" /\ requestNo = 2
                    /\ evaluatedResult.state = "standard-support"
                    /\ evaluatedResult.assessedAt = ReleaseDate
                 THEN 1 ELSE 0)]
       /\ UNCHANGED <<requestNo, requestCluster, requestVersion,
                        assessmentDate, requestCalendarSize,
                        requestMatchCount, requestReleaseDate>>

TerminalStutter ==
    /\ phase = "published"
    /\ UNCHANGED vars

Next == SubmitFirst \/ SubmitUnknownVersion \/ SubmitInvalidWindow \/
        SubmitOversizedCalendar \/ SubmitAmbiguousCalendar \/
        SubmitIncompleteCalendar \/ SubmitReleaseDateUnavailable \/
        SubmitReleaseAfterStandard \/ SubmitBeforeRelease \/ SubmitReleaseBoundary \/
        SubmitExtendedBoundary \/ SubmitRecovery \/ Evaluate \/ TerminalStutter
Spec == Init /\ [][Next]_vars

PublishedResultType ==
    [state : Statuses,
     reason : UnknownReasons,
     clusterId : {ClusterId},
     version : Versions,
     assessedAt : DateValues,
     releaseDate : DateValues \cup {NoReleaseDate},
     standardEnd : DateValues \cup {Unverified},
     extendedEnd : DateValues \cup {Unverified, NoExtension}]

TypeOK ==
    /\ phase \in {"ready", "pending", "published"}
    /\ requestNo \in 0..3
    /\ requestCluster \in {NoValue, ClusterId}
    /\ requestVersion \in {NoValue} \cup Versions
    /\ assessmentDate \in {NoValue} \cup DateValues
    /\ requestCalendarSize \in CalendarSizes
    /\ requestMatchCount \in MatchCounts
    /\ requestReleaseDate \in DateValues \cup {NoReleaseDate}
    /\ result \in {NoResult} \cup PublishedResultType
    /\ firstResult \in {NoResult} \cup PublishedResultType
    /\ witnessCounts \in WitnessCountsType

CalendarRequestSound ==
    /\ (phase = "ready" => requestCalendarSize = 0 /\ requestMatchCount = 0)
    /\ (phase \in {"pending", "published"} =>
        /\ requestMatchCount <= requestCalendarSize
        /\ requestCalendarSize <= CalendarLimit + 1
        /\ (requestVersion = UnknownVersion => requestMatchCount = 0)
        /\ (requestVersion = ExtendedVersion => requestMatchCount \in {1, 2})
        /\ (requestVersion \in {StandardOnlyVersion, InvalidWindowVersion} =>
            requestMatchCount = 1))

PhaseResultConsistency ==
    /\ (phase = "published" => result # NoResult)
    /\ (phase # "published" => result = NoResult)

PublishedMatchesRequest ==
    phase = "published" =>
        /\ result.clusterId = requestCluster
        /\ result.version = requestVersion
        /\ result.assessedAt = assessmentDate
        /\ result.releaseDate = requestReleaseDate

SupportClassificationSound ==
    phase = "published" =>
        /\ result.state = ExpectedState(requestVersion, assessmentDate,
                                         requestCalendarSize, requestMatchCount,
                                         requestReleaseDate)
        /\ result.reason = ExpectedReason(requestVersion, assessmentDate,
                                           requestCalendarSize, requestMatchCount,
                                           requestReleaseDate)
        /\ result.standardEnd = ExpectedStandardEnd(requestVersion, assessmentDate,
                                                      requestCalendarSize, requestMatchCount,
                                                      requestReleaseDate)
        /\ result.extendedEnd = ExpectedExtendedEnd(requestVersion, assessmentDate,
                                                     requestCalendarSize, requestMatchCount,
                                                     requestReleaseDate)

HappyResultEvidence ==
    Scenario = "happy" /\ phase = "published" =>
        /\ requestNo = 1
        /\ witnessCounts.happy = 1
        /\ result.state = "standard-support"
        /\ result.reason = NoUnknownReason
        /\ result.clusterId = ClusterId
        /\ result.version = ExtendedVersion
        /\ result.assessedAt = BeforeStandard
        /\ result.standardEnd = StandardBoundary
        /\ result.extendedEnd = NoExtension

KnownMilestoneDatesRetained ==
    phase = "published" /\ result.state # "unknown" =>
        /\ result.standardEnd = StandardBoundary
        /\ result.extendedEnd = IF result.state \in {"extended-support", "end-of-support"}
                                 THEN ExtendedBoundary ELSE NoExtension

UnknownResultsWithholdDates ==
    phase = "published" /\ result.state = "unknown" =>
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

UnknownCalendarIsNotSupported ==
    phase = "published" /\ requestVersion = UnknownVersion =>
        /\ result.state = "unknown"
        /\ result.reason = VersionNotInCalendarReason
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

InvalidSupportWindowIsUnknown ==
    Scenario = "invalid" /\ phase = "published" /\ requestNo = 2 =>
        /\ witnessCounts.invalid = 1
        /\ requestVersion = InvalidWindowVersion
        /\ result.state = "unknown"
        /\ result.reason = InvalidSupportWindowReason
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

OversizedCalendarIsUnknown ==
    Scenario = "oversize" /\ phase = "published" /\ requestNo = 2 =>
        /\ witnessCounts.oversize = 1
        /\ requestCalendarSize = CalendarLimit + 1
        /\ requestMatchCount = 1
        /\ result.state = "unknown"
        /\ result.reason = CalendarLimitExceededReason
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

AmbiguousCalendarIsUnknown ==
    Scenario = "ambiguous" /\ phase = "published" /\ requestNo = 2 =>
        /\ witnessCounts.ambiguous = 1
        /\ requestCalendarSize = 4
        /\ requestMatchCount = 2
        /\ result.state = "unknown"
        /\ result.reason = AmbiguousCalendarVersionReason
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

IncompleteSupportCalendarIsUnknown ==
    Scenario = "incomplete" /\ phase = "published" /\ requestNo = 2 =>
        /\ witnessCounts.incomplete = 1
        /\ requestVersion = StandardOnlyVersion
        /\ assessmentDate = ExtendedBoundary
        /\ result.state = "unknown"
        /\ result.reason = IncompleteSupportCalendarReason
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

ReleaseDateUnavailableIsUnknown ==
    Scenario = "release-unavailable" /\ phase = "published" /\ requestNo = 2 =>
        /\ witnessCounts.releaseUnavailable = 1
        /\ requestReleaseDate = NoReleaseDate
        /\ result.state = "unknown"
        /\ result.reason = ReleaseDateUnavailableReason
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

ReleaseAfterStandardIsUnknown ==
    Scenario = "release-after-standard" /\ phase = "published" /\ requestNo = 2 =>
        /\ witnessCounts.releaseAfterStandard = 1
        /\ requestReleaseDate = AfterStandard
        /\ result.state = "unknown"
        /\ result.reason = InvalidSupportWindowReason
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

BeforeReleaseIsUnknown ==
    Scenario = "before-release" /\ phase = "published" /\ requestNo = 2 =>
        /\ witnessCounts.beforeRelease = 1
        /\ assessmentDate = BeforeRelease
        /\ requestReleaseDate = ReleaseDate
        /\ result.state = "unknown"
        /\ result.reason = VersionNotYetReleasedReason
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

ReleaseDateBoundaryIsStandardSupport ==
    Scenario = "release-boundary" /\ phase = "published" /\ requestNo = 2 =>
        /\ witnessCounts.releaseBoundary = 1
        /\ assessmentDate = ReleaseDate
        /\ requestReleaseDate = ReleaseDate
        /\ result.state = "standard-support"
        /\ result.standardEnd = StandardBoundary

NoPartialPublication == phase = "pending" => result = NoResult

FailureAfterRepeatedSuccess ==
    Scenario = "failure" /\ requestNo = 2 /\ phase = "published" =>
        /\ witnessCounts.failure = 1
        /\ firstResult.state = "standard-support"
        /\ firstResult.standardEnd = StandardBoundary
        /\ result.state = "unknown"
        /\ result.reason = VersionNotInCalendarReason
        /\ result.version = UnknownVersion
        /\ result.standardEnd = Unverified
        /\ result.extendedEnd = Unverified

FailureRecovered ==
    Scenario = "failure" /\ requestNo = 3 /\ phase = "published" =>
        /\ witnessCounts.failure = 1
        /\ witnessCounts.recovery = 1
        /\ firstResult.state = "standard-support"
        /\ firstResult.standardEnd = StandardBoundary
        /\ result.state = "standard-support"
        /\ result.assessedAt = StandardBoundary
        /\ result.standardEnd = StandardBoundary
        /\ result.extendedEnd = NoExtension

ExactMilestoneBoundaries ==
    Scenario = "edge" /\ phase = "published" =>
        IF requestNo = 1
        THEN /\ witnessCounts.edge = 1
             /\ assessmentDate = StandardBoundary
             /\ result.state = "standard-support"
             /\ result.standardEnd = StandardBoundary
             /\ result.extendedEnd = NoExtension
        ELSE /\ requestNo = 2
             /\ witnessCounts.edge = 2
             /\ assessmentDate = ExtendedBoundary
             /\ result.state = "extended-support"
             /\ result.standardEnd = StandardBoundary
             /\ result.extendedEnd = ExtendedBoundary

NotReachedHappy == Scenario # "happy" \/ witnessCounts.happy = 0
NotReachedFailure == Scenario # "failure" \/ witnessCounts.failure = 0
NotReachedRecovery == Scenario # "failure" \/ witnessCounts.recovery = 0
NotReachedEdge == Scenario # "edge" \/ witnessCounts.edge < 2
NotReachedInvalid == Scenario # "invalid" \/ witnessCounts.invalid = 0
NotReachedOversize == Scenario # "oversize" \/ witnessCounts.oversize = 0
NotReachedAmbiguous == Scenario # "ambiguous" \/ witnessCounts.ambiguous = 0
NotReachedIncomplete == Scenario # "incomplete" \/ witnessCounts.incomplete = 0
NotReachedReleaseUnavailable == Scenario # "release-unavailable" \/ witnessCounts.releaseUnavailable = 0
NotReachedReleaseAfterStandard == Scenario # "release-after-standard" \/ witnessCounts.releaseAfterStandard = 0
NotReachedBeforeRelease == Scenario # "before-release" \/ witnessCounts.beforeRelease = 0
NotReachedReleaseBoundary == Scenario # "release-boundary" \/ witnessCounts.releaseBoundary = 0
====
