---- MODULE AssessmentBedrockSpend ----
EXTENDS Naturals, Sequences, FiniteSets

Models == {"model-a", "model-b"}
Amounts == 1..4
VARIABLES phase, lineCount, knownTotals, knownSpend, unknownSpend,
    unmatchedResourceSpend, complete, lastPublicationSuccessful
vars == <<phase, lineCount, knownTotals, knownSpend, unknownSpend,
    unmatchedResourceSpend, complete, lastPublicationSuccessful>>

BedrockTotal == knownSpend + unknownSpend

Init ==
  /\ phase = "start"
  /\ lineCount = 0
  /\ knownTotals = [model \in Models |-> 0]
  /\ knownSpend = 0
  /\ unknownSpend = 0
  /\ unmatchedResourceSpend = 0
  /\ complete = TRUE
  /\ lastPublicationSuccessful = FALSE

AcceptKnown ==
  /\ phase \in {"start", "accepting"}
  /\ lineCount < 2
  /\ \E model \in Models, amount \in Amounts, resourceMatched \in BOOLEAN :
      /\ knownTotals' = [knownTotals EXCEPT ![model] = @ + amount]
      /\ knownSpend' = knownSpend + amount
      /\ unmatchedResourceSpend' = unmatchedResourceSpend +
          IF resourceMatched THEN 0 ELSE amount
      /\ lineCount' = lineCount + 1
      /\ phase' = "accepting"
      /\ complete' = TRUE
      /\ lastPublicationSuccessful' = TRUE
      /\ UNCHANGED <<unknownSpend>>

AcceptMissingAfterKnown ==
  /\ phase = "accepting"
  /\ lineCount < 2
  /\ \E amount \in Amounts :
      /\ unknownSpend' = unknownSpend + amount
      /\ lineCount' = lineCount + 1
      /\ phase' = "done"
      /\ complete' = FALSE
      /\ lastPublicationSuccessful' = FALSE
      /\ UNCHANGED <<knownTotals, knownSpend, unmatchedResourceSpend>>

Finish ==
  /\ phase = "accepting"
  /\ phase' = "done"
  /\ UNCHANGED <<lineCount, knownTotals, knownSpend, unknownSpend,
      unmatchedResourceSpend, complete, lastPublicationSuccessful>>

Next == AcceptKnown \/ AcceptMissingAfterKnown \/ Finish
    \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"start", "accepting", "done"}
  /\ lineCount \in 0..2
  /\ knownTotals \in [Models -> 0..8]
  /\ knownSpend \in 0..8
  /\ unknownSpend \in 0..4
  /\ unmatchedResourceSpend \in 0..8
  /\ complete \in BOOLEAN
  /\ lastPublicationSuccessful \in BOOLEAN

SpendConservation ==
  /\ knownSpend = knownTotals["model-a"] + knownTotals["model-b"]
  /\ unmatchedResourceSpend <= knownSpend
  /\ BedrockTotal = knownSpend + unknownSpend

PublicationHonest ==
  /\ (phase = "done" /\ unknownSpend > 0) =>
      ~complete /\ ~lastPublicationSuccessful
  /\ (phase = "done" /\ unknownSpend = 0 /\ lineCount > 0) =>
      complete /\ lastPublicationSuccessful
  /\ unknownSpend > 0 => lineCount = 2 /\ knownSpend > 0

ReachedHappy ==
  /\ phase = "done"
  /\ lineCount = 2
  /\ knownTotals["model-a"] = 7
  /\ knownSpend = 7
  /\ unknownSpend = 0
  /\ unmatchedResourceSpend = 0
  /\ complete
  /\ lastPublicationSuccessful

ReachedFailure ==
  /\ phase = "done"
  /\ lineCount = 2
  /\ knownSpend > 0
  /\ unknownSpend > 0
  /\ BedrockTotal = knownSpend + unknownSpend
  /\ ~complete
  /\ ~lastPublicationSuccessful

ReachedEdge ==
  /\ phase = "done"
  /\ lineCount = 1
  /\ knownSpend > 0
  /\ unmatchedResourceSpend = knownSpend
  /\ unknownSpend = 0
  /\ BedrockTotal = knownSpend
  /\ complete

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
