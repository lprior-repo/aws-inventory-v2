--------------------------- MODULE SweepSession ---------------------------
EXTENDS FiniteSets, Naturals

CONSTANTS Backend, EnforceSeedGuard
ASSUME Backend \in {"pg", "memory"} /\ EnforceSeedGuard \in BOOLEAN

Actors == {"a", "b"}
Ids == Actors \cup {"old"}
NoId == "none"
Modes == {"Fresh", "IfPresent", "Required"}
RowStates == {"absent", "pending", "live", "expired", "terminal"}
PendingStates == {"pending", "live", "expired"}
Stages == {"Select", "Resume", "Manifest", "Seed", "Drain", "Done", "Rejected"}
Results == {"none", "missing", "active-conflict", "missing-manifest",
            "live-lease", "memory-no-resume", "interrupted"}
EmptyActor == [id |-> NoId, phase |-> "Select", why |-> "none", resumed |-> FALSE]

VARIABLES row, manifest, slot, session, mode, checkpoint
vars == <<row, manifest, slot, session, mode, checkpoint>>

Active == {id \in Ids : row[id] \in PendingStates}
TerminalSession(a) == session[a].phase \in {"Done", "Rejected"}
Init ==
    /\ mode \in [Actors -> Modes]
    /\ session = [a \in Actors |-> EmptyActor]
    /\ row \in [Ids -> RowStates]
    /\ \A a \in Actors : row[a] = "absent"
    /\ manifest \in {{}, {"old"}}
    /\ (row["old"] = "absent") => manifest = {}
    /\ Backend = "memory" => (row["old"] # "absent" => "old" \in manifest)
    /\ slot = IF Backend = "memory" /\ "old" \in manifest THEN "old" ELSE NoId
    /\ checkpoint = [id \in Ids |-> IF row[id] \in {"pending","live","expired"} THEN "saved" ELSE "zero"]

Reject(a, reason) ==
    /\ session' = [session EXCEPT ![a].phase = "Rejected", ![a].why = reason]
    /\ UNCHANGED <<row, manifest, slot, mode, checkpoint>>

\* fleet.rs:59-73, execution.rs:404-418. Mode chooses an ID, not a queue.
Select(a) ==
    /\ session[a].phase = "Select"
    /\ IF mode[a] = "Fresh" \/ (mode[a] = "IfPresent" /\ Active = {})
          THEN /\ session' = [session EXCEPT ![a].id = a, ![a].phase = "Manifest"]
               /\ UNCHANGED <<row, manifest, slot, mode, checkpoint>>
          ELSE IF Active = {}
            THEN Reject(a, "missing")
            ELSE \E id \in Active :
                 /\ session' = [session EXCEPT ![a].id = id, ![a].phase = "Resume"]
                 /\ UNCHANGED <<row, manifest, slot, mode, checkpoint>>

\* PG work/resume.rs:21-37: scope reset is atomic and preserves token bytes.
\* A sweep that drained after discovery can pass inactive manifest validation.
Resume(a) ==
    LET id == session[a].id IN
    /\ session[a].phase = "Resume"
    /\ IF Backend = "memory" THEN Reject(a, "memory-no-resume")
       ELSE IF id \in Active /\ id \notin manifest THEN Reject(a, "missing-manifest")
       ELSE IF row[id] = "live" THEN Reject(a, "live-lease")
       ELSE /\ row' = IF row[id] = "expired" THEN [row EXCEPT ![id] = "pending"] ELSE row
            /\ session' = [session EXCEPT ![a].phase = "Manifest", ![a].resumed = TRUE]
            /\ UNCHANGED <<manifest, slot, mode, checkpoint>>

\* PG work/manifest.rs:22-31: commits identity independently, not queue rows.
\* In-memory holds its one manifest slot even after its queue drains.
Publish(a) ==
    LET id == session[a].id IN
    /\ session[a].phase = "Manifest"
    /\ IF Backend = "memory" /\ slot \notin {NoId, id}
          THEN Reject(a, "active-conflict")
          ELSE /\ manifest' = manifest \cup {id}
               /\ slot' = IF Backend = "memory" THEN id ELSE slot
               /\ session' = [session EXCEPT ![a].phase = "Seed"]
               /\ UNCHANGED <<row, mode, checkpoint>>

\* PG work.rs:23-48 and work/seed.rs:40-54. A nonempty batch checks the
\* expected sweep under the queue lock even if all roots are excluded or duplicates.
\* Root identity fixed per ID; duplicates never overwrite token or state.
Seed(a, shape) ==
    LET id == session[a].id IN
    /\ session[a].phase = "Seed"
    /\ IF shape # "empty" /\ Backend = "pg" /\ EnforceSeedGuard
          /\ (Active \ {id}) # {}
       THEN Reject(a, "active-conflict")
       ELSE
        /\ row' = IF shape = "empty" \/ row[id] # "absent" THEN row
                   ELSE [row EXCEPT ![id] = IF shape = "excluded" THEN "terminal" ELSE "pending"]
        /\ session' = [session EXCEPT ![a].phase = "Drain"]
        /\ UNCHANGED <<manifest, slot, mode, checkpoint>>

\* Existing work may become leased/expire or finish while the handshake is in flight.
Claim(id) ==
    /\ row[id] = "pending"
    /\ row' = [row EXCEPT ![id] = "live"]
    /\ UNCHANGED <<manifest, slot, session, mode, checkpoint>>
Expire(id) ==
    /\ row[id] = "live"
    /\ row' = [row EXCEPT ![id] = "expired"]
    /\ UNCHANGED <<manifest, slot, session, mode, checkpoint>>
ExistingDrain(id) ==
    /\ id \in Active
    /\ row' = [row EXCEPT ![id] = "terminal"]
    /\ checkpoint' \in {checkpoint, [checkpoint EXCEPT ![id] = "zero"]}
    /\ UNCHANGED <<manifest, slot, session, mode>>

Finish(a) ==
    /\ session[a].phase = "Drain"
    /\ session[a].id \notin Active
    /\ session' = [session EXCEPT ![a].phase = "Done"]
    /\ UNCHANGED <<row, manifest, slot, mode, checkpoint>>

\* Abstract error/cancellation boundaries; no claim about commit acknowledgement.
Interrupt(a) ==
    /\ ~TerminalSession(a)
    /\ Reject(a, "interrupted")

Next ==
    \/ \E a \in Actors :
       Select(a) \/ Resume(a) \/ Publish(a)
       \/ (\E shape \in {"empty","excluded","runnable"} : Seed(a, shape))
       \/ Finish(a) \/ Interrupt(a)
    \/ \E id \in Ids : Claim(id) \/ Expire(id) \/ ExistingDrain(id)

TypeOK ==
    /\ row \in [Ids -> RowStates] /\ manifest \subseteq Ids
    /\ slot \in Ids \cup {NoId} /\ mode \in [Actors -> Modes]
    /\ checkpoint \in [Ids -> {"zero","saved"}]
    /\ session \in [Actors -> [id: Ids \cup {NoId}, phase: Stages, why: Results, resumed: BOOLEAN]]

AtMostOneActive == Cardinality(Active) <= 1
AcceptedRowsHaveManifest ==
    \A a \in Actors : row[a] # "absent" => a \in manifest
DrainAdmission ==
    \A a \in Actors : session[a].phase \in {"Seed","Drain","Done"} => session[a].id \in manifest
RequiredDoesNotCreate ==
    \A a \in Actors : mode[a] = "Required" /\ session[a].id # NoId
                        => session[a].id # a /\ a \notin manifest
MemoryDoesNotResume ==
    Backend = "memory" => \A a \in Actors : ~session[a].resumed
MemoryOnlyOneManifest == Backend = "memory" => Cardinality(manifest) <= 1
TerminalRootNotReopened ==
    [] [\A id \in Ids : row[id] = "terminal" => row'[id] = "terminal"]_vars
ResumeCheckpointPreserved ==
    [] [\A id \in Ids : (row[id] = "expired" /\ row'[id] = "pending")
                            => checkpoint'[id] = checkpoint[id]]_vars

(* Reachability probes: when checked as invariants, each must fail. *)
NoManifestOnlyConflict ==
    ~\E a \in Actors : session[a].why = "active-conflict"
                      /\ session[a].id \in manifest /\ row[session[a].id] = "absent"
                      /\ "old" \in Active
NoLiveRefusal == ~\E a \in Actors : session[a].why = "live-lease"
NoLegacyRefusal == ~\E a \in Actors : session[a].why = "missing-manifest"
NoMemoryResumeRefusal == ~\E a \in Actors : session[a].why = "memory-no-resume"

=============================================================================
