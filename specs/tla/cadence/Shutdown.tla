---- MODULE Shutdown ----
(*
 One cadence run: Serve::run_profile (src/serve_command/enabled.rs) from the
 admission check through account resolution, read-only plan, sweep start with
 the shutdown token, drain, and classify(). A shutdown signal may arrive at
 any step (the signal watcher cancels the token once).

 Each action is one await-free Rust step or one await whose cancel-aware
 outcome is modeled as a nondeterministic branch:
   Admit           run_profile: `if shutdown.is_requested() return Interrupted`
   AccountOk/Err/  self.account(): completes, fails, or observes the token
     Cancelled
   PlanOk/Blocked/ plan_run(): read-only, does not look at the token
     Err
   InitOk/Cancel   inventory_sweep::run bootstrap: cancel-aware; a cancelled
                   bootstrap returns Cancelled before any store write (the
                   manifest write is only reached after bootstrap succeeds)
   SweepDone       sweep finishes on its own (ok or error)
   SupervisorCancel sweep/execution supervise: cancel -> executor.cancel()
   DrainSettled/   drain of in-flight work after cancel: settles (Cancelled
     DrainTimeout  error) or times out (ShutdownIncomplete)
   ReleaseTimeout  a lease-release timeout (parallel.rs "worker final release",
                   settlement.rs) yields ShutdownIncomplete. Not gated on the
                   token: it can occur with no shutdown requested.
   Classify        classify(&result, profile, shutdown_requested): the Result
                   -> RunOutcome mapping. It reads the token at this moment,
                   recorded in the ghost `classifiedStop`.

 Finish(o) = the single place run_profile returns: outcome recorded once.
*)
EXTENDS Naturals, TLC

CONSTANTS
    BUG_NO_ADMIT_CHECK,             \* witness: admission ignores shutdown flag
    BUG_CLASSIFY_INCOMPLETE_FAILED  \* witness: ShutdownIncomplete always -> Failed

Outcomes == {"Completed", "Failed", "NotOwner", "Interrupted"}
Pcs == {"admit", "account", "plan", "init", "sweep", "drain", "classify", "done"}
SweepResults == {"none", "ok_complete", "ok_issues", "err", "cancelled", "shutdownIncomplete"}

VARIABLES
    stopReq,          \* shutdown token cancelled by the first signal
    pc,               \* program counter of run_profile
    outcome,          \* RunOutcome returned for this run
    recorded,         \* ghost: number of times run_profile returned
    sweepRes,         \* Result<SweepSummary, SweepError> shape fed to classify
    drain,            \* drain status after supervisor cancel
    stopAtAdmit,      \* ghost: stopReq value observed by the admission check
    classifiedStop,   \* ghost: stopReq value observed by classify()
    touched,          \* ghost: account/plan/sweep work has started
    wroteManifest,    \* ghost: sweep manifest write happened
    sweepStarted      \* ghost: sweep bootstrap completed (sweep began)

vars == <<stopReq, pc, outcome, recorded, sweepRes, drain, stopAtAdmit,
          classifiedStop, touched, wroteManifest, sweepStarted>>

Finish(o) == /\ outcome' = o
             /\ recorded' = recorded + 1
             /\ pc' = "done"

\* classify(): ShutdownIncomplete is Interrupted only when shutdown was
\* requested; without a shutdown it is an ordinary failure. BUG_* models the
\* pre-fix mapping that always returned Failed.
ClassifyOf(r, stop) ==
    CASE r = "ok_complete" -> "Completed"
      [] r = "ok_issues" -> "Failed"
      [] r = "err" -> "Failed"
      [] r = "cancelled" -> "Interrupted"
      [] r = "shutdownIncomplete" ->
            IF BUG_CLASSIFY_INCOMPLETE_FAILED THEN "Failed"
            ELSE IF stop THEN "Interrupted" ELSE "Failed"

Init ==
    /\ stopReq = FALSE
    /\ pc = "admit"
    /\ outcome = "none"
    /\ recorded = 0
    /\ sweepRes = "none"
    /\ drain = "none"
    /\ stopAtAdmit = FALSE
    /\ classifiedStop = FALSE
    /\ touched = FALSE
    /\ wroteManifest = FALSE
    /\ sweepStarted = FALSE

\* Environment: first signal cancels the token. Repeat signals change nothing
\* (SignalWatcher returns after the first signal; see README findings).
Signal ==
    /\ ~stopReq
    /\ stopReq' = TRUE
    /\ UNCHANGED <<pc, outcome, recorded, sweepRes, drain, stopAtAdmit,
                   classifiedStop, touched, wroteManifest, sweepStarted>>

Admit ==
    /\ pc = "admit"
    /\ stopAtAdmit' = stopReq
    /\ IF stopReq /\ ~BUG_NO_ADMIT_CHECK
       THEN /\ Finish("Interrupted")
            /\ UNCHANGED <<touched>>
       ELSE /\ pc' = "account"
            /\ UNCHANGED <<outcome, recorded, touched>>
    /\ UNCHANGED <<stopReq, sweepRes, drain, wroteManifest, sweepStarted, classifiedStop>>

AccountOk ==
    /\ pc = "account"
    /\ touched' = TRUE
    /\ pc' = "plan"
    /\ UNCHANGED <<stopReq, outcome, recorded, sweepRes, drain, stopAtAdmit,
                   classifiedStop, wroteManifest, sweepStarted>>

AccountErr ==
    /\ pc = "account"
    /\ touched' = TRUE
    /\ Finish("Failed")
    /\ UNCHANGED <<stopReq, sweepRes, drain, stopAtAdmit, classifiedStop,
                   wroteManifest, sweepStarted>>

AccountCancelled ==
    /\ pc = "account"
    /\ stopReq
    /\ touched' = TRUE
    /\ Finish("Interrupted")
    /\ UNCHANGED <<stopReq, sweepRes, drain, stopAtAdmit, classifiedStop,
                   wroteManifest, sweepStarted>>

PlanOk ==
    /\ pc = "plan"
    /\ pc' = "init"
    /\ UNCHANGED <<stopReq, outcome, recorded, sweepRes, drain, stopAtAdmit,
                   classifiedStop, touched, wroteManifest, sweepStarted>>

PlanBlocked ==
    /\ pc = "plan"
    /\ Finish("NotOwner")
    /\ UNCHANGED <<stopReq, sweepRes, drain, stopAtAdmit, classifiedStop,
                   touched, wroteManifest, sweepStarted>>

PlanErr ==
    /\ pc = "plan"
    /\ Finish("Failed")
    /\ UNCHANGED <<stopReq, sweepRes, drain, stopAtAdmit, classifiedStop,
                   touched, wroteManifest, sweepStarted>>

\* Cancel-aware bootstrap observes the token: Cancelled, no store write.
InitCancelled ==
    /\ pc = "init"
    /\ stopReq
    /\ sweepRes' = "cancelled"
    /\ pc' = "classify"
    /\ UNCHANGED <<stopReq, outcome, recorded, drain, stopAtAdmit, classifiedStop,
                   touched, wroteManifest, sweepStarted>>

\* Bootstrap succeeds without observing cancel; manifest is written and the
\* sweep begins. The refinement assumes bootstrap completion implies the
\* token was not yet observed (documented in README).
InitOk ==
    /\ pc = "init"
    /\ ~stopReq
    /\ wroteManifest' = TRUE
    /\ sweepStarted' = TRUE
    /\ pc' = "sweep"
    /\ UNCHANGED <<stopReq, outcome, recorded, sweepRes, drain, stopAtAdmit,
                   classifiedStop, touched>>

SweepDone ==
    /\ pc = "sweep"
    /\ \E r \in {"ok_complete", "ok_issues", "err"} :
           sweepRes' = r
    /\ pc' = "classify"
    /\ UNCHANGED <<stopReq, outcome, recorded, drain, stopAtAdmit, classifiedStop,
                   touched, wroteManifest, sweepStarted>>

\* A release-timeout ShutdownIncomplete surfaces from the sweep without any
\* drain phase and without requiring the token.
ReleaseTimeout ==
    /\ pc = "sweep"
    /\ sweepRes' = "shutdownIncomplete"
    /\ pc' = "classify"
    /\ UNCHANGED <<stopReq, outcome, recorded, drain, stopAtAdmit, classifiedStop,
                   touched, wroteManifest, sweepStarted>>

SupervisorCancel ==
    /\ pc = "sweep"
    /\ stopReq
    /\ drain' = "running"
    /\ pc' = "drain"
    /\ UNCHANGED <<stopReq, outcome, recorded, sweepRes, stopAtAdmit, classifiedStop,
                   touched, wroteManifest, sweepStarted>>

DrainSettled ==
    /\ pc = "drain"
    /\ sweepRes' = "cancelled"
    /\ drain' = "settled"
    /\ pc' = "classify"
    /\ UNCHANGED <<stopReq, outcome, recorded, stopAtAdmit, classifiedStop,
                   touched, wroteManifest, sweepStarted>>

DrainTimeout ==
    /\ pc = "drain"
    /\ sweepRes' = "shutdownIncomplete"
    /\ drain' = "incomplete"
    /\ pc' = "classify"
    /\ UNCHANGED <<stopReq, outcome, recorded, stopAtAdmit, classifiedStop,
                   touched, wroteManifest, sweepStarted>>

Classify ==
    /\ pc = "classify"
    /\ classifiedStop' = stopReq
    /\ Finish(ClassifyOf(sweepRes, stopReq))
    /\ UNCHANGED <<stopReq, sweepRes, drain, stopAtAdmit, touched,
                   wroteManifest, sweepStarted>>

Internal ==
    \/ Admit
    \/ AccountOk \/ AccountErr \/ AccountCancelled
    \/ PlanOk \/ PlanBlocked \/ PlanErr
    \/ InitCancelled \/ InitOk
    \/ SweepDone \/ ReleaseTimeout \/ SupervisorCancel
    \/ DrainSettled \/ DrainTimeout
    \/ Classify

Terminated == pc = "done" /\ UNCHANGED vars

Next == Signal \/ Internal \/ Terminated

Spec == Init /\ [][Next]_vars /\ WF_vars(Internal)

TypeOK ==
    /\ stopReq \in BOOLEAN
    /\ pc \in Pcs
    /\ outcome \in Outcomes \cup {"none"}
    /\ recorded \in 0..1
    /\ sweepRes \in SweepResults
    /\ drain \in {"none", "running", "settled", "incomplete"}
    /\ stopAtAdmit \in BOOLEAN
    /\ classifiedStop \in BOOLEAN
    /\ touched \in BOOLEAN
    /\ wroteManifest \in BOOLEAN
    /\ sweepStarted \in BOOLEAN

\* Outcome recorded exactly once, and only when the run is done.
OutcomeOnce == recorded <= 1 /\ ((pc = "done") <=> (recorded = 1))

\* A run admitted after shutdown was requested does no account/plan/sweep work.
NoWorkAfterStop == stopAtAdmit => ~touched

\* Once shutdown was requested at admission, no sweep manifest is written.
NoSweepAfterStop == stopAtAdmit => ~sweepStarted

\* ShutdownIncomplete is an interruption when shutdown was requested at
\* classify time, and an ordinary failure otherwise.
DrainIncompleteInterrupted ==
    (pc = "done" /\ sweepRes = "shutdownIncomplete") =>
        outcome = IF classifiedStop THEN "Interrupted" ELSE "Failed"

\* A cancelled sweep is classified Interrupted.
CancelledInterrupted ==
    (pc = "done" /\ sweepRes = "cancelled") => outcome = "Interrupted"

\* A run reports Completed only when the sweep itself completed cleanly.
CompletedOnlyOnCleanSweep ==
    (pc = "done" /\ outcome = "Completed") => sweepRes = "ok_complete"

\* Liveness: a run always returns, and a shutdown signal at any point leads to
\* run_profile returning.
RunTerminates == <>(pc = "done")
ShutdownCompletes == stopReq ~> (pc = "done")
====
