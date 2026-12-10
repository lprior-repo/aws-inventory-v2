---- MODULE ReplayClaims ----
\* One replay work_queue row (one sweep scope) claimed by several workers through
\* the single CLAIM statement, plus the resume reclaim that resets leased rows.
\* Source:
\*   commit/memory_replay/claims.rs:9-23  CLAIM SQL (fresh claim when state=0,
\*                                         renew when state=1 with
\*                                         authority_generation=generation and
\*                                         lease_until > observed_at and
\*                                         new_deadline >= lease_until)
\*   claims.rs:132-176                    acquire: one statement per window
\*   work/resume.rs:24-35                 check_leases (no live lease) then
\*                                         UPDATE state=0, generation+1, lease_until=0
\*   work.rs:76                           completion: state=2 (terminal)
\*   summary.rs:56                        release: generation-checked state=0
\* Relationship with specs/tla/commit_lifecycle: that module covers the
\* writer-side lifecycle of the same table (state 0/1/2, generation fence,
\* terminal advance) and declares claims.rs "feature-gated, NOT modelled"
\* (CommitLifecycle.tla:15). This module covers that worker side: the CLAIM
\* statement's authority_generation and lease_until windows, and the resume
\* reclaim. A change to claims.rs or resume.rs re-runs this module.
\* Modeling choices (documented in README):
\*   - observed_at is the caller's trace clock read at Begin, not the DB clock.
\*   - new_deadline = observed_at + Ttl (caller-computed deadline).
\*   - RAM holder state (hg, hu) is the worker's view and is NOT reset by resume,
\*     exactly as claims.rs:56 documents.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Holders,   \* e.g. {"r1","r2"}
          MaxGen,    \* generation ceiling (bounds the state space)
          Ttl,       \* lease duration in ticks
          MaxTime,   \* clock horizon
          CHECK_GEN  \* TRUE: renew requires caller generation = row generation
                     \*     (the fence the code currently lacks); FALSE: code as written

ASSUME CHECK_GEN \in BOOLEAN /\ MaxGen \in Nat /\ Ttl \in Nat \ {0} /\ MaxTime \in Nat

NONE == MaxGen + MaxTime + Ttl + 1   \* above every real generation/time, so `until > NONE` and `gen = NONE` are FALSE
States == {0, 1, 2}   \* 0 free, 1 leased, 2 terminal (completed)
Phases == {"idle", "claiming"}
Times == 0..MaxTime
Untils == 0..(MaxTime + Ttl)

VARIABLES
    now,     \* DB/trace clock
    st,      \* work_queue.state of the single row
    gen,     \* work_queue.generation
    auth,    \* work_queue.authority_generation
    until,   \* work_queue.lease_until
    hg,      \* holder -> generation it last received, or NONE
    hu,      \* holder -> lease_until it last received
    seen,    \* holder -> observed_at captured at Begin, or NONE
    phase    \* holder -> "idle" | "claiming"

vars == <<now, st, gen, auth, until, hg, hu, seen, phase>>

Init ==
    /\ now = 0
    /\ st = 0
    /\ gen = 0
    /\ auth = 0
    /\ until = 0
    /\ hg = [h \in Holders |-> NONE]
    /\ hu = [h \in Holders |-> 0]
    /\ seen = [h \in Holders |-> NONE]
    /\ phase = [h \in Holders |-> "idle"]

Tick ==
    /\ now < MaxTime
    /\ now' = now + 1
    /\ UNCHANGED <<st, gen, auth, until, hg, hu, seen, phase>>

\* Client reads the trace clock; the value may be stale by the time its SQL runs.
Begin(h) ==
    /\ phase[h] = "idle"
    /\ phase' = [phase EXCEPT ![h] = "claiming"]
    /\ seen' = [seen EXCEPT ![h] = now]
    /\ UNCHANGED <<now, st, gen, auth, until, hg, hu>>

FreshOk(h) == st = 0 /\ gen < MaxGen

RenewOk(h) ==
    /\ st = 1
    /\ auth = gen
    /\ until > seen[h]
    /\ seen[h] + Ttl >= until
    /\ (CHECK_GEN => hg[h] = gen)

\* CLAIM, state=0 branch: one atomic UPDATE.
Fresh(h) ==
    /\ phase[h] = "claiming" /\ FreshOk(h)
    /\ st' = 1
    /\ gen' = gen + 1
    /\ auth' = gen + 1
    /\ until' = seen[h] + Ttl
    /\ hg' = [hg EXCEPT ![h] = gen + 1]
    /\ hu' = [hu EXCEPT ![h] = seen[h] + Ttl]
    /\ phase' = [phase EXCEPT ![h] = "idle"]
    /\ UNCHANGED <<now, seen>>

\* CLAIM, state=1 renew branch: returns the ROW generation to the caller.
Renew(h) ==
    /\ phase[h] = "claiming" /\ RenewOk(h)
    /\ until' = seen[h] + Ttl
    /\ hg' = [hg EXCEPT ![h] = gen]
    /\ hu' = [hu EXCEPT ![h] = seen[h] + Ttl]
    /\ phase' = [phase EXCEPT ![h] = "idle"]
    /\ UNCHANGED <<now, st, gen, auth, seen>>

\* A claim whose WHERE matches no row returns nothing; the caller goes idle.
Miss(h) ==
    /\ phase[h] = "claiming"
    /\ ~FreshOk(h) /\ ~RenewOk(h)
    /\ phase' = [phase EXCEPT ![h] = "idle"]
    /\ UNCHANGED <<now, st, gen, auth, until, hg, hu, seen>>

\* release_lease: generation-checked.
Release(h) ==
    /\ phase[h] = "idle" /\ st = 1 /\ hg[h] = gen
    /\ st' = 0
    /\ hg' = [hg EXCEPT ![h] = NONE]
    /\ UNCHANGED <<now, gen, auth, until, hu, seen, phase>>

\* work.rs:76: completion sets terminal state; the statement has no generation check.
Complete(h) ==
    /\ phase[h] = "idle" /\ st = 1 /\ hg[h] # NONE
    /\ st' = 2
    /\ hg' = [hg EXCEPT ![h] = NONE]
    /\ UNCHANGED <<now, gen, auth, until, hu, seen, phase>>

\* resume: reset only when no lease is live (check_leases), bumps generation.
Resume ==
    /\ st = 1 /\ until <= now /\ gen < MaxGen
    /\ st' = 0
    /\ gen' = gen + 1
    /\ until' = 0
    /\ UNCHANGED <<now, auth, hg, hu, seen, phase>>

Step(h) == Begin(h) \/ Fresh(h) \/ Renew(h) \/ Miss(h) \/ Release(h) \/ Complete(h)

Next == Tick \/ Resume \/ \E h \in Holders : Step(h)

Spec == Init /\ [][Next]_vars

\* Fairness: a claim call in progress is always eventually answered by one of
\* Fresh/Renew/Miss (Miss is enabled whenever neither Fresh nor Renew is).
Fairness == \A h \in Holders : WF_vars(Fresh(h) \/ Renew(h) \/ Miss(h))
FairSpec == Spec /\ Fairness
ClaimReturns == \A h \in Holders : (phase[h] = "claiming") ~> (phase[h] = "idle")

TypeOK ==
    /\ now \in Times
    /\ st \in States
    /\ gen \in 0..MaxGen
    /\ auth \in 0..MaxGen
    /\ until \in Untils
    /\ hg \in [Holders -> {NONE} \cup (0..MaxGen)]
    /\ hu \in [Holders -> Untils]
    /\ seen \in [Holders -> {NONE} \cup Times]
    /\ phase \in [Holders -> Phases]

\* Mutual exclusion of the leased row: at most one holder believes it owns the
\* current generation of a leased row.
MutualOwnership ==
    st = 1 => Cardinality({h \in Holders : hg[h] = gen}) <= 1

\* Once terminal, a row is never claimed, renewed, reset or released again.
TerminalStable == [][st = 2 => st' = 2]_vars

====
