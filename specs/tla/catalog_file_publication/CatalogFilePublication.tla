----------------------- MODULE CatalogFilePublication -----------------------
EXTENDS TLC

CONSTANT AllowStaleRename
Writers == {"A", "B"}
Contents == {"Missing", "Initial"} \cup Writers
Phases == {"Start", "Sampled", "Locked", "Changed", "Unchanged", "Written",
           "Published", "Done", "Busy", "Failed", "CleanupFailed", "Crashed"}
OwnedPhases == {"Locked", "Changed", "Unchanged", "Written"}
VARIABLES phase, snapshot, destination, temporary, validAtRename
vars == <<phase, snapshot, destination, temporary, validAtRename>>

Init ==
    /\ phase = [w \in Writers |-> "Start"]
    /\ snapshot = [w \in Writers |-> "Missing"]
    /\ destination \in Contents
    /\ temporary = "Free"
    /\ validAtRename = TRUE

Sample(w) ==
    /\ phase[w] = "Start"
    /\ phase' = [phase EXCEPT ![w] = "Sampled"]
    /\ snapshot' = [snapshot EXCEPT ![w] = destination]
    /\ UNCHANGED <<destination, temporary, validAtRename>>

Acquire(w) ==
    /\ phase[w] = "Sampled"
    /\ temporary = "Free"
    /\ phase' = [phase EXCEPT ![w] = "Locked"]
    /\ temporary' = w
    /\ UNCHANGED <<snapshot, destination, validAtRename>>

Busy(w) ==
    /\ phase[w] = "Sampled"
    /\ temporary # "Free"
    /\ phase' = [phase EXCEPT ![w] = "Busy"]
    /\ UNCHANGED <<snapshot, destination, temporary, validAtRename>>

Compare(w) ==
    /\ phase[w] = "Locked"
    /\ phase' = [phase EXCEPT ![w] =
           IF snapshot[w] # destination /\ ~AllowStaleRename THEN "Changed"
           ELSE IF snapshot[w] = w THEN "Unchanged" ELSE "Written"]
    /\ UNCHANGED <<snapshot, destination, temporary, validAtRename>>

Rename(w) ==
    /\ phase[w] = "Written"
    /\ temporary = w
    /\ phase' = [phase EXCEPT ![w] = "Published"]
    /\ destination' = w
    /\ temporary' = "Free"
    /\ validAtRename' = (validAtRename /\ snapshot[w] = destination)
    /\ UNCHANGED snapshot

Finish(w, leavesTemporary) ==
    /\ phase[w] \in {"Locked", "Changed", "Unchanged", "Written"}
    /\ temporary = w
    /\ phase' = [phase EXCEPT ![w] =
           IF leavesTemporary THEN "CleanupFailed"
           ELSE IF phase[w] = "Unchanged" THEN "Done" ELSE "Failed"]
    /\ temporary' = IF leavesTemporary THEN "Orphan" ELSE "Free"
    /\ UNCHANGED <<snapshot, destination, validAtRename>>

Crash(w) ==
    /\ phase[w] \in OwnedPhases
    /\ temporary = w
    /\ phase' = [phase EXCEPT ![w] = "Crashed"]
    /\ temporary' = "Orphan"
    /\ UNCHANGED <<snapshot, destination, validAtRename>>

Next == \E w \in Writers :
    \/ Sample(w)
    \/ Acquire(w)
    \/ Busy(w)
    \/ Compare(w)
    \/ Rename(w)
    \/ Finish(w, TRUE)
    \/ Finish(w, FALSE)
    \/ Crash(w)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in [Writers -> Phases]
    /\ snapshot \in [Writers -> Contents]
    /\ destination \in Contents
    /\ temporary \in {"Free", "Orphan"} \cup Writers
    /\ validAtRename \in BOOLEAN

ExclusiveTempOwnership ==
    \A w \in Writers : (temporary = w) <=> (phase[w] \in OwnedPhases)

NoStaleRename == validAtRename

UnchangedOnlyAfterMatchingSnapshot ==
    \A w \in Writers : phase[w] = "Unchanged" => snapshot[w] = destination

MatchingNoOpUnreachable ==
    ~ (\E w \in Writers : phase[w] = "Unchanged" /\ snapshot[w] = destination)

OrphanBusyUnreachable ==
    ~ (temporary = "Orphan" /\ \E a, b \in Writers :
        a # b /\ phase[a] = "Crashed" /\ phase[b] = "Busy")
=============================================================================
