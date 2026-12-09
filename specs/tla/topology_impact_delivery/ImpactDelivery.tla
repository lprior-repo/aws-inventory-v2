---------------------------- MODULE ImpactDelivery ----------------------------
CONSTANT Protected
VARIABLES root, pending, fresh, reply, report, reportFresh, hidden
vars == <<root, pending, fresh, reply, report, reportFresh, hidden>>

Init ==
  /\ root = FALSE /\ pending = FALSE /\ fresh = FALSE
  /\ reply = "none" /\ report = "none" /\ reportFresh = FALSE /\ hidden = FALSE

Launch ==
  /\ ~pending
  /\ root' = TRUE /\ pending' = TRUE /\ fresh' = TRUE
  /\ reply' = "none" /\ report' = "none" /\ reportFresh' = FALSE /\ hidden' = FALSE

SpawnFails ==
  /\ ~pending
  /\ root' = TRUE /\ report' = "error" /\ reportFresh' = TRUE /\ hidden' = FALSE
  /\ UNCHANGED <<pending, fresh, reply>>

Explore ==
  /\ report' = "none" /\ reportFresh' = FALSE /\ hidden' = TRUE /\ fresh' = FALSE
  /\ UNCHANGED <<root, pending, reply>>

Clear ==
  /\ root' = FALSE /\ report' = "none" /\ reportFresh' = FALSE /\ fresh' = FALSE
  /\ UNCHANGED <<pending, reply, hidden>>

FinishWorker(outcome) ==
  /\ pending /\ reply = "none"
  /\ reply' = outcome
  /\ UNCHANGED <<root, pending, fresh, report, reportFresh, hidden>>

Poll ==
  /\ pending /\ reply # "none"
  /\ pending' = FALSE /\ reply' = "none" /\ fresh' = FALSE
  /\ IF root /\ (~Protected \/ fresh)
        THEN /\ report' = reply /\ reportFresh' = fresh
        ELSE /\ UNCHANGED <<report, reportFresh>>
  /\ UNCHANGED <<root, hidden>>

Next == Launch \/ SpawnFails \/ Explore \/ Clear \/ Poll
        \/ \E outcome \in {"success", "error"} : FinishWorker(outcome)

Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ root \in BOOLEAN /\ pending \in BOOLEAN /\ fresh \in BOOLEAN
  /\ reply \in {"none", "success", "error"}
  /\ report \in {"none", "success", "error"} /\ reportFresh \in BOOLEAN
  /\ hidden \in BOOLEAN
  /\ (~pending => ~fresh /\ reply = "none")
  /\ (~root => report = "none")

CanCopy == report = "success"
CanvasImpact == ~hidden /\ CanCopy
Status == IF ~root THEN "NoRoot"
          ELSE IF report # "none" THEN report
          ELSE IF ~Protected \/ (pending /\ fresh) THEN "Tracing"
          ELSE "Idle"
HiddenCanvasSafe == hidden => ~CanvasImpact
NeverDeliversInvalidated == report # "none" => reportFresh
NoStaleCopy == CanCopy => reportFresh
TracingHasWorker == Status = "Tracing" => pending /\ fresh
NeverCanCopy == ~CanCopy
NeverRootIdle == ~(root /\ hidden /\ ~pending /\ Status = "Idle")
=============================================================================
