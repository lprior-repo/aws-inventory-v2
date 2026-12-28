---- MODULE WorkspaceLoadLimit ----
EXTENDS Naturals, Sequences
CONSTANTS RejectUnreadTail
VARIABLES disk, loaded, phase, blocked
vars == <<disk,loaded,phase,blocked>>
Limit == 3
Init ==
    /\ disk = <<"header","view-a","comment","view-b">>
    /\ loaded = <<>> /\ phase = "unloaded" /\ blocked = FALSE
Load ==
    /\ phase = "unloaded" /\ Len(disk) > Limit
    /\ loaded' = <<"header","view-a">> /\ blocked' = RejectUnreadTail
    /\ phase' = "loaded" /\ UNCHANGED disk
Save ==
    /\ phase = "loaded" /\ ~blocked
    /\ disk' = Append(loaded, "new-view") /\ phase' = "saved"
    /\ UNCHANGED <<loaded,blocked>>
Next == Load \/ Save
Spec == Init /\ [][Next]_vars
NoUneditedViewLost == \E i \in 1..Len(disk) : disk[i] = "view-b"
=============================================================================
