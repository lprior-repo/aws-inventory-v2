----------------------------- MODULE WorkQueueLease -----------------------------
\* Model of one sweep's work_queue scope rows and the worker lease protocol in
\* crates/engine/src/inventory/postgres (lease.rs, work.rs, commit.rs, summary.rs,
\* work/resume.rs, commit/queue.rs, commit/queue/terminal.rs, commit/validation.rs,
\* commit/batching/leases.rs).
\*
\* Queue state codes (schema/shared.rs:27 work_queue.state):
\*   0 = Pending  (claimable when unleased)      lease.rs claim_query! "state=0"
\*   1 = Leased   (claimed, lease_until active)  lease.rs claim_query! "state=1 AND lease_until<=..."
\*   2 = Done     (terminal; lease_until = 0)    work.rs:76, queue.rs:10, pages.rs:15, terminal.rs:20
\*
\* Abstractions (details in README.md): one lease per worker; each claim, renew,
\* commit and release is atomic (one SQL statement or one transaction holding
\* FOR UPDATE); token is a small integer with 0 = NULL; authority_complete,
\* scope_outcomes.detail, and fleet/account guards are omitted; a worker crash is
\* modelled as stalling (it simply never takes another step).

EXTENDS Naturals, Integers, FiniteSets

CONSTANTS
    Items,          \* scope rows of one sweep
    Workers,        \* worker processes competing for leases
    Lease,          \* lease duration in clock ticks (lease_ms)
    MaxTime,        \* database clock runs over 0..MaxTime
    MaxGen,         \* model cap on generation (stands in for the i64::MAX guard)
    MaxTok,         \* number of continuation tokens a scope can advance through
    SkewedWorker,   \* the one worker whose wall clock differs from the database clock
    SkewAmt,        \* how far ahead SkewedWorker's clock runs (0 = all clocks agree)
    UseDbClock     \* TRUE: claim and resume use the DB statement clock

ASSUME /\ Lease \in Nat \ {0}
       /\ MaxTime \in Nat /\ MaxGen \in Nat /\ MaxTok \in Nat
       /\ SkewAmt \in Nat /\ UseDbClock \in BOOLEAN
       /\ SkewedWorker \in Workers

Pending == 0
Leased  == 1
Done    == 2

UntilMax == MaxTime + Lease + MaxTok + SkewAmt + 3

VARIABLES
    st,       \* [Items -> {Pending, Leased, Done}]   work_queue.state
    gen,      \* [Items -> Nat]                        work_queue.generation
    agen,     \* [Items -> Nat]                        work_queue.authority_generation
    until,    \* [Items -> Nat]                        work_queue.lease_until
    tok,      \* [Items -> 0..MaxTok]                  work_queue.token (0 = NULL)
    hl,       \* [Workers -> holder record]            the worker's in-memory WorkLease
    clock,    \* database clock (ticks)                clock_timestamp() in summary.rs:33
    cgen      \* history: generation at which each scope reached Done

vars == <<st, gen, agen, until, tok, hl, clock, cgen>>

\* Worker time still controls observations and each local belief about the lease.
\* It is the sweep process's SystemTime (crates/sweep/src/execution/draining/admission.rs:14
\* via draining.rs:297-303), not a database value. Renew uses the database clock.
ClockOf(w) == clock + (IF w = SkewedWorker THEN SkewAmt ELSE 0)
ClaimClock(w) == IF UseDbClock THEN clock ELSE ClockOf(w)

EmptyHold(i) == [on |-> FALSE, item |-> i, gen |-> 0, tok |-> 0, until |-> 0, obs |-> -1]

\* A worker's copy of its lease. obs = observed_at_ms (-1 until observed).
\* `until` is the lease_until the worker was handed; renew does not update it,
\* matching summary.rs:30 which takes &WorkLease.
Held(w) == hl[w].on

\* Fence shared by renew, release, commit and finish: the row is still leased
\* under exactly this worker's generation and token.
\* (lease.rs validate, validation.rs:7, batching/leases.rs:9, summary.rs:33-37, summary.rs:56)
FenceOK(w) ==
    /\ Held(w)
    /\ st[hl[w].item] = Leased
    /\ gen[hl[w].item] = hl[w].gen
    /\ agen[hl[w].item] = gen[hl[w].item]
    /\ tok[hl[w].item] = hl[w].tok

\* Commit/finish validation: fence AND observation time strictly before lease_until.
\* Note it compares the observation time, not the commit time (validation.rs:7).
CommitOK(w) ==
    /\ FenceOK(w)
    /\ hl[w].obs >= 0
    /\ until[hl[w].item] > hl[w].obs

\* Renew: fence AND database clock strictly before lease_until (summary.rs:37).
RenewOK(w) ==
    /\ FenceOK(w)
    /\ until[hl[w].item] > clock

TypeOK ==
    /\ st \in [Items -> {Pending, Leased, Done}]
    /\ gen \in [Items -> 0..MaxGen]
    /\ agen \in [Items -> 0..MaxGen]
    /\ until \in [Items -> 0..UntilMax]
    /\ tok \in [Items -> 0..MaxTok]
    /\ hl \in [Workers -> [on: BOOLEAN, item: Items, gen: 0..MaxGen,
                           tok: 0..MaxTok, until: 0..UntilMax, obs: -1..UntilMax]]
    /\ clock \in 0..MaxTime
    /\ cgen \in [Items -> 0..MaxGen]

\* seed.rs:41-52 inserts state 0, generation 0, lease_until 0, token NULL.
Init ==
    /\ st = [i \in Items |-> Pending]
    /\ gen = [i \in Items |-> 0]
    /\ agen = [i \in Items |-> 0]
    /\ until = [i \in Items |-> 0]
    /\ tok = [i \in Items |-> 0]
    /\ hl = [w \in Workers |-> EmptyHold(CHOOSE i \in Items : TRUE)]
    /\ clock = 0
    /\ cgen = [i \in Items |-> 0]

\* ---------------------------------------------------------------- transitions

\* Wall time advances. Not a SQL transition.
Tick ==
    /\ clock < MaxTime
    /\ clock' = clock + 1
    /\ UNCHANGED <<st, gen, agen, until, tok, hl, cgen>>

\* lease.rs claim_query! uses one statement clock for all candidates.
DeadlineDue(deadline, now) == deadline <= now
StrictlyPast(deadline, now) == deadline < now
ClaimCandidate(w, i) ==
    st[i] = Pending \/ (st[i] = Leased /\ DeadlineDue(until[i], ClaimClock(w)))

\* Characterize the excluded rows independently of the SQL's positive filter.
\* A lease exactly at the deadline is no longer live.
ClaimSetExact ==
    \A w \in Workers, i \in Items :
        ~ClaimCandidate(w, i) <=>
            (st[i] = Done \/ (st[i] = Leased /\ ClaimClock(w) < until[i]))

\* CLAIM (lease.rs claim_rows and decode).
\* Eligible: state=0, or state=1 with lease_until <= now (claim clock).
\* Effect: state=1, generation+1, authority_generation=generation,
\* lease_until = now + lease. The DB clock represents statement_timestamp()
\* sampled once after authorization; statement execution and waits are not modeled.
Claim(w, i) ==
    /\ ~Held(w)
    /\ ClaimCandidate(w, i)
    /\ gen[i] < MaxGen
    /\ st'    = [st    EXCEPT ![i] = Leased]
    /\ gen'   = [gen   EXCEPT ![i] = gen[i] + 1]
    /\ agen'  = [agen  EXCEPT ![i] = gen[i] + 1]
    /\ until' = [until EXCEPT ![i] = ClaimClock(w) + Lease]
    /\ hl'    = [hl EXCEPT ![w] = [on |-> TRUE, item |-> i, gen |-> gen[i] + 1,
                                   tok |-> tok[i], until |-> ClaimClock(w) + Lease, obs |-> -1]]
    /\ UNCHANGED <<tok, clock, cgen>>

\* The worker reads the scope and records observed_at_ms from its own clock.
Observe(w) ==
    /\ Held(w)
    /\ hl[w].obs < 0
    /\ hl' = [hl EXCEPT ![w].obs = ClockOf(w)]
    /\ UNCHANGED <<st, gen, agen, until, tok, clock, cgen>>

\* RENEW (summary.rs:30-50): lease_until = GREATEST(lease_until, dbnow + lease).
\* Uses the database clock; the revised claim uses a DB statement snapshot.
Renew(w) ==
    /\ RenewOK(w)
    /\ until' = [until EXCEPT ![hl[w].item] =
                    IF until[hl[w].item] >= clock + Lease THEN until[hl[w].item]
                    ELSE clock + Lease]
    /\ UNCHANGED <<st, gen, agen, tok, hl, clock, cgen>>

\* Non-terminal page commit that keeps the lease (commit.rs:329-347 advance with
\* a keep bound; queue.rs:10 ADVANCE with $8 keep_until). The bound is
\* kept_until = max(obs + lease, W + 1) (inventory/work.rs:251-268), where W is the
\* WORKER's copy of lease_until (page.lease.lease_until_ms), not the database
\* value: renew does not update the copy. Persist the greater of the bound and
\* the current DB deadline, and give the worker that exact persisted value.
\* The scope stays Leased, the token advances, and the worker must observe again.
KeptUntil(w) ==
    IF hl[w].obs + Lease >= hl[w].until + 1
    THEN hl[w].obs + Lease ELSE hl[w].until + 1

PersistedUntil(w) ==
    IF until[hl[w].item] >= KeptUntil(w)
    THEN until[hl[w].item] ELSE KeptUntil(w)

PageContinue(w) ==
    /\ CommitOK(w)
    /\ tok[hl[w].item] < MaxTok
    /\ st'    = st
    /\ tok'   = [tok   EXCEPT ![hl[w].item] = tok[hl[w].item] + 1]
    /\ until' = [until EXCEPT ![hl[w].item] = PersistedUntil(w)]
    /\ hl'    = [hl EXCEPT ![w] = [on |-> TRUE, item |-> hl[w].item, gen |-> hl[w].gen,
                                   tok |-> tok[hl[w].item] + 1,
                                   until |-> PersistedUntil(w),
                                   obs |-> -1]]
    /\ UNCHANGED <<gen, agen, clock, cgen>>

\* Non-terminal page commit without a keep bound: the scope returns to state 0
\* with the continuation token (queue.rs:10, CASE WHEN $8 IS NULL THEN 0).
PageRequeue(w) ==
    /\ CommitOK(w)
    /\ tok[hl[w].item] < MaxTok
    /\ st'    = [st    EXCEPT ![hl[w].item] = Pending]
    /\ tok'   = [tok   EXCEPT ![hl[w].item] = tok[hl[w].item] + 1]
    /\ until' = [until EXCEPT ![hl[w].item] = 0]
    /\ hl'    = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<gen, agen, clock, cgen>>

\* Terminal page: state=2, token cleared, lease_until=0 (queue.rs:10 done branch,
\* pages.rs:15-20 page-only advance, terminal.rs:20 mixed advance).
PageDone(w) ==
    /\ CommitOK(w)
    /\ st'    = [st    EXCEPT ![hl[w].item] = Done]
    /\ tok'   = [tok   EXCEPT ![hl[w].item] = 0]
    /\ until' = [until EXCEPT ![hl[w].item] = 0]
    /\ cgen'  = [cgen  EXCEPT ![hl[w].item] = hl[w].gen]
    /\ hl'    = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<gen, agen, clock>>

\* Non-page finish: state=2, lease_until=0, token kept (work.rs:76). Validated
\* first by lease::validate (batching/leases.rs / batching.rs:87).
Finish(w) ==
    /\ CommitOK(w)
    /\ st'    = [st    EXCEPT ![hl[w].item] = Done]
    /\ until' = [until EXCEPT ![hl[w].item] = 0]
    /\ cgen'  = [cgen  EXCEPT ![hl[w].item] = hl[w].gen]
    /\ hl'    = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<gen, agen, tok, clock>>

\* RELEASE (summary.rs:51-68): fence match -> state=0, generation+1,
\* lease_until=0. The deadline is not checked.
Release(w) ==
    /\ FenceOK(w)
    /\ gen[hl[w].item] < MaxGen
    /\ st'    = [st    EXCEPT ![hl[w].item] = Pending]
    /\ gen'   = [gen   EXCEPT ![hl[w].item] = gen[hl[w].item] + 1]
    /\ until' = [until EXCEPT ![hl[w].item] = 0]
    /\ hl'    = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<agen, tok, clock, cgen>>

\* Worker drops a lease it can no longer use: fence broken, or the deadline has
\* passed on the database clock. Local decision, no SQL.
Abandon(w) ==
    /\ Held(w)
    /\ ((~FenceOK(w)) \/ (until[hl[w].item] <= clock))
    /\ hl' = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<st, gen, agen, until, tok, clock, cgen>>

\* RESUME (work/resume.rs:15-39, check_leases 42-66). Allowed only when no
\* state=1 row has lease_until > r. Current Rust uses one DB statement clock
\* for the locking validation query; the historical config retains the
\* caller-clock approximation. Expired leases reset to Pending at gen + 1.
ResumeAt(r) ==
    /\ \A i \in Items : (st[i] = Leased => (until[i] <= r /\ gen[i] < MaxGen))
    /\ \E i \in Items : st[i] \in {Pending, Leased}
    /\ st'    = [i \in Items |-> IF st[i] = Leased THEN Pending ELSE st[i]]
    /\ gen'   = [i \in Items |-> IF st[i] = Leased THEN gen[i] + 1 ELSE gen[i]]
    /\ until' = [i \in Items |-> IF st[i] = Leased THEN 0 ELSE until[i]]
    /\ UNCHANGED <<agen, tok, hl, clock, cgen>>

ResumeAll ==
    IF UseDbClock THEN ResumeAt(clock)
    ELSE \E r \in {clock, clock + SkewAmt} : ResumeAt(r)

WorkerCommit(w) == PageContinue(w) \/ PageRequeue(w) \/ PageDone(w) \/ Finish(w)

\* Full model: includes the optional Release and Resume, which can exhaust the
\* finite generation cap and so are excluded from the liveness variant.
NextFull ==
    \/ Tick
    \/ \E w \in Workers, i \in Items : Claim(w, i)
    \/ \E w \in Workers : (Observe(w) \/ Renew(w) \/ WorkerCommit(w)
                           \/ Release(w) \/ Abandon(w))
    \/ ResumeAll

NextLive ==
    \/ Tick
    \/ \E w \in Workers, i \in Items : Claim(w, i)
    \/ \E w \in Workers : (Observe(w) \/ Renew(w) \/ WorkerCommit(w) \/ Abandon(w))

Spec == Init /\ [][NextFull]_vars

\* Liveness: fair workers. Renew is optional (not fair). Tick is not fair; time
\* advancing is not needed for progress once the lease is held.
LiveSpec ==
    /\ Init
    /\ [][NextLive]_vars
    /\ \A w \in Workers :
         /\ WF_vars(Observe(w))
         /\ WF_vars(WorkerCommit(w))
         /\ WF_vars(Abandon(w))
         /\ \A i \in Items : WF_vars(Claim(w, i))

\* ------------------------------------------------------------------ invariants

\* A leased row's authority generation equals its generation (claim sets both;
\* release and resume leave state 1 before the generations can diverge).
AuthorityFenced == \A i \in Items : st[i] = Leased => agen[i] = gen[i]

\* A worker's copy never names a generation the row has not yet reached.
HeldConsistent ==
    \A w \in Workers : Held(w) => hl[w].gen <= gen[hl[w].item]

\* A Done scope keeps the generation that completed it.
DoneFinal == \A i \in Items : st[i] = Done => cgen[i] = gen[i]

\* At most one worker passes the database fence on a scope at any time.
\* Generations are unique per claim, so this holds even under clock skew.
AtMostOneFencedHolder ==
    \A w1, w2 \in Workers :
        (w1 /= w2 /\ FenceOK(w1) /\ FenceOK(w2)) => hl[w1].item /= hl[w2].item

\* Lease exclusion as workers experience it: no two workers both believe they hold
\* an unexpired lease on the same scope, each judged by its own clock. Holds when
\* clocks agree; expected to FAIL under clock skew (see README).
NoTwoBelievedLiveLeases ==
    \A w1, w2 \in Workers :
        (w1 /= w2 /\ Held(w1) /\ Held(w2) /\ hl[w1].item = hl[w2].item)
          => ~(hl[w1].until > ClockOf(w1) /\ hl[w2].until > ClockOf(w2))

\* ---------------------------------------------------------------- properties

\* Terminal scopes are absorbing: state 2 and its generation never change.
TerminalAbsorbing ==
    [][\A i \in Items : st[i] = Done => (st'[i] = Done /\ gen'[i] = gen[i])]_vars

\* Generations never decrease.
GenerationMonotone == [][\A i \in Items : gen'[i] >= gen[i]]_vars

\* A new Leased generation cannot replace a row still live on the server clock.
\* Release and Resume move to Pending, not to a new Leased generation.
ServerLiveLeaseNotReplaced ==
    [][\A i \in Items :
        (st[i] = Leased /\ until[i] > clock /\ st'[i] = Leased)
        => gen'[i] = gen[i]]_vars

\* Resume cannot reset an unexpired server lease. Release is a different action.
ServerLiveLeaseNotResumed ==
    [][ResumeAll => (\A i \in Items :
        (st[i] = Leased /\ until[i] > clock) => st'[i] = Leased)]_vars

\* Liveness: every scope eventually reaches a terminal state under fairness.
KeptDeadlineAgrees ==
    [][\A w \in Workers : PageContinue(w) =>
        /\ until'[hl[w].item] >= until[hl[w].item]
        /\ hl'[w].until = until'[hl[w].item]]_vars

EventuallyAllDone == <>(\A i \in Items : st[i] = Done)

=============================================================================
