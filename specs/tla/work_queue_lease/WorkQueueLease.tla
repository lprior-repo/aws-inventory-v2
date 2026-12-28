----------------------------- MODULE WorkQueueLease -----------------------------

EXTENDS Naturals, Integers, FiniteSets

CONSTANTS
    Items,
    Workers,
    Lease,
    MaxTime,
    MaxGen,
    MaxTok,
    SkewedWorker,
    SkewAmt,
    UseDbClock

ASSUME /\ Lease \in Nat \ {0}
       /\ MaxTime \in Nat /\ MaxGen \in Nat /\ MaxTok \in Nat
       /\ SkewAmt \in Nat /\ UseDbClock \in BOOLEAN
       /\ SkewedWorker \in Workers

Pending == 0
Leased  == 1
Done    == 2

UntilMax == MaxTime + Lease + MaxTok + SkewAmt + 3

VARIABLES
    st,
    gen,
    agen,
    until,
    tok,
    hl,
    clock,
    cgen

vars == <<st, gen, agen, until, tok, hl, clock, cgen>>

ClockOf(w) == clock + (IF w = SkewedWorker THEN SkewAmt ELSE 0)
ClaimClock(w) == IF UseDbClock THEN clock ELSE ClockOf(w)

EmptyHold(i) == [on |-> FALSE, item |-> i, gen |-> 0, tok |-> 0, until |-> 0, obs |-> -1]

Held(w) == hl[w].on

FenceOK(w) ==
    /\ Held(w)
    /\ st[hl[w].item] = Leased
    /\ gen[hl[w].item] = hl[w].gen
    /\ agen[hl[w].item] = gen[hl[w].item]
    /\ tok[hl[w].item] = hl[w].tok

CommitOK(w) ==
    /\ FenceOK(w)
    /\ hl[w].obs >= 0
    /\ until[hl[w].item] > hl[w].obs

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

Init ==
    /\ st = [i \in Items |-> Pending]
    /\ gen = [i \in Items |-> 0]
    /\ agen = [i \in Items |-> 0]
    /\ until = [i \in Items |-> 0]
    /\ tok = [i \in Items |-> 0]
    /\ hl = [w \in Workers |-> EmptyHold(CHOOSE i \in Items : TRUE)]
    /\ clock = 0
    /\ cgen = [i \in Items |-> 0]

Tick ==
    /\ clock < MaxTime
    /\ clock' = clock + 1
    /\ UNCHANGED <<st, gen, agen, until, tok, hl, cgen>>

DeadlineDue(deadline, now) == deadline <= now
StrictlyPast(deadline, now) == deadline < now
ClaimCandidate(w, i) ==
    st[i] = Pending \/ (st[i] = Leased /\ DeadlineDue(until[i], ClaimClock(w)))

ClaimSetExact ==
    \A w \in Workers, i \in Items :
        ~ClaimCandidate(w, i) <=>
            (st[i] = Done \/ (st[i] = Leased /\ ClaimClock(w) < until[i]))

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

Observe(w) ==
    /\ Held(w)
    /\ hl[w].obs < 0
    /\ hl' = [hl EXCEPT ![w].obs = ClockOf(w)]
    /\ UNCHANGED <<st, gen, agen, until, tok, clock, cgen>>

Renew(w) ==
    /\ RenewOK(w)
    /\ until' = [until EXCEPT ![hl[w].item] =
                    IF until[hl[w].item] >= clock + Lease THEN until[hl[w].item]
                    ELSE clock + Lease]
    /\ UNCHANGED <<st, gen, agen, tok, hl, clock, cgen>>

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

PageRequeue(w) ==
    /\ CommitOK(w)
    /\ tok[hl[w].item] < MaxTok
    /\ st'    = [st    EXCEPT ![hl[w].item] = Pending]
    /\ tok'   = [tok   EXCEPT ![hl[w].item] = tok[hl[w].item] + 1]
    /\ until' = [until EXCEPT ![hl[w].item] = 0]
    /\ hl'    = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<gen, agen, clock, cgen>>

PageDone(w) ==
    /\ CommitOK(w)
    /\ st'    = [st    EXCEPT ![hl[w].item] = Done]
    /\ tok'   = [tok   EXCEPT ![hl[w].item] = 0]
    /\ until' = [until EXCEPT ![hl[w].item] = 0]
    /\ cgen'  = [cgen  EXCEPT ![hl[w].item] = hl[w].gen]
    /\ hl'    = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<gen, agen, clock>>

Finish(w) ==
    /\ CommitOK(w)
    /\ st'    = [st    EXCEPT ![hl[w].item] = Done]
    /\ until' = [until EXCEPT ![hl[w].item] = 0]
    /\ cgen'  = [cgen  EXCEPT ![hl[w].item] = hl[w].gen]
    /\ hl'    = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<gen, agen, tok, clock>>

Release(w) ==
    /\ FenceOK(w)
    /\ gen[hl[w].item] < MaxGen
    /\ st'    = [st    EXCEPT ![hl[w].item] = Pending]
    /\ gen'   = [gen   EXCEPT ![hl[w].item] = gen[hl[w].item] + 1]
    /\ until' = [until EXCEPT ![hl[w].item] = 0]
    /\ hl'    = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<agen, tok, clock, cgen>>

Abandon(w) ==
    /\ Held(w)
    /\ ((~FenceOK(w)) \/ (until[hl[w].item] <= clock))
    /\ hl' = [hl EXCEPT ![w].on = FALSE]
    /\ UNCHANGED <<st, gen, agen, until, tok, clock, cgen>>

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

LiveSpec ==
    /\ Init
    /\ [][NextLive]_vars
    /\ \A w \in Workers :
         /\ WF_vars(Observe(w))
         /\ WF_vars(WorkerCommit(w))
         /\ WF_vars(Abandon(w))
         /\ \A i \in Items : WF_vars(Claim(w, i))

AuthorityFenced == \A i \in Items : st[i] = Leased => agen[i] = gen[i]

HeldConsistent ==
    \A w \in Workers : Held(w) => hl[w].gen <= gen[hl[w].item]

DoneFinal == \A i \in Items : st[i] = Done => cgen[i] = gen[i]

AtMostOneFencedHolder ==
    \A w1, w2 \in Workers :
        (w1 /= w2 /\ FenceOK(w1) /\ FenceOK(w2)) => hl[w1].item /= hl[w2].item

NoTwoBelievedLiveLeases ==
    \A w1, w2 \in Workers :
        (w1 /= w2 /\ Held(w1) /\ Held(w2) /\ hl[w1].item = hl[w2].item)
          => ~(hl[w1].until > ClockOf(w1) /\ hl[w2].until > ClockOf(w2))

TerminalAbsorbing ==
    [][\A i \in Items : st[i] = Done => (st'[i] = Done /\ gen'[i] = gen[i])]_vars

GenerationMonotone == [][\A i \in Items : gen'[i] >= gen[i]]_vars

ServerLiveLeaseNotReplaced ==
    [][\A i \in Items :
        (st[i] = Leased /\ until[i] > clock /\ st'[i] = Leased)
        => gen'[i] = gen[i]]_vars

ServerLiveLeaseNotResumed ==
    [][ResumeAll => (\A i \in Items :
        (st[i] = Leased /\ until[i] > clock) => st'[i] = Leased)]_vars

KeptDeadlineAgrees ==
    [][\A w \in Workers : PageContinue(w) =>
        /\ until'[hl[w].item] >= until[hl[w].item]
        /\ hl'[w].until = until'[hl[w].item]]_vars

EventuallyAllDone == <>(\A i \in Items : st[i] = Done)

=============================================================================
