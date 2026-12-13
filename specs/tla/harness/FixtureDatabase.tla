---- MODULE FixtureDatabase ----
(* Refines crates/harness/src/postgres/worker.rs (run: create -> Created /
   NotCreated / Unconfirmed; keep.recv() Ok -> retain, Err -> remove),
   creation.rs (CREATE DATABASE; remove = drop_database),
   database.rs (drop_database = DROP DATABASE IF EXISTS .. WITH (FORCE)),
   prune.rs (prune drops inv_t_ DBs older than the age threshold).
   PRUNE_FORCE = TRUE models the original prune (FORCE drop, kills backends);
   PRUNE_FORCE = FALSE models the fixed prune (plain DROP; SQLSTATE 55006 ->
   skip, so a DB with a live backend is never dropped). *)
EXTENDS Naturals

CONSTANTS Names,      \* fixture database names
          MaxConns,   \* max concurrent backends per database
          PRUNE_FORCE \* TRUE: original FORCE prune; FALSE: fixed prune

ASSUME MaxConns \in Nat \ {0}
ASSUME PRUNE_FORCE \in BOOLEAN

WVals == {"fresh", "ready", "rejected", "unconfirmed", "removing", "finished"}
KVals == {"pending", "retained", "released"}

VARIABLES exists,     \* catalog: database present on the server
          wstate,     \* owner worker phase
          keep,       \* keep channel: pending, retained (send), released (sender dropped)
          conns,      \* live backends connected to the database
          old,        \* creation age exceeds the prune threshold (fixed per name)
          forcedKill  \* history: prune terminated a DB that had live backends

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

(* One CREATE DATABASE statement; the client classifies its outcome. *)
CreateOk(d) ==
    /\ wstate[d] = "fresh"
    /\ exists' = [exists EXCEPT ![d] = TRUE]
    /\ wstate' = [wstate EXCEPT ![d] = "ready"]
    /\ UNCHANGED <<keep, conns, old, forcedKill>>

CreateRejected(d) ==
    /\ wstate[d] = "fresh"
    /\ wstate' = [wstate EXCEPT ![d] = "rejected"]
    /\ UNCHANGED <<exists, keep, conns, old, forcedKill>>

(* Connection lost / timeout: the server may or may not have created the DB;
   the worker does not attempt cleanup (Unconfirmed branch). *)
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

(* keep() sends (); keep.recv() is Ok and the worker exits without removal. *)
Retain(d) ==
    /\ wstate[d] = "ready" /\ keep[d] = "pending"
    /\ keep' = [keep EXCEPT ![d] = "retained"]
    /\ wstate' = [wstate EXCEPT ![d] = "finished"]
    /\ UNCHANGED <<exists, conns, old, forcedKill>>

(* Sender dropped: keep.recv() is Err, the worker moves to remove. *)
Release(d) ==
    /\ wstate[d] = "ready" /\ keep[d] = "pending"
    /\ keep' = [keep EXCEPT ![d] = "released"]
    /\ wstate' = [wstate EXCEPT ![d] = "removing"]
    /\ UNCHANGED <<exists, conns, old, forcedKill>>

(* Worker remove: DROP ... WITH (FORCE). Owner-initiated, ends the owning test. *)
Remove(d) ==
    /\ wstate[d] = "removing"
    /\ exists' = [exists EXCEPT ![d] = FALSE]
    /\ conns' = [conns EXCEPT ![d] = 0]
    /\ wstate' = [wstate EXCEPT ![d] = "finished"]
    /\ UNCHANGED <<keep, old, forcedKill>>

(* prune of an aged database. Fixed: refuses when backends exist. *)
Prune(d) ==
    /\ exists[d] /\ old[d]
    /\ (conns[d] = 0 \/ PRUNE_FORCE)
    /\ exists' = [exists EXCEPT ![d] = FALSE]
    /\ forcedKill' = (forcedKill \/ (conns[d] > 0))
    /\ conns' = [conns EXCEPT ![d] = 0]
    /\ UNCHANGED <<wstate, keep, old>>

(* Every owner reached a terminal phase: the model stutters (no deadlock). *)
Terminated ==
    /\ \A d \in Names : wstate[d] \in {"finished", "rejected", "unconfirmed"}
    /\ UNCHANGED vars

Next ==
    \/ \E d \in Names :
        CreateOk(d) \/ CreateRejected(d) \/ CreateUnknown(d) \/ Connect(d)
        \/ Disconnect(d) \/ Retain(d) \/ Release(d) \/ Remove(d) \/ Prune(d)
    \/ Terminated

Spec == Init /\ [][Next]_vars /\ \A d \in Names : WF_vars(Remove(d))

\* Safety
ConnsOnlyWhileExists == \A d \in Names : conns[d] > 0 => exists[d]
NoPruneKillsConnected == ~forcedKill

\* Liveness: a released database is eventually removed.
ReleasedIsRemoved == \A d \in Names : (keep[d] = "released") ~> (wstate[d] = "finished")
====
