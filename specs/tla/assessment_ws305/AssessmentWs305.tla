---- MODULE AssessmentWs305 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery"}
ASSUME Scenario \in Scenarios

Ids == {"transition", "replication"}
Outcomes == {"priced", "below", "unknown", "ineligible"}
Amounts == {0, 99, 100, 250, 300}

Input(id, outcome, amount, complete, evidence, remediation) ==
    [id |-> id, outcome |-> outcome, amount |-> amount, complete |-> complete,
     evidence |-> evidence, remediation |-> remediation]
TransitionGood == Input("transition", "priced", 300, TRUE, "transitioned-small-object-GiB", "remove-small-object-transition")
ReplicationGood == Input("replication", "priced", 250, TRUE, "replication-only-destination-GiB", "remove-unused-destination")
TransitionMissing == Input("transition", "unknown", 0, FALSE, "missing-small-object-GiB", "none")
ReplicationMissingInterval == Input("replication", "unknown", 0, FALSE, "missing-inactivity-interval", "none")
ReplicationMissingScope == Input("replication", "unknown", 0, FALSE, "missing-dependency-scope", "none")
TransitionBoundary == Input("transition", "priced", 100, TRUE, "transitioned-small-object-GiB", "remove-small-object-transition")
TransitionBelow == Input("transition", "below", 99, TRUE, "transitioned-small-object-GiB", "none")
Inputs == {TransitionGood, ReplicationGood, TransitionMissing, ReplicationMissingInterval,
           ReplicationMissingScope, TransitionBoundary, TransitionBelow}
Calls == CASE Scenario = "happy" -> <<TransitionGood, ReplicationGood>>
          [] Scenario = "failure" -> <<TransitionGood, ReplicationMissingScope>>
          [] Scenario = "edge" -> <<TransitionBoundary, TransitionBelow>>
          [] Scenario = "recovery" -> <<TransitionGood, TransitionMissing, TransitionGood>>
CallLimit == Len(Calls)
NoCurrent == [id |-> "", outcome |-> "unknown", amount |-> 0, complete |-> FALSE,
              evidence |-> "none", remediation |-> "none"]
Published(input) == IF input.complete /\ input.outcome = "priced" THEN input.amount ELSE 0

VARIABLES phase, call, current, consumer, history, publication, publicationHistory, duplicates
vars == <<phase, call, current, consumer, history, publication, publicationHistory, duplicates>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ current = NoCurrent
    /\ consumer = NoCurrent
    /\ history = <<>>
    /\ publication = 0
    /\ publicationHistory = <<>>
    /\ duplicates = 0

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET nextInput == Calls[call]
       IN /\ history' = Append(history, nextInput)
          /\ current' = nextInput
          /\ consumer' = nextInput
          /\ publication' = Published(nextInput)
          /\ publicationHistory' = Append(publicationHistory, Published(nextInput))
          /\ duplicates' = duplicates
    /\ IF call < CallLimit
       THEN /\ call' = call + 1
            /\ phase' = "ready"
       ELSE /\ call' = call
            /\ phase' = "done"

ReplayCurrent ==
    /\ phase = "ready"
    /\ current # NoCurrent
    /\ duplicates = 0
    /\ consumer' = current
    /\ publication' = publication
    /\ duplicates' = 1
    /\ UNCHANGED <<phase, call, current, history>>

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ ReplayCurrent \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ current \in {NoCurrent} \cup Inputs
    /\ consumer \in {NoCurrent} \cup Inputs
    /\ history \in Seq(Inputs)
    /\ Len(history) <= CallLimit
    /\ publicationHistory \in Seq(Amounts)
    /\ Len(publicationHistory) = Len(history)
    /\ publication \in Amounts
    /\ duplicates \in 0..1

CheckIsolation ==
    /\ TransitionGood.id # ReplicationGood.id
    /\ TransitionGood.evidence # ReplicationGood.evidence
    /\ TransitionGood.remediation # ReplicationGood.remediation
    /\ Published(TransitionGood) = 300
    /\ Published(ReplicationGood) = 250
    /\ TransitionGood.outcome = "priced" /\ ReplicationGood.outcome = "priced"

ThresholdAndUnknown ==
    /\ Published(TransitionBoundary) = 100
    /\ Published(TransitionBelow) = 0
    /\ Published(TransitionMissing) = 0
    /\ Published(ReplicationMissingInterval) = 0
    /\ Published(ReplicationMissingScope) = 0
    /\ TransitionBelow.remediation = "none"
    /\ TransitionMissing.remediation = "none"
    /\ ReplicationMissingInterval.remediation = "none"
    /\ ReplicationMissingScope.remediation = "none"

NoUnverifiedPublication ==
    /\ (current.outcome # "priced" => publication = 0)
    /\ (current.outcome = "priced" => publication = current.amount)
    /\ (consumer = current)
    /\ (current.complete = FALSE => current.outcome = "unknown")
    /\ (current.outcome = "unknown" => current.remediation = "none")

CurrentMatchesHistory ==
    /\ (phase = "ready" => Len(history) = call - 1 \/ Len(history) = call)
    /\ (phase = "done" => Len(history) = call)
    /\ (Len(history) = 0 => current = NoCurrent)
    /\ (Len(history) > 0 => current = history[Len(history)])
    /\ (Len(history) > 0 => consumer = history[Len(history)])

NoStaleAfterAdverse ==
    /\ Len(publicationHistory) = Len(history)
    /\ \A i \in 1..Len(history): history[i].outcome = "unknown" => publicationHistory[i] = 0

DuplicateIdempotent ==
    /\ duplicates \in 0..1
    /\ (duplicates = 1 => consumer = current)
    /\ (duplicates = 1 => publication = Published(current))

\* Reachability witnesses for the expect-violation configs: each names the
\* terminal state its scenario must reach; the safety configs hold the
\* negation as a genuine reachability obligation.
NotReachedHappy ==
    ~(/\ Scenario = "happy" /\ phase = "done" /\ Len(history) = 2
      /\ history[1] = TransitionGood /\ history[2] = ReplicationGood
      /\ current = ReplicationGood /\ consumer = ReplicationGood
      /\ publication = 250)
NotReachedFailure ==
    ~(/\ Scenario = "failure" /\ phase = "done" /\ Len(history) = 2
      /\ history[1] = TransitionGood /\ history[2] = ReplicationMissingScope
      /\ current = ReplicationMissingScope /\ consumer = ReplicationMissingScope
      /\ publication = 0)
NotReachedEdge ==
    ~(/\ Scenario = "edge" /\ phase = "done" /\ Len(history) = 2
      /\ history[1] = TransitionBoundary /\ history[2] = TransitionBelow
      /\ current = TransitionBelow /\ consumer = TransitionBelow /\ publication = 0)
NotReachedRecovery ==
    ~(/\ Scenario = "recovery" /\ phase = "done" /\ Len(history) = 3
      /\ history[1] = TransitionGood /\ history[2] = TransitionMissing
      /\ history[3] = TransitionGood
      /\ current = TransitionGood /\ consumer = TransitionGood /\ publication = 300
      /\ publicationHistory[2] = 0 /\ publicationHistory[3] = 300)
====
