---- MODULE AssessmentWs305 ----
\* Publication of the two ws305 checks. One observation is assessed at a time:
\* waste is recorded in the finding log first and shown in the check's section
\* second, and the section can still reject it after the log accepted it.
EXTENDS Integers, FiniteSets

CONSTANT MaxCalls

Checks == {"transition", "replication"}
Periods == 1..2
Cents == {-1, 0, 1}

\* excluded: protected, retained, shared or recovery bucket.
\* contradicted: inside the lookback, no size penalty, or the replica is read.
Observations == [check: Checks, period: Periods, complete: BOOLEAN,
                 excluded: BOOLEAN, contradicted: BOOLEAN, cents: Cents]
None == [check |-> "none"]

Classify(o) ==
    CASE ~o.complete -> "notAssessed"
      [] o.complete /\ o.excluded -> "notEligible"
      [] o.complete /\ ~o.excluded /\ o.contradicted -> "noFinding"
      [] OTHER ->
            IF o.check = "transition"
            THEN IF o.cents < 0 THEN "noFinding" ELSE "wasteWithoutSavings"
            ELSE IF o.cents > 0 THEN "priced" ELSE "wasteWithoutSavings"

IsWaste(o) == Classify(o) \in {"priced", "wasteWithoutSavings"}
Finding(o) == [check |-> o.check, period |-> o.period, measured |-> o.cents,
               claim |-> IF Classify(o) = "priced" THEN o.cents ELSE 0]
Findings == [check: Checks, period: Periods, measured: Cents, claim: 0..1]
SameKey(a, b) == a.check = b.check /\ a.period = b.period

Absent == [status |-> "absent", findings |-> {}]
Unavailable == [status |-> "unavailable", findings |-> {}]
Cleared == [status |-> "complete", findings |-> {}]
\* A finding without an amount makes the section partial, never complete.
Shown(o) == [status |-> IF Finding(o).claim > 0 THEN "complete" ELSE "partial",
             findings |-> {Finding(o)}]

VARIABLES calls, stage, pending, log, section, last, retired
vars == <<calls, stage, pending, log, section, last, retired>>

Init ==
    /\ calls = 0
    /\ stage = "idle"
    /\ pending = None
    /\ log = {}
    /\ section = [c \in Checks |-> Absent]
    /\ last = [c \in Checks |-> None]
    /\ retired = [c \in Checks |-> FALSE]

Receive ==
    /\ stage = "idle"
    /\ calls < MaxCalls
    /\ \E o \in Observations: pending' = o
    /\ calls' = calls + 1
    /\ stage' = "assess"
    /\ UNCHANGED <<log, section, last, retired>>

Finish(result) ==
    /\ section' = [section EXCEPT ![pending.check] = result]
    /\ last' = [last EXCEPT ![pending.check] = pending]
    /\ retired' = [retired EXCEPT ![pending.check] = @ \/ result = Unavailable]
    /\ pending' = None
    /\ stage' = "idle"
    /\ UNCHANGED calls

Reject ==
    /\ stage = "assess"
    /\ Classify(pending) \in {"notAssessed", "notEligible"}
    /\ Finish(Unavailable)
    /\ UNCHANGED log

\* A repeat is a duplicate. Different evidence for a recorded period replaces
\* the entry when it was observed later and conflicts when it was not.
Record ==
    /\ stage = "assess"
    /\ IsWaste(pending)
    /\ log' = {f \in log: ~SameKey(f, Finding(pending))} \cup {Finding(pending)}
    /\ stage' = "store"
    /\ UNCHANGED <<calls, pending, section, last, retired>>

Conflict ==
    /\ stage = "assess"
    /\ IsWaste(pending)
    /\ \E f \in log: SameKey(f, Finding(pending)) /\ f # Finding(pending)
    /\ Finish(Unavailable)
    /\ UNCHANGED log

Clear ==
    /\ stage = "assess"
    /\ Classify(pending) = "noFinding"
    /\ Finish(Cleared)
    /\ UNCHANGED log

Store ==
    /\ stage = "store"
    /\ \/ Finish(Shown(pending))
       \/ Finish(Unavailable)
    /\ UNCHANGED log

Done == stage = "idle" /\ calls = MaxCalls /\ UNCHANGED vars

Next == Receive \/ Reject \/ Record \/ Conflict \/ Clear \/ Store \/ Done
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ calls \in 0..MaxCalls
    /\ stage \in {"idle", "assess", "store"}
    /\ pending \in Observations \cup {None}
    /\ log \subseteq Findings
    /\ \A c \in Checks:
        /\ section[c].status \in {"absent", "complete", "partial", "unavailable"}
        /\ section[c].findings \subseteq Findings
        /\ last[c] \in Observations \cup {None}

\* What a reader sees always comes from the newest observation of that check.
NoStaleFinding ==
    stage = "idle" =>
        \A c \in Checks: \A f \in section[c].findings:
            f.check = c /\ f.period = last[c].period /\ f.measured = last[c].cents

NoFindingWithoutCompleteEvidence ==
    stage = "idle" =>
        \A c \in Checks: section[c].status \in {"complete", "partial"} =>
            last[c].complete /\ ~last[c].excluded

ContradictedBucketShowsNoFinding ==
    stage = "idle" =>
        \A c \in Checks: section[c].findings # {} => ~last[c].contradicted

OnlyTheReplicaClaimsSavings ==
    \A f \in log: f.claim > 0 => f.check = "replication" /\ f.measured > 0

OneLogEntryPerPeriod ==
    \A f, g \in log: SameKey(f, g) => f = g

ShownFindingIsRecorded ==
    stage = "idle" => \A c \in Checks: section[c].findings \subseteq log

\* A rejected or contradicting observation never erases recorded history.
HistoryKept ==
    [][\A f \in log: \E g \in log': SameKey(f, g)]_vars

NotReachedBothFindings ==
    ~(/\ \E f \in section["transition"].findings: f.claim = 0 /\ f.measured = 1
      /\ \E f \in section["replication"].findings: f.claim = 1)
NotReachedRetired ==
    ~(\E c \in Checks: section[c] = Unavailable /\ \E f \in log: f.check = c)
NotReachedCleared ==
    ~(\E c \in Checks: section[c] = Cleared /\ \E f \in log: f.check = c)
NotReachedRecovered ==
    ~(\E c \in Checks: retired[c] /\ section[c].findings # {})
====
