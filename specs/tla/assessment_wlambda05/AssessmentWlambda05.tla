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
Threshold == 100
AliasThreshold == 45
RetentionDays == 30
MissingRate == -1
Rates(x86, arm) == [x86Rate |-> x86, armRate |-> arm]
FullRates == Rates(3, 2)
NoArmRates == Rates(3, MissingRate)

X86Fn(duration, requests, share) ==
    [arch |-> "x86_64", duration |-> duration, requests |-> requests,
     share |-> share, aliasState |-> "unobserved", aliasAge |-> -1]
ArmFn(duration, requests, share) ==
    [arch |-> "arm64", duration |-> duration, requests |-> requests,
     share |-> share, aliasState |-> "unobserved", aliasAge |-> -1]
AliasFn(state, age) ==
    [arch |-> "arm64", duration |-> -1, requests |-> -1,
     share |-> -1, aliasState |-> state, aliasAge |-> age]

\* Public consumer inputs have no rates. Separate helper fixtures below model
\* only the private classify_with_rates arithmetic.
RateDomain == {MissingRate, 2, 3}

Input(check, fn, bindingMatches) ==
    [check |-> check, fn |-> fn, bindingMatches |-> bindingMatches,
     threshold |-> Threshold, aliasThreshold |-> AliasThreshold,
     retentionDays |-> RetentionDays]

ArchInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE)
BoundaryInput == Input("arch-price-delta", X86Fn(100, 10000, 10000), TRUE)
BelowInput == Input("arch-price-delta", X86Fn(100, 10000, 5000), TRUE)
NoArmInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE)
StaleBindingInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), FALSE)
ArmInput == Input("arch-price-delta", ArmFn(200, 10000, 10000), TRUE)
RecoveredArchInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE)
AliasInput == Input("expired-test-alias", AliasFn("expired-test", 60), TRUE)
ArchDuplicateInput == ArchInput
AliasDuplicateInput == AliasInput
YoungAliasInput == Input("expired-test-alias", AliasFn("expired-test", 29), TRUE)
AliasNearThresholdInput == Input("expired-test-alias", AliasFn("expired-test", 44), TRUE)
AliasAtThresholdInput == Input("expired-test-alias", AliasFn("expired-test", 45), TRUE)
ActiveAliasInput == Input("expired-test-alias", AliasFn("active", 44), TRUE)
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

\* Explicit rates belong only to the private test helper, not consumer inputs.
HelperDelta(input, rates) ==
    input.fn.duration * input.fn.share *
        (rates.x86Rate - rates.armRate) \div 10000

HelperClassify(input, rates) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF input.check = "expired-test-alias"
    THEN IF input.fn.aliasAge < 0
         THEN "not-assessed"
         ELSE IF input.fn.aliasAge < input.aliasThreshold \/ input.fn.aliasAge < input.retentionDays
              THEN "not-eligible"
              ELSE "below-threshold"
    ELSE IF input.fn.duration = -1 \/ input.fn.requests = -1 \/ input.fn.share = -1
         THEN "not-assessed"
         ELSE IF input.fn.duration < 0 \/ input.fn.requests < 0 \/
                 input.fn.share < 0 \/ input.fn.share > 10000
              THEN "not-assessed"
              ELSE IF rates.x86Rate = MissingRate \/ rates.armRate = MissingRate
                   THEN "not-assessed"
                   ELSE IF HelperDelta(input, rates) > 0 /\
                           HelperDelta(input, rates) >= input.threshold
                        THEN "priced"
                        ELSE "below-threshold"

TestHelperClassify(input, rates) == HelperClassify(input, rates)
TestHelperSavings(input, rates) ==
    IF TestHelperClassify(input, rates) = "priced" THEN HelperDelta(input, rates) ELSE 0

TestHelperArithmeticWitness ==
    /\ TestHelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperDelta(ArchInput, FullRates) = 200

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF input.check = "expired-test-alias"
    THEN IF input.fn.aliasAge = -1
         THEN "not-assessed"
         ELSE IF input.fn.aliasAge < 0
              THEN "not-assessed"
              ELSE IF input.fn.aliasAge < input.aliasThreshold \/ input.fn.aliasAge < input.retentionDays
                   THEN "not-eligible"
                   ELSE "below-threshold"
    ELSE IF input.fn.duration = -1
         THEN "not-assessed"
         ELSE IF input.fn.requests = -1
              THEN "not-assessed"
              ELSE IF input.fn.share = -1
                   THEN "not-assessed"
         ELSE IF input.fn.duration < 0 \/ input.fn.share < 0 \/ input.fn.share > 10000
              THEN "not-assessed"
              ELSE "not-assessed"

\* Raw* names identify the private test-only classifier, not public projection.
RawClassify(input) == TestHelperClassify(input, FullRates)
RawPricedSavings(input) == TestHelperSavings(input, FullRates)
Delta(input) == 0

PricedSavings(input) == 0

BoundResult(input) ==
    IF input.bindingMatches THEN Result(input)
    ELSE [classification |-> "not-assessed", savings |-> 0, input |-> input]

Result(input) ==
     [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible", savings |-> 0,
     input |-> Input("", AliasFn("unobserved", -1), FALSE)]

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
         /\ input.fn.aliasAge \in {-1, 29, 44, 45, 60}
         /\ input.threshold = Threshold
         /\ input.aliasThreshold = AliasThreshold
         /\ input.retentionDays = RetentionDays

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        ((Eligible(input) /\ ~RetentionBlocked(input)) <=> Classify(input) # "not-eligible")
    /\ Classify(ArmInput) = "not-eligible"
    /\ Classify(ActiveAliasInput) = "not-eligible"
    /\ Classify(ArchInput) = "not-assessed"
    /\ Classify(AliasInput) = "below-threshold"
    /\ Classify(YoungAliasInput) = "not-eligible"
    /\ Classify(AliasNearThresholdInput) = "not-eligible"
    /\ Classify(AliasAtThresholdInput) = "below-threshold"
    /\ Classify(ActiveAliasInput) = "not-eligible"

ThresholdEitherSide ==
    /\ HelperDelta(ArchInput, FullRates) = 200
    /\ HelperDelta(BoundaryInput, FullRates) = 100
    /\ HelperDelta(BelowInput, FullRates) = 50
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperClassify(BoundaryInput, FullRates) = "priced"
    /\ HelperClassify(BelowInput, FullRates) = "below-threshold"
    /\ HelperClassify(NoArmInput, NoArmRates) = "not-assessed"
    /\ Classify(ArchInput) = "not-assessed"
    /\ Classify(BoundaryInput) = "not-assessed"
    /\ Classify(BelowInput) = "not-assessed"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ TestHelperClassify(NoArmInput, NoArmRates) = "not-assessed"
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

PublicArchNeverPrices ==
    \A input \in AllInputs :
        input.check = "arch-price-delta" =>
            Classify(input) = "not-assessed" /\ PricedSavings(input) = 0

HelperSavingsEqualsDelta ==
    /\ TestHelperSavings(ArchInput, FullRates) = 200
    /\ TestHelperSavings(BoundaryInput, FullRates) = 100
    /\ TestHelperSavings(BelowInput, FullRates) = 0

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
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperDelta(ArchInput, FullRates) = 200
    /\ history[1] = BoundResult(ArchInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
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
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperClassify(NoArmInput, NoArmRates) = "not-assessed"
    /\ history[1] = BoundResult(ArchInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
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
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperDelta(ArchInput, FullRates) = 200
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
            result.classification = "not-assessed" /\ result.savings = 0)
    /\ \A result \in DeduplicatedConsumerResults :
        (result.check = "expired-test-alias" =>
            result.classification = "below-threshold" /\ result.savings = 0)
    /\ consumer_history[1].classification = "not-assessed"
    /\ history[2].classification = "not-assessed"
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
    /\ HelperClassify(BoundaryInput, FullRates) = "priced"
    /\ HelperDelta(BoundaryInput, FullRates) = Threshold
    /\ history[1] = BoundResult(BoundaryInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ PricedSavings(BoundaryInput) = 0
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<>>

BindingWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ history[2] = BoundResult(StaleBindingInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumer_history[2].classification = "not-assessed"
    /\ history[3] = BoundResult(RecoveredArchInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ publication = <<>>

RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperClassify(StaleBindingInput, FullRates) = "priced"
    /\ HelperClassify(RecoveredArchInput, FullRates) = "priced"
    /\ history[1] = BoundResult(ArchInput)
    /\ history[1].classification = "not-assessed"
    /\ history[2] = BoundResult(StaleBindingInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumer_history[2].classification = "not-assessed"
    /\ consumer_history[2].savings = 0
    /\ history[3] = Result(RecoveredArchInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedAliasEdge == ~AliasEdgeWitness
NotReachedDuplicate == ~DuplicateWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
====
