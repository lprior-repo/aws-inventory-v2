---- MODULE FleetService ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Owners, NoOwner, NoJob,
    NoState, Queued, Running, Complete, Partial, Cancelled, Failed,
    NoTask, TaskRunning, TaskDone, TaskFailed, TaskDead, TaskJoined,
    Server, Heartbeat, JobMonitor, Tasks,
    LeaseTicks, MaxClock, MaxEpoch, MaxAttempts, MaxFinishes,
    BrokenJobFence

ASSUME
    /\ Owners # {}
    /\ NoOwner \notin Owners
    /\ Tasks = {Server, Heartbeat, JobMonitor}
    /\ LeaseTicks \in 1..MaxClock
    /\ MaxClock \in Nat
    /\ MaxEpoch \in 1..MaxClock
    /\ MaxAttempts \in 1..3
    /\ MaxFinishes = 2

States == {NoState, Queued, Running, Complete, Partial, Cancelled, Failed}
TaskStates == {NoTask, TaskRunning, TaskDone, TaskFailed, TaskDead, TaskJoined}
TerminalStates == {Complete, Partial, Cancelled, Failed}
FinishOutcomes == {Complete, Partial, Failed, Cancelled}


VARIABLES
    now, serviceOwner, serviceEpoch, serviceUntil, accepting, localEpoch,
    jobState, attempt, claimOwner, claimEpoch, cancelRequested,
    jobCancelObserved, workDone, terminalCount, badFinishes,
    taskState, abortRequested, drainRequested, stopRequested, shutdownDone,
    reportCommitted

vars == <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
          localEpoch, jobState, attempt, claimOwner, claimEpoch,
          cancelRequested, jobCancelObserved, workDone, terminalCount,
          badFinishes, taskState, abortRequested, drainRequested,
          stopRequested, shutdownDone, reportCommitted>>

Init ==
    /\ now = 0
    /\ serviceOwner = NoOwner
    /\ serviceEpoch = 0
    /\ serviceUntil = 0
    /\ accepting = FALSE
    /\ localEpoch = [w \in Owners |-> 0]
    /\ jobState = NoState
    /\ attempt = 0
    /\ claimOwner = NoOwner
    /\ claimEpoch = 0
    /\ cancelRequested = FALSE
    /\ jobCancelObserved = FALSE
    /\ workDone = FALSE
    /\ terminalCount = 0
    /\ badFinishes = 0
    /\ taskState = [w \in Owners |-> [t \in Tasks |-> NoTask]]
    /\ abortRequested = [w \in Owners |-> FALSE]
    /\ drainRequested = FALSE
    /\ stopRequested = [w \in Owners |-> FALSE]
    /\ shutdownDone = [w \in Owners |-> FALSE]
    /\ reportCommitted = FALSE

ProcessAlive(w) ==
    \A t \in Tasks : taskState[w][t] # TaskDead

CurrentServiceFence(w) ==
    serviceOwner = w
    /\ localEpoch[w] = serviceEpoch
    /\ serviceUntil > now
    /\ ProcessAlive(w)

RecoverState ==
    IF cancelRequested THEN Cancelled
    ELSE IF attempt >= MaxAttempts THEN Failed
    ELSE Queued

RecoveredTerminalCount ==
    IF jobState = Running /\ RecoverState \in TerminalStates
    THEN terminalCount + 1
    ELSE terminalCount

AcquireService(w) ==
    /\ w \in Owners
    /\ ProcessAlive(w)
    /\ \A t \in Tasks : taskState[w][t] = NoTask
    /\ (serviceOwner = NoOwner \/ serviceUntil <= now)
    /\ serviceEpoch < MaxEpoch
    /\ serviceOwner' = w
    /\ serviceEpoch' = serviceEpoch + 1
    /\ localEpoch' = [localEpoch EXCEPT ![w] = serviceEpoch + 1]
    /\ serviceUntil' = now + LeaseTicks
    /\ accepting' = TRUE
    /\ jobState' = IF jobState = Running THEN RecoverState ELSE jobState
    /\ claimOwner' = IF jobState = Running THEN NoOwner ELSE claimOwner
    /\ claimEpoch' = IF jobState = Running THEN 0 ELSE claimEpoch
    /\ jobCancelObserved' = FALSE
    /\ workDone' = FALSE
    /\ terminalCount' = RecoveredTerminalCount
    /\ reportCommitted' = IF jobState = Running /\ RecoverState \in TerminalStates
                             THEN TRUE ELSE reportCommitted
    /\ UNCHANGED <<now, attempt, cancelRequested, badFinishes, taskState,
                    abortRequested, drainRequested, stopRequested,
                    shutdownDone>>

RenewService(w) ==
    /\ w \in Owners
    /\ CurrentServiceFence(w)
    /\ serviceUntil' = now + LeaseTicks
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, accepting, localEpoch,
                    jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, taskState, abortRequested,
                    drainRequested, stopRequested, shutdownDone,
                    reportCommitted>>

ReleaseService(w) ==
    /\ w \in Owners
    /\ ProcessAlive(w)
    /\ serviceOwner = w
    /\ localEpoch[w] = serviceEpoch
    /\ stopRequested[w]
    /\ jobState # Running
    /\ \A t \in Tasks : taskState[w][t] \in {NoTask, TaskJoined}
    /\ serviceOwner' = NoOwner
    /\ serviceUntil' = 0
    /\ accepting' = FALSE
    /\ UNCHANGED <<now, serviceEpoch, localEpoch, jobState, attempt,
                    claimOwner, claimEpoch, cancelRequested,
                    jobCancelObserved, workDone, terminalCount, badFinishes,
                    taskState, abortRequested, drainRequested, stopRequested,
                    shutdownDone, reportCommitted>>

FinishLocalShutdown(w) ==
    /\ w \in Owners
    /\ ProcessAlive(w)
    /\ stopRequested[w]
    /\ \A t \in Tasks : taskState[w][t] \in {NoTask, TaskJoined}
    /\ claimOwner # w
    /\ shutdownDone' = [shutdownDone EXCEPT ![w] = TRUE]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil,
                    accepting, localEpoch, jobState, attempt, claimOwner,
                    claimEpoch, cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, taskState, abortRequested,
                    drainRequested, stopRequested, reportCommitted>>

Submit ==
    /\ jobState = NoState
    /\ serviceOwner \in Owners
    /\ CurrentServiceFence(serviceOwner)
    /\ accepting
    /\ jobState' = Queued
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, taskState, abortRequested,
                    drainRequested, stopRequested, shutdownDone,
                    reportCommitted>>

StartTask(w, t) ==
    /\ w \in Owners
    /\ t \in {Server, Heartbeat}
    /\ serviceOwner = w
    /\ CurrentServiceFence(w)
    /\ ~stopRequested[w]
    /\ taskState[w][t] = NoTask
    /\ taskState' = [taskState EXCEPT ![w][t] = TaskRunning]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, abortRequested,
                    drainRequested, stopRequested, shutdownDone,
                    reportCommitted>>

ClaimJob(w) ==
    /\ w \in Owners
    /\ serviceOwner = w
    /\ CurrentServiceFence(w)
    /\ accepting
    /\ ~stopRequested[w]
    /\ jobState = Queued
    /\ attempt < MaxAttempts
    /\ jobState' = Running
    /\ attempt' = attempt + 1
    /\ claimOwner' = w
    /\ claimEpoch' = serviceEpoch
    /\ workDone' = FALSE
    /\ jobCancelObserved' = FALSE
    /\ taskState' = [taskState EXCEPT ![w][JobMonitor] = TaskRunning]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, cancelRequested, terminalCount,
                    badFinishes, abortRequested, drainRequested,
                    stopRequested, shutdownDone, reportCommitted>>

RetireExhausted ==
    /\ serviceOwner \in Owners
    /\ CurrentServiceFence(serviceOwner)
    /\ jobState = Queued
    /\ attempt >= MaxAttempts
    /\ jobState' = Failed
    /\ terminalCount' = terminalCount + 1
    /\ reportCommitted' = TRUE
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    badFinishes, taskState, abortRequested, drainRequested,
                    stopRequested, shutdownDone>>

RequestDrain ==
    /\ serviceOwner \in Owners
    /\ CurrentServiceFence(serviceOwner)
    /\ accepting
    /\ accepting' = FALSE
    /\ drainRequested' = TRUE
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, taskState, abortRequested,
                    stopRequested, shutdownDone, reportCommitted>>

RequestAbort(w) ==
    /\ w \in Owners
    /\ abortRequested[w] = FALSE
    /\ abortRequested' = [abortRequested EXCEPT ![w] = TRUE]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, taskState, drainRequested,
                    stopRequested, shutdownDone, reportCommitted>>

CancelJob ==
    /\ serviceOwner \in Owners
    /\ CurrentServiceFence(serviceOwner)
    /\ jobState \in {Queued, Running}
    /\ cancelRequested' = TRUE
    /\ jobState' = IF jobState = Queued THEN Cancelled ELSE jobState
    /\ terminalCount' = IF jobState = Queued THEN terminalCount + 1 ELSE terminalCount
    /\ reportCommitted' = IF jobState = Queued THEN TRUE ELSE reportCommitted
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil,
                    accepting, localEpoch, attempt, claimOwner, claimEpoch,
                    jobCancelObserved, workDone, badFinishes, taskState,
                    abortRequested, drainRequested, stopRequested,
                    shutdownDone>>

ObserveCancel(w) ==
    /\ ProcessAlive(w)
    /\ jobState = Running
    /\ claimOwner = w
    /\ (cancelRequested \/ abortRequested[w])
    /\ jobCancelObserved' = TRUE
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, workDone, terminalCount, badFinishes,
                    taskState, abortRequested, drainRequested,
                    stopRequested, shutdownDone, reportCommitted>>

WorkCompletes(w) ==
    /\ w \in Owners
    /\ ProcessAlive(w)
    /\ jobState = Running
    /\ claimOwner = w
    /\ workDone' = TRUE
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, terminalCount,
                    badFinishes, taskState, abortRequested, drainRequested,
                    stopRequested, shutdownDone, reportCommitted>>

FinishJob(w, outcome) ==
    /\ w \in Owners
    /\ outcome \in FinishOutcomes
    /\ jobState = Running
    /\ taskState[w][JobMonitor] = TaskRunning
    /\ claimOwner = w
    /\ claimEpoch = localEpoch[w]
    /\ CurrentServiceFence(w)
    /\ (workDone \/ jobCancelObserved \/ cancelRequested \/ abortRequested[w])
    /\ jobState' = IF cancelRequested \/ jobCancelObserved \/ abortRequested[w]
                     THEN Cancelled ELSE outcome
    /\ claimOwner' = NoOwner
    /\ claimEpoch' = 0
    /\ jobCancelObserved' = FALSE
    /\ terminalCount' = terminalCount + 1
    /\ reportCommitted' = TRUE
    /\ taskState' = [taskState EXCEPT ![w][JobMonitor] = TaskDone]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, attempt, cancelRequested, workDone,
                    badFinishes, abortRequested, drainRequested,
                    stopRequested, shutdownDone>>

AbandonClaim(w) ==
    /\ w \in Owners
    /\ jobState = Running
    /\ claimOwner = w
    /\ taskState[w][JobMonitor] \in {NoTask, TaskFailed, TaskJoined, TaskDead}
    /\ jobState' = IF cancelRequested THEN Cancelled ELSE Queued
    /\ terminalCount' = IF cancelRequested THEN terminalCount + 1 ELSE terminalCount
    /\ reportCommitted' = IF cancelRequested THEN TRUE ELSE reportCommitted
    /\ claimOwner' = NoOwner
    /\ claimEpoch' = 0
    /\ jobCancelObserved' = FALSE
    /\ workDone' = FALSE
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, attempt, cancelRequested, badFinishes,
                    abortRequested, drainRequested, stopRequested,
                    shutdownDone, taskState>>

StaleFinish(w) ==
    /\ BrokenJobFence
    /\ w \in Owners
    /\ jobState \in {Queued, Running}
    /\ taskState[w][JobMonitor] = TaskRunning
    /\ serviceOwner # w
    /\ jobState' = Complete
    /\ claimOwner' = NoOwner
    /\ claimEpoch' = 0
    /\ terminalCount' = terminalCount + 1
    /\ badFinishes' = badFinishes + 1
    /\ reportCommitted' = TRUE
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, attempt, cancelRequested,
                    jobCancelObserved, workDone, taskState, abortRequested,
                    drainRequested, stopRequested, shutdownDone>>

FailTask(w, t) ==
    /\ w \in Owners
    /\ t \in Tasks
    /\ taskState[w][t] = TaskRunning
    /\ taskState' = [taskState EXCEPT ![w][t] = TaskFailed]
    /\ abortRequested' = [abortRequested EXCEPT ![w] = TRUE]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, drainRequested,
                    stopRequested, shutdownDone, reportCommitted>>

ObserveLeaseLoss(w) ==
    /\ w \in Owners
    /\ ProcessAlive(w)
    /\ ~CurrentServiceFence(w)
    /\ \E t \in Tasks : taskState[w][t] = TaskRunning
    /\ ~abortRequested[w]
    /\ abortRequested' = [abortRequested EXCEPT ![w] = TRUE]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, taskState, drainRequested,
                    stopRequested, shutdownDone, reportCommitted>>

RequestStop(w) ==
    /\ w \in Owners
    /\ ProcessAlive(w)
    /\ ((serviceOwner = w /\ localEpoch[w] = serviceEpoch) \/ abortRequested[w])
    /\ (jobState # Running \/ abortRequested[w] \/ ~CurrentServiceFence(w))
    /\ stopRequested[w] = FALSE
    /\ stopRequested' = [stopRequested EXCEPT ![w] = TRUE]
    /\ accepting' = IF serviceOwner = w THEN FALSE ELSE accepting
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, taskState, abortRequested,
                    drainRequested, shutdownDone, reportCommitted>>

StopTask(w, t) ==
    /\ w \in Owners
    /\ ProcessAlive(w)
    /\ t \in Tasks
    /\ taskState[w][t] = TaskRunning
    /\ stopRequested[w]
    /\ (t # JobMonitor \/ jobState # Running \/ abortRequested[w]
        \/ serviceOwner # w \/ ~CurrentServiceFence(w))
    /\ taskState' = [taskState EXCEPT ![w][t] = TaskDone]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, abortRequested,
                    drainRequested, stopRequested, shutdownDone,
                    reportCommitted>>

JoinTask(w, t) ==
    /\ w \in Owners
    /\ ProcessAlive(w)
    /\ t \in Tasks
    /\ taskState[w][t] \in {TaskDone, TaskFailed}
    /\ taskState' = [taskState EXCEPT ![w][t] = TaskJoined]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, abortRequested,
                    drainRequested, stopRequested, shutdownDone,
                    reportCommitted>>

Crash(w) ==
    /\ w \in Owners
    /\ ProcessAlive(w)
    /\ ~shutdownDone[w]   \* once graceful shutdown finished the process exited; no crash afterwards
    /\ serviceOwner = w
    /\ serviceUntil > now
    /\ taskState' = [taskState EXCEPT ![w] = [t \in Tasks |-> TaskDead]]
    /\ abortRequested' = [abortRequested EXCEPT ![w] = TRUE]
    /\ stopRequested' = [stopRequested EXCEPT ![w] = TRUE]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil,
                    accepting, localEpoch, jobState, attempt, claimOwner,
                    claimEpoch, cancelRequested, jobCancelObserved,
                    workDone, terminalCount, badFinishes, drainRequested,
                    shutdownDone, reportCommitted>>

Restart(w) ==
    /\ w \in Owners
    /\ ~ProcessAlive(w)
    /\ taskState' = [taskState EXCEPT ![w] = [t \in Tasks |-> NoTask]]
    /\ abortRequested' = [abortRequested EXCEPT ![w] = FALSE]
    /\ stopRequested' = [stopRequested EXCEPT ![w] = FALSE]
    /\ shutdownDone' = [shutdownDone EXCEPT ![w] = FALSE]
    /\ UNCHANGED <<now, serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone, terminalCount,
                    badFinishes, drainRequested, reportCommitted>>

AdvanceTime ==
    /\ now < MaxClock
    /\ now' = now + 1
    /\ UNCHANGED <<serviceOwner, serviceEpoch, serviceUntil, accepting,
                    localEpoch, jobState, attempt, claimOwner, claimEpoch,
                    cancelRequested, jobCancelObserved, workDone,
                    terminalCount, badFinishes, taskState, abortRequested,
                    drainRequested, stopRequested, shutdownDone,
                    reportCommitted>>

Next ==
    \/ \E w \in Owners : AcquireService(w)
    \/ \E w \in Owners : RenewService(w)
    \/ \E w \in Owners : ReleaseService(w)
    \/ \E w \in Owners : FinishLocalShutdown(w)
    \/ Submit
    \/ \E w \in Owners : \E t \in {Server, Heartbeat} : StartTask(w, t)
    \/ \E w \in Owners : ClaimJob(w)
    \/ RetireExhausted
    \/ RequestDrain
    \/ \E w \in Owners : RequestAbort(w)
    \/ CancelJob
    \/ \E w \in Owners : ObserveCancel(w)
    \/ \E w \in Owners : WorkCompletes(w)
    \/ \E w \in Owners : \E o \in FinishOutcomes : FinishJob(w, o)
    \/ \E w \in Owners : AbandonClaim(w)
    \/ \E w \in Owners : StaleFinish(w)
    \/ \E w \in Owners : \E t \in Tasks : FailTask(w, t)
    \/ \E w \in Owners : ObserveLeaseLoss(w)
    \/ \E w \in Owners : RequestStop(w)
    \/ \E w \in Owners : \E t \in Tasks : StopTask(w, t)
    \/ \E w \in Owners : \E t \in Tasks : JoinTask(w, t)
    \/ \E w \in Owners : Crash(w)
    \/ \E w \in Owners : Restart(w)
    \/ AdvanceTime
    \/ UNCHANGED vars

TypeOK ==
    /\ now \in 0..MaxClock
    /\ serviceOwner \in Owners \cup {NoOwner}
    /\ serviceEpoch \in 0..MaxEpoch
    /\ serviceUntil \in Nat
    /\ accepting \in BOOLEAN
    /\ localEpoch \in [Owners -> 0..MaxEpoch]
    /\ jobState \in States
    /\ attempt \in 0..MaxAttempts
    /\ claimOwner \in Owners \cup {NoOwner}
    /\ claimEpoch \in 0..MaxEpoch
    /\ cancelRequested \in BOOLEAN
    /\ jobCancelObserved \in BOOLEAN
    /\ workDone \in BOOLEAN
    /\ terminalCount \in 0..MaxFinishes
    /\ badFinishes \in Nat
    /\ taskState \in [Owners -> [Tasks -> TaskStates]]
    /\ abortRequested \in [Owners -> BOOLEAN]
    /\ drainRequested \in BOOLEAN
    /\ stopRequested \in [Owners -> BOOLEAN]
    /\ shutdownDone \in [Owners -> BOOLEAN]
    /\ reportCommitted \in BOOLEAN

NoStaleJobFinish == badFinishes = 0
OneTerminalWrite == terminalCount <= 1
CancellationWins == cancelRequested /\ jobState \in TerminalStates => jobState = Cancelled
AttemptBound == attempt <= MaxAttempts
NoOwnerDoesNotAccept == serviceOwner = NoOwner => ~accepting
ReleaseAfterJoin ==
    \A w \in Owners : shutdownDone[w] =>
      \A t \in Tasks : taskState[w][t] \in {NoTask, TaskJoined}

Safety ==
    /\ TypeOK
    /\ NoStaleJobFinish
    /\ OneTerminalWrite
    /\ CancellationWins
    /\ AttemptBound
    /\ NoOwnerDoesNotAccept
    /\ ReleaseAfterJoin

FairSpec ==
    Init /\ [][Next]_vars
    /\ WF_vars(AdvanceTime)
    /\ WF_vars(RetireExhausted)
    /\ \A w \in Owners :
        WF_vars(AcquireService(w))
        /\ WF_vars(RenewService(w))
        /\ WF_vars(ClaimJob(w))
        /\ WF_vars(ObserveCancel(w))
        /\ WF_vars(ObserveLeaseLoss(w))
        /\ WF_vars(WorkCompletes(w))
        /\ WF_vars(FinishJob(w, Complete))
        /\ WF_vars(FinishJob(w, Partial))
        /\ WF_vars(FinishJob(w, Failed))
        /\ WF_vars(FinishJob(w, Cancelled))
        /\ WF_vars(RequestStop(w))
        /\ WF_vars(ReleaseService(w))
        /\ WF_vars(FinishLocalShutdown(w))
        /\ WF_vars(Restart(w))
        /\ WF_vars(AbandonClaim(w))
        /\ \A t \in Tasks :
            WF_vars(StartTask(w, t))
            /\ WF_vars(StopTask(w, t))
            /\ WF_vars(JoinTask(w, t))

ShutdownCompletes ==
    \A w \in Owners : stopRequested[w] ~> (shutdownDone[w] \/ ~ProcessAlive(w))
RunningJobSettlesOrRecovers ==
    jobState = Running ~> jobState \in {Queued, Complete, Partial, Cancelled, Failed}
EventuallyStableOwnersSettle ==
    (\A w \in Owners : <>[]ProcessAlive(w)) => RunningJobSettlesOrRecovers

Spec == Init /\ [][Next]_vars

====
