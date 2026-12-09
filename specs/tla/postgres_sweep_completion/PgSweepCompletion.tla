---- MODULE PgSweepCompletion ----
EXTENDS Integers, TLC
CONSTANT Mode
VARIABLES phase, path, rows, historical, stagedEnd, publishedEnd, outcome
vars == <<phase,path,rows,historical,stagedEnd,publishedEnd,outcome>>

DataTimes == 1..3
RowStates == {"pending", "complete", "partial", "excluded"}
RowOptions == [kind : RowStates, observed : DataTimes]
Ready(r) == r.kind # "pending"
CurrentAuthority(r) == r.kind \in {"complete", "partial"}
DataReady == \A i \in 1..2 : Ready(rows[i])
ExcludedOnly == \A i \in 1..2 : rows[i].kind = "excluded"
CleanAuthority == \A i \in 1..2 : CurrentAuthority(rows[i]) => rows[i].kind = "complete"
Max(x,y) == IF x > y THEN x ELSE y
QueueEnd == Max(rows[1].observed,rows[2].observed)
MarkEnd == IF Mode = "history" THEN Max(QueueEnd,historical) ELSE QueueEnd

Init == /\ phase = "idle" /\ path = "none"
        /\ rows = [i \in 1..2 |-> [kind |-> "pending", observed |-> 1]]
        /\ historical = 0 /\ stagedEnd = 0 /\ publishedEnd = 0
        /\ outcome = "none"

Begin == /\ phase = "idle"
         /\ phase' = "active"
         /\ path' \in {"normal","exclusions"}
         /\ rows' \in [1..2 -> RowOptions]
         /\ historical' \in {0,4}
         /\ UNCHANGED <<stagedEnd,publishedEnd,outcome>>

Stage == /\ phase = "active"
         /\ (IF path = "normal" THEN DataReady ELSE ExcludedOnly)
         /\ phase' = "marked"
         /\ stagedEnd' = IF CleanAuthority \/ Mode = "authority" THEN MarkEnd ELSE 0
         /\ publishedEnd' = IF Mode = "early" THEN stagedEnd' ELSE publishedEnd
         /\ UNCHANGED <<path,rows,historical,outcome>>

Skip == /\ phase = "active"
        /\ ~(IF path = "normal" THEN DataReady ELSE ExcludedOnly)
        /\ phase' = "done" /\ outcome' = "skipped"
        /\ UNCHANGED <<path,rows,historical,stagedEnd,publishedEnd>>

FinishWork == /\ phase = "marked"
              /\ phase' = "settled"
              /\ UNCHANGED <<path,rows,historical,stagedEnd,publishedEnd,outcome>>

Rollback == /\ phase \in {"marked","settled"}
            /\ phase' = "done" /\ outcome' = "rolled-back" /\ stagedEnd' = 0
            /\ UNCHANGED <<path,rows,historical,publishedEnd>>

Commit == /\ phase = "settled"
          /\ phase' = "done" /\ outcome' = "committed"
          /\ publishedEnd' = stagedEnd
          /\ UNCHANGED <<path,rows,historical,stagedEnd>>

Done == phase = "done" /\ UNCHANGED vars
Next == Begin \/ Stage \/ Skip \/ FinishWork \/ Rollback \/ Commit \/ Done
Spec == Init /\ [][Next]_vars

Typed == /\ phase \in {"idle","active","marked","settled","done"}
         /\ outcome \in {"none","skipped","rolled-back","committed"}
         /\ path \in {"none","normal","exclusions"} /\ rows \in [1..2 -> RowOptions]
         /\ historical \in {0,4}
         /\ stagedEnd \in 0..4 /\ publishedEnd \in 0..4
VisibleOnlyAfterCommit == publishedEnd > 0 => outcome = "committed"
CurrentAuthorityComplete == publishedEnd > 0 => DataReady /\ CleanAuthority
EndFromQueue == publishedEnd > 0 => publishedEnd = QueueEnd
SuccessfulMarkNotLost == (outcome = "committed" /\ CleanAuthority) => publishedEnd > 0
NoExcludedSuccess == ~(path = "exclusions" /\ publishedEnd > 0)
NoRollbackAfterMark == ~(outcome = "rolled-back" /\ CleanAuthority)
NoHistoricalTimestampAhead == publishedEnd = 0 \/ publishedEnd >= historical
====
