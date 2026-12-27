---- MODULE Shutdown ----
EXTENDS Naturals, TLC

CONSTANTS
    BUG_NO_ADMIT_CHECK,
    BUG_CLASSIFY_INCOMPLETE_FAILED

Outcomes == {"Completed", "Failed", "NotOwner", "Interrupted"}
Pcs == {"admit", "account", "plan", "init", "sweep", "drain", "classify", "done"}
SweepResults == {"none", "ok_complete", "ok_issues", "err", "cancelled", "shutdownIncomplete"}

VARIABLES
    stopReq,
    pc,
    outcome,
    recorded,
    sweepRes,
    drain,
    stopAtAdmit,
    classifiedStop,
    touched,
    wroteManifest,
    sweepStarted

vars == <<stopReq, pc, outcome, recorded, sweepRes, drain, stopAtAdmit,
          classifiedStop, touched, wroteManifest, sweepStarted>>

Finish(o) == /\ outcome' = o
             /\ recorded' = recorded + 1
             /\ pc' = "done"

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

InitCancelled ==
    /\ pc = "init"
    /\ stopReq
    /\ sweepRes' = "cancelled"
    /\ pc' = "classify"
    /\ UNCHANGED <<stopReq, outcome, recorded, drain, stopAtAdmit, classifiedStop,
                   touched, wroteManifest, sweepStarted>>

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

OutcomeOnce == recorded <= 1 /\ ((pc = "done") <=> (recorded = 1))

NoWorkAfterStop == stopAtAdmit => ~touched

NoSweepAfterStop == stopAtAdmit => ~sweepStarted

DrainIncompleteInterrupted ==
    (pc = "done" /\ sweepRes = "shutdownIncomplete") =>
        outcome = IF classifiedStop THEN "Interrupted" ELSE "Failed"

CancelledInterrupted ==
    (pc = "done" /\ sweepRes = "cancelled") => outcome = "Interrupted"

CompletedOnlyOnCleanSweep ==
    (pc = "done" /\ outcome = "Completed") => sweepRes = "ok_complete"

RunTerminates == <>(pc = "done")
ShutdownCompletes == stopReq ~> (pc = "done")
====
