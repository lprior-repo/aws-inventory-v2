------------------------ MODULE OverlayCooperatingWriters ------------------------
EXTENDS Naturals
Writers == {1,2}
Files == {"a","b","stale","report"}
Path(i) == CASE i = 1 -> "a" [] i = 2 -> "b" [] i = 3 -> "stale" [] OTHER -> "report"

VARIABLES disk, marker, pc, phase, snap
vars == <<disk, marker, pc, phase, snap>>
Init == /\ disk = [f \in Files |-> FALSE] /\ marker = [f \in Files |-> 0]
        /\ pc = [w \in Writers |-> 1] /\ phase = [w \in Writers |-> "start"]
        /\ snap = [w \in Writers |-> disk]

Start(w) == /\ phase[w] = "start"
            /\ phase' = [phase EXCEPT ![w] = "ready"]
            /\ snap' = [snap EXCEPT ![w] = disk]
            /\ UNCHANGED <<disk, marker, pc>>

Advance(w, f) ==
    LET same == disk[f] = snap[w][f]
    IN /\ disk' = IF same THEN [disk EXCEPT ![f] = TRUE] ELSE disk
       /\ pc' = IF same THEN [pc EXCEPT ![w] = @ + 1] ELSE pc
       /\ phase' = [phase EXCEPT ![w] =
                 IF ~same THEN "failed" ELSE IF pc[w] = 4 THEN "done" ELSE "ready"]
       /\ UNCHANGED snap

Step(w) ==
    LET f == Path(pc[w])
    IN \/ /\ phase[w] = "ready" /\ f = "stale"
          /\ Advance(w, f) /\ UNCHANGED marker
       \/ /\ phase[w] = "ready" /\ f # "stale" /\ marker[f] = 0
          /\ marker' = [marker EXCEPT ![f] = w]
          /\ phase' = [phase EXCEPT ![w] = "locked"]
          /\ UNCHANGED <<disk, pc, snap>>
       \/ /\ phase[w] = "ready" /\ f # "stale" /\ marker[f] # 0
          /\ phase' = [phase EXCEPT ![w] = "failed"]
          /\ UNCHANGED <<disk, marker, pc, snap>>
       \/ /\ phase[w] = "locked" /\ marker[f] = w
          /\ Advance(w, f)
          /\ marker' = [marker EXCEPT ![f] = 0]

Turn(w) == Start(w) \/ Step(w)
Next == \E w \in Writers : Turn(w)
Spec == Init /\ [][Next]_vars /\ \A w \in Writers : WF_vars(Turn(w))

AllPublished == \A f \in Files : disk[f]
MarkerOwner == \A f \in Files :
    marker[f] # 0 => (phase[marker[f]] = "locked" /\ Path(pc[marker[f]]) = f)
ReportLast == disk["report"] => AllPublished
SuccessComplete == (\E w \in Writers : phase[w] = "done") => AllPublished
AtLeastOneCompletes == <>(\E w \in Writers : phase[w] = "done")
=============================================================================
