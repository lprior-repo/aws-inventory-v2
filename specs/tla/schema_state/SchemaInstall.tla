------------------------------ MODULE SchemaInstall ------------------------------
\* Model of the inventory Postgres schema install / resume / publish protocol.
\* Source: crates/engine/src/inventory/postgres/schema.rs (plan, initialize,
\* create_fresh, populate, publish, initialize_shared), schema/kinds.rs
\* (create_batch, lock), schema/extensions.rs (ensure and its steps), and the
\* open paths in postgres.rs / connection.rs.

EXTENDS Naturals, FiniteSets

CONSTANTS
    MaxCrashes,  \* crash budget per behaviour; keeps liveness meaningful
    Mode,        \* "same": all installers carry one catalog digest
                 \* "mismatch": installer "i2" carries a different digest
    Mutant       \* "none" | "PublishFirst" | "OverwriteDigest" (sanity mutants)

Installers == {"i1", "i2"}
Digests    == {"d1", "d2"}
\* A given binary always carries the same digest, so restarts reuse it.
Dig(i) == IF Mode = "mismatch" /\ i = "i2" THEN "d2" ELSE "d1"

\* Each batch commits atomically. Rust groups up to four 125-kind chunks
\* in one serial transaction or commits one per parallel transaction.
Batches  == {{"k1", "k2"}, {"k3"}}
Kinds    == UNION Batches

\* Extension steps (extensions.rs ensure, :69-105). Each is idempotent and
\* independently committed; a crash mid-step is modelled as the step not having
\* happened. On a fresh install the shared DDL (shared.rs TABLES) already creates
\* every index, so ensure is a no-op there; the steps matter for upgrades.
\*   legacy     :189-222   dispersed :172-187   cursor, edge :112-170
\*   tagsrc     :226-231
ExtSteps == {"legacy", "dispersed", "cursor", "edge", "tagsrc"}

Phases == {"idle", "fresh", "populate", "ext", "publish", "done", "refused"}

VARIABLES
    stored,     \* "none" (no namespace) or the digest committed with the shared DDL
    kinds,      \* set of kinds whose tables + kind_schemas rows are committed
    ext,        \* set of extension steps committed
    published,  \* schema_version row exists  (the Ready marker)
    phase,      \* [Installers -> Phases]: each installer's local progress
    crashes     \* crashes used so far

vars == <<stored, kinds, ext, published, phase, crashes>>

\* Decision made from the snapshot read at Read time (schema.rs:83-88).
\* state==Absent -> Fresh; Ready -> refused (schema.rs:43); Incomplete with a
\* matching digest -> Resume (schema.rs:44-45); otherwise refused (schema.rs:47-48).
PlanFor(i) ==
    IF stored = "none" THEN "fresh"
    ELSE IF published THEN "refused"
    ELSE IF stored = Dig(i) THEN "populate"
    ELSE "refused"

Init ==
    /\ stored = "none"
    /\ kinds = {}
    /\ ext = {}
    /\ published = FALSE
    /\ phase = [i \in Installers |-> "idle"]
    /\ crashes = 0

\* schema.rs:82-88 (state read + plan). The real snapshot is several separate
\* autocommit statements (state(): schema.rs:55-74; digest: schema.rs:85), so it
\* is not one atomic read. Modelled as one atomic read; the state only moves
\* Absent -> Incomplete -> Ready and the digest never changes, so the modelled
\* snapshot can only be stale, which is the TOCTOU window the model exposes.
Read(i) ==
    /\ phase[i] = "idle"
    /\ phase' = [phase EXCEPT ![i] = PlanFor(i)]
    /\ UNCHANGED <<stored, kinds, ext, published, crashes>>

\* schema.rs:125-145 initialize_shared acquires schema_init before rechecking
\* the namespace. A stale Fresh plan can join an initializer that committed the
\* same digest while it waited; a mismatched digest is refused. Digest and shared
\* schema are committed together. create_fresh remains strict.
\* Mutant "OverwriteDigest" overwrites a conflicting stored digest.
FreshCommit(i) ==
    /\ phase[i] = "fresh"
    /\ IF stored = "none" \/ Mutant = "OverwriteDigest"
       THEN /\ stored' = Dig(i)
            /\ phase' = [phase EXCEPT ![i] = "populate"]
       ELSE IF stored = Dig(i)
       THEN /\ stored' = stored
            /\ phase' = [phase EXCEPT ![i] = "populate"]
       ELSE /\ stored' = stored
            /\ phase' = [phase EXCEPT ![i] = "refused"]
    /\ UNCHANGED <<kinds, ext, published, crashes>>

\* schema/kinds.rs create_all and create_batch. The lane lock model in
\* SchemaLanes covers admission. Disjoint chunks may commit in either order.
\* Larger serial commits refine several abstract chunks without interleaving.
Populate(i) ==
    /\ phase[i] = "populate"
    /\ \E b \in Batches :
         /\ ~(b \subseteq kinds)
         /\ kinds' = kinds \cup b
    /\ UNCHANGED <<stored, ext, published, phase, crashes>>

\* All batches present: populate returns, then ensure_extensions runs
\* (schema.rs:110).
PopulateDone(i) ==
    /\ phase[i] = "populate"
    /\ kinds = Kinds
    /\ phase' = [phase EXCEPT ![i] = "ext"]
    /\ UNCHANGED <<stored, kinds, ext, published, crashes>>

\* extensions.rs:69-105 ensure: each missing step runs (legacy: :189-222 under
\* the kinds lock with a re-check; dispersed: :172-187 with NOWAIT SHARE lock;
\* cursor/edge: :112-170 concurrent index under a session advisory lock with
\* a re-check; tagsrc: :226-231 ADD COLUMN IF NOT EXISTS). The re-check means a
\* step that is already done is a no-op. A NOWAIT failure is an error return
\* from ensure, not a retry; it is not modelled here (see README).
ExtStep(i, s) ==
    /\ phase[i] = "ext"
    /\ s \notin ext
    /\ ext' = ext \cup {s}
    /\ UNCHANGED <<stored, kinds, published, phase, crashes>>

ExtDone(i) ==
    /\ phase[i] = "ext"
    /\ ext = ExtSteps
    /\ phase' = [phase EXCEPT ![i] = "publish"]
    /\ UNCHANGED <<stored, kinds, ext, published, crashes>>

\* schema.rs:114-123 publish: INSERT schema_version ... ON CONFLICT DO NOTHING,
\* so a second publisher is a no-op. This is the only Ready marker.
\* Mutant "PublishFirst" lets an installer publish straight from populate.
Publish(i) ==
    /\ \/ phase[i] = "publish"
       \/ (Mutant = "PublishFirst" /\ phase[i] = "populate")
    /\ published' = TRUE
    /\ phase' = [phase EXCEPT ![i] = "done"]
    /\ UNCHANGED <<stored, kinds, ext, crashes>>

\* Process death at any non-terminal point. Every committed step survives;
\* the in-flight step is lost (transactions are atomic, see kinds.rs:54-55).
Crash(i) ==
    /\ phase[i] \in {"fresh", "populate", "ext", "publish"}
    /\ crashes < MaxCrashes
    /\ phase' = [phase EXCEPT ![i] = "idle"]
    /\ crashes' = crashes + 1
    /\ UNCHANGED <<stored, kinds, ext, published>>

Progress(i) ==
    \/ Read(i)
    \/ FreshCommit(i)
    \/ Populate(i)
    \/ PopulateDone(i)
    \/ (\E s \in ExtSteps : ExtStep(i, s))
    \/ ExtDone(i)
    \/ Publish(i)

Next == \E i \in Installers : Progress(i) \/ Crash(i)

\* Weak fairness on progress only. Crashes are bounded by MaxCrashes, so this
\* is not defeated by crash loops.
Spec == Init /\ [][Next]_vars /\ \A i \in Installers : WF_vars(Progress(i))

-----------------------------------------------------------------------------

TypeOK ==
    /\ stored \in Digests \cup {"none"}
    /\ kinds \subseteq Kinds
    /\ ext \subseteq ExtSteps
    /\ published \in BOOLEAN
    /\ phase \in [Installers -> Phases]
    /\ crashes \in 0..MaxCrashes

\* A batch is either fully present or fully absent (kinds.rs:54-55).
BatchAtomic == \A b \in Batches : (b \cap kinds # {}) => b \subseteq kinds

\* Ready (schema_version present) implies the namespace, the digest row, every
\* kind table and every extension step are present. Otherwise the open paths
\* could serve a partial schema (postgres.rs:43-59, connection.rs:39-59).
ReadyComplete ==
    published => (stored \in Digests /\ kinds = Kinds /\ ext = ExtSteps)

\* Anyone who finished installed the digest that is actually stored: no
\* installer completes against a different catalog than the one recorded.
DigestMatch ==
    \A i \in Installers : phase[i] = "done" => (published /\ stored = Dig(i))

\* Temporal (action) property: once a digest is recorded it never changes.
\* A mismatched or stale installer must refuse, not overwrite.
NoOverwrite == [][stored # "none" => stored' = stored]_vars

\* Liveness: with bounded crashes and weak fairness, the schema eventually
\* becomes Ready. (A permanently refused installer is not a violation.)
EventuallyPublished == <>published

=============================================================================
