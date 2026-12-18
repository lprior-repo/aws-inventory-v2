---- MODULE OrgHealth ----
EXTENDS Naturals, FiniteSets

Accounts == {"a1", "a2"}
Regions == {"r1", "r2"}
Events == {"event-1", "event-2"}
Statuses == {"scheduled", "upcoming", "ongoing"}
Phases == {"idle", "events", "entities", "ready", "unavailable"}
FailureKinds == {"none", "denied", "entity-denied", "cursor", "source"}
Operations == {"events", "entities"}

VARIABLES phase, operation, account, region, eventPages, entityPages, eventCursor,
          entityCursor, pending, visible, currentStatus, failure, sourceComplete,
          scopeComplete
vars == <<phase, operation, account, region, eventPages, entityPages, eventCursor,
          entityCursor, pending, visible, currentStatus, failure, sourceComplete,
          scopeComplete>>

Init ==
    /\ phase = "idle"
    /\ operation = "events"
    /\ account = "a1"
    /\ region = "r1"
    /\ eventPages = 0
    /\ entityPages = 0
    /\ eventCursor = FALSE
    /\ entityCursor = FALSE
    /\ pending = {}
    /\ visible = {}
    /\ currentStatus = [event \in Events |-> "scheduled"]
    /\ failure = "none"
    /\ sourceComplete = FALSE
    /\ scopeComplete = TRUE

Begin ==
    /\ phase = "idle"
    /\ phase' = "events"
    /\ operation' = "events"
    /\ eventPages' = 0
    /\ entityPages' = 0
    /\ eventCursor' = FALSE
    /\ entityCursor' = FALSE
    /\ pending' = {}
    /\ visible' = {}
    /\ currentStatus' = [event \in Events |-> "scheduled"]
    /\ failure' = "none"
    /\ sourceComplete' = FALSE
    /\ UNCHANGED <<account, region, scopeComplete>>

EventPageFirst ==
    /\ phase = "events"
    /\ operation = "events"
    /\ eventPages = 0
    /\ eventPages' = 1
    /\ eventCursor' = TRUE
    /\ pending' = {"event-1"}
    /\ currentStatus' = [currentStatus EXCEPT !["event-1"] = "scheduled"]
    /\ UNCHANGED <<phase, operation, account, region, entityPages, entityCursor, visible,
                   failure, sourceComplete, scopeComplete>>

EventPageLast ==
    /\ phase = "events"
    /\ operation = "events"
    /\ eventPages = 1
    /\ eventCursor
    /\ eventPages' = 2
    /\ phase' = "entities"
    /\ operation' = "entities"
    /\ eventCursor' = FALSE
    /\ pending' = Events
    /\ currentStatus' = [currentStatus EXCEPT !["event-1"] = "ongoing"]
    /\ UNCHANGED <<account, region, entityPages, entityCursor, visible,
                   failure, sourceComplete, scopeComplete>>

EventDenied ==
    /\ phase = "events"
    /\ operation = "events"
    /\ phase' = "unavailable"
    /\ failure' = "denied"
    /\ pending' = {}
    /\ visible' = {}
    /\ eventCursor' = FALSE
    /\ UNCHANGED <<operation, account, region, eventPages, entityPages, entityCursor,
                   currentStatus, sourceComplete, scopeComplete>>

CursorFailure ==
    /\ phase = "events"
    /\ operation = "events"
    /\ eventPages = 1
    /\ eventCursor
    /\ phase' = "unavailable"
    /\ failure' = "cursor"
    /\ pending' = {}
    /\ visible' = {}
    /\ eventCursor' = FALSE
    /\ UNCHANGED <<operation, account, region, eventPages, entityPages, entityCursor,
                   currentStatus, sourceComplete, scopeComplete>>

EntityPageFirst ==
    /\ phase = "entities"
    /\ operation = "entities"
    /\ entityPages = 0
    /\ entityPages' = 1
    /\ entityCursor' = TRUE
    /\ UNCHANGED <<phase, operation, account, region, eventPages, eventCursor, pending,
                   visible, currentStatus, failure, sourceComplete, scopeComplete>>

EntityPageLast ==
    /\ phase = "entities"
    /\ operation = "entities"
    /\ entityPages = 1
    /\ entityCursor
    /\ entityPages' = 2
    /\ entityCursor' = FALSE
    /\ phase' = "ready"
    /\ operation' = "entities"
    /\ sourceComplete' = TRUE
    /\ UNCHANGED <<account, region, eventPages, eventCursor, pending, visible, currentStatus,
                   failure, scopeComplete>>

EntityDenied ==
    /\ phase = "entities"
    /\ operation = "entities"
    /\ phase' = "unavailable"
    /\ failure' = "entity-denied"
    /\ pending' = {}
    /\ visible' = {}
    /\ entityCursor' = FALSE
    /\ UNCHANGED <<operation, account, region, eventPages, entityPages, eventCursor,
                   currentStatus, sourceComplete, scopeComplete>>

EntityFailure ==
    /\ phase = "entities"
    /\ operation = "entities"
    /\ phase' = "unavailable"
    /\ failure' = "source"
    /\ pending' = {}
    /\ visible' = {}
    /\ entityCursor' = FALSE
    /\ UNCHANGED <<operation, account, region, eventPages, entityPages, eventCursor,
                   currentStatus, sourceComplete, scopeComplete>>

Publish ==
    /\ phase = "ready"
    /\ sourceComplete
    /\ scopeComplete
    /\ visible' = pending
    /\ phase' = "idle"
    /\ UNCHANGED <<operation, account, region, eventPages, entityPages, eventCursor,
                   entityCursor, pending, currentStatus, failure, sourceComplete,
                   scopeComplete>>

ScopeIncomplete ==
    /\ phase = "idle"
    /\ scopeComplete
    /\ phase' = "unavailable"
    /\ scopeComplete' = FALSE
    /\ failure' = "source"
    /\ visible' = {}
    /\ pending' = {}
    /\ UNCHANGED <<operation, account, region, eventPages, entityPages, eventCursor,
                   entityCursor, currentStatus, sourceComplete>>

Recover ==
    /\ phase = "unavailable"
    /\ phase' = "events"
    /\ operation' = "events"
    /\ account' = "a2"
    /\ region' = "r2"
    /\ eventPages' = 0
    /\ entityPages' = 0
    /\ eventCursor' = FALSE
    /\ entityCursor' = FALSE
    /\ pending' = {}
    /\ visible' = {}
    /\ currentStatus' = [event \in Events |-> "scheduled"]
    /\ failure' = "none"
    /\ sourceComplete' = FALSE
    /\ scopeComplete' = TRUE

Next == Begin \/ EventPageFirst \/ EventPageLast \/ EventDenied \/ CursorFailure
    \/ EntityPageFirst \/ EntityPageLast \/ EntityDenied \/ EntityFailure \/ Publish
    \/ ScopeIncomplete \/ Recover

TypeOK ==
    /\ phase \in Phases
    /\ operation \in Operations
    /\ account \in Accounts
    /\ region \in Regions
    /\ eventPages \in 0..2
    /\ entityPages \in 0..2
    /\ eventCursor \in BOOLEAN
    /\ entityCursor \in BOOLEAN
    /\ pending \subseteq Events
    /\ visible \subseteq Events
    /\ currentStatus \in [Events -> Statuses]
    /\ failure \in FailureKinds
    /\ sourceComplete \in BOOLEAN
    /\ scopeComplete \in BOOLEAN

NoPartialPublication == visible # {} => phase = "idle" /\ sourceComplete /\ scopeComplete
NoFailurePublication == failure # "none" => visible = {}
AllFailuresUnavailable == failure # "none" => phase = "unavailable" /\ visible = {}
EventDenialUnavailable == failure = "denied" /\ operation = "events" => phase = "unavailable" /\ visible = {}
EntityDenialUnavailable == failure = "entity-denied" /\ operation = "entities" => phase = "unavailable" /\ visible = {}
EntitySourceFailureUnavailable == failure = "source" /\ phase = "unavailable" => visible = {}
CursorBounded == eventPages <= 2 /\ entityPages <= 2
CompleteEvidenceBeforePublish == visible # {} => eventPages = 2 /\ entityPages = 2
PublishedStatusSuperseded == visible # {} => currentStatus["event-1"] = "ongoing"
AccountRegionBound == account \in Accounts /\ region \in Regions
NoStaleAfterStart == phase = "events" => visible = {}
NoEventCursorWithoutStartedPage == eventCursor => phase = "events" /\ eventPages = 1
NoEntityCursorWithoutStartedPage == entityCursor => phase = "entities" /\ entityPages = 1

HappyWitness == phase = "idle" /\ operation = "entities" /\ visible = Events /\ eventPages = 2 /\ entityPages = 2
AdverseWitness == phase = "unavailable" /\ failure = "denied" /\ operation = "events" /\ visible = {}
EntityAdverseWitness == phase = "unavailable" /\ failure = "entity-denied" /\ operation = "entities" /\ visible = {}
EdgeWitness == phase = "unavailable" /\ failure = "cursor" /\ eventPages = 1 /\ visible = {}
RecoveryWitness == account = "a2" /\ region = "r2" /\ phase = "idle" /\ operation = "entities" /\ visible = Events /\ failure = "none" /\ eventPages = 2 /\ entityPages = 2 /\ currentStatus["event-1"] = "ongoing"
NotReachedHappy == ~HappyWitness
NotReachedAdverse == ~AdverseWitness
NotReachedEntityAdverse == ~EntityAdverseWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness

Spec == Init /\ [][Next]_vars
====
