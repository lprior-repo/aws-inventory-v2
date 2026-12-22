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
MissingRate == -999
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

RateDomain == {MissingRate, -2, -1, 0, 2, 3}

InputWithPolicy(check, fn, bindingMatches, threshold, aliasThreshold, retentionDays) ==
    [check |-> check, fn |-> fn, bindingMatches |-> bindingMatches,
     subject |-> "function-1", source |-> "lambda:ListAliases", stableId |-> 1,
     threshold |-> threshold, aliasThreshold |-> aliasThreshold,
     retentionDays |-> retentionDays]

Input(check, fn, bindingMatches) ==
    InputWithPolicy(check, fn, bindingMatches, Threshold, AliasThreshold, RetentionDays)

ArchInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE)
BoundaryInput == Input("arch-price-delta", X86Fn(100, 10000, 10000), TRUE)
BelowInput == Input("arch-price-delta", X86Fn(100, 10000, 5000), TRUE)
NoArmInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE)
StaleBindingInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), FALSE)
ArmInput == Input("arch-price-delta", ArmFn(200, 10000, 10000), TRUE)
RecoveredArchInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE)
AliasInput == Input("expired-test-alias", AliasFn("expired-test", 60), TRUE)
ArchInvalidBindingAliasInput == Input("expired-test-alias", AliasFn("expired-test", 60), FALSE)
ArchDuplicateInput == Input("arch-price-delta", X86Fn(100, 10000, 10000), TRUE)
ArchDistinctDuplicateInput == Input("arch-price-delta", X86Fn(300, 10000, 10000), TRUE)
AliasDuplicateInput == AliasInput
AliasInvalidBindingInput == Input("expired-test-alias", AliasFn("expired-test", 60), FALSE)
YoungAliasInput == Input("expired-test-alias", AliasFn("expired-test", 29), TRUE)
AliasNearThresholdInput == Input("expired-test-alias", AliasFn("expired-test", 44), TRUE)
AliasAtThresholdInput == Input("expired-test-alias", AliasFn("expired-test", 45), TRUE)
ActiveAliasInput == Input("expired-test-alias", AliasFn("active", 44), TRUE)
BatchInputs == <<ArchInput, ArchDuplicateInput, AliasInput, AliasDuplicateInput>>
DuplicateStaleFirst == <<StaleBindingInput, ArchInput>>
DuplicateStaleLast == <<ArchInput, StaleBindingInput>>
BatchKey(input) == <<input.check, input.subject, input.source, input.stableId>>

MissingDurationInput == Input("arch-price-delta", X86Fn(-1, 10000, 10000), TRUE)
MissingRequestsInput == Input("arch-price-delta", X86Fn(200, -1, 10000), TRUE)
MissingShareInput == Input("arch-price-delta", X86Fn(200, 10000, -1), TRUE)
InvalidQuantityInput == Input("arch-price-delta", X86Fn(-2, 10000, 10000), TRUE)
InvalidShareInput == Input("arch-price-delta", X86Fn(200, 10000, 10001), TRUE)
InvalidPolicyArchInput == InputWithPolicy("arch-price-delta",
    X86Fn(200, 10000, 10000), TRUE, -1, AliasThreshold, RetentionDays)
MissingAliasAgeInput == Input("expired-test-alias", AliasFn("expired-test", -1), TRUE)
InvalidAliasAgeInput == Input("expired-test-alias", AliasFn("expired-test", -2), TRUE)
InvalidPolicyAliasInput == InputWithPolicy("expired-test-alias",
    AliasFn("expired-test", 60), TRUE, Threshold, -1, RetentionDays)
InvalidBindingArmInput == Input("arch-price-delta", ArmFn(200, 10000, 10000), FALSE)

MissingDurationPrecedenceInput == InputWithPolicy("arch-price-delta",
    X86Fn(-1, -2, 10001), TRUE, -1, -1, -1)
MissingRequestsPrecedenceInput == InputWithPolicy("arch-price-delta",
    X86Fn(200, -1, 10001), TRUE, -1, AliasThreshold, RetentionDays)
MissingSharePrecedenceInput == InputWithPolicy("arch-price-delta",
    X86Fn(200, 10000, -1), TRUE, -1, AliasThreshold, RetentionDays)
InvalidQuantityPrecedenceInput == InputWithPolicy("arch-price-delta",
    X86Fn(-2, 10000, 10000), TRUE, -1, AliasThreshold, RetentionDays)
MissingAliasAgePrecedenceInput == InputWithPolicy("expired-test-alias",
    AliasFn("expired-test", -1), TRUE, Threshold, -1, RetentionDays)
InvalidAliasAgePrecedenceInput == InputWithPolicy("expired-test-alias",
    AliasFn("expired-test", -2), TRUE, Threshold, -1, RetentionDays)

AllInputs == {ArchInput, ArchDuplicateInput, ArchDistinctDuplicateInput, BoundaryInput, BelowInput, NoArmInput,
              StaleBindingInput, ArmInput, AliasInput, AliasDuplicateInput,
              YoungAliasInput, AliasNearThresholdInput, AliasAtThresholdInput,
              ActiveAliasInput, ArchInvalidBindingAliasInput, RecoveredArchInput, MissingDurationInput,
              MissingRequestsInput, MissingShareInput, InvalidQuantityInput,
              InvalidShareInput, InvalidPolicyArchInput, MissingAliasAgeInput,
              InvalidAliasAgeInput, InvalidPolicyAliasInput, InvalidBindingArmInput,
              MissingDurationPrecedenceInput, MissingRequestsPrecedenceInput,
              MissingSharePrecedenceInput, InvalidQuantityPrecedenceInput,
              MissingAliasAgePrecedenceInput, InvalidAliasAgePrecedenceInput}
KeyDomain == {BatchKey(input) : input \in AllInputs}

Eligible(input) ==
    IF input.check = "arch-price-delta" THEN input.fn.arch = "x86_64"
    ELSE IF input.check = "expired-test-alias" THEN input.fn.aliasState = "expired-test"
    ELSE FALSE

RetentionBlocked(input) ==
    /\ input.check = "expired-test-alias"
    /\ input.fn.aliasState = "expired-test"
    /\ input.fn.aliasAge >= 0
    /\ (input.fn.aliasAge < input.aliasThreshold \/ input.fn.aliasAge < input.retentionDays)

PolicyValid(input) ==
    /\ input.threshold >= 0
    /\ input.aliasThreshold >= 0
    /\ input.retentionDays >= 0

ArchQuantityInvalid(input) ==
    \/ input.fn.duration < -1
    \/ input.fn.requests < -1
    \/ input.fn.share < -1
    \/ input.fn.share > 10000
    \/ input.fn.aliasAge < -1

RatesInvalid(rates) ==
    \/ (rates.x86Rate < 0 /\ rates.x86Rate # MissingRate)
    \/ (rates.armRate < 0 /\ rates.armRate # MissingRate)

RatesMissing(rates) ==
    \/ rates.x86Rate = MissingRate
    \/ rates.armRate = MissingRate

TruncateTowardZero(value, divisor) ==
    IF value >= 0 THEN value \div divisor
    ELSE 0 - ((0 - value) \div divisor)

HelperDelta(deltaInput, rates) ==
    TruncateTowardZero(
        (deltaInput.fn.duration * deltaInput.fn.share) * (rates.x86Rate - rates.armRate),
        10000)

HelperClassify(input, rates) ==
    IF input.check = "arch-price-delta" THEN
        IF input.fn.arch # "x86_64"
        THEN "not-eligible"
        ELSE IF input.fn.duration = -1
             THEN "not-assessed"
             ELSE IF input.fn.requests = -1
                  THEN "not-assessed"
                  ELSE IF input.fn.share = -1
                       THEN "not-assessed"
                       ELSE IF ArchQuantityInvalid(input)
                            THEN "not-assessed"
                            ELSE IF RatesInvalid(rates)
                                 THEN "not-assessed"
                                 ELSE IF ~PolicyValid(input)
                                      THEN "not-assessed"
                                      ELSE IF RatesMissing(rates)
                                           THEN "not-assessed"
                                           ELSE IF HelperDelta(input, rates) > 0 /\
                                                   HelperDelta(input, rates) >= input.threshold
                                                THEN "priced"
                                                ELSE "below-threshold"
    ELSE IF input.check = "expired-test-alias" THEN
        IF input.fn.aliasState # "expired-test"
        THEN "not-eligible"
        ELSE IF input.fn.aliasAge = -1
             THEN "not-assessed"
             ELSE IF input.fn.aliasAge < -1
                  THEN "not-assessed"
                  ELSE IF ~PolicyValid(input)
                       THEN "not-assessed"
                       ELSE IF input.fn.aliasAge < input.aliasThreshold \/
                               input.fn.aliasAge < input.retentionDays
                            THEN "not-eligible"
                            ELSE "below-threshold"
    ELSE "not-eligible"

TestHelperClassify(input, rates) == HelperClassify(input, rates)
TestHelperSavings(input, rates) ==
    IF TestHelperClassify(input, rates) = "priced" THEN HelperDelta(input, rates) ELSE 0

TestHelperArithmeticWitness ==
    /\ TestHelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperDelta(ArchInput, FullRates) = 200

Classify(input) ==
    IF input.check = "arch-price-delta" THEN
        IF input.fn.arch # "x86_64"
        THEN "not-eligible"
        ELSE IF input.fn.duration = -1
             THEN "not-assessed"
             ELSE IF input.fn.requests = -1
                  THEN "not-assessed"
                  ELSE IF input.fn.share = -1
                       THEN "not-assessed"
                       ELSE IF ArchQuantityInvalid(input)
                            THEN "not-assessed"
                            ELSE IF ~PolicyValid(input)
                                 THEN "not-assessed"
                                 ELSE "not-assessed"
    ELSE IF input.check = "expired-test-alias" THEN
        IF input.fn.aliasState # "expired-test"
        THEN "not-eligible"
        ELSE IF input.fn.aliasAge = -1
             THEN "not-assessed"
             ELSE IF input.fn.aliasAge < -1
                  THEN "not-assessed"
                  ELSE IF ~PolicyValid(input)
                       THEN "not-assessed"
                       ELSE IF input.fn.aliasAge < input.aliasThreshold \/
                               input.fn.aliasAge < input.retentionDays
                            THEN "not-eligible"
                            ELSE "below-threshold"
    ELSE "not-eligible"

Reason(input) ==
    IF Classify(input) # "not-assessed"
    THEN "none"
    ELSE IF input.check = "arch-price-delta" THEN
        IF input.fn.duration = -1
        THEN "missing-duration"
        ELSE IF input.fn.requests = -1
             THEN "missing-requests"
             ELSE IF input.fn.share = -1
                  THEN "missing-arch-share"
                  ELSE IF ArchQuantityInvalid(input)
                       THEN "invalid-quantity"
                       ELSE IF ~PolicyValid(input)
                            THEN "invalid-policy"
                            ELSE "missing-rate"
    ELSE IF input.check = "expired-test-alias" THEN
        IF input.fn.aliasAge = -1
        THEN "missing-alias-age"
        ELSE IF input.fn.aliasAge < -1
             THEN "invalid-quantity"
             ELSE IF ~PolicyValid(input)
                  THEN "invalid-policy"
                  ELSE "none"
    ELSE "none"

BoundReason(input) ==
    IF input.bindingMatches
    THEN Reason(input)
    ELSE IF Classify(input) = "not-eligible"
         THEN "none"
         ELSE "invalid-binding"

RawClassify(input) == TestHelperClassify(input, FullRates)
RawPricedSavings(input) == TestHelperSavings(input, FullRates)
Delta(input) == 0

PricedSavings(input) == 0

Result(input) ==
    [classification |-> Classify(input),
     reason |-> Reason(input),
     savings |-> PricedSavings(input),
     input |-> input]

UnboundResult(input) ==
    [classification |-> IF Classify(input) = "not-eligible"
                        THEN "not-eligible" ELSE "not-assessed",
     reason |-> BoundReason(input),
     savings |-> 0,
     input |-> input]

BoundResult(boundInput) ==
    IF boundInput.bindingMatches THEN Result(boundInput) ELSE UnboundResult(boundInput)

NoResult ==
    [classification |-> "not-eligible", reason |-> "none", savings |-> 0,
     input |-> Input("", AliasFn("unobserved", -1), FALSE)]

ConsumerResult(consumerInput) ==
    IF consumerInput.check = "" THEN NoResult
    ELSE BoundResult(consumerInput)

BatchConsumerResult(inputs, key) ==
    LET indexes == {index \in 1..Len(inputs) : BatchKey(inputs[index]) = key}
    IN IF indexes = {}
        THEN NoResult
        ELSE LET validIndexes == {index \in indexes : inputs[index].bindingMatches}
                 candidates == IF validIndexes # {} THEN validIndexes ELSE indexes
                 selected == CHOOSE index \in candidates :
                     \A later \in candidates : index <= later
             IN ConsumerResult(inputs[selected])

BatchConsumerResults(inputs) ==
    LET keys == {BatchKey(inputs[index]) : index \in 1..Len(inputs)} IN
        [key \in KeyDomain |-> BatchConsumerResult(inputs, key)]

BatchConsumer(inputBatch) == BatchConsumerResults(inputBatch)

Calls ==
    CASE Scenario = "happy" -> <<ArchInput, AliasInput>>
      [] Scenario = "failure" -> <<ArchInput, NoArmInput>>
      [] Scenario = "edge" -> <<BoundaryInput>>
      [] Scenario = "recovery" -> <<ArchInput, StaleBindingInput, RecoveredArchInput>>
      [] Scenario = "alias-edge" ->
          <<AliasNearThresholdInput, AliasAtThresholdInput, ActiveAliasInput, ArchInvalidBindingAliasInput>>
      [] Scenario = "duplicate" -> <<ArchInput, ArchDuplicateInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult}
    \cup {Result(i) : i \in AllInputs}
    \cup {BoundResult(i) : i \in AllInputs}
    \cup {UnboundResult(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, consumerHistory, publication, batch_result
vars == <<phase, call, public_result, consumer_result, history, consumerHistory, publication, batch_result>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ consumerHistory = <<>>
    /\ publication = <<>>
    /\ batch_result = [key \in KeyDomain |-> NoResult]

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ public_result' = BoundResult(Calls[call])
    /\ consumer_result' = ConsumerResult(Calls[call])
    /\ history' = Append(history, BoundResult(Calls[call]))
    /\ consumerHistory' = Append(consumerHistory, ConsumerResult(Calls[call]))
    /\ batch_result' = IF Scenario = "duplicate"
                        THEN BatchConsumer(BatchInputs)
                        ELSE [key \in KeyDomain |-> NoResult]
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
    /\ batch_result \in [KeyDomain -> ResultDomain]
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ consumerHistory \in Seq(ResultDomain)
    /\ Len(consumerHistory) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..100000} \cup {<<>>}

EvidenceTypes ==
    /\ \A evidence_input \in AllInputs :
         /\ evidence_input.check \in Checks
         /\ evidence_input.fn.arch \in Architectures
         /\ evidence_input.bindingMatches \in BOOLEAN
         /\ evidence_input.fn.aliasState \in AliasStates
         /\ evidence_input.fn.aliasAge \in {-2, -1, 29, 44, 45, 60}
         /\ evidence_input.threshold \in {-1, Threshold}
         /\ evidence_input.aliasThreshold \in {-1, AliasThreshold}
         /\ evidence_input.retentionDays \in {-1, RetentionDays}

EligibilityIsolatesCheck ==
    \A eligibility_input \in AllInputs :
        (~Eligible(eligibility_input) => Classify(eligibility_input) = "not-eligible")
    /\ (\A arch_check_input \in AllInputs :
        arch_check_input.check = "arch-price-delta" /\ Eligible(arch_check_input) =>
            Classify(arch_check_input) = "not-assessed")
    /\ (\A alias_check_input \in AllInputs :
        alias_check_input.check = "expired-test-alias" /\ Eligible(alias_check_input) /\ PolicyValid(alias_check_input) /\
         ~RetentionBlocked(alias_check_input) => Classify(alias_check_input) # "not-eligible")
    /\ Classify(ArmInput) = "not-eligible"
    /\ Classify(ActiveAliasInput) = "not-eligible"
    /\ Classify(ArchInput) = "not-assessed"
    /\ Classify(AliasInput) = "below-threshold"
    /\ Classify(YoungAliasInput) = "not-eligible"
    /\ Classify(AliasNearThresholdInput) = "not-eligible"
    /\ Classify(AliasAtThresholdInput) = "below-threshold"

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
    \A unknown_input \in AllInputs :
        Classify(unknown_input) = "not-assessed" => PricedSavings(unknown_input) = 0
    /\ TestHelperClassify(NoArmInput, NoArmRates) = "not-assessed"
    /\ PricedSavings(NoArmInput) = 0

AliasNeverPrices ==
    \A alias_input \in AllInputs :
        (alias_input.check = "expired-test-alias" =>
            RawClassify(alias_input) \notin {"priced"} /\ RawPricedSavings(alias_input) = 0)
    /\ Classify(AliasInput) = "below-threshold"
    /\ Classify(AliasNearThresholdInput) = "not-eligible"
    /\ Classify(AliasAtThresholdInput) = "below-threshold"
    /\ Classify(ActiveAliasInput) = "not-eligible"
    /\ \A consumer_alias_input \in AllInputs :
        (consumer_alias_input.check = "expired-test-alias" =>
            ConsumerResult(consumer_alias_input).classification # "priced" /\
            ConsumerResult(consumer_alias_input).savings = 0)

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
    \A arch_input \in AllInputs :
        arch_input.check = "arch-price-delta" =>
            Classify(arch_input) \in {"not-assessed", "not-eligible"} /\ PricedSavings(arch_input) = 0

PublicReasonPrecedence ==
    /\ Reason(ArchInput) = "missing-rate"
    /\ Reason(MissingDurationInput) = "missing-duration"
    /\ Reason(MissingRequestsInput) = "missing-requests"
    /\ Reason(MissingShareInput) = "missing-arch-share"
    /\ Reason(InvalidQuantityInput) = "invalid-quantity"
    /\ Reason(InvalidShareInput) = "invalid-quantity"
    /\ Reason(InvalidPolicyArchInput) = "invalid-policy"
    /\ Reason(MissingAliasAgeInput) = "missing-alias-age"
    /\ Reason(InvalidAliasAgeInput) = "invalid-quantity"
    /\ Reason(InvalidPolicyAliasInput) = "invalid-policy"
    /\ Reason(MissingDurationPrecedenceInput) = "missing-duration"
    /\ Reason(MissingRequestsPrecedenceInput) = "missing-requests"
    /\ Reason(MissingSharePrecedenceInput) = "missing-arch-share"
    /\ Reason(InvalidQuantityPrecedenceInput) = "invalid-quantity"
    /\ Reason(MissingAliasAgePrecedenceInput) = "missing-alias-age"
    /\ Reason(InvalidAliasAgePrecedenceInput) = "invalid-quantity"
    /\ \A reason_input \in AllInputs :
        BoundResult(reason_input).reason = BoundReason(reason_input)

HelperSavingsEqualsDelta ==
    /\ TestHelperSavings(ArchInput, FullRates) = 200
    /\ TestHelperSavings(BoundaryInput, FullRates) = 100
    /\ TestHelperSavings(BelowInput, FullRates) = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ (phase = "ready" => Len(consumerHistory) = call - 1)
    /\ (phase = "done" => Len(consumerHistory) = call)
    /\ \A i \in 1..Len(history) : history[i] = BoundResult(Calls[i])
    /\ \A i \in 1..Len(consumerHistory) : consumerHistory[i] = ConsumerResult(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(consumerHistory) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ (Scenario = "recovery" /\ Len(history) >= 2 =>
        history[1] = BoundResult(ArchInput) /\ history[2] = BoundResult(StaleBindingInput))
    /\ (Scenario = "recovery" /\ Len(history) = 3 =>
        history[3] = BoundResult(RecoveredArchInput))

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = ConsumerResult(public_result.input)
    /\ (Len(history) > 0 => consumer_result = ConsumerResult(history[Len(history)].input))
    /\ (phase = "ready" /\ call = 1 => batch_result = [key \in KeyDomain |-> NoResult])
    /\ (phase = "done" /\ Scenario = "duplicate" => batch_result = BatchConsumer(BatchInputs))
    /\ (Scenario # "duplicate" => batch_result = [key \in KeyDomain |-> NoResult])
    /\ Len(history) = Len(consumerHistory)

BindingRejectsMismatch ==
    \A bound_input \in AllInputs :
        ~bound_input.bindingMatches =>
            ConsumerResult(bound_input).savings = 0
            /\ (Classify(bound_input) = "not-eligible" =>
                ConsumerResult(bound_input).classification = "not-eligible" /\
                ConsumerResult(bound_input).reason = "none")
            /\ (Classify(bound_input) # "not-eligible" =>
                ConsumerResult(bound_input).classification = "not-assessed" /\
                ConsumerResult(bound_input).reason = "invalid-binding")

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
    /\ consumerHistory[2] = ConsumerResult(AliasInput)
    /\ consumerHistory[2].classification = "below-threshold"
    /\ consumerHistory[2].reason = "none"
    /\ consumerHistory[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = ConsumerResult(AliasInput)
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
    /\ consumerHistory[2] = ConsumerResult(NoArmInput)
    /\ consumerHistory[2].classification = "not-assessed"
    /\ consumerHistory[2].reason = "missing-rate"
    /\ consumerHistory[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = consumerHistory[2]
    /\ publication = <<>>


DuplicateWitness ==
    /\ Scenario = "duplicate"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ Len(consumerHistory) = 2
    /\ Calls = <<ArchInput, ArchDuplicateInput>>
    /\ Len(BatchInputs) = 4
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperDelta(ArchInput, FullRates) = 200
    /\ HelperClassify(ArchDuplicateInput, FullRates) = "priced"
    /\ HelperDelta(ArchDuplicateInput, FullRates) = 100
    /\ ArchDuplicateInput.subject = ArchInput.subject
    /\ ArchDuplicateInput.check = ArchInput.check
    /\ AliasDuplicateInput = AliasInput
    /\ batch_result = BatchConsumer(BatchInputs)
    /\ batch_result[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ batch_result[BatchKey(AliasInput)] = ConsumerResult(AliasInput)
    /\ Cardinality({key \in KeyDomain : batch_result[key] # NoResult}) = 2
    /\ batch_result[BatchKey(ArchInput)].classification = "not-assessed"
    /\ batch_result[BatchKey(ArchInput)].savings = 0
    /\ batch_result[BatchKey(AliasInput)] = ConsumerResult(AliasInput)
    /\ batch_result[BatchKey(AliasInput)].classification = "below-threshold"
    /\ batch_result[BatchKey(AliasInput)].reason = "none"
    /\ batch_result[BatchKey(AliasInput)].savings = 0
    /\ BatchConsumer(DuplicateStaleFirst)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ BatchConsumer(DuplicateStaleLast)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ history[1] = BoundResult(ArchInput)
    /\ history[2] = BoundResult(ArchDuplicateInput)
    /\ consumerHistory[1] = ConsumerResult(ArchInput)
    /\ consumerHistory[2] = ConsumerResult(ArchDuplicateInput)
    /\ BatchConsumer(DuplicateStaleFirst)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ BatchConsumer(DuplicateStaleLast)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ BatchConsumer(DuplicateStaleFirst)[BatchKey(ArchInput)].input = ArchInput
    /\ BatchConsumer(DuplicateStaleFirst)[BatchKey(ArchInput)].reason = "missing-rate"
    /\ BatchConsumer(DuplicateStaleLast)[BatchKey(ArchInput)].input = ArchInput
    /\ BatchConsumer(DuplicateStaleLast)[BatchKey(ArchInput)].reason = "missing-rate"
    /\ BatchConsumer(BatchInputs)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ BatchConsumer(BatchInputs)[BatchKey(ArchInput)].input = ArchInput
    /\ BatchConsumer(BatchInputs)[BatchKey(ArchInput)].reason = "missing-rate"
    /\ Len(publication) = 0

AliasEdgeWitness ==
    /\ Scenario = "alias-edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[4].input = ArchInvalidBindingAliasInput
    /\ history[4].classification = "not-assessed"
    /\ history[4].reason = "invalid-binding"
    /\ public_result = history[4]
    /\ public_result.reason = "invalid-binding"
    /\ history[1] = Result(AliasNearThresholdInput)
    /\ history[1].classification = "not-eligible"
    /\ history[1].savings = 0
    /\ history[2] = Result(AliasAtThresholdInput)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ history[3] = Result(ActiveAliasInput)
    /\ history[3].classification = "not-eligible"
    /\ history[3].savings = 0
    /\ history[4] = UnboundResult(ArchInvalidBindingAliasInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].reason = "invalid-binding"
    /\ consumerHistory[1] = ConsumerResult(AliasNearThresholdInput)
    /\ consumerHistory[1].classification = "not-eligible"
    /\ consumerHistory[2] = ConsumerResult(AliasAtThresholdInput)
    /\ consumerHistory[2].classification = "below-threshold"
    /\ consumerHistory[2].reason = "none"
    /\ consumerHistory[2].savings = 0
    /\ consumerHistory[3] = ConsumerResult(ActiveAliasInput)
    /\ consumerHistory[3].classification = "not-eligible"
    /\ consumerHistory[4] = ConsumerResult(ArchInvalidBindingAliasInput)
    /\ consumerHistory[4].classification = "not-assessed"
    /\ consumerHistory[4].reason = "invalid-binding"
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
    /\ consumerHistory[2].classification = "not-assessed"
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
    /\ history[1].savings = 0
    /\ consumerHistory[1] = ConsumerResult(ArchInput)
    /\ consumerHistory[1].classification = "not-assessed"
    /\ consumerHistory[1].savings = 0
    /\ history[2] = BoundResult(StaleBindingInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "invalid-binding"
    /\ history[2].savings = 0
    /\ consumerHistory[2] = ConsumerResult(StaleBindingInput)
    /\ consumerHistory[2].classification = "not-assessed"
    /\ consumerHistory[2].reason = "invalid-binding"
    /\ consumerHistory[2].savings = 0
    /\ history[3] = BoundResult(RecoveredArchInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ consumerHistory[3] = ConsumerResult(RecoveredArchInput)
    /\ consumerHistory[3].classification = "not-assessed"
    /\ consumerHistory[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = consumerHistory[3]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedAliasEdge == ~AliasEdgeWitness
NotReachedDuplicate == ~DuplicateWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
====
