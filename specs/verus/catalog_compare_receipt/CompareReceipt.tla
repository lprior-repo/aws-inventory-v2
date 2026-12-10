------------------------- MODULE CompareReceipt -------------------------
EXTENDS CatalogFilePublication
ReceiptInit ==
    /\ \E w \in Writers:
        /\ phase = [v \in Writers |-> IF v = w THEN "Locked" ELSE "Start"]
        /\ temporary = w
    /\ snapshot \in [Writers -> Contents]
    /\ destination \in Contents
    /\ validAtRename = TRUE

ReceiptNext ==
    \/ \E w \in Writers:
        /\ Compare(w)
        /\ PrintT(<<"RECEIPT", w, snapshot[w], destination, phase'[w]>>)
    \/ /\ \A w \in Writers : phase[w] # "Locked"
       /\ UNCHANGED vars
=============================================================================
