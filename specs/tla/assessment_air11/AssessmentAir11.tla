---- MODULE AssessmentAir11 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario

Scenarios == {"happy", "failure", "recovery", "edge", "edge-complete-time-absence", "absent", "absent-after-success", "absent-complete-state-without-time", "unknown", "unknown-at-source-time", "collision", "foreign", "future-source"}
Resource == [account |-> "123456789012", region |-> "us-east-1",
             kind |-> "AWS::EC2::Instance", id |-> "i-1"]
ResourceB == [account |-> "123456789012", region |-> "us-east-1",
              kind |-> "AWS::EC2::Instance", id |-> "i-2"]
OtherAccountSameId == [account |-> "210987654321", region |-> "us-east-1",
                       kind |-> "AWS::EC2::Instance", id |-> "i-1"]
ViewResources == {Resource, ResourceB}
States == {"running", "stopped"}
NoState == ""
NoTimestamp == -1
Coverages == {"complete", "partial", "unknown"}
NoInput == [absent |-> TRUE]
NoRow == [absent |-> TRUE]

KnownRunning == [absent |-> FALSE, resource |-> Resource, state |-> "running",
                 observed_at |-> 100, coverage |-> "complete", as_of |-> 150,
                 section_as_of |-> 200, section_complete |-> TRUE,
                 resource_observed |-> TRUE, source_linked |-> TRUE]
UnknownObservation == [absent |-> FALSE, resource |-> ResourceB, state |-> NoState,
                       observed_at |-> NoTimestamp, coverage |-> "unknown", as_of |-> 150,
                       section_as_of |-> 200, section_complete |-> TRUE,
                       resource_observed |-> TRUE, source_linked |-> TRUE]
UnknownObservationAtSourceTime ==
    [UnknownObservation EXCEPT !.observed_at = 200, !.as_of = 200]
RecoveredRunning == [absent |-> FALSE, resource |-> Resource, state |-> "running",
                     observed_at |-> 120, coverage |-> "complete", as_of |-> 160,
                     section_as_of |-> 200, section_complete |-> TRUE,
                     resource_observed |-> TRUE, source_linked |-> TRUE]
KnownStoppedWithoutTime == [absent |-> FALSE, resource |-> Resource, state |-> "stopped",
                            observed_at |-> NoTimestamp, coverage |-> "partial", as_of |-> 150,
                            section_as_of |-> 200, section_complete |-> TRUE,
                            resource_observed |-> TRUE, source_linked |-> TRUE]
KnownStoppedCompleteWithoutTime == [absent |-> FALSE, resource |-> Resource, state |-> "stopped",
                                    observed_at |-> NoTimestamp, coverage |-> "complete", as_of |-> 150,
                                    section_as_of |-> 200, section_complete |-> TRUE,
                                    resource_observed |-> TRUE, source_linked |-> TRUE]
NoObservation == [absent |-> TRUE, resource |-> Resource, state |-> NoState,
                   observed_at |-> NoTimestamp, coverage |-> "unknown", as_of |-> 150,
                   section_as_of |-> 200, section_complete |-> TRUE,
                   resource_observed |-> FALSE, source_linked |-> FALSE]
ForeignIdentity == [absent |-> FALSE, resource |-> OtherAccountSameId, state |-> "running",
                    observed_at |-> 101, coverage |-> "complete", as_of |-> 150,
                    section_as_of |-> 200, section_complete |-> TRUE,
                    resource_observed |-> TRUE, source_linked |-> TRUE]
ForeignSource == [absent |-> FALSE, resource |-> Resource, state |-> "running",
                  observed_at |-> 101, coverage |-> "complete", as_of |-> 150,
                  section_as_of |-> 200, section_complete |-> TRUE,
                  resource_observed |-> TRUE, source_linked |-> FALSE]
FutureSource == [absent |-> FALSE, resource |-> Resource, state |-> "running",
                 observed_at |-> 101, coverage |-> "complete", as_of |-> 201,
                 section_as_of |-> 200, section_complete |-> TRUE,
                 resource_observed |-> TRUE, source_linked |-> TRUE]

Inputs == CASE Scenario = "happy" -> <<KnownRunning>>
             [] Scenario = "failure" -> <<KnownRunning, KnownStoppedWithoutTime>>
             [] Scenario = "recovery" -> <<KnownRunning, KnownStoppedWithoutTime, RecoveredRunning>>
             [] Scenario = "edge" -> <<KnownStoppedWithoutTime>>
             [] Scenario = "edge-complete-time-absence" -> <<KnownStoppedCompleteWithoutTime>>
             [] Scenario = "absent" -> <<NoObservation>>
             [] Scenario = "absent-after-success" -> <<KnownRunning, NoObservation>>
             [] Scenario = "absent-complete-state-without-time" -> <<KnownStoppedCompleteWithoutTime>>
             [] Scenario = "unknown" -> <<UnknownObservation>>
             [] Scenario = "unknown-at-source-time" -> <<UnknownObservationAtSourceTime>>
             [] Scenario = "collision" -> <<ForeignIdentity>>
             [] Scenario = "foreign" -> <<ForeignSource>>
             [] Scenario = "future-source" -> <<FutureSource>>

InputDomain == {KnownRunning, UnknownObservation, UnknownObservationAtSourceTime,
                RecoveredRunning,
                KnownStoppedWithoutTime, KnownStoppedCompleteWithoutTime,
                NoObservation, ForeignIdentity, ForeignSource, FutureSource}
RowDomain == [resource_id : {"i-1", "i-2"}, state : States \cup {NoState},
              observed_at : {100, 101, 120, 200, NoTimestamp}, coverage : Coverages]
Phases == {"ready", "received", "mapped", "done", "rejected"}

FullIdentityMatches(left, right) ==
    /\ left.account = right.account
    /\ left.region = right.region
    /\ left.kind = right.kind
    /\ left.id = right.id

IsViewResource(resource) ==
    \E candidate \in ViewResources: FullIdentityMatches(resource, candidate)

CompleteEvidence(input) ==
    /\ input.section_complete
    /\ input.resource_observed
    /\ input.source_linked
    /\ input.coverage = "complete"
    /\ (input.observed_at = NoTimestamp \/ input.observed_at <= input.as_of)
    /\ input.as_of <= input.section_as_of

CsvRow(input) ==
    [resource_id |-> input.resource.id,
     state |-> IF input.absent THEN NoState ELSE input.state,
     observed_at |-> IF input.absent THEN NoTimestamp ELSE input.observed_at,
     coverage |-> IF input.absent \/ input.state = NoState THEN "unknown"
                  ELSE IF CompleteEvidence(input) THEN "complete" ELSE "partial"]

VARIABLES phase, cursor, input, row, published, emitted
vars == <<phase, cursor, input, row, published, emitted>>

TypeOK ==
    /\ Scenario \in Scenarios
    /\ Inputs \in Seq(InputDomain)
    /\ Len(Inputs) \in 1..3
    /\ phase \in Phases
    /\ cursor \in 1..(Len(Inputs) + 1)
    /\ input \in InputDomain \cup {NoInput}
    /\ row \in RowDomain \cup {NoRow}
    /\ published \in RowDomain \cup {NoRow}
    /\ emitted \in Seq(RowDomain)
    /\ Len(emitted) <= Len(Inputs)

Init ==
    /\ phase = "ready"
    /\ cursor = 1
    /\ input = NoInput
    /\ row = NoRow
    /\ published = NoRow
    /\ emitted = <<>>

ReceiveInput ==
    /\ phase = "ready"
    /\ cursor <= Len(Inputs)
    /\ phase' = IF Inputs[cursor].absent
                    THEN "received"
                    ELSE IF IsViewResource(Inputs[cursor].resource)
                         /\ Inputs[cursor].source_linked
                         /\ Inputs[cursor].as_of <= Inputs[cursor].section_as_of
                    THEN "received" ELSE "rejected"
    /\ input' = Inputs[cursor]
    /\ row' = NoRow
    /\ published' = NoRow
    /\ UNCHANGED <<cursor, emitted>>

MapInput ==
    /\ phase = "received"
    /\ input \in InputDomain
    /\ phase' = "mapped"
    /\ row' = CsvRow(input)
    /\ UNCHANGED <<cursor, input, published, emitted>>

PublishRow ==
    /\ phase = "mapped"
    /\ row \in RowDomain
    /\ phase' = IF cursor = Len(Inputs) THEN "done" ELSE "ready"
    /\ cursor' = cursor + 1
    /\ published' = row
    /\ emitted' = Append(emitted, row)
    /\ UNCHANGED <<input, row>>

RejectInvalidEvidence ==
    /\ phase = "rejected"
    /\ input \in InputDomain
    /\ (~IsViewResource(input.resource) \/ ~input.source_linked
        \/ input.as_of > input.section_as_of)
    /\ UNCHANGED vars

Terminal ==
    /\ phase \in {"done", "rejected"}
    /\ UNCHANGED vars

Next == ReceiveInput \/ MapInput \/ PublishRow \/ RejectInvalidEvidence \/ Terminal
Spec == Init /\ [][Next]_vars

InputPrefixMatchesEmissions ==
    /\ Len(emitted) = cursor - 1
    /\ \A index \in 1..Len(emitted): emitted[index] = CsvRow(Inputs[index])

NoPartialPublication ==
    (phase \in {"received", "mapped", "rejected"}) => published = NoRow

MappedRowMatchesFullIdentity ==
    row = NoRow \/ (input \in InputDomain
        /\ (input.absent \/ IsViewResource(input.resource))
        /\ row = CsvRow(input))

KnownLifecycleFactsPreserved ==
    row = NoRow \/ (input.state \in States
        => /\ row.resource_id = input.resource.id
           /\ row.state = input.state
           /\ row.observed_at = input.observed_at
           /\ row.coverage = CsvRow(input).coverage)

UnknownNeverMeansDeleted ==
    row = NoRow \/ (input.absent \/ input.state = NoState
        => /\ row.resource_id = input.resource.id
           /\ row.state = NoState
           /\ row.observed_at = (IF input.absent THEN NoTimestamp ELSE input.observed_at)
           /\ row.coverage = "unknown")

CompleteRequiresLinkedFreshEvidence ==
    row = NoRow \/ (row.coverage = "complete" => CompleteEvidence(input))

TimestampAbsencePreservesState ==
    row = NoRow \/ (input.absent \/ input.observed_at = NoTimestamp
        => /\ row.state = IF input.absent THEN NoState ELSE input.state
           /\ row.observed_at = NoTimestamp
           /\ row.coverage = IF input.absent \/ input.state = NoState THEN "unknown"
                             ELSE IF CompleteEvidence(input) THEN "complete" ELSE "partial")

PublishedRowsMatchInputs ==
    published = NoRow \/ (input \in InputDomain /\ published = CsvRow(input))

Safety ==
    /\ TypeOK
    /\ InputPrefixMatchesEmissions
    /\ NoPartialPublication
    /\ MappedRowMatchesFullIdentity
    /\ KnownLifecycleFactsPreserved
    /\ UnknownNeverMeansDeleted
    /\ CompleteRequiresLinkedFreshEvidence
    /\ TimestampAbsencePreservesState
    /\ PublishedRowsMatchInputs

HappyOutcome ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ cursor = 2
    /\ emitted = <<CsvRow(KnownRunning)>>
    /\ published = CsvRow(KnownRunning)

FailureOutcome ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ cursor = 3
    /\ emitted = <<CsvRow(KnownRunning), CsvRow(KnownStoppedWithoutTime)>>
    /\ published = CsvRow(KnownStoppedWithoutTime)
    /\ published.resource_id = "i-1"
    /\ published.state = "stopped"
    /\ published.coverage = "partial"

RecoveryOutcome ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ cursor = 4
    /\ emitted = <<CsvRow(KnownRunning), CsvRow(KnownStoppedWithoutTime), CsvRow(RecoveredRunning)>>
    /\ published = CsvRow(RecoveredRunning)
    /\ published.state = "running"
    /\ published.observed_at = 120
    /\ published.coverage = "complete"

EdgeOutcome ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ cursor = 2
    /\ emitted = <<CsvRow(KnownStoppedWithoutTime)>>
    /\ published = CsvRow(KnownStoppedWithoutTime)
    /\ published.state = "stopped"
    /\ published.observed_at = NoTimestamp
    /\ published.coverage = "partial"

CompleteStateWithoutTimeOutcome ==
    /\ Scenario = "edge-complete-time-absence"
    /\ phase = "done"
    /\ cursor = 2
    /\ emitted = <<CsvRow(KnownStoppedCompleteWithoutTime)>>
    /\ published = CsvRow(KnownStoppedCompleteWithoutTime)
    /\ published.state = "stopped"
    /\ published.observed_at = NoTimestamp
    /\ published.coverage = "complete"

AbsentCompleteStateWithoutTimeOutcome ==
    /\ Scenario = "absent-complete-state-without-time"
    /\ phase = "done"
    /\ cursor = 2
    /\ emitted = <<CsvRow(KnownStoppedCompleteWithoutTime)>>
    /\ published = CsvRow(KnownStoppedCompleteWithoutTime)
    /\ published.state = "stopped"
    /\ published.observed_at = NoTimestamp
    /\ published.coverage = "complete"

UnknownObservationOutcome ==
    /\ Scenario = "unknown"
    /\ phase = "done"
    /\ cursor = 2
    /\ emitted = <<CsvRow(UnknownObservation)>>
    /\ published = CsvRow(UnknownObservation)
    /\ published.resource_id = "i-2"
    /\ published.state = NoState
    /\ published.observed_at = NoTimestamp
    /\ published.coverage = "unknown"

UnknownObservationAtSourceTimeOutcome ==
    /\ Scenario = "unknown-at-source-time"
    /\ phase = "done"
    /\ cursor = 2
    /\ emitted = <<CsvRow(UnknownObservationAtSourceTime)>>
    /\ published = CsvRow(UnknownObservationAtSourceTime)
    /\ published.resource_id = "i-2"
    /\ published.state = NoState
    /\ published.observed_at = 200
    /\ published.coverage = "unknown"

NoObservationOutcome ==
    /\ Scenario = "absent"
    /\ phase = "done"
    /\ cursor = 2
    /\ emitted = <<CsvRow(NoObservation)>>
    /\ published = CsvRow(NoObservation)
    /\ published.resource_id = "i-1"
    /\ published.state = NoState
    /\ published.observed_at = NoTimestamp
    /\ published.coverage = "unknown"

NoObservationAfterSuccessOutcome ==
    /\ Scenario = "absent-after-success"
    /\ phase = "done"
    /\ cursor = 3
    /\ emitted = <<CsvRow(KnownRunning), CsvRow(NoObservation)>>
    /\ published = CsvRow(NoObservation)
    /\ published.resource_id = "i-1"
    /\ published.state = NoState
    /\ published.observed_at = NoTimestamp
    /\ published.coverage = "unknown"

ForeignIdentityRejected ==
    /\ Scenario = "collision"
    /\ phase = "rejected"
    /\ input = ForeignIdentity
    /\ emitted = <<>>
    /\ published = NoRow
    /\ ~IsViewResource(input.resource)

ForeignSourceRejected ==
    /\ Scenario = "foreign"
    /\ phase = "rejected"
    /\ input = ForeignSource
    /\ emitted = <<>>
    /\ published = NoRow

FutureSourceRejected ==
    /\ Scenario = "future-source"
    /\ phase = "rejected"
    /\ input = FutureSource
    /\ emitted = <<>>
    /\ published = NoRow

NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedRecovery == ~RecoveryOutcome
NotReachedEdge == ~EdgeOutcome
NotReachedCompleteStateWithoutTime == ~CompleteStateWithoutTimeOutcome
NotReachedAbsentObservation == ~NoObservationOutcome
NotReachedAbsentAfterSuccess == ~NoObservationAfterSuccessOutcome
NotReachedAbsentCompleteStateWithoutTime == ~AbsentCompleteStateWithoutTimeOutcome
NotReachedUnknownObservation == ~UnknownObservationOutcome
NotReachedUnknownObservationAtSourceTime == ~UnknownObservationAtSourceTimeOutcome
NotReachedForeignIdentityRejected == ~ForeignIdentityRejected
NotReachedForeignSourceRejected == ~ForeignSourceRejected
NotReachedFutureSourceRejected == ~FutureSourceRejected

====
