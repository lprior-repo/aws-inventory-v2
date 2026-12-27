---- MODULE FixtureDatabase ----
EXTENDS Naturals

CONSTANTS Names,
          MaxConns,
          PRUNE_FORCE

ASSUME MaxConns \in Nat \ {0}
ASSUME PRUNE_FORCE \in BOOLEAN

WVals == {"fresh", "ready", "rejected", "unconfirmed", "removing", "finished"}
KVals == {"pending", "retained", "released"}

VARIABLES exists,
          wstate,
          keep,
          conns,
          old,
          forcedKill

vars == <<exists, wstate, keep, conns, old, forcedKill>>

TypeOK ==
    /\ exists \in [Names -> BOOLEAN]
    /\ wstate \in [Names -> WVals]
    /\ keep \in [Names -> KVals]
    /\ conns \in [Names -> 0..MaxConns]
    /\ old \in [Names -> BOOLEAN]
    /\ forcedKill \in BOOLEAN

Init ==
    /\ exists = [d \in Names |-> FALSE]
    /\ wstate = [d \in Names |-> "fresh"]
    /\ keep = [d \in Names |-> "pending"]
    /\ conns = [d \in Names |-> 0]
    /\ old \in [Names -> BOOLEAN]
    /\ forcedKill = FALSE

CreateOk(d) ==
    /\ wstate[d] = "fresh"
    /\ exists' = [exists EXCEPT ![d] = TRUE]
    /\ wstate' = [wstate EXCEPT ![d] = "ready"]
    /\ UNCHANGED <<keep, conns, old, forcedKill>>

CreateRejected(d) ==
    /\ wstate[d] = "fresh"
    /\ wstate' = [wstate EXCEPT ![d] = "rejected"]
    /\ UNCHANGED <<exists, keep, conns, old, forcedKill>>

CreateUnknown(d) ==
    /\ wstate[d] = "fresh"
    /\ \E b \in BOOLEAN : exists' = [exists EXCEPT ![d] = b]
    /\ wstate' = [wstate EXCEPT ![d] = "unconfirmed"]
    /\ UNCHANGED <<keep, conns, old, forcedKill>>

Connect(d) ==
    /\ wstate[d] = "ready" /\ keep[d] = "pending" /\ exists[d]
    /\ conns[d] < MaxConns
    /\ conns' = [conns EXCEPT ![d] = conns[d] + 1]
    /\ UNCHANGED <<exists, wstate, keep, old, forcedKill>>

Disconnect(d) ==
    /\ conns[d] > 0
    /\ conns' = [conns EXCEPT ![d] = conns[d] - 1]
    /\ UNCHANGED <<exists, wstate, keep, old, forcedKill>>

Retain(d) ==
    /\ wstate[d] = "ready" /\ keep[d] = "pending"
    /\ keep' = [keep EXCEPT ![d] = "retained"]
    /\ wstate' = [wstate EXCEPT ![d] = "finished"]
    /\ UNCHANGED <<exists, conns, old, forcedKill>>

Release(d) ==
    /\ wstate[d] = "ready" /\ keep[d] = "pending"
    /\ keep' = [keep EXCEPT ![d] = "released"]
    /\ wstate' = [wstate EXCEPT ![d] = "removing"]
    /\ UNCHANGED <<exists, conns, old, forcedKill>>

Remove(d) ==
    /\ wstate[d] = "removing"
    /\ exists' = [exists EXCEPT ![d] = FALSE]
    /\ conns' = [conns EXCEPT ![d] = 0]
    /\ wstate' = [wstate EXCEPT ![d] = "finished"]
    /\ UNCHANGED <<keep, old, forcedKill>>

Prune(d) ==
    /\ exists[d] /\ old[d]
    /\ (conns[d] = 0 \/ PRUNE_FORCE)
    /\ exists' = [exists EXCEPT ![d] = FALSE]
    /\ forcedKill' = (forcedKill \/ (conns[d] > 0))
    /\ conns' = [conns EXCEPT ![d] = 0]
    /\ UNCHANGED <<wstate, keep, old>>

Terminated ==
    /\ \A d \in Names : wstate[d] \in {"finished", "rejected", "unconfirmed"}
    /\ UNCHANGED vars

Next ==
    \/ \E d \in Names :
        CreateOk(d) \/ CreateRejected(d) \/ CreateUnknown(d) \/ Connect(d)
        \/ Disconnect(d) \/ Retain(d) \/ Release(d) \/ Remove(d) \/ Prune(d)
    \/ Terminated

Spec == Init /\ [][Next]_vars /\ \A d \in Names : WF_vars(Remove(d))

ConnsOnlyWhileExists == \A d \in Names : conns[d] > 0 => exists[d]
NoPruneKillsConnected == ~forcedKill

ReleasedIsRemoved == \A d \in Names : (keep[d] = "released") ~> (wstate[d] = "finished")
====
