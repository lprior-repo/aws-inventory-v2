------------------------------ MODULE MemoryQueue ------------------------------
\* Model of the in-memory single-account work queue
\*   crates/engine/src/inventory/memory_queue.rs   (Queue)
\* driven by
\*   crates/engine/src/inventory/memory_sweep/store.rs  (InventoryStore impl)
\*   crates/engine/src/inventory/memory_sweep.rs        (page commit -> advance)
\*
\* Per-scope state machine (Rust: ready / leased / expired sets + outcome):
\*   Ready   : in `ready`, no lease
\*   Leased  : in `leased` with deadline; `expiredSet` marks entries promoted
\*             by a claim after their deadline passed (Rust `expired`)
\*   Done    : terminal, outcome recorded (Rust `entry.outcome = Some(_)`)
\*   Parked  : Unobserved + REGION_UNAVAILABLE finish; neither ready nor leased,
\*             no outcome recorded (Rust memory_queue.rs:331-335)
\*
\* Worker lease copies: hs/hg/ht = scope, generation, token that the worker
\* holds. A copy is live iff it matches the entry and the entry is Leased.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Scopes,     \* finite set of scope keys
    Workers,    \* finite set of concurrent workers
    MaxTime,    \* clock is in 0..MaxTime
    LEASE,      \* lease duration in ms (keep_interval)
    MaxGen,     \* generation cap (model bound; Claim/Release disabled at cap)
    LastTok     \* token index of final page; a non-done page needs tok < LastTok

VARIABLES
    clock, highWater, state, gen, tok, deadline, expiredSet, outcome,
    hs, hg, ht

vars == <<clock, highWater, state, gen, tok, deadline, expiredSet, outcome,
          hs, hg, ht>>

NoScope   == "none"
NoOutcome == "-"
FinishOps == {"Complete", "Partial", "Failed", "Unobserved", "Parked"}

Max(a, b) == IF a >= b THEN a ELSE b

\* memory_queue.rs:429-450 (live): entry has a lease, generation and token match.
Live(w) ==
    IF hs[w] = NoScope THEN FALSE
    ELSE LET s == hs[w] IN
         /\ state[s] = "Leased"
         /\ gen[s] = hg[w]
         /\ tok[s] = ht[w]

\* memory_queue.rs:445: observation time at or after the deadline is stale.
LiveAt(w) == IF Live(w) THEN clock < deadline[hs[w]] ELSE FALSE

\* ---------------------------------------------------------------------------
Init ==
    /\ clock = 0
    /\ highWater = 0
    /\ state = [s \in Scopes |-> "Ready"]         \* memory_queue.rs:71-76 seed
    /\ gen = [s \in Scopes |-> 0]
    /\ tok = [s \in Scopes |-> 0]
    /\ deadline = [s \in Scopes |-> 0]
    /\ expiredSet = {}
    /\ outcome = [s \in Scopes |-> NoOutcome]
    /\ hs = [w \in Workers |-> NoScope]
    /\ hg = [w \in Workers |-> 0]
    /\ ht = [w \in Workers |-> 0]

\* Environment: wall clock advances or regresses (claim takes `now` from caller;
\* memory_queue.rs:155 clock_regressed, memory_queue/tests.rs:255-285).
Tick ==
    /\ clock < MaxTime
    /\ clock' = clock + 1
    /\ UNCHANGED <<highWater, state, gen, tok, deadline, expiredSet, outcome,
                   hs, hg, ht>>

Regress ==
    /\ clock > 0
    /\ \E c \in 0..(clock - 1) : clock' = c
    /\ UNCHANGED <<highWater, state, gen, tok, deadline, expiredSet, outcome,
                   hs, hg, ht>>

\* memory_queue.rs:136-240 claim (limit 1), store.rs:31-44 claim.
\*   156-171: promote leased entries with deadline <= now into `expired`
\*   157-186: candidates = ready, plus expired; when clock regressed
\*            (now < high water, line 155) only expired entries with
\*            deadline <= now are eligible (lines 173-186).
\*   Claim calls that find no candidate also advance high water (155-156);
\*   that case is the separate `Poll` action below.
\*   Priority order (MD5) is abstracted to nondeterministic choice (superset).
\*   204-236: generation+1, lease deadline now+LEASE, holder gets copy.
Claim(w) ==
    /\ hs[w] = NoScope
    /\ LET regressed == clock < highWater
           promoted  == expiredSet \cup
                        {s \in Scopes : state[s] = "Leased" /\ deadline[s] <= clock}
           eligible  == {s \in promoted :
                            ~regressed \/ deadline[s] <= clock}
           cands     == {s \in Scopes : state[s] = "Ready"}
                        \cup {s \in eligible : state[s] = "Leased"}
       IN \E s \in cands :
            /\ gen[s] < MaxGen
            /\ state' = [state EXCEPT ![s] = "Leased"]
            /\ gen' = [gen EXCEPT ![s] = @ + 1]
            /\ deadline' = [deadline EXCEPT ![s] = clock + LEASE]
            /\ expiredSet' = promoted \ {s}
            /\ hs' = [hs EXCEPT ![w] = s]
            /\ hg' = [hg EXCEPT ![w] = gen[s] + 1]
            /\ ht' = [ht EXCEPT ![w] = tok[s]]
            /\ highWater' = Max(highWater, clock)
            /\ UNCHANGED <<clock, tok, outcome>>

\* memory_queue.rs:360-381 renew (fenced by live check at `now`).
\*   379: deadline = max(current, now + interval); set_lease removes from expired.
Renew(w) ==
    /\ LiveAt(w)
    /\ LET s == hs[w] IN
         /\ deadline' = [deadline EXCEPT ![s] = Max(deadline[s], clock + LEASE)]
         /\ expiredSet' = expiredSet \ {s}
    /\ UNCHANGED <<clock, highWater, state, gen, tok, outcome, hs, hg, ht>>

\* memory_queue.rs:242-319 advance; memory_sweep.rs:170-186 and store.rs:73-83
\* (page commit, keep or no keep).
\*   d = page.done, r = continuation digest already in history (repeated),
\*   k = keep (lease_ms = Some).
\*   247-254: validation -> guard (done <=> no continuation; non-done needs a next token)
\*   263-265: repeated digest -> terminal, outcome Partial (296-300)
\*   295-301: terminal -> Done, lease cleared (Rust also sets token = None;
\*            the model leaves tok alone, which no guard reads: Done is never Live)
\*   303-305: keep -> deadline = max(observed+LEASE, current+1) (work.rs:255-267),
\*            token advances, generation unchanged, holder keeps copy (305)
\*   307-313: no keep -> lease cleared, entry back in ready with new token
\*   Children (seeds from page) are not modelled (see README).
Advance(w, d, r, k) ==
    /\ ~(d /\ r)
    /\ LiveAt(w)
    /\ LET s == hs[w] IN
         /\ (d \/ r \/ tok[s] < LastTok)
         /\ IF d \/ r
            THEN /\ state' = [state EXCEPT ![s] = "Done"]
                 /\ outcome' = [outcome EXCEPT ![s] = IF r THEN "Partial" ELSE "Complete"]
                 /\ expiredSet' = expiredSet \ {s}
                 /\ hs' = [hs EXCEPT ![w] = NoScope]
                 /\ UNCHANGED <<clock, highWater, gen, tok, deadline, hg, ht>>
            ELSE IF k
            THEN /\ tok' = [tok EXCEPT ![s] = tok[s] + 1]
                 /\ ht' = [ht EXCEPT ![w] = tok[s] + 1]
                 /\ deadline' = [deadline EXCEPT ![s] = Max(clock + LEASE, deadline[s] + 1)]
                 /\ expiredSet' = expiredSet \ {s}
                 /\ UNCHANGED <<clock, highWater, state, gen, outcome, hs, hg>>
            ELSE /\ tok' = [tok EXCEPT ![s] = tok[s] + 1]
                 /\ state' = [state EXCEPT ![s] = "Ready"]
                 /\ expiredSet' = expiredSet \ {s}
                 /\ hs' = [hs EXCEPT ![w] = NoScope]
                 /\ UNCHANGED <<clock, highWater, gen, deadline, outcome, hg, ht>>

\* memory_queue.rs:321-338 finish. Live check at observed time (line 329).
\*   store.rs:92-94 also runs a permissions check for Complete; modelled as
\*   always passing (superset: a rejected finish is a disabled action).
\*   331-335: Unobserved + REGION_UNAVAILABLE leaves outcome unset -> Parked.
Finish(w, oc) ==
    /\ LiveAt(w)
    /\ LET s == hs[w] IN
         /\ state' = [state EXCEPT ![s] = IF oc = "Parked" THEN "Parked" ELSE "Done"]
         /\ outcome' = [outcome EXCEPT ![s] = IF oc = "Parked" THEN NoOutcome ELSE oc]
         /\ expiredSet' = expiredSet \ {s}
         /\ hs' = [hs EXCEPT ![w] = NoScope]
    /\ UNCHANGED <<clock, highWater, gen, tok, deadline, hg, ht>>

\* memory_queue.rs:340-358 release. Fence checked with at = None (line 345):
\*   no clock check, so an expired-but-unreclaimed lease can still be released.
\*   354: generation = lease.generation + 1 (generation bumped; old copies fenced).
Release(w) ==
    /\ Live(w)
    /\ hg[w] < MaxGen
    /\ LET s == hs[w] IN
         /\ state' = [state EXCEPT ![s] = "Ready"]
         /\ gen' = [gen EXCEPT ![s] = hg[w] + 1]
         /\ expiredSet' = expiredSet \ {s}
         /\ hs' = [hs EXCEPT ![w] = NoScope]
    /\ UNCHANGED <<clock, highWater, tok, deadline, outcome, hg, ht>>

\* Worker drops a copy after a StaleLease result (store.rs / scheduler). Rejected
\* operations are modelled as disabled actions, so no state change is needed.
DropStale(w) ==
    /\ hs[w] # NoScope
    /\ ~Live(w)
    /\ hs' = [hs EXCEPT ![w] = NoScope]
    /\ UNCHANGED <<clock, highWater, state, gen, tok, deadline, expiredSet,
                   outcome, hg, ht>>

\* Worker crash / abandon: lease copy lost, entry untouched (expires by clock).
Abandon(w) ==
    /\ hs[w] # NoScope
    /\ hs' = [hs EXCEPT ![w] = NoScope]
    /\ UNCHANGED <<clock, highWater, state, gen, tok, deadline, expiredSet,
                   outcome, hg, ht>>

\* memory_queue.rs:155-156: every claim call raises the high-water mark, even one
\* that finds no candidate (the mark is set before selection). Claim(w) above
\* only fires with a candidate, so this step is needed to keep `highWater`
\* exact. It is a no-op for the lease state.
Poll ==
    /\ highWater' = Max(highWater, clock)
    /\ UNCHANGED <<clock, state, gen, tok, deadline, expiredSet, outcome,
                   hs, hg, ht>>

\* ---------------------------------------------------------------------------
Next ==
    \/ Tick
    \/ Regress
    \/ \E w \in Workers :
         \/ Claim(w)
         \/ Renew(w)
         \/ Release(w)
         \/ DropStale(w)
         \/ Abandon(w)
         \/ \E d, r, k \in BOOLEAN : Advance(w, d, r, k)
         \/ \E o \in FinishOps : Finish(w, o)
    \/ Poll

Spec == Init /\ [][Next]_vars

\* Liveness spec: no clock movement, no release, no abandon. Clock-driven expiry
\* and voluntary release are excluded because each cycle bumps generation and
\* the generation cap would produce spurious stalls (see README). Poll is also
\* excluded: with the clock fixed at 0 it cannot change any state.
NextLive ==
    \/ \E w \in Workers :
         \/ Claim(w)
         \/ Renew(w)
         \/ \E d, r, k \in BOOLEAN : Advance(w, d, r, k)
         \/ \E o \in FinishOps : Finish(w, o)

FairLive ==
    \A w \in Workers :
        /\ WF_vars(Claim(w))
        /\ WF_vars(\E d, r, k \in BOOLEAN : Advance(w, d, r, k))
        /\ WF_vars(\E o \in FinishOps : Finish(w, o))

LiveSpec == Init /\ [][NextLive]_vars /\ FairLive

\* ---------------------------------------------------------------------------
\* State invariants
TypeOK ==
    /\ clock \in 0..MaxTime
    /\ highWater \in 0..MaxTime
    /\ state \in [Scopes -> {"Ready", "Leased", "Done", "Parked"}]
    /\ gen \in [Scopes -> 0..MaxGen]
    /\ tok \in [Scopes -> 0..LastTok]
    /\ deadline \in [Scopes -> 0..(MaxTime + LEASE + LastTok)]
    /\ expiredSet \subseteq Scopes
    /\ outcome \in [Scopes -> {NoOutcome, "Complete", "Partial", "Failed", "Unobserved"}]
    /\ hs \in [Workers -> Scopes \cup {NoScope}]
    /\ hg \in [Workers -> 0..MaxGen]
    /\ ht \in [Workers -> 0..LastTok]

\* At most one holder has a live lease on any scope.
AtMostOneLive ==
    \A w1, w2 \in Workers :
        (Live(w1) /\ Live(w2) /\ hs[w1] = hs[w2]) => w1 = w2

\* An outcome is recorded exactly when the scope is Done.
OutcomeIffDone ==
    \A s \in Scopes : (state[s] = "Done") <=> (outcome[s] # NoOutcome)

\* Expired-set members are leased entries only.
ExpiredIsLeased ==
    \A s \in expiredSet : state[s] = "Leased"

\* Every live holder points at a leased entry (no live copy on a Ready/Done scope).
LiveImpliesLeased ==
    \A w \in Workers : Live(w) => state[hs[w]] = "Leased"

GenBounded == \A s \in Scopes : gen[s] <= MaxGen

TokBounded == \A s \in Scopes : tok[s] <= LastTok

\* ---------------------------------------------------------------------------
\* Action properties
DoneAbsorbing ==
    [][\A s \in Scopes : state[s] = "Done" => state'[s] = "Done"]_vars

ParkedAbsorbing ==
    [][\A s \in Scopes : state[s] = "Parked" => state'[s] = "Parked"]_vars

GenMonotone ==
    [][\A s \in Scopes : gen'[s] >= gen[s]]_vars

TokMonotone ==
    [][\A s \in Scopes : tok'[s] >= tok[s]]_vars

\* Liveness: every scope eventually reaches a terminal state (Done or Parked).
Eventually == \A s \in Scopes : <>(state[s] \in {"Done", "Parked"})

=============================================================================
