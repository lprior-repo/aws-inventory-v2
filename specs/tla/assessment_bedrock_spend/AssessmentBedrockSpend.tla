---- MODULE AssessmentBedrockSpend ----
EXTENDS Naturals, Sequences, FiniteSets

Models == {"model-a", "model-b"}
Accounts == {"account-a", "account-b"}
Resources == {"resource-a", "resource-b"}
GroupKeys == Models \X Accounts \X Resources
Amounts == 1..4
VARIABLES phase, lineCount, knownTotals, knownSpend, unknownSpend,
    unmatchedResourceSpend, complete, lastPublicationSuccessful, recovered
vars == <<phase, lineCount, knownTotals, knownSpend, unknownSpend,
    unmatchedResourceSpend, complete, lastPublicationSuccessful, recovered>>

BedrockTotal == knownSpend + unknownSpend

Init ==
  /\ phase = "start"
  /\ lineCount = 0
  /\ knownTotals = [group \in GroupKeys |-> 0]
  /\ knownSpend = 0
  /\ unknownSpend = 0
  /\ unmatchedResourceSpend = 0
  /\ complete = TRUE
  /\ lastPublicationSuccessful = FALSE
  /\ recovered = FALSE

AcceptKnown ==
  /\ phase \in {"start", "accepting"}
  /\ lineCount < 2
  /\ \E model \in Models, account \in Accounts, resource \in Resources,
        amount \in Amounts, resourceMatched \in BOOLEAN :
      /\ knownTotals' = [knownTotals EXCEPT ![<<model, account, resource>>] = @ + amount]
      /\ knownSpend' = knownSpend + amount
      /\ unmatchedResourceSpend' = unmatchedResourceSpend +
          IF resourceMatched THEN 0 ELSE amount
      /\ lineCount' = lineCount + 1
      /\ phase' = "accepting"
  /\ complete' = complete
  /\ lastPublicationSuccessful' = FALSE
  /\ UNCHANGED <<unknownSpend, recovered>>

AcceptMissingAfterKnown ==
  /\ phase = "accepting"
  /\ recovered = FALSE
  /\ lineCount < 2
  /\ \E amount \in Amounts :
      /\ unknownSpend' = unknownSpend + amount
      /\ lineCount' = lineCount + 1
      /\ phase' = "done"
      /\ complete' = FALSE
      /\ lastPublicationSuccessful' = FALSE
      /\ UNCHANGED <<knownTotals, knownSpend, unmatchedResourceSpend, recovered>>

Finish ==
  /\ phase = "accepting"
  /\ lineCount > 0
  /\ phase' = "done"
  /\ lastPublicationSuccessful' = complete
  /\ UNCHANGED <<lineCount, knownTotals, knownSpend, unknownSpend,
      unmatchedResourceSpend, complete, recovered>>

Recover ==
  /\ recovered = FALSE
  /\ phase = "done"
  /\ unknownSpend > 0
  /\ recovered' = TRUE
  /\ phase' = "start"
  /\ lineCount' = 0
  /\ knownTotals' = [group \in GroupKeys |-> 0]
  /\ knownSpend' = 0
  /\ unknownSpend' = 0
  /\ unmatchedResourceSpend' = 0
  /\ complete' = TRUE
  /\ lastPublicationSuccessful' = FALSE

Next == AcceptKnown \/ AcceptMissingAfterKnown \/ Finish \/ Recover
    \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"start", "accepting", "done"}
  /\ lineCount \in 0..2
  /\ knownTotals \in [GroupKeys -> 0..8]
  /\ knownSpend \in 0..8
  /\ unknownSpend \in 0..4
  /\ unmatchedResourceSpend \in 0..8
  /\ complete \in BOOLEAN
  /\ lastPublicationSuccessful \in BOOLEAN
  /\ recovered \in BOOLEAN

SpendConservation ==
  /\ knownSpend = knownTotals[<<"model-a", "account-a", "resource-a">>]
      + knownTotals[<<"model-a", "account-a", "resource-b">>]
      + knownTotals[<<"model-a", "account-b", "resource-a">>]
      + knownTotals[<<"model-a", "account-b", "resource-b">>]
      + knownTotals[<<"model-b", "account-a", "resource-a">>]
      + knownTotals[<<"model-b", "account-a", "resource-b">>]
      + knownTotals[<<"model-b", "account-b", "resource-a">>]
      + knownTotals[<<"model-b", "account-b", "resource-b">>]
  /\ unmatchedResourceSpend <= knownSpend
  /\ BedrockTotal = knownSpend + unknownSpend

PublicationHonest ==
  /\ (phase = "done" /\ unknownSpend > 0) =>
      ~complete /\ ~lastPublicationSuccessful
  /\ (phase = "done" /\ unknownSpend = 0 /\ lineCount > 0) =>
      complete /\ lastPublicationSuccessful
  /\ unknownSpend > 0 => ~complete /\ ~lastPublicationSuccessful
  /\ recovered => phase = "start" \/ phase = "accepting"
      \/ (phase = "done" /\ complete /\ lastPublicationSuccessful)

ReachedHappy ==
  /\ phase = "done"
  /\ lineCount = 2
  /\ knownTotals[<<"model-a", "account-a", "resource-a">>] = 7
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
ReachedDimensions ==
  /\ phase = "done"
  /\ lineCount = 2
  /\ knownSpend > 0
  /\ \E model \in Models, accountA \in Accounts, accountB \in Accounts,
        resourceA \in Resources, resourceB \in Resources :
      /\ <<accountA, resourceA>> # <<accountB, resourceB>>
      /\ knownTotals[<<model, accountA, resourceA>>] > 0
      /\ knownTotals[<<model, accountB, resourceB>>] > 0
NotReachedDimensions == ~ReachedDimensions
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

ReachedRecovery ==
  /\ recovered
  /\ phase = "done"
  /\ lineCount = 1
  /\ knownSpend > 0
  /\ unknownSpend = 0
  /\ complete
  /\ lastPublicationSuccessful
NotReachedRecovery == ~ReachedRecovery
====
