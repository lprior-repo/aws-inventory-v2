--------------------------- MODULE OverlayPublication ---------------------------
EXTENDS Naturals, FiniteSets

CONSTANT Mode
ASSUME Mode \in {"ordinary", "retry", "abandonedTemp", "atomicProposal"}

Files == {"a", "b", "stale", "report"}
Order(p) == CASE p = 1 -> "a" [] p = 2 -> "b"
                  [] p = 3 -> "stale" [] OTHER -> "report"
Old == [f \in Files |-> 0]
Wanted == [f \in Files |-> IF f = "stale" THEN 2 ELSE 1]
CanLock(f) == f \in {"a", "b", "report"}
Phases == {"new", "ready", "locked", "failed", "crashed", "done"}

VARIABLES disk, snapshot, phase, pos, temp, faults
vars == <<disk, snapshot, phase, pos, temp, faults>>

Init == /\ disk = Old /\ snapshot = Old /\ phase = "new" /\ pos = 1
        /\ temp = {} /\ faults = 0

Start == /\ phase \in {"new", "failed"} /\ phase' = "ready"
         /\ snapshot' = disk /\ pos' = 1
         /\ UNCHANGED <<disk, temp, faults>>

Begin == /\ phase = "ready" /\ pos \in 1..4 /\ CanLock(Order(pos))
         /\ Order(pos) \notin temp
         /\ temp' = temp \cup {Order(pos)} /\ phase' = "locked"
         /\ UNCHANGED <<disk, snapshot, pos, faults>>

TempBusy == /\ phase = "ready" /\ pos \in 1..4 /\ CanLock(Order(pos))
            /\ Order(pos) \in temp /\ phase' = "failed"
            /\ UNCHANGED <<disk, snapshot, pos, temp, faults>>

WriteOne == /\ phase = "locked" /\ pos \in 1..4
            /\ LET f == Order(pos)
               IN /\ disk[f] = snapshot[f]
                  /\ disk' = [disk EXCEPT ![f] = Wanted[f]]
                  /\ temp' = temp \ {f}
            /\ phase' = IF pos = 4 THEN "done" ELSE "ready"
            /\ pos' = pos + 1
            /\ UNCHANGED <<snapshot, faults>>

RemoveStale == /\ phase = "ready" /\ pos = 3
               /\ disk["stale"] = snapshot["stale"]
               /\ disk' = [disk EXCEPT !["stale"] = Wanted["stale"]]
               /\ pos' = 4
               /\ UNCHANGED <<snapshot, phase, temp, faults>>

Interrupt == /\ Mode = "retry" /\ phase = "ready" /\ pos \in 2..4 /\ faults = 0
             /\ phase' = "failed" /\ faults' = 1
             /\ UNCHANGED <<disk, snapshot, pos, temp>>

Abrupt == /\ Mode = "abandonedTemp" /\ phase = "locked" /\ faults = 0
          /\ phase' = "crashed" /\ faults' = 1
          /\ UNCHANGED <<disk, snapshot, pos, temp>>
Restart == /\ phase = "crashed" /\ phase' = "failed"
           /\ UNCHANGED <<disk, snapshot, pos, temp, faults>>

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
