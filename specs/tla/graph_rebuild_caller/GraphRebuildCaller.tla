-------------------------- MODULE GraphRebuildCaller --------------------------
EXTENDS Naturals, TLC

CONSTANTS Limit, MaxPending, TrustDrainReport, IgnoreOffline
VARIABLES phase, caller, remaining, calls, report, snapshot, scan

vars == <<phase, caller, remaining, calls, report, snapshot, scan>>
Reports == [
    offline : BOOLEAN, incomplete : BOOLEAN,
    pending : 0..MaxPending, ack : 0..MaxPending]
Snapshots == [pending : 0..MaxPending, rebuild : BOOLEAN]
Scans == [work : BOOLEAN, drain : BOOLEAN, collectionComplete : BOOLEAN]
DirtySnapshot(s) == s.pending > 0 \/ s.rebuild

SweepExit(s, graph) ==
    IF s.work THEN "exit4"
    ELSE IF s.drain /\ DirtySnapshot(graph) THEN "exit3"
    ELSE IF ~s.collectionComplete THEN "exit2"
    ELSE IF DirtySnapshot(graph) THEN "exit5"
    ELSE "exit0"
EmptyReport == [offline |-> FALSE, incomplete |-> FALSE, pending |-> 0, ack |-> 0]
Dirty == [pending |-> MaxPending, rebuild |-> TRUE]

Init ==
    /\ phase = "start"
    /\ caller \in {"rebuild", "sweep"}
    /\ remaining = Limit
    /\ calls = 0
    /\ report = EmptyReport
    /\ snapshot = Dirty
    /\ scan \in Scans

Connect ==
    /\ phase = "start"
    /\ phase' \in {"batch", "failed"}
    /\ UNCHANGED <<caller, remaining, calls, report, snapshot, scan>>

Budget ==
    /\ phase = "batch"
    /\ caller = "sweep" /\ remaining = 0
    /\ phase' = "budget"
    /\ UNCHANGED <<caller, remaining, calls, report, snapshot, scan>>

CanBatch ==
    /\ phase = "batch"
    /\ IF caller = "sweep" THEN remaining > 0 ELSE calls < Limit

Stop(r) == r.offline \/ r.incomplete \/ r.pending = 0 \/ r.ack = 0

BatchFailure ==
    /\ CanBatch
    /\ phase' = "failed"
    /\ calls' = calls + 1
    /\ remaining' = IF caller = "sweep" THEN remaining - 1 ELSE remaining
    /\ UNCHANGED <<caller, report, snapshot, scan>>

BatchReport ==
    /\ CanBatch
    /\ report' \in Reports
    /\ calls' = calls + 1
    /\ remaining' = IF caller = "sweep" THEN remaining - 1 ELSE remaining
    /\ phase' =
        IF ~Stop(report') THEN "batch"
        ELSE IF caller = "sweep" THEN "check"
        ELSE IF report'.offline /\ ~IgnoreOffline THEN "failed"
        ELSE "check"
    /\ UNCHANGED <<caller, snapshot, scan>>

ReadSnapshot ==
    /\ phase = "check"
    /\ snapshot' \in Snapshots
    /\ phase' =
        IF caller = "sweep" THEN SweepExit(scan, snapshot')
        ELSE IF IF TrustDrainReport THEN report.pending = 0
            ELSE snapshot'.pending = 0 /\ ~snapshot'.rebuild
        THEN "rebuilt" ELSE "failed"
    /\ UNCHANGED <<caller, remaining, calls, report, scan>>

ReadFailure ==
    /\ phase = "check"
    /\ phase' = "failed"
    /\ UNCHANGED <<caller, remaining, calls, report, snapshot, scan>>

Bound ==
    /\ phase = "batch" /\ caller = "rebuild" /\ calls = Limit
    /\ phase' = "model-bound"
    /\ UNCHANGED <<caller, remaining, calls, report, snapshot, scan>>

SweepTerminals == {"exit0", "exit2", "exit3", "exit4", "exit5"}
Terminal == phase \in ({"failed", "budget", "rebuilt", "model-bound"} \cup SweepTerminals)
Next == Connect \/ Budget \/ BatchFailure \/ BatchReport \/ ReadSnapshot \/ ReadFailure \/ Bound
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
    /\ phase \in ({"start", "batch", "check", "failed", "budget", "rebuilt", "model-bound"} \cup SweepTerminals)
    /\ caller \in {"rebuild", "sweep"}
    /\ remaining \in 0..Limit /\ calls \in 0..Limit
    /\ report \in Reports /\ snapshot \in Snapshots /\ scan \in Scans

SuccessUsesFreshState ==
    phase = "rebuilt" => caller = "rebuild" /\ snapshot.pending = 0 /\ ~snapshot.rebuild
SuccessNotOffline == phase = "rebuilt" => ~report.offline
ReturnsOnlyOnStop == phase \in SweepTerminals => caller = "sweep" /\ Stop(report)
SweepExitPriority ==
    phase \in SweepTerminals => phase = SweepExit(scan, snapshot)
SweepZeroRequiresCleanSnapshot ==
    phase = "exit0" => ~scan.work /\ scan.collectionComplete /\ ~DirtySnapshot(snapshot)
SweepBudgetAccounted == caller = "sweep" => calls + remaining = Limit
FiniteModelSettles == <>Terminal
=============================================================================
