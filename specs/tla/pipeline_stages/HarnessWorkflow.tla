---- MODULE HarnessWorkflow ----
EXTENDS Naturals, Sequences

Names == <<"baseline", "seed", "sweep", "verify-counts", "resweep">>
NameSet == {"baseline", "seed", "sweep", "verify-counts", "resweep"}
N == 5

Phases == {"ready", "running", "ok", "failed", "interrupted", "closed"}
Verdicts == {"none", "pass", "fail"}

VARIABLES
    phase,
    cur,
    ran,
    failed,
    baseline,
    verdict

vars == <<phase, cur, ran, failed, baseline, verdict>>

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

Start ==
    /\ phase = "ready"
    /\ cur <= N
    /\ phase' = "running"
    /\ ran' = Append(ran, Names[cur])
    /\ UNCHANGED <<cur, failed, baseline, verdict>>

Stage1Ok   == phase = "running" /\ cur = 1 /\ Complete("ready", 2, failed, TRUE)
Stage1Soft == phase = "running" /\ cur = 1 /\ Complete("ready", 2, TRUE, TRUE)
Stage1Hard == phase = "running" /\ cur = 1 /\ Complete("failed", cur, failed, baseline)

Stage2Ok   == phase = "running" /\ cur = 2 /\ Complete("ready", 3, failed, baseline)
Stage2Hard == phase = "running" /\ cur = 2 /\ Complete("failed", cur, failed, baseline)

Stage3Ok   == phase = "running" /\ cur = 3 /\ Complete("ready", 4, failed, baseline)
Stage3Soft == phase = "running" /\ cur = 3 /\ Complete("ready", 4, TRUE, baseline)
Stage3Hard == phase = "running" /\ cur = 3 /\ Complete("failed", cur, failed, baseline)

Stage4Ok   == phase = "running" /\ cur = 4 /\ baseline /\ ~failed
                /\ Complete("ready", 5, failed, baseline)
Stage4Hard == phase = "running" /\ cur = 4 /\ Complete("failed", cur, failed, baseline)

Stage5Ok   == phase = "running" /\ cur = 5 /\ Complete("ok", 6, failed, baseline)
Stage5Hard == phase = "running" /\ cur = 5 /\ Complete("failed", cur, failed, baseline)

Interrupt ==
    /\ phase \in {"ready", "running"}
    /\ phase' = "interrupted"
    /\ UNCHANGED <<cur, ran, failed, baseline, verdict>>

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

TypeOK ==
    /\ phase \in Phases
    /\ cur \in 1..6
    /\ ran \in Seq(NameSet)
    /\ failed \in BOOLEAN
    /\ baseline \in BOOLEAN
    /\ verdict \in Verdicts

StageOrder == ran = SubSeq(Names, 1, Len(ran))

CountsNeedsBaseline == Len(ran) >= 4 => baseline

ResweepNeedsCleanCounts == Len(ran) = 5 => ~failed

NoFalsePass ==
    verdict = "pass" => (cur = 6 /\ phase = "closed" /\ ~failed /\ baseline)

CleanupAlwaysRuns == (phase = "closed") <=> (verdict # "none")

StopAfterFailure ==
    [][ (phase \in {"failed", "interrupted"}) => (ran' = ran) ]_vars

EventuallyClosed == <>(phase = "closed")

=============================================================================
