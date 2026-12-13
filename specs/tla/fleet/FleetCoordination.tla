---- MODULE FleetCoordination ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Workers, ExternalOwner, NoOwner,
    NoReport, Contract, OtherContract,
    Idle, Running, Draining, Finalizing, Finished,
    Complete, Failed, Cancelled,
    Free, Reserved, Retained, Leaked,
    QuotaKeys, QuotaCapacity, AttemptCapacity, MaxPages,
    LeaseDuration, WorkLeaseDuration, MaxClock, MaxEpoch,
    BrokenCoordinatorFence, BrokenWorkFence, BrokenQuotaReturn

ASSUME
    /\ Workers # {}
    /\ ExternalOwner \notin Workers
    /\ NoOwner \notin Workers \cup {ExternalOwner}
    /\ QuotaKeys # {}
    /\ QuotaCapacity \in 1..Cardinality(QuotaKeys)
    /\ AttemptCapacity \in 1..Cardinality(Workers)
    /\ MaxPages \in 1..2
    /\ LeaseDuration \in 1..MaxClock
    /\ WorkLeaseDuration \in 1..MaxClock
    /\ MaxClock \in Nat
    /\ MaxEpoch \in Nat

Actors == Workers \cup {ExternalOwner}
Owners == Actors \cup {NoOwner}
Phases == {Idle, Running, Draining, Finalizing, Finished}
Results == {NoReport, Complete, Failed, Cancelled}
QuotaPhases == {Free, Reserved, Retained, Leaked}

VARIABLES
    now,
    coordinatorOwner, coordinatorEpoch, coordinatorUntil,
    localPhase, localEpoch, localResult, parentCancelled,
    workOwner, workEpoch, workUntil,
    pageInFlight, pageGeneration, pageObserved, pageWrites, staleWrites,
    badAdmissions,
    quotaPhase, quotaOwner,
    attemptHolders,
    refreshHolders, refreshAdmitted

vars == <<
    now,
    coordinatorOwner, coordinatorEpoch, coordinatorUntil,
    localPhase, localEpoch, localResult, parentCancelled,
    workOwner, workEpoch, workUntil,
    pageInFlight, pageGeneration, pageObserved, pageWrites, staleWrites,
    badAdmissions,
    quotaPhase, quotaOwner,
    attemptHolders,
    refreshHolders, refreshAdmitted
>>

Init ==
    /\ now = 0
    /\ coordinatorOwner = NoOwner
    /\ coordinatorEpoch = 0
    /\ coordinatorUntil = 0
    /\ localPhase = [w \in Workers |-> Idle]
    /\ localEpoch = [w \in Workers |-> 0]
    /\ localResult = [w \in Workers |-> NoReport]
    /\ parentCancelled = FALSE
    /\ workOwner = NoOwner
    /\ workEpoch = 0
    /\ workUntil = 0
    /\ pageInFlight = [w \in Workers |-> FALSE]
    /\ pageGeneration = [w \in Workers |-> 0]
    /\ pageObserved = [w \in Workers |-> 0]
    /\ pageWrites = 0
    /\ staleWrites = 0
    /\ badAdmissions = 0
    /\ quotaPhase = [q \in QuotaKeys |-> Free]
    /\ quotaOwner = [q \in QuotaKeys |-> NoOwner]
    /\ attemptHolders = {}
    /\ refreshHolders = {}
    /\ refreshAdmitted = 0

CurrentFence(w) ==
    coordinatorOwner = w
    /\ localEpoch[w] = coordinatorEpoch
    /\ coordinatorUntil > now

TryAcquire(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Idle
    /\ (coordinatorOwner = NoOwner \/ coordinatorUntil <= now)
    /\ coordinatorEpoch < MaxEpoch
    /\ coordinatorOwner' = w
    /\ coordinatorEpoch' = coordinatorEpoch + 1
    /\ coordinatorUntil' = now + LeaseDuration
    /\ localPhase' = [localPhase EXCEPT ![w] = Running]
    /\ localEpoch' = [localEpoch EXCEPT ![w] = coordinatorEpoch + 1]
    /\ localResult' = [localResult EXCEPT ![w] = NoReport]
    /\ UNCHANGED <<now, parentCancelled, workOwner, workEpoch, workUntil,
                    pageInFlight, pageGeneration, pageObserved, pageWrites,
                    staleWrites, badAdmissions, quotaPhase, quotaOwner,
                    attemptHolders, refreshHolders, refreshAdmitted>>

RetrySameOwner(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Idle
    /\ coordinatorOwner = w
    /\ coordinatorUntil > now
    /\ localPhase' = [localPhase EXCEPT ![w] = Running]
    /\ localEpoch' = [localEpoch EXCEPT ![w] = coordinatorEpoch]
    /\ localResult' = [localResult EXCEPT ![w] = NoReport]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    parentCancelled, workOwner, workEpoch, workUntil,
                    pageInFlight, pageGeneration, pageObserved, pageWrites,
                    staleWrites, badAdmissions, quotaPhase, quotaOwner,
                    attemptHolders, refreshHolders, refreshAdmitted>>

Busy(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Idle
    /\ coordinatorOwner \in Actors
    /\ coordinatorOwner # w
    /\ coordinatorUntil > now
    /\ localPhase' = [localPhase EXCEPT ![w] = Finished]
    /\ localResult' = [localResult EXCEPT ![w] = Failed]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localEpoch, parentCancelled, workOwner, workEpoch, workUntil,
                    pageInFlight, pageGeneration, pageObserved, pageWrites,
                    staleWrites, badAdmissions, quotaPhase, quotaOwner,
                    attemptHolders, refreshHolders, refreshAdmitted>>

ExternalTakeover ==
    /\ coordinatorOwner \in Actors
    /\ coordinatorUntil <= now
    /\ coordinatorEpoch < MaxEpoch
    /\ coordinatorOwner' = ExternalOwner
    /\ coordinatorEpoch' = coordinatorEpoch + 1
    /\ coordinatorUntil' = now + LeaseDuration
    /\ UNCHANGED <<now, localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight, pageGeneration,
                    pageObserved, pageWrites, staleWrites, badAdmissions,
                    quotaPhase, quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

Renew(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Running
    /\ CurrentFence(w)
    /\ coordinatorUntil' = IF coordinatorUntil > now + LeaseDuration
                            THEN coordinatorUntil ELSE now + LeaseDuration
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, localPhase,
                    localEpoch, localResult, parentCancelled, workOwner,
                    workEpoch, workUntil, pageInFlight, pageGeneration,
                    pageObserved, pageWrites, staleWrites, badAdmissions,
                    quotaPhase, quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

RequestParentCancel ==
    /\ parentCancelled = FALSE
    /\ parentCancelled' = TRUE
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, workOwner, workEpoch,
                    workUntil, pageInFlight, pageGeneration, pageObserved,
                    pageWrites, staleWrites, badAdmissions, quotaPhase,
                    quotaOwner, attemptHolders, refreshHolders, refreshAdmitted>>

ObserveCancel(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Running
    /\ parentCancelled
    /\ localPhase' = [localPhase EXCEPT ![w] = Draining]
    /\ localResult' = [localResult EXCEPT ![w] = Cancelled]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localEpoch, parentCancelled, workOwner, workEpoch, workUntil,
                    pageInFlight, pageGeneration, pageObserved, pageWrites,
                    staleWrites, badAdmissions, quotaPhase, quotaOwner,
                    attemptHolders, refreshHolders, refreshAdmitted>>

ObserveLeaseLoss(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Running
    /\ ~CurrentFence(w)
    /\ localPhase' = [localPhase EXCEPT ![w] = Draining]
    /\ localResult' = [localResult EXCEPT ![w] = Failed]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localEpoch, parentCancelled, workOwner, workEpoch, workUntil,
                    pageInFlight, pageGeneration, pageObserved, pageWrites,
                    staleWrites, badAdmissions, quotaPhase, quotaOwner,
                    attemptHolders, refreshHolders, refreshAdmitted>>

ClaimWork(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Running
    /\ (workOwner = NoOwner \/ workUntil <= now)
    /\ (CurrentFence(w) \/ (BrokenCoordinatorFence /\ coordinatorEpoch > localEpoch[w]))
    /\ workEpoch < MaxEpoch
    /\ workOwner' = w
    /\ workEpoch' = workEpoch + 1
    /\ workUntil' = now + WorkLeaseDuration
    /\ badAdmissions' = IF CurrentFence(w) THEN badAdmissions ELSE badAdmissions + 1
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    pageInFlight, pageGeneration, pageObserved, pageWrites,
                    staleWrites, quotaPhase, quotaOwner, attemptHolders,
                    refreshHolders, refreshAdmitted>>
RenewWorkLease(w) ==
    /\ w \in Workers
    /\ workOwner = w
    /\ workUntil > now
    /\ workUntil' = IF workUntil > now + WorkLeaseDuration
                       THEN workUntil ELSE now + WorkLeaseDuration
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, pageInFlight, pageGeneration,
                    pageObserved, pageWrites, staleWrites, badAdmissions,
                    quotaPhase, quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

AcquireAttempt(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Running
    /\ w \notin attemptHolders
    /\ Cardinality(attemptHolders) < AttemptCapacity
    /\ attemptHolders' = attemptHolders \cup {w}
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight,
                    pageGeneration, pageObserved, pageWrites, staleWrites,
                    badAdmissions, quotaPhase, quotaOwner, refreshHolders,
                    refreshAdmitted>>

StartPage(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Running
    /\ w \in attemptHolders
    /\ workOwner = w
    /\ workUntil > now
    /\ pageWrites < MaxPages
    /\ (CurrentFence(w) \/ BrokenCoordinatorFence)
    /\ pageInFlight' = [pageInFlight EXCEPT ![w] = TRUE]
    /\ pageGeneration' = [pageGeneration EXCEPT ![w] = workEpoch]
    /\ pageObserved' = [pageObserved EXCEPT ![w] = now]
    /\ badAdmissions' = IF CurrentFence(w) THEN badAdmissions ELSE badAdmissions + 1
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageWrites, staleWrites,
                    quotaPhase, quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

ApiResponse(w) ==
    /\ w \in Workers
    /\ w \in attemptHolders
    /\ attemptHolders' = attemptHolders \ {w}
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight,
                    pageGeneration, pageObserved, pageWrites, staleWrites,
                    badAdmissions, quotaPhase, quotaOwner, refreshHolders,
                    refreshAdmitted>>

CommitPage(w) ==
    /\ w \in Workers
    /\ localPhase[w] \in {Running, Draining}
    /\ pageInFlight[w]
    /\ workOwner = w
    /\ pageGeneration[w] = workEpoch
    /\ workUntil > now
    /\ pageObserved[w] < workUntil
    /\ pageInFlight' = [pageInFlight EXCEPT ![w] = FALSE]
    /\ pageWrites' = pageWrites + 1
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageGeneration,
                    pageObserved, staleWrites, badAdmissions, quotaPhase,
                    quotaOwner, attemptHolders, refreshHolders, refreshAdmitted>>

CommitStalePage(w) ==
    /\ BrokenWorkFence
    /\ w \in Workers
    /\ localPhase[w] \in {Running, Draining}
    /\ pageInFlight[w]
    /\ (workOwner # w \/ pageGeneration[w] # workEpoch
        \/ pageObserved[w] >= workUntil \/ workUntil <= now)
    /\ pageWrites' = pageWrites + 1
    /\ pageInFlight' = [pageInFlight EXCEPT ![w] = FALSE]
    /\ staleWrites' = staleWrites + 1
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageGeneration,
                    pageObserved, badAdmissions, quotaPhase, quotaOwner,
                    attemptHolders, refreshHolders, refreshAdmitted>>

TakeWorkLease ==
    /\ workOwner \in Actors
    /\ workUntil <= now
    /\ workEpoch < MaxEpoch
    /\ workOwner' = ExternalOwner
    /\ workEpoch' = workEpoch + 1
    /\ workUntil' = now + WorkLeaseDuration
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    pageInFlight, pageGeneration, pageObserved, pageWrites,
                    staleWrites, badAdmissions, quotaPhase, quotaOwner,
                    attemptHolders, refreshHolders, refreshAdmitted>>
ReleaseWorkLease(w) ==
    /\ w \in Workers
    /\ workOwner = w
    /\ localPhase[w] \in {Finalizing, Finished}
    /\ ~pageInFlight[w]
    /\ workOwner' = NoOwner
    /\ workUntil' = 0
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workEpoch, pageInFlight, pageGeneration, pageObserved,
                    pageWrites, staleWrites, badAdmissions, quotaPhase,
                    quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

AbortStalePage(w) ==
    /\ w \in Workers
    /\ pageInFlight[w]
    /\ (workOwner # w \/ pageGeneration[w] # workEpoch \/ workUntil <= now)
    /\ pageInFlight' = [pageInFlight EXCEPT ![w] = FALSE]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageGeneration,
                    pageObserved, pageWrites, staleWrites, badAdmissions,
                    quotaPhase, quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

ReserveQuota(w, q) ==
    /\ w \in Workers
    /\ q \in QuotaKeys
    /\ localPhase[w] = Running
    /\ quotaPhase[q] = Free
    /\ Cardinality({k \in QuotaKeys : quotaPhase[k] \in {Reserved, Retained}}) < QuotaCapacity
    /\ quotaPhase' = [quotaPhase EXCEPT ![q] = Reserved]
    /\ quotaOwner' = [quotaOwner EXCEPT ![q] = w]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight,
                    pageGeneration, pageObserved, pageWrites, staleWrites,
                    badAdmissions, attemptHolders, refreshHolders,
                    refreshAdmitted>>

RetainQuota(w, q) ==
    /\ w \in Workers
    /\ q \in QuotaKeys
    /\ quotaPhase[q] = Reserved
    /\ quotaOwner[q] = w
    /\ quotaPhase' = [quotaPhase EXCEPT ![q] = Retained]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight,
                    pageGeneration, pageObserved, pageWrites, staleWrites,
                    badAdmissions, quotaOwner, attemptHolders,
                    refreshHolders, refreshAdmitted>>

ReturnReservedQuota(w, q) ==
    /\ w \in Workers
    /\ q \in QuotaKeys
    /\ quotaPhase[q] = Reserved
    /\ quotaOwner[q] = w
    /\ quotaPhase' = [quotaPhase EXCEPT ![q] = IF BrokenQuotaReturn THEN Leaked ELSE Free]
    /\ quotaOwner' = [quotaOwner EXCEPT ![q] = NoOwner]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight,
                    pageGeneration, pageObserved, pageWrites, staleWrites,
                    badAdmissions, attemptHolders, refreshHolders,
                    refreshAdmitted>>

EvictQuota(w, q) ==
    /\ w \in Workers
    /\ q \in QuotaKeys
    /\ quotaPhase[q] = Retained
    /\ quotaOwner[q] = w
    /\ quotaPhase' = [quotaPhase EXCEPT ![q] = IF BrokenQuotaReturn THEN Leaked ELSE Free]
    /\ quotaOwner' = [quotaOwner EXCEPT ![q] = NoOwner]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight,
                    pageGeneration, pageObserved, pageWrites, staleWrites,
                    badAdmissions, attemptHolders, refreshHolders,
                    refreshAdmitted>>

AdmitRefresh(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Running
    /\ ~parentCancelled
    /\ w \notin refreshHolders
    /\ refreshHolders' = refreshHolders \cup {w}
    /\ refreshAdmitted' = refreshAdmitted + 1
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight,
                    pageGeneration, pageObserved, pageWrites, staleWrites,
                    badAdmissions, quotaPhase, quotaOwner, attemptHolders>>

FinishRefresh(w) ==
    /\ w \in refreshHolders
    /\ refreshHolders' = refreshHolders \ {w}
    /\ refreshAdmitted' = refreshAdmitted - 1
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight,
                    pageGeneration, pageObserved, pageWrites, staleWrites,
                    badAdmissions, quotaPhase, quotaOwner, attemptHolders>>

FinishWork(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Running
    /\ ~pageInFlight[w]
    /\ w \notin attemptHolders
    /\ w \notin refreshHolders
    /\ localPhase' = [localPhase EXCEPT ![w] = Finalizing]
    /\ localResult' = [localResult EXCEPT ![w] = Complete]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localEpoch, parentCancelled, workOwner, workEpoch,
                    workUntil, pageInFlight, pageGeneration, pageObserved,
                    pageWrites, staleWrites, badAdmissions, quotaPhase,
                    quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

FinishDrain(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Draining
    /\ ~pageInFlight[w]
    /\ w \notin attemptHolders
    /\ w \notin refreshHolders
    /\ localPhase' = [localPhase EXCEPT ![w] = Finalizing]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localEpoch, localResult, parentCancelled, workOwner,
                    workEpoch, workUntil, pageInFlight, pageGeneration,
                    pageObserved, pageWrites, staleWrites, badAdmissions,
                    quotaPhase, quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

ReleaseCoordinator(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Finalizing
    /\ coordinatorOwner = w
    /\ localEpoch[w] = coordinatorEpoch
    /\ coordinatorUntil' = 0
    /\ localPhase' = [localPhase EXCEPT ![w] = Finished]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, localEpoch,
                    localResult, parentCancelled, workOwner, workEpoch,
                    workUntil, pageInFlight, pageGeneration, pageObserved,
                    pageWrites, staleWrites, badAdmissions, quotaPhase,
                    quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

ReleaseLostCoordinator(w) ==
    /\ w \in Workers
    /\ localPhase[w] = Finalizing
    /\ (coordinatorOwner # w \/ localEpoch[w] # coordinatorEpoch)
    /\ localPhase' = [localPhase EXCEPT ![w] = Finished]
    /\ localResult' = [localResult EXCEPT ![w] = Failed]
    /\ UNCHANGED <<now, coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localEpoch, parentCancelled, workOwner, workEpoch,
                    workUntil, pageInFlight, pageGeneration, pageObserved,
                    pageWrites, staleWrites, badAdmissions, quotaPhase,
                    quotaOwner, attemptHolders, refreshHolders,
                    refreshAdmitted>>

AdvanceTime ==
    /\ now < MaxClock
    /\ now' = now + 1
    /\ UNCHANGED <<coordinatorOwner, coordinatorEpoch, coordinatorUntil,
                    localPhase, localEpoch, localResult, parentCancelled,
                    workOwner, workEpoch, workUntil, pageInFlight,
                    pageGeneration, pageObserved, pageWrites, staleWrites,
                    badAdmissions, quotaPhase, quotaOwner, attemptHolders,
                    refreshHolders, refreshAdmitted>>

Next ==
    \/ AdvanceTime
    \/ \E w \in Workers : TryAcquire(w)
    \/ \E w \in Workers : RetrySameOwner(w)
    \/ \E w \in Workers : Busy(w)
    \/ ExternalTakeover
    \/ \E w \in Workers : Renew(w)
    \/ RequestParentCancel
    \/ \E w \in Workers : ObserveCancel(w)
    \/ \E w \in Workers : ObserveLeaseLoss(w)
    \/ \E w \in Workers : ClaimWork(w)
    \/ \E w \in Workers : RenewWorkLease(w)
    \/ \E w \in Workers : AcquireAttempt(w)
    \/ \E w \in Workers : StartPage(w)
    \/ \E w \in Workers : ApiResponse(w)
    \/ \E w \in Workers : CommitPage(w)
    \/ \E w \in Workers : CommitStalePage(w)
    \/ \E w \in Workers : AbortStalePage(w)
    \/ TakeWorkLease
    \/ \E w \in Workers : ReleaseWorkLease(w)
    \/ \E w \in Workers : \E q \in QuotaKeys : ReserveQuota(w, q)
    \/ \E w \in Workers : \E q \in QuotaKeys : RetainQuota(w, q)
    \/ \E w \in Workers : \E q \in QuotaKeys : ReturnReservedQuota(w, q)
    \/ \E w \in Workers : \E q \in QuotaKeys : EvictQuota(w, q)
    \/ \E w \in Workers : AdmitRefresh(w)
    \/ \E w \in Workers : FinishRefresh(w)
    \/ \E w \in Workers : FinishWork(w)
    \/ \E w \in Workers : FinishDrain(w)
    \/ \E w \in Workers : ReleaseCoordinator(w)
    \/ \E w \in Workers : ReleaseLostCoordinator(w)
    \/ UNCHANGED vars

TypeOK ==
    /\ now \in 0..MaxClock
    /\ coordinatorOwner \in Owners
    /\ coordinatorEpoch \in 0..MaxEpoch
    /\ coordinatorUntil \in Nat
    /\ localPhase \in [Workers -> Phases]
    /\ localEpoch \in [Workers -> 0..MaxEpoch]
    /\ localResult \in [Workers -> Results]
    /\ parentCancelled \in BOOLEAN
    /\ workOwner \in Owners
    /\ workEpoch \in 0..MaxEpoch
    /\ workUntil \in Nat
    /\ pageInFlight \in [Workers -> BOOLEAN]
    /\ pageGeneration \in [Workers -> 0..MaxEpoch]
    /\ pageObserved \in [Workers -> Nat]
    /\ pageWrites \in 0..MaxPages
    /\ staleWrites \in 0..1
    /\ badAdmissions \in 0..1
    /\ quotaPhase \in [QuotaKeys -> QuotaPhases]
    /\ quotaOwner \in [QuotaKeys -> Owners]
    /\ attemptHolders \subseteq Workers
    /\ refreshHolders \subseteq Workers
    /\ refreshAdmitted \in 0..Cardinality(Workers)

CoordinatorOwnerIsUnique == coordinatorOwner \in Owners
NoUnfencedWorkAdmission == badAdmissions = 0
NoStaleWorkLeaseWrite == staleWrites = 0
QuotaConservation ==
    Cardinality({q \in QuotaKeys : quotaPhase[q] = Free})
      + Cardinality({q \in QuotaKeys : quotaPhase[q] = Reserved})
      + Cardinality({q \in QuotaKeys : quotaPhase[q] = Retained})
      = Cardinality(QuotaKeys)
QuotaCapacityRespected ==
    Cardinality({q \in QuotaKeys : quotaPhase[q] \in {Reserved, Retained}})
      <= QuotaCapacity
AttemptPermitConservation == Cardinality(attemptHolders) <= AttemptCapacity
RefreshPermitConservation == refreshAdmitted = Cardinality(refreshHolders)
FinishedOwnsNoTransientPermit ==
    \A w \in Workers :
      localPhase[w] = Finished => w \notin attemptHolders /\ w \notin refreshHolders

Safety ==
    /\ TypeOK
    /\ CoordinatorOwnerIsUnique
    /\ NoUnfencedWorkAdmission
    /\ NoStaleWorkLeaseWrite
    /\ QuotaConservation
    /\ QuotaCapacityRespected
    /\ AttemptPermitConservation
    /\ RefreshPermitConservation
    /\ FinishedOwnsNoTransientPermit

FairSpec ==
    Init /\ [][Next]_vars
    /\ WF_vars(AdvanceTime)
    /\ WF_vars(RequestParentCancel)
    /\ \A w \in Workers :
        WF_vars(TryAcquire(w))
        /\ WF_vars(ExternalTakeover)
        /\ WF_vars(Renew(w))
        /\ WF_vars(RenewWorkLease(w))
        /\ WF_vars(ObserveCancel(w))
        /\ WF_vars(ObserveLeaseLoss(w))
        /\ WF_vars(ClaimWork(w))
        \* An outstanding HTTP attempt settles or times out and releases its permit.
        /\ WF_vars(ApiResponse(w))
        /\ WF_vars(CommitPage(w))
        /\ WF_vars(AbortStalePage(w))
        /\ WF_vars(FinishRefresh(w))
        /\ WF_vars(FinishWork(w))
        /\ WF_vars(FinishDrain(w))
        /\ WF_vars(ReleaseWorkLease(w))
        /\ WF_vars(ReleaseCoordinator(w))
        /\ WF_vars(ReleaseLostCoordinator(w))

DrainEventuallyFinishes ==
    \A w \in Workers :
      (localPhase[w] = Draining) ~> (localPhase[w] \in {Finalizing, Finished})

Spec == Init /\ [][Next]_vars

====
