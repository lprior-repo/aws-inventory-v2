------------------------ MODULE HarnessRuntimeReceipt ------------------------
EXTENDS TLC

CONSTANT SkipTimeoutReap
VARIABLES cause, phase, outcome, reaped

vars == <<cause, phase, outcome, reaped>>
Causes == {"ExitZero", "ExitNonzero", "TimeoutRelease", "SpawnIo",
           "WaitIo", "KillIo"}
Outcomes == {"None", "Ok", "CommandFailed", "Deadline", "Io"}

Init == /\ cause = "None" /\ phase = "Choose"
        /\ outcome = "None" /\ reaped = FALSE

Select ==
    /\ phase = "Choose"
    /\ cause' \in Causes
    /\ phase' = "Starting"
    /\ UNCHANGED <<outcome, reaped>>

Start ==
    /\ phase = "Starting"
    /\ phase' = IF cause = "SpawnIo" THEN "Done" ELSE "Waiting"
    /\ outcome' = IF cause = "SpawnIo" THEN "Io" ELSE "None"
    /\ UNCHANGED <<cause, reaped>>

Wait ==
    /\ phase = "Waiting"
    /\ phase' = IF cause \in {"TimeoutRelease", "KillIo"} /\ ~SkipTimeoutReap
                THEN "Reaping" ELSE "Done"
    /\ outcome' = CASE cause = "ExitZero" -> "Ok"
                    [] cause = "ExitNonzero" -> "CommandFailed"
                    [] cause = "WaitIo" -> "Io"
                    [] SkipTimeoutReap -> "Deadline"
                    [] OTHER -> "None"
    /\ reaped' = (cause \in {"ExitZero", "ExitNonzero"})
    /\ UNCHANGED cause

Reap ==
    /\ phase = "Reaping"
    /\ phase' = "Done"
    /\ outcome' = IF cause = "TimeoutRelease" THEN "Deadline" ELSE "Io"
    /\ reaped' = (cause = "TimeoutRelease")
    /\ UNCHANGED cause

Finish == /\ phase = "Done" /\ UNCHANGED vars

Next == Select \/ Start \/ Wait \/ Reap \/ Finish

TypeOK ==
    /\ phase \in {"Choose", "Starting", "Waiting", "Reaping", "Done"}
    /\ cause \in (Causes \cup {"None"}) /\ outcome \in Outcomes
    /\ reaped \in BOOLEAN

DeadlineAfterReap == (outcome = "Deadline") => reaped
ShowReceipt == (phase = "Done") => PrintT(<<"RUNTIME_RECEIPT", cause, outcome, reaped>>)
=============================================================================
