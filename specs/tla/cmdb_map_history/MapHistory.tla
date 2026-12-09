---- MODULE MapHistory ----
EXTENDS Naturals, Sequences
CONSTANTS Rows, Initial, NoneRow, Cap, Fault
VARIABLES selected, history, overlay, witness, expectedUndo, previous
vars == <<selected, history, overlay, witness, expectedUndo, previous>>
Push(h, row) == IF Len(h) = Cap THEN Append(Tail(h), row) ELSE Append(h, row)
Pop(h) == SubSeq(h, 1, Len(h) - 1)
Init ==
    /\ selected = Initial /\ history = <<>> /\ overlay = FALSE
    /\ witness = "initial" /\ expectedUndo = <<>> /\ previous = Initial
GraphClick(target, admitted) ==
    /\ target \in Rows
    /\ selected' = IF admitted THEN target ELSE selected
    /\ history' =
       IF selected # NoneRow /\ target # selected /\ (admitted \/ Fault = "PushRejected")
       THEN CASE Fault = "KeepOverflow" -> Append(history, selected)
               [] Fault = "WrongEviction" /\ Len(history) = Cap -> Append(Pop(history), selected)
               [] OTHER -> Push(history, selected)
       ELSE history
    /\ witness' = IF admitted THEN IF selected # NoneRow /\ target # selected
                                     THEN IF Len(history) = Cap THEN "evicted" ELSE "pushed"
                                     ELSE "click"
                    ELSE "rejected"
    /\ expectedUndo' = history /\ previous' = selected
    /\ UNCHANGED overlay
RestoreRow(target) ==
    /\ overlay /\ target \in Rows
    /\ selected' = target
    /\ witness' = "restored"
    /\ UNCHANGED <<history, overlay, expectedUndo, previous>>
Back(admitted) ==
    /\ ~overlay /\ Len(history) > 0
    /\ LET prior == history[Len(history)] IN
        /\ selected' = IF admitted THEN prior ELSE selected
        /\ history' = IF prior = selected \/ admitted \/ Fault = "LoseBack"
                        THEN Pop(history) ELSE history
        /\ witness' = IF prior = selected THEN "self-back"
                       ELSE IF admitted THEN "back" ELSE "back-rejected"
    /\ expectedUndo' = history
    /\ UNCHANGED <<overlay, previous>>
Filter(admitted) ==
    /\ history' = IF admitted \/ Fault = "ClearRejected" THEN <<>> ELSE history
    /\ witness' = IF admitted THEN "filter" ELSE "filter-rejected"
    /\ expectedUndo' = history
    /\ UNCHANGED <<selected, overlay, previous>>
NewDatabase ==
    /\ history' = <<>> /\ overlay' = FALSE /\ witness' = "database"
    /\ UNCHANGED <<selected, expectedUndo, previous>>
ToggleOverlay ==
    /\ overlay' = ~overlay /\ witness' = "overlay"
    /\ UNCHANGED <<selected, history, expectedUndo, previous>>
BlankClick ==
    /\ ~overlay /\ selected # NoneRow
    /\ selected' = NoneRow /\ witness' = "blank"
    /\ expectedUndo' = history
    /\ UNCHANGED <<history, overlay, previous>>
Next ==
    \/ \E row \in Rows, yes \in BOOLEAN : GraphClick(row, yes)
    \/ \E row \in Rows : RestoreRow(row)
    \/ \E yes \in BOOLEAN : Back(yes) \/ Filter(yes)
    \/ NewDatabase \/ ToggleOverlay \/ BlankClick
Spec == Init /\ [][Next]_vars
TypeOK == selected \in Rows \cup {NoneRow} /\ overlay \in BOOLEAN
          /\ \A i \in 1..Len(history) : history[i] \in Rows
BoundedHistory == Len(history) <= Cap
RejectionPreservesHistory ==
    witness \in {"rejected", "back-rejected", "filter-rejected"} => history = expectedUndo
AcceptedBackPops ==
    witness \in {"back", "self-back"} => history = Pop(expectedUndo)
AcceptedPushKeepsNewest ==
    witness \in {"pushed","evicted"} => history = Push(expectedUndo,previous)
BlankPreservesHistory == witness = "blank" => history = expectedUndo
ContextChangeClears ==
    witness \in {"filter", "database"} => Len(history) = 0
NeverEvicts == witness # "evicted"
NeverSelfBack == witness # "self-back"
NeverRestoredWithHistory == witness # "restored" \/ Len(history) = 0
NeverBlankWithHistory == witness # "blank" \/ Len(history) = 0
====
