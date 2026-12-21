---- MODULE AssessmentWlambda05 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "alias-edge", "duplicate"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwlambda05"
CurInputID == "aws-inventory-v2-aiwlambda04"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"arch-price-delta", "expired-test-alias"}
Architectures == {"x86_64", "arm64"}
AliasStates == {"active", "expired-test", "unobserved"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 2, 3}

Threshold == 100
AliasThreshold == 45
RetentionDays == 30

X86Fn(duration, requests, share) ==
    [arch |-> "x86_64", duration |-> duration, requests |-> requests,
     share |-> share, aliasState |-> "unobserved", aliasAge |-> -1]
ArmFn(duration, requests, share) ==
    [arch |-> "arm64", duration |-> duration, requests |-> requests,
     share |-> share, aliasState |-> "unobserved", aliasAge |-> -1]
AliasFn(state, age) ==
    [arch |-> "arm64", duration |-> -1, requests |-> -1,
     share |-> -1, aliasState |-> state, aliasAge |-> age]

Rates(x86, arm) == [x86Rate |-> x86, armRate |-> arm]
FullRates == Rates(3, 2)
NoArmRates == Rates(3, MissingRate)

Input(check, fn, rates, bindingMatches) ==
    [check |-> check, fn |-> fn, rates |-> rates, bindingMatches |-> bindingMatches,
     threshold |-> Threshold, aliasThreshold |-> AliasThreshold,
     retentionDays |-> RetentionDays]

ArchInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), FullRates, TRUE)
BoundaryInput == Input("arch-price-delta", X86Fn(100, 10000, 10000), FullRates, TRUE)
BelowInput == Input("arch-price-delta", X86Fn(100, 10000, 5000), FullRates, TRUE)
NoArmInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), NoArmRates, TRUE)
StaleBindingInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), FullRates, FALSE)
ArmInput == Input("arch-price-delta", ArmFn(200, 10000, 10000), FullRates, TRUE)
RecoveredArchInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), FullRates, TRUE)
AliasInput == Input("expired-test-alias", AliasFn("expired-test", 60), FullRates, TRUE)
ArchDuplicateInput == ArchInput
AliasDuplicateInput == AliasInput
YoungAliasInput == Input("expired-test-alias", AliasFn("expired-test", 29), FullRates, TRUE)
AliasNearThresholdInput == Input("expired-test-alias", AliasFn("expired-test", 44), FullRates, TRUE)
AliasAtThresholdInput == Input("expired-test-alias", AliasFn("expired-test", 45), FullRates, TRUE)
ActiveAliasInput == Input("expired-test-alias", AliasFn("active", 44), FullRates, TRUE)
AllInputs == {ArchInput, ArchDuplicateInput, BoundaryInput, BelowInput, NoArmInput,
              StaleBindingInput, ArmInput, AliasInput, AliasDuplicateInput,
              YoungAliasInput, AliasNearThresholdInput, AliasAtThresholdInput,
              ActiveAliasInput, RecoveredArchInput}

Eligible(input) ==
    IF input.check = "arch-price-delta" THEN input.fn.arch = "x86_64"
    ELSE IF input.check = "expired-test-alias" THEN input.fn.aliasState = "expired-test"
    ELSE FALSE

RetentionBlocked(input) ==
    /\ input.check = "expired-test-alias"
    /\ input.fn.aliasState = "expired-test"
    /\ input.fn.aliasAge >= 0
    /\ (input.fn.aliasAge < input.aliasThreshold \/ input.fn.aliasAge < input.retentionDays)

RatesPresent(input) ==
    /\ input.rates.x86Rate # MissingRate
    /\ input.rates.armRate # MissingRate

Delta(input) ==
    LET numerator ==
        input.fn.duration * input.fn.share * (input.rates.x86Rate - input.rates.armRate)
    IN numerator \div 10000

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF input.check = "expired-test-alias"
    THEN IF input.fn.aliasState # "expired-test"
         THEN "not-eligible"
         ELSE IF input.fn.aliasAge = -1
              THEN "not-assessed"
              ELSE IF input.fn.aliasAge < input.aliasThreshold \/ input.fn.aliasAge < input.retentionDays
                   THEN "not-eligible"
                   ELSE "below-threshold"
    ELSE IF input.fn.arch # "x86_64"
         THEN "not-eligible"
         ELSE IF input.fn.duration = -1
              THEN "not-assessed"
              ELSE IF input.fn.requests = -1
                   THEN "not-assessed"
                   ELSE IF input.fn.share = -1
                        THEN "not-assessed"
                        ELSE IF input.fn.duration < 0 \/ input.fn.share < 0 \/ input.fn.share > 10000
                             THEN "not-assessed"
                             ELSE IF ~RatesPresent(input)
                                  THEN "not-assessed"
                                  ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
                                       THEN "priced"
                                       ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0

BoundResult(input) ==
    IF input.bindingMatches THEN Result(input)
    ELSE [classification |-> "not-assessed", savings |-> 0, input |-> input]

Result(input) ==
     [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible", savings |-> 0,
     input |-> Input("", AliasFn("unobserved", -1), Rates(MissingRate, MissingRate), FALSE)]

ConsumerResult(input) ==
    IF input.check = "" THEN NoResult
    ELSE IF input.bindingMatches THEN Result(input)
    ELSE [classification |-> "not-assessed", savings |-> 0, input |-> input]

DeduplicatedConsumerResults ==
    { [check |-> consumer_history[i].input.check,
       classification |-> consumer_history[i].classification,
       savings |-> consumer_history[i].savings] : i \in 1..Len(consumer_history) }


Calls ==
    CASE Scenario = "happy" -> <<ArchInput, AliasInput>>
      [] Scenario = "failure" -> <<ArchInput, NoArmInput>>
      [] Scenario = "edge" -> <<BoundaryInput>>
      [] Scenario = "recovery" -> <<ArchInput, StaleBindingInput, RecoveredArchInput>>
      [] Scenario = "alias-edge" ->
          <<AliasNearThresholdInput, AliasAtThresholdInput, ActiveAliasInput>>
      [] Scenario = "duplicate" ->
          <<ArchInput, ArchDuplicateInput, AliasInput, AliasDuplicateInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult}
    \cup {Result(i) : i \in AllInputs}
    \cup {BoundResult(i) : i \in AllInputs}
    \cup {[classification |-> "not-assessed", savings |-> 0, input |-> i] : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, consumer_history, publication
vars == <<phase, call, public_result, consumer_result, history, consumer_history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ consumer_history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == BoundResult(Calls[call])
       IN /\ public_result' = BoundResult(Calls[call])
          /\ consumer_result' = ConsumerResult(Calls[call])
          /\ history' = Append(history, BoundResult(Calls[call]))
          /\ consumer_history' = Append(consumer_history, ConsumerResult(Calls[call]))
          /\ publication' = IF ConsumerResult(Calls[call]).classification = "priced"
                            THEN <<ConsumerResult(Calls[call]).savings>>
                            ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ consumer_history \in Seq(ResultDomain)
    /\ Len(consumer_history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..100000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.fn.arch \in Architectures
         /\ input.bindingMatches \in BOOLEAN
         /\ input.fn.aliasState \in AliasStates
         /\ input.rates.x86Rate \in RateDomain
         /\ input.rates.armRate \in RateDomain
         /\ input.threshold = Threshold
         /\ input.aliasThreshold = AliasThreshold
         /\ input.retentionDays = RetentionDays

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        ((Eligible(input) /\ ~RetentionBlocked(input)) <=> Classify(input) # "not-eligible")
    /\ Classify(ArmInput) = "not-eligible"
    /\ Classify(ActiveAliasInput) = "not-eligible"
    /\ Classify(ArchInput) = "priced"
    /\ Classify(AliasInput) = "below-threshold"
    /\ Classify(YoungAliasInput) = "not-eligible"
    /\ Classify(AliasNearThresholdInput) = "not-eligible"
    /\ Classify(AliasAtThresholdInput) = "below-threshold"
    /\ Classify(ActiveAliasInput) = "not-eligible"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (input.check = "arch-price-delta" /\ Eligible(input) /\ RatesPresent(input) =>
            (Classify(input) = "priced" <=> Delta(input) > 0 /\ Delta(input) >= input.threshold)
            /\ (Classify(input) = "below-threshold" <=> ~(Delta(input) > 0 /\ Delta(input) >= input.threshold)))
    /\ Delta(ArchInput) = 200
    /\ Delta(BoundaryInput) = 100
    /\ Delta(BelowInput) = 50
    /\ Classify(BoundaryInput) = "priced"
    /\ Classify(BelowInput) = "below-threshold"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(NoArmInput) = "not-assessed"
    /\ PricedSavings(NoArmInput) = 0

AliasNeverPrices ==
    \A input \in AllInputs :
        (input.check = "expired-test-alias" =>
            Classify(input) \notin {"priced"} /\ PricedSavings(input) = 0)
    /\ Classify(AliasInput) = "below-threshold"
    /\ Classify(AliasNearThresholdInput) = "not-eligible"
    /\ Classify(AliasAtThresholdInput) = "below-threshold"
    /\ Classify(ActiveAliasInput) = "not-eligible"

RetentionGuardsAlias ==
    /\ (Classify(YoungAliasInput) = "not-eligible")
    /\ (AliasFn("expired-test", 29).aliasAge < RetentionDays)
    /\ (AliasFn("expired-test", 30).aliasAge >= RetentionDays)
    /\ (AliasFn("expired-test", 29).aliasAge < AliasThreshold)
    /\ (AliasFn("expired-test", 44).aliasAge >= RetentionDays)
    /\ (AliasFn("expired-test", 44).aliasAge < AliasThreshold)
    /\ (Classify(AliasNearThresholdInput) = "not-eligible")
    /\ (AliasNearThresholdInput.fn.aliasAge < AliasThreshold)
    /\ (AliasNearThresholdInput.fn.aliasAge >= RetentionDays)
    /\ (Classify(ActiveAliasInput) = "not-eligible")
    /\ (ActiveAliasInput.fn.aliasAge < AliasThreshold)
    /\ (ActiveAliasInput.fn.aliasAge = AliasNearThresholdInput.fn.aliasAge)
    /\ (Classify(AliasAtThresholdInput) = "below-threshold")
    /\ (AliasAtThresholdInput.fn.aliasAge >= AliasThreshold)
    /\ (AliasAtThresholdInput.fn.aliasAge >= RetentionDays)

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ (phase = "ready" => Len(consumer_history) = call - 1)
    /\ (phase = "done" => Len(consumer_history) = call)
    /\ \A i \in 1..Len(history) : history[i] = BoundResult(Calls[i])
    /\ \A i \in 1..Len(consumer_history) : consumer_history[i] = ConsumerResult(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(consumer_history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ (Scenario = "recovery" /\ Len(history) >= 2 =>
        history[1] = BoundResult(ArchInput) /\ history[2] = BoundResult(StaleBindingInput))
    /\ (Scenario = "recovery" /\ Len(history) = 3 =>
        history[3] = BoundResult(RecoveredArchInput))

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = ConsumerResult(public_result.input)
    /\ (Len(history) > 0 => consumer_result = ConsumerResult(history[Len(history)].input))
    /\ Len(history) = Len(consumer_history)

BindingRejectsMismatch ==
    \A input \in AllInputs :
        ~input.bindingMatches =>
            ConsumerResult(input).classification = "not-assessed"
            /\ ConsumerResult(input).savings = 0

NoUnverifiedPublication ==
    /\ (consumer_result.classification = "not-assessed" => publication = <<>>)
    /\ (consumer_result.classification = "not-eligible" => publication = <<>>)
    /\ (consumer_result.classification = "below-threshold" => publication = <<>>)
    /\ (consumer_result.classification = "priced" => publication = <<consumer_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = BoundResult(ArchInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[2] = Result(AliasInput)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = BoundResult(ArchInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[2] = Result(NoArmInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

DuplicateWitness ==
    /\ Scenario = "duplicate"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ ArchDuplicateInput = ArchInput
    /\ AliasDuplicateInput = AliasInput
    /\ history[1] = Result(ArchInput)
    /\ history[2] = Result(ArchDuplicateInput)
    /\ history[3] = Result(AliasInput)
    /\ history[4] = Result(AliasDuplicateInput)
    /\ consumer_history[1] = ConsumerResult(ArchInput)
    /\ consumer_history[2] = ConsumerResult(ArchDuplicateInput)
    /\ consumer_history[3] = ConsumerResult(AliasInput)
    /\ consumer_history[4] = ConsumerResult(AliasDuplicateInput)
    /\ consumer_history[1].input = consumer_history[2].input
    /\ consumer_history[3].input = consumer_history[4].input
    /\ Cardinality(DeduplicatedConsumerResults) = 2
    /\ \A result \in DeduplicatedConsumerResults :
        (result.check = "arch-price-delta" =>
            result.classification = "priced" /\ result.savings = 200)
    /\ \A result \in DeduplicatedConsumerResults :
        (result.check = "expired-test-alias" =>
            result.classification = "below-threshold" /\ result.savings = 0)
    /\ consumer_history[1].classification = "priced"
    /\ history[2].classification = "priced"
    /\ history[3].classification = "below-threshold"
    /\ history[4].classification = "below-threshold"
    /\ Len(publication) = 0

AliasEdgeWitness ==
    /\ Scenario = "alias-edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(AliasNearThresholdInput)
    /\ history[1].classification = "not-eligible"
    /\ history[1].savings = 0
    /\ history[2] = Result(AliasAtThresholdInput)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ history[3] = Result(ActiveAliasInput)
    /\ history[3].classification = "not-eligible"
    /\ history[3].savings = 0
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = BoundResult(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ Delta(BoundaryInput) = Threshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<100>>

BindingWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ history[2] = BoundResult(StaleBindingInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumer_history[2].classification = "not-assessed"
    /\ history[3] = BoundResult(RecoveredArchInput)
    /\ history[3].classification = "priced"
    /\ publication = <<200>>

RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = BoundResult(ArchInput)
    /\ history[1].classification = "priced"
    /\ history[2] = BoundResult(StaleBindingInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumer_history[2].classification = "not-assessed"
    /\ consumer_history[2].savings = 0
    /\ history[3] = Result(RecoveredArchInput)
    /\ history[3].classification = "priced"
    /\ history[3].savings = 200
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<200>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedAliasEdge == ~AliasEdgeWitness
NotReachedDuplicate == ~DuplicateWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
====
