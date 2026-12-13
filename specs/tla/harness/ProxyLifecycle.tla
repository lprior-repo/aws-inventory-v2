---- MODULE ProxyLifecycle ----
(* Refines crates/harness/src/proxy/owner.rs (run/drive/event/admit/spawn/
   command/rebind/stop/drain), lifecycle.rs (Control), session.rs (Outcome). *)
EXTENDS Naturals, FiniteSets

CONSTANTS MaxConn,        \* MAX_CONNECTIONS / permit count
          MaxAccepts,     \* bound on connections accepted in the model
          BUG_BIASED,     \* TRUE: accept may win over a pending cancel
          BUG_NO_ABORT    \* TRUE: drain timeout never aborts sessions

ASSUME MaxConn \in Nat \ {0} /\ MaxAccepts \in Nat

Sessions == 1..MaxAccepts
SessStates == {"idle", "running", "done", "aborted"}
Intake == {"accepting", "refuse_manual", "refuse_timed"}
Phases == {"serving", "draining", "done"}

VARIABLES intake,      \* ListenerState / ResumePolicy
          phase,       \* owner run/stop phase
          cancelled,   \* context.cancel token
          sess,        \* per-session lifecycle (idle = not spawned)
          hung,        \* session ignores cancel until aborted (peer stall)
          accepts,     \* sessions spawned so far (sessions are numbered in order)
          timedOut,    \* DRAIN_TIMEOUT elapsed
          lateSpawn    \* history: a session was spawned after cancel

vars == <<intake, phase, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

Running == {s \in Sessions : sess[s] = "running"}

TypeOK ==
    /\ intake \in Intake
    /\ phase \in Phases
    /\ cancelled \in BOOLEAN
    /\ sess \in [Sessions -> SessStates]
    /\ hung \in [Sessions -> BOOLEAN]
    /\ accepts \in 0..MaxAccepts
    /\ timedOut \in BOOLEAN
    /\ lateSpawn \in BOOLEAN

Init ==
    /\ intake = "accepting"
    /\ phase = "serving"
    /\ cancelled = FALSE
    /\ sess = [s \in Sessions |-> "idle"]
    /\ hung \in [Sessions -> BOOLEAN]
    /\ accepts = 0
    /\ timedOut = FALSE
    /\ lateSpawn = FALSE

(* admit() acquires a permit and accept(); the spawn happens in the same
   owner event. biased select: a pending cancel wins unless BUG_BIASED. *)
Accept ==
    /\ intake = "accepting" /\ phase = "serving" /\ accepts < MaxAccepts
    /\ ((~cancelled) \/ BUG_BIASED)
    /\ Cardinality(Running) < MaxConn
    /\ sess' = [sess EXCEPT ![accepts + 1] = "running"]
    /\ accepts' = accepts + 1
    /\ lateSpawn' = (lateSpawn \/ cancelled)
    /\ UNCHANGED <<intake, phase, cancelled, hung, timedOut>>

(* Session task completes: Completed, Failed or Cancelled outcome. A hung
   session only ends through abort. *)
Finish(s) ==
    /\ sess[s] = "running" /\ ~hung[s]
    /\ sess' = [sess EXCEPT ![s] = "done"]
    /\ UNCHANGED <<intake, phase, cancelled, hung, accepts, timedOut, lateSpawn>>

Cancel ==
    /\ ~cancelled
    /\ cancelled' = TRUE
    /\ UNCHANGED <<intake, phase, sess, hung, accepts, timedOut, lateSpawn>>

(* Control::Refuse / Control::RefuseFor (command()). *)
Refuse ==
    /\ intake = "accepting" /\ phase = "serving"
    /\ intake' = "refuse_manual"
    /\ UNCHANGED <<phase, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

RefuseFor ==
    /\ intake = "accepting" /\ phase = "serving"
    /\ intake' = "refuse_timed"
    /\ UNCHANGED <<phase, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

(* Control::Resume -> rebind() succeeds; Until deadline elapses -> resume_timer. *)
Resume ==
    /\ intake \in {"refuse_manual", "refuse_timed"} /\ phase = "serving"
    /\ intake' = "accepting"
    /\ UNCHANGED <<phase, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

Timer ==
    /\ intake = "refuse_timed" /\ phase = "serving"
    /\ intake' = "accepting"
    /\ UNCHANGED <<phase, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

(* An owner-fatal error (rebind EADDRINUSE, accept io error) returns from
   drive(); stop() runs anyway. *)
Fault ==
    /\ phase = "serving"
    /\ phase' = "draining" /\ intake' = "refuse_manual"
    /\ UNCHANGED <<cancelled, sess, hung, accepts, timedOut, lateSpawn>>

(* Event::Cancel returns Ok from drive(); stop(): Refusing(Manual),
   cancel, then drain. *)
StopOnCancel ==
    /\ phase = "serving" /\ cancelled
    /\ phase' = "draining" /\ intake' = "refuse_manual"
    /\ UNCHANGED <<cancelled, sess, hung, accepts, timedOut, lateSpawn>>

Tick ==
    /\ phase = "draining" /\ ~timedOut
    /\ timedOut' = TRUE
    /\ UNCHANGED <<intake, phase, cancelled, sess, hung, accepts, lateSpawn>>

(* tasks.abort_all() after DRAIN_TIMEOUT. *)
Abort ==
    /\ phase = "draining" /\ timedOut /\ ~BUG_NO_ABORT
    /\ Running # {}
    /\ sess' = [s \in Sessions |-> IF sess[s] = "running" THEN "aborted" ELSE sess[s]]
    /\ UNCHANGED <<intake, phase, cancelled, hung, accepts, timedOut, lateSpawn>>

(* drain(): join_next returns None once every task has been joined. *)
Complete ==
    /\ phase = "draining" /\ Running = {}
    /\ phase' = "done"
    /\ UNCHANGED <<intake, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

Terminated ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next ==
    \/ \E s \in Sessions : Finish(s)
    \/ Accept \/ Cancel \/ Refuse \/ RefuseFor \/ Resume \/ Timer
    \/ Fault \/ StopOnCancel \/ Tick \/ Abort \/ Complete \/ Terminated

Spec ==
    /\ Init /\ [][Next]_vars
    /\ WF_vars(StopOnCancel) /\ WF_vars(Tick) /\ WF_vars(Abort) /\ WF_vars(Complete)
    /\ \A s \in Sessions : WF_vars(Finish(s))

\* Safety
NoLateSpawn == ~lateSpawn
PermitsBounded == Cardinality(Running) <= MaxConn
ClosedWhenDone == phase = "done" => Running = {}
Conservation == accepts = Cardinality({s \in Sessions : sess[s] # "idle"})
AbortOnlyAfterTimeout == (\E s \in Sessions : sess[s] = "aborted") => timedOut

\* Liveness: once shutdown is requested it completes.
ShutdownCompletes == [](cancelled => <>(phase = "done"))
====
