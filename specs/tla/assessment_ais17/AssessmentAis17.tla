---- MODULE AssessmentAis17 ----
EXTENDS Naturals, FiniteSets

CONSTANTS ListingObservedAt, DedicatedObservedAt, ListingPageAt, DedicatedPageAt, ListingCoverage,
          DedicatedCoverage, FailureCoverage, PriorAvailable, DedicatedTags,
          FailedTags, TagResourceMismatch, EvidenceFault,
          DedicatedEnvelopeResource, DedicatedAuthority, DedicatedScope,
          DedicatedEdge, DedicatedRetired, DedicatedDurable, DedicatedSweep

ResourceIdentity ==
    [account |-> "account-a", region |-> "us-east-1",
     kind |-> "instance", id |-> "i-001"]

ForeignResourceIdentity ==
    [account |-> "account-b", region |-> "us-east-1",
     kind |-> "instance", id |-> "i-001"]

NoListing ==
    [present |-> FALSE, resource |-> ResourceIdentity,
     coverage |-> "unobserved", source |-> "none", tags |-> {},
     sweep |-> 0, generation |-> 0, observedAt |-> 0, pageAt |-> 0]
NoDedicated == NoListing
NoObservation == NoListing

Prior ==
    [present |-> TRUE, resource |-> ResourceIdentity,
     coverage |-> "complete", source |-> "dedicated", tags |-> {"previous"},
     sweep |-> 6, generation |-> 1, observedAt |-> 60, pageAt |-> 60]

Listing ==
    [present |-> TRUE, resource |-> ResourceIdentity,
     coverage |-> ListingCoverage, source |-> "inline", tags |-> {"listing"},
     sweep |-> 7, generation |-> 2, observedAt |-> ListingObservedAt,
     selectedAt |-> ListingObservedAt, pageAt |-> ListingPageAt]

Dedicated ==
    [present |-> TRUE,
     resource |-> IF TagResourceMismatch
                  THEN ForeignResourceIdentity ELSE ResourceIdentity,
     coverage |-> DedicatedCoverage, source |-> "dedicated",
     tags |-> IF DedicatedCoverage \in {"failed", "unobserved"}
             THEN FailedTags ELSE DedicatedTags,
     sweep |-> DedicatedSweep, generation |-> 3, observedAt |-> DedicatedObservedAt,
     selectedAt |-> DedicatedObservedAt, pageAt |-> DedicatedPageAt]

EmptyDedicated == [Dedicated EXCEPT !.tags = {}]

DedicatedObservation ==
    IF DedicatedCoverage = "complete" /\ DedicatedTags = {}
    THEN EmptyDedicated ELSE Dedicated

FailedDedicated ==
    [present |-> TRUE, resource |-> ResourceIdentity,
     coverage |-> FailureCoverage, source |-> "dedicated", tags |-> FailedTags,
     sweep |-> 9, generation |-> 4, observedAt |-> DedicatedObservedAt + 1,
     pageAt |-> DedicatedPageAt]


EvidenceStatus == {"valid", "foreign-resource", "foreign-authority",
                   "private-scope", "cross-scope-edge", "retired", "non-durable"}

NoFailureSignal == NoObservation

NoEnvelope ==
    [present |-> FALSE, resource |-> ResourceIdentity, authority |-> "none",
     scope |-> "none", edge |-> "none", retired |-> FALSE, durable |-> FALSE,
     fault |-> "none"]

SnapshotEnvelope ==
    [present |-> TRUE, resource |-> ResourceIdentity, authority |-> "owner",
     scope |-> "public", edge |-> "normal", retired |-> FALSE, durable |-> TRUE,
     fault |-> "valid"]

DedicatedEnvelope ==
    [present |-> TRUE,
     resource |-> IF DedicatedEnvelopeResource = "foreign"
                  THEN ForeignResourceIdentity ELSE ResourceIdentity,
     authority |-> DedicatedAuthority,
     scope |-> DedicatedScope,
     edge |-> DedicatedEdge,
     retired |-> DedicatedRetired,
     durable |-> DedicatedDurable,
     fault |-> EvidenceFault]

ASSUME DedicatedTags \subseteq {"dedicated", "listing"}
ASSUME ListingCoverage \in {"complete", "partial", "failed", "unobserved"}
ASSUME DedicatedCoverage \in {"complete", "partial", "failed", "unobserved"}
ASSUME FailureCoverage \in {"failed", "unobserved"}
ASSUME DedicatedSweep \in {6, 7, 8}
ASSUME FailedTags \subseteq {"team-retained", "failed-only-retained"}
ASSUME ListingObservedAt \in 100..101
ASSUME ListingPageAt \in 99..101
ASSUME DedicatedObservedAt \in 99..103
ASSUME DedicatedPageAt \in 99..101
ASSUME TagResourceMismatch \in BOOLEAN
ASSUME EvidenceFault \in EvidenceStatus

EnvelopeAdmitted(envelope) ==
    /\ envelope.present
    /\ envelope.resource = ResourceIdentity
    /\ envelope.authority = "owner"
    /\ envelope.scope = "public"
    /\ envelope.edge = "normal"
    /\ ~envelope.retired
    /\ envelope.durable

EvidenceRejected(envelope) ==
    /\ envelope.present
    /\ ~EnvelopeAdmitted(envelope)

EnvelopeFieldsValid ==
    /\ DedicatedAuthority \in {"owner", "foreign"}
    /\ DedicatedScope \in {"public", "private"}
    /\ DedicatedEdge \in {"normal", "cross-scope"}
    /\ DedicatedRetired \in BOOLEAN
    /\ DedicatedDurable \in BOOLEAN
    /\ DedicatedEnvelopeResource \in {"same", "foreign"}
    /\ (EvidenceFault = "valid" =>
         /\ DedicatedEnvelopeResource = "same"
         /\ DedicatedAuthority = "owner"
         /\ DedicatedScope = "public"
         /\ DedicatedEdge = "normal"
         /\ ~DedicatedRetired
         /\ DedicatedDurable)
    /\ (EvidenceFault = "foreign-resource" =>
         /\ DedicatedEnvelopeResource = "foreign"
         /\ DedicatedAuthority = "owner"
         /\ DedicatedScope = "public"
         /\ DedicatedEdge = "normal"
         /\ ~DedicatedRetired
         /\ DedicatedDurable)
    /\ (EvidenceFault = "foreign-authority" =>
         /\ DedicatedEnvelopeResource = "same"
         /\ DedicatedAuthority = "foreign"
         /\ DedicatedScope = "public"
         /\ DedicatedEdge = "normal"
         /\ ~DedicatedRetired
         /\ DedicatedDurable)
    /\ (EvidenceFault = "private-scope" =>
         /\ DedicatedEnvelopeResource = "same"
         /\ DedicatedAuthority = "owner"
         /\ DedicatedScope = "private"
         /\ DedicatedEdge = "normal"
         /\ ~DedicatedRetired
         /\ DedicatedDurable)
    /\ (EvidenceFault = "cross-scope-edge" =>
         /\ DedicatedEnvelopeResource = "same"
         /\ DedicatedAuthority = "owner"
         /\ DedicatedScope = "public"
         /\ DedicatedEdge = "cross-scope"
         /\ ~DedicatedRetired
         /\ DedicatedDurable)
    /\ (EvidenceFault = "retired" =>
         /\ DedicatedEnvelopeResource = "same"
         /\ DedicatedAuthority = "owner"
         /\ DedicatedScope = "public"
         /\ DedicatedEdge = "normal"
         /\ DedicatedRetired
         /\ DedicatedDurable)
    /\ (EvidenceFault = "non-durable" =>
         /\ DedicatedEnvelopeResource = "same"
         /\ DedicatedAuthority = "owner"
         /\ DedicatedScope = "public"
         /\ DedicatedEdge = "normal"
         /\ ~DedicatedRetired
         /\ ~DedicatedDurable)

TagObservationValid(observation) ==
    /\ observation.present
    /\ observation.resource = ResourceIdentity
    /\ observation.coverage \in {"complete", "partial", "failed", "unobserved"}
    /\ observation.source \in {"inline", "dedicated"}

TagDecisionCanPublish(observation) ==
    /\ TagObservationValid(observation)
    /\ observation.coverage = "complete"

SourceRank(source) ==
    IF source = "dedicated" THEN 2
    ELSE IF source = "inline" THEN 1 ELSE 0

SameSweep(candidate, current) == candidate.sweep = current.sweep

Precedes(candidate, current) ==
    /\ candidate.present
    /\ current.source = "inline"
    /\ candidate.source = "dedicated"
    /\ candidate.resource = current.resource
    /\ (SameSweep(candidate, current)
        \/ candidate.observedAt > current.observedAt)

Prefer(candidate, current) ==
    /\ Precedes(candidate, current)
    /\ candidate.resource = current.resource

Refreshes(candidate, current) ==
    /\ candidate.present
    /\ candidate.resource = current.resource
    /\ candidate.source = "dedicated"
    /\ current.source = "dedicated"
    /\ candidate.observedAt > current.observedAt
    /\ candidate.pageAt >= current.pageAt

VARIABLES step, listing, detail, selected, outcome, tagDecision,
          snapshotDecision, returned, published, stored, durableSnapshot,
          candidateEnvelope, storedEnvelope, durableEnvelope, failureSignal,
          restarted, detailsOmitted

vars == <<step, listing, detail, selected, outcome, tagDecision,
          snapshotDecision, returned, published, stored, durableSnapshot,
          candidateEnvelope, storedEnvelope, durableEnvelope, failureSignal,
          restarted, detailsOmitted>>

Init ==
    /\ step = 0
    /\ listing = NoListing
    /\ detail = NoDedicated
    /\ selected = NoObservation
    /\ outcome = "idle"
    /\ tagDecision = "idle"
    /\ snapshotDecision = "idle"
    /\ returned = NoObservation
    /\ published = FALSE
    /\ stored = IF PriorAvailable THEN Prior ELSE NoListing
    /\ durableSnapshot = stored
    /\ candidateEnvelope = NoEnvelope
    /\ storedEnvelope = IF PriorAvailable THEN SnapshotEnvelope ELSE NoEnvelope
    /\ durableEnvelope = storedEnvelope
    /\ failureSignal = NoFailureSignal
    /\ restarted = FALSE
    /\ detailsOmitted = FALSE

ObserveListing ==
    /\ step = 0
    /\ TagObservationValid(Listing)
    /\ EnvelopeAdmitted(SnapshotEnvelope)
    /\ listing' = Listing
    /\ selected' = Listing
    /\ outcome' = "collecting"
    /\ published' = FALSE
    /\ step' = 1
    /\ UNCHANGED <<detail, tagDecision, snapshotDecision, returned, stored,
                    durableSnapshot, candidateEnvelope, storedEnvelope,
                    durableEnvelope, failureSignal, restarted, detailsOmitted>>

RequestDedicatedDetails ==
    /\ step = 1
    /\ detail' = NoDedicated
    /\ step' = 2
    /\ UNCHANGED <<listing, selected, outcome, tagDecision, snapshotDecision,
                    returned, published, stored, durableSnapshot,
                    candidateEnvelope, storedEnvelope, durableEnvelope,
                    failureSignal, restarted, detailsOmitted>>

OmitDedicatedDetails ==
    /\ step = 1
    /\ detail' = NoDedicated
    /\ detailsOmitted' = TRUE
    /\ step' = 2
    /\ UNCHANGED <<listing, selected, outcome, tagDecision, snapshotDecision,
                    returned, published, stored, durableSnapshot,
                    candidateEnvelope, storedEnvelope, durableEnvelope,
                    failureSignal, restarted>>

FinishWithListing ==
    /\ step = 2
    /\ (detailsOmitted \/ ~Precedes(DedicatedObservation, Listing))
    /\ selected = Listing
    /\ returned' = Listing
    /\ published' = (ListingCoverage = "complete")
    /\ outcome' = IF ListingCoverage = "complete" THEN "complete" ELSE "failed"
    /\ tagDecision' = IF ListingCoverage = "complete" THEN "accepted" ELSE "denied"
    /\ snapshotDecision' = IF ListingCoverage = "complete" THEN "published" ELSE "idle"
    /\ stored' = IF ListingCoverage = "complete" THEN Listing ELSE stored
    /\ durableSnapshot' = stored'
    /\ storedEnvelope' = IF ListingCoverage = "complete" THEN SnapshotEnvelope ELSE storedEnvelope
    /\ durableEnvelope' = storedEnvelope'
    /\ failureSignal' = IF ListingCoverage = "complete" THEN NoFailureSignal
                         ELSE Listing
    /\ step' = 9
    /\ UNCHANGED <<listing, detail, selected, candidateEnvelope,
                    restarted, detailsOmitted>>

ObserveOlderSweepTie ==
    /\ step = 2
    /\ detail = NoDedicated
    /\ ~detailsOmitted
    /\ DedicatedSweep # listing.sweep
    /\ DedicatedObservedAt = ListingObservedAt
    /\ detail' = DedicatedObservation
    /\ selected' = Listing
    /\ UNCHANGED <<step, listing, outcome, tagDecision, snapshotDecision,
                    returned, published, stored, durableSnapshot, candidateEnvelope,
                    storedEnvelope, durableEnvelope, failureSignal, restarted,
                    detailsOmitted>>

ObserveDedicated ==
    /\ step = 2
    /\ ~detailsOmitted
    /\ Prefer(DedicatedObservation, selected)
    /\ TagObservationValid(DedicatedObservation)
    /\ candidateEnvelope' = DedicatedEnvelope
    /\ detail' = DedicatedObservation
    /\ selected' = DedicatedObservation
    /\ failureSignal' = IF DedicatedCoverage \in {"failed", "unobserved"}
                         \/ (DedicatedCoverage = "partial" /\ ListingCoverage # "complete")
                         THEN Dedicated
                         ELSE failureSignal
    /\ tagDecision' = IF DedicatedCoverage = "complete" THEN "accepted"
                      ELSE IF DedicatedCoverage = "partial" /\ ListingCoverage = "complete"
                           THEN "preserved" ELSE "denied"
    /\ snapshotDecision' = "idle"
    /\ outcome' = "collecting"
    /\ returned' = NoObservation
    /\ published' = FALSE
    /\ step' = 3
    /\ UNCHANGED <<listing, stored, durableSnapshot, storedEnvelope,
                    durableEnvelope, restarted, detailsOmitted>>

RejectResourceMismatch ==
    /\ step = 2
    /\ ~detailsOmitted
    /\ DedicatedObservation.present
    /\ DedicatedObservation.resource # Listing.resource
    /\ detail' = DedicatedObservation
    /\ selected' = Listing
    /\ outcome' = "rejected"
    /\ tagDecision' = "idle"
    /\ snapshotDecision' = "idle"
    /\ returned' = NoObservation
    /\ published' = FALSE
    /\ step' = 11
    /\ UNCHANGED <<listing, candidateEnvelope, stored, durableSnapshot,
                    storedEnvelope, durableEnvelope, failureSignal, restarted,
                    detailsOmitted>>

PublishDedicated ==
    /\ step = 3
    /\ selected = DedicatedObservation
    /\ detail = selected
    /\ TagDecisionCanPublish(selected)
    /\ tagDecision = "accepted"
    /\ EnvelopeAdmitted(candidateEnvelope)
    /\ stored' = selected
    /\ durableSnapshot' = selected
    /\ storedEnvelope' = candidateEnvelope
    /\ durableEnvelope' = storedEnvelope'
    /\ snapshotDecision' = "published"
    /\ returned' = selected
    /\ outcome' = "complete"
    /\ published' = TRUE
    /\ step' = 4
    /\ UNCHANGED <<listing, detail, selected, tagDecision, candidateEnvelope,
                    failureSignal, restarted, detailsOmitted>>

RejectInvalidEnvelope ==
    /\ step = 3
    /\ selected = DedicatedObservation
    /\ detail = selected
    /\ TagDecisionCanPublish(selected)
    /\ tagDecision = "accepted"
    /\ ~EnvelopeAdmitted(candidateEnvelope)
    /\ snapshotDecision' = "rejected"
    /\ returned' = selected
    /\ outcome' = "failed"
    /\ published' = FALSE
    /\ step' = 5
    /\ UNCHANGED <<listing, detail, selected, tagDecision, candidateEnvelope,
                    stored, durableSnapshot, storedEnvelope, durableEnvelope,
                    failureSignal, restarted, detailsOmitted>>

PreservePartial ==
    /\ step = 3
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ tagDecision = "preserved"
    /\ selected.coverage = "partial"
    /\ ListingCoverage = "complete"
    /\ returned' = Listing
    /\ outcome' = "preserved"
    /\ published' = FALSE
    /\ step' = 8
    /\ UNCHANGED <<listing, detail, selected, tagDecision, snapshotDecision,
                    candidateEnvelope, stored, durableSnapshot, storedEnvelope,
                    durableEnvelope, failureSignal, restarted, detailsOmitted>>

RejectDenied ==
    /\ step = 3
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ DedicatedCoverage \in {"failed", "unobserved"}
    /\ tagDecision = "denied"
    /\ failureSignal' = Dedicated
    /\ outcome' = "failed"
    /\ returned' = Dedicated
    /\ published' = FALSE
    /\ step' = 5
    /\ UNCHANGED <<listing, detail, selected, tagDecision, snapshotDecision,
                    candidateEnvelope, stored, durableSnapshot, storedEnvelope,
                    durableEnvelope, restarted, detailsOmitted>>

RejectIncompletePartial ==
    /\ step = 3
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ DedicatedCoverage = "partial"
    /\ ListingCoverage # "complete"
    /\ tagDecision = "denied"
    /\ failureSignal' = Dedicated
    /\ outcome' = "failed"
    /\ returned' = Dedicated
    /\ published' = FALSE
    /\ step' = 5
    /\ UNCHANGED <<listing, detail, selected, tagDecision, snapshotDecision,
                    candidateEnvelope, stored, durableSnapshot, storedEnvelope,
                    durableEnvelope, restarted, detailsOmitted>>

ObserveFailureCandidate ==
    /\ step = 4
    /\ Refreshes(FailedDedicated, selected)
    /\ detail' = FailedDedicated
    /\ selected' = FailedDedicated
    /\ failureSignal' = FailedDedicated
    /\ tagDecision' = "idle"
    /\ snapshotDecision' = "idle"
    /\ outcome' = "collecting"
    /\ returned' = NoObservation
    /\ published' = FALSE
    /\ step' = 10
    /\ UNCHANGED <<listing, candidateEnvelope, stored, durableSnapshot,
                    storedEnvelope, durableEnvelope, restarted, detailsOmitted>>

RejectObservedFailure ==
    /\ step = 10
    /\ detail = FailedDedicated
    /\ selected = FailedDedicated
    /\ FailureCoverage \in {"failed", "unobserved"}
    /\ tagDecision' = "denied"
    /\ snapshotDecision' = "idle"
    /\ failureSignal' = FailedDedicated
    /\ outcome' = "failed"
    /\ returned' = FailedDedicated
    /\ published' = FALSE
    /\ step' = 5
    /\ UNCHANGED <<listing, detail, selected, candidateEnvelope, stored,
                    durableSnapshot, storedEnvelope, durableEnvelope,
                    restarted, detailsOmitted>>

Restart ==
    /\ step = 4
    /\ durableSnapshot = EmptyDedicated
    /\ stored' = durableSnapshot
    /\ candidateEnvelope' = durableEnvelope
    /\ storedEnvelope' = durableEnvelope
    /\ selected' = durableSnapshot
    /\ returned' = durableSnapshot
    /\ restarted' = TRUE
    /\ step' = 7
    /\ UNCHANGED <<listing, detail, outcome, tagDecision, snapshotDecision,
                    published, durableSnapshot, durableEnvelope, failureSignal,
                    detailsOmitted>>

Terminal == /\ step = 7 /\ UNCHANGED vars
TerminalFailure == /\ step = 5 /\ UNCHANGED vars
TerminalPartial == /\ step = 8 /\ UNCHANGED vars
TerminalOmission == /\ step = 9 /\ UNCHANGED vars
TerminalResourceMismatch == /\ step = 11 /\ UNCHANGED vars
TerminalPublication == /\ step = 4 /\ UNCHANGED vars

Next ==
    \/ ObserveListing
    \/ RequestDedicatedDetails
    \/ OmitDedicatedDetails
    \/ FinishWithListing
    \/ ObserveDedicated
    \/ ObserveOlderSweepTie
    \/ RejectResourceMismatch
    \/ PublishDedicated
    \/ RejectInvalidEnvelope
    \/ PreservePartial
    \/ RejectDenied
    \/ RejectIncompletePartial
    \/ ObserveFailureCandidate
    \/ RejectObservedFailure
    \/ Restart
    \/ Terminal
    \/ TerminalFailure
    \/ TerminalPartial
    \/ TerminalOmission
    \/ TerminalResourceMismatch
    \/ TerminalPublication

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ step \in 0..11
    /\ listing \in {NoListing, Listing}
    /\ detail \in {NoDedicated, Dedicated, FailedDedicated, EmptyDedicated}
    /\ selected \in {NoObservation, Listing, Dedicated, FailedDedicated, EmptyDedicated}
    /\ outcome \in {"idle", "collecting", "complete", "failed", "preserved", "rejected"}
    /\ tagDecision \in {"idle", "accepted", "preserved", "denied"}
    /\ snapshotDecision \in {"idle", "published", "rejected"}
    /\ returned \in {NoObservation, Listing, Dedicated, FailedDedicated, EmptyDedicated}
    /\ published \in BOOLEAN
    /\ stored \in {NoListing, Prior, Listing, Dedicated, EmptyDedicated}
    /\ durableSnapshot \in {NoListing, Prior, Listing, Dedicated, EmptyDedicated}
    /\ candidateEnvelope \in {NoEnvelope, SnapshotEnvelope, DedicatedEnvelope}
    /\ storedEnvelope \in {NoEnvelope, SnapshotEnvelope}
    /\ durableEnvelope \in {NoEnvelope, SnapshotEnvelope}
    /\ failureSignal \in {NoFailureSignal, Listing, Dedicated, FailedDedicated}
    /\ restarted \in BOOLEAN
    /\ detailsOmitted \in BOOLEAN

ResourceIdentityPreserved ==
    /\ listing.resource = ResourceIdentity
    /\ (detail \in {Dedicated, FailedDedicated, EmptyDedicated} =>
         IF step = 11 THEN detail.resource = ForeignResourceIdentity
         ELSE detail.resource = ResourceIdentity)
    /\ (selected \in {Listing, Dedicated, FailedDedicated, EmptyDedicated} => selected.resource = ResourceIdentity)
    /\ returned.resource = ResourceIdentity
    /\ stored.resource = ResourceIdentity
    /\ durableSnapshot.resource = ResourceIdentity
    /\ (failureSignal = NoFailureSignal \/ failureSignal.resource = ResourceIdentity)

ResourceMismatchWitness ==
    /\ step = 11
    /\ outcome = "rejected"
    /\ tagDecision = "idle"
    /\ detail = Dedicated
    /\ TagResourceMismatch
    /\ detail.resource = ForeignResourceIdentity
    /\ selected = Listing
    /\ returned = NoObservation
    /\ ~published
    /\ stored = IF PriorAvailable THEN Prior ELSE NoListing
    /\ durableSnapshot = stored
    /\ durableEnvelope = storedEnvelope

ResourceMismatchRejected == step = 11 => ResourceMismatchWitness

OmissionDoesNotMeanEmpty ==
    /\ (detailsOmitted => detail = NoDedicated)
    /\ (step = 2 /\ detailsOmitted =>
         /\ selected = Listing
         /\ detail = NoDedicated
         /\ selected.tags = listing.tags
         /\ selected.coverage = listing.coverage)

OlderSweepEqualTimeRetainsListing ==
    (listing = Listing /\ detail = DedicatedObservation
        /\ DedicatedSweep # listing.sweep
        /\ DedicatedObservedAt = ListingObservedAt)
        => selected = Listing

DedicatedSupersedesListing ==
    /\ OlderSweepEqualTimeRetainsListing
    /\ (selected = DedicatedObservation =>
         /\ listing = Listing
         /\ detail = DedicatedObservation
         /\ selected.resource = listing.resource
         /\ selected.source = "dedicated"
         /\ SourceRank(selected.source) > SourceRank(listing.source)
         /\ (selected.observedAt > listing.observedAt
             \/ SameSweep(selected, listing))
         /\ (selected.selectedAt >= listing.selectedAt
             \/ SameSweep(selected, listing))
         /\ selected.tags = detail.tags
         /\ selected.coverage = detail.coverage)
    /\ (selected = FailedDedicated =>
         /\ detail = FailedDedicated
         /\ selected.source = "dedicated"
         /\ (SameSweep(selected, listing)
             \/ selected.observedAt > listing.observedAt)
         /\ SourceRank(selected.source) > SourceRank(listing.source))

TagDecisionAndSnapshotEnvelopeSeparated ==
    /\ (snapshotDecision = "rejected" =>
         /\ outcome = "failed"
         /\ tagDecision = "accepted"
         /\ selected = Dedicated
         /\ TagDecisionCanPublish(selected)
         /\ ~EnvelopeAdmitted(candidateEnvelope)
         /\ returned = selected
         /\ returned.tags = selected.tags
         /\ ~published
         /\ stored = IF PriorAvailable THEN Prior ELSE NoListing
         /\ durableSnapshot = stored
         /\ storedEnvelope = IF PriorAvailable THEN SnapshotEnvelope ELSE NoEnvelope
         /\ durableEnvelope = storedEnvelope)
    /\ (published =>
         /\ snapshotDecision = "published"
         /\ EnvelopeAdmitted(storedEnvelope))

ValidPublicationOnly ==
    /\ (published =>
         /\ outcome = "complete"
         /\ TagDecisionCanPublish(selected)
         /\ EnvelopeAdmitted(storedEnvelope)
         /\ selected.coverage = "complete"
         /\ returned = selected
         /\ stored = selected
         /\ durableSnapshot = stored
         /\ durableEnvelope = storedEnvelope)
    /\ (outcome = "failed" => ~published)

DenialPreservesFailure ==
    (outcome = "failed" /\ tagDecision = "denied") =>
        /\ failureSignal = selected
        /\ failureSignal.coverage \in {"failed", "unobserved", "partial"}
        /\ (failureSignal.coverage \in {"failed", "unobserved"} =>
             /\ failureSignal.tags = IF failureSignal.source = "dedicated" THEN FailedTags ELSE {"listing"})
        /\ failureSignal.resource = ResourceIdentity
        /\ returned = failureSignal
        /\ returned.tags = failureSignal.tags
        /\ durableSnapshot = stored
        /\ durableEnvelope = storedEnvelope
        /\ ~published

FailureSignalSurvivesRecovery ==
    /\ (failureSignal = NoFailureSignal
        \/ (failureSignal # NoFailureSignal
            /\ failureSignal.coverage \in {"failed", "unobserved", "partial"}
            /\ (failureSignal.coverage \in {"failed", "unobserved"} =>
                 /\ failureSignal.tags = IF failureSignal.source = "dedicated" THEN FailedTags ELSE {"listing"})
            /\ failureSignal.resource = ResourceIdentity
            /\ (step = 5 /\ tagDecision = "denied" =>
                 /\ returned = failureSignal
                 /\ returned.tags = failureSignal.tags)))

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
        /\ failureSignal.tags = FailedTags
        /\ detail = FailedDedicated
        /\ returned = FailedDedicated
        /\ returned.tags = FailedTags
        /\ stored = Dedicated
        /\ durableSnapshot = Dedicated
        /\ storedEnvelope = durableEnvelope
        /\ ~published

FailedEvidenceNeverPublishes ==
    ((outcome = "failed" /\ tagDecision = "denied") =>
         /\ returned = failureSignal
         /\ returned.tags = failureSignal.tags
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
    (step \in {4, 7} /\ PriorAvailable /\ Prior.tags # {}
        /\ DedicatedCoverage = "complete" /\ DedicatedTags = {}) =>
        /\ detail = EmptyDedicated
        /\ selected = EmptyDedicated
        /\ selected.coverage = "complete"
        /\ selected.tags = {}
        /\ returned = EmptyDedicated
        /\ stored = EmptyDedicated
        /\ stored.tags = {}
        /\ durableSnapshot = EmptyDedicated
        /\ published
        /\ listing.tags = {"listing"}

EnvelopeRejectionWitness ==
    /\ step = 5
    /\ outcome = "failed"
    /\ tagDecision = "accepted"
    /\ snapshotDecision = "rejected"
    /\ EvidenceFault # "valid"
    /\ selected.coverage = "complete"
    /\ selected.tags = DedicatedTags
    /\ ~EnvelopeAdmitted(candidateEnvelope)
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ returned = Dedicated
    /\ returned.tags = Dedicated.tags
    /\ ~published
    /\ stored = IF PriorAvailable THEN Prior ELSE NoListing
    /\ durableSnapshot = stored
    /\ storedEnvelope = IF PriorAvailable THEN SnapshotEnvelope ELSE NoEnvelope
    /\ durableEnvelope = storedEnvelope

ForeignResourceRejected == EnvelopeRejectionWitness /\ candidateEnvelope.resource # ResourceIdentity
AuthorityRejected == EnvelopeRejectionWitness /\ candidateEnvelope.authority # "owner"
ScopeRejected == EnvelopeRejectionWitness /\ candidateEnvelope.scope # "public"
EdgeRejected == EnvelopeRejectionWitness /\ candidateEnvelope.edge # "normal"
RetiredRejected == EnvelopeRejectionWitness /\ candidateEnvelope.retired
NonDurableRejected == EnvelopeRejectionWitness /\ ~candidateEnvelope.durable

DurabilityAndRestartParity ==
    /\ (published =>
         /\ stored = durableSnapshot
         /\ storedEnvelope = durableEnvelope
         /\ EnvelopeAdmitted(durableEnvelope))
    /\ (restarted =>
         /\ stored = durableSnapshot
         /\ stored = Dedicated
         /\ stored.tags = {}
         /\ storedEnvelope = durableEnvelope
         /\ storedEnvelope = SnapshotEnvelope
         /\ EnvelopeAdmitted(storedEnvelope))

ListingFallback ==
    step = 9 =>
        /\ (detailsOmitted => detail = NoDedicated)
        /\ (detailsOmitted \/ ~Precedes(DedicatedObservation, listing))
        /\ selected = Listing
        /\ returned = Listing
        /\ published = (ListingCoverage = "complete")
        /\ outcome = (IF published THEN "complete" ELSE "failed")
        /\ stored = (IF published THEN Listing ELSE IF PriorAvailable THEN Prior ELSE NoListing)
        /\ durableSnapshot = stored
        /\ storedEnvelope = IF published THEN SnapshotEnvelope
                               ELSE IF PriorAvailable THEN SnapshotEnvelope ELSE NoEnvelope
        /\ durableEnvelope = storedEnvelope

PartialPreservationWitness ==
    /\ step = 8
    /\ outcome = "preserved"
    /\ tagDecision = "preserved"
    /\ detail = Dedicated
    /\ detail.coverage = "partial"
    /\ selected = Dedicated
    /\ returned = Listing
    /\ returned.coverage = "complete"
    /\ ~published
    /\ stored = IF PriorAvailable THEN Prior ELSE NoListing
    /\ durableSnapshot = stored

HappyWitness ==
    /\ step = 4
    /\ published
    /\ outcome = "complete"
    /\ listing = Listing
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ tagDecision = "accepted"
    /\ snapshotDecision = "published"
    /\ returned = Dedicated
    /\ stored = Dedicated
    /\ storedEnvelope = candidateEnvelope
    /\ durableEnvelope = candidateEnvelope
    /\ stored.tags = DedicatedTags

FailureWitness ==
    /\ step = 5
    /\ ~published
    /\ outcome = "failed"
    /\ detail.coverage \in {"failed", "unobserved", "partial"}
    /\ tagDecision = "denied"
    /\ failureSignal = selected
    /\ returned = failureSignal
    /\ returned.tags = failureSignal.tags
    /\ durableSnapshot = stored
    /\ durableEnvelope = storedEnvelope

FreshFailureWitness ==
    /\ FailureWitness
    /\ selected = FailedDedicated
    /\ failureSignal = FailedDedicated
    /\ failureSignal.tags = FailedTags
    /\ returned = FailedDedicated
    /\ returned.tags = FailedTags
FailureRetentionWitness == FreshFailureWitness

FailureTagsRetained ==
    /\ (failureSignal = FailedDedicated => failureSignal.tags = FailedTags)
    /\ (returned = FailedDedicated => returned.tags = FailedTags)
    /\ (step = 5 /\ selected = FailedDedicated =>
         /\ failureSignal = FailedDedicated
         /\ returned = FailedDedicated
         /\ returned.tags = FailedTags)

EmptyFailedTagsWitness ==
    /\ step = 5
    /\ outcome = "failed"
    /\ tagDecision = "denied"
    /\ FailureCoverage = "failed"
    /\ FailedTags = {}
    /\ selected = FailedDedicated
    /\ failureSignal = FailedDedicated
    /\ failureSignal.coverage = "failed"
    /\ failureSignal.tags = FailedTags
    /\ returned = FailedDedicated
    /\ returned.coverage = "failed"
    /\ returned.tags = FailedTags
    /\ ~published
    /\ stored = Dedicated
    /\ durableSnapshot = stored
    /\ durableEnvelope = storedEnvelope

PartialWithoutPriorWitness ==
    /\ step = 5
    /\ ~PriorAvailable
    /\ ListingCoverage # "complete"
    /\ detail = Dedicated
    /\ detail.coverage = "partial"
    /\ outcome = "failed"
    /\ tagDecision = "denied"
    /\ failureSignal = Dedicated
    /\ selected = Dedicated
    /\ returned = Dedicated
    /\ ~published
    /\ stored = NoListing
    /\ durableSnapshot = NoListing
    /\ storedEnvelope = NoEnvelope
    /\ durableEnvelope = NoEnvelope

EdgeWitness ==
    /\ step = 7
    /\ restarted
    /\ published
    /\ tagDecision = "accepted"
    /\ snapshotDecision = "published"
    /\ outcome = "complete"
    /\ detail = DedicatedObservation
    /\ selected = DedicatedObservation
    /\ selected.tags = {}
    /\ returned = DedicatedObservation
    /\ stored = DedicatedObservation
    /\ durableSnapshot = DedicatedObservation
    /\ storedEnvelope = SnapshotEnvelope
    /\ durableEnvelope = storedEnvelope

OmissionWitness ==
    /\ step = 9
    /\ outcome = "complete"
    /\ detailsOmitted
    /\ detail = NoDedicated
    /\ selected = Listing
    /\ returned = Listing
    /\ published
    /\ stored = Listing

NotReachedResourceMismatch == ~ResourceMismatchWitness
NotReachedFailureRetention == ~FailureRetentionWitness
NotReachedFreshFailure == ~FreshFailureWitness
NotReachedEnvelopeRejection == ~EnvelopeRejectionWitness
NotReachedForeignResource == ~ForeignResourceRejected
NotReachedAuthority == ~AuthorityRejected
NotReachedScope == ~ScopeRejected
NotReachedEdge == ~EdgeRejected
NotReachedRetired == ~RetiredRejected
NotReachedNonDurable == ~NonDurableRejected
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdgeOutcome == ~EdgeWitness
NotReachedPartialPreservation == ~PartialPreservationWitness
SameSweepTieWitness ==
    /\ step = 4
    /\ DedicatedCoverage = "complete"
    /\ listing = Listing
    /\ detail = DedicatedObservation
    /\ DedicatedSweep = listing.sweep
    /\ DedicatedObservedAt = ListingObservedAt
    /\ selected = DedicatedObservation
    /\ selected.sweep = listing.sweep
    /\ selected.observedAt = listing.observedAt
    /\ published
    /\ returned = DedicatedObservation
    /\ stored = DedicatedObservation
    /\ stored.tags = DedicatedTags
    /\ snapshotDecision = "published"
    /\ tagDecision = "accepted"
    /\ EnvelopeAdmitted(storedEnvelope)

CrossSweepFreshnessWitness ==
    /\ HappyWitness
    /\ DedicatedSweep # listing.sweep
    /\ DedicatedObservedAt > ListingObservedAt

EmptyCompletePublishedWitness ==
    /\ PriorAvailable
    /\ Prior.tags # {}
    /\ DedicatedCoverage = "complete"
    /\ DedicatedTags = {}
    /\ step = 4
    /\ detail = DedicatedObservation
    /\ selected = DedicatedObservation
    /\ selected.tags = {}
    /\ tagDecision = "accepted"
    /\ snapshotDecision = "published"
    /\ returned = DedicatedObservation
    /\ stored = DedicatedObservation
    /\ stored.tags = {}
    /\ durableSnapshot = DedicatedObservation
    /\ published

NotReachedEmptyCompletePublication == ~EmptyCompletePublishedWitness
NotReachedSameSweepTie == ~SameSweepTieWitness

SameSweepEarlierTimeWitness ==
    /\ step = 4
    /\ DedicatedCoverage = "complete"
    /\ listing = Listing
    /\ detail = DedicatedObservation
    /\ DedicatedSweep = listing.sweep
    /\ DedicatedObservedAt < ListingObservedAt
    /\ selected = DedicatedObservation
    /\ selected.sweep = listing.sweep
    /\ selected.observedAt = DedicatedObservedAt
    /\ published
    /\ returned = DedicatedObservation
    /\ stored = DedicatedObservation
    /\ stored.tags = DedicatedTags
    /\ snapshotDecision = "published"

NotReachedSameSweepEarlierTime == ~SameSweepEarlierTimeWitness

OlderSweepEqualTimeWitness ==
    /\ step = 9
    /\ detail = DedicatedObservation
    /\ ~detailsOmitted
    /\ DedicatedSweep # listing.sweep
    /\ DedicatedObservedAt = ListingObservedAt
    /\ selected = Listing
    /\ returned = Listing
    /\ published
    /\ tagDecision = "accepted"
    /\ listing.coverage = "complete"
    /\ listing.tags = {"listing"}
    /\ stored = Listing
    /\ stored.tags = listing.tags
    /\ durableSnapshot = Listing
    /\ snapshotDecision = "published"
    /\ storedEnvelope = SnapshotEnvelope
    /\ durableEnvelope = storedEnvelope

NotReachedOlderSweepEqualTime == ~OlderSweepEqualTimeWitness
NotReachedCrossSweepFreshness == ~CrossSweepFreshnessWitness

EqualPageNewerEventWitness ==
    /\ DedicatedCoverage = "complete"
    /\ DedicatedPageAt = ListingPageAt
    /\ DedicatedObservedAt > ListingObservedAt
    /\ DedicatedSweep # Listing.sweep
    /\ selected = DedicatedObservation
    /\ published
    /\ stored = DedicatedObservation

NotReachedEqualPageNewerEvent == ~EqualPageNewerEventWitness

OlderPageNewerEventAccepted ==
    /\ DedicatedCoverage = "complete"
    /\ DedicatedPageAt < ListingPageAt
    /\ DedicatedObservedAt > ListingObservedAt
    /\ selected = DedicatedObservation
    /\ published
    /\ stored = DedicatedObservation

NotReachedOlderPageNewerEvent == ~OlderPageNewerEventAccepted
NotReachedEqualTags == ~(HappyWitness /\ selected.tags = listing.tags /\ stored.source = "dedicated")
NotReachedUnobserved == ~(FailureWitness /\ selected = Dedicated /\ selected.coverage = "unobserved")
NotReachedStale == ~(step = 9 /\ ~detailsOmitted /\ published /\ stored = Listing)
NotReachedOmittedPartial == ~(step = 9 /\ detailsOmitted /\ outcome = "failed" /\ selected.coverage = "partial")
NotReachedPartialWithoutPrior == ~PartialWithoutPriorWitness
NotReachedOmissionWitness == ~OmissionWitness
NotReachedEmptyFailedTags == ~EmptyFailedTagsWitness

Safety ==
    /\ TypeOK
    /\ EnvelopeFieldsValid
    /\ ResourceIdentityPreserved
    /\ OmissionDoesNotMeanEmpty
    /\ DedicatedSupersedesListing
    /\ TagDecisionAndSnapshotEnvelopeSeparated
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
    /\ ResourceMismatchRejected
    /\ OlderSweepEqualTimeRetainsListing
    /\ FailureTagsRetained
====
