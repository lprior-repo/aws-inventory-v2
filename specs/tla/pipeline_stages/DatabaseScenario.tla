---- MODULE DatabaseScenario ----
(*
Model of one cmdb-bench PostgreSQL database case (one sample owning one disposable database).

Sources (aws-inventory-v2):
  crates/cmdb-bench/src/suite/database/types.rs:57-78    Phase {Insert, TagUpdate, Replay}
  crates/cmdb-bench/src/suite/database/types.rs:71-77    Phase::pipeline(): maps onto pipeline::Phase
  crates/cmdb-bench/src/suite/database/types.rs:160-165  State {Loaded, Analyzed, Vacuumed}
  crates/cmdb-bench/src/suite/database/types.rs:330-334  update/replay needs initial resources
  crates/cmdb-bench/src/pipeline.rs:129-134              pipeline Phase {Initial, TagUpdate, Replay} (shared enum only)
  crates/cmdb-bench/src/pipeline.rs:228-233, 275-300     the separate `pipeline` command (main.rs:223). NOT the
                                                          database case path; the database case does not call
                                                          pipeline::run or run_phase.
  crates/cmdb-bench/src/suite/database/write.rs:64-80    write::run: non-Insert seeds Insert first;
                                                          Replay runs TagUpdate then Replay; each `?` stops the case
  crates/cmdb-bench/src/suite/database/write.rs:83-100   write::seed = Insert phase
  crates/cmdb-bench/src/suite/database/write.rs:144-162  phase(): seed_works, prepared, oracle::check
  crates/cmdb-bench/src/suite/database/write.rs:419-436  validate_totals: changed == 0 and deleted == 0 for every phase
  crates/cmdb-bench/src/suite/database/read.rs:19-20     read::run: seed, then fixture.state(case.state)
  crates/cmdb-bench/src/suite/database/read.rs:249-250   export: seed, then fixture.state
  crates/cmdb-bench/src/suite/database/read.rs:330-331   ready: seed_ready (Insert), then state(Analyzed), then first page
  crates/cmdb-bench/src/suite/database/fixture.rs:65-81  validate(): disables autovacuum for Read/Export before any state change
  crates/cmdb-bench/src/suite/database/fixture.rs:77-79  the autovacuum-disable call (read/export only)
  crates/cmdb-bench/src/suite/database/fixture.rs:107-118 state(): Loaded = no-op, Analyzed = ANALYZE, Vacuumed = VACUUM (ANALYZE)
  crates/cmdb-bench/src/suite/database.rs:20-52          run(): TestDatabase created; database.finish runs on every outcome
  crates/cmdb-bench/src/suite/database.rs:43-51          cleanup Err turns an Ok result into Err
  crates/cmdb-bench/src/suite/database.rs:54-72          run_owned(): fixture.close runs on every outcome (Err at :66-67)

Simplifications:
  - Each case kind is fixed at Init (nondeterministic choice over all kinds and states).
  - Shape is assumed non-empty (types.rs:330 rejects empty shapes for non-Insert phases).
  - Oracle and totals checks are collapsed into the step's nondeterministic ok/err outcome.
  - Autovacuum is modelled as a single nondeterministic ANALYZE-like action that is enabled only
    while autovacuum is enabled. Fixture::validate disables it for Read/Export before any state step
    (fixture.rs:77-79), but only on the four tables listed at fixture.rs:129. The single flag stands
    for that set; it does not cover other tables the read path touches (see README).
  - Store/pool close ordering (fixture.rs:83-89) is not modelled. Cleanup failure (fixture.close or
    database.finish) is one nondeterministic bit, cleanupErr.
*)
EXTENDS Naturals, Sequences

Kinds == {"insert", "tagupdate", "replay", "read", "export", "ready"}
RStates == {"loaded", "analyzed", "vacuumed"}
Stats == {"none", "analyzed", "vacuumed"}
Statuses == {"running", "ok", "failed", "closed"}
Verdicts == {"none", "pass", "fail"}

\* Step names. Each step is an action on the database.
\*   Insert     : pipeline Phase::Initial / write::seed        (types.rs:71-77, pipeline.rs:129-134)
\*   TagUpdate  : pipeline Phase::TagUpdate                     (pipeline.rs:131-132)
\*   Replay     : pipeline Phase::Replay                        (pipeline.rs:133)
\*   State      : fixture.state(...)  (ANALYZE / VACUUM ANALYZE or no-op)
\*   Query      : read / export / first-page read after state
Plan(kind) ==
    CASE kind = "insert"    -> <<"Insert">>
      [] kind = "tagupdate" -> <<"Insert", "TagUpdate">>
      [] kind = "replay"    -> <<"Insert", "TagUpdate", "Replay">>
      [] kind = "read"      -> <<"Insert", "State", "Query">>
      [] kind = "export"    -> <<"Insert", "State", "Query">>
      [] kind = "ready"     -> <<"Insert", "State", "Query">>

VARIABLES
    kind,        \* case kind (fixed after Init)
    rstate,      \* requested State for read/export/ready (fixed after Init)
    pc,          \* index into Plan(kind) of the next step
    status,      \* running | ok | failed | closed
    dbOpen,      \* TestDatabase still exists
    autovacOn,   \* autovacuum enabled on the fixture tables
    stats,       \* planner statistics state: none | analyzed | vacuumed
    inserted,    \* initial resources exist
    tagged,      \* TagUpdate has completed
    replayed,    \* Replay has completed
    verdict      \* value returned by run() after cleanup: none | pass | fail

vars == <<kind, rstate, pc, status, dbOpen, autovacOn, stats, inserted, tagged, replayed, verdict>>

IsRead(k) == k \in {"read", "export"}

\* read.rs:330-331: ready always analyzes; read/export use the requested state.
EffState == IF kind = "ready" THEN "analyzed" ELSE rstate

Init ==
    /\ kind \in Kinds
    /\ rstate \in RStates
    /\ pc = 1
    /\ status = "running"
    /\ dbOpen = TRUE
    \* fixture.rs:77-79: Read/Export disable autovacuum at fixture creation (on the fixture tables).
    /\ autovacOn = ~IsRead(kind)
    /\ stats = "none"
    /\ inserted = FALSE
    /\ tagged = FALSE
    /\ replayed = FALSE
    /\ verdict = "none"

\* Runs one step of the plan if all prior steps succeeded (write.rs:64-80: each `?` stops the case).
\* A step may nondeterministically fail, which stops the plan (see StepFail).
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
          /\ inserted                          \* types.rs:330 / write.rs:64-80: needs initial resources
          /\ pc' = pc + 1
          /\ tagged' = TRUE
          /\ UNCHANGED <<inserted, replayed, stats, autovacOn>>
       \/ /\ step = "Replay"
          /\ tagged                            \* write.rs:73-80: Replay runs after TagUpdate
          /\ pc' = pc + 1
          /\ replayed' = TRUE
          /\ UNCHANGED <<inserted, tagged, stats, autovacOn>>
       \/ /\ step = "State"
          /\ inserted                          \* read.rs:19-20 / read.rs:330-331: seed before state
          /\ pc' = pc + 1
          /\ stats' = IF EffState = "loaded" THEN stats
                      ELSE IF EffState = "analyzed" THEN "analyzed" ELSE "vacuumed"
          /\ UNCHANGED <<inserted, tagged, replayed, autovacOn>>
       \/ /\ step = "Query"
          /\ inserted
          /\ IF IsRead(kind) THEN autovacOn = FALSE ELSE TRUE
                 \* fixture.rs:77-79: read/export run only with autovacuum disabled
          /\ pc' = pc + 1
          /\ UNCHANGED <<inserted, tagged, replayed, stats, autovacOn>>
    /\ UNCHANGED <<kind, rstate, status, dbOpen, verdict>>

\* write.rs:64-80: a failing step stops the fold; no later step runs.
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

\* Autovacuum can only analyze while enabled; disabled for read/export (fixture.rs:77-79).
AutoAnalyze ==
    /\ dbOpen
    /\ autovacOn
    /\ inserted
    /\ stats' = "analyzed"
    /\ UNCHANGED <<kind, rstate, pc, status, dbOpen, autovacOn, inserted, tagged, replayed, verdict>>

\* Cleanup (database.rs:43, 54-72): always runs once the case is ok or failed. A cleanup Err
\* turns an Ok result into a failure (database.rs:43-51, 66-67).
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

\* ---------------------------------------------------------------- type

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

\* ---------------------------------------------------------------- safety

\* Phase ordering: TagUpdate needs Insert; Replay needs TagUpdate (write.rs:64-80, write.rs:73-80).
\* Enforced both by the plan order and by the StepOk guards on inserted/tagged.
PhaseOrder == (tagged => inserted) /\ (replayed => tagged)

\* Every case kind's executed prefix matches its plan: no step runs out of plan order.
PlanOrder ==
    \/ kind = "insert"    => pc <= 2
    \/ kind = "tagupdate" => pc <= 3
    \/ kind = "replay"    => pc <= 4
    \/ kind \in {"read", "export", "ready"} => pc <= 4

\* Read/export queries never observe autovacuum (fixture.rs:77-79). Checked while the DB is live.
\* autovacOn is assigned only in Init, so this is an Init-level fact about the modelled tables.
ReadsSeeNoAutovacuum ==
    (dbOpen /\ IsRead(kind)) => (~autovacOn)

\* Once a read-style state is applied, nothing but the explicit state may change it.
StatsPinned ==
    (IsRead(kind) /\ pc > 2 /\ EffState # "loaded") => (stats = EffState)

\* The database is torn down exactly when the run is closed; no step touches it after close.
DbLifecycle == (status = "closed") <=> (~dbOpen)

\* A verdict exists exactly when the run is closed (run() returns only after cleanup).
VerdictIffClosed == (status = "closed") <=> (verdict # "none")

\* A passing verdict requires the whole plan to have completed.
PassNeedsPlan == verdict = "pass" => pc > Len(Plan(kind))

\* A successful status implies the plan is complete.
NoSuccessWithoutPlan == status = "ok" => pc > Len(Plan(kind))

\* Action property: once a case failed, the only remaining transition is cleanup.
StopAfterFailure ==
    [][ (status = "failed") => (pc' = pc /\ inserted' = inserted /\ status' \in {"failed", "closed"}) ]_vars

\* ---------------------------------------------------------------- liveness

EventuallyClosed == <>(status = "closed")

=============================================================================
