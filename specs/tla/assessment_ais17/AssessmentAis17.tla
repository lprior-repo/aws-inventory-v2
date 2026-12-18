---- MODULE AssessmentAis17 ----
EXTENDS Naturals, FiniteSets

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
     generation |-> 0]

NoDedicated ==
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
     generation |-> 0]

NoObservation ==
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
     generation |-> 0]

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
     generation |-> 1]

Listing ==
    [present |-> TRUE,
     resource |-> ResourceIdentity,
     coverage |-> "complete",
     source |-> "inline",
     tags |-> {"listing"},
     authority |-> "owner",
     scope |-> "public",
     edge |-> "normal",
     retired |-> FALSE,
     durable |-> TRUE,
     sweep |-> 7,
     generation |-> 2]

Dedicated ==
    [present |-> TRUE,
     resource |-> ResourceIdentity,
     coverage |-> "complete",
     source |-> "dedicated",
     tags |-> {"dedicated"},
     authority |-> "owner",
     scope |-> "public",
     edge |-> "normal",
     retired |-> FALSE,
     durable |-> TRUE,
     sweep |-> 7,
     generation |-> 3]

Denied ==
    [present |-> TRUE,
     resource |-> ResourceIdentity,
     coverage |-> "failed",
     source |-> "dedicated",
     tags |-> {},
     authority |-> "guest",
     scope |-> "public",
     edge |-> "normal",
     retired |-> FALSE,
     durable |-> TRUE,
     sweep |-> 8,
     generation |-> 4]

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
     sweep |-> 9,
     generation |-> 5]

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
    /\ candidate.resource = current.resource
    /\ candidate.sweep = current.sweep
    /\ SourceRank(candidate.source) > SourceRank(current.source)
    /\ candidate.generation >= current.generation

VARIABLES step, listing, detail, selected, outcome, published, stored,
          durableSnapshot, failureSignal, partialPublished, restarted

vars == <<step, listing, detail, selected, outcome, published, stored,
          durableSnapshot, failureSignal, partialPublished, restarted>>

Init ==
    /\ step = 0
    /\ listing = NoListing
    /\ detail = NoDedicated
    /\ selected = NoObservation
    /\ outcome = "idle"
    /\ published = FALSE
    /\ stored = Prior
    /\ durableSnapshot = Prior
    /\ failureSignal = NoFailureSignal
    /\ partialPublished = FALSE
    /\ restarted = FALSE

ObserveListing ==
    /\ step = 0
    /\ Authorized(Listing)
    /\ listing' = Listing
    /\ selected' = Listing
    /\ outcome' = "collecting"
    /\ published' = FALSE
    /\ step' = 1
    /\ UNCHANGED <<detail, stored, durableSnapshot, failureSignal,
                    partialPublished, restarted>>

OmitDedicatedDetails ==
    /\ step = 1
    /\ listing = Listing
    /\ detail' = NoDedicated
    /\ step' = 2
    /\ UNCHANGED <<listing, selected, outcome, published, stored,
                    durableSnapshot, failureSignal, partialPublished, restarted>>

ObserveDedicated ==
    /\ step = 2
    /\ Authorized(Dedicated)
    /\ Prefer(Dedicated, selected)
    /\ detail' = Dedicated
    /\ selected' = Dedicated
    /\ step' = 3
    /\ UNCHANGED <<listing, outcome, published, stored, durableSnapshot,
                    failureSignal, partialPublished, restarted>>

PublishDedicated ==
    /\ step = 3
    /\ selected = Dedicated
    /\ detail = Dedicated
    /\ Authorized(selected)
    /\ stored' = selected
    /\ durableSnapshot' = selected
    /\ outcome' = "complete"
    /\ published' = TRUE
    /\ step' = 4
    /\ UNCHANGED <<listing, detail, selected, failureSignal,
                    partialPublished, restarted>>

RejectDenied ==
    /\ step = 4
    /\ ~Authorized(Denied)
    /\ detail' = Denied
    /\ selected' = NoObservation
    /\ outcome' = "failed"
    /\ published' = FALSE
    /\ failureSignal' = Denied
    /\ partialPublished' = FALSE
    /\ step' = 5
    /\ UNCHANGED <<listing, stored, durableSnapshot, restarted>>

PublishCompleteEmpty ==
    /\ step = 5
    /\ Authorized(EmptyDedicated)
    /\ detail' = EmptyDedicated
    /\ selected' = EmptyDedicated
    /\ stored' = EmptyDedicated
    /\ durableSnapshot' = EmptyDedicated
    /\ outcome' = "complete"
    /\ published' = TRUE
    /\ step' = 6
    /\ UNCHANGED <<listing, failureSignal, partialPublished, restarted>>

Restart ==
    /\ step = 6
    /\ durableSnapshot = EmptyDedicated
    /\ stored' = durableSnapshot
    /\ selected' = durableSnapshot
    /\ restarted' = TRUE
    /\ step' = 7
    /\ UNCHANGED <<listing, detail, outcome, published, durableSnapshot,
                    failureSignal, partialPublished>>

Terminal ==
    /\ step = 7
    /\ UNCHANGED vars

Next ==
    \/ ObserveListing
    \/ OmitDedicatedDetails
    \/ ObserveDedicated
    \/ PublishDedicated
    \/ RejectDenied
    \/ PublishCompleteEmpty
    \/ Restart
    \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ step \in 0..7
    /\ listing \in {NoListing, Listing}
    /\ detail \in {NoDedicated, Dedicated, Denied, EmptyDedicated}
    /\ selected \in {NoObservation, Listing, Dedicated, EmptyDedicated}
    /\ outcome \in {"idle", "collecting", "complete", "failed"}
    /\ published \in BOOLEAN
    /\ stored \in {Prior, Dedicated, EmptyDedicated}
    /\ durableSnapshot \in {Prior, Dedicated, EmptyDedicated}
    /\ failureSignal \in {NoFailureSignal, Denied}
    /\ partialPublished \in BOOLEAN
    /\ restarted \in BOOLEAN

ResourceIdentityPreserved ==
    /\ listing.resource = ResourceIdentity
    /\ detail.resource = ResourceIdentity
    /\ selected.resource = ResourceIdentity
    /\ stored.resource = ResourceIdentity
    /\ durableSnapshot.resource = ResourceIdentity
    /\ (failureSignal # NoFailureSignal =>
         failureSignal.resource = ResourceIdentity)

OmissionDoesNotMeanEmpty ==
    /\ (listing = Listing /\ detail = NoDedicated => selected = Listing)
    /\ (step = 2 =>
         /\ detail = NoDedicated
         /\ selected = Listing
         /\ selected.tags = listing.tags
         /\ selected.coverage = "complete")

DedicatedSupersedesListing ==
    /\ (selected = Dedicated =>
         /\ listing = Listing
         /\ detail = Dedicated
         /\ selected.source = "dedicated"
         /\ SourceRank(selected.source) > SourceRank(listing.source))
    /\ (selected = EmptyDedicated =>
         /\ detail = EmptyDedicated
         /\ selected.source = "dedicated"
         /\ selected.resource = listing.resource)

ValidPublicationOnly ==
    /\ (published =>
         /\ outcome = "complete"
         /\ Authorized(selected)
         /\ stored = selected
         /\ durableSnapshot = stored
         /\ ~partialPublished)
    /\ (outcome = "failed" => ~published)

DenialPreservesFailure ==
    outcome = "failed" =>
        /\ failureSignal = Denied
        /\ failureSignal.coverage = "failed"
        /\ failureSignal.resource = ResourceIdentity
        /\ detail = Denied
        /\ selected = NoObservation
        /\ stored = Dedicated
        /\ durableSnapshot = Dedicated
        /\ ~published
        /\ ~partialPublished

NoPartialPublication == ~partialPublished

CompleteEmptyClearsPrior ==
    step >= 6 =>
        /\ detail = EmptyDedicated
        /\ selected = EmptyDedicated
        /\ selected.coverage = "complete"
        /\ selected.tags = {}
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
         /\ stored.generation = durableSnapshot.generation)

HappyOutcome ==
    /\ step = 4
    /\ published
    /\ outcome = "complete"
    /\ listing = Listing
    /\ detail = Dedicated
    /\ selected = Dedicated
    /\ stored = Dedicated
    /\ stored.tags = {"dedicated"}

FailureOutcome ==
    /\ step = 5
    /\ ~published
    /\ outcome = "failed"
    /\ detail = Denied
    /\ failureSignal = Denied
    /\ stored = Dedicated
    /\ durableSnapshot = Dedicated
    /\ selected = NoObservation
    /\ ~partialPublished

EdgeOutcome ==
    /\ step = 7
    /\ restarted
    /\ published
    /\ outcome = "complete"
    /\ detail = EmptyDedicated
    /\ selected = EmptyDedicated
    /\ selected.tags = {}
    /\ stored = EmptyDedicated
    /\ durableSnapshot = EmptyDedicated
    /\ stored = durableSnapshot

HappyWitness == HappyOutcome
FailureWitness == FailureOutcome
EdgeWitness == EdgeOutcome

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

Safety ==
    /\ TypeOK
    /\ ResourceIdentityPreserved
    /\ OmissionDoesNotMeanEmpty
    /\ DedicatedSupersedesListing
    /\ ValidPublicationOnly
    /\ DenialPreservesFailure
    /\ NoPartialPublication
    /\ CompleteEmptyClearsPrior
    /\ DurabilityAndRestartParity
====
