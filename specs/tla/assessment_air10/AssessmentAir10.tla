---- MODULE AssessmentAir10 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario

VARIABLES scenario, phase, inputs, rows, published, history
vars == <<scenario, phase, inputs, rows, published, history>>

Scenarios == {"happy", "failure", "edge"}
Phases == {"ready", "accepted", "repeated", "adverse", "edgePublished", "recovered"}
Identity == {"account-A", "account-B", "region-A", "region-B", "kind-A", "kind-B", "id-A", "id-B"}
Owners == {"owner-A", "owner-B", "owner-C", ""}
Coverage == {"complete", "partial", "unknown", "unavailable"}
Status == {"resolved", "withheld", "unverified", "unresolved", "unknown"}
ResourceIdentity == [account : Identity, region : Identity, kind : Identity, id : Identity]
OutputIds == {"id-A", "id-B", ""}
OwnershipInputDomain == [resource : ResourceIdentity, known : BOOLEAN, assigned : BOOLEAN, owner : Owners, coverage : Coverage, exposure : BOOLEAN, identityVisible : BOOLEAN]
OwnershipRowDomain == [resource : ResourceIdentity, resource_id : OutputIds, owner : Owners, coverage : Coverage, status : Status]

ResourceA == [account |-> "account-A", region |-> "region-A", kind |-> "kind-A", id |-> "id-A"]
ResourceB == [account |-> "account-B", region |-> "region-B", kind |-> "kind-B", id |-> "id-B"]

CoverageVerified(coverage) == coverage \in {"complete", "partial"}
OwnerVisible(input) == input.known /\ input.assigned /\ input.identityVisible /\ CoverageVerified(input.coverage) /\ input.exposure /\ input.owner # ""
OwnerResolution(input) ==
  IF ~input.known THEN "unknown"
  ELSE IF ~input.assigned THEN "unresolved"
  ELSE IF ~CoverageVerified(input.coverage) THEN "unverified"
  ELSE IF OwnerVisible(input) THEN "resolved"
  ELSE "withheld"
RenderOwnershipRow(input) ==
  [resource |-> input.resource,
   resource_id |-> IF input.identityVisible THEN input.resource.id ELSE "",
   owner |-> IF OwnerVisible(input) THEN input.owner ELSE "",
   coverage |-> input.coverage,
   status |-> OwnerResolution(input)]
RenderOwnershipRows(rowsToRender) == [i \in 1..Len(rowsToRender) |-> RenderOwnershipRow(rowsToRender[i])]

AcceptedInputs == <<
  [resource |-> ResourceA, known |-> TRUE, assigned |-> TRUE, owner |-> "owner-A", coverage |-> "complete", exposure |-> TRUE, identityVisible |-> TRUE]
>>
AdverseInputs == <<
  [resource |-> ResourceA, known |-> TRUE, assigned |-> TRUE, owner |-> "owner-A", coverage |-> "complete", exposure |-> FALSE, identityVisible |-> TRUE],
  [resource |-> ResourceA, known |-> TRUE, assigned |-> FALSE, owner |-> "", coverage |-> "complete", exposure |-> TRUE, identityVisible |-> TRUE],
  [resource |-> ResourceA, known |-> TRUE, assigned |-> TRUE, owner |-> "owner-A", coverage |-> "unknown", exposure |-> TRUE, identityVisible |-> TRUE],
  [resource |-> ResourceA, known |-> FALSE, assigned |-> TRUE, owner |-> "owner-A", coverage |-> "unknown", exposure |-> TRUE, identityVisible |-> FALSE],
  [resource |-> ResourceA, known |-> TRUE, assigned |-> TRUE, owner |-> "owner-A", coverage |-> "complete", exposure |-> TRUE, identityVisible |-> FALSE],
  [resource |-> ResourceB, known |-> TRUE, assigned |-> TRUE, owner |-> "owner-B", coverage |-> "complete", exposure |-> TRUE, identityVisible |-> FALSE]
>>
EdgeInputs == <<
  [resource |-> ResourceB, known |-> TRUE, assigned |-> FALSE, owner |-> "", coverage |-> "complete", exposure |-> TRUE, identityVisible |-> TRUE],
  [resource |-> ResourceB, known |-> TRUE, assigned |-> TRUE, owner |-> "owner-A", coverage |-> "complete", exposure |-> TRUE, identityVisible |-> TRUE],
  [resource |-> ResourceB, known |-> TRUE, assigned |-> TRUE, owner |-> "owner-B", coverage |-> "complete", exposure |-> TRUE, identityVisible |-> TRUE],
  [resource |-> ResourceA, known |-> TRUE, assigned |-> TRUE, owner |-> "owner-A", coverage |-> "partial", exposure |-> TRUE, identityVisible |-> TRUE]
>>

ResolvedA == RenderOwnershipRow(AcceptedInputs[1])
WithheldA == RenderOwnershipRow(AdverseInputs[1])
UnresolvedA == RenderOwnershipRow(AdverseInputs[2])
UnknownA == RenderOwnershipRow(AdverseInputs[4])
ResolvedB1 == RenderOwnershipRow(EdgeInputs[2])
ResolvedB2 == RenderOwnershipRow(EdgeInputs[3])
AcceptedRows == RenderOwnershipRows(AcceptedInputs)
AdverseRows == RenderOwnershipRows(AdverseInputs)
EdgeRows == RenderOwnershipRows(EdgeInputs)

NoInputs == <<>>
NoRows == <<>>
NoResult == <<>>

ReachableUnknownEmission ==
  /\ scenario = "failure"
  /\ phase = "adverse"
  /\ inputs = AdverseInputs
  /\ published = RenderOwnershipRows(inputs)
  /\ \E j \in 1..Len(published):
      published[j] = RenderOwnershipRow(AdverseInputs[4])
        /\ published[j].status = "unknown"
        /\ published[j].owner = ""
        /\ published[j].coverage = "unknown"

ReachableIdentityWithheld ==
  /\ scenario = "failure"
  /\ phase = "adverse"
  /\ inputs = AdverseInputs
  /\ published = RenderOwnershipRows(inputs)
  /\ published[5].resource # published[6].resource
  /\ published[5].resource_id = ""
  /\ published[6].resource_id = ""
  /\ published[5].owner = ""
  /\ published[6].owner = ""
  /\ published[5].status = "withheld"
  /\ published[6].status = "withheld"
  /\ AdverseInputs[5].owner # AdverseInputs[6].owner

TypeOK ==
  /\ scenario \in Scenarios
  /\ phase \in Phases
  /\ inputs \in Seq(OwnershipInputDomain)
  /\ Len(inputs) <= 6
  /\ rows \in Seq(OwnershipRowDomain)
  /\ Len(rows) <= 6
  /\ published \in {NoResult, AcceptedRows, AdverseRows, EdgeRows}
  /\ Len(AdverseInputs) <= 6
  /\ history \in Seq({AcceptedRows, AdverseRows, EdgeRows})
  /\ Len(history) <= 3

Init ==
  /\ Scenario \in Scenarios
  /\ scenario = Scenario
  /\ phase = "ready"
  /\ inputs = NoInputs
  /\ rows = NoRows
  /\ published = NoResult
  /\ history = <<>>

ReceiveAccepted ==
  /\ phase = "ready"
  /\ scenario \in {"happy", "failure"}
  /\ phase' = "accepted"
  /\ inputs' = AcceptedInputs
  /\ rows' = RenderOwnershipRows(AcceptedInputs)
  /\ published' = RenderOwnershipRows(AcceptedInputs)
  /\ history' = <<RenderOwnershipRows(AcceptedInputs)>>
  /\ UNCHANGED scenario

RepeatAccepted ==
  /\ phase = "accepted"
  /\ scenario = "happy"
  /\ phase' = "repeated"
  /\ inputs' = AcceptedInputs
  /\ rows' = RenderOwnershipRows(AcceptedInputs)
  /\ published' = RenderOwnershipRows(AcceptedInputs)
  /\ history' = Append(history, RenderOwnershipRows(AcceptedInputs))
  /\ UNCHANGED scenario

PublishRecovery ==
  /\ phase = "adverse"
  /\ scenario = "failure"
  /\ phase' = "recovered"
  /\ inputs' = AcceptedInputs
  /\ rows' = RenderOwnershipRows(AcceptedInputs)
  /\ published' = RenderOwnershipRows(AcceptedInputs)
  /\ history' = Append(history, RenderOwnershipRows(AcceptedInputs))
  /\ UNCHANGED scenario

PublishAdverse ==
  /\ phase = "accepted"
  /\ scenario = "failure"
  /\ phase' = "adverse"
  /\ inputs' = AdverseInputs
  /\ rows' = RenderOwnershipRows(AdverseInputs)
  /\ published' = RenderOwnershipRows(AdverseInputs)
  /\ history' = Append(history, RenderOwnershipRows(AdverseInputs))
  /\ UNCHANGED scenario

PublishEdge ==
  /\ phase = "ready"
  /\ scenario = "edge"
  /\ phase' = "edgePublished"
  /\ inputs' = EdgeInputs
  /\ rows' = RenderOwnershipRows(EdgeInputs)
  /\ published' = RenderOwnershipRows(EdgeInputs)
  /\ history' = <<RenderOwnershipRows(EdgeInputs)>>
  /\ UNCHANGED scenario

Terminal ==
  /\ phase \in {"repeated", "adverse", "edgePublished", "recovered"}
  /\ UNCHANGED vars

Next == ReceiveAccepted \/ RepeatAccepted \/ PublishAdverse \/ PublishRecovery \/ PublishEdge \/ Terminal
Spec == Init /\ [][Next]_vars

NoLeakAndFaithful ==
  /\ (published = NoResult \/ published \in {AcceptedRows, AdverseRows, EdgeRows})
  /\ (published # NoResult => rows = published)
  /\ (published # NoResult => rows = RenderOwnershipRows(inputs))

DistinctAssignmentsPreserved ==
  /\ Len(EdgeRows) = 4
  /\ EdgeRows[2].resource = EdgeRows[3].resource
  /\ EdgeRows[2].owner = "owner-A"
  /\ EdgeRows[3].owner = "owner-B"
  /\ EdgeRows[2] # EdgeRows[3]
  /\ EdgeRows[1].status = "unresolved"
  /\ EdgeRows[1].owner = ""
  /\ EdgeRows[4].status = "resolved"
  /\ EdgeRows[4].coverage = "partial"

ReachableUnverifiedOwner ==
  (scenario = "failure" /\ phase = "adverse")
    => ReachableUnknownEmission

ReachableRedactedIdentityOwner ==
  (scenario = "failure" /\ phase = "adverse")
    => ReachableIdentityWithheld

ResolutionSeparateFromVisibility ==
  /\ WithheldA.status = "withheld"
  /\ WithheldA.owner = ""
  /\ UnknownA.status = "unknown"
  /\ UnknownA.coverage = "unknown"
  /\ UnresolvedA.status = "unresolved"
  /\ UnresolvedA.owner = ""
  /\ WithheldA # UnresolvedA
  /\ UnknownA # UnresolvedA

CoverageNotInferredFromOwner ==
  /\ ResolvedA.coverage = "complete"
  /\ WithheldA.coverage = "complete"
  /\ UnknownA.coverage = "unknown"

Safety == NoLeakAndFaithful /\ DistinctAssignmentsPreserved /\ ResolutionSeparateFromVisibility /\ ReachableUnverifiedOwner /\ ReachableRedactedIdentityOwner /\ CoverageNotInferredFromOwner

HappyOutcome == /\ scenario = "happy" /\ phase = "repeated" /\ published = AcceptedRows /\ Len(history) = 2
FailureOutcome == /\ scenario = "failure" /\ phase = "adverse" /\ published = AdverseRows /\ Len(history) = 2 /\ (\E j \in 1..Len(AdverseRows): AdverseRows[j] = UnresolvedA) /\ (\E j \in 1..Len(published): published[j].status = "unknown" /\ published[j].coverage = "unknown") /\ ReachableIdentityWithheld
RecoveryOutcome == /\ scenario = "failure" /\ phase = "recovered" /\ published = AcceptedRows /\ Len(history) = 3
EdgeOutcome == /\ scenario = "edge" /\ phase = "edgePublished" /\ published = EdgeRows /\ Len(history) = 1 /\ (\E j \in 1..Len(published): published[j].owner = "owner-A" /\ published[j].resource = ResourceB) /\ (\E j \in 1..Len(published): published[j].owner = "owner-B" /\ published[j].resource = ResourceB)
NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEdge == ~EdgeOutcome
NotReachedRecovery == ~RecoveryOutcome

====
