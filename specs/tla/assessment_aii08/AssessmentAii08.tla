------------------------- MODULE AssessmentAii08 -------------------------
EXTENDS Naturals, Sequences, FiniteSets

VARIABLES scenario, fault, run, stage, rows, visible, history
vars == <<scenario, fault, run, stage, rows, visible, history>>
Ids == <<"Z", "M", "A">>
Positions == DOMAIN Ids
Stacks == IF scenario = "edge" THEN <<>> ELSE Ids
Bad(r) == IF (scenario = "failure" /\ r = 3) \/ (scenario = "recover" /\ r = 1)
          THEN fault ELSE 0
Version(r,id) == IF r = 3 /\ scenario \in {"happy","failure"} /\ id = "Z" THEN "revised" ELSE "original"
Input(r,i) == [artifact_id |-> Stacks[i], valid |-> Bad(r) # i,
               body |-> <<Stacks[i], Version(r,Stacks[i])>>]
Extract(item) == [artifact_id |-> item.artifact_id,
                  failure |-> ~item.valid,
                  payload |-> IF item.valid THEN <<item.body>> ELSE <<>>]
Flatten(rs) == SelectSeq(rs, LAMBDA row: ~row.failure)
Publish(rs) == [stacks |-> rs, declarations |-> Flatten(rs),
                coverage |-> IF \E i \in DOMAIN rs : rs[i].failure THEN "partial" ELSE "complete"]
Expected(r) == [i \in DOMAIN Stacks |->
    [artifact_id |-> Stacks[i], failure |-> i = Bad(r),
     payload |-> IF i = Bad(r) THEN <<>> ELSE << <<Stacks[i],Version(r,Stacks[i])>> >>]]

Init == /\ scenario \in {"happy", "failure", "edge", "recover"}
        /\ fault \in Positions
        /\ run = 1 /\ stage = "extracting"
        /\ rows = <<>> /\ visible = <<>> /\ history = <<>>

ExtractNext ==
    /\ stage = "extracting" /\ Len(rows) < Len(Stacks)
    /\ rows' = Append(rows, Extract(Input(run,Len(rows)+1)))
    /\ UNCHANGED <<scenario,fault,run,stage,visible,history>>
Finish ==
    /\ stage = "extracting" /\ Len(rows) = Len(Stacks)
    /\ visible' = <<Publish(rows)>> /\ history' = Append(history, Publish(rows))
    /\ stage' = "published"
    /\ UNCHANGED <<scenario,fault,run,rows>>
Restart ==
    /\ stage = "published" /\ run < 3
    /\ run' = run + 1 /\ rows' = <<>> /\ visible' = <<>>
    /\ stage' = "extracting" /\ UNCHANGED <<scenario,fault,history>>
Next == ExtractNext \/ Finish \/ Restart \/ (stage = "published" /\ run = 3 /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars /\ WF_vars(ExtractNext \/ Finish \/ Restart)

TypeOK == /\ stage \in {"extracting","published"} /\ run \in 1..3
          /\ Len(rows) <= Len(Stacks) /\ fault \in Positions
          /\ Len(history) = (IF stage = "published" THEN run ELSE run-1)
          /\ IF stage = "extracting" THEN visible = <<>> ELSE visible = <<history[run]>>
RowsMatchCurrentRun == rows = SubSeq(Expected(run),1,Len(rows))
RowStackBijectivity == \A r \in DOMAIN history : history[r].stacks = Expected(r)
TaggedMatchesValid == \A r \in DOMAIN history :
    /\ Len(history[r].declarations) = Len(Stacks) - (IF Bad(r) = 0 THEN 0 ELSE 1)
    /\ \A k \in DOMAIN history[r].declarations :
        LET i == IF Bad(r) # 0 /\ k >= Bad(r) THEN k+1 ELSE k
        IN history[r].declarations[k] = Expected(r)[i] /\ ~history[r].declarations[k].failure
CoverageFromCurrentRun == \A r \in DOMAIN history :
    history[r].coverage = (IF Bad(r) = 0 THEN "complete" ELSE "partial")
FailureLogMatchesRuns == \A r \in DOMAIN history : \A i \in DOMAIN Stacks :
    history[r].stacks[i].failure = (i = Bad(r))
DirectionCoverageMatches == (scenario = "recover" /\ Len(history) >= 2) =>
    history[1].coverage = "partial" /\ history[2].coverage = "complete"
ArtifactTagPerRun == \A r \in DOMAIN history : \A j \in DOMAIN history[r].declarations :
    LET row == history[r].declarations[j] IN row.payload = << <<row.artifact_id,Version(r,row.artifact_id)>> >>
EmptyAssemblyStaysComplete == scenario = "edge" => \A r \in DOMAIN history :
    history[r].coverage = "complete" /\ history[r].stacks = <<>> /\ history[r].declarations = <<>>
RepeatKeepsCoverageComplete == (scenario # "recover" /\ Len(history) >= 2) =>
    history[1] = history[2] /\ history[2].coverage = "complete"

ReachedHappy == scenario = "happy" /\ Len(history) = 3 /\ history[1] = history[2]
                /\ Len(history[2].declarations) = 3 /\ history[3] # history[2]
ReachedFailure == scenario = "failure" /\ fault = 2 /\ Len(history) = 3
                  /\ history[1] = history[2] /\ history[3].coverage = "partial"
                  /\ history[3].declarations = <<Expected(3)[1],history[2].stacks[3]>>
                  /\ history[3].declarations[1] # history[2].stacks[1]
ReachedEdge == scenario = "edge" /\ Len(history) = 3 /\ history[3].coverage = "complete"
               /\ history[3].declarations = <<>> /\ history[3].stacks = <<>>
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
=============================================================================
