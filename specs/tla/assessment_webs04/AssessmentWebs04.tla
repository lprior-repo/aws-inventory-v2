---- MODULE AssessmentWebs04 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "conflict"}
ASSUME Scenario \in Scenarios

IO2Good == [check |-> "io2", type |-> "io2", state |-> "attached",
    iops |-> 4000, p95 |-> 1000, complete |-> TRUE,
    gib |-> 0, mounted |-> "mounted", days |-> 0, conflict |-> FALSE,
    history |-> <<>>, phase |-> "ready"]
IO2P95NearMiss == [IO2Good EXCEPT !.p95 = 1001]
IO2ProvisionNearMiss == [IO2Good EXCEPT !.iops = 3999]
IO2Incomplete == [IO2Good EXCEPT !.complete = FALSE]
IO2Missing == [IO2Good EXCEPT !.iops = -1]
UnmountedGood == [IO2Good EXCEPT !.check = "unmounted", !.type = "other",
    !.complete = FALSE, !.gib = 100, !.mounted = "unmounted", !.days = 30]
UnmountedShort == [UnmountedGood EXCEPT !.days = 29]
UnmountedMounted == [UnmountedGood EXCEPT !.mounted = "mounted"]
UnmountedMissingGuest == [UnmountedGood EXCEPT !.mounted = "missing"]
ConflictingIo2 == [IO2Good EXCEPT !.conflict = TRUE]
UnknownState == [IO2Good EXCEPT !.state = "unknown"]

Calls == CASE Scenario = "happy" -> <<IO2Good, UnmountedGood>>
    [] Scenario = "failure" -> <<IO2Incomplete, UnmountedMissingGuest>>
    [] Scenario = "edge" -> <<IO2ProvisionNearMiss, IO2Good, IO2P95NearMiss,
                                  UnmountedShort, UnmountedGood>>
    [] Scenario = "recovery" -> <<UnmountedGood, UnmountedMissingGuest, UnmountedGood>>
    [] Scenario = "conflict" -> <<IO2Good, ConflictingIo2, IO2Good>>
CallLimit == Len(Calls)

Classify(v) ==
    IF v.conflict THEN "not-assessed"
    ELSE IF v.state = "unknown" THEN "not-assessed"
    ELSE IF v.check = "io2"
         THEN IF v.type # "io2" \/ v.state # "attached" THEN "not-eligible"
              ELSE IF v.iops = -1 \/ v.p95 = -1 THEN "not-assessed"
              ELSE IF ~v.complete THEN "not-assessed"
              ELSE IF v.iops < 0 \/ v.p95 < 0 THEN "not-assessed"
              ELSE IF v.iops >= 4000 /\ v.p95 <= 1000 THEN "finding"
              ELSE "no-finding"
         ELSE IF v.state # "attached" THEN "not-eligible"
              ELSE IF v.mounted = "missing" \/ v.days = -1 \/ v.gib = -1 THEN "not-assessed"
              ELSE IF v.mounted = "mounted" THEN "no-finding"
              ELSE IF v.days < 0 \/ v.gib < 0 THEN "not-assessed"
              ELSE IF v.gib > 0 /\ v.days >= 30 THEN "finding"
              ELSE "no-finding"
Result(v) == [classification |-> Classify(v),
    economic_effect |-> "no-economic-claim-hygiene-only"]

VARIABLES phase, call, public_result, consumer_projection, history
vars == <<phase, call, public_result, consumer_projection, history>>
NoResult == [classification |-> "none", economic_effect |-> "none"]

Init == /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_projection = NoResult
    /\ history = <<>>

Evaluate == /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_projection' = result
          /\ history' = Append(history, result)
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Len(history) <= CallLimit
    /\ \A i \in 1..Len(history) : history[i].economic_effect = "no-economic-claim-hygiene-only"
    /\ public_result.economic_effect \in {"none", "no-economic-claim-hygiene-only"}
    /\ consumer_projection.economic_effect \in {"none", "no-economic-claim-hygiene-only"}

ThresholdsExact == /\ Classify(IO2Good) = "finding"
    /\ Classify(IO2ProvisionNearMiss) = "no-finding"
    /\ Classify(IO2P95NearMiss) = "no-finding"
    /\ Classify(UnmountedGood) = "finding"
    /\ Classify(UnmountedShort) = "no-finding"
    /\ Classify(UnmountedMounted) = "no-finding"

MissingAndIncompleteAreUnknown == /\ Classify(IO2Incomplete) = "not-assessed"
    /\ Classify(IO2Missing) = "not-assessed"
    /\ Classify(UnmountedMissingGuest) = "not-assessed"
    /\ Classify(UnknownState) = "not-assessed"

ConsumerMatchesPublic == /\ public_result = consumer_projection
    /\ (Len(history) = 0 => public_result = NoResult)

HistoryMatchesCalls == /\ Len(history) = IF phase = "done" THEN call ELSE call - 1
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])

HappyWitness == /\ Scenario = "happy" /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].classification = "finding"
    /\ history[2].classification = "finding"
FailureWitness == /\ Scenario = "failure" /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].classification = "not-assessed"
    /\ history[2].classification = "not-assessed"
EdgeWitness == /\ Scenario = "edge" /\ phase = "done"
    /\ Len(history) = 5
    /\ history[1].classification = "no-finding"
    /\ history[2].classification = "finding"
    /\ history[3].classification = "no-finding"
    /\ history[4].classification = "no-finding"
    /\ history[5].classification = "finding"
RecoveryWitness == /\ Scenario = "recovery" /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].classification = "finding"
    /\ history[2].classification = "not-assessed"
    /\ history[3].classification = "finding"
ConflictRecoveryWitness == /\ Scenario = "conflict" /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].classification = "finding"
    /\ history[2].classification = "not-assessed"
    /\ history[3].classification = "finding"

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedConflictRecovery == ~ConflictRecoveryWitness
====
