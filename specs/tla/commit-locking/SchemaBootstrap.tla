---- MODULE SchemaBootstrap ----
\* Concurrent initializers of the inventory schema.
\* Source (crates/engine/src/inventory/postgres/):
\*   postgres.rs:49-72     is_ready: schema::state; Ready -> open, else None
\*   postgres.rs:75-90     create: schema::initialize (the caller that saw None)
\*   schema.rs:36-53       plan(state, stored digest, expected) decision table
\*   schema.rs:56-80       state(): namespace? -> metadata table? -> schema_version row?
\*   schema.rs:82-92       initialize: state, digest read, plan, initialize_shared, populate
\*   schema.rs:94-100      create_fresh: state must be Absent
\*   schema.rs:107-124     initialize_shared: CREATE SCHEMA + shared tables + registry,
\*                         ONE transaction, no advisory lock
\*   schema.rs:126-134     populate: create_batch per chunk, ensure_extensions, publish
\*   schema.rs:140-146     publish: advisory xact lock; INSERT schema_version ON CONFLICT DO NOTHING
\*   schema/kinds.rs:56-90 create_batch: advisory xact lock, present filter, CREATE per missing kind
\* Modeling notes:
\*   - state() is three SELECTs in the Rust code. Each is monotone (Absent -> Incomplete
\*     -> Ready), and the namespace, metadata and schema_version rows only become visible
\*     at the commit of initialize_shared / publish. The model reads the whole state in
\*     one atomic step, which is an over-approximation only if a non-monotone interleaving
\*     exists; none does (see README).
\*   - CREATE SCHEMA when the namespace is already committed fails (fail-closed). When the
\*     namespace is uncommitted, the second creator blocks on the catalog unique index and
\*     then fails once the first commits. Both are modeled as the "failed" outcome.
\*   - A create_batch chunk is one atomic transaction under the advisory lock.
\*   - A crash drops process-local state; committed DB effects persist.
\*   - ensure_extensions is idempotent; one action.
\*   - Termination is explicit stuttering (Quiescent), so CHECK_DEADLOCK stays TRUE.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Procs,        \* e.g. {"p1","p2","p3"}
          Odd,          \* subset of Procs whose compiled registry digest differs ("d2")
          NB,           \* number of create_batch chunks (real: ceil(schemas/200))
          CRASH,        \* TRUE enables process crashes (safety-only config)
          CHECK_FRESH,  \* TRUE: real behavior, second CREATE SCHEMA fails
                        \* FALSE: witness only, second creation overwrites catalog
          PUBLISH_EARLY \* TRUE: witness only, publish before populate completes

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
    created,   \* BOOLEAN: namespace + shared tables + registry committed
    digest,    \* stored catalog_digest (NONE until created)
    done,      \* SUBSET Batches: create_batch chunks committed
    extDone,   \* BOOLEAN: ensure_extensions committed
    ready,     \* BOOLEAN: schema_version row committed
    pc,        \* [Procs -> PCs]
    snap,      \* [Procs -> Snaps \cup {NONE}]: state() result seen by Read
    bi         \* [Procs -> 1..NB+1]: next batch index of the populate loop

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

\* postgres.rs:49 / schema.rs:82: state() then, for Incomplete, the stored digest.
\* plan(): Absent -> fresh; Ready -> error; Incomplete + equal digest -> resume;
\* Incomplete + other digest -> CatalogMismatch; Incomplete + no digest -> error.
Read(p) ==
    /\ pc[p] = "start"
    /\ snap' = [snap EXCEPT ![p] = DbState]
    /\ pc' = [pc EXCEPT ![p] =
          CASE DbState = "Absent"   -> "fresh"
            [] DbState = "Ready"    -> "failed"
            [] digest = Expected[p] -> "resume"
            [] TRUE                 -> "failed"]
    /\ UNCHANGED <<created, digest, done, extDone, ready, bi>>

\* schema.rs:107-124 initialize_shared: one transaction.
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

\* schema/kinds.rs:56-90 create_batch: advisory xact lock, present filter, CREATE
\* missing kinds, COMMIT. Re-running a committed chunk is a no-op.
Pop(p) ==
    /\ pc[p] = "pop" /\ bi[p] <= NB
    /\ done' = done \cup {bi[p]}
    /\ bi' = [bi EXCEPT ![p] = @ + 1]
    /\ pc' = [pc EXCEPT ![p] = IF bi[p] = NB THEN "ext" ELSE "pop"]
    /\ UNCHANGED <<created, digest, extDone, ready, snap>>

\* schema.rs:132 ensure_extensions: idempotent.
Ext(p) ==
    /\ pc[p] = "ext"
    /\ extDone' = TRUE
    /\ pc' = [pc EXCEPT ![p] = "publish"]
    /\ UNCHANGED <<created, digest, done, ready, snap, bi>>

\* schema.rs:140 publish: ON CONFLICT DO NOTHING under the advisory lock.
Publish(p) ==
    /\ pc[p] = "publish"
    /\ ready' = TRUE
    /\ pc' = [pc EXCEPT ![p] = "done"]
    /\ UNCHANGED <<created, digest, done, extDone, snap, bi>>

\* Witness only: publish while populate is still running.
PublishEarly(p) ==
    /\ PUBLISH_EARLY /\ pc[p] = "pop"
    /\ ready' = TRUE
    /\ pc' = [pc EXCEPT ![p] = "done"]
    /\ UNCHANGED <<created, digest, done, extDone, snap, bi>>

\* A crash drops local state; committed effects stay.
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

\* A published schema has every chunk, the extensions, and the registry.
ReadyComplete == ready => (created /\ done = Batches /\ extDone)

\* A process past its plan only works on the digest that is stored.
DigestAgreement ==
    \A p \in Procs : pc[p] \in {"pop", "ext", "publish", "done"} => digest = Expected[p]

\* Success is reported only after publish.
DoneImpliesReady == \A p \in Procs : pc[p] = "done" => ready

\* Once published the schema stays published.
ReadyStable == [][ready => ready']_vars

\* Liveness (CRASH = FALSE, fair): every initializer terminates, published or failed closed.
Terminates == \A p \in Procs : (pc[p] = "start") ~> (pc[p] \in {"done", "failed"})

\* Liveness (CRASH = FALSE, fair): a populate that starts reaches a published schema.
Published == (\E p \in Procs : pc[p] = "pop") ~> ready

====
