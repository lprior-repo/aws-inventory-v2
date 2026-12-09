---- MODULE HarnessWorkflow ----
(*
Model of the harness E2E stage workflow.

Sources (aws-inventory-v2):
  crates/harness/src/e2e/workflow.rs:55-73  stages(): Baseline, Seed, Sweep, Counts, Resweep via try_fold;
                                             first Err stops the fold (no later stage runs).
  crates/harness/src/e2e/workflow.rs:31-33  drive() (ctrl-c source); :35-53 drive_until(): finish(interrupted) ALWAYS runs after the
                                             stage fold returns Ok, Err, or the ctrl-c arm wins the select.
  crates/harness/src/e2e/workflow.rs:35-42  tokio::select! between stages and interrupt; interrupt
                                             drops the in-flight stage future.
  crates/harness/src/e2e.rs:61-69           Run::stage dispatch (e2e.rs is a sibling of e2e/, not inside it).
  crates/harness/src/e2e.rs:91-98           Run::baseline = sweep(Baseline) then capture_baseline.
  crates/harness/src/e2e.rs:100-123         Run::verify_counts: needs baseline (ok_or), then
                                             reject_recorded_failure(self.failed).
  crates/harness/src/e2e.rs:125-144         Run::sweep: non-Resweep records first failure (soft);
                                             Resweep hard-requires failed==0 and resource_writes==0.
  crates/harness/src/e2e.rs:147-163         first_failure / reject_recorded_failure.
  crates/harness/src/e2e/collector.rs:128-130 non-accepted collector exit is a hard Err.
  crates/harness/src/e2e.rs:71-87           Run::finish (stack + database cleanup, keep/interrupt branches).

Stage outcome classes modelled nondeterministically:
  ok       : stage returns Ok
  soft     : Baseline/Sweep only; records failed>0 in Run.failed but returns Ok
  hard     : stage returns Err (stops the workflow)
*)
EXTENDS Naturals, Sequences

Names == <<"baseline", "seed", "sweep", "verify-counts", "resweep">>
NameSet == {"baseline", "seed", "sweep", "verify-counts", "resweep"}
N == 5

Phases == {"ready", "running", "ok", "failed", "interrupted", "closed"}
Verdicts == {"none", "pass", "fail"}

VARIABLES
    phase,      \* workflow phase
    cur,        \* index of the stage that is (or will be) running; 6 once all stages returned Ok
    ran,        \* sequence of stage names that have been started, in order
    failed,     \* Run.failed: a recorded soft failure exists
    baseline,   \* Run.baseline is Some
    verdict     \* result returned by drive_until after finish()

vars == <<phase, cur, ran, failed, baseline, verdict>>

\* Helper: next state for a stage completion.
Complete(p2, c2, f2, b2) ==
    /\ phase' = p2
    /\ cur' = c2
    /\ failed' = f2
    /\ baseline' = b2
    /\ UNCHANGED <<ran, verdict>>

Init ==
    /\ phase = "ready"
    /\ cur = 1
    /\ ran = <<>>
    /\ failed = FALSE
    /\ baseline = FALSE
    /\ verdict = "none"

\* stages(): the fold starts the next stage only while every earlier stage returned Ok.
Start ==
    /\ phase = "ready"
    /\ cur <= N
    /\ phase' = "running"
    /\ ran' = Append(ran, Names[cur])
    /\ UNCHANGED <<cur, failed, baseline, verdict>>

\* Stage 1: Baseline (e2e.rs:91-98). Sweep may record a soft failure; capture still runs on soft.
Stage1Ok   == phase = "running" /\ cur = 1 /\ Complete("ready", 2, failed, TRUE)
Stage1Soft == phase = "running" /\ cur = 1 /\ Complete("ready", 2, TRUE, TRUE)
Stage1Hard == phase = "running" /\ cur = 1 /\ Complete("failed", cur, failed, baseline)

\* Stage 2: Seed (seed::run). Hard failure only.
Stage2Ok   == phase = "running" /\ cur = 2 /\ Complete("ready", 3, failed, baseline)
Stage2Hard == phase = "running" /\ cur = 2 /\ Complete("failed", cur, failed, baseline)

\* Stage 3: Sweep (e2e.rs:125-144). Soft failure recorded; does not stop the workflow.
Stage3Ok   == phase = "running" /\ cur = 3 /\ Complete("ready", 4, failed, baseline)
Stage3Soft == phase = "running" /\ cur = 3 /\ Complete("ready", 4, TRUE, baseline)
Stage3Hard == phase = "running" /\ cur = 3 /\ Complete("failed", cur, failed, baseline)

\* Stage 4: Counts (e2e.rs:100-123). Success requires baseline captured AND no recorded failure.
Stage4Ok   == phase = "running" /\ cur = 4 /\ baseline /\ ~failed
                /\ Complete("ready", 5, failed, baseline)
Stage4Hard == phase = "running" /\ cur = 4 /\ Complete("failed", cur, failed, baseline)

\* Stage 5: Resweep (e2e.rs:136-138). Last stage; its success completes the workflow.
Stage5Ok   == phase = "running" /\ cur = 5 /\ Complete("ok", 6, failed, baseline)
Stage5Hard == phase = "running" /\ cur = 5 /\ Complete("failed", cur, failed, baseline)

\* drive_until select arm (workflow.rs:39-42): ctrl-c wins while a stage is pending or running.
Interrupt ==
    /\ phase \in {"ready", "running"}
    /\ phase' = "interrupted"
    /\ UNCHANGED <<cur, ran, failed, baseline, verdict>>

\* finish(interrupted) (workflow.rs:44). Cleanup can itself fail (e.g. stack or database
\* teardown) which turns an otherwise-successful run into a failure (workflow.rs:46-51).
Finish ==
    /\ phase \in {"ok", "failed", "interrupted"}
    /\ \E cleanupErr \in BOOLEAN :
        verdict' = IF phase = "ok" /\ ~cleanupErr THEN "pass" ELSE "fail"
    /\ phase' = "closed"
    /\ UNCHANGED <<cur, ran, failed, baseline>>

Terminated == phase = "closed" /\ UNCHANGED vars

Next ==
    \/ Start
    \/ Stage1Ok \/ Stage1Soft \/ Stage1Hard
    \/ Stage2Ok \/ Stage2Hard
    \/ Stage3Ok \/ Stage3Soft \/ Stage3Hard
    \/ Stage4Ok \/ Stage4Hard
    \/ Stage5Ok \/ Stage5Hard
    \/ Interrupt
    \/ Finish
    \/ Terminated

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

\* ---------------------------------------------------------------- type

TypeOK ==
    /\ phase \in Phases
    /\ cur \in 1..6
    /\ ran \in Seq(NameSet)
    /\ failed \in BOOLEAN
    /\ baseline \in BOOLEAN
    /\ verdict \in Verdicts

\* ---------------------------------------------------------------- safety

\* Stages are only ever started in the order the code enforces.
StageOrder == ran = SubSeq(Names, 1, Len(ran))

\* Counts can only have started after Baseline captured its baseline (e2e.rs:101-103).
CountsNeedsBaseline == Len(ran) >= 4 => baseline

\* Resweep only starts when Counts accepted: no recorded failure (e2e.rs:122).
ResweepNeedsCleanCounts == Len(ran) = 5 => ~failed

\* A passing verdict requires every stage to have returned Ok and no recorded failure.
NoFalsePass ==
    verdict = "pass" => (cur = 6 /\ phase = "closed" /\ ~failed /\ baseline)

\* Cleanup (finish) runs exactly once per run; a verdict exists iff the run is closed.
CleanupAlwaysRuns == (phase = "closed") <=> (verdict # "none")

\* Action property: once a run failed or was interrupted, no stage is started and the
\* only remaining step is cleanup.
StopAfterFailure ==
    [][ (phase \in {"failed", "interrupted"}) => (ran' = ran) ]_vars

\* ---------------------------------------------------------------- liveness

EventuallyClosed == <>(phase = "closed")

=============================================================================
