---- MODULE OperationsReceipt ----
EXTENDS Naturals
CONSTANT Fence, WrongFence
VARIABLES view, inflight, queued, report, state
vars == <<view,inflight,queued,report,state>>
Init == /\ view = "a" /\ inflight = "none" /\ queued = FALSE
        /\ report = "a" /\ state = "ready"
Change(v) ==
    /\ v # view /\ view' = v
    /\ IF inflight = "none"
       THEN /\ inflight' = v /\ queued' = FALSE
       ELSE /\ inflight' = inflight /\ queued' = TRUE
    /\ state' = "loading" /\ UNCHANGED report
Receipt(ok) ==
    /\ inflight # "none" /\ UNCHANGED view
    /\ IF queued
        THEN /\ queued' = FALSE /\ inflight' = view
             /\ state' = "loading" /\ UNCHANGED report
        ELSE /\ queued' = FALSE /\ inflight' = "none"
             /\ state' = IF ok THEN "ready" ELSE "error"
             /\ report' = IF ok THEN inflight ELSE report
Next == (\E v \in {"a","b"} : Change(v)) \/ (\E ok \in BOOLEAN : Receipt(ok))
Spec == Init /\ [][Next]_vars
Actionable == /\ report # "none"
              /\ ~Fence \/ IF WrongFence THEN state # "loading" ELSE report = view
ActionMatchesCurrent == Actionable => report = view
NoOldAfterError == ~(state = "error" /\ report # view)
NoCurrentAvailableAfterRoundTrip == ~(Actionable /\ state = "error" /\ report = view)
====
