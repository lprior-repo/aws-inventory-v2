------------------------------ MODULE MemoryQueue ------------------------------
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Scopes,
    Workers,
    MaxTime,
    LEASE,
    MaxGen,
    LastTok

VARIABLES
    clock, highWater, state, gen, tok, deadline, expiredSet, outcome,
    hs, hg, ht

vars == <<clock, highWater, state, gen, tok, deadline, expiredSet, outcome,
          hs, hg, ht>>

NoScope   == "none"
NoOutcome == "-"
FinishOps == {"Complete", "Partial", "Failed", "Unobserved", "Parked"}

Max(a, b) == IF a >= b THEN a ELSE b

Live(w) ==
    IF hs[w] = NoScope THEN FALSE
    ELSE LET s == hs[w] IN
         /\ state[s] = "Leased"
         /\ gen[s] = hg[w]
         /\ tok[s] = ht[w]

LiveAt(w) == IF Live(w) THEN clock < deadline[hs[w]] ELSE FALSE

Init ==
    /\ clock = 0
    /\ highWater = 0
    /\ state = [s \in Scopes |-> "Ready"]
    /\ gen = [s \in Scopes |-> 0]
    /\ tok = [s \in Scopes |-> 0]
    /\ deadline = [s \in Scopes |-> 0]
    /\ expiredSet = {}
    /\ outcome = [s \in Scopes |-> NoOutcome]
    /\ hs = [w \in Workers |-> NoScope]
    /\ hg = [w \in Workers |-> 0]
    /\ ht = [w \in Workers |-> 0]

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

Renew(w) ==
    /\ LiveAt(w)
    /\ LET s == hs[w] IN
         /\ deadline' = [deadline EXCEPT ![s] = Max(deadline[s], clock + LEASE)]
         /\ expiredSet' = expiredSet \ {s}
    /\ UNCHANGED <<clock, highWater, state, gen, tok, outcome, hs, hg, ht>>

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

Finish(w, oc) ==
    /\ LiveAt(w)
    /\ LET s == hs[w] IN
         /\ state' = [state EXCEPT ![s] = IF oc = "Parked" THEN "Parked" ELSE "Done"]
         /\ outcome' = [outcome EXCEPT ![s] = IF oc = "Parked" THEN NoOutcome ELSE oc]
         /\ expiredSet' = expiredSet \ {s}
         /\ hs' = [hs EXCEPT ![w] = NoScope]
    /\ UNCHANGED <<clock, highWater, gen, tok, deadline, hg, ht>>

Release(w) ==
    /\ Live(w)
    /\ hg[w] < MaxGen
    /\ LET s == hs[w] IN
         /\ state' = [state EXCEPT ![s] = "Ready"]
         /\ gen' = [gen EXCEPT ![s] = hg[w] + 1]
         /\ expiredSet' = expiredSet \ {s}
         /\ hs' = [hs EXCEPT ![w] = NoScope]
    /\ UNCHANGED <<clock, highWater, tok, deadline, outcome, hg, ht>>

DropStale(w) ==
    /\ hs[w] # NoScope
    /\ ~Live(w)
    /\ hs' = [hs EXCEPT ![w] = NoScope]
    /\ UNCHANGED <<clock, highWater, state, gen, tok, deadline, expiredSet,
                   outcome, hg, ht>>

Abandon(w) ==
    /\ hs[w] # NoScope
    /\ hs' = [hs EXCEPT ![w] = NoScope]
    /\ UNCHANGED <<clock, highWater, state, gen, tok, deadline, expiredSet,
                   outcome, hg, ht>>

Poll ==
    /\ highWater' = Max(highWater, clock)
    /\ UNCHANGED <<clock, state, gen, tok, deadline, expiredSet, outcome,
                   hs, hg, ht>>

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

AtMostOneLive ==
    \A w1, w2 \in Workers :
        (Live(w1) /\ Live(w2) /\ hs[w1] = hs[w2]) => w1 = w2

OutcomeIffDone ==
    \A s \in Scopes : (state[s] = "Done") <=> (outcome[s] # NoOutcome)

ExpiredIsLeased ==
    \A s \in expiredSet : state[s] = "Leased"

LiveImpliesLeased ==
    \A w \in Workers : Live(w) => state[hs[w]] = "Leased"

GenBounded == \A s \in Scopes : gen[s] <= MaxGen

TokBounded == \A s \in Scopes : tok[s] <= LastTok

DoneAbsorbing ==
    [][\A s \in Scopes : state[s] = "Done" => state'[s] = "Done"]_vars

ParkedAbsorbing ==
    [][\A s \in Scopes : state[s] = "Parked" => state'[s] = "Parked"]_vars

GenMonotone ==
    [][\A s \in Scopes : gen'[s] >= gen[s]]_vars

TokMonotone ==
    [][\A s \in Scopes : tok'[s] >= tok[s]]_vars

Eventually == \A s \in Scopes : <>(state[s] \in {"Done", "Parked"})

=============================================================================
