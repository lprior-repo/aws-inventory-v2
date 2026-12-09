---- MODULE FleetClaimDecision ----
EXTENDS Integers, Sequences, TLC
VARIABLE receipt
MaxI64 == 1000000
Lease == 30000
Input == [phase: 0..3, sameOwner: 0..1, sameHash: 0..1,
          active: 0..1, epochMax: 0..2, timeMax: 0..2]
Existing(i) == i.phase # 0
Live(i) == i.phase = 3
Now(i) == IF i.timeMax = 1 THEN MaxI64 - 1 ELSE IF i.timeMax = 2 THEN MaxI64 - Lease ELSE 5
Prior(i) == IF ~Existing(i) THEN 0 ELSE IF i.epochMax = 1 THEN MaxI64 ELSE IF i.epochMax = 2 THEN MaxI64 - 1 ELSE 7
OldUntil(i) == Now(i) + i.phase - 2
Reject(tag) == <<tag, 0, 0>>
Decision(i) ==
    IF i.active = 1 /\ (~Existing(i) \/ i.sameHash = 0) THEN Reject(1)
    ELSE IF Live(i) THEN
        IF i.sameOwner = 0 THEN Reject(2)
        ELSE IF i.sameHash = 0 THEN Reject(1)
        ELSE <<3, Prior(i), OldUntil(i)>>
    ELSE IF Prior(i) = MaxI64 THEN Reject(4)
    ELSE IF Now(i) > MaxI64 - Lease THEN Reject(5)
    ELSE <<6, Prior(i) + 1, Now(i) + Lease>>
Receipts(i) ==
    <<i.phase, i.sameOwner, i.sameHash, i.active, i.epochMax, i.timeMax,
      Decision(i)[1], Decision(i)[2], Decision(i)[3]>>
Init == \E i \in Input : PrintT(Receipts(i)) /\ receipt = Receipts(i)
Next == UNCHANGED receipt
Expected ==
    /\ (receipt[4] = 1 /\ (receipt[1] = 0 \/ receipt[3] = 0)) => receipt[7] = 1
    /\ receipt[1] = 2 => receipt[7] # 3
    /\ (SubSeq(receipt, 1, 6) = <<2, 1, 1, 1, 2, 2>>
         => SubSeq(receipt, 7, 9) = <<6, MaxI64, MaxI64>>)
    /\ (SubSeq(receipt, 1, 6) = <<3, 1, 1, 1, 1, 1>>
         => SubSeq(receipt, 7, 9) = <<3, MaxI64, MaxI64>>)
    /\ (SubSeq(receipt, 1, 6) = <<2, 1, 1, 1, 1, 2>>
         => SubSeq(receipt, 7, 9) = Reject(4))
    /\ (SubSeq(receipt, 1, 6) = <<2, 1, 1, 1, 2, 1>>
         => SubSeq(receipt, 7, 9) = Reject(5))
====
