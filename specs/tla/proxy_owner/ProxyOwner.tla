------------------------------ MODULE ProxyOwner ------------------------------
(*
Bounded model of the harness HTTP proxy owner task
(crates/harness/src/proxy/owner.rs), its command channel, permit semaphore and
JoinSet, plus session outcomes (crates/harness/src/proxy/session.rs) and the
response-status classification (crates/harness/src/proxy/message.rs).

Source references are given above each action as "file:line".
Abstractions and the mapping to the Rust code are documented in README.md.
*)
EXTENDS Naturals, FiniteSets, Sequences, TLC

CONSTANTS
    Permits,        \* MAX_CONNECTIONS (proxy.rs:34): semaphore size and JoinSet bound
    Clients,        \* total client connection attempts (model bound)
    CmdCap,         \* command channel capacity (CONTROL_CAPACITY, proxy.rs:54; small here)
    MaxClock,       \* clock horizon in ticks (model bound)
    RefuseDur,      \* RefuseFor duration in ticks (config.refusal_duration)
    ApiBudget,      \* number of API-originated refuse/resume calls (model bound)
    SessionFaults,  \* BOOLEAN: a session may request RefusedConnection (session.rs:143)
    SessionPanics,  \* BOOLEAN: a session task may panic (owner.rs:181)
    StuckAllowed,   \* BOOLEAN: a session may ignore cancellation (drain-timeout path)
    BindFail,       \* BOOLEAN: TcpListener::bind in rebind may fail (owner.rs:136)
    AcceptFail      \* BOOLEAN: listener.accept may return an error (owner.rs:160)

ASSUME /\ Permits \in Nat \ {0}
       /\ Clients \in Nat \ {0}
       /\ CmdCap \in Nat \ {0}
       /\ MaxClock \in Nat
       /\ RefuseDur \in Nat \ {0}
       /\ ApiBudget \in Nat
       /\ SessionFaults \in BOOLEAN /\ SessionPanics \in BOOLEAN
       /\ StuckAllowed \in BOOLEAN /\ BindFail \in BOOLEAN /\ AcceptFail \in BOOLEAN

Sess      == 1..Clients                          \* one session id per possible accepted connection
Kinds     == {"Refuse", "RefuseFor", "Resume"}
Cmd       == [kind : Kinds, from : 0..Clients]   \* from = 0: API caller, else session id
\* Running: task in serve(); AwaitReply: RefuseFor queued, reply pending; Replied: owner sent the
\* reply (owner.rs:127) but the task has not been polled yet, so cancel still wins its biased select.
SessSt    == {"Unused", "Running", "AwaitReply", "Replied", "Finished", "Joined"}
Outcomes  == {"None", "Completed", "Failed", "Cancelled", "Panicked", "Aborted"}

VARIABLES
    phase,        \* "Driving" (drive loop, owner.rs:74), "Draining" (stop(), owner.rs:63), "Done"
    fatal,        \* owner exited with an error (drive returned Err, owner.rs:57-59)
    intake,       \* ListenerState: "Acc" = Accepting(listener); "RefMan" = Refusing(Manual);
                  \*                 "RefUntil" = Refusing(Until(deadline))  (owner.rs:23-30)
    deadline,     \* ResumePolicy::Until deadline in ticks (owner.rs:25)
    clock,        \* model clock (tokio::time::Instant)
    ctxCancel,    \* owner context CancellationToken; sessions hold child tokens (session.rs:39,56)
    pending,      \* connections in the kernel backlog of the live listener
    clientsLeft,  \* client attempts not yet made
    refusedConn,  \* client attempts refused (listener not accepting, or backlog reset on drop)
    cmds,         \* command channel (lifecycle.rs:55), FIFO sequence of Cmd
    apiBudget,    \* remaining API calls (Proxy::refuse / Proxy::resume)
    sess,         \* session status per id (JoinSet membership + permit holding)
    outc,         \* session Outcome per id, set when the task finishes (session.rs:43-47)
    stuck,        \* session ignores cancellation (only if StuckAllowed)
    permits,      \* Semaphore available permits (lifecycle.rs:58)
    rAccepted,    \* DrainReport.accepted (owner.rs:103)
    rCompleted,   \* DrainReport.completed (owner.rs:174,176)
    rFailed,      \* DrainReport.failed (owner.rs:177)
    rCancelled,   \* DrainReport.cancelled (owner.rs:180)
    rAborted,     \* DrainReport.aborted (owner.rs:182)
    rPanicked,    \* DrainReport.panicked (owner.rs:181)
    finishedCtr   \* Counters.finished, incremented by session::run after select (session.rs:65)

envVars  == <<clientsLeft, pending, refusedConn, apiBudget, clock>>
ownVars  == <<phase, fatal, intake, deadline, ctxCancel, cmds>>
sessVars == <<sess, outc, stuck, permits>>
ctrVars  == <<rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked, finishedCtr>>
vars     == <<envVars, ownVars, sessVars, ctrVars>>

(* ---------- derived sets and select-priority helpers (owner.rs:89-98) ---------- *)
Fin        == {s \in Sess : sess[s] = "Finished"}
Live       == {s \in Sess : sess[s] \in {"Running", "AwaitReply", "Replied"}}  \* holds a permit
Unjoined   == {s \in Sess : sess[s] \in {"Running", "AwaitReply", "Replied", "Finished"}} \* in the JoinSet
Ended      == {s \in Sess : sess[s] \in {"Finished", "Joined"}}
CmdReady   == Len(cmds) > 0
ResumeDue  == intake = "RefUntil" /\ clock >= deadline
AdmitReady == intake = "Acc" /\ pending > 0 /\ Cardinality(Unjoined) < Permits
\* tokio::select! is biased: cancel > join > command > resume timer > admit.
\* A lower-priority owner branch is only enabled when no higher-priority branch is ready.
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

(* Listener drop: Refuse / RefuseFor / stop() replace intake and drop the listener,
   which resets its kernel backlog (owner.rs:131-133, owner.rs:63-64). *)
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

(* ---------------------------- environment ---------------------------- *)

\* Client connects. While the listener is Accepting the connection enters the backlog;
\* otherwise the attempt is refused (owner.rs:134-140 rebinds only when Refusing).
ClientConnect ==
    /\ clientsLeft > 0
    /\ clientsLeft' = clientsLeft - 1
    /\ IF intake = "Acc"
         THEN /\ pending' = pending + 1
              /\ refusedConn' = refusedConn
         ELSE /\ pending' = pending
              /\ refusedConn' = refusedConn + 1
    /\ UNCHANGED <<clock, apiBudget, ownVars, sessVars, ctrVars>>

\* Logical time passes (RefuseFor deadlines, timer-driven Resume).
Tick ==
    /\ clock < MaxClock
    /\ clock' = clock + 1
    /\ UNCHANGED <<clientsLeft, pending, refusedConn, apiBudget, ownVars, sessVars, ctrVars>>

\* lifecycle.rs:90-91: Proxy::shutdown cancels the root token, which the owner's child token observes.
Shutdown ==
    /\ ctxCancel = FALSE
    /\ ctxCancel' = TRUE
    /\ UNCHANGED <<envVars, phase, fatal, intake, deadline, cmds, sessVars, ctrVars>>

\* lifecycle.rs:82-88: Proxy::refuse / Proxy::resume send a Command and await the reply
\* (control(), lifecycle.rs:110-120). Modelled as enqueue; the reply is not modelled.
ApiCommand ==
    /\ phase = "Driving" /\ ctxCancel = FALSE
    /\ apiBudget > 0 /\ Len(cmds) < CmdCap
    /\ \E k \in {"Refuse", "Resume"} :
         cmds' = Append(cmds, [kind |-> k, from |-> 0])
    /\ apiBudget' = apiBudget - 1
    /\ UNCHANGED <<clock, clientsLeft, pending, refusedConn, phase, fatal, intake, deadline, ctxCancel, sessVars, ctrVars>>

(* ----------------------------- sessions ------------------------------ *)

\* session.rs:143-146: Fault::RefusedConnection sends Control::RefuseFor and awaits the reply.
SessRequestRefuse(s) ==
    /\ SessionFaults
    /\ sess[s] = "Running"
    /\ ctxCancel = FALSE            \* a cancelled session takes the biased cancel branch (session.rs:58-59)
    /\ Len(cmds) < CmdCap
    /\ sess' = [sess EXCEPT ![s] = "AwaitReply"]
    /\ cmds' = Append(cmds, [kind |-> "RefuseFor", from |-> s])
    /\ UNCHANGED <<envVars, phase, fatal, intake, deadline, ctxCancel, outc, stuck, permits, ctrVars>>

\* session.rs:61 (Ok -> Completed) or session.rs:67 (Err -> Failed): serve() finishes on its own.
\* The task drops its permit (owner.rs:106) and finished() runs (session.rs:65).
SessNaturalDone(s) ==
    /\ sess[s] = "Running"
    /\ \E o \in {"Completed", "Failed"} :
         /\ sess' = [sess EXCEPT ![s] = "Finished"]
         /\ outc' = [outc EXCEPT ![s] = o]
    /\ permits' = permits + 1
    /\ finishedCtr' = finishedCtr + 1
    /\ UNCHANGED <<envVars, ownVars, stuck, rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked>>

\* A panic unwinds past finished() (session.rs:65 is not reached); the permit is still
\* released by unwinding (owner.rs:106). JoinError::is_panic -> owner.rs:181.
SessPanic(s) ==
    /\ SessionPanics
    /\ sess[s] = "Running"
    /\ sess' = [sess EXCEPT ![s] = "Finished"]
    /\ outc' = [outc EXCEPT ![s] = "Panicked"]
    /\ permits' = permits + 1
    /\ UNCHANGED <<envVars, ownVars, stuck, rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked, finishedCtr>>

\* session.rs:55-59: biased select; the cancel branch yields Outcome::Cancelled (session.rs:59),
\* then finished() runs (session.rs:65). Only sessions that observe cancellation (not stuck).
\* Includes Replied: a reply delivered before cancel is still lost to the cancel branch if the
\* task is polled after cancel is set.
SessCancelled(s) ==
    /\ ctxCancel
    /\ sess[s] \in {"Running", "AwaitReply", "Replied"}
    /\ ~stuck[s]
    /\ sess' = [sess EXCEPT ![s] = "Finished"]
    /\ outc' = [outc EXCEPT ![s] = "Cancelled"]
    /\ permits' = permits + 1
    /\ finishedCtr' = finishedCtr + 1
    /\ UNCHANGED <<envVars, ownVars, stuck, rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked>>

\* session.rs:118-119 (Handled -> Close), serve() returns Ok (session.rs:80-81), run() maps it to
\* Completed (session.rs:61) and finished() runs (session.rs:65). Reached after the owner has
\* replied (CmdRefuseFor). Guard omits ctxCancel: the task may have passed its cancel check in
\* the same poll in which the reply was consumed (over-approximation, safe for the invariants).
SessReplyDone(s) ==
    /\ sess[s] = "Replied"
    /\ sess' = [sess EXCEPT ![s] = "Finished"]
    /\ outc' = [outc EXCEPT ![s] = "Completed"]
    /\ permits' = permits + 1
    /\ finishedCtr' = finishedCtr + 1
    /\ UNCHANGED <<envVars, ownVars, stuck, rAccepted, rCompleted, rFailed, rCancelled, rAborted, rPanicked>>

(* ------------------------------ owner --------------------------------- *)

\* owner.rs:92,77: cancel is the first (biased) branch; drive returns Ok and stop() runs:
\* intake = Refusing(Manual) (owner.rs:64), cancel (owner.rs:65), drain (owner.rs:66).
OwnerCancel ==
    /\ phase = "Driving" /\ ctxCancel
    /\ phase' = "Draining"
    /\ DropListener("RefMan")
    /\ UNCHANGED <<clock, clientsLeft, apiBudget, fatal, deadline, ctxCancel, cmds, sessVars, ctrVars>>

\* owner.rs:93,78 (join_next) and owner.rs:141-148 (drain): record a finished task.
\* owner.rs:171-185 maps Outcome/JoinError to the DrainReport counters.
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

\* owner.rs:113-116 (Control::Refuse). The command branch (owner.rs:94) is only chosen when
\* no higher-priority branch is ready: no Finished task (join branch, owner.rs:93) and no cancel.
CmdRefuse ==
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ Fin = {} /\ CmdReady
    /\ Head(cmds).kind = "Refuse"
    /\ cmds' = Tail(cmds)
    /\ DropListener("RefMan")
    /\ UNCHANGED <<clock, clientsLeft, apiBudget, phase, fatal, deadline, ctxCancel, sessVars, ctrVars>>

\* owner.rs:117-123 (Control::RefuseFor, checked_add). The reply is sent (owner.rs:127; the
\* session's control() returns, session.rs:145) and the session moves to Replied. The task only
\* finishes later (SessReplyDone): Handled -> Connection::Close -> Ok (session.rs:118-119).
\* Splitting these steps is what lets a Cancel observed before the task's next poll yield
\* Cancelled (SessCancelled from Replied) instead of Completed.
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

\* owner.rs:124 -> rebind (owner.rs:134-140): rebinds only when Refusing.
\* With BindFail the bind may fail; the error goes back to the caller (owner.rs:127) and the
\* state is unchanged.
CmdResume ==
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ Fin = {} /\ CmdReady
    /\ Head(cmds).kind = "Resume"
    /\ cmds' = Tail(cmds)
    /\ \/ (intake = "Acc" /\ intake' = intake)
       \/ (intake # "Acc" /\ intake' = "Acc")
       \/ (intake # "Acc" /\ BindFail /\ intake' = intake)
    /\ UNCHANGED <<clock, clientsLeft, pending, refusedConn, apiBudget, phase, fatal, deadline, ctxCancel, sessVars, ctrVars>>

\* owner.rs:95 and owner.rs:82-84: timer-driven resume. The rebind error is propagated with `?`
\* (owner.rs:83), so a failed rebind here ends drive() with Err, i.e. the whole owner is FATAL
\* (stop() then runs; shutdown returns Err). Property NoOwnerError is violated when BindFail.
\* ctxCancel models the owner's child token (owner.rs:65 in stop()), not the Proxy root, which
\* stays uncancelled; the model only needs it for session cancellation and the Shutdown guard.
ResumeTimerOK ==
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ NoHigherReady /\ ResumeDue
    /\ intake' = "Acc"
    /\ UNCHANGED <<clock, clientsLeft, pending, refusedConn, apiBudget, phase, fatal, deadline, ctxCancel, cmds, sessVars, ctrVars>>

ResumeTimerFail ==
    /\ BindFail
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ NoHigherReady /\ ResumeDue
    /\ phase' = "Draining" /\ fatal' = TRUE /\ ctxCancel' = TRUE
    /\ DropListener("RefMan")
    /\ UNCHANGED <<clock, clientsLeft, apiBudget, deadline, cmds, sessVars, ctrVars>>

\* owner.rs:96-97, 151-162, 100-110: admit() acquires a permit (owner.rs:155-159), accepts
\* (owner.rs:160), then spawn() (owner.rs:100-110) counts it and spawns the session with the permit.
\* Guard: tasks.len() < MAX_CONNECTIONS (owner.rs:96) and the listener is Accepting (owner.rs:152-154).
OwnerAccept ==
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ NoHigherReady /\ AdmitReady
    /\ \E s \in Sess, st \in (IF StuckAllowed THEN BOOLEAN ELSE {FALSE}) :
         /\ sess[s] = "Unused"
         /\ sess' = [sess EXCEPT ![s] = "Running"]
         /\ stuck' = [stuck EXCEPT ![s] = st]
    /\ pending' = pending - 1
    /\ permits' = permits - 1
    /\ rAccepted' = rAccepted + 1          \* owner.rs:103
    /\ UNCHANGED <<clock, clientsLeft, refusedConn, apiBudget, phase, fatal, intake, deadline, ctxCancel, cmds, outc, finishedCtr, rCompleted, rFailed, rCancelled, rAborted, rPanicked>>

\* owner.rs:80 with owner.rs:160: `result?` on an accept error returns from drive() with Err,
\* so the owner stops with an error (fatal) and cancels all sessions. Property NoOwnerError.
OwnerAcceptFail ==
    /\ AcceptFail
    /\ phase = "Driving" /\ ctxCancel = FALSE /\ NoHigherReady /\ AdmitReady
    /\ phase' = "Draining" /\ fatal' = TRUE /\ ctxCancel' = TRUE
    /\ DropListener("RefMan")
    /\ UNCHANGED <<clock, clientsLeft, apiBudget, deadline, cmds, sessVars, ctrVars>>

\* owner.rs:66-72 (timeout at :66, abort_all at :70, second drain at :71): after DRAIN_TIMEOUT
\* (proxy.rs:58) abort_all() drops the remaining tasks, Replied ones included. Dropping a task future releases its permit (owner.rs:106); finished() is
\* never reached for an aborted task (session.rs:65 skipped), so finishedCtr is unchanged.
\* Modelled as enabled only when some remaining task ignores cancellation (timeout is abstract).
DrainAbort ==
    /\ phase = "Draining"
    /\ \E s \in Live : stuck[s]
    /\ sess' = [s \in Sess |-> IF s \in Live THEN "Finished" ELSE sess[s]]
    /\ outc' = [s \in Sess |-> IF s \in Live THEN "Aborted" ELSE outc[s]]
    /\ permits' = permits + Cardinality(Live)
    /\ UNCHANGED <<envVars, ownVars, stuck, ctrVars>>

\* owner.rs:141-148 returns when the JoinSet is empty; stop() then returns (owner.rs:58-61).
DrainComplete ==
    /\ phase = "Draining"
    /\ Unjoined = {}
    /\ phase' = "Done"
    /\ UNCHANGED <<envVars, fatal, intake, deadline, ctxCancel, cmds, sessVars, ctrVars>>

(* -------------------------- next-state relation ----------------------- *)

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

(* ------------------------------ invariants ----------------------------- *)

\* Active sessions never exceed the permit count; permits are returned when a session
\* finishes (not when it is joined).
PermitAccounting ==
    /\ Cardinality(Live) <= Permits
    /\ permits = Permits - Cardinality(Live)

\* JoinSet bound: finished-but-unjoined tasks still count against MAX_CONNECTIONS (owner.rs:96).
JoinSetBound == Cardinality(Unjoined) <= Permits

\* A kernel backlog only exists while the listener is Accepting (drop resets it).
NoBacklogWhileRefusing == pending > 0 => intake = "Acc"

\* Every client attempt is accounted for exactly once.
ConnectionConservation ==
    clientsLeft + pending + refusedConn + rAccepted = Clients

\* One session per accepted connection.
SessionAccounting == rAccepted = Cardinality({s \in Sess : sess[s] # "Unused"})

OutcomeConsistent ==
    \A s \in Sess : (sess[s] \in {"Finished", "Joined"}) <=> (outc[s] # "None")

\* Counters.finished is incremented for every session that returns normally from session::run
\* (Completed/Failed/Cancelled); aborted and panicked tasks skip it.
CountersConsistent ==
    finishedCtr =
        Cardinality(Ended)
        - Cardinality({s \in Sess : outc[s] = "Aborted"})
        - Cardinality({s \in Sess : outc[s] = "Panicked"})

\* A RefuseFor command in the queue belongs to a session still waiting for its reply
\* (valid while the owner is not cancelled, since cancel is processed first).
ReplyPending ==
    ~ctxCancel => \A i \in 1..Len(cmds) :
        IF cmds[i].kind = "RefuseFor" THEN sess[cmds[i].from] = "AwaitReply" ELSE TRUE

\* DrainReport is consistent once the owner is Done: every accepted connection was joined into
\* exactly one bucket (failed is a subset of completed, owner.rs:174-177) and all permits are back.
ReportConsistent ==
    phase = "Done" =>
        /\ Unjoined = {}
        /\ permits = Permits
        /\ rAccepted = rCompleted + rCancelled + rAborted + rPanicked
        /\ rFailed <= rCompleted

\* The owner never exits with an error. Expected to hold when BindFail and AcceptFail are both
\* FALSE; with either set TLC produces a counterexample (see README).
NoOwnerError == ~fatal

(* ----------------------- response status (message.rs) ----------------------- *)
\* message.rs:75-82 response_status: 101 is an error (line 77); other 1xx are informational
\* (line 78); 204/304 are bodyless (line 79); everything else has a body (line 80).
Codes    == {100, 101, 200, 204, 304}
Policies == {"Normal", "Head"}   \* BodyPolicy (protocol.rs:2-5)

StatusOf(c) ==
    IF c = 101 THEN "Error"
    ELSE IF c < 200 THEN "Informational"
    ELSE IF c \in {204, 304} THEN "Bodyless"
    ELSE "Body"

\* message.rs:65 body_framing runs before the status checks at lines 66-72, so a conflicting
\* Content-Length / Transfer-Encoding pair errors even for 1xx/204/304 (see README).
FramingOf(c, p, conflict) ==
    IF StatusOf(c) = "Error" THEN "Error"
    ELSE IF conflict THEN "Error"
    ELSE IF StatusOf(c) = "Informational" THEN "NotFinal"
    ELSE IF p = "Head" \/ StatusOf(c) = "Bodyless" THEN "Empty"
    ELSE "Body"

\* State-independent check of the status/framing table (message.rs:66-72).
MessageTableOK ==
    \A c \in Codes : \A p \in Policies : \A conflict \in BOOLEAN :
        /\ (StatusOf(c) = "Informational") => (FramingOf(c, p, conflict) \in {"NotFinal", "Error"})
        /\ (~conflict /\ StatusOf(c) = "Bodyless") => (FramingOf(c, p, conflict) = "Empty")
        /\ (~conflict /\ p = "Head" /\ StatusOf(c) \in {"Body", "Bodyless"}) => (FramingOf(c, p, conflict) = "Empty")
        /\ (FramingOf(c, p, conflict) = "Body") => (StatusOf(c) = "Body" /\ p = "Normal" /\ ~conflict)

(* ------------------------------ properties ----------------------------- *)

\* No new connection accepted while the listener is Refusing (owner.rs:151-154).
NoAcceptWhileRefusing == [][(rAccepted' > rAccepted) => (intake = "Acc")]_vars

\* No new connection accepted once stop/shutdown has begun (owner.rs:92 precedes owner.rs:96).
NoAcceptAfterStop == [][(rAccepted' > rAccepted) => (ctxCancel = FALSE)]_vars

\* Clients are refused, not queued, while Refusing (owner.rs:134-140 only rebinds when Refusing).
NoQueueWhileRefusing == [][(pending' > pending) => (intake = "Acc")]_vars

\* Liveness: once shutdown/stop has been requested, the owner eventually reaches Done.
DrainCompletes == ctxCancel ~> (phase = "Done")

=============================================================================
