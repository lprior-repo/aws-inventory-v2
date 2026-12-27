---- MODULE ReplayClaims ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Holders,
          MaxGen,
          Ttl,
          MaxTime,
          CHECK_GEN

ASSUME CHECK_GEN \in BOOLEAN /\ MaxGen \in Nat /\ Ttl \in Nat \ {0} /\ MaxTime \in Nat

NONE == MaxGen + MaxTime + Ttl + 1
States == {0, 1, 2}
Phases == {"idle", "claiming"}
Times == 0..MaxTime
Untils == 0..(MaxTime + Ttl)

VARIABLES
    now,
    st,
    gen,
    auth,
    until,
    hg,
    hu,
    seen,
    phase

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

Renew(h) ==
    /\ phase[h] = "claiming" /\ RenewOk(h)
    /\ until' = seen[h] + Ttl
    /\ hg' = [hg EXCEPT ![h] = gen]
    /\ hu' = [hu EXCEPT ![h] = seen[h] + Ttl]
    /\ phase' = [phase EXCEPT ![h] = "idle"]
    /\ UNCHANGED <<now, st, gen, auth, seen>>

Miss(h) ==
    /\ phase[h] = "claiming"
    /\ ~FreshOk(h) /\ ~RenewOk(h)
    /\ phase' = [phase EXCEPT ![h] = "idle"]
    /\ UNCHANGED <<now, st, gen, auth, until, hg, hu, seen>>

Release(h) ==
    /\ phase[h] = "idle" /\ st = 1 /\ hg[h] = gen
    /\ st' = 0
    /\ hg' = [hg EXCEPT ![h] = NONE]
    /\ UNCHANGED <<now, gen, auth, until, hu, seen, phase>>

Complete(h) ==
    /\ phase[h] = "idle" /\ st = 1 /\ hg[h] # NONE
    /\ st' = 2
    /\ hg' = [hg EXCEPT ![h] = NONE]
    /\ UNCHANGED <<now, gen, auth, until, hu, seen, phase>>

Resume ==
    /\ st = 1 /\ until <= now /\ gen < MaxGen
    /\ st' = 0
    /\ gen' = gen + 1
    /\ until' = 0
    /\ UNCHANGED <<now, auth, hg, hu, seen, phase>>

Step(h) == Begin(h) \/ Fresh(h) \/ Renew(h) \/ Miss(h) \/ Release(h) \/ Complete(h)

Next == Tick \/ Resume \/ \E h \in Holders : Step(h)

Spec == Init /\ [][Next]_vars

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

MutualOwnership ==
    st = 1 => Cardinality({h \in Holders : hg[h] = gen}) <= 1

TerminalStable == [][st = 2 => st' = 2]_vars

====
