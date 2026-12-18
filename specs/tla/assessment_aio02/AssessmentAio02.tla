---- MODULE AssessmentAio02 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario

VARIABLES run, stage, processed, provisional, visible, history
vars == <<run, stage, processed, provisional, visible, history>>

RegionEast == "us-east-1"
RegionWest == "us-west-2"
Regions == {RegionEast, RegionWest}
ListingOperation == "DescribeEvents"
NonListingOperation == "DescribeEventDetails"
NoOperation == "none"
OperationValues == {ListingOperation, NonListingOperation, NoOperation}
OperationFor == IF Scenario \in {"non-listing", "non-listing-event"} THEN NonListingOperation ELSE ListingOperation
EventA == "HealthEventA"
EventB == "HealthEventB"
EventC == "HealthEventOutsideInterval"
EventIds == {EventA, EventB, EventC}
EventRegion == [event \in EventIds |-> IF event = EventB THEN RegionWest ELSE RegionEast]
EventScheduledAt == [event \in EventIds |-> CASE event = EventA -> 12 [] event = EventB -> 20 [] OTHER -> 25]
CoveredInterval == [start |-> 10, end |-> 20]
InCoveredInterval(event) ==
    CoveredInterval.start <= EventScheduledAt[event]
    /\ EventScheduledAt[event] <= CoveredInterval.end
Outcomes == {"Complete", "Partial", "Inaccessible", "Unsupported", "Failed", "Unobserved"}
Coverages == {"no-changes-observed", "changes-observed", "unknown"}
EventPayloads == (SUBSET EventIds) \cup {{"withheld"}}
ResultValues == {[coverage |-> c, eventIds |-> e, interval |-> CoveredInterval, operation |-> op] :
    c \in Coverages, e \in EventPayloads, op \in OperationValues}
PublishedMaps == [Regions -> ResultValues]
Scenarios == {"happy", "failure", "edge", "non-listing", "non-listing-event", "partial"}
MaxRuns == CASE Scenario = "partial" -> 3
             [] Scenario \in {"edge", "non-listing", "non-listing-event"} -> 1
             [] OTHER -> 2
UnknownResult == [coverage |-> "unknown", eventIds |-> {"withheld"}, interval |-> CoveredInterval, operation |-> NoOperation]

Outcome(n, region) ==
    IF Scenario = "happy" THEN "Complete"
    ELSE IF Scenario = "partial" THEN
        CASE n = 1 -> "Complete"
          [] n = 2 -> IF region = RegionEast THEN "Partial" ELSE "Inaccessible"
          [] OTHER -> IF region = RegionEast THEN "Unsupported" ELSE "Partial"
    ELSE IF Scenario = "failure" THEN
        IF n = 1 THEN
            IF region = RegionEast THEN "Unobserved" ELSE "Complete"
        ELSE IF region = RegionWest THEN "Failed" ELSE "Unobserved"
    ELSE IF region = RegionEast THEN "Complete" ELSE "Unobserved"

InputEvents(n) ==
    CASE Scenario \in {"happy", "edge"} -> {EventB, EventC}
      [] Scenario = "non-listing-event" -> {EventA}
      [] Scenario = "partial" /\ n > 1 -> {EventA, EventB, EventC}
      [] OTHER -> {}

EventsFor(region) ==
    {event \in EventIds : EventRegion[event] = region /\ InCoveredInterval(event)}
EventsObservedFor(n, region) ==
    InputEvents(n) \cap EventsFor(region)
CoverageFor(n, region) ==
    IF Outcome(n, region) = "Complete" /\ OperationFor = ListingOperation THEN
        IF EventsObservedFor(n, region) = {} THEN "no-changes-observed" ELSE "changes-observed"
    ELSE "unknown"
ResultFor(n, region) ==
    [coverage |-> CoverageFor(n, region),
     eventIds |-> IF Outcome(n, region) = "Complete" /\ OperationFor = ListingOperation
                   THEN EventsObservedFor(n, region) ELSE {"withheld"},
     interval |-> CoveredInterval,
     operation |-> OperationFor]
ExpectedPublication(n) == [region \in Regions |-> ResultFor(n, region)]

Init ==
    /\ Scenario \in Scenarios
    /\ CoveredInterval.start <= CoveredInterval.end
    /\ run = 0
    /\ stage = "idle"
    /\ processed = {}
    /\ provisional = [region \in Regions |-> UnknownResult]
    /\ visible = <<>>
    /\ history = <<>>

Start ==
    /\ (stage = "idle" \/ (stage = "published" /\ run < MaxRuns))
    /\ run < MaxRuns
    /\ run' = run + 1
    /\ stage' = "evaluating"
    /\ processed' = {}
    /\ provisional' = [region \in Regions |-> UnknownResult]
    /\ visible' = <<>>
    /\ UNCHANGED history

Evaluate(region) ==
    /\ stage = "evaluating"
    /\ region \in Regions \ processed
    /\ processed' = processed \cup {region}
    /\ provisional' = [provisional EXCEPT ![region] = ResultFor(run, region)]
    /\ UNCHANGED <<run, stage, visible, history>>

Publish ==
    /\ stage = "evaluating"
    /\ processed = Regions
    /\ visible' = provisional
    /\ history' = Append(history, provisional)
    /\ stage' = "published"
    /\ UNCHANGED <<run, processed, provisional>>

Finish ==
    /\ stage = "published"
    /\ run = MaxRuns
    /\ stage' = "done"
    /\ UNCHANGED <<run, processed, provisional, visible, history>>

Next == Start \/ (\E region \in Regions : Evaluate(region)) \/ Publish \/ Finish
      \/ (stage = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ run \in 0..MaxRuns
    /\ stage \in {"idle", "evaluating", "published", "done"}
    /\ processed \subseteq Regions
    /\ provisional \in PublishedMaps
    /\ visible \in {<<>>} \cup PublishedMaps
    /\ history \in Seq(PublishedMaps)
    /\ Len(history) <= MaxRuns

ModelBounds ==
    /\ Scenario \in Scenarios
    /\ run \in 0..MaxRuns
    /\ Len(history) <= MaxRuns
    /\ processed \subseteq Regions

InputEvidenceIsRegionScoped ==
    /\ CoveredInterval.start <= CoveredInterval.end
    /\ OperationFor \in {ListingOperation, NonListingOperation}
    /\ \A event \in EventIds : EventScheduledAt[event] \in 0..30
    /\ \A n \in 1..MaxRuns : \A region \in Regions :
        /\ Outcome(n, region) \in Outcomes
        /\ InputEvents(n) \subseteq EventIds
        /\ \A event \in EventsObservedFor(n, region) :
            /\ EventRegion[event] = region
            /\ CoveredInterval.start <= EventScheduledAt[event]
            /\ EventScheduledAt[event] <= CoveredInterval.end

PhaseConsistent ==
    /\ (stage = "idle" => run = 0 /\ Len(history) = 0 /\ visible = <<>>)
    /\ (stage = "evaluating" => run \in 1..MaxRuns /\ Len(history) = run - 1 /\ visible = <<>>)
    /\ (stage \in {"published", "done"} =>
        run \in 1..MaxRuns /\ Len(history) = run /\ visible = history[run] /\ processed = Regions)
    /\ (stage = "done" => run = MaxRuns)

NoPartialPublication ==
    /\ (stage = "evaluating" => visible = <<>>)
    /\ (stage \in {"published", "done"} => visible = ExpectedPublication(run))

PublishedHistoryMatchesEvidence ==
    \A n \in 1..Len(history) : \A region \in Regions :
        history[n][region] = ResultFor(n, region)

OnlyCompleteEvidenceCanConcludeNoChanges ==
    \A n \in 1..Len(history) : \A region \in Regions :
            history[n][region].coverage = "no-changes-observed" =>
            /\ Outcome(n, region) = "Complete"
            /\ history[n][region].operation = ListingOperation
            /\ EventsObservedFor(n, region) = {}

OnlyListingOperationCanConcludeNoChanges ==
    \A n \in 1..Len(history) : \A region \in Regions :
        history[n][region].coverage = "no-changes-observed" =>
            history[n][region].operation = ListingOperation

CompleteListingNoEventsConcludesNoChanges ==
    \A n \in 1..Len(history) : \A region \in Regions :
        history[n][region].operation = ListingOperation
            /\ Outcome(n, region) = "Complete"
            /\ EventsObservedFor(n, region) = {}
            => /\ history[n][region].coverage = "no-changes-observed"
               /\ history[n][region].eventIds = {}

IncompleteEvidenceIsUnknownAndWithheld ==
    \A n \in 1..Len(history) : \A region \in Regions :
        Outcome(n, region) # "Complete" =>
            /\ history[n][region].coverage = "unknown"
            /\ history[n][region].eventIds = {"withheld"}
            /\ history[n][region].interval = CoveredInterval

CompleteEvidenceProjectsOnlyItsRegionEvents ==
    \A n \in 1..Len(history) : \A region \in Regions :
        Outcome(n, region) = "Complete" /\ history[n][region].operation = ListingOperation =>
            /\ history[n][region].eventIds = EventsObservedFor(n, region)
            /\ history[n][region].eventIds \subseteq EventsFor(region)
            /\ history[n][region].interval = CoveredInterval

NonListingCompleteEvidenceIsUnknown ==
    \A n \in 1..Len(history) : \A region \in Regions :
        history[n][region].operation = NonListingOperation
            /\ Outcome(n, region) = "Complete"
            => history[n][region].coverage = "unknown"

NonListingEvidenceIsWithheld ==
    \A n \in 1..Len(history) : \A region \in Regions :
        history[n][region].operation = NonListingOperation
            => /\ history[n][region].eventIds = {"withheld"}
               /\ history[n][region].interval = CoveredInterval

CoverageMatchesCompleteness ==
    \A n \in 1..Len(history) : \A region \in Regions :
        (history[n][region].coverage = "unknown") <=>
            (Outcome(n, region) # "Complete" \/ history[n][region].operation # ListingOperation)

FailureAfterSuccessClearsOldPublication ==
    Scenario = "failure" /\ stage \in {"published", "done"} /\ run = 2 =>
        /\ history[1] = ExpectedPublication(1)
        /\ history[1][RegionWest].coverage = "no-changes-observed"
        /\ history[1][RegionWest].eventIds = {}
        /\ history[2][RegionWest].coverage = "unknown"
        /\ history[2][RegionWest].eventIds = {"withheld"}
        /\ visible = ExpectedPublication(2)
        /\ \A region \in Regions :
            /\ history[2][region].coverage = "unknown"
            /\ history[2][region].eventIds = {"withheld"}
            /\ history[2][region].interval = CoveredInterval

EdgeRegionCoverageIsIndependent ==
    Scenario = "edge" /\ stage \in {"published", "done"} =>
        /\ visible[RegionEast].coverage = "no-changes-observed"
        /\ visible[RegionEast].eventIds = {}
        /\ visible[RegionWest].coverage = "unknown"
        /\ visible[RegionWest].eventIds = {"withheld"}
        /\ visible[RegionEast].interval = CoveredInterval
        /\ visible[RegionWest].interval = CoveredInterval

ReachedHappy ==
    Scenario = "happy" /\ stage = "done" /\ run = 2
    /\ OperationFor = ListingOperation
    /\ history[1] = ExpectedPublication(1)
    /\ history[2] = ExpectedPublication(2)
    /\ history[1] = history[2]
    /\ history[2][RegionEast].coverage = "no-changes-observed"
    /\ history[2][RegionWest].coverage = "changes-observed"
    /\ history[2][RegionWest].eventIds = {EventB}
    /\ InputEvents(2) = {EventB, EventC}
    /\ history[2][RegionEast].eventIds = {}
    /\ EventC \notin history[2][RegionEast].eventIds

ReachedFailure ==
    Scenario = "failure" /\ stage = "done" /\ run = 2
    /\ OperationFor = ListingOperation
    /\ Outcome(1, RegionEast) = "Unobserved"
    /\ Outcome(1, RegionWest) = "Complete"
    /\ InputEvents(1) = {}
    /\ Outcome(2, RegionEast) = "Unobserved"
    /\ Outcome(2, RegionWest) = "Failed"
    /\ InputEvents(2) = {}
    /\ history[1] = ExpectedPublication(1)
    /\ history[1][RegionWest].coverage = "no-changes-observed"
    /\ history[1][RegionWest].eventIds = {}
    /\ history[2] = ExpectedPublication(2)
    /\ visible = history[2]
    /\ \A region \in Regions :
        /\ history[2][region].coverage = "unknown"
        /\ history[2][region].eventIds = {"withheld"}

ReachedFailedEmpty ==
    Scenario = "failure" /\ stage = "done" /\ run = 2
    /\ Outcome(2, RegionWest) = "Failed"
    /\ InputEvents(2) = {}
    /\ history[2][RegionWest].coverage = "unknown"
    /\ history[2][RegionWest].eventIds = {"withheld"}
    /\ history[2][RegionWest].interval = CoveredInterval
    /\ visible[RegionWest] = history[2][RegionWest]

ReachedFailureAfterSuccess ==
    Scenario = "failure" /\ stage = "done" /\ run = 2
    /\ Outcome(1, RegionWest) = "Complete"
    /\ InputEvents(1) = {}
    /\ history[1][RegionWest].coverage = "no-changes-observed"
    /\ history[1][RegionWest].eventIds = {}
    /\ Outcome(2, RegionWest) = "Failed"
    /\ InputEvents(2) = {}
    /\ history[2][RegionWest].coverage = "unknown"
    /\ history[2][RegionWest].eventIds = {"withheld"}
    /\ visible[RegionWest] = history[2][RegionWest]

ReachedEdge ==
    Scenario = "edge" /\ stage = "done" /\ run = 1
    /\ OperationFor = ListingOperation
    /\ Outcome(1, RegionEast) = "Complete"
    /\ Outcome(1, RegionWest) = "Unobserved"
    /\ history[1] = ExpectedPublication(1)
    /\ history[1][RegionEast].coverage = "no-changes-observed"
    /\ history[1][RegionWest].coverage = "unknown"
    /\ history[1][RegionWest].eventIds = {"withheld"}
    /\ history[1][RegionEast].interval = CoveredInterval
    /\ history[1][RegionWest].interval = CoveredInterval

ReachedNonListingUnknown ==
    Scenario = "non-listing" /\ stage = "done" /\ run = 1
    /\ OperationFor = NonListingOperation
    /\ Outcome(1, RegionEast) = "Complete"
    /\ InputEvents(1) = {}
    /\ history[1][RegionEast].operation = NonListingOperation
    /\ history[1][RegionEast].coverage = "unknown"
    /\ history[1][RegionEast].eventIds = {"withheld"}
    /\ history[1][RegionEast].interval = CoveredInterval

ReachedNonListingEventsWithheld ==
    Scenario = "non-listing-event" /\ stage = "done" /\ run = 1
    /\ OperationFor = NonListingOperation
    /\ Outcome(1, RegionEast) = "Complete"
    /\ InputEvents(1) = {EventA}
    /\ EventsObservedFor(1, RegionEast) = {EventA}
    /\ history[1][RegionEast].operation = NonListingOperation
    /\ history[1][RegionEast].coverage = "unknown"
    /\ history[1][RegionEast].eventIds = {"withheld"}
    /\ history[1][RegionEast].interval = CoveredInterval

ReachedPartial ==
    /\ Scenario = "partial" /\ stage = "done" /\ Len(history) = 3
    /\ Outcome(2, RegionEast) = "Partial"
    /\ Outcome(2, RegionWest) = "Inaccessible"
    /\ Outcome(3, RegionEast) = "Unsupported"
    /\ Outcome(3, RegionWest) = "Partial"
    /\ \A r \in Regions :
        /\ history[1][r].coverage = "no-changes-observed"
        /\ history[1][r].eventIds = {}
        /\ \A n \in 2..3 :
            /\ EventsObservedFor(n, r) = IF r = RegionEast THEN {EventA} ELSE {EventB}
            /\ history[n][r].coverage = "unknown"
            /\ history[n][r].eventIds = {"withheld"}
            /\ history[n][r].operation = ListingOperation
        /\ visible[r] = history[3][r]

NotReachedPartial == ~ReachedPartial
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedFailedEmpty == ~ReachedFailedEmpty
NotReachedFailureAfterSuccess == ~ReachedFailureAfterSuccess
NotReachedNonListingUnknown == ~ReachedNonListingUnknown
NotReachedNonListingEventsWithheld == ~ReachedNonListingEventsWithheld
=============================================================================
