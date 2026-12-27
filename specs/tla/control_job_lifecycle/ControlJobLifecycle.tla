---- MODULE ControlJobLifecycle ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Procs,
    Keys,
    MaxSeq,
    QueueCap,
    RetainBound,
    MaxAttempt,
    MaxEpoch,
    AllowDrain

ASSUME /\ QueueCap \in Nat \ {0}
       /\ RetainBound > QueueCap
       /\ MaxAttempt \in 1..10
       /\ MaxEpoch \in Nat \ {0}
       /\ MaxSeq \in Nat \ {0}
       /\ AllowDrain \in BOOLEAN

NoKey == "none"
Seqs == 1..MaxSeq
States == {"absent", "queued", "running", "complete", "partial", "cancelled", "failed", "gone"}
Terminal == {"complete", "partial", "cancelled", "failed"}
NoClaim == [seq |-> 0, att |-> 0, ep |-> 0]

VARIABLES
    epoch,
    live,
    held,
    accepting,
    st,
    fin,
    key,
    att,
    creq,
    jep,
    nextSeq,
    lease,
    cl

vars == <<epoch, live, held, accepting, st, fin, key, att, creq, jep, nextSeq, lease, cl>>

Retained  == {s \in Seqs : st[s] \notin {"absent", "gone"}}
Pending   == {s \in Seqs : st[s] \in {"queued", "running"}}
RunSet    == {s \in Seqs : st[s] = "running"}
Queued    == {s \in Seqs : st[s] = "queued"}
Exhausted == {s \in Queued : att[s] >= MaxAttempt}
Evictable == {s \in Seqs : st[s] \in Terminal}

Min(S) == CHOOSE x \in S : \A y \in S : x <= y

Fence(p) == /\ lease[p] > 0
            /\ lease[p] = epoch
            /\ live

Init ==
    /\ epoch = 0
    /\ live = FALSE
    /\ held = FALSE
    /\ accepting = FALSE
    /\ st = [s \in Seqs |-> "absent"]
    /\ fin = [s \in Seqs |-> FALSE]
    /\ key = [s \in Seqs |-> NoKey]
    /\ att = [s \in Seqs |-> 0]
    /\ creq = [s \in Seqs |-> FALSE]
    /\ jep = [s \in Seqs |-> 0]
    /\ nextSeq = 1
    /\ lease = [p \in Procs |-> 0]
    /\ cl = [p \in Procs |-> NoClaim]

RecoveryDecision(cancelled, attempt, budget) ==
    IF cancelled
    THEN [state |-> "cancelled", event |-> "recovered_cancelled", code |-> "cancelled"]
    ELSE IF attempt >= budget
         THEN [state |-> "failed", event |-> "recovery_exhausted", code |-> "recovery_exhausted"]
         ELSE [state |-> "queued", event |-> "recovered", code |-> "worker_lost"]

Acquire(p) ==
    /\ ~live
    /\ epoch < MaxEpoch
    /\ epoch' = epoch + 1
    /\ live' = TRUE
    /\ held' = TRUE
    /\ accepting' = TRUE
    /\ lease' = [lease EXCEPT ![p] = epoch + 1]
    /\ st' = [s \in Seqs |->
                IF st[s] = "running"
                THEN RecoveryDecision(creq[s], att[s], MaxAttempt).state
                ELSE st[s]]
    /\ fin' = [s \in Seqs |-> IF st[s] = "running" THEN (st'[s] \in Terminal) ELSE fin[s]]
    /\ jep' = [s \in Seqs |-> IF st[s] = "running" THEN 0 ELSE jep[s]]
    /\ UNCHANGED <<key, att, creq, nextSeq, cl>>

Expire ==
    /\ live
    /\ epoch < MaxEpoch
    /\ live' = FALSE
    /\ UNCHANGED <<epoch, held, accepting, st, fin, key, att, creq, jep, nextSeq, lease, cl>>

Release(p) ==
    /\ lease[p] > 0
    /\ lease[p] = epoch
    /\ held
    /\ epoch < MaxEpoch
    /\ held' = FALSE
    /\ live' = FALSE
    /\ accepting' = FALSE
    /\ UNCHANGED <<epoch, st, fin, key, att, creq, jep, nextSeq, lease, cl>>

Drain(p) ==
    /\ AllowDrain
    /\ Fence(p)
    /\ accepting
    /\ accepting' = FALSE
    /\ UNCHANGED <<epoch, live, held, st, fin, key, att, creq, jep, nextSeq, lease, cl>>

SubmitCommon(p, k) ==
    /\ Fence(p)
    /\ ~(\E s \in Retained : key[s] = k)
    /\ accepting
    /\ Cardinality(Pending) < QueueCap
    /\ nextSeq <= MaxSeq

SubmitNoEvict(p, k) ==
    /\ SubmitCommon(p, k)
    /\ Cardinality(Retained) < RetainBound
    /\ st' = [st EXCEPT ![nextSeq] = "queued"]
    /\ key' = [key EXCEPT ![nextSeq] = k]
    /\ nextSeq' = nextSeq + 1
    /\ UNCHANGED <<epoch, live, held, accepting, fin, att, creq, jep, lease, cl>>

SubmitEvict(p, k) ==
    /\ SubmitCommon(p, k)
    /\ Cardinality(Retained) = RetainBound
    /\ Evictable /= {}
    /\ LET e == Min(Evictable) IN
         /\ st' = [st EXCEPT ![e] = "gone", ![nextSeq] = "queued"]
         /\ key' = [key EXCEPT ![nextSeq] = k]
    /\ nextSeq' = nextSeq + 1
    /\ UNCHANGED <<epoch, live, held, accepting, fin, att, creq, jep, lease, cl>>

ClaimGuard(p) ==
    /\ Fence(p)
    /\ accepting
    /\ RunSet = {}

ClaimRetire(p) ==
    /\ ClaimGuard(p)
    /\ Exhausted /= {}
    /\ st' = [st EXCEPT ![Min(Exhausted)] = "failed"]
    /\ fin' = [fin EXCEPT ![Min(Exhausted)] = TRUE]
    /\ UNCHANGED <<epoch, live, held, accepting, key, att, creq, jep, nextSeq, lease, cl>>

ClaimNext(p) ==
    /\ ClaimGuard(p)
    /\ Exhausted = {}
    /\ Queued /= {}
    /\ LET s == Min(Queued) IN
         /\ st' = [st EXCEPT ![s] = "running"]
         /\ att' = [att EXCEPT ![s] = att[s] + 1]
         /\ jep' = [jep EXCEPT ![s] = epoch]
         /\ cl' = [cl EXCEPT ![p] = [seq |-> s, att |-> att[s] + 1, ep |-> epoch]]
    /\ UNCHANGED <<epoch, live, held, accepting, fin, key, creq, nextSeq, lease>>

Finish(p, o) ==
    LET c == cl[p] IN
    /\ c.seq > 0
    /\ Fence(p)
    /\ c.ep = lease[p]
    /\ st[c.seq] = "running"
    /\ jep[c.seq] = c.ep
    /\ att[c.seq] = c.att
    /\ st' = [st EXCEPT ![c.seq] = IF creq[c.seq] THEN "cancelled" ELSE o]
    /\ fin' = [fin EXCEPT ![c.seq] = TRUE]
    /\ jep' = [jep EXCEPT ![c.seq] = 0]
    /\ UNCHANGED <<epoch, live, held, accepting, key, att, creq, nextSeq, lease, cl>>

Cancel(p, s) ==
    /\ Fence(p)
    /\ st[s] \in {"queued", "running"}
    /\ ~creq[s]
    /\ creq' = [creq EXCEPT ![s] = TRUE]
    /\ st' = IF st[s] = "queued" THEN [st EXCEPT ![s] = "cancelled"] ELSE st
    /\ fin' = IF st[s] = "queued" THEN [fin EXCEPT ![s] = TRUE] ELSE fin
    /\ UNCHANGED <<epoch, live, held, accepting, key, att, jep, nextSeq, lease, cl>>

Prune(p) ==
    /\ Fence(p)
    /\ Evictable /= {}
    /\ st' = [st EXCEPT ![Min(Evictable)] = "gone"]
    /\ UNCHANGED <<epoch, live, held, accepting, fin, key, att, creq, jep, nextSeq, lease, cl>>

Next ==
    \/ Expire
    \/ \E p \in Procs :
         \/ Acquire(p)
         \/ Release(p)
         \/ Drain(p)
         \/ ClaimRetire(p)
         \/ ClaimNext(p)
         \/ Prune(p)
         \/ \E o \in Terminal : Finish(p, o)
         \/ \E s \in Seqs : Cancel(p, s)
         \/ \E k \in Keys : SubmitNoEvict(p, k) \/ SubmitEvict(p, k)

Fairness == \A p \in Procs :
    /\ WF_vars(Acquire(p))
    /\ WF_vars(ClaimRetire(p))
    /\ WF_vars(ClaimNext(p))
    /\ WF_vars(\E o \in Terminal : Finish(p, o))

SafetySpec == Init /\ [][Next]_vars
LiveSpec   == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
    /\ epoch \in 0..MaxEpoch
    /\ live \in BOOLEAN /\ held \in BOOLEAN /\ accepting \in BOOLEAN
    /\ st \in [Seqs -> States]
    /\ fin \in [Seqs -> BOOLEAN]
    /\ key \in [Seqs -> Keys \cup {NoKey}]
    /\ att \in [Seqs -> 0..MaxAttempt]
    /\ creq \in [Seqs -> BOOLEAN]
    /\ jep \in [Seqs -> 0..MaxEpoch]
    /\ nextSeq \in 1..(MaxSeq + 1)
    /\ lease \in [Procs -> 0..MaxEpoch]
    /\ cl \in [Procs -> [seq : 0..MaxSeq, att : 0..MaxAttempt, ep : 0..MaxEpoch]]

AtMostOneRunning == Cardinality(RunSet) <= 1

RunningOwnerSchema == \A s \in Seqs : (st[s] = "running") <=> (jep[s] >= 1)
RunningIsCurrentEpoch == \A s \in RunSet : jep[s] = epoch

LeaseSchema == live => held

FinishedIffTerminal == \A s \in Retained : (st[s] \in Terminal) <=> fin[s]

AttemptBounded == \A s \in Seqs : att[s] <= MaxAttempt

RetainedBounded == Cardinality(Retained) <= RetainBound
PendingBounded  == Cardinality(Pending) <= QueueCap

RunningHasClaimant == \A s \in RunSet :
    \E p \in Procs : /\ cl[p].seq = s
                     /\ cl[p].att = att[s]
                     /\ cl[p].ep = jep[s]

KeyUniqueRetained == \A s, t \in Retained : (s /= t) => key[s] /= key[t]

EvictionAlwaysPossible == Cardinality(Retained) = RetainBound => Evictable /= {}

TerminalAbsorbing == [][
    \A s \in Seqs :
        /\ (st[s] \in Terminal) => (st'[s] \in {st[s], "gone"})
        /\ (st[s] = "gone") => (st'[s] = "gone")
        /\ (st[s] = "absent") => (st'[s] \in {"absent", "queued"})
]_vars

FencedFinish == [][
    (\E s \in Seqs : st[s] = "running" /\ st'[s] \in Terminal /\ epoch' = epoch)
        => (live /\ \E p \in Procs : lease[p] = epoch /\ cl[p].seq > 0
                                     /\ cl[p].ep = epoch)
]_vars

EpochChangeRecovers == [][
    (epoch' # epoch) => (\A s \in Seqs : st'[s] # "running")
]_vars

AttemptMonotonic == [][
    \A s \in Seqs : (st[s] # "absent") => (att'[s] >= att[s])
]_vars

LiveJobs == \A s \in Seqs :
    [](st[s] \in {"queued", "running"} => <>(st[s] \notin {"queued", "running"}))

====
