---- MODULE FleetServiceShutdown ----
CONSTANTS
    Tasks, Server, Heartbeat,
    Binding, Running, Stopping, Joining, Done, Dead,
    NoTask, TaskRunning, EndedOk, EndedFailed, JoinedOk, JoinedFailed,
    BrokenEarlyRelease

ASSUME
    /\ Tasks = {Server, Heartbeat}
    /\ BrokenEarlyRelease \in BOOLEAN

VARIABLES phase, tasks, activeJob, abortRequested, releaseAttempted

vars == <<phase, tasks, activeJob, abortRequested, releaseAttempted>>

Init ==
    /\ phase = Binding
    /\ tasks = [t \in Tasks |-> NoTask]
    /\ activeJob = FALSE
    /\ abortRequested = FALSE
    /\ releaseAttempted = FALSE

AllTasksJoined ==
    \A t \in Tasks : tasks[t] \in {JoinedOk, JoinedFailed}

AllTasksReaped ==
    \A t \in Tasks : tasks[t] \in {NoTask, JoinedOk, JoinedFailed}

BindSuccess ==
    /\ phase = Binding
    /\ phase' = Running
    /\ tasks' = [t \in Tasks |-> TaskRunning]
    /\ UNCHANGED <<activeJob, abortRequested, releaseAttempted>>

BindFail ==
    /\ phase = Binding
    /\ phase' = Done
    /\ releaseAttempted' = TRUE
    /\ UNCHANGED <<tasks, activeJob, abortRequested>>

AdmitJob ==
    /\ phase = Running
    /\ ~activeJob
    /\ activeJob' = TRUE
    /\ UNCHANGED <<phase, tasks, abortRequested, releaseAttempted>>

JobCompletes ==
    /\ activeJob
    /\ phase \in {Running, Stopping}
    /\ ~abortRequested
    /\ activeJob' = FALSE
    /\ UNCHANGED <<phase, tasks, abortRequested, releaseAttempted>>

JobCancelled ==
    /\ activeJob
    /\ phase = Stopping
    /\ abortRequested
    /\ activeJob' = FALSE
    /\ UNCHANGED <<phase, tasks, abortRequested, releaseAttempted>>

RequestDrain ==
    /\ phase = Running
    /\ phase' = Stopping
    /\ UNCHANGED <<tasks, activeJob, abortRequested, releaseAttempted>>

RequestAbort ==
    /\ phase \in {Running, Stopping}
    /\ ~abortRequested
    /\ phase' = Stopping
    /\ abortRequested' = TRUE
    /\ UNCHANGED <<tasks, activeJob, releaseAttempted>>

TaskFail(t) ==
    /\ t \in Tasks
    /\ tasks[t] = TaskRunning
    /\ phase \in {Running, Stopping, Joining}
    /\ tasks' = [tasks EXCEPT ![t] = EndedFailed]
    /\ phase' = IF phase = Running THEN Stopping ELSE phase
    /\ abortRequested' = TRUE
    /\ UNCHANGED <<activeJob, releaseAttempted>>

TaskComplete(t) ==
    /\ t \in Tasks
    /\ phase = Joining
    /\ tasks[t] = TaskRunning
    /\ tasks' = [tasks EXCEPT ![t] = EndedOk]
    /\ UNCHANGED <<phase, activeJob, abortRequested, releaseAttempted>>

BeginJoin ==
    /\ phase = Stopping
    /\ ~activeJob
    /\ phase' = Joining
    /\ UNCHANGED <<tasks, activeJob, abortRequested, releaseAttempted>>

JoinTask(t) ==
    /\ t \in Tasks
    /\ phase = Joining
    /\ tasks[t] \in {EndedOk, EndedFailed}
    /\ tasks' = [tasks EXCEPT ![t] = IF tasks[t] = EndedFailed THEN JoinedFailed ELSE JoinedOk]
    /\ UNCHANGED <<phase, activeJob, abortRequested, releaseAttempted>>

Release ==
    /\ phase = Joining
    /\ ~releaseAttempted
    /\ (AllTasksJoined \/ (BrokenEarlyRelease /\ \E t \in Tasks : tasks[t] \in {JoinedOk, JoinedFailed}))
    /\ phase' = Done
    /\ releaseAttempted' = TRUE
    /\ UNCHANGED <<tasks, activeJob, abortRequested>>

ProcessDies ==
    /\ phase \notin {Done, Dead}
    /\ phase' = Dead
    /\ UNCHANGED <<tasks, activeJob, abortRequested, releaseAttempted>>

TerminalIdle ==
    /\ phase \in {Done, Dead}
    /\ UNCHANGED vars

Next ==
    \/ BindSuccess
    \/ BindFail
    \/ AdmitJob
    \/ JobCompletes
    \/ JobCancelled
    \/ RequestDrain
    \/ RequestAbort
    \/ \E t \in Tasks : TaskFail(t)
    \/ \E t \in Tasks : TaskComplete(t)
    \/ BeginJoin
    \/ \E t \in Tasks : JoinTask(t)
    \/ Release
    \/ ProcessDies
    \/ TerminalIdle

TypeOK ==
    /\ phase \in {Binding, Running, Stopping, Joining, Done, Dead}
    /\ tasks \in [Tasks -> {NoTask, TaskRunning, EndedOk, EndedFailed, JoinedOk, JoinedFailed}]
    /\ activeJob \in BOOLEAN
    /\ abortRequested \in BOOLEAN
    /\ releaseAttempted \in BOOLEAN

Safety ==
    /\ TypeOK
    /\ (releaseAttempted <=> phase = Done)
    /\ (releaseAttempted => AllTasksReaped)
    /\ (phase \in {Joining, Done} => ~activeJob)
    /\ (phase = Running => ~abortRequested /\ (\A t \in Tasks : tasks[t] = TaskRunning))
    /\ (phase \in {Stopping, Joining} => \A t \in Tasks : tasks[t] # NoTask)

AdmissionStops == [][(~activeJob /\ activeJob') => phase = Running]_vars

FairSpec ==
    /\ Init /\ [][Next]_vars
    /\ WF_vars(BindSuccess \/ BindFail)
    /\ WF_vars(JobCompletes \/ JobCancelled)
    /\ WF_vars(BeginJoin)
    /\ (\A t \in Tasks : WF_vars(TaskComplete(t)) /\ WF_vars(JoinTask(t)))
    /\ WF_vars(Release)

StopEventuallyFinishesOrDies ==
    (phase \in {Stopping, Joining}) ~> (phase \in {Done, Dead})

====
