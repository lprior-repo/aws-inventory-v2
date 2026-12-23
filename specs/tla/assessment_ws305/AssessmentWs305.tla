---- MODULE AssessmentWs305 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "replication-recovery", "incomplete-adverse", "incomplete-recovery"}
ASSUME Scenario \in Scenarios

Ids == {"transition", "replication"}
Outcomes == {"priced", "below", "unknown", "ineligible"}
Amounts == {0, 99, 100, 123, 250, 300, 995}

Input(id, outcome, amount, expectedScopes, observedScopes, evidence, remediation, usageCharge, observationDays, storageSavings) ==
    [id |-> id, outcome |-> outcome, amount |-> amount,
     expectedScopes |-> expectedScopes, observedScopes |-> observedScopes,
     evidence |-> evidence, remediation |-> remediation,
     usageCharge |-> usageCharge, observationDays |-> observationDays,
     storageSavings |-> storageSavings]
TransitionGood == Input("transition", "priced", 995, 2, 2, "transitioned-small-object-GiB", "remove-small-object-transition", 12167, 365, 5)
ReplicationGood == Input("replication", "priced", 123, 2, 2, "replication-only-destination-GiB", "remove-unused-destination", 0, 0, 0)
TransitionIncompleteScope == Input("transition", "unknown", 0, 2, 1, "transitioned-small-object-GiB", "none", 12167, 365, 5)
TransitionInsideLookback == Input("transition", "below", 995, 2, 2, "transitioned-small-object-GiB", "none", 99, 29, 5)
ReplicationInsideLookback == Input("replication", "below", 123, 2, 2, "replication-only-destination-GiB", "none", 0, 0, 0)
TransitionBoundary == Input("transition", "priced", 100, 2, 2, "transitioned-small-object-GiB", "remove-small-object-transition", 100, 30, 0)
TransitionBelow == Input("transition", "below", 99, 2, 2, "transitioned-small-object-GiB", "none", 99, 30, 0)
Inputs == {TransitionGood, ReplicationGood, TransitionInsideLookback,
           ReplicationInsideLookback, TransitionBoundary, TransitionBelow,
           TransitionIncompleteScope}
Calls == CASE Scenario = "happy" -> <<TransitionGood, ReplicationGood>>
          [] Scenario = "failure" -> <<TransitionGood, ReplicationInsideLookback>>
          [] Scenario = "edge" -> <<TransitionBoundary, TransitionBelow>>
          [] Scenario = "recovery" -> <<TransitionGood, TransitionInsideLookback, TransitionGood>>
          [] Scenario = "replication-recovery" -> <<ReplicationGood, ReplicationInsideLookback, ReplicationGood>>
          [] Scenario = "incomplete-adverse" -> <<TransitionGood, TransitionIncompleteScope>>
          [] Scenario = "incomplete-recovery" -> <<TransitionGood, TransitionIncompleteScope, TransitionGood>>
CallLimit == Len(Calls)
NoCurrent == [id |-> "", outcome |-> "unknown", amount |-> 0,
              expectedScopes |-> 0, observedScopes |-> 0,
              evidence |-> "none", remediation |-> "none", usageCharge |-> 0,
              observationDays |-> 0, storageSavings |-> 0]
TransitionMonthly(input) ==
    ((input.usageCharge * 30) \div input.observationDays) - input.storageSavings
CoverageComplete(input) == input.expectedScopes > 0 /\ input.observedScopes = input.expectedScopes
Published(input) ==
    IF CoverageComplete(input) /\ input.outcome = "priced"
    THEN IF input.id = "transition" THEN TransitionMonthly(input) ELSE input.amount
    ELSE 0
AcceptedEvidence(input) == input.expectedScopes > 0 /\ input.observedScopes > 0 /\ input.observedScopes <= input.expectedScopes
Publishes(input) == CoverageComplete(input) /\ input.outcome = "priced" /\ Published(input) > 0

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

\* History retains priced observations only. An unpriced observation tombstones
\* the current section/publication without erasing that retained history.
Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET nextInput == Calls[call]
       IN /\ current' = nextInput
          /\ IF Publishes(nextInput)
             THEN /\ consumer' = nextInput
                  /\ publication' = Published(nextInput)
                  /\ history' = Append(history, nextInput)
                  /\ publicationHistory' = Append(publicationHistory, Published(nextInput))
             ELSE /\ consumer' = NoCurrent
                  /\ publication' = 0
                  /\ UNCHANGED <<history, publicationHistory>>
          /\ duplicates' = 0
    /\ IF call < CallLimit
       THEN /\ call' = call + 1
            /\ phase' = "ready"
       ELSE /\ call' = call
            /\ phase' = "done"

ReplayCurrent ==
    /\ phase = "ready"
    /\ Publishes(current)
    /\ consumer = current
    /\ publication = Published(current)
    /\ duplicates = 0
    /\ consumer' = current
    /\ publication' = publication
    /\ duplicates' = 1
    /\ UNCHANGED <<phase, call, current, history, publicationHistory>>

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ ReplayCurrent \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ current \in {NoCurrent} \cup Inputs
    /\ consumer \in {NoCurrent} \cup Inputs
    /\ \A input \in Inputs: AcceptedEvidence(input)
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
    /\ Published(TransitionGood) = 995
    /\ Published(ReplicationGood) = 123
    /\ TransitionGood.outcome = "priced" /\ ReplicationGood.outcome = "priced"
    /\ ((TransitionGood.usageCharge * 30) \div TransitionGood.observationDays)
        - TransitionGood.storageSavings = TransitionGood.amount

NoAnnualUndercharge ==
    /\ TransitionGood.observationDays = 365
    /\ TransitionGood.usageCharge = 12167
    /\ TransitionGood.storageSavings = 5
    /\ TransitionMonthly(TransitionGood) = 995
    /\ Published(TransitionGood) = 995
    /\ (TransitionGood.amount = TransitionMonthly(TransitionGood))

IncompleteProvenanceRejection ==
    /\ TransitionIncompleteScope.evidence = TransitionGood.evidence
    /\ TransitionIncompleteScope.expectedScopes = 2
    /\ TransitionIncompleteScope.observedScopes = 1
    /\ AcceptedEvidence(TransitionIncompleteScope)
    /\ ~CoverageComplete(TransitionIncompleteScope)
    /\ TransitionIncompleteScope.remediation = "none"
    /\ ~Publishes(TransitionIncompleteScope)

ThresholdAndUnknown ==
    /\ Published(TransitionBoundary) = 100
    /\ Published(TransitionBelow) = 0
    /\ Published(TransitionInsideLookback) = 0
    /\ Published(ReplicationInsideLookback) = 0
    /\ ~Publishes(TransitionBelow)
    /\ ~Publishes(TransitionInsideLookback)
    /\ ~Publishes(ReplicationInsideLookback)
    /\ TransitionBelow.remediation = "none"
    /\ TransitionInsideLookback.remediation = "none"
    /\ ReplicationInsideLookback.remediation = "none"

NoUnverifiedPublication ==
    /\ (Publishes(current) => /\ consumer = current /\ publication = Published(current))
    /\ (~Publishes(current) => /\ consumer = NoCurrent /\ publication = 0)
    /\ (current.outcome = "unknown" => current.remediation = "none")

CurrentMatchesHistory ==
    /\ (phase = "ready" => Len(history) <= call - 1)
    /\ (phase = "done" => Len(history) <= call)
    /\ (Len(history) = 0 => consumer = NoCurrent)
    /\ (consumer # NoCurrent => current = consumer)
    /\ (consumer # NoCurrent => Len(history) > 0 /\ consumer = history[Len(history)])
    /\ \A i \in 1..Len(history): history[i].outcome = "priced" /\ CoverageComplete(history[i])

NoStaleAfterAdverse ==
    /\ Len(publicationHistory) = Len(history)
    /\ \A i \in 1..Len(history): publicationHistory[i] = Published(history[i])
    /\ (~Publishes(current) => publication = 0 /\ consumer = NoCurrent)

DuplicateIdempotent ==
    /\ duplicates \in 0..1
    /\ (duplicates = 1 => Publishes(current) /\ consumer = current)
    /\ (duplicates = 1 => publication = Published(current))

\* Reachability witnesses for the expect-violation configs: each names the
\* terminal state its scenario must reach; the safety configs hold the
\* negation as a genuine reachability obligation.
NotReachedHappy ==
    ~(/\ Scenario = "happy" /\ phase = "done" /\ Len(history) = 2
      /\ history[1] = TransitionGood /\ history[2] = ReplicationGood
      /\ current = ReplicationGood /\ consumer = ReplicationGood
      /\ publication = 123)
NotReachedFailure ==
    ~(/\ Scenario = "failure" /\ phase = "done" /\ call = 2 /\ Len(history) = 1
      /\ history[1] = TransitionGood
      /\ current = ReplicationInsideLookback /\ consumer = NoCurrent
      /\ publication = 0 /\ publicationHistory[1] = 995)
NotReachedEdge ==
    ~(/\ Scenario = "edge" /\ phase = "done" /\ call = 2 /\ Len(history) = 1
      /\ history[1] = TransitionBoundary
      /\ current = TransitionBelow /\ consumer = NoCurrent /\ publication = 0
      /\ publicationHistory[1] = 100)
NotReachedRecovery ==
    ~(/\ Scenario = "recovery" /\ phase = "done" /\ call = 3 /\ Len(history) = 2
      /\ history[1] = TransitionGood /\ history[2] = TransitionGood
      /\ current = TransitionGood /\ consumer = TransitionGood /\ publication = 995
      /\ publicationHistory[1] = 995 /\ publicationHistory[2] = 995)
NotReachedReplicationRecovery ==
    ~(/\ Scenario = "replication-recovery" /\ phase = "done" /\ call = 3 /\ Len(history) = 2
      /\ history[1] = ReplicationGood /\ history[2] = ReplicationGood
      /\ current = ReplicationGood /\ consumer = ReplicationGood /\ publication = 123
      /\ publicationHistory[1] = 123 /\ publicationHistory[2] = 123)
NotReachedIncompleteAdverse ==
    ~(/\ Scenario = "incomplete-adverse" /\ phase = "done" /\ call = 2 /\ Len(history) = 1
      /\ history[1] = TransitionGood /\ current = TransitionIncompleteScope
      /\ consumer = NoCurrent /\ publication = 0 /\ publicationHistory[1] = 995)
NotReachedIncompleteRecovery ==
    ~(/\ Scenario = "incomplete-recovery" /\ phase = "done" /\ call = 3 /\ Len(history) = 2
      /\ history[1] = TransitionGood /\ history[2] = TransitionGood
      /\ current = TransitionGood /\ consumer = TransitionGood /\ publication = 995
      /\ publicationHistory[1] = 995 /\ publicationHistory[2] = 995)
====
