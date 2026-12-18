---- MODULE AssessmentAis17 ----
EXTENDS Naturals, FiniteSets

CONSTANTS ListingObservedAt, DedicatedObservedAt, ListingCoverage,
          DedicatedCoverage, FailureCoverage, PriorAvailable, DedicatedTags

ResourceIdentity ==
    [account |-> "account-a",
     region |-> "us-east-1",
     kind |-> "instance",
     id |-> "i-001"]

NoListing ==
    [present |-> FALSE,
     resource |-> ResourceIdentity,
     coverage |-> "unobserved",
     source |-> "none",
     tags |-> {},
     authority |-> "none",
     scope |-> "none",
     edge |-> "none",
     retired |-> FALSE,
     durable |-> FALSE,
     sweep |-> 0,
     generation |-> 0,
     observedAt |-> 0]

NoDedicated == NoListing
NoObservation == NoListing

Prior ==
    [present |-> TRUE,
     resource |-> ResourceIdentity,
     coverage |-> "complete",
     source |-> "dedicated",
     tags |-> {"previous"},
     authority |-> "owner",
     scope |-> "public",
     edge |-> "normal",
     retired |-> FALSE,
     durable |-> TRUE,
     sweep |-> 6,
     generation |-> 1,
     observedAt |-> 60]

Listing ==
    [present |-> TRUE,
     resource |-> ResourceIdentity,
     coverage |-> ListingCoverage,
     source |-> "inline",
     tags |-> {"listing"},
     authority |-> "owner",
     scope |-> "public",
     edge |-> "normal",
     retired |-> FALSE,
     durable |-> TRUE,
     sweep |-> 7,
     generation |-> 2,
     observedAt |-> ListingObservedAt]

Dedicated ==
    [present |-> TRUE,
     resource |-> ResourceIdentity,
     coverage |-> DedicatedCoverage,
     source |-> "dedicated",
     tags |-> IF DedicatedCoverage = "complete" THEN DedicatedTags ELSE {},
     authority |-> "owner",
     scope |-> "public",
     edge |-> "normal",
     retired |-> FALSE,
     durable |-> TRUE,
     sweep |-> 8,
     generation |-> 3,
     observedAt |-> DedicatedObservedAt]


FailedDedicated ==
    [present |-> TRUE,
     resource |-> ResourceIdentity,
     coverage |-> FailureCoverage,
     source |-> "dedicated",
     tags |-> {},
     authority |-> "owner",
     scope |-> "public",
     edge |-> "normal",
     retired |-> FALSE,
     durable |-> TRUE,
     sweep |-> 9,
     generation |-> 4,
     observedAt |-> DedicatedObservedAt + 1]

EmptyDedicated ==
    [present |-> TRUE,
     resource |-> ResourceIdentity,
     coverage |-> "complete",
     source |-> "dedicated",
     tags |-> {},
     authority |-> "owner",
     scope |-> "public",
     edge |-> "normal",
     retired |-> FALSE,
     durable |-> TRUE,
     sweep |-> 10,
     generation |-> 5,
     observedAt |-> 103]

NoFailureSignal == NoObservation

SourceRank(source) ==
    IF source = "dedicated" THEN 2
    ELSE IF source = "inline" THEN 1 ELSE 0

Authorized(observation) ==
    /\ observation.present
    /\ observation.resource = ResourceIdentity
    /\ observation.coverage \in {"complete", "partial"}
    /\ observation.source \in {"inline", "dedicated"}
    /\ observation.authority = "owner"
    /\ observation.scope = "public"
    /\ observation.edge = "normal"
    /\ ~observation.retired
    /\ observation.durable

Prefer(candidate, current) ==
    /\ candidate.present
    /\ candidate.resource = current.resource
    /\ candidate.observedAt >= current.observedAt
    /\ SourceRank(candidate.source) > SourceRank(current.source)

Refreshes(candidate, current) ==
    /\ candidate.present
    /\ candidate.resource = current.resource
    /\ candidate.source = "dedicated"
    /\ current.source = "dedicated"
    /\ candidate.observedAt > current.observedAt
VARIABLES step, listing, detail, selected, outcome, returned, published,
          stored, durableSnapshot, failureSignal, restarted, detailsOmitted

vars == <<step, listing, detail, selected, outcome, returned, published,
          stored, durableSnapshot, failureSignal, restarted, detailsOmitted>>

Init ==
    /\ step = 0
    /\ listing = NoListing
    /\ detail = NoDedicated
    /\ selected = NoObservation
    /\ outcome = "idle"
    /\ returned = NoObservation
    /\ published = FALSE
    /\ stored = IF PriorAvailable THEN Prior ELSE NoListing
    /\ durableSnapshot = IF PriorAvailable THEN Prior ELSE NoListing
    /\ failureSignal = NoFailureSignal
    /\ restarted = FALSE
    /\ detailsOmitted = FALSE

ObserveListing ==
    /\ step = 0
    /\ Authorized(Listing)
    /\ listing' = Listing
    /\ selected' = Listing
    /\ outcome' = "collecting"
    /\ published' = FALSE
    /\ step' = 1
    /\ UNCHANGED <<detail, returned, stored, durableSnapshot, failureSignal,
                    restarted, detailsOmitted>>

RequestDedicatedDetails ==
    /\ step = 1
    /\ ~detailsOmitted
    /\ detail' = NoDedicated
    /\ step' = 2
    /\ UNCHANGED <<listing, selected, outcome, returned, published, stored,
                    durableSnapshot, failureSignal, restarted, detailsOmitted>>

OmitDedicatedDetails ==
    /\ step = 1
    /\ detail' = NoDedicated
    /\ detailsOmitted' = TRUE
    /\ step' = 2
    /\ UNCHANGED <<listing, selected, outcome, returned, published, stored,
                    durableSnapshot, failureSignal, restarted>>

FinishWithListing ==
    /\ step = 2
    /\ detailsOmitted \/ DedicatedObservedAt < ListingObservedAt
    /\ detail' = IF detailsOmitted THEN NoDedicated ELSE Dedicated
    /\ listing = Listing
    /\ selected = Listing
    /\ returned' = Listing
    /\ published' = (listing.coverage = "complete")
    /\ outcome' = IF published' THEN "complete" ELSE "failed"
    /\ stored' = IF published' THEN listing ELSE stored
    /\ durableSnapshot' = stored'
    /\ failureSignal' = IF published' THEN NoFailureSignal ELSE listing
    /\ step' = 9
    /\ UNCHANGED <<listing, selected, restarted, detailsOmitted>>

ObserveDedicated ==
    /\ step = 2
    /\ ~detailsOmitted
    /\ Prefer(Dedicated, selected)
    /\ detail' = Dedicated
    /\ selected' = Dedicated
    /\ failureSignal' = IF DedicatedCoverage \in {"failed", "unobserved"}
                         \/ (DedicatedCoverage = "partial" /\ ListingCoverage # "complete")
                         THEN Dedicated ELSE failureSignal
    /\ outcome' = "collecting"
    /\ returned' = NoObservation
    /\ published' = FALSE
    /\ step' = 3
    /\ UNCHANGED <<listing, stored, durableSnapshot, restarted, detailsOmitted>>

PublishDedicated ==
    /\ step = 3
    /\ selected = Dedicated
    /\ detail = Dedicated
    /\ Authorized(selected)
    /\ selected.coverage = "complete"
    /\ detail.coverage = "complete"
    /\ stored' = selected
    /\ durableSnapshot' = selected
    /\ returned' = selected
    /\ outcome' = "complete"
    /\ published' = TRUE
    /\ step' = 4
    /\ UNCHANGED <<listing, detail, selected, failureSignal, restarted,
                    detailsOmitted>>

PreservePartial ==
    /\ step = 3
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ Authorized(Dedicated)
    /\ selected.coverage = "partial"
    /\ Authorized(listing)
    /\ listing.coverage = "complete"
    /\ returned' = listing
    /\ outcome' = "preserved"
    /\ published' = FALSE
    /\ step' = 8
    /\ UNCHANGED <<listing, detail, selected, stored, durableSnapshot,
                    failureSignal, restarted, detailsOmitted>>

RejectDenied ==
    /\ step = 3
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ DedicatedCoverage \in {"failed", "unobserved"}
    /\ ~Authorized(Dedicated)
    /\ outcome' = "failed"
    /\ returned' = Dedicated
    /\ published' = FALSE
    /\ step' = 5
    /\ UNCHANGED <<listing, detail, selected, stored, durableSnapshot,
                    failureSignal, restarted, detailsOmitted>>

RejectIncompletePartial ==
    /\ step = 3
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ DedicatedCoverage = "partial"
    /\ ListingCoverage # "complete"
    /\ outcome' = "failed"
    /\ returned' = Dedicated
    /\ published' = FALSE
    /\ step' = 5
    /\ UNCHANGED <<listing, detail, selected, stored, durableSnapshot,
                    failureSignal, restarted, detailsOmitted>>

ObserveFailureCandidate ==
    /\ step = 4
    /\ Refreshes(FailedDedicated, selected)
    /\ detail' = FailedDedicated
    /\ selected' = FailedDedicated
    /\ failureSignal' = FailedDedicated
    /\ outcome' = "collecting"
    /\ returned' = NoObservation
    /\ published' = FALSE
    /\ step' = 10
    /\ UNCHANGED <<listing, stored, durableSnapshot, restarted, detailsOmitted>>

RejectObservedFailure ==
    /\ step = 10
    /\ detail = FailedDedicated
    /\ selected = FailedDedicated
    /\ FailureCoverage \in {"failed", "unobserved"}
    /\ ~Authorized(FailedDedicated)
    /\ outcome' = "failed"
    /\ returned' = FailedDedicated
    /\ published' = FALSE
    /\ step' = 5
    /\ UNCHANGED <<listing, detail, selected, stored, durableSnapshot,
                    failureSignal, restarted, detailsOmitted>>

PublishCompleteEmpty ==
    /\ step = 5
    /\ failureSignal # NoFailureSignal
    /\ EmptyDedicated.observedAt >= failureSignal.observedAt
    /\ Authorized(EmptyDedicated)
    /\ detail' = EmptyDedicated
    /\ selected' = EmptyDedicated
    /\ returned' = EmptyDedicated
    /\ stored' = EmptyDedicated
    /\ durableSnapshot' = EmptyDedicated
    /\ outcome' = "complete"
    /\ published' = TRUE
    /\ step' = 6
    /\ UNCHANGED <<listing, failureSignal, restarted, detailsOmitted>>

Restart ==
    /\ step = 6
    /\ durableSnapshot = EmptyDedicated
    /\ stored' = durableSnapshot
    /\ selected' = durableSnapshot
    /\ returned' = durableSnapshot
    /\ restarted' = TRUE
    /\ step' = 7
    /\ UNCHANGED <<listing, detail, outcome, published, durableSnapshot,
                    failureSignal, detailsOmitted>>

Terminal ==
    /\ step = 7
    /\ UNCHANGED vars

TerminalFailure ==
    /\ step = 5
    /\ UNCHANGED vars

TerminalPartial ==
    /\ step = 8
    /\ UNCHANGED vars

TerminalOmission ==
    /\ step = 9
    /\ UNCHANGED vars

Next ==
    \/ ObserveListing
    \/ RequestDedicatedDetails
    \/ OmitDedicatedDetails
    \/ FinishWithListing
    \/ ObserveDedicated
    \/ PublishDedicated
    \/ PreservePartial
    \/ RejectDenied
    \/ RejectIncompletePartial
    \/ ObserveFailureCandidate
    \/ RejectObservedFailure
    \/ PublishCompleteEmpty
    \/ Restart
    \/ Terminal
    \/ TerminalFailure
    \/ TerminalPartial
    \/ TerminalOmission

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ step \in 0..10
    /\ listing \in {NoListing, Listing}
    /\ detail \in {NoDedicated, Dedicated, FailedDedicated, EmptyDedicated}
    /\ selected \in {NoObservation, Listing, Dedicated, FailedDedicated, EmptyDedicated}
    /\ outcome \in {"idle", "collecting", "complete", "failed", "preserved"}
    /\ returned \in {NoObservation, Listing, Dedicated, FailedDedicated, EmptyDedicated}
    /\ published \in BOOLEAN
    /\ stored \in {NoListing, Prior, Listing, Dedicated, EmptyDedicated}
    /\ durableSnapshot \in {NoListing, Prior, Listing, Dedicated, EmptyDedicated}
    /\ failureSignal \in {NoFailureSignal, Listing, Dedicated, FailedDedicated}
    /\ restarted \in BOOLEAN
    /\ detailsOmitted \in BOOLEAN

ResourceIdentityPreserved ==
    /\ listing.resource = ResourceIdentity
    /\ detail.resource = ResourceIdentity
    /\ selected.resource = ResourceIdentity
    /\ returned.resource = ResourceIdentity
    /\ stored.resource = ResourceIdentity
    /\ durableSnapshot.resource = ResourceIdentity
    /\ (failureSignal # NoFailureSignal =>
         failureSignal.resource = ResourceIdentity)

OmissionDoesNotMeanEmpty ==
    /\ (detailsOmitted => detail = NoDedicated)
    /\ (step = 2 /\ detailsOmitted =>
         /\ selected = Listing
         /\ detail = NoDedicated
         /\ selected.tags = listing.tags
         /\ selected.coverage = listing.coverage)

DedicatedSupersedesListing ==
    /\ (selected = Dedicated =>
         /\ listing = Listing
         /\ detail = Dedicated
         /\ selected.source = "dedicated"
         /\ SourceRank(selected.source) > SourceRank(listing.source)
         /\ selected.observedAt >= listing.observedAt
         /\ selected.sweep # listing.sweep
         /\ selected.tags = detail.tags
         /\ selected.coverage = detail.coverage)
    /\ (selected = FailedDedicated =>
         /\ detail = FailedDedicated
         /\ selected.source = "dedicated"
         /\ selected.observedAt >= listing.observedAt
         /\ SourceRank(selected.source) > SourceRank(listing.source))
    /\ (selected = EmptyDedicated =>
         /\ detail = EmptyDedicated
         /\ selected.source = "dedicated"
         /\ selected.resource = listing.resource)

ValidPublicationOnly ==
    /\ (published =>
         /\ outcome = "complete"
         /\ Authorized(selected)
         /\ selected.coverage = "complete"
         /\ returned = selected
         /\ stored = selected
         /\ durableSnapshot = stored)
    /\ (outcome = "failed" => ~published)

DenialPreservesFailure ==
    outcome = "failed" =>
        /\ failureSignal = selected
        /\ selected = (IF step = 9 THEN listing ELSE detail)
        /\ failureSignal.coverage \in {"failed", "unobserved", "partial"}
        /\ failureSignal.resource = ResourceIdentity
        /\ returned = failureSignal
        /\ durableSnapshot = stored
        /\ ~published

FailureSignalSurvivesRecovery ==
    failureSignal # NoFailureSignal =>
        /\ failureSignal.coverage \in {"failed", "unobserved", "partial"}
        /\ failureSignal.resource = ResourceIdentity
        /\ (step = 5 => returned = failureSignal)
        /\ (step \in {5, 6, 7} => failureSignal # NoFailureSignal)

FreshFailureCandidateSelected ==
    step = 10 =>
        /\ detail = FailedDedicated
        /\ selected = FailedDedicated
        /\ failureSignal = FailedDedicated
        /\ selected.source = "dedicated"
        /\ selected.observedAt > stored.observedAt
        /\ returned = NoObservation
        /\ ~published

FailurePrecedesRecovery ==
    (step = 5 /\ selected = FailedDedicated) =>
        /\ outcome = "failed"
        /\ failureSignal = FailedDedicated
        /\ detail = FailedDedicated
        /\ returned = FailedDedicated
        /\ stored = Dedicated
        /\ durableSnapshot = Dedicated
        /\ ~published

FailedEvidenceNeverPublishes ==
    (outcome = "failed" =>
        /\ failureSignal = selected
        /\ returned = selected
        /\ ~published)
    /\ (((selected = Dedicated /\ DedicatedCoverage \in {"failed", "unobserved"})
         \/ (selected = Dedicated /\ DedicatedCoverage = "partial" /\ ListingCoverage # "complete")
         \/ selected = FailedDedicated) => ~published)

NoPartialPublication ==
    published =>
        /\ selected.coverage = "complete"
        /\ (selected.source = "dedicated" => detail.coverage = "complete")
        /\ returned.coverage = "complete"

PartialEvidencePreserved ==
    outcome = "preserved" =>
        /\ detail = Dedicated
        /\ detail.coverage = "partial"
        /\ selected = Dedicated
        /\ returned = Listing
        /\ returned.coverage = "complete"
        /\ ~published
        /\ stored = IF PriorAvailable THEN Prior ELSE NoListing
        /\ durableSnapshot = stored

NoCompleteFallbackPartialRejection ==
    (step = 5 /\ detail = Dedicated /\ detail.coverage = "partial" /\ ListingCoverage # "complete") =>
        /\ outcome = "failed"
        /\ failureSignal = Dedicated
        /\ selected = Dedicated
        /\ returned = Dedicated
        /\ stored = IF PriorAvailable THEN Prior ELSE NoListing
        /\ durableSnapshot = stored
        /\ ~published

CompleteEmptyClearsPrior ==
    step \in {6, 7} =>
        /\ detail = EmptyDedicated
        /\ selected = EmptyDedicated
        /\ selected.coverage = "complete"
        /\ selected.tags = {}
        /\ returned = EmptyDedicated
        /\ stored = EmptyDedicated
        /\ stored.tags = {}
        /\ listing.tags = {"listing"}

DurabilityAndRestartParity ==
    /\ (published => stored = durableSnapshot)
    /\ (restarted =>
         /\ stored = durableSnapshot
         /\ stored = EmptyDedicated
         /\ stored.resource = ResourceIdentity
         /\ stored.coverage = durableSnapshot.coverage
         /\ stored.source = durableSnapshot.source
         /\ stored.tags = durableSnapshot.tags
         /\ stored.authority = durableSnapshot.authority
         /\ stored.scope = durableSnapshot.scope
         /\ stored.edge = durableSnapshot.edge
         /\ stored.retired = durableSnapshot.retired
         /\ stored.durable = durableSnapshot.durable
         /\ stored.generation = durableSnapshot.generation
         /\ stored.observedAt = durableSnapshot.observedAt)

ListingFallback ==
    step = 9 =>
        /\ IF detailsOmitted THEN detail = NoDedicated
           ELSE detail = Dedicated /\ detail.observedAt < listing.observedAt
        /\ selected = Listing
        /\ returned = Listing
        /\ published = (ListingCoverage = "complete")
        /\ outcome = (IF published THEN "complete" ELSE "failed")
        /\ stored = (IF published THEN Listing ELSE IF PriorAvailable THEN Prior ELSE NoListing)
        /\ durableSnapshot = stored

PartialPreservationOutcome ==
    /\ step = 8
    /\ outcome = "preserved"
    /\ detail = Dedicated
    /\ detail.coverage = "partial"
    /\ selected = Dedicated
    /\ returned = Listing
    /\ returned.coverage = "complete"
    /\ ~published
    /\ stored = IF PriorAvailable THEN Prior ELSE NoListing
    /\ durableSnapshot = stored

HappyOutcome ==
    /\ step = 4
    /\ published
    /\ outcome = "complete"
    /\ listing = Listing
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ returned = Dedicated
    /\ stored = Dedicated
    /\ stored.tags = DedicatedTags

FailureOutcome ==
    /\ step = 5
    /\ ~published
    /\ outcome = "failed"
    /\ detail = selected
    /\ detail.coverage \in {"failed", "unobserved", "partial"}
    /\ failureSignal = detail
    /\ returned = detail
    /\ durableSnapshot = stored

EdgeOutcome ==
    /\ step = 7
    /\ restarted
    /\ published
    /\ outcome = "complete"
    /\ detail = EmptyDedicated
    /\ selected = EmptyDedicated
    /\ selected.tags = {}
    /\ returned = EmptyDedicated
    /\ stored = EmptyDedicated
    /\ durableSnapshot = EmptyDedicated
    /\ stored = durableSnapshot
    /\ failureSignal # NoFailureSignal

OmissionOutcome ==
    /\ step = 9
    /\ outcome = "complete"
    /\ detailsOmitted
    /\ detail = NoDedicated
    /\ selected = Listing
    /\ returned = Listing
    /\ published
    /\ stored = Listing

OmissionWitness == OmissionOutcome
FreshFailureWitness ==
    /\ step = 5
    /\ FailureOutcome
    /\ selected = FailedDedicated

PartialPreservationWitness == PartialPreservationOutcome

PartialWithoutPriorOutcome ==
    /\ step = 5
    /\ ~PriorAvailable
    /\ ListingCoverage # "complete"
    /\ detail = Dedicated
    /\ detail.coverage = "partial"
    /\ outcome = "failed"
    /\ failureSignal = Dedicated
    /\ selected = Dedicated
    /\ returned = Dedicated
    /\ ~published
    /\ stored = NoListing
    /\ durableSnapshot = NoListing

PartialWithoutPriorWitness == PartialWithoutPriorOutcome
HappyWitness == HappyOutcome
FailureWitness == FailureOutcome
EdgeWitness == EdgeOutcome

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedPartialPreservation == ~PartialPreservationWitness
NotReachedEqualTags == ~(HappyWitness /\ selected.tags = listing.tags /\ stored.source = "dedicated")
NotReachedUnobserved == ~(FailureWitness /\ selected = Dedicated /\ selected.coverage = "unobserved")
NotReachedStale == ~(step = 9 /\ ~detailsOmitted /\ published /\ stored = Listing)
NotReachedOmittedPartial == ~(step = 9 /\ detailsOmitted /\ outcome = "failed" /\ selected.coverage = "partial")
NotReachedPartialWithoutPrior == ~PartialWithoutPriorWitness
NotReachedFreshFailure == ~FreshFailureWitness
NotReachedOmissionWitness == ~OmissionWitness

Safety ==
    /\ TypeOK
    /\ ResourceIdentityPreserved
    /\ OmissionDoesNotMeanEmpty
    /\ DedicatedSupersedesListing
    /\ ValidPublicationOnly
    /\ DenialPreservesFailure
    /\ FailureSignalSurvivesRecovery
    /\ FreshFailureCandidateSelected
    /\ FailurePrecedesRecovery
    /\ FailedEvidenceNeverPublishes
    /\ NoPartialPublication
    /\ PartialEvidencePreserved
    /\ NoCompleteFallbackPartialRejection
    /\ CompleteEmptyClearsPrior
    /\ DurabilityAndRestartParity
    /\ ListingFallback
====
