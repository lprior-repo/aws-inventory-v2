---- MODULE ProxyLifecycle ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxConn,
          MaxAccepts,
          BUG_BIASED,
          BUG_NO_ABORT

ASSUME MaxConn \in Nat \ {0} /\ MaxAccepts \in Nat

Sessions == 1..MaxAccepts
SessStates == {"idle", "running", "done", "aborted"}
Intake == {"accepting", "refuse_manual", "refuse_timed"}
Phases == {"serving", "draining", "done"}

VARIABLES intake,
          phase,
          cancelled,
          sess,
          hung,
          accepts,
          timedOut,
          lateSpawn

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

Accept ==
    /\ intake = "accepting" /\ phase = "serving" /\ accepts < MaxAccepts
    /\ ((~cancelled) \/ BUG_BIASED)
    /\ Cardinality(Running) < MaxConn
    /\ sess' = [sess EXCEPT ![accepts + 1] = "running"]
    /\ accepts' = accepts + 1
    /\ lateSpawn' = (lateSpawn \/ cancelled)
    /\ UNCHANGED <<intake, phase, cancelled, hung, timedOut>>

Finish(s) ==
    /\ sess[s] = "running" /\ ~hung[s]
    /\ sess' = [sess EXCEPT ![s] = "done"]
    /\ UNCHANGED <<intake, phase, cancelled, hung, accepts, timedOut, lateSpawn>>

Cancel ==
    /\ ~cancelled
    /\ cancelled' = TRUE
    /\ UNCHANGED <<intake, phase, sess, hung, accepts, timedOut, lateSpawn>>

Refuse ==
    /\ intake = "accepting" /\ phase = "serving"
    /\ intake' = "refuse_manual"
    /\ UNCHANGED <<phase, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

RefuseFor ==
    /\ intake = "accepting" /\ phase = "serving"
    /\ intake' = "refuse_timed"
    /\ UNCHANGED <<phase, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

Resume ==
    /\ intake \in {"refuse_manual", "refuse_timed"} /\ phase = "serving"
    /\ intake' = "accepting"
    /\ UNCHANGED <<phase, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

Timer ==
    /\ intake = "refuse_timed" /\ phase = "serving"
    /\ intake' = "accepting"
    /\ UNCHANGED <<phase, cancelled, sess, hung, accepts, timedOut, lateSpawn>>

Fault ==
    /\ phase = "serving"
    /\ phase' = "draining" /\ intake' = "refuse_manual"
    /\ UNCHANGED <<cancelled, sess, hung, accepts, timedOut, lateSpawn>>

StopOnCancel ==
    /\ phase = "serving" /\ cancelled
    /\ phase' = "draining" /\ intake' = "refuse_manual"
    /\ UNCHANGED <<cancelled, sess, hung, accepts, timedOut, lateSpawn>>

Tick ==
    /\ phase = "draining" /\ ~timedOut
    /\ timedOut' = TRUE
    /\ UNCHANGED <<intake, phase, cancelled, sess, hung, accepts, lateSpawn>>

Abort ==
    /\ phase = "draining" /\ timedOut /\ ~BUG_NO_ABORT
    /\ Running # {}
    /\ sess' = [s \in Sessions |-> IF sess[s] = "running" THEN "aborted" ELSE sess[s]]
    /\ UNCHANGED <<intake, phase, cancelled, hung, accepts, timedOut, lateSpawn>>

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

NoLateSpawn == ~lateSpawn
PermitsBounded == Cardinality(Running) <= MaxConn
ClosedWhenDone == phase = "done" => Running = {}
Conservation == accepts = Cardinality({s \in Sessions : sess[s] # "idle"})
AbortOnlyAfterTimeout == (\E s \in Sessions : sess[s] = "aborted") => timedOut

ShutdownCompletes == [](cancelled => <>(phase = "done"))
====
