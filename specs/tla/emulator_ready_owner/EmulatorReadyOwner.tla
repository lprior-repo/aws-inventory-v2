---- MODULE EmulatorReadyOwner ----
EXTENDS Naturals
CONSTANTS MaxAttempts, MaxTicks, AllowPartial, SkipExitCheck
VARIABLES phase, child, line, attempts, ticks, cause, observedLive, sampled
vars == <<phase, child, line, attempts, ticks, cause, observedLive, sampled>>

Init ==
    /\ phase = "Preflight" /\ child = "None" /\ line = "Empty"
    /\ attempts = 0 /\ ticks = 0 /\ cause = "None"
    /\ observedLive = FALSE /\ sampled = "Empty"

PreflightFailure ==
    /\ phase = "Preflight" /\ phase' = "ReturnedError" /\ cause' = "PreflightFailed"
    /\ UNCHANGED <<child, line, attempts, ticks, observedLive, sampled>>

Spawn ==
    /\ phase = "Preflight" /\ phase' = "Waiting" /\ child' = "Live"
    /\ UNCHANGED <<line, attempts, ticks, cause, observedLive, sampled>>

LogProgress ==
    /\ phase \in {"Waiting", "Scan"} /\ child = "Live" /\ line # "Valid"
    /\ line' \in {"Partial", "Invalid", "Valid"} \ {line}
    /\ UNCHANGED <<phase, child, attempts, ticks, cause, observedLive, sampled>>

ChildExit ==
    /\ phase \in {"Waiting", "Scan", "Ready"} /\ child = "Live"
    /\ child' = "Exited"
    /\ UNCHANGED <<phase, line, attempts, ticks, cause, observedLive, sampled>>

WallTick ==
    /\ phase = "Waiting" /\ ticks < MaxTicks /\ ticks' = ticks + 1
    /\ UNCHANGED <<phase, child, line, attempts, cause, observedLive, sampled>>

BudgetStop ==
    /\ phase = "Waiting"
    /\ attempts = MaxAttempts \/ ticks = MaxTicks
    /\ cause' = IF attempts = MaxAttempts THEN "AttemptBudget" ELSE "WallBudget"
    /\ phase' = "Cleanup"
    /\ UNCHANGED <<child, line, attempts, ticks, observedLive, sampled>>

StartPoll ==
    /\ phase = "Waiting" /\ attempts < MaxAttempts /\ ticks < MaxTicks
    /\ attempts' = attempts + 1
    /\ observedLive' = (child = "Live")
    /\ phase' = IF child = "Live" \/ SkipExitCheck THEN "Scan" ELSE "Cleanup"
    /\ cause' = IF phase' = "Cleanup" THEN "EarlyExit" ELSE cause
    /\ UNCHANGED <<child, line, ticks, sampled>>

Eligible == line = "Valid" \/ (AllowPartial /\ line = "Partial")
ScanSuccess ==
    /\ phase = "Scan" /\ Eligible /\ phase' = "Ready" /\ sampled' = line
    /\ UNCHANGED <<child, line, attempts, ticks, cause, observedLive>>

ScanRetry ==
    /\ phase = "Scan" /\ ~Eligible /\ phase' = "Waiting"
    /\ UNCHANGED <<child, line, attempts, ticks, cause, observedLive, sampled>>

ScanError ==
    /\ phase = "Scan" /\ phase' = "Cleanup" /\ cause' = "ReadError"
    /\ UNCHANGED <<child, line, attempts, ticks, observedLive, sampled>>

ExplicitStop ==
    /\ phase = "Ready" /\ phase' = "Cleanup" /\ cause' = "Stop"
    /\ UNCHANGED <<child, line, attempts, ticks, observedLive, sampled>>

CleanupAttempt ==
    /\ phase = "Cleanup"
    /\ child' \in {"Reaped", "CleanupUnconfirmed"}
    /\ phase' = IF cause = "Stop" THEN
                    IF child' = "Reaped" THEN "Stopped" ELSE "StopError"
                ELSE "ReturnedError"
    /\ UNCHANGED <<line, attempts, ticks, cause, observedLive, sampled>>

Terminal == phase \in {"ReturnedError", "Stopped", "StopError"}
Next == PreflightFailure \/ Spawn \/ LogProgress \/ ChildExit \/ WallTick
     \/ BudgetStop \/ StartPoll \/ ScanSuccess \/ ScanRetry \/ ScanError
     \/ ExplicitStop \/ CleanupAttempt \/ (Terminal /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"Preflight", "Waiting", "Scan", "Ready", "Cleanup",
                  "ReturnedError", "Stopped", "StopError"}
    /\ child \in {"None", "Live", "Exited", "Reaped", "CleanupUnconfirmed"}
    /\ line \in {"Empty", "Partial", "Invalid", "Valid"}
    /\ sampled \in {"Empty", "Partial", "Invalid", "Valid"}
    /\ attempts \in 0..MaxAttempts /\ ticks \in 0..MaxTicks
    /\ cause \in {"None", "PreflightFailed", "AttemptBudget", "WallBudget",
                  "EarlyExit", "ReadError", "Stop"}
ReadyWitness == phase = "Ready" => observedLive /\ sampled = "Valid"
NoPostSpawnErrorWithoutAttempt ==
    phase = "ReturnedError" /\ cause # "PreflightFailed" =>
        child \in {"Reaped", "CleanupUnconfirmed"}
SuccessfulStopReaped == phase = "Stopped" => child = "Reaped"
NoReadyAfterExit == ~(phase = "Ready" /\ child = "Exited")
NoBudgetCleanup == ~(phase = "ReturnedError" /\ cause \in {"AttemptBudget", "WallBudget"})
====
