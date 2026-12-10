---- MODULE FleetDeadlineObserver ----
EXTENDS Naturals, TLC

CONSTANTS
    NoTask, Watching, Completed, Joined, Aborted,
    MaxClock, DeadlineAt, BrokenDrop

ASSUME
    /\ MaxClock \in Nat
    /\ DeadlineAt \in 1..MaxClock

VARIABLES now, taskState, ownerAlive, stopSignaled, cancelSent

vars == <<now, taskState, ownerAlive, stopSignaled, cancelSent>>

Init ==
    /\ now = 0
    /\ taskState = NoTask
    /\ ownerAlive = TRUE
    /\ stopSignaled = FALSE
    /\ cancelSent = FALSE

StartObserver ==
    /\ ownerAlive
    /\ taskState = NoTask
    /\ taskState' = Watching
    /\ UNCHANGED <<now, ownerAlive, stopSignaled, cancelSent>>

AdvanceTime ==
    /\ now < MaxClock
    /\ now' = now + 1
    /\ UNCHANGED <<taskState, ownerAlive, stopSignaled, cancelSent>>

SignalDeadline ==
    /\ taskState = Watching
    /\ now >= DeadlineAt
    /\ taskState' = Completed
    /\ cancelSent' = TRUE
    /\ UNCHANGED <<now, ownerAlive, stopSignaled>>

RequestStop ==
    /\ ownerAlive
    /\ taskState = Watching
    /\ stopSignaled = FALSE
    /\ stopSignaled' = TRUE
    /\ UNCHANGED <<now, taskState, ownerAlive, cancelSent>>

ObserverStops ==
    /\ taskState = Watching
    /\ stopSignaled
    /\ taskState' = Completed
    /\ UNCHANGED <<now, ownerAlive, stopSignaled, cancelSent>>

JoinObserver ==
    /\ ownerAlive
    /\ taskState = Completed
    /\ taskState' = Joined
    /\ ownerAlive' = FALSE
    /\ UNCHANGED <<now, stopSignaled, cancelSent>>

DropOwner ==
    /\ ownerAlive
    /\ taskState \in {NoTask, Watching, Completed}
    /\ ownerAlive' = FALSE
    /\ taskState' =
         IF taskState = NoTask \/ BrokenDrop
         THEN taskState
         ELSE Aborted
    /\ UNCHANGED <<now, stopSignaled, cancelSent>>

Next ==
    \/ StartObserver
    \/ AdvanceTime
    \/ SignalDeadline
    \/ RequestStop
    \/ ObserverStops
    \/ JoinObserver
    \/ DropOwner
    \/ UNCHANGED vars

TypeOK ==
    /\ now \in 0..MaxClock
    /\ taskState \in {NoTask, Watching, Completed, Joined, Aborted}
    /\ ownerAlive \in BOOLEAN
    /\ stopSignaled \in BOOLEAN
    /\ cancelSent \in BOOLEAN

NoOrphanObserver ==
    ownerAlive \/ taskState \in {NoTask, Joined, Aborted}

JoinedOnlyAfterCompletion ==
    taskState = Joined => ~ownerAlive

Safety ==
    /\ TypeOK
    /\ NoOrphanObserver
    /\ JoinedOnlyAfterCompletion

FairSpec ==
    Init /\ [][Next]_vars
    /\ WF_vars(StartObserver)
    /\ WF_vars(AdvanceTime)
    /\ WF_vars(SignalDeadline)
    /\ WF_vars(ObserverStops)
    /\ WF_vars(JoinObserver)

ObserverEventuallyTerminates ==
    taskState = Watching ~> taskState \in {Joined, Aborted}

StopEventuallyJoinsOrAborts ==
    stopSignaled ~> taskState \in {Joined, Aborted}

====
