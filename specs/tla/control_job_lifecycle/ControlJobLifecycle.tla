---- MODULE ControlJobLifecycle ----
\* Model of crates/control: fleet control job lifecycle and service lease/epoch
\* fencing. Each action cites the Rust function (file:line) and, where relevant,
\* the SQL WHERE/CHECK it mirrors. Abstractions are listed in README.md.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Procs,        \* competing server/worker processes that may hold a lease
    Keys,         \* idempotency keys (model values)
    MaxSeq,       \* available sequence numbers (bounds total submissions)
    QueueCap,     \* options.queue_capacity  (options.rs:9)
    RetainBound,  \* options.retained_jobs   (options.rs:10)
    MaxAttempt,   \* options.max_attempts    (options.rs:11; validated 1..10 at options.rs:49)
    MaxEpoch,     \* bound on lease takeovers (abstraction; see README)
    AllowDrain    \* whether Drain may occur (liveness run disables it; see README)

ASSUME /\ QueueCap \in Nat \ {0}
       /\ RetainBound > QueueCap          \* options.rs:48 retained_jobs > queue_capacity
       /\ MaxAttempt \in 1..10            \* options.rs:49; schema attempt CHECK <= 10
       /\ MaxEpoch \in Nat \ {0}
       /\ MaxSeq \in Nat \ {0}
       /\ AllowDrain \in BOOLEAN

NoKey == "none"
Seqs == 1..MaxSeq
States == {"absent", "queued", "running", "complete", "partial", "cancelled", "failed", "gone"}
Terminal == {"complete", "partial", "cancelled", "failed"}   \* model.rs:143 terminal()
NoClaim == [seq |-> 0, att |-> 0, ep |-> 0]

VARIABLES
    epoch,       \* services.epoch                              schema.sql:6
    live,        \* lease_until > clock_timestamp()              lease.rs:15,84
    held,        \* owner/lease_until non-NULL                   schema.sql:9
    accepting,   \* services.accepting                          schema.sql:8
    st,          \* jobs.state, or absent (no row yet) / gone (deleted)
    fin,         \* jobs.finished_ms non-NULL                   schema.sql:24,32
    key,         \* jobs.idempotency_key                         schema.sql:15
    att,         \* jobs.attempt                                 schema.sql:18
    creq,        \* jobs.cancellation_requested                  schema.sql:21
    jep,         \* jobs.owner_epoch (0 = NULL)                  schema.sql:20
    nextSeq,     \* next jobs.sequence identity value            schema.sql:12
    lease,       \* per-process Lease.epoch (0 = none)          store.rs:24-28, built at lease.rs:30-34
    cl           \* per-process Claim {seq, att, ep}            jobs.rs:140-144

vars == <<epoch, live, held, accepting, st, fin, key, att, creq, jep, nextSeq, lease, cl>>

\* ---------- derived sets ----------
Retained  == {s \in Seqs : st[s] \notin {"absent", "gone"}}  \* row present (jobs.rs:69 count)
Pending   == {s \in Seqs : st[s] \in {"queued", "running"}}  \* jobs.rs:63 state<2
RunSet    == {s \in Seqs : st[s] = "running"}                \* schema.sql:37 unique index
Queued    == {s \in Seqs : st[s] = "queued"}
Exhausted == {s \in Queued : att[s] >= MaxAttempt}           \* jobs.rs:179 attempt>=max
Evictable == {s \in Seqs : st[s] \in Terminal}               \* jobs.rs:91, jobs.rs:304

Min(S) == CHOOSE x \in S : \A y \in S : x <= y

\* lease.rs:67-90 fence(): epoch matches, owner matches (owner == epoch here,
\* since each acquire mints a fresh owner UUID alongside a fresh epoch), lease live.
Fence(p) == /\ lease[p] > 0
            /\ lease[p] = epoch
            /\ live

\* ---------- initial state ----------
Init ==
    /\ epoch = 0
    /\ live = FALSE
    /\ held = FALSE
    /\ accepting = FALSE                 \* schema.sql:8 DEFAULT false
    /\ st = [s \in Seqs |-> "absent"]
    /\ fin = [s \in Seqs |-> FALSE]
    /\ key = [s \in Seqs |-> NoKey]
    /\ att = [s \in Seqs |-> 0]
    /\ creq = [s \in Seqs |-> FALSE]
    /\ jep = [s \in Seqs |-> 0]
    /\ nextSeq = 1
    /\ lease = [p \in Procs |-> 0]
    /\ cl = [p \in Procs |-> NoClaim]

\* ---------- lease actions ----------

\* lease.rs:9-35 acquire(). Busy if still live (lines 17-19). Mints a new epoch
\* and owner, sets accepting=true (line 25), and runs recover() in the same
\* transaction (line 28). recover() (lease.rs:92-119): running + cancel requested
\* -> cancelled; running + attempt>=max -> failed; otherwise -> queued (the
\* finished_ms CASE at lease.rs:116 clears finished for queued rows).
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

\* Lease expiry (lease_until passes with no renew). Environment action, not a code
\* path. Bounded: the last allowed epoch never expires, so liveness is not defeated
\* by a lease that can never be recovered (see README).
Expire ==
    /\ live
    /\ epoch < MaxEpoch
    /\ live' = FALSE
    /\ UNCHANGED <<epoch, held, accepting, st, fin, key, att, creq, jep, nextSeq, lease, cl>>

\* lease.rs:58-65 release(). Checks owner+epoch only, NOT liveness, and runs
\* outside the fence transaction. Sets owner and lease NULL and accepting=false.
\* It does NOT touch a Running job: that job stays Running until the next acquire.
Release(p) ==
    /\ lease[p] > 0
    /\ lease[p] = epoch              \* lease.rs:59 owner=$2 AND epoch=$3
    /\ held
    /\ epoch < MaxEpoch              \* bound (abstraction)
    /\ held' = FALSE
    /\ live' = FALSE
    /\ accepting' = FALSE
    /\ UNCHANGED <<epoch, st, fin, key, att, creq, jep, nextSeq, lease, cl>>

\* lease.rs:47-56 drain() (server.rs:201-206 dispatch). Fenced; sets accepting=false.
\* The SQL has no accepting guard. The guard here only removes the self-loop
\* when already draining, which changes no reachable state. It is kept so that
\* TLC's deadlock check still sees the idle states (see README).
Drain(p) ==
    /\ AllowDrain
    /\ Fence(p)
    /\ accepting
    /\ accepting' = FALSE
    /\ UNCHANGED <<epoch, live, held, st, fin, key, att, creq, jep, nextSeq, lease, cl>>

\* ---------- submit (jobs.rs:13-53, admit jobs.rs:55-98, admission.rs) ----------

\* Common guards for a new (non-deduplicated) submission.
SubmitCommon(p, k) ==
    /\ Fence(p)                                       \* jobs.rs:16
    /\ ~(\E s \in Retained : key[s] = k)              \* jobs.rs:21-35 dedup: returns existing job, no write
    /\ accepting                                      \* admission.rs Draining (jobs.rs:56-62)
    /\ Cardinality(Pending) < QueueCap                \* admission.rs QueueFull (jobs.rs:62-68)
    /\ nextSeq <= MaxSeq

\* admission.rs retained < bound: no eviction. Insert at state 0 (jobs.rs:39 VALUES(...,0)).
SubmitNoEvict(p, k) ==
    /\ SubmitCommon(p, k)
    /\ Cardinality(Retained) < RetainBound
    /\ st' = [st EXCEPT ![nextSeq] = "queued"]
    /\ key' = [key EXCEPT ![nextSeq] = k]
    /\ nextSeq' = nextSeq + 1
    /\ UNCHANGED <<epoch, live, held, accepting, fin, att, creq, jep, lease, cl>>

\* admission.rs retained >= bound: delete the oldest terminal row (exactly one,
\* jobs.rs:91; else QueueFull at admission.rs / jobs.rs:93-95), then insert.
\* Only reachable when retained == bound.
SubmitEvict(p, k) ==
    /\ SubmitCommon(p, k)
    /\ Cardinality(Retained) = RetainBound
    /\ Evictable /= {}
    /\ LET e == Min(Evictable) IN
         /\ st' = [st EXCEPT ![e] = "gone", ![nextSeq] = "queued"]
         /\ key' = [key EXCEPT ![nextSeq] = k]
    /\ nextSeq' = nextSeq + 1
    /\ UNCHANGED <<epoch, live, held, accepting, fin, att, creq, jep, lease, cl>>

\* ---------- claim (jobs.rs:100-145) ----------

\* jobs.rs:109-121: fence, accepting, Busy if any running job.
ClaimGuard(p) ==
    /\ Fence(p)
    /\ accepting                    \* jobs.rs:113 Draining
    /\ RunSet = {}                  \* jobs.rs:115-117 Busy

\* jobs.rs:118 retire_exhausted(): retires the lowest-sequence exhausted queued
\* job to failed/recovery_exhausted (jobs.rs:179). Claim returns None (jobs.rs:100-106).
ClaimRetire(p) ==
    /\ ClaimGuard(p)
    /\ Exhausted /= {}
    /\ st' = [st EXCEPT ![Min(Exhausted)] = "failed"]
    /\ fin' = [fin EXCEPT ![Min(Exhausted)] = TRUE]     \* jobs.rs:179 finished_ms set
    /\ UNCHANGED <<epoch, live, held, accepting, key, att, creq, jep, nextSeq, lease, cl>>

\* jobs.rs:123: lowest-sequence queued job (FIFO) -> running, attempt+1,
\* owner=lease, owner_epoch=epoch. Only when no exhausted job exists (else retire wins).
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

\* ---------- finish (jobs.rs:196-251) ----------

\* jobs.rs:217-220 fence + claim.epoch == lease.epoch; jobs.rs:223 UPDATE WHERE
\* state=1 AND owner_epoch=claim.epoch AND attempt=claim.attempt. Zero rows -> LeaseLost (jobs.rs:240).
\* state = CASE WHEN cancellation_requested THEN cancelled ELSE outcome.
Finish(p, o) ==
    LET c == cl[p] IN
    /\ c.seq > 0
    /\ Fence(p)
    /\ c.ep = lease[p]
    /\ st[c.seq] = "running"
    /\ jep[c.seq] = c.ep
    /\ att[c.seq] = c.att
    /\ st' = [st EXCEPT ![c.seq] = IF creq[c.seq] THEN "cancelled" ELSE o]
    /\ fin' = [fin EXCEPT ![c.seq] = TRUE]              \* jobs.rs:223 finished_ms set
    /\ jep' = [jep EXCEPT ![c.seq] = 0]
    /\ UNCHANGED <<epoch, live, held, accepting, key, att, creq, nextSeq, lease, cl>>

\* ---------- cancel (jobs.rs:253-290; server.rs:189-193) ----------

\* jobs.rs:255 fence; jobs.rs:265-268 terminal or already-requested is a no-op.
\* Queued: becomes cancelled immediately (jobs.rs:272 CASE state=0).
\* Running: only the flag is set; the worker's finish or recover resolves it.
Cancel(p, s) ==
    /\ Fence(p)
    /\ st[s] \in {"queued", "running"}
    /\ ~creq[s]
    /\ creq' = [creq EXCEPT ![s] = TRUE]
    /\ st' = IF st[s] = "queued" THEN [st EXCEPT ![s] = "cancelled"] ELSE st
    /\ fin' = IF st[s] = "queued" THEN [fin EXCEPT ![s] = TRUE] ELSE fin   \* jobs.rs:272 finished_ms CASE
    /\ UNCHANGED <<epoch, live, held, accepting, key, att, jep, nextSeq, lease, cl>>

\* ---------- prune (jobs.rs:300-309) ----------

\* Fenced. Deletes terminal rows only. Modelled as one lowest-sequence terminal row
\* per step (the SQL deletes a sequence-ordered prefix up to LIMIT, which is the same
\* sequence of single deletes).
Prune(p) ==
    /\ Fence(p)
    /\ Evictable /= {}
    /\ st' = [st EXCEPT ![Min(Evictable)] = "gone"]
    /\ UNCHANGED <<epoch, live, held, accepting, fin, key, att, creq, jep, nextSeq, lease, cl>>

\* ---------- next state relation ----------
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

\* Weak fairness for the lease-holding worker's progress actions and for takeover.
\* Expire, Release, Cancel, Drain and Submit are not forced.
Fairness == \A p \in Procs :
    /\ WF_vars(Acquire(p))
    /\ WF_vars(ClaimRetire(p))
    /\ WF_vars(ClaimNext(p))
    /\ WF_vars(\E o \in Terminal : Finish(p, o))

SafetySpec == Init /\ [][Next]_vars
LiveSpec   == Init /\ [][Next]_vars /\ Fairness

\* ---------- state invariants ----------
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

\* schema.sql:37 one_running unique index.
AtMostOneRunning == Cardinality(RunSet) <= 1

\* schema.sql:31: (state = 1) = (owner IS NOT NULL AND owner_epoch IS NOT NULL).
\* Also: a running job always carries the current epoch (acquire recovers all
\* running jobs in the same transaction that bumps the epoch, lease.rs:28).
RunningOwnerSchema == \A s \in Seqs : (st[s] = "running") <=> (jep[s] >= 1)
RunningIsCurrentEpoch == \A s \in RunSet : jep[s] = epoch

\* schema.sql:9: owner NULL iff lease_until NULL. The model has one flag (held)
\* for both columns, so the iff holds by construction; this checks the live
\* lease direction, which acquire/release/expire must keep consistent.
LeaseSchema == live => held

\* schema.sql:32 CHECK ((state >= 2) = (finished_ms IS NOT NULL)), with fin as
\* finished_ms. Applies to retained rows (deleted rows no longer exist).
FinishedIffTerminal == \A s \in Retained : (st[s] \in Terminal) <=> fin[s]

\* schema.sql:18 attempt BETWEEN 0 AND 10 (plus options bound).
AttemptBounded == \A s \in Seqs : att[s] <= MaxAttempt

\* schema.sql:33-34 / admission.rs cap: retained rows never exceed retained_jobs
\* and pending never exceeds queue_capacity (jobs.rs:63, jobs.rs:69).
RetainedBounded == Cardinality(Retained) <= RetainBound
PendingBounded  == Cardinality(Pending) <= QueueCap

\* A running job is owned by a process whose claim matches the row exactly
\* (jobs.rs:140-144 Claim carries owner/epoch/attempt from the lease and row).
RunningHasClaimant == \A s \in RunSet :
    \E p \in Procs : /\ cl[p].seq = s
                     /\ cl[p].att = att[s]
                     /\ cl[p].ep = jep[s]

\* Idempotency: no two retained rows share a key (schema.sql:30 UNIQUE(service,idempotency_key)).
KeyUniqueRetained == \A s, t \in Retained : (s /= t) => key[s] /= key[t]

\* Eviction never leaves admission unable to proceed: with retained == bound and
\* pending < bound (options.rs:48), a terminal row always exists (admission.rs).
\* Implied by PendingBounded and the ASSUME; kept as a direct check of admission.rs QueueFull.
EvictionAlwaysPossible == Cardinality(Retained) = RetainBound => Evictable /= {}

\* ---------- action (temporal) properties ----------

\* Terminal states are absorbing (model.rs:143). A terminal row may only be
\* deleted (prune / eviction), never moved to another state. Absent rows are
\* never reinserted; gone is irreversible.
TerminalAbsorbing == [][
    \A s \in Seqs :
        /\ (st[s] \in Terminal) => (st'[s] \in {st[s], "gone"})
        /\ (st[s] = "gone") => (st'[s] = "gone")
        /\ (st[s] = "absent") => (st'[s] \in {"absent", "queued"})
]_vars

\* Fencing: a running job can only become terminal through finish by the owning,
\* live lease whose claim matches the row, or through recovery in an epoch change.
\* A stale-epoch owner cannot change the job state by finishing.
FencedFinish == [][
    (\E s \in Seqs : st[s] = "running" /\ st'[s] \in Terminal /\ epoch' = epoch)
        => (live /\ \E p \in Procs : lease[p] = epoch /\ cl[p].seq > 0
                                     /\ cl[p].ep = epoch)
]_vars

\* acquire is atomic with recovery (lease.rs:28): an epoch change leaves no
\* running job behind.
EpochChangeRecovers == [][
    (epoch' # epoch) => (\A s \in Seqs : st'[s] # "running")
]_vars

\* Attempts only grow while a row exists (jobs.rs:123 attempt+1 only on claim).
AttemptMonotonic == [][
    \A s \in Seqs : (st[s] # "absent") => (att'[s] >= att[s])
]_vars

\* ---------- liveness ----------
\* Every queued or running job eventually leaves those states (reaches a terminal
\* state, or is evicted/pruned after terminal) under the fairness assumption.
LiveJobs == \A s \in Seqs :
    [](st[s] \in {"queued", "running"} => <>(st[s] \notin {"queued", "running"}))

====
