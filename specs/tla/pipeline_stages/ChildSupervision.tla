---- MODULE ChildSupervision ----
EXTENDS Naturals

Phases == {"idle", "waiting", "killing", "classify", "cleanup", "validate", "done"}
Results == {"none", "Passed", "Failed", "TimedOut", "Cancelled"}
Outcomes == {"none", "Exited", "TimedOut", "Cancelled", "Unconfirmed"}

VARIABLES
    phase,
    child,
    pending,
    killSent,
    outcome,
    exitSuccess,
    response,
    workerPassed,
    result,
    cleanup

vars == <<phase, child, pending, killSent, outcome, exitSuccess, response, workerPassed, result, cleanup>>

Init ==
    /\ phase = "idle"
    /\ child = "none"
    /\ pending = "none"
    /\ killSent = FALSE
    /\ outcome = "none"
    /\ exitSuccess = FALSE
    /\ response = "absent"
    /\ workerPassed = FALSE
    /\ result = "none"
    /\ cleanup = "notrun"

VARIABLE dbWorkload
vars2 == <<vars, dbWorkload>>

Spawn ==
    /\ phase = "idle"
    /\ phase' = "waiting"
    /\ child' = "alive"
    /\ UNCHANGED <<pending, killSent, outcome, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

SpawnErr ==
    /\ phase = "idle"
    /\ phase' = "done"
    /\ result' = "Failed"
    /\ UNCHANGED <<child, pending, killSent, outcome, exitSuccess, response, workerPassed, cleanup, dbWorkload>>

ExitOwn ==
    /\ phase = "waiting"
    /\ child = "alive"
    /\ \E s \in BOOLEAN, wp \in BOOLEAN, resp \in {"absent", "ok"} :
        /\ child' = "reaped"
        /\ outcome' = "Exited"
        /\ exitSuccess' = s
        /\ workerPassed' = wp
        /\ response' = resp
        /\ phase' = "classify"
    /\ UNCHANGED <<pending, killSent, result, cleanup, dbWorkload>>

ExitErr ==
    /\ phase = "waiting"
    /\ child = "alive"
    /\ outcome' = "Unconfirmed"
    /\ phase' = "classify"
    /\ UNCHANGED <<child, pending, killSent, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

Trigger ==
    /\ phase = "waiting"
    /\ child = "alive"
    /\ \E r \in {"TimedOut", "Cancelled"} :
        /\ pending' = r
        /\ phase' = "killing"
    /\ UNCHANGED <<child, killSent, outcome, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

KillSignalErr ==
    /\ phase = "killing"
    /\ ~killSent
    /\ outcome' = "Unconfirmed"
    /\ phase' = "classify"
    /\ UNCHANGED <<child, pending, killSent, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

KillSignalled ==
    /\ phase = "killing"
    /\ ~killSent
    /\ killSent' = TRUE
    /\ UNCHANGED <<phase, child, pending, outcome, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

KillReaped ==
    /\ phase = "killing"
    /\ killSent
    /\ child = "alive"
    /\ child' = "reaped"
    /\ outcome' = pending
    /\ phase' = "classify"
    /\ UNCHANGED <<pending, killSent, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

KillTimeout ==
    /\ phase = "killing"
    /\ killSent
    /\ child = "alive"
    /\ outcome' = "Unconfirmed"
    /\ phase' = "classify"
    /\ UNCHANGED <<child, pending, killSent, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

ClassifyResult ==
    IF outcome \in {"TimedOut", "Cancelled"} THEN outcome
    ELSE IF outcome = "Exited" /\ response = "ok" /\ exitSuccess /\ workerPassed THEN "Passed"
    ELSE "Failed"

Classify ==
    /\ phase = "classify"
    /\ result' = ClassifyResult
    /\ phase' = "cleanup"
    /\ UNCHANGED <<child, pending, killSent, outcome, exitSuccess, response, workerPassed, cleanup, dbWorkload>>

Cleanup ==
    /\ phase = "cleanup"
    /\ IF ~dbWorkload
       THEN /\ cleanup' = "ok"
            /\ result' = result
       ELSE IF outcome = "Unconfirmed"
            THEN /\ cleanup' = "deferred"
                 /\ result' = "Failed"
            ELSE \E c \in {"ok", "failed"} :
                  /\ cleanup' = c
                  /\ result' = IF c = "failed" THEN "Failed" ELSE result
    /\ phase' = "validate"
    /\ UNCHANGED <<child, pending, killSent, outcome, exitSuccess, response, workerPassed, dbWorkload>>

Validate ==
    /\ phase = "validate"
    /\ \E r \in {result, "Failed"} :
        /\ result = "Passed" \/ r = result
        /\ result' = r
    /\ phase' = "done"
    /\ UNCHANGED <<child, pending, killSent, outcome, exitSuccess, response, workerPassed, cleanup, dbWorkload>>

Terminated == phase = "done" /\ UNCHANGED vars2

Next ==
    \/ Spawn \/ SpawnErr \/ ExitOwn \/ ExitErr \/ Trigger
    \/ KillSignalErr \/ KillSignalled \/ KillReaped \/ KillTimeout
    \/ Classify \/ Cleanup \/ Validate
    \/ Terminated

Init2 == Init /\ dbWorkload \in BOOLEAN

Spec == Init2 /\ [][Next]_vars2 /\ WF_vars2(Next)

TypeOK ==
    /\ phase \in Phases
    /\ child \in {"none", "alive", "reaped"}
    /\ pending \in {"none", "TimedOut", "Cancelled"}
    /\ killSent \in BOOLEAN
    /\ outcome \in Outcomes
    /\ exitSuccess \in BOOLEAN
    /\ response \in {"absent", "ok"}
    /\ workerPassed \in BOOLEAN
    /\ result \in Results
    /\ cleanup \in {"notrun", "ok", "failed", "deferred"}
    /\ dbWorkload \in BOOLEAN

KilledAndReapedOnTimeout ==
    outcome \in {"TimedOut", "Cancelled"} => (killSent /\ child = "reaped")

KillReapedReportsTrigger ==
    (killSent /\ child = "reaped") => outcome = pending

ReapedUnlessUnconfirmed ==
    (outcome # "none" /\ outcome # "Unconfirmed") => child = "reaped"

CleanupOnlyAfterReap ==
    (dbWorkload /\ cleanup \in {"ok", "failed"}) => child = "reaped"

DeferredOnlyWhenUnconfirmed ==
    cleanup = "deferred" => (dbWorkload /\ outcome = "Unconfirmed")

PassedIsWitnessed ==
    result = "Passed" =>
        (outcome = "Exited" /\ exitSuccess /\ workerPassed /\ response = "ok")

PassedNeedsCleanup ==
    (phase = "done" /\ result = "Passed" /\ dbWorkload) => cleanup = "ok"

ResultAfterClassify == (result # "none") => (phase \in {"cleanup", "validate", "done"})
ResultIffDone == (phase = "done") => (result # "none")

EventuallyDone == <>(phase = "done")
KillEventuallyResolves == (phase = "killing") ~> (phase = "classify")

=============================================================================
