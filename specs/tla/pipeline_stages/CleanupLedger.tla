---- MODULE CleanupLedger ----
EXTENDS Naturals

Names == {"a", "b"}
Ownership == {"none", "pending", "owned"}
Phases == {"parse", "settle", "done"}
Outcomes == {"notrun", "failed", "incomplete", "ok"}

VARIABLES
    phase,
    rec,
    st,
    issue,
    hadPending,
    settled,
    dropped,
    ownedFail,
    pendingFail,
    remaining,
    settleDone,
    outcome

vars == <<phase, rec, st, issue, hadPending, settled, dropped,
           ownedFail, pendingFail, remaining, settleDone, outcome>>

Init ==
    /\ phase = "parse"
    /\ rec = 0
    /\ st = [n \in Names |-> "none"]
    /\ issue = FALSE
    /\ hadPending = FALSE
    /\ settled = {}
    /\ dropped = {}
    /\ ownedFail = FALSE
    /\ pendingFail = FALSE
    /\ remaining = FALSE
    /\ settleDone = FALSE
    /\ outcome = "notrun"

ParseStep ==
    /\ phase = "parse"
    /\ ~issue
    /\ rec < 3
    /\ \E n \in Names, k \in {"pending", "owned", "unknown", "notab"} :
        /\ CASE k = "pending"
                 -> st' = [st EXCEPT ![n] = "pending"]
                    /\ issue' = FALSE
           [] k = "owned" /\ st[n] = "pending"
                 -> st' = [st EXCEPT ![n] = "owned"]
                    /\ issue' = FALSE
           [] k = "owned" /\ st[n] # "pending"
                 -> st' = st
                    /\ issue' = TRUE
           [] k = "unknown"
                 -> st' = st
                    /\ issue' = TRUE
           [] k = "notab"
                 -> st' = st
                    /\ issue' = TRUE
        /\ rec' = rec + 1
        /\ hadPending' = (hadPending \/ k = "pending")
        /\ UNCHANGED <<phase, settled, dropped, ownedFail, pendingFail,
                       remaining, settleDone, outcome>>

ToSettle ==
    /\ phase = "parse"
    /\ (issue \/ rec = 3)
    /\ phase' = "settle"
    /\ UNCHANGED <<rec, st, issue, hadPending, settled, dropped, ownedFail,
                   pendingFail, remaining, settleDone, outcome>>

SettleAll ==
    /\ phase = "settle"
    /\ ~settleDone
    /\ \E ownOK \in [Names -> BOOLEAN], pendOK \in [Names -> BOOLEAN], rem \in BOOLEAN :
        /\ dropped' = {m \in Names : st[m] = "owned" /\ ownOK[m]}
        /\ settled' = {m \in Names : st[m] = "owned" /\ ownOK[m]}
                    \cup {m \in Names : st[m] = "pending" /\ pendOK[m]}
        /\ ownedFail' = \E m \in Names : st[m] = "owned" /\ ~ownOK[m]
        /\ pendingFail' = \E m \in Names : st[m] = "pending" /\ ~pendOK[m]
        /\ remaining' = rem
        /\ settleDone' = TRUE
        /\ UNCHANGED <<phase, rec, st, issue, hadPending, outcome>>

FinishSettle ==
    /\ phase = "settle"
    /\ settleDone
    /\ phase' = "done"
    /\ outcome' = IF issue THEN "failed"
                   ELSE IF ownedFail \/ pendingFail THEN "failed"
                   ELSE IF (\E m \in Names : st[m] = "pending") /\ remaining
                        THEN "incomplete"
                   ELSE "ok"
    /\ UNCHANGED <<rec, st, issue, hadPending, settled, dropped, ownedFail,
                   pendingFail, remaining, settleDone>>

Terminated == phase = "done" /\ UNCHANGED vars

Next ==
    \/ ParseStep \/ ToSettle \/ SettleAll \/ FinishSettle \/ Terminated

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
    /\ phase \in Phases
    /\ rec \in {0, 1, 2, 3}
    /\ st \in [Names -> Ownership]
    /\ issue \in BOOLEAN
    /\ hadPending \in BOOLEAN
    /\ \A m \in settled : m \in Names
    /\ \A m \in dropped : m \in Names
    /\ ownedFail \in BOOLEAN
    /\ pendingFail \in BOOLEAN
    /\ remaining \in BOOLEAN
    /\ settleDone \in BOOLEAN
    /\ outcome \in Outcomes

PendingNeverDropped ==
    \A m \in Names : st[m] = "pending" => ~(m \in dropped)

OwnedDropNeedsSettlement ==
    \A m \in Names : m \in dropped => m \in settled

DroppedImpliesOwned ==
    \A m \in Names : m \in dropped => st[m] = "owned"

OwnedNeedsPriorPending ==
    \A m \in Names : st[m] = "owned" => hadPending

IssueMeansFailure ==
    phase = "done" => (issue => outcome = "failed")

EventuallyDone == <>(phase = "done")

====