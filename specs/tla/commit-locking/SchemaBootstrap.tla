---- MODULE SchemaBootstrap ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Procs,
          Odd,
          NB,
          CRASH,
          CHECK_FRESH,
          PUBLISH_EARLY

ASSUME /\ Odd \subseteq Procs
       /\ NB \in Nat \ {0}
       /\ CRASH \in BOOLEAN /\ CHECK_FRESH \in BOOLEAN /\ PUBLISH_EARLY \in BOOLEAN

Expected == [p \in Procs |-> IF p \in Odd THEN "d2" ELSE "d1"]
Digests == {"d1", "d2"}
Batches == 1..NB
NONE == "none"
Snaps == {"Absent", "Incomplete", "Ready"}
PCs == {"start", "fresh", "resume", "pop", "ext", "publish", "done", "failed"}

VARIABLES
    created,
    digest,
    done,
    extDone,
    ready,
    pc,
    snap,
    bi

vars == <<created, digest, done, extDone, ready, pc, snap, bi>>

DbState == IF ready THEN "Ready" ELSE IF created THEN "Incomplete" ELSE "Absent"

Init ==
    /\ created = FALSE
    /\ digest = NONE
    /\ done = {}
    /\ extDone = FALSE
    /\ ready = FALSE
    /\ pc = [p \in Procs |-> "start"]
    /\ snap = [p \in Procs |-> NONE]
    /\ bi = [p \in Procs |-> 1]

Read(p) ==
    /\ pc[p] = "start"
    /\ snap' = [snap EXCEPT ![p] = DbState]
    /\ pc' = [pc EXCEPT ![p] =
          CASE DbState = "Absent"   -> "fresh"
            [] DbState = "Ready"    -> "failed"
            [] digest = Expected[p] -> "resume"
            [] TRUE                 -> "failed"]
    /\ UNCHANGED <<created, digest, done, extDone, ready, bi>>

Create(p) ==
    /\ pc[p] = "fresh"
    /\ IF created /\ CHECK_FRESH
       THEN /\ pc' = [pc EXCEPT ![p] = "failed"]
            /\ UNCHANGED <<created, digest>>
       ELSE /\ pc' = [pc EXCEPT ![p] = "pop"]
            /\ created' = TRUE
            /\ digest' = Expected[p]
    /\ bi' = [bi EXCEPT ![p] = 1]
    /\ UNCHANGED <<done, extDone, ready, snap>>

Resume(p) ==
    /\ pc[p] = "resume"
    /\ pc' = [pc EXCEPT ![p] = "pop"]
    /\ bi' = [bi EXCEPT ![p] = 1]
    /\ UNCHANGED <<created, digest, done, extDone, ready, snap>>

Pop(p) ==
    /\ pc[p] = "pop" /\ bi[p] <= NB
    /\ done' = done \cup {bi[p]}
    /\ bi' = [bi EXCEPT ![p] = @ + 1]
    /\ pc' = [pc EXCEPT ![p] = IF bi[p] = NB THEN "ext" ELSE "pop"]
    /\ UNCHANGED <<created, digest, extDone, ready, snap>>

Ext(p) ==
    /\ pc[p] = "ext"
    /\ extDone' = TRUE
    /\ pc' = [pc EXCEPT ![p] = "publish"]
    /\ UNCHANGED <<created, digest, done, ready, snap, bi>>

Publish(p) ==
    /\ pc[p] = "publish"
    /\ ready' = TRUE
    /\ pc' = [pc EXCEPT ![p] = "done"]
    /\ UNCHANGED <<created, digest, done, extDone, snap, bi>>

PublishEarly(p) ==
    /\ PUBLISH_EARLY /\ pc[p] = "pop"
    /\ ready' = TRUE
    /\ pc' = [pc EXCEPT ![p] = "done"]
    /\ UNCHANGED <<created, digest, done, extDone, snap, bi>>

Crash(p) ==
    /\ CRASH /\ pc[p] \in {"fresh", "resume", "pop", "ext", "publish"}
    /\ pc' = [pc EXCEPT ![p] = "start"]
    /\ snap' = [snap EXCEPT ![p] = NONE]
    /\ UNCHANGED <<created, digest, done, extDone, ready, bi>>

Step(p) ==
    \/ Read(p) \/ Create(p) \/ Resume(p) \/ Pop(p) \/ Ext(p) \/ Publish(p)
    \/ PublishEarly(p) \/ Crash(p)

Quiescent == \A p \in Procs : pc[p] \in {"done", "failed"}

Next == (\E p \in Procs : Step(p)) \/ (Quiescent /\ UNCHANGED vars)

Fairness == \A p \in Procs :
    WF_vars(Read(p) \/ Create(p) \/ Resume(p) \/ Pop(p) \/ Ext(p) \/ Publish(p))

Spec == Init /\ [][Next]_vars
FairSpec == Spec /\ Fairness

TypeOK ==
    /\ created \in BOOLEAN
    /\ digest \in Digests \cup {NONE}
    /\ done \subseteq Batches
    /\ extDone \in BOOLEAN
    /\ ready \in BOOLEAN
    /\ pc \in [Procs -> PCs]
    /\ snap \in [Procs -> Snaps \cup {NONE}]
    /\ bi \in [Procs -> 1..(NB + 1)]

ReadyComplete == ready => (created /\ done = Batches /\ extDone)

DigestAgreement ==
    \A p \in Procs : pc[p] \in {"pop", "ext", "publish", "done"} => digest = Expected[p]

DoneImpliesReady == \A p \in Procs : pc[p] = "done" => ready

ReadyStable == [][ready => ready']_vars

Terminates == \A p \in Procs : (pc[p] = "start") ~> (pc[p] \in {"done", "failed"})

Published == (\E p \in Procs : pc[p] = "pop") ~> ready

====
