---- MODULE AssessmentMeter ----
EXTENDS Integers, FiniteSets, Sequences

VARIABLES phase, inputArtifact, outputArtifact, slots, latest, watermark, count, duplicates, boundaryHits, boundaryDuplicates, lastT, previousT, lastEvent, previousEvent, outOfRange, status, runs
vars == <<phase, inputArtifact, outputArtifact, slots, latest, watermark, count, duplicates, boundaryHits, boundaryDuplicates, lastT, previousT, lastEvent, previousEvent, outOfRange, status, runs>>

BucketMs == 2
BoundaryStart == 4
WindowEnd == BoundaryStart + BucketMs
Lag == 2
Buckets == 0..2
Statuses == {"Delayed", "Missing", "Partial", "Active", "IdleZero"}
Artifacts == {"meter-A", "meter-B"}
Events == {"Start", "Point", "BoundaryBucket", "RejectedEnd"}
Empty == [i \in Buckets |-> -1]
Present == {i \in Buckets : slots[i] # -1}
Late == latest >= 0 /\ watermark - latest > Lag
Nonzero == \E i \in Buckets : slots[i] = 1
NoRun == [inputArtifact |-> "None", outputArtifact |-> "None",
          status |-> "None", slots |-> Empty, latest |-> 0,
          watermark |-> 0]
LastRun == IF Len(runs) = 0 THEN NoRun ELSE runs[Len(runs)]
ArtifactConsistent ==
    \A k \in 1..Len(runs) :
        runs[k].outputArtifact =
            IF runs[k].status = "IdleZero" THEN runs[k].inputArtifact ELSE "None"
OutputAbsent == (phase = "collect") => outputArtifact = "None"
OutputMatchesInput ==
    outputArtifact = IF phase = "published" /\ status = "IdleZero"
                      THEN inputArtifact ELSE "None"

Init ==
    /\ phase = "collect"
    /\ inputArtifact \in Artifacts
    /\ outputArtifact = "None"
    /\ slots = Empty
    /\ latest = -1
    /\ watermark \in {WindowEnd, WindowEnd + 2}
    /\ count = 0
    /\ duplicates = 0
    /\ boundaryHits = 0
    /\ boundaryDuplicates = 0
    /\ lastT = -1
    /\ previousT = -1
    /\ lastEvent = "Start"
    /\ previousEvent = "Start"
    /\ outOfRange = 0
    /\ status = "Pending"
    /\ runs = <<>>

Observe(t, value) ==
    LET i == t \div BucketMs IN
    /\ phase = "collect" /\ count < 4
    /\ slots' = [slots EXCEPT ![i] = IF @ = 1 THEN 1 ELSE value]
    /\ count' = count + 1
    /\ duplicates' = duplicates + (IF slots[i] = -1 THEN 0 ELSE 1)
    /\ boundaryHits' = boundaryHits + (IF i = 2 THEN 1 ELSE 0)
    /\ boundaryDuplicates' = boundaryDuplicates +
        (IF i = 2 /\ slots[i] # -1 THEN 1 ELSE 0)
    /\ previousT' = lastT
    /\ lastT' = t
    /\ latest' = IF latest < t THEN t ELSE latest
    /\ previousEvent' = lastEvent
    /\ lastEvent' = IF i = 2 THEN "BoundaryBucket" ELSE "Point"
    /\ UNCHANGED <<phase, inputArtifact, outputArtifact, watermark, status,
                   runs, outOfRange>>

RejectOutOfWindow(t) ==
    /\ phase = "collect"
    /\ outOfRange = 0
    /\ t = WindowEnd
    /\ phase' = "rejected"
    /\ outputArtifact' = "None"
    /\ status' = "Rejected"
    /\ outOfRange' = 1
    /\ previousEvent' = lastEvent
    /\ lastEvent' = "RejectedEnd"
    /\ UNCHANGED <<inputArtifact, slots, latest, watermark, count, duplicates,
                   boundaryHits, boundaryDuplicates, lastT, previousT, runs>>

Publish ==
    LET result == IF Late THEN "Delayed"
                  ELSE IF Present = {} THEN "Missing"
                  ELSE IF Present # Buckets THEN "Partial"
                  ELSE IF Nonzero THEN "Active" ELSE "IdleZero"
    IN
        /\ phase = "collect"
        /\ phase' = "published"
        /\ status' = result
        /\ outputArtifact' = IF result = "IdleZero" THEN inputArtifact ELSE "None"
        /\ runs' = Append(runs,
             [inputArtifact |-> inputArtifact,
              outputArtifact |-> IF result = "IdleZero" THEN inputArtifact ELSE "None",
              status |-> result, slots |-> slots, latest |-> latest,
              watermark |-> watermark])
        /\ UNCHANGED <<inputArtifact, slots, latest, watermark, count, duplicates,
                       boundaryHits, boundaryDuplicates, lastT, previousT, lastEvent,
                       previousEvent, outOfRange>>

Restart ==
    /\ phase = "published"
    /\ status = "IdleZero"
    /\ Len(runs) < 3
    /\ phase' = "collect"
    /\ outputArtifact' = "None"
    /\ status' = "Pending"
    /\ count' = 0
    /\ duplicates' = 0
    /\ boundaryHits' = 0
    /\ boundaryDuplicates' = 0
    /\ lastT' = -1
    /\ previousT' = -1
    /\ lastEvent' = "Start"
    /\ previousEvent' = "Start"
    /\ outOfRange' = 0
    /\ slots' = Empty
    /\ latest' = -1
    /\ watermark' \in {WindowEnd, WindowEnd + 2}
    /\ UNCHANGED <<inputArtifact, runs>>

Next == (\E t \in 0..WindowEnd-1, value \in {0,1}: Observe(t, value))
        \/ RejectOutOfWindow(WindowEnd)
        \/ Publish
        \/ Restart
        \/ (phase \in {"published", "rejected"} /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"collect", "published", "rejected"}
    /\ inputArtifact \in Artifacts
    /\ outputArtifact \in Artifacts \cup {"None"}
    /\ slots \in [Buckets -> {-1, 0, 1}]
    /\ latest \in -1..WindowEnd-1
    /\ count \in 0..4
    /\ duplicates \in 0..count
    /\ boundaryHits \in 0..count
    /\ boundaryDuplicates \in 0..boundaryHits
    /\ lastT \in -1..WindowEnd-1
    /\ previousT \in -1..WindowEnd-1
    /\ lastEvent \in Events
    /\ previousEvent \in Events
    /\ outOfRange \in 0..1
    /\ watermark \in {WindowEnd, WindowEnd + 2}
    /\ status \in {"Pending", "Rejected"} \cup Statuses
    /\ Len(runs) \in 0..3
    /\ \A k \in 1..Len(runs) :
        /\ runs[k].inputArtifact \in Artifacts
        /\ runs[k].outputArtifact \in Artifacts \cup {"None"}
        /\ runs[k].status \in Statuses
        /\ runs[k].slots \in [Buckets -> {-1, 0, 1}]
        /\ runs[k].latest \in -1..WindowEnd-1
        /\ runs[k].watermark \in {WindowEnd, WindowEnd + 2}

PriorityConsistent == (phase = "collect") <=> (status = "Pending")
BoundaryOnce == count = Cardinality(Present) + duplicates
BoundaryDistinct == (latest \in BoundaryStart..WindowEnd-1) <=> (2 \in Present)
EndpointObserved == (2 \in Present) <=> (boundaryHits > 0)
ObservedNothing == (count = 0) <=> (lastT = -1)
BoundaryRepeatConsistent ==
    boundaryDuplicates = (IF boundaryHits = 0 THEN 0 ELSE boundaryHits - 1)
DelayedConsistent == (status = "Delayed") <=> (phase = "published" /\ Late)
MissingConsistent == (status = "Missing") <=> (phase = "published" /\ count = 0)
PartialConsistent == (status = "Partial") <=>
    (phase = "published" /\ ~Late /\ Cardinality(Present) \in 1..2)
ActiveConsistent == (status = "Active") <=>
    (phase = "published" /\ ~Late /\ Present = Buckets /\ Nonzero)
IdleComplete == (status = "IdleZero") <=>
    (phase = "published" /\ ~Late /\ \A i \in Buckets : slots[i] = 0)
PublishedMatches == (phase = "published") =>
    /\ LastRun.inputArtifact = inputArtifact
    /\ LastRun.outputArtifact = outputArtifact
    /\ LastRun.status = status
    /\ LastRun.slots = slots
    /\ LastRun.latest = latest
    /\ LastRun.watermark = watermark
CollectAfterSuccess == (phase = "collect" /\ Len(runs) > 0) =>
    (LastRun.status = "IdleZero")
SameEvidenceSameStatus ==
    \A j, k \in 1..Len(runs) :
        (runs[j].slots = runs[k].slots
         /\ runs[j].latest = runs[k].latest
         /\ runs[j].watermark = runs[k].watermark) => (runs[j].status = runs[k].status)

NotReachedHappy == ~(
    /\ phase = "published"
    /\ status = "IdleZero"
    /\ outputArtifact = inputArtifact
    /\ runs[1].inputArtifact = inputArtifact
    /\ runs[1].outputArtifact = inputArtifact
    /\ Len(runs) = 1
    /\ count = 3
    /\ duplicates = 0
    /\ boundaryHits = 1
    /\ lastT = BoundaryStart
    /\ Present = Buckets)

NotReachedFailure ==
    IF Len(runs) # 3
    THEN TRUE
    ELSE ~( /\ phase = "published"
            /\ status = "Partial"
            /\ outputArtifact = "None"
            /\ runs[1] = runs[2]
            /\ runs[1].inputArtifact = runs[2].inputArtifact
            /\ runs[2].inputArtifact = runs[3].inputArtifact
            /\ runs[3].inputArtifact = inputArtifact
            /\ runs[1].status = "IdleZero"
            /\ runs[2].status = "IdleZero"
            /\ runs[3].status = "Partial"
            /\ runs[1].outputArtifact = runs[1].inputArtifact
            /\ runs[2].outputArtifact = runs[2].inputArtifact
            /\ runs[3].outputArtifact = "None"
            /\ runs[3].slots = [i \in Buckets |-> IF i = 2 THEN 0 ELSE -1]
            /\ runs[3].latest = BoundaryStart
            /\ runs[3].watermark = WindowEnd
            /\ count = 1
            /\ duplicates = 0
            /\ boundaryHits = 1
            /\ lastT = BoundaryStart
            /\ lastEvent = "BoundaryBucket"
            /\ outOfRange = 0
            /\ Present = {2})

NotReachedEdge == ~(
    /\ phase = "rejected"
    /\ status = "Rejected"
    /\ outputArtifact = "None"
    /\ Len(runs) = 0
    /\ count = 4
    /\ duplicates = 1
    /\ boundaryHits = 2
    /\ boundaryDuplicates = 1
    /\ lastT = WindowEnd - 1
    /\ previousT = WindowEnd - 1
    /\ previousEvent = "BoundaryBucket"
    /\ lastEvent = "RejectedEnd"
    /\ outOfRange = 1
    /\ Present = Buckets)
====
====
