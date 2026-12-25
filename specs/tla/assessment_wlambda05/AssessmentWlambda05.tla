---- MODULE AssessmentWlambda05 ----
EXTENDS Integers, Sequences, FiniteSets

MinInt == -1000000000
MaxInt == 1000000000

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "alias-edge", "duplicate"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwlambda05"
CurInputID == "aws-inventory-v2-aiwlambda05"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"arch-price-delta", "expired-test-alias"}
Architectures == {"x86_64", "arm64"}
AliasStates == {"active", "test-alias", "unobserved"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
MissingRate == -999
Rates(x86, arm) == [x86Rate |-> x86, armRate |-> arm]
FullRates == Rates(100, 90)
ZeroSavingsRates == Rates(100, 100)
NearMissRates == Rates(100, 91)
MoreThanTenPercentRates == Rates(100, 80)
NoArmRates == Rates(100, MissingRate)

X86Fn(duration, requests, share) ==
    [arch |-> "x86_64", duration |-> duration, requests |-> requests,
     share |-> share, aliasState |-> "unobserved", compatibilityKnown |-> TRUE, compatible |-> TRUE]
ArmFn(duration, requests, share) ==
    [arch |-> "arm64", duration |-> duration, requests |-> requests,
     share |-> share, aliasState |-> "unobserved", compatibilityKnown |-> TRUE, compatible |-> TRUE]
TestAliasNames == {"test-cleanup", "test-x"}

AliasFn(state) ==
    [arch |-> "arm64", duration |-> -1, requests |-> -1,
     share |-> -1, aliasState |-> state,
     aliasName |-> IF state = "test-alias" THEN "test-cleanup" ELSE IF state = "unobserved" THEN "" ELSE "live",
     invocations90d |-> IF state = "test-alias" THEN 0 ELSE IF state = "unobserved" THEN -1 ELSE 1,
     referencesComplete |-> state # "unobserved", productionReference |-> FALSE, eventSourceMapping |-> FALSE,
     aliasTargetsComplete |-> state # "unobserved"]

RateDomain == {MissingRate, -2, -1, 0, 2, 3}

Input(check, fn, bindingMatches) ==
    [check |-> check, fn |-> fn, bindingMatches |-> bindingMatches,
     rates |-> FullRates, subject |-> "function-1", source |-> "lambda:ListAliases", stableId |-> 1]

ArchInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE)
BoundaryInput == Input("arch-price-delta", X86Fn(100, 10000, 10000), TRUE)
BelowInput == Input("arch-price-delta", X86Fn(100, 10000, 5000), TRUE)
NoArmInput == [Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE) EXCEPT !.rates = NoArmRates]
NearMissInput == [Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE) EXCEPT !.rates = NearMissRates]
StaleBindingInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), FALSE)
ArmInput == Input("arch-price-delta", ArmFn(200, 10000, 10000), TRUE)
RecoveredArchInput == Input("arch-price-delta", X86Fn(200, 10000, 10000), TRUE)
AliasInput == Input("expired-test-alias", AliasFn("test-alias"), TRUE)
PartialAliasInput == [AliasInput EXCEPT !.fn.aliasTargetsComplete = FALSE]
ArchInvalidBindingAliasInput == Input("expired-test-alias", AliasFn("test-alias"), FALSE)
ArchDuplicateInput == Input("arch-price-delta", X86Fn(100, 10000, 10000), TRUE)
ArchDistinctDuplicateInput == Input("arch-price-delta", X86Fn(300, 10000, 10000), TRUE)
AliasDuplicateInput == AliasInput
AliasInvalidBindingInput == Input("expired-test-alias", AliasFn("test-alias"), FALSE)
InvalidAliasInput == Input("expired-test-alias", [AliasFn("test-alias") EXCEPT !.invocations90d = -2], TRUE)
ActiveAliasInput == Input("expired-test-alias", AliasFn("active"), TRUE)
BatchInputs == <<ArchInput, ArchDuplicateInput, AliasInput, AliasDuplicateInput>>
BatchStaleFirst == <<StaleBindingInput, ArchInput>>
BatchStaleLast == <<ArchInput, StaleBindingInput>>
BatchExact == <<ArchInput, ArchInput, ArchInput>>
BatchKey(input) == <<input.check, input.subject, input.source, input.stableId>>

MissingDurationInput == Input("arch-price-delta", X86Fn(-1, 10000, 10000), TRUE)
MissingRequestsInput == Input("arch-price-delta", X86Fn(200, -1, 10000), TRUE)
MissingShareInput == Input("arch-price-delta", X86Fn(200, 10000, -1), TRUE)
InvalidQuantityInput == Input("arch-price-delta", X86Fn(-2, 10000, 10000), TRUE)
InvalidShareInput == Input("arch-price-delta", X86Fn(200, 10000, 10001), TRUE)
MissingAliasEvidenceInput == Input("expired-test-alias", AliasFn("unobserved"), TRUE)
InvalidAliasInvocationsInput == Input("expired-test-alias", [AliasFn("test-alias") EXCEPT !.invocations90d = -2], TRUE)
InvalidBindingArmInput == Input("arch-price-delta", ArmFn(200, 10000, 10000), FALSE)

MissingDurationPrecedenceInput == Input("arch-price-delta", X86Fn(-1, -2, 10001), TRUE)
MissingRequestsPrecedenceInput == Input("arch-price-delta", X86Fn(200, -1, 10001), TRUE)
MissingSharePrecedenceInput == Input("arch-price-delta", X86Fn(200, 10000, -1), TRUE)
InvalidQuantityPrecedenceInput == Input("arch-price-delta", X86Fn(-2, 10000, 10000), TRUE)
MissingAliasEvidencePrecedenceInput == Input("expired-test-alias", AliasFn("unobserved"), TRUE)
InvalidAliasInvocationsPrecedenceInput == Input("expired-test-alias", [AliasFn("test-alias") EXCEPT !.invocations90d = -2], TRUE)
MissingCompatibilityInput == [ArchInput EXCEPT !.fn.compatibilityKnown = FALSE]
IncompatibleInput == [ArchInput EXCEPT !.fn.compatible = FALSE]

AllInputs == {ArchInput, ArchDuplicateInput, ArchDistinctDuplicateInput, BoundaryInput, BelowInput, NoArmInput,
              StaleBindingInput, ArmInput, AliasInput, PartialAliasInput, AliasDuplicateInput,
              ActiveAliasInput, ArchInvalidBindingAliasInput, RecoveredArchInput, MissingDurationInput,
              MissingRequestsInput, MissingShareInput, InvalidQuantityInput,
              InvalidShareInput,               MissingAliasEvidenceInput, InvalidAliasInvocationsInput,
              InvalidBindingArmInput, MissingCompatibilityInput, IncompatibleInput, MissingDurationPrecedenceInput, MissingRequestsPrecedenceInput,
              MissingSharePrecedenceInput, InvalidQuantityPrecedenceInput,
              MissingAliasEvidencePrecedenceInput, InvalidAliasInvocationsPrecedenceInput}
KeyDomain == {BatchKey(input) : input \in AllInputs}

ArchQuantityInvalid(input) ==
    \/ input.fn.duration < -1
    \/ input.fn.requests < -1
    \/ input.fn.share < -1
    \/ input.fn.share > 10000

RatesInvalid(rates) ==
    \/ (rates.x86Rate < 0 /\ rates.x86Rate # MissingRate)
    \/ (rates.armRate < 0 /\ rates.armRate # MissingRate)

RatesMissing(rates) ==
    \/ rates.x86Rate = MissingRate
    \/ rates.armRate = MissingRate

DiscountQualified(rates) ==
    rates.x86Rate > 0
        /\ rates.armRate >= 0
        /\ rates.armRate <= rates.x86Rate
        /\ (rates.x86Rate - rates.armRate) * 10 >= rates.x86Rate

CheckedProduct(left, right) ==
    IF left = 0 \/ right = 0 THEN 0
    ELSE IF left > 0
         THEN IF right > 0
              THEN IF left <= MaxInt \div right THEN left * right ELSE MissingRate
              ELSE IF right >= MinInt \div left THEN left * right ELSE MissingRate
         ELSE IF right > 0
              THEN IF left >= MinInt \div right THEN left * right ELSE MissingRate
              ELSE IF left >= MaxInt \div right THEN left * right ELSE MissingRate

CheckedDifference(left, right) ==
    IF right >= 0
    THEN IF left >= MinInt + right THEN left - right ELSE MissingRate
    ELSE IF left <= MaxInt + right THEN left - right ELSE MissingRate

TruncateTowardZero(value, divisor) ==
    IF value >= 0 THEN value \div divisor
    ELSE 0 - ((0 - (value + 1)) \div divisor) - IF (0 - (value + 1)) % divisor = divisor - 1 THEN 1 ELSE 0

HelperDelta(deltaInput, rates) ==
    LET partial == CheckedProduct(deltaInput.fn.duration, deltaInput.fn.share)
        spread == CheckedDifference(rates.x86Rate, rates.armRate)
    IN IF partial = MissingRate \/ spread = MissingRate THEN MissingRate
       ELSE LET raw == CheckedProduct(partial, spread)
            IN IF raw = MissingRate THEN MissingRate
               ELSE TruncateTowardZero(raw, 10000)

Eligible(input) ==
    IF input.check = "arch-price-delta" THEN
        input.fn.arch = "x86_64"
            /\ input.fn.compatibilityKnown
            /\ input.fn.compatible
            /\ input.fn.duration >= 0
            /\ input.fn.requests >= 0
            /\ input.fn.share >= 0
            /\ input.fn.share <= 10000
            /\ ~RatesMissing(input.rates)
            /\ ~RatesInvalid(input.rates)
            /\ DiscountQualified(input.rates)
            /\ HelperDelta(input, input.rates) > 0
    ELSE IF input.check = "expired-test-alias" THEN
        input.fn.aliasName \in TestAliasNames
            /\ input.fn.aliasTargetsComplete
            /\ input.fn.invocations90d = 0 /\ input.fn.referencesComplete
            /\ ~input.fn.productionReference /\ ~input.fn.eventSourceMapping
    ELSE FALSE


HelperClassify(input, rates) ==
    IF input.check = "arch-price-delta" THEN
        IF input.fn.arch # "x86_64"
        THEN "not-eligible"
        ELSE IF ~input.fn.compatibilityKnown
             THEN "not-assessed"
             ELSE IF ~input.fn.compatible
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
                                 ELSE IF RatesMissing(rates)
                                           THEN "not-assessed"
                                           ELSE IF ~DiscountQualified(rates)
                                                THEN "not-eligible"
                                                ELSE IF HelperDelta(input, rates) > 0
                                                THEN "priced"
                                                ELSE "below-threshold"
    ELSE IF input.check = "expired-test-alias" THEN
         IF input.fn.aliasName = "" \/ input.fn.invocations90d = -1 \/ ~input.fn.referencesComplete \/ ~input.fn.aliasTargetsComplete
        THEN "not-assessed"
        ELSE IF input.fn.invocations90d < 0
             THEN "not-assessed"
             ELSE IF ~(input.fn.aliasName \in TestAliasNames)
                  \/ input.fn.invocations90d # 0
                  \/ input.fn.productionReference
                  \/ input.fn.eventSourceMapping
                  THEN "not-eligible"
                  ELSE "below-threshold"
    ELSE "not-eligible"

TestHelperClassify(input, rates) == HelperClassify(input, rates)
TestHelperSavings(input, rates) ==
    IF TestHelperClassify(input, rates) = "priced" THEN HelperDelta(input, rates) ELSE 0

TestHelperArithmeticWitness ==
    /\ TestHelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperDelta(ArchInput, FullRates) = 2000
    /\ TestHelperClassify(NearMissInput, NearMissRates) = "not-eligible"
    /\ TestHelperClassify(NearMissInput, MoreThanTenPercentRates) = "priced"
    /\ TestHelperClassify(ArchInput, ZeroSavingsRates) = "not-eligible"

Classify(input) ==
    IF input.check = "arch-price-delta" THEN
        IF input.fn.arch # "x86_64"
        THEN "not-eligible"
        ELSE IF ~input.fn.compatibilityKnown
             THEN "not-assessed"
             ELSE IF ~input.fn.compatible
                  THEN "not-eligible"
                  ELSE IF input.fn.duration = -1
                       THEN "not-assessed"
             ELSE IF input.fn.requests = -1
                  THEN "not-assessed"
                  ELSE IF input.fn.share = -1
                       THEN "not-assessed"
                       ELSE IF ArchQuantityInvalid(input)
                            THEN "not-assessed"
                            ELSE IF RatesInvalid(input.rates)
                 THEN "not-assessed"
                 ELSE IF RatesMissing(input.rates)
                      THEN "not-assessed"
                      ELSE IF ~DiscountQualified(input.rates)
                           THEN "not-eligible"
                           ELSE IF HelperDelta(input, input.rates) > 0
                                THEN "priced"
                                ELSE "below-threshold"
    ELSE IF input.check = "expired-test-alias" THEN
         IF input.fn.aliasName = "" \/ input.fn.invocations90d = -1 \/ ~input.fn.referencesComplete \/ ~input.fn.aliasTargetsComplete
        THEN "not-assessed"
        ELSE IF input.fn.invocations90d < 0
             THEN "not-assessed"
             ELSE IF ~(input.fn.aliasName \in TestAliasNames)
                  \/ input.fn.invocations90d # 0
                  \/ input.fn.productionReference
                  \/ input.fn.eventSourceMapping
                  THEN "not-eligible"
                  ELSE "below-threshold"
    ELSE "not-eligible"

Reason(input) ==
    IF Classify(input) # "not-assessed"
    THEN "none"
    ELSE IF input.check = "arch-price-delta" THEN
        IF ~input.fn.compatibilityKnown
        THEN "missing-compatibility"
        ELSE IF input.fn.duration = -1
             THEN "missing-duration"
        ELSE IF input.fn.requests = -1
             THEN "missing-requests"
             ELSE IF input.fn.share = -1
                  THEN "missing-arch-share"
        ELSE IF ArchQuantityInvalid(input)
             THEN "invalid-quantity"
             ELSE "missing-rate"
    ELSE IF input.check = "expired-test-alias" THEN
         IF input.fn.aliasName = "" \/ input.fn.invocations90d = -1 \/ ~input.fn.referencesComplete \/ ~input.fn.aliasTargetsComplete
        THEN "missing-alias-evidence"
        ELSE IF input.fn.invocations90d < 0
             THEN "invalid-quantity"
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

PricedSavings(input) ==
    IF input.check = "arch-price-delta"
    THEN TestHelperSavings(input, input.rates)
    ELSE 0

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
     input |-> Input("", AliasFn("unobserved"), FALSE)]

ConsumerResult(consumerInput) ==
    IF consumerInput.check = "" THEN NoResult
    ELSE BoundResult(consumerInput)

\* Merged rows retain no single input: a disputed observation is unknown.
Merged(classification, reason) ==
    [classification |-> classification, reason |-> reason, savings |-> 0,
     input |-> NoResult.input]

\* Folds one more row for a key into the retained result. Identical rows are
\* idempotent, an unbound row never displaces or conflicts with a bound one, and
\* any other disagreement fails closed with exclusions winning.
MergeRow(current, new) ==
    LET currentUnbound == current.reason = "invalid-binding"
        newUnbound == new.reason = "invalid-binding"
    IN IF current = new THEN current
       ELSE IF currentUnbound /\ newUnbound THEN Merged("not-assessed", "invalid-binding")
       ELSE IF currentUnbound THEN new
       ELSE IF newUnbound THEN current
       ELSE IF "not-eligible" \in {current.classification, new.classification}
            THEN Merged("not-eligible", "none")
       ELSE Merged("not-assessed", "conflicting-evidence")

RECURSIVE MergeRows(_, _)
MergeRows(current, rows) ==
    IF rows = <<>> THEN current
    ELSE MergeRows(MergeRow(current, ConsumerResult(Head(rows))), Tail(rows))

BatchConsumerResult(inputs, key) ==
    LET rows == SelectSeq(inputs, LAMBDA row : BatchKey(row) = key)
    IN IF rows = <<>> THEN NoResult
       ELSE MergeRows(ConsumerResult(Head(rows)), Tail(rows))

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
           <<AliasInput, MissingAliasEvidenceInput, ActiveAliasInput, ArchInvalidBindingAliasInput>>
      [] Scenario = "duplicate" -> <<ArchInput, ArchDuplicateInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult}
    \cup {Result(i) : i \in AllInputs}
    \cup {BoundResult(i) : i \in AllInputs}
    \cup {UnboundResult(i) : i \in AllInputs}
    \cup {Merged("not-assessed", "invalid-binding"), Merged("not-eligible", "none"),
          Merged("not-assessed", "conflicting-evidence")}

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
        /\ (evidence_input.check = "expired-test-alias" =>
            /\ evidence_input.fn.aliasState \in AliasStates
            /\ evidence_input.fn.invocations90d \in {-2, -1, 0, 1})

EligibilityIsolatesCheck ==
    \A eligibility_input \in AllInputs :
        (Classify(eligibility_input) = "not-eligible" => ~Eligible(eligibility_input))
    /\ (\A arch_check_input \in AllInputs :
        arch_check_input.check = "arch-price-delta" /\ Eligible(arch_check_input) =>
            Classify(arch_check_input) = "priced")
    /\ (\A alias_check_input \in AllInputs :
        alias_check_input.check = "expired-test-alias" /\ Eligible(alias_check_input) =>
            Classify(alias_check_input) = "below-threshold")
    /\ Classify(ArmInput) = "not-eligible"
    /\ Classify(ActiveAliasInput) = "not-eligible"
    /\ Classify(ArchInput) = "priced"
    /\ Classify(AliasInput) = "below-threshold"
    /\ Classify(InvalidAliasInput) = "not-assessed"

ArchEligibilityNoFalseNegative ==
    \A eligibility_input \in AllInputs :
        eligibility_input.check = "arch-price-delta" =>
            (Classify(eligibility_input) = "not-eligible" => ~Eligible(eligibility_input))

AliasEligibilityNoFalseNegative ==
    \A eligibility_input \in AllInputs :
        eligibility_input.check = "expired-test-alias" =>
            (Classify(eligibility_input) = "not-eligible" => ~Eligible(eligibility_input))

EligibilityArchPriced ==
    \A arch_check_input \in AllInputs :
        arch_check_input.check = "arch-price-delta" /\ Eligible(arch_check_input) =>
            Classify(arch_check_input) = "priced"

EligibilityAliasBelow ==
    \A alias_check_input \in AllInputs :
        alias_check_input.check = "expired-test-alias" /\ Eligible(alias_check_input) =>
            Classify(alias_check_input) = "below-threshold"

ArchitectureDiscountCases ==
    /\ HelperDelta(ArchInput, FullRates) = 2000
    /\ HelperDelta(BoundaryInput, FullRates) = 1000
    /\ HelperDelta(BelowInput, FullRates) = 500
    /\ HelperClassify(BelowInput, FullRates) = "priced"
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperClassify(BoundaryInput, FullRates) = "priced"
    /\ HelperClassify(ArchInput, ZeroSavingsRates) = "not-eligible"
    /\ HelperClassify(NearMissInput, NearMissRates) = "not-eligible"
    /\ HelperClassify(NearMissInput, MoreThanTenPercentRates) = "priced"
    /\ HelperClassify(NoArmInput, NoArmRates) = "not-assessed"
    /\ Classify(ArchInput) = "priced"
    /\ Classify(BoundaryInput) = "priced"
    /\ Classify(BelowInput) = "priced"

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
    /\ Classify(InvalidAliasInput) = "not-assessed"
    /\ Classify(ActiveAliasInput) = "not-eligible"
    /\ \A consumer_alias_input \in AllInputs :
        (consumer_alias_input.check = "expired-test-alias" =>
            ConsumerResult(consumer_alias_input).classification # "priced" /\
            ConsumerResult(consumer_alias_input).savings = 0)

AliasEvidenceGuards ==
    /\ Classify(AliasInput) = "below-threshold"
    /\ Classify(PartialAliasInput) = "not-assessed"
    /\ Classify(InvalidAliasInput) = "not-assessed"
    /\ Classify(ActiveAliasInput) = "not-eligible"
    /\ Classify(MissingAliasEvidenceInput) = "not-assessed"
    /\ Classify(InvalidAliasInvocationsInput) = "not-assessed"
    /\ Reason(MissingAliasEvidenceInput) = "missing-alias-evidence"
    /\ Reason(PartialAliasInput) = "missing-alias-evidence"

PublicArchMatchesRateHelper ==
    \A arch_input \in AllInputs :
        arch_input.check = "arch-price-delta" =>
            Classify(arch_input) = HelperClassify(arch_input, arch_input.rates)
            /\ PricedSavings(arch_input) = TestHelperSavings(arch_input, arch_input.rates)

PublicReasonPrecedence ==
    /\ Reason(ArchInput) = "none"
    /\ Reason(MissingDurationInput) = "missing-duration"
    /\ Reason(MissingRequestsInput) = "missing-requests"
    /\ Reason(MissingShareInput) = "missing-arch-share"
    /\ Reason(InvalidQuantityInput) = "invalid-quantity"
    /\ Reason(InvalidShareInput) = "invalid-quantity"
    /\ Reason(MissingDurationPrecedenceInput) = "missing-duration"
    /\ Reason(MissingRequestsPrecedenceInput) = "missing-requests"
    /\ Reason(MissingSharePrecedenceInput) = "missing-arch-share"
    /\ Reason(InvalidQuantityPrecedenceInput) = "invalid-quantity"
    /\ Reason(MissingAliasEvidencePrecedenceInput) = "missing-alias-evidence"
    /\ Reason(InvalidAliasInvocationsPrecedenceInput) = "invalid-quantity"
    /\ \A reason_input \in AllInputs :
        BoundResult(reason_input).reason = BoundReason(reason_input)

HelperSavingsEqualsDelta ==
    /\ TestHelperSavings(ArchInput, FullRates) = 2000
    /\ TestHelperSavings(BoundaryInput, FullRates) = 1000
    /\ TestHelperSavings(BelowInput, FullRates) = 500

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
    /\ HelperDelta(ArchInput, FullRates) = 2000
    /\ history[1] = BoundResult(ArchInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 2000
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
    /\ history[1].classification = "priced"
    /\ history[1].savings = 2000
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


\* Rows for one arch key: priced, disputed, unknown, ineligible and unbound.
BatchRows == {ArchInput, ArchDuplicateInput, ArchDistinctDuplicateInput,
              MissingDurationInput, ArmInput, IncompatibleInput, StaleBindingInput}
ArchBatch(rows) == BatchConsumerResult(rows, BatchKey(ArchInput))

\* The two swaps generate every order of three rows.
BatchOrderIndependent ==
    \A a, b, c \in BatchRows :
        /\ ArchBatch(<<a, b>>) = ArchBatch(<<b, a>>)
        /\ ArchBatch(<<a, b, c>>) = ArchBatch(<<b, a, c>>)
        /\ ArchBatch(<<a, b, c>>) = ArchBatch(<<a, c, b>>)

\* A batch prices only when every bound row is the same row.
BatchDisagreementNeverPrices ==
    \A a, b, c \in BatchRows :
        ArchBatch(<<a, b, c>>).classification = "priced" =>
            Cardinality({row \in {a, b, c} : row.bindingMatches}) = 1

DuplicateWitness ==
    /\ Scenario = "duplicate"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ Len(consumerHistory) = 2
    /\ Calls = <<ArchInput, ArchDuplicateInput>>
    /\ Len(BatchInputs) = 4
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperDelta(ArchInput, FullRates) = 2000
    /\ HelperClassify(ArchDuplicateInput, FullRates) = "priced"
    /\ HelperDelta(ArchDuplicateInput, FullRates) = 1000
    /\ ArchDuplicateInput.subject = ArchInput.subject
    /\ ArchDuplicateInput.check = ArchInput.check
    /\ AliasDuplicateInput = AliasInput
    /\ batch_result = BatchConsumer(BatchInputs)
    /\ batch_result[BatchKey(ArchInput)] = Merged("not-assessed", "conflicting-evidence")
    /\ batch_result[BatchKey(AliasInput)] = ConsumerResult(AliasInput)
    /\ Cardinality({key \in KeyDomain : batch_result[key] # NoResult}) = 2
    /\ BatchConsumer(BatchExact)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ BatchConsumer(BatchExact)[BatchKey(ArchInput)].savings = 2000
    /\ batch_result[BatchKey(AliasInput)] = ConsumerResult(AliasInput)
    /\ batch_result[BatchKey(AliasInput)].classification = "below-threshold"
    /\ batch_result[BatchKey(AliasInput)].reason = "none"
    /\ batch_result[BatchKey(AliasInput)].savings = 0
    /\ BatchConsumer(BatchStaleFirst)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ BatchConsumer(BatchStaleLast)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ history[1] = BoundResult(ArchInput)
    /\ history[2] = BoundResult(ArchDuplicateInput)
    /\ consumerHistory[1] = ConsumerResult(ArchInput)
    /\ consumerHistory[2] = ConsumerResult(ArchDuplicateInput)
    /\ BatchConsumer(BatchStaleFirst)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ BatchConsumer(BatchStaleLast)[BatchKey(ArchInput)] = ConsumerResult(ArchInput)
    /\ BatchConsumer(BatchStaleFirst)[BatchKey(ArchInput)].input = ArchInput
    /\ BatchConsumer(BatchStaleFirst)[BatchKey(ArchInput)].reason = "none"
    /\ BatchConsumer(BatchStaleLast)[BatchKey(ArchInput)].input = ArchInput
    /\ BatchConsumer(BatchStaleLast)[BatchKey(ArchInput)].reason = "none"
    /\ publication = <<1000>>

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
    /\ history[1] = Result(AliasInput)
    /\ history[1].classification = "below-threshold"
    /\ history[1].savings = 0
    /\ history[2] = Result(MissingAliasEvidenceInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "missing-alias-evidence"
    /\ history[2].savings = 0
    /\ history[3] = Result(ActiveAliasInput)
    /\ history[3].classification = "not-eligible"
    /\ history[3].savings = 0
    /\ history[4] = UnboundResult(ArchInvalidBindingAliasInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].reason = "invalid-binding"
    /\ consumerHistory[1] = ConsumerResult(AliasInput)
    /\ consumerHistory[1].classification = "below-threshold"
    /\ consumerHistory[2] = ConsumerResult(MissingAliasEvidenceInput)
    /\ consumerHistory[2].classification = "not-assessed"
    /\ consumerHistory[2].reason = "missing-alias-evidence"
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
    /\ HelperClassify(BoundaryInput, BoundaryInput.rates) = "priced"
    /\ HelperDelta(BoundaryInput, FullRates) = 1000
    /\ history[1] = BoundResult(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1000
    /\ PricedSavings(BoundaryInput) = 1000
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<1000>>

BindingWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ history[2] = BoundResult(StaleBindingInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumerHistory[2].classification = "not-assessed"
    /\ history[3] = BoundResult(RecoveredArchInput)
    /\ history[3].classification = "priced"
    /\ history[3].savings = 2000
    /\ publication = <<2000>>

RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ HelperClassify(ArchInput, FullRates) = "priced"
    /\ HelperClassify(StaleBindingInput, FullRates) = "priced"
    /\ HelperClassify(RecoveredArchInput, FullRates) = "priced"
    /\ history[1] = BoundResult(ArchInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 2000
    /\ consumerHistory[1] = ConsumerResult(ArchInput)
    /\ consumerHistory[1].classification = "priced"
    /\ consumerHistory[1].savings = 2000
    /\ history[2] = BoundResult(StaleBindingInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "invalid-binding"
    /\ history[2].savings = 0
    /\ consumerHistory[2] = ConsumerResult(StaleBindingInput)
    /\ consumerHistory[2].classification = "not-assessed"
    /\ consumerHistory[2].reason = "invalid-binding"
    /\ consumerHistory[2].savings = 0
    /\ history[3] = BoundResult(RecoveredArchInput)
    /\ history[3].classification = "priced"
    /\ history[3].savings = 2000
    /\ consumerHistory[3] = ConsumerResult(RecoveredArchInput)
    /\ consumerHistory[3].classification = "priced"
    /\ consumerHistory[3].savings = 2000
    /\ public_result = history[3]
    /\ consumer_result = consumerHistory[3]
    /\ publication = <<2000>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedAliasEdge == ~AliasEdgeWitness
NotReachedDuplicate == ~DuplicateWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
====
