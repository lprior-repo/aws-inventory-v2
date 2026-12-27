------------------------------ MODULE ProxyOwner ------------------------------
EXTENDS Naturals, FiniteSets, Sequences, TLC

CONSTANTS
    Permits,
    Clients,
    CmdCap,
    MaxClock,
    RefuseDur,
    ApiBudget,
    SessionFaults,
    SessionPanics,
    StuckAllowed,
    BindFail,
    AcceptFail

ASSUME /\ Permits \in Nat \ {0}
       /\ Clients \in Nat \ {0}
       /\ CmdCap \in Nat \ {0}
       /\ MaxClock \in Nat
       /\ RefuseDur \in Nat \ {0}
       /\ ApiBudget \in Nat
       /\ SessionFaults \in BOOLEAN /\ SessionPanics \in BOOLEAN
       /\ StuckAllowed \in BOOLEAN /\ BindFail \in BOOLEAN /\ AcceptFail \in BOOLEAN

Sess      == 1..Clients
Kinds     == {"Refuse", "RefuseFor", "Resume"}
Cmd       == [kind : Kinds, from : 0..Clients]
SessSt    == {"Unused", "Running", "AwaitReply", "Replied", "Finished", "Joined"}
Outcomes  == {"None", "Completed", "Failed", "Cancelled", "Panicked", "Aborted"}

VARIABLES
    phase,
    fatal,
    intake,
    deadline,
    clock,
    ctxCancel,
    pending,
    clientsLeft,
    refusedConn,
    cmds,
    apiBudget,
    sess,
    outc,
    stuck,
    permits,
    rAccepted,
    rCompleted,
    rFailed,
    rCancelled,
    rAborted,
    rPanicked,
    finishedCtr

envVars  == <<clientsLeft, pending, refusedConn, apiBudget, clock>>
ownVars  == <<phase, fatal, intake, deadline, ctxCancel, cmds>>
sessVars == <<sess, outc, stuck, permits>>
ctrVars  == <<rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked, finishedCtr>>
vars     == <<envVars, ownVars, sessVars, ctrVars>>

Fin        == {s \in Sess : sess[s] = "Finished"}
Live       == {s \in Sess : sess[s] \in {"Running", "AwaitReply", "Replied"}}
Unjoined   == {s \in Sess : sess[s] \in {"Running", "AwaitReply", "Replied", "Finished"}}
Ended      == {s \in Sess : sess[s] \in {"Finished", "Joined"}}
CmdReady   == Len(cmds) > 0
ResumeDue  == intake = "RefUntil" /\ clock >= deadline
AdmitReady == intake = "Acc" /\ pending > 0 /\ Cardinality(Unjoined) < Permits
NoHigherReady == Fin = {} /\ ~CmdReady

TypeOK ==
    /\ phase \in {"Driving", "Draining", "Done"}
    /\ fatal \in BOOLEAN
    /\ intake \in {"Acc", "RefMan", "RefUntil"}
    /\ deadline \in 0..(MaxClock + RefuseDur)
    /\ clock \in 0..MaxClock
    /\ ctxCancel \in BOOLEAN
    /\ pending \in 0..Clients
    /\ clientsLeft \in 0..Clients
    /\ refusedConn \in 0..Clients
    /\ apiBudget \in 0..ApiBudget
    /\ cmds \in Seq(Cmd) /\ Len(cmds) <= CmdCap
    /\ sess \in [Sess -> SessSt]
    /\ outc \in [Sess -> Outcomes]
    /\ stuck \in [Sess -> BOOLEAN]
    /\ permits \in 0..Permits
    /\ rAccepted \in 0..Clients /\ rCompleted \in 0..Clients /\ rFailed \in 0..Clients
    /\ rCancelled \in 0..Clients /\ rAborted \in 0..Clients /\ rPanicked \in 0..Clients
    /\ finishedCtr \in 0..Clients

DropListener(newIntake) ==
    /\ intake' = newIntake
    /\ refusedConn' = refusedConn + pending
    /\ pending' = 0

Init ==
    /\ phase = "Driving" /\ fatal = FALSE
    /\ intake = "Acc" /\ deadline = 0 /\ clock = 0 /\ ctxCancel = FALSE
    /\ pending = 0 /\ clientsLeft = Clients /\ refusedConn = 0
    /\ cmds = << >> /\ apiBudget = ApiBudget
    /\ sess = [s \in Sess |-> "Unused"]
    /\ outc = [s \in Sess |-> "None"]
    /\ stuck = [s \in Sess |-> FALSE]
    /\ permits = Permits
    /\ rAccepted = 0 /\ rCompleted = 0 /\ rFailed = 0 /\ rCancelled = 0
    /\ rAborted = 0 /\ rPanicked = 0 /\ finishedCtr = 0

ClientConnect ==
    /\ clientsLeft > 0
    /\ clientsLeft' = clientsLeft - 1
    /\ IF intake = "Acc"
         THEN /\ pending' = pending + 1
              /\ refusedConn' = refusedConn
         ELSE /\ pending' = pending
              /\ refusedConn' = refusedConn + 1
    /\ UNCHANGED <<clock, apiBudget, ownVars, sessVars, ctrVars>>

Tick ==
    /\ clock < MaxClock
    /\ clock' = clock + 1
    /\ UNCHANGED <<clientsLeft, pending, refusedConn, apiBudget, ownVars, sessVars, ctrVars>>

Shutdown ==
    /\ ctxCancel = FALSE
    /\ ctxCancel' = TRUE
    /\ UNCHANGED <<envVars, phase, fatal, intake, deadline, cmds, sessVars, ctrVars>>

ApiCommand ==
    /\ phase = "Driving" /\ ctxCancel = FALSE
    /\ apiBudget > 0 /\ Len(cmds) < CmdCap
    /\ \E k \in {"Refuse", "Resume"} :
         cmds' = Append(cmds, [kind |-> k, from |-> 0])
    /\ apiBudget' = apiBudget - 1
    /\ UNCHANGED <<clock, clientsLeft, pending, refusedConn, phase, fatal, intake, deadline, ctxCancel, sessVars, ctrVars>>

SessRequestRefuse(s) ==
    /\ SessionFaults
    /\ sess[s] = "Running"
    /\ ctxCancel = FALSE
    /\ Len(cmds) < CmdCap
    /\ sess' = [sess EXCEPT ![s] = "AwaitReply"]
    /\ cmds' = Append(cmds, [kind |-> "RefuseFor", from |-> s])
    /\ UNCHANGED <<envVars, phase, fatal, intake, deadline, ctxCancel, outc, stuck, permits, ctrVars>>

SessNaturalDone(s) ==
    /\ sess[s] = "Running"
    /\ \E o \in {"Completed", "Failed"} :
         /\ sess' = [sess EXCEPT ![s] = "Finished"]
         /\ outc' = [outc EXCEPT ![s] = o]
    /\ permits' = permits + 1
    /\ finishedCtr' = finishedCtr + 1
    /\ UNCHANGED <<envVars, ownVars, stuck, rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked>>

SessPanic(s) ==
    /\ SessionPanics
    /\ sess[s] = "Running"
    /\ sess' = [sess EXCEPT ![s] = "Finished"]
    /\ outc' = [outc EXCEPT ![s] = "Panicked"]
    /\ permits' = permits + 1
    /\ UNCHANGED <<envVars, ownVars, stuck, rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked, finishedCtr>>

SessCancelled(s) ==
    /\ ctxCancel
    /\ sess[s] \in {"Running", "AwaitReply", "Replied"}
    /\ ~stuck[s]
    /\ sess' = [sess EXCEPT ![s] = "Finished"]
    /\ outc' = [outc EXCEPT ![s] = "Cancelled"]
    /\ permits' = permits + 1
    /\ finishedCtr' = finishedCtr + 1
    /\ UNCHANGED <<envVars, ownVars, stuck, rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked>>

SessReplyDone(s) ==
    /\ sess[s] = "Replied"
    /\ sess' = [sess EXCEPT ![s] = "Finished"]
    /\ outc' = [outc EXCEPT ![s] = "Completed"]
    /\ permits' = permits + 1
    /\ finishedCtr' = finishedCtr + 1
    /\ UNCHANGED <<envVars, ownVars, stuck, rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked>>

OwnerCancel ==
    /\ phase = "Driving" /\ ctxCancel
    /\ phase' = "Draining"
    /\ DropListener("RefMan")
    /\ UNCHANGED <<clock, clientsLeft, apiBudget, fatal, deadline, ctxCancel, cmds, sessVars, ctrVars>>

OwnerJoin(s) ==
    /\ s \in Fin
    /\ \/ (phase = "Driving" /\ ctxCancel = FALSE)
       \/ phase = "Draining"
    /\ sess' = [sess EXCEPT ![s] = "Joined"]
    /\ rCompleted' = rCompleted + (IF outc[s] \in {"Completed", "Failed"} THEN 1 ELSE 0)
    /\ rFailed' = rFailed + (IF outc[s] = "Failed" THEN 1 ELSE 0)
    /\ rCancelled' = rCancelled + (IF outc[s] = "Cancelled" THEN 1 ELSE 0)
    /\ rAborted' = rAborted + (IF outc[s] = "Aborted" THEN 1 ELSE 0)
    /\ rPanicked' = rPanicked + (IF outc[s] = "Panicked" THEN 1 ELSE 0)
    /\ UNCHANGED <<envVars, phase, fatal, intake, deadline, ctxCancel, cmds, outc, stuck, permits, rAccepted, finishedCtr>>

CmdRefuse ==
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ Fin = {} /\ CmdReady
    /\ Head(cmds).kind = "Refuse"
    /\ cmds' = Tail(cmds)
    /\ DropListener("RefMan")
    /\ UNCHANGED <<clock, clientsLeft, apiBudget, phase, fatal, deadline, ctxCancel, sessVars, ctrVars>>

CmdRefuseFor ==
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ Fin = {} /\ CmdReady
    /\ Head(cmds).kind = "RefuseFor"
    /\ LET from == Head(cmds).from IN
         /\ cmds' = Tail(cmds)
         /\ deadline' = clock + RefuseDur
         /\ DropListener("RefUntil")
         /\ IF from = 0
              THEN /\ sess' = sess
                   /\ outc' = outc
                   /\ permits' = permits
                   /\ finishedCtr' = finishedCtr
              ELSE /\ sess' = [sess EXCEPT ![from] = "Replied"]
                   /\ outc' = outc
                   /\ permits' = permits
                   /\ finishedCtr' = finishedCtr
    /\ UNCHANGED <<clock, clientsLeft, apiBudget, phase, fatal, ctxCancel, stuck,
                   rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked>>

CmdResume ==
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ Fin = {} /\ CmdReady
    /\ Head(cmds).kind = "Resume"
    /\ cmds' = Tail(cmds)
    /\ \/ (intake = "Acc" /\ intake' = intake)
       \/ (intake # "Acc" /\ intake' = "Acc")
       \/ (intake # "Acc" /\ BindFail /\ intake' = intake)
    /\ UNCHANGED <<clock, clientsLeft, pending, refusedConn, apiBudget, phase, fatal, deadline, ctxCancel, sessVars, ctrVars>>

ResumeTimerOK ==
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ NoHigherReady /\ ResumeDue
    /\ intake' = "Acc"
    /\ UNCHANGED <<clock, clientsLeft, pending, refusedConn, apiBudget, phase, fatal, deadline, ctxCancel, cmds, sessVars, ctrVars>>

ResumeTimerFail ==
    /\ BindFail
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ NoHigherReady /\ ResumeDue
    /\ intake' = "RefMan"
    /\ UNCHANGED <<envVars, phase, fatal, deadline, ctxCancel, cmds, sessVars, ctrVars>>

OwnerAccept ==
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ NoHigherReady /\ AdmitReady
    /\ \E s \in Sess, st \in (IF StuckAllowed THEN BOOLEAN ELSE {FALSE}) :
         /\ sess[s] = "Unused"
         /\ sess' = [sess EXCEPT ![s] = "Running"]
         /\ stuck' = [stuck EXCEPT ![s] = st]
    /\ pending' = pending - 1
    /\ permits' = permits - 1
    /\ rAccepted' = rAccepted + 1
    /\ UNCHANGED <<clock, clientsLeft, refusedConn, apiBudget, phase, fatal, intake, deadline, ctxCancel, cmds, outc, finishedCtr, rCompleted, rFailed, rCancelled, rAborted, rPanicked>>

OwnerAcceptFail ==
    /\ AcceptFail
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ NoHigherReady /\ AdmitReady
    /\ phase' = "Draining" /\ fatal' = TRUE /\ ctxCancel' = TRUE
    /\ DropListener("RefMan")
    /\ UNCHANGED <<clock, clientsLeft, apiBudget, deadline, cmds, sessVars, ctrVars>>

DrainAbort ==
    /\ phase = "Draining"
    /\ \E s \in Live : stuck[s]
    /\ sess' = [s \in Sess |-> IF s \in Live THEN "Finished" ELSE sess[s]]
    /\ outc' = [s \in Sess |-> IF s \in Live THEN "Aborted" ELSE outc[s]]
    /\ permits' = permits + Cardinality(Live)
    /\ UNCHANGED <<envVars, ownVars, stuck, ctrVars>>

DrainComplete ==
    /\ phase = "Draining"
    /\ Unjoined = {}
    /\ phase' = "Done"
    /\ UNCHANGED <<envVars, fatal, intake, deadline, ctxCancel, cmds, sessVars, ctrVars>>

Stutter == phase = "Done" /\ UNCHANGED vars

Next ==
    \/ ClientConnect
    \/ Tick
    \/ Shutdown
    \/ ApiCommand
    \/ OwnerCancel
    \/ CmdRefuse
    \/ CmdRefuseFor
    \/ CmdResume
    \/ ResumeTimerOK
    \/ ResumeTimerFail
    \/ OwnerAccept
    \/ OwnerAcceptFail
    \/ DrainAbort
    \/ DrainComplete
    \/ \E s \in Sess :
         \/ OwnerJoin(s)
         \/ SessRequestRefuse(s)
         \/ SessNaturalDone(s)
         \/ SessPanic(s)
         \/ SessCancelled(s)
         \/ SessReplyDone(s)
    \/ Stutter

Spec ==
    /\ Init
    /\ [][Next]_vars
    /\ WF_vars(OwnerCancel)
    /\ WF_vars(DrainComplete)
    /\ WF_vars(DrainAbort)
    /\ \A s \in Sess : WF_vars(OwnerJoin(s)) /\ WF_vars(SessCancelled(s)) /\ WF_vars(SessReplyDone(s))

PermitAccounting ==
    /\ Cardinality(Live) <= Permits
    /\ permits = Permits - Cardinality(Live)

JoinSetBound == Cardinality(Unjoined) <= Permits

NoBacklogWhileRefusing == pending > 0 => intake = "Acc"

ConnectionConservation ==
    clientsLeft + pending + refusedConn + rAccepted = Clients

SessionAccounting == rAccepted = Cardinality({s \in Sess : sess[s] # "Unused"})

OutcomeConsistent ==
    \A s \in Sess : (sess[s] \in {"Finished", "Joined"}) <=> (outc[s] # "None")

CountersConsistent ==
    finishedCtr =
        Cardinality(Ended)
        - Cardinality({s \in Sess : outc[s] = "Aborted"})
        - Cardinality({s \in Sess : outc[s] = "Panicked"})

ReplyPending ==
    ~ctxCancel => \A i \in 1..Len(cmds) :
        IF cmds[i].kind = "RefuseFor" THEN sess[cmds[i].from] = "AwaitReply" ELSE TRUE

ReportConsistent ==
    phase = "Done" =>
        /\ Unjoined = {}
        /\ permits = Permits
        /\ rAccepted = rCompleted + rCancelled + rAborted + rPanicked
        /\ rFailed <= rCompleted

NoOwnerError == ~fatal

Codes    == {100, 101, 200, 204, 304}
Policies == {"Normal", "Head"}

StatusOf(c) ==
    IF c = 101 THEN "Error"
    ELSE IF c < 200 THEN "Informational"
    ELSE IF c \in {204, 304} THEN "Bodyless"
    ELSE "Body"

FramingOf(c, p, conflict) ==
    IF StatusOf(c) = "Error" THEN "Error"
    ELSE IF conflict THEN "Error"
    ELSE IF StatusOf(c) = "Informational" THEN "NotFinal"
    ELSE IF p = "Head" \/ StatusOf(c) = "Bodyless" THEN "Empty"
    ELSE "Body"

MessageTableOK ==
    \A c \in Codes : \A p \in Policies : \A conflict \in BOOLEAN :
        /\ (StatusOf(c) = "Informational") => (FramingOf(c, p, conflict) \in {"NotFinal", "Error"})
        /\ (~conflict /\ StatusOf(c) = "Bodyless") => (FramingOf(c, p, conflict) = "Empty")
        /\ (~conflict /\ p = "Head" /\ StatusOf(c) \in {"Body", "Bodyless"}) => (FramingOf(c, p, conflict) = "Empty")
        /\ (FramingOf(c, p, conflict) = "Body") => (StatusOf(c) = "Body" /\ p = "Normal" /\ ~conflict)

NoAcceptWhileRefusing == [][(rAccepted' > rAccepted) => (intake = "Acc")]_vars

NoAcceptAfterStop == [][(rAccepted' > rAccepted) => (ctxCancel = FALSE)]_vars

NoQueueWhileRefusing == [][(pending' > pending) => (intake = "Acc")]_vars

DrainCompletes == ctxCancel ~> (phase = "Done")

=============================================================================
