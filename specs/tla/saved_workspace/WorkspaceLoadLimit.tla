---- MODULE WorkspaceLoadLimit ----
EXTENDS Naturals, Sequences
CONSTANTS RejectUnreadTail
VARIABLES disk, loaded, phase, blocked
vars == <<disk,loaded,phase,blocked>>
Limit == 3  \* Header + 5000 examined physical lines in source.
Init ==
    /\ disk = <<"header","view-a","comment","view-b">>
    /\ loaded = <<>> /\ phase = "unloaded" /\ blocked = FALSE
\* Two decoded items total, within modeled item/byte limits; reader sees only a prefix.
Load ==
    /\ phase = "unloaded" /\ Len(disk) > Limit
    /\ loaded' = <<"header","view-a">> /\ blocked' = RejectUnreadTail
    /\ phase' = "loaded" /\ UNCHANGED disk
\* Non-destructive edit; disk CAS still matches so it cannot guard against a partial read.
Save ==
    /\ phase = "loaded" /\ ~blocked
    /\ disk' = Append(loaded, "new-view") /\ phase' = "saved"
    /\ UNCHANGED <<loaded,blocked>>
Next == Load \/ Save
Spec == Init /\ [][Next]_vars
NoUneditedViewLost == \E i \in 1..Len(disk) : disk[i] = "view-b"
=============================================================================
