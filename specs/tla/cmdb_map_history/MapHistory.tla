---- MODULE MapHistory ----
EXTENDS Naturals, Sequences
CONSTANTS Rows, Initial, NoneRow, Cap, Fault
VARIABLES selected, history, overlay, witness, expectedUndo, previous, backReceipt
vars == <<selected, history, overlay, witness, expectedUndo, previous, backReceipt>>
Push(h, row) == IF Len(h) = Cap THEN Append(Tail(h), row) ELSE Append(h, row)
Pop(h) == SubSeq(h, 1, Len(h) - 1)
Init ==
    /\ selected = Initial /\ history = <<>> /\ overlay = FALSE
    /\ witness = "initial" /\ expectedUndo = <<>> /\ previous = Initial
    /\ backReceipt = [drawn |-> {}, index |-> 0]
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
    /\ UNCHANGED <<overlay, backReceipt>>
RestoreRow(target) ==
    /\ overlay /\ target \in Rows
    /\ selected' = target
    /\ witness' = "restored"
    /\ UNCHANGED <<history, overlay, expectedUndo, previous, backReceipt>>
DrawnTarget(h, drawn) ==
    LET candidates == {i \in 1..Len(h) : h[i] \in drawn}
    IN IF candidates = {} THEN 0
       ELSE CHOOSE i \in candidates : \A j \in candidates : j <= i
Back(admitted, drawn) ==
    /\ ~overlay /\ Len(history) > 0
    /\ LET index == DrawnTarget(history, drawn)
       IN /\ backReceipt' = [drawn |-> drawn, index |-> index]
          /\ IF index = 0 THEN
                /\ witness' = "back-unavailable"
                /\ UNCHANGED <<selected, history>>
             ELSE LET prior == history[index] IN
                /\ selected' = IF admitted THEN prior ELSE selected
                /\ history' = IF prior = selected \/ admitted \/ Fault = "LoseBack"
                              THEN SubSeq(history, 1, index - 1)
                              ELSE SubSeq(history, 1, index)
                /\ witness' = IF prior = selected THEN "self-back"
                              ELSE IF admitted THEN "back" ELSE "back-rejected"
    /\ expectedUndo' = history /\ previous' = selected
    /\ UNCHANGED overlay
Filter(admitted) ==
    /\ history' = IF admitted \/ Fault = "ClearRejected" THEN <<>> ELSE history
    /\ witness' = IF admitted THEN "filter" ELSE "filter-rejected"
    /\ expectedUndo' = history
    /\ UNCHANGED <<selected, overlay, previous, backReceipt>>
NewDatabase ==
    /\ history' = <<>> /\ overlay' = FALSE /\ witness' = "database"
    /\ UNCHANGED <<selected, expectedUndo, previous, backReceipt>>
ToggleOverlay ==
    /\ overlay' = ~overlay /\ witness' = "overlay"
    /\ UNCHANGED <<selected, history, expectedUndo, previous, backReceipt>>
BlankClick ==
    /\ ~overlay /\ selected # NoneRow
    /\ selected' = NoneRow /\ witness' = "blank"
    /\ expectedUndo' = history
    /\ UNCHANGED <<history, overlay, previous, backReceipt>>
Next ==
    \/ \E row \in Rows, yes \in BOOLEAN : GraphClick(row, yes)
    \/ \E row \in Rows : RestoreRow(row)
    \/ \E yes \in BOOLEAN, drawn \in SUBSET Rows : Back(yes, drawn)
    \/ \E yes \in BOOLEAN : Filter(yes)
    \/ NewDatabase \/ ToggleOverlay \/ BlankClick
Spec == Init /\ [][Next]_vars
TypeOK == selected \in Rows \cup {NoneRow} /\ overlay \in BOOLEAN
          /\ \A i \in 1..Len(history) : history[i] \in Rows
BoundedHistory == Len(history) <= Cap
RejectionPreservesHistory ==
    /\ (witness \in {"rejected", "filter-rejected"} => history = expectedUndo)
    /\ (witness = "back-rejected" =>
        history = SubSeq(expectedUndo, 1, backReceipt.index))
AcceptedBackPops ==
    witness \in {"back", "self-back"} =>
        history = SubSeq(expectedUndo, 1, backReceipt.index - 1)
BackTargetIsLatestDrawn ==
    /\ (witness = "back-unavailable" =>
        /\ backReceipt.index = 0
        /\ \A i \in 1..Len(expectedUndo) : expectedUndo[i] \notin backReceipt.drawn
        /\ selected = previous /\ history = expectedUndo)
    /\ (witness \in {"back", "self-back", "back-rejected"} =>
        /\ backReceipt.index \in 1..Len(expectedUndo)
        /\ expectedUndo[backReceipt.index] \in backReceipt.drawn
        /\ \A i \in (backReceipt.index + 1)..Len(expectedUndo) :
             expectedUndo[i] \notin backReceipt.drawn
        /\ selected = IF witness = "back-rejected" THEN previous
                       ELSE expectedUndo[backReceipt.index])
AcceptedPushKeepsNewest ==
    witness \in {"pushed","evicted"} => history = Push(expectedUndo,previous)
BlankPreservesHistory == witness = "blank" => history = expectedUndo
ContextChangeClears ==
    witness \in {"filter", "database"} => Len(history) = 0
NeverEvicts == witness # "evicted"
NeverSelfBack == witness # "self-back"
NeverBackUnavailableWithHistory == witness # "back-unavailable" \/ Len(expectedUndo) = 0
NeverAcceptedWithHiddenSuffix ==
    witness \notin {"back", "self-back"} \/ backReceipt.index = Len(expectedUndo)
NeverRejectedWithHiddenSuffix ==
    witness # "back-rejected" \/ backReceipt.index = Len(expectedUndo)
NeverRestoredWithHistory == witness # "restored" \/ Len(history) = 0
NeverBlankWithHistory == witness # "blank" \/ Len(history) = 0
====
