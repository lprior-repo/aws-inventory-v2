---- MODULE DatabaseScenario ----
EXTENDS Naturals, Sequences

Kinds == {"insert", "tagupdate", "replay", "read", "export", "ready"}
RStates == {"loaded", "analyzed", "vacuumed"}
Stats == {"none", "analyzed", "vacuumed"}
Statuses == {"running", "ok", "failed", "closed"}
Verdicts == {"none", "pass", "fail"}

Plan(kind) ==
    CASE kind = "insert"    -> <<"Insert">>
      [] kind = "tagupdate" -> <<"Insert", "TagUpdate">>
      [] kind = "replay"    -> <<"Insert", "TagUpdate", "Replay">>
      [] kind = "read"      -> <<"Insert", "State", "Query">>
      [] kind = "export"    -> <<"Insert", "State", "Query">>
      [] kind = "ready"     -> <<"Insert", "State", "Query">>

VARIABLES
    kind,
    rstate,
    pc,
    status,
    dbOpen,
    autovacOn,
    stats,
    inserted,
    tagged,
    replayed,
    verdict

vars == <<kind, rstate, pc, status, dbOpen, autovacOn, stats, inserted, tagged, replayed, verdict>>

IsRead(k) == k \in {"read", "export"}

EffState == IF kind = "ready" THEN "analyzed" ELSE rstate

Init ==
    /\ kind \in Kinds
    /\ rstate \in RStates
    /\ pc = 1
    /\ status = "running"
    /\ dbOpen = TRUE
    /\ autovacOn = ~IsRead(kind)
    /\ stats = "none"
    /\ inserted = FALSE
    /\ tagged = FALSE
    /\ replayed = FALSE
    /\ verdict = "none"

StepOk ==
    LET step == Plan(kind)[pc] IN
    /\ status = "running"
    /\ dbOpen
    /\ pc <= Len(Plan(kind))
    /\ \/ /\ step = "Insert"
          /\ pc' = pc + 1
          /\ inserted' = TRUE
          /\ UNCHANGED <<tagged, replayed, stats, autovacOn>>
       \/ /\ step = "TagUpdate"
          /\ inserted
          /\ pc' = pc + 1
          /\ tagged' = TRUE
          /\ UNCHANGED <<inserted, replayed, stats, autovacOn>>
       \/ /\ step = "Replay"
          /\ tagged
          /\ pc' = pc + 1
          /\ replayed' = TRUE
          /\ UNCHANGED <<inserted, tagged, stats, autovacOn>>
       \/ /\ step = "State"
          /\ inserted
          /\ pc' = pc + 1
          /\ stats' = IF EffState = "loaded" THEN stats
                      ELSE IF EffState = "analyzed" THEN "analyzed" ELSE "vacuumed"
          /\ UNCHANGED <<inserted, tagged, replayed, autovacOn>>
       \/ /\ step = "Query"
          /\ inserted
          /\ IF IsRead(kind) THEN autovacOn = FALSE ELSE TRUE
          /\ pc' = pc + 1
          /\ UNCHANGED <<inserted, tagged, replayed, stats, autovacOn>>
    /\ UNCHANGED <<kind, rstate, status, dbOpen, verdict>>

StepFail ==
    /\ status = "running"
    /\ dbOpen
    /\ pc <= Len(Plan(kind))
    /\ status' = "failed"
    /\ UNCHANGED <<kind, rstate, pc, dbOpen, autovacOn, stats, inserted, tagged, replayed, verdict>>

PlanDone ==
    /\ status = "running"
    /\ pc > Len(Plan(kind))
    /\ status' = "ok"
    /\ UNCHANGED <<kind, rstate, pc, dbOpen, autovacOn, stats, inserted, tagged, replayed, verdict>>

AutoAnalyze ==
    /\ dbOpen
    /\ autovacOn
    /\ inserted
    /\ stats' = "analyzed"
    /\ UNCHANGED <<kind, rstate, pc, status, dbOpen, autovacOn, inserted, tagged, replayed, verdict>>

Close ==
    /\ status \in {"ok", "failed"}
    /\ dbOpen' = FALSE
    /\ status' = "closed"
    /\ \E cleanupErr \in BOOLEAN :
        verdict' = IF status = "ok" /\ ~cleanupErr THEN "pass" ELSE "fail"
    /\ UNCHANGED <<kind, rstate, pc, autovacOn, stats, inserted, tagged, replayed>>

Terminated == status = "closed" /\ UNCHANGED vars

Next ==
    \/ StepOk \/ StepFail \/ PlanDone
    \/ AutoAnalyze
    \/ Close
    \/ Terminated

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
    /\ kind \in Kinds
    /\ rstate \in RStates
    /\ pc \in 1..4
    /\ status \in Statuses
    /\ dbOpen \in BOOLEAN
    /\ autovacOn \in BOOLEAN
    /\ stats \in Stats
    /\ inserted \in BOOLEAN
    /\ tagged \in BOOLEAN
    /\ replayed \in BOOLEAN
    /\ verdict \in Verdicts

PhaseOrder == (tagged => inserted) /\ (replayed => tagged)

PlanOrder == pc \in 1..(Len(Plan(kind)) + 1)

ReadsSeeNoAutovacuum ==
    (dbOpen /\ IsRead(kind)) => (~autovacOn)

StatsPinned ==
    (IsRead(kind) /\ pc > 2 /\ EffState # "loaded") => (stats = EffState)

DbLifecycle == (status = "closed") <=> (~dbOpen)

VerdictIffClosed == (status = "closed") <=> (verdict # "none")

PassNeedsPlan == verdict = "pass" => pc > Len(Plan(kind))

NoSuccessWithoutPlan == status = "ok" => pc > Len(Plan(kind))

StopAfterFailure ==
    [][ (status = "failed") => (pc' = pc /\ inserted' = inserted /\ status' \in {"failed", "closed"}) ]_vars

EventuallyClosed == <>(status = "closed")

=============================================================================
