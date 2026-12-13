---- MODULE RetryElection ----
EXTENDS Naturals, Integers, FiniteSets

\* Models SharedResolver's in-flight Flight, cancellation-safe OnceCell
\* initializer replacement, Flight::recovery_at, and each caller's independent
\* deadline::connect Setup.retry_until. DNS/TCP details are abstracted to a
\* negative first lookup, pending confirmation sleep, and successful confirm.
CONSTANTS Budget, RecoveryDelay, MinimumSetup, MaxTime, ResetOnReelect
ASSUME /\ Budget \in Nat /\ Budget > RecoveryDelay + MinimumSetup
       /\ RecoveryDelay \in Nat /\ RecoveryDelay > 0
       /\ MinimumSetup \in Nat /\ MinimumSetup > 0
       /\ MaxTime \in Nat /\ MaxTime >= 2 * Budget
       /\ ResetOnReelect \in BOOLEAN

Callers == {"first", "waiter"}
NoTime == 0 - 1
NoOwner == "no-owner"
Phases == {"lookup", "negative", "sleep", "confirm", "replace", "done", "absent"}
VARIABLES now, active, joined, startAt, deadline, retryUntil, retryUsed,
          phase, flight, initOwner, sleepOwner, recoveryAt, originalAt,
          slept, checkAt
vars == <<now, active, joined, startAt, deadline, retryUntil, retryUsed,
          phase, flight, initOwner, sleepOwner, recoveryAt, originalAt,
          slept, checkAt>>

Init ==
    /\ now = 0
    /\ active = {"first"}
    /\ joined = {"first"}
    /\ startAt = [r \in Callers |-> IF r = "first" THEN 0 ELSE NoTime]
    /\ deadline = [r \in Callers |-> IF r = "first" THEN Budget ELSE NoTime]
    /\ retryUntil = [r \in Callers |->
          IF r = "first" THEN Budget - RecoveryDelay - MinimumSetup ELSE NoTime]
    /\ retryUsed = {}
    /\ phase = "lookup"
    /\ flight = TRUE
    /\ initOwner = "first"
    /\ sleepOwner = NoOwner
    /\ recoveryAt = NoTime
    /\ originalAt = NoTime
    /\ slept = {}
    /\ checkAt = [r \in Callers |-> NoTime]

JoinWaiter ==
    /\ flight /\ "waiter" \notin joined
    /\ now + Budget <= MaxTime
    /\ active' = active \cup {"waiter"}
    /\ joined' = joined \cup {"waiter"}
    /\ startAt' = [startAt EXCEPT !["waiter"] = now]
    /\ deadline' = [deadline EXCEPT !["waiter"] = now + Budget]
    /\ retryUntil' = [retryUntil EXCEPT
          !["waiter"] = now + Budget - RecoveryDelay - MinimumSetup]
    /\ UNCHANGED <<now, retryUsed, phase, flight, initOwner, sleepOwner,
                    recoveryAt, originalAt, slept, checkAt>>

Tick ==
    /\ now < MaxTime
    /\ now' = now + 1
    /\ UNCHANGED <<active, joined, startAt, deadline, retryUntil, retryUsed,
                    phase, flight, initOwner, sleepOwner, recoveryAt,
                    originalAt, slept, checkAt>>

NegativeLookup ==
    /\ flight /\ phase = "lookup" /\ initOwner \in active
    /\ phase' = "negative"
    /\ UNCHANGED <<now, active, joined, startAt, deadline, retryUntil,
                    retryUsed, flight, initOwner, sleepOwner, recoveryAt,
                    originalAt, slept, checkAt>>

\* A caller's own retry_until must leave its normal setup allowance after the
\* full possible wait. The first caller anchors recoveryAt once; replacement
\* initializers reuse that absolute instant and therefore wait only its tail.
BeginFirstDelay ==
    /\ flight /\ phase = "negative" /\ initOwner \in active
    /\ recoveryAt = NoTime
    /\ now <= retryUntil[initOwner]
    /\ now + RecoveryDelay + MinimumSetup <= deadline[initOwner]
    /\ phase' = "sleep"
    /\ sleepOwner' = initOwner
    /\ recoveryAt' = now + RecoveryDelay
    /\ originalAt' = now + RecoveryDelay
    /\ retryUsed' = retryUsed \cup {initOwner}
    /\ slept' = slept \cup {initOwner}
    /\ checkAt' = [checkAt EXCEPT ![initOwner] = now]
    /\ UNCHANGED <<now, active, joined, startAt, deadline, retryUntil,
                    flight, initOwner>>

ReuseRecoveryInstant ==
    /\ flight /\ phase = "negative" /\ initOwner \in active
    /\ recoveryAt # NoTime /\ now < recoveryAt
    /\ now <= retryUntil[initOwner]
    /\ now + RecoveryDelay + MinimumSetup <= deadline[initOwner]
    /\ phase' = "sleep"
    /\ sleepOwner' = initOwner
    /\ retryUsed' = retryUsed \cup {initOwner}
    /\ slept' = slept \cup {initOwner}
    /\ checkAt' = [checkAt EXCEPT ![initOwner] = now]
    /\ UNCHANGED <<now, active, joined, startAt, deadline, retryUntil,
                    flight, initOwner, recoveryAt, originalAt>>

SkipRecoveryWait ==
    /\ flight /\ phase = "negative" /\ initOwner \in active
    /\ recoveryAt # NoTime
    /\ now >= recoveryAt
    /\ phase' = "confirm"
    /\ retryUsed' = retryUsed \cup {initOwner}
    /\ sleepOwner' = NoOwner
    /\ UNCHANGED <<now, active, joined, startAt, deadline, retryUntil,
                    flight, initOwner, recoveryAt, originalAt, slept, checkAt>>

\* If this caller's own reserve has already run out, confirmation proceeds
\* immediately. It never inherits another caller's retry_until value.
SkipForCallerBudget ==
    /\ flight /\ phase = "negative" /\ initOwner \in active
    /\ now > retryUntil[initOwner]
    /\ phase' = "confirm"
    /\ retryUsed' = retryUsed \cup {initOwner}
    /\ sleepOwner' = NoOwner
    /\ UNCHANGED <<now, active, joined, startAt, deadline, retryUntil,
                    flight, initOwner, recoveryAt, originalAt, slept, checkAt>>

SleepUntilRecovery ==
    /\ flight /\ phase = "sleep" /\ sleepOwner = initOwner
    /\ sleepOwner \in active /\ now >= recoveryAt
    /\ phase' = "confirm"
    /\ sleepOwner' = NoOwner
    /\ UNCHANGED <<now, active, joined, startAt, deadline, retryUntil,
                    retryUsed, flight, initOwner, recoveryAt, originalAt,
                    slept, checkAt>>

ConfirmationSucceeds ==
    /\ flight /\ phase = "confirm" /\ initOwner \in active
    /\ now < deadline[initOwner]
    /\ phase' = "done"
    /\ flight' = FALSE
    /\ initOwner' = NoOwner
    /\ sleepOwner' = NoOwner
    /\ UNCHANGED <<now, active, joined, startAt, deadline, retryUntil,
                    retryUsed, recoveryAt, originalAt, slept, checkAt>>

CancelInitializer(r) ==
    /\ r \in active /\ r = initOwner
    /\ phase \in {"lookup", "negative", "sleep", "confirm"}
    /\ active' = active \ {r}
    /\ IF active \ {r} = {}
       THEN /\ flight' = FALSE
            /\ phase' = "absent"
            /\ initOwner' = NoOwner
            /\ sleepOwner' = NoOwner
            /\ recoveryAt' = NoTime
            /\ originalAt' = NoTime
       ELSE /\ flight' = TRUE
            /\ phase' = "replace"
            /\ initOwner' = NoOwner
            /\ sleepOwner' = NoOwner
            /\ UNCHANGED <<recoveryAt, originalAt>>
    /\ UNCHANGED <<now, joined, startAt, deadline, retryUntil, retryUsed,
                    slept, checkAt>>

CancelWaiter(r) ==
    /\ r \in active /\ r # initOwner
    /\ active' = active \ {r}
    /\ IF active \ {r} = {}
       THEN /\ flight' = FALSE
            /\ phase' = "absent"
            /\ initOwner' = NoOwner
            /\ sleepOwner' = NoOwner
            /\ recoveryAt' = NoTime
            /\ originalAt' = NoTime
       ELSE /\ UNCHANGED <<flight, phase, initOwner, sleepOwner,
                            recoveryAt, originalAt>>
    /\ UNCHANGED <<now, joined, startAt, deadline, retryUntil, retryUsed,
                    slept, checkAt>>

Reelect(r) ==
    /\ flight /\ phase = "replace" /\ r \in active
    /\ initOwner' = r
    /\ phase' = "lookup"
    /\ IF ResetOnReelect /\ recoveryAt # NoTime
       THEN recoveryAt' = now + RecoveryDelay
       ELSE UNCHANGED recoveryAt
    /\ UNCHANGED <<now, active, joined, startAt, deadline, retryUntil, flight,
                    retryUsed, sleepOwner, originalAt, slept, checkAt>>

ExpireCaller(r) ==
    /\ r \in active /\ now >= deadline[r]
    /\ IF r = initOwner THEN CancelInitializer(r) ELSE CancelWaiter(r)

FinishCaller(r) ==
    /\ r \in active /\ phase = "done"
    /\ active' = active \ {r}
    /\ IF active \ {r} = {}
       THEN /\ recoveryAt' = NoTime /\ originalAt' = NoTime
            /\ phase' = "absent"
       ELSE /\ UNCHANGED <<recoveryAt, originalAt, phase>>
    /\ UNCHANGED <<now, joined, startAt, deadline, retryUntil, retryUsed,
                    flight, initOwner, sleepOwner, slept, checkAt>>

Quiescent == active = {} /\ ~flight
Next == \/ JoinWaiter \/ Tick \/ NegativeLookup
        \/ BeginFirstDelay \/ ReuseRecoveryInstant \/ SkipRecoveryWait
        \/ SkipForCallerBudget \/ SleepUntilRecovery \/ ConfirmationSucceeds
        \/ \E r \in Callers : CancelInitializer(r) \/ CancelWaiter(r)
        \/ \E r \in Callers : Reelect(r) \/ ExpireCaller(r) \/ FinishCaller(r)
        \/ Quiescent /\ UNCHANGED vars

TypeOK ==
    /\ now \in 0..MaxTime
    /\ active \subseteq joined /\ joined \subseteq Callers
    /\ startAt \in [Callers -> (-1..MaxTime)]
    /\ deadline \in [Callers -> (-1..MaxTime)]
    /\ retryUntil \in [Callers -> (-1..MaxTime)]
    /\ retryUsed \subseteq joined
    /\ phase \in Phases /\ flight \in BOOLEAN
    /\ initOwner \in Callers \cup {NoOwner}
    /\ sleepOwner \in Callers \cup {NoOwner}
    /\ recoveryAt \in (-1..(MaxTime + RecoveryDelay))
    /\ originalAt \in (-1..(MaxTime + RecoveryDelay))
    /\ slept \subseteq joined
    /\ checkAt \in [Callers -> (-1..MaxTime)]

DeadlineFromJoin ==
    \A r \in joined : deadline[r] = startAt[r] + Budget
RetryReservePerCaller ==
    \A r \in joined : retryUntil[r] + RecoveryDelay + MinimumSetup = deadline[r]
EachSleepReserved ==
    \A r \in slept : checkAt[r] <= retryUntil[r]
                       /\ checkAt[r] + RecoveryDelay + MinimumSetup <= deadline[r]
RecoveryInstantPreserved ==
    recoveryAt = NoTime \/ recoveryAt = originalAt
NoCacheAfterAllLeave ==
    active # {} \/ ( /\ ~flight
                     /\ recoveryAt = NoTime
                     /\ originalAt = NoTime
                     /\ initOwner = NoOwner
                     /\ sleepOwner = NoOwner )
NoCancelledOwnerRemains ==
    /\ initOwner = NoOwner \/ initOwner \in active
    /\ sleepOwner = NoOwner \/ sleepOwner \in active

Spec == Init /\ [][Next]_vars
====
