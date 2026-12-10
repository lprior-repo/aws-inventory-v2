---- MODULE TagPageBudget ----
EXTENDS Naturals, TLC

CONSTANT Fault
VARIABLES budget, needed, calls, emitted, remaining, done, outcome

vars == <<budget, needed, calls, emitted, remaining, done, outcome>>

Init ==
    /\ budget \in 0..3
    /\ needed \in 1..4
    /\ calls = 0
    /\ emitted = 0
    /\ remaining = budget
    /\ done = FALSE
    /\ outcome = "running"

Finish(result) ==
    /\ outcome' = result
    /\ UNCHANGED <<budget, needed, calls, emitted, remaining, done>>
    /\ PrintT(<<"TAG_RECEIPT", budget, needed, calls, emitted, result>>)

Read ==
    /\ remaining > 0 \/ Fault = "extra-fetch"
    /\ calls' = calls + 1
    /\ remaining' = IF remaining > 0 THEN remaining - 1 ELSE 0
    /\ done' = (calls' = needed)
    /\ emitted' = IF Fault = "drop-last" /\ remaining = 1 THEN emitted ELSE emitted + 1
    /\ UNCHANGED <<budget, needed, outcome>>

Next ==
    IF outcome # "running"
    THEN UNCHANGED vars
    ELSE IF done /\ ~(Fault = "debit-first" /\ remaining = 0)
         THEN Finish("ok")
         ELSE IF remaining = 0 /\ Fault # "extra-fetch"
              THEN Finish("bound")
              ELSE Read

Spec == Init /\ [][Next]_vars

ExpectedCount == IF needed <= budget THEN needed ELSE budget

CallLimit == calls <= budget
EveryFetchedPageEmitted == emitted = calls
CorrectTerminal ==
    outcome = "running" \/
    /\ calls = ExpectedCount
    /\ outcome = IF needed <= budget THEN "ok" ELSE "bound"
====
