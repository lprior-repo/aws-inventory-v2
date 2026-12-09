--------------------------- MODULE OverlayPublication ---------------------------
(* Diagnostic output of overlay generate --write. This is not the runtime catalog
   or in-memory compile path. Version numbers stand for complete per-file bytes.
   Two selected files, one stale file, one report. One cooperating writer,
   observational reads may occur between operations. *)
EXTENDS Naturals, FiniteSets

CONSTANT Mode
ASSUME Mode \in {"ordinary", "retry", "abandonedTemp", "atomicProposal"}

Files == {"a", "b", "stale", "report"}
Order(p) == CASE p = 1 -> "a" [] p = 2 -> "b"
                  [] p = 3 -> "stale" [] OTHER -> "report"
Old == [f \in Files |-> 0]
Wanted == [f \in Files |-> IF f = "stale" THEN 2 ELSE 1]
\* 2 for stale = absent; only the selected-file/report locks are modeled.
CanLock(f) == f \in {"a", "b", "report"}
Phases == {"new", "ready", "locked", "failed", "crashed", "done"}

VARIABLES disk, snapshot, phase, pos, temp, faults
vars == <<disk, snapshot, phase, pos, temp, faults>>

Init == /\ disk = Old /\ snapshot = Old /\ phase = "new" /\ pos = 1
        /\ temp = {} /\ faults = 0

\* generate.rs:32-37 reads a snapshot before generating output.
\* Represent a completed snapshot of a quiet starting/restarting writer.
Start == /\ phase \in {"new", "failed"} /\ phase' = "ready"
         /\ snapshot' = disk /\ pos' = 1
         /\ UNCHANGED <<disk, temp, faults>>

\* Per-file helper acquires a fresh .tmp marker, not a set-wide lock.
Begin == /\ phase = "ready" /\ pos \in 1..4 /\ CanLock(Order(pos))
         /\ Order(pos) \notin temp
         /\ temp' = temp \cup {Order(pos)} /\ phase' = "locked"
         /\ UNCHANGED <<disk, snapshot, pos, faults>>

\* Existing marker maps to WriteInProgress. In the no-crash runs markers
\* are released on every ordinary exit.
TempBusy == /\ phase = "ready" /\ pos \in 1..4 /\ CanLock(Order(pos))
            /\ Order(pos) \in temp /\ phase' = "failed"
            /\ UNCHANGED <<disk, snapshot, pos, temp, faults>>

\* Helper compares snapshot then atomically renames or leaves identical bytes.
\* Abstract an ordinary successful per-file operation; no independent writer.
WriteOne == /\ phase = "locked" /\ pos \in 1..4
            /\ LET f == Order(pos)
               IN /\ disk[f] = snapshot[f]
                  /\ disk' = [disk EXCEPT ![f] = Wanted[f]]
                  /\ temp' = temp \ {f}
            /\ phase' = IF pos = 4 THEN "done" ELSE "ready"
            /\ pos' = pos + 1
            /\ UNCHANGED <<snapshot, faults>>

\* Stale comparison/unlink is one quiet step here, not a claim of locking.
RemoveStale == /\ phase = "ready" /\ pos = 3
               /\ disk["stale"] = snapshot["stale"]
               /\ disk' = [disk EXCEPT !["stale"] = Wanted["stale"]]
               /\ pos' = 4
               /\ UNCHANGED <<snapshot, phase, temp, faults>>

\* Ordinary error between file operations leaves completed renames in place.
\* Model at most one such interruption, with no marker left behind.
Interrupt == /\ Mode = "retry" /\ phase = "ready" /\ pos \in 2..4 /\ faults = 0
             /\ phase' = "failed" /\ faults' = 1
             /\ UNCHANGED <<disk, snapshot, pos, temp>>

\* Abrupt process exit need not execute finish_publication. A later invocation
\* may re-read output bytes yet find the abandoned marker when starting a file.
Abrupt == /\ Mode = "abandonedTemp" /\ phase = "locked" /\ faults = 0
          /\ phase' = "crashed" /\ faults' = 1
          /\ UNCHANGED <<disk, snapshot, pos, temp>>
Restart == /\ phase = "crashed" /\ phase' = "failed"
           /\ UNCHANGED <<disk, snapshot, pos, temp, faults>>

\* Specification of an alternative single linearization point (e.g. immutable
\* artifact set + selected generation). No implementation is asserted.
AtomicStage == /\ Mode = "atomicProposal" /\ phase = "ready" /\ pos \in 1..4
               /\ pos' = pos + 1
               /\ UNCHANGED <<disk, snapshot, phase, temp, faults>>
AtomicPublish == /\ Mode = "atomicProposal" /\ phase = "ready" /\ pos = 5
                 /\ disk' = Wanted /\ phase' = "done"
                 /\ UNCHANGED <<snapshot, pos, temp, faults>>

Move == Start \/ (Mode # "atomicProposal" /\
                    (Begin \/ TempBusy \/ WriteOne \/ RemoveStale \/
                     Interrupt \/ Abrupt \/ Restart)) \/
        AtomicStage \/ AtomicPublish
Spec == Init /\ [][Move]_vars /\ WF_vars(Move)

TypeOK == /\ disk \in [Files -> 0..2] /\ snapshot \in [Files -> 0..2]
          /\ phase \in Phases /\ pos \in 1..5 /\ temp \subseteq Files
          /\ Cardinality(temp) <= 1 + faults /\ faults \in 0..1
ReportLast == disk["report"] = Wanted["report"] => disk = Wanted
SuccessComplete == phase = "done" => disk = Wanted
ArtifactAlwaysCoherent == disk = Old \/ disk = Wanted
NoAbandonedMarker == (phase \in {"crashed", "failed"}) => temp = {}
RecoveryProgress == <>(phase = "done")
CrashRecovers == (faults = 1) ~> (phase = "done")
=============================================================================
