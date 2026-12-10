---------------------------- MODULE E2eKeep ----------------------------
EXTENDS Naturals
CONSTANT Override
VARIABLES keep, interrupted, phase, signal, children, db, result
vars == <<keep, interrupted, phase, signal, children, db, result>>
Init == /\ keep \in BOOLEAN
        /\ interrupted \in BOOLEAN
        /\ phase = "begin"
        /\ signal = "none"
        /\ children = "none"
        /\ db = "owned"
        /\ result = "none"
Begin == /\ phase = "begin"
         /\ phase' = IF keep /\ (~interrupted \/ Override = "enter") THEN "signal" ELSE "children"
         /\ UNCHANGED <<keep, interrupted, signal, children, db, result>>
SecondSignal == /\ phase = "signal"
                /\ signal' \in {"ok", "error"}
                /\ phase' = "children"
                /\ UNCHANGED <<keep, interrupted, children, db, result>>
StopChildren == /\ phase = "children"
                /\ children' \in {"ok", "error"}
                /\ phase' = "db"
                /\ UNCHANGED <<keep, interrupted, signal, db, result>>
Retain == /\ phase = "db"
          /\ signal = "ok" \/ (Override = "signal-error" /\ signal = "error")
          /\ db' = "retain-requested"
          /\ result' = IF children = "ok" THEN "ok" ELSE "children"
          /\ phase' = "done"
          /\ UNCHANGED <<keep, interrupted, signal, children>>
Release == /\ phase = "db"
           /\ signal # "ok"
           /\ ~(Override = "signal-error" /\ signal = "error")
           /\ db' \in {"finish-ok", "finish-error"}
           /\ result' = IF signal = "error" THEN "signal" ELSE
                          IF children = "error" THEN "children" ELSE
                          IF db' = "finish-error" THEN "database" ELSE "ok"
           /\ phase' = "done"
           /\ UNCHANGED <<keep, interrupted, signal, children>>
Done == /\ phase = "done" /\ UNCHANGED vars
Next == Begin \/ SecondSignal \/ StopChildren \/ Retain \/ Release \/ Done
Spec == Init /\ [][Next]_vars
RetainNeedsReceipt == db = "retain-requested" => keep /\ ~interrupted /\ signal = "ok" /\ children # "none"
NoSwallowedError == phase = "done" /\ result = "ok" =>
                    signal # "error" /\ children = "ok" /\ db # "finish-error"
RetainDespiteChildFailureUnreachable == ~(db = "retain-requested" /\ children = "error")
========================================================================
