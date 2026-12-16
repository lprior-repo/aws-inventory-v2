---- MODULE AssessmentMeter ----
EXTENDS Naturals, Integers
VARIABLES phase, startMs, bucketMs, latestTs, watermarkMs, lagBoundMs, slots, status
vars == <<phase, startMs, bucketMs, latestTs, watermarkMs, lagBoundMs, slots, status>>

BucketMs == {3}
LagBounds == {1, 3}
SlotSet == 0 .. 5
SlotVals == {0, 2, 3}
WinEnd(st, bm) == st + 5 * bm
BucketIdx(lts, bm) == lts / bm
BoundaryBucket(st, bm) == WinEnd(st, bm) / bm

StatusOf(lts, wm, lb, sl) ==
    IF wm - lts > lb THEN "Delayed"
    ELSE IF \E s \in SlotSet : sl[s] = 3 THEN
        (IF \E s \in SlotSet : sl[s] # 3 THEN "Partial" ELSE "Missing")
    ELSE IF \E s \in SlotSet : sl[s] # 0 THEN "Active"
    ELSE "IdleZero"

Init ==
    /\ phase = "align"
    /\ startMs = 0
    /\ bucketMs \in BucketMs
    /\ latestTs \in 0 .. 15
    /\ watermarkMs \in latestTs .. latestTs + 4
    /\ lagBoundMs \in LagBounds
    /\ slots \in [SlotSet -> SlotVals]
    /\ status = "pending"

Check ==
    /\ phase = "align"
    /\ status' = StatusOf(latestTs, watermarkMs, lagBoundMs, slots)
    /\ phase' = IF latestTs >= WinEnd(startMs, bucketMs) THEN "boundary" ELSE "classified"
    /\ UNCHANGED <<startMs, bucketMs, latestTs, watermarkMs, lagBoundMs, slots>>

Advance ==
    /\ phase = "classified"
    /\ latestTs < 15
    /\ latestTs' = latestTs + 1
    /\ watermarkMs' = watermarkMs + 1
    /\ \E s \in SlotSet, v \in SlotVals : slots' = [k \in SlotSet |-> IF k = s THEN v ELSE slots[k]]
    /\ status' = StatusOf(latestTs', watermarkMs', lagBoundMs, slots')
    /\ phase' = IF latestTs' >= WinEnd(startMs, bucketMs) THEN "boundary" ELSE "classified"
    /\ UNCHANGED <<startMs, bucketMs, lagBoundMs>>

Terminal == phase = "boundary" /\ UNCHANGED vars
Next == Check \/ Advance \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"align", "classified", "boundary"}
    /\ startMs = 0
    /\ bucketMs \in BucketMs
    /\ latestTs \in 0 .. 15
    /\ watermarkMs \in latestTs .. latestTs + 4
    /\ lagBoundMs \in LagBounds
    /\ slots \in [SlotSet -> SlotVals]
    /\ status \in {"pending", "Delayed", "Missing", "Partial", "IdleZero", "Active"}

PriorityConsistent ==
    phase = "classified" =>
        status = StatusOf(latestTs, watermarkMs, lagBoundMs, slots)

BoundaryOnce ==
    phase = "align" \/ (phase = "boundary" <=> latestTs >= WinEnd(startMs, bucketMs))

BoundaryDistinct ==
    phase = "boundary" =>
        /\ latestTs = WinEnd(startMs, bucketMs)
        /\ BucketIdx(latestTs, bucketMs) = BoundaryBucket(startMs, bucketMs)
        /\ BoundaryBucket(startMs, bucketMs) = 5

DelayedConsistent ==
    status = "Delayed" <=> watermarkMs - latestTs > lagBoundMs

MissingConsistent ==
    status = "Missing" =>
        /\ \A s \in SlotSet : slots[s] = 3
        /\ watermarkMs - latestTs <= lagBoundMs
        /\ phase # "align"

PartialConsistent ==
    status = "Partial" =>
        /\ \E s \in SlotSet : slots[s] = 3
        /\ \E s \in SlotSet : slots[s] # 3
        /\ watermarkMs - latestTs <= lagBoundMs

ActiveConsistent ==
    status = "Active" =>
        /\ \A s \in SlotSet : slots[s] # 3
        /\ \E s \in SlotSet : slots[s] # 0
        /\ watermarkMs - latestTs <= lagBoundMs

IdleComplete ==
    status = "IdleZero" =>
        /\ \A s \in SlotSet : slots[s] = 0
        /\ watermarkMs - latestTs <= lagBoundMs
        /\ latestTs < WinEnd(startMs, bucketMs)

NotReachedHappy == ~(phase = "classified" /\ status = "IdleZero" /\ latestTs = 2 * bucketMs)
NotReachedFailure == ~(phase = "boundary" /\ latestTs = WinEnd(startMs, bucketMs) /\ status = "Delayed")
NotReachedEdge == ~(phase = "classified" /\ status = "Missing" /\ lagBoundMs = 3 /\ watermarkMs = latestTs + 1)