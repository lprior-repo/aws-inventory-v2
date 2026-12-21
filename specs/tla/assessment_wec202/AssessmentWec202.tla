---- MODULE AssessmentWec202 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "price-failure", "accelerator-price-failure", "accelerator-edge",
              "negative-no-observation", "negative-no-price", "negative-below-threshold",
              "negative-accelerator-no-observation", "negative-future-price",
              "negative-accelerator-future-price", "negative-no-target-price",
              "negative-bad-price-scope", "negative-accelerator-bad-price-scope",
              "negative-memory-active-signal", "negative-accelerator-active-signal"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec202"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"oversized-memory", "underused-accelerator"}
Kinds == {"general-purpose", "memory-optimized", "compute-optimized", "accelerated-computing"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible", "excluded"}
Exclusions == {"none", "protection", "retention"}
Missing == -1

MemoryMaxPeakPct == 25
AccelMaxPeakPct == 10
Threshold == 1000
RequiredMinDays == 14
MaxScaled == 1000000

MemKinds == {"general-purpose", "memory-optimized"}

Inst(check, kind, gib, peak, count, pct, lookback, cost, target,
     target_gib, target_count, exclusion) ==
    [check |-> check, kind |-> kind, gib |-> gib, peak |-> peak, count |-> count,
     pct |-> pct, lookback |-> lookback, price_date_valid |-> TRUE,
     price_scope_valid |-> TRUE, cost |-> cost, target |-> target,
     target_gib |-> target_gib, target_count |-> target_count,
     exclusion |-> exclusion]

MemInst(gib, peak, cost, target, target_gib, exclusion) ==
    Inst("oversized-memory", "memory-optimized", gib, peak, 0, Missing, 30,
         cost, target, target_gib, 0, exclusion)
AccInst(count, pct, cost, target, target_count, exclusion) ==
    Inst("underused-accelerator", "accelerated-computing", 96, Missing, count,
         pct, 30, cost, target, 96, target_count, exclusion)

HappyInput == MemInst(256, 32, 50000, 25000, 128, "none")
NoObsInput == MemInst(256, Missing, 50000, 25000, 128, "none")
MissingSourcePriceInput == MemInst(256, 32, Missing, 25000, 128, "none")
MissingTargetPriceInput == MemInst(256, 32, 50000, Missing, 128, "none")
SameCapacityTargetInput == MemInst(256, 32, 50000, 25000, 256, "none")
InsufficientCapacityTargetInput == MemInst(256, 32, 50000, 25000, 16, "none")
BoundaryInput == MemInst(50, 12, 11000, 10000, 25, "none")
ProtectedInput == MemInst(256, 32, 50000, 25000, 128, "protection")
AccInput == AccInst(4, 5, 60000, 40000, 2, "none")
AccBoundaryInput == AccInst(4, 5, 41000, 40000, 2, "none")
BelowBoundaryInput == MemInst(50, 12, 10999, 10000, 25, "none")
AccNoObsInput == AccInst(4, Missing, 60000, 40000, 2, "none")
FuturePublicationAccInput == [AccInput EXCEPT !.price_date_valid = FALSE]
BadScopeAccInput == [AccInput EXCEPT !.price_scope_valid = FALSE]
ComputeInput == Inst("oversized-memory", "compute-optimized", 256, 32, 0,
                      Missing, 30, 50000, 25000, 128, 0, "none")
FutureDatedPriceInput == [HappyInput EXCEPT !.price_date_valid = FALSE]
BadScopePriceInput == [HappyInput EXCEPT !.price_scope_valid = FALSE]
ActiveMemorySignalInput == MemInst(256, 100, 50000, 25000, 128, "none")
ActiveAcceleratorSignalInput == AccInst(4, 11, 60000, 40000, 2, "none")
AllInputs == {HappyInput, NoObsInput, MissingSourcePriceInput,
               MissingTargetPriceInput, SameCapacityTargetInput,
               InsufficientCapacityTargetInput, BoundaryInput, ProtectedInput,
               AccInput, AccBoundaryInput, FuturePublicationAccInput, BadScopeAccInput,
               ComputeInput, FutureDatedPriceInput, BadScopePriceInput,
               BelowBoundaryInput, AccNoObsInput, ActiveMemorySignalInput,
               ActiveAcceleratorSignalInput}

EligibleKinds(check) ==
    IF check = "oversized-memory" THEN MemKinds ELSE {"accelerated-computing"}

Eligible(input) ==
    /\ input.kind \in EligibleKinds(input.check)
    /\ (IF input.check = "underused-accelerator" THEN input.count > 0 ELSE TRUE)

SignalPresent(input) ==
    IF input.check = "oversized-memory"
    THEN input.peak # Missing
    ELSE input.pct # Missing

QuantitiesOk(input) ==
    /\ input.gib >= 0
    /\ input.count >= 0
    /\ input.gib <= MaxScaled
    /\ (IF input.peak = Missing THEN TRUE
        ELSE /\ input.peak >= 0
             /\ input.peak <= input.gib
             /\ input.peak <= MaxScaled)
    /\ (IF input.pct = Missing THEN TRUE
        ELSE /\ input.pct >= 0
             /\ input.pct <= 100)

CostsPresent(input) ==
    input.cost # Missing /\ input.target # Missing

CostsValid(input) ==
    input.cost >= 0 /\ input.target >= 0

SignalOk(input) ==
    IF input.check = "oversized-memory"
    THEN input.peak * 100 <= MemoryMaxPeakPct * input.gib
    ELSE input.pct <= AccelMaxPeakPct

RemediationValid(input) ==
    IF input.check = "oversized-memory"
    THEN input.target_gib > 0
         /\ input.target_gib < input.gib
         /\ input.peak <= input.target_gib
         /\ input.target_count = input.count
    ELSE input.target_count > 0
         /\ input.target_count < input.count
         /\ input.target_gib = input.gib

Delta(input) == input.cost - input.target

PriceResolved(input) == input.cost # Missing /\ input.target # Missing
PriceEvidenceValid(input) == input.price_date_valid /\ input.price_scope_valid
CheckPriceEvidence ==
    /\ PriceEvidenceValid(FutureDatedPriceInput) = FALSE
    /\ PriceEvidenceValid(BadScopePriceInput) = FALSE
    /\ PriceEvidenceValid(FuturePublicationAccInput) = FALSE
    /\ PriceEvidenceValid(BadScopeAccInput) = FALSE
    /\ PriceEvidenceValid(HappyInput) = TRUE
Classify(input) ==
    IF ~input.price_date_valid \/ ~input.price_scope_valid
    THEN "not-assessed"
    ELSE IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF input.exclusion # "none"
         THEN "excluded"
         ELSE IF input.lookback = Missing
              THEN "not-assessed"
              ELSE IF input.lookback < RequiredMinDays
                   THEN "not-assessed"
                   ELSE IF ~SignalPresent(input)
                        THEN "not-assessed"
                        ELSE IF ~QuantitiesOk(input)
                             THEN "not-assessed"
                             ELSE IF ~CostsPresent(input)
                                  THEN "not-assessed"
                                  ELSE IF ~CostsValid(input)
                                       THEN "not-assessed"
                                       ELSE IF ~RemediationValid(input)
                                            THEN "not-assessed"
                                            ELSE IF ~SignalOk(input)
                                                 THEN "below-threshold"
                                                 ELSE IF Delta(input) >= Threshold
                                                      THEN "priced"
                                                      ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0

NegativeInput ==
    CASE Scenario = "negative-no-observation" -> NoObsInput
      [] Scenario = "negative-no-price" -> MissingSourcePriceInput
      [] Scenario = "negative-no-target-price" -> MissingTargetPriceInput
      [] Scenario = "negative-below-threshold" -> BelowBoundaryInput
      [] Scenario = "negative-accelerator-no-observation" -> AccNoObsInput
      [] Scenario = "negative-future-price" -> FutureDatedPriceInput
      [] Scenario = "negative-bad-price-scope" -> BadScopePriceInput
      [] Scenario = "negative-memory-active-signal" -> ActiveMemorySignalInput
      [] Scenario = "negative-accelerator-active-signal" -> ActiveAcceleratorSignalInput
      [] Scenario = "negative-accelerator-future-price" -> FuturePublicationAccInput
      [] Scenario = "negative-accelerator-bad-price-scope" -> BadScopeAccInput
      [] OTHER -> HappyInput

PreviousValidInput ==
    IF Scenario = "negative-accelerator-no-observation"
       \/ Scenario = "negative-accelerator-future-price"
       \/ Scenario = "negative-accelerator-bad-price-scope"
       \/ Scenario = "negative-accelerator-active-signal"
    THEN AccInput
    ELSE HappyInput

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0]

Calls ==
    CASE Scenario = "happy" -> <<HappyInput, HappyInput>>
      [] Scenario = "failure" -> <<HappyInput, MissingSourcePriceInput,
                                     MissingTargetPriceInput, HappyInput>>
      [] Scenario = "edge" -> <<BoundaryInput>>
      [] Scenario = "accelerator-edge" -> <<AccBoundaryInput>>
      [] Scenario = "price-failure" -> <<HappyInput, FutureDatedPriceInput,
                                          BadScopePriceInput, HappyInput>>
      [] Scenario = "accelerator-price-failure" -> <<AccInput,
          FuturePublicationAccInput, BadScopeAccInput, AccInput>>
      [] Scenario = "negative-no-observation" -> <<HappyInput, NoObsInput>>
      [] Scenario = "negative-no-price" -> <<HappyInput, MissingSourcePriceInput>>
      [] Scenario = "negative-no-target-price" -> <<HappyInput, MissingTargetPriceInput>>
      [] Scenario = "negative-below-threshold" -> <<HappyInput, BelowBoundaryInput>>
      [] Scenario = "negative-accelerator-no-observation" -> <<AccInput, AccNoObsInput>>
      [] Scenario = "negative-future-price" -> <<HappyInput, FutureDatedPriceInput>>
      [] Scenario = "negative-bad-price-scope" -> <<HappyInput, BadScopePriceInput>>
      [] Scenario = "negative-memory-active-signal" -> <<HappyInput, ActiveMemorySignalInput>>
      [] Scenario = "negative-accelerator-active-signal" -> <<AccInput, ActiveAcceleratorSignalInput>>
      [] Scenario = "negative-accelerator-future-price" -> <<AccInput, FuturePublicationAccInput>>
      [] Scenario = "negative-accelerator-bad-price-scope" -> <<AccInput, BadScopeAccInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>>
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
    /\ CheckPriceEvidence
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..100000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.kind \in Kinds
         /\ input.gib \in 0..1000
         /\ input.peak \in {Missing} \cup 0..1000
         /\ input.count \in 0..16
         /\ input.pct \in {Missing} \cup 0..100
         /\ input.lookback \in {Missing} \cup 0..60
         /\ input.cost \in {Missing} \cup 0..100000
         /\ input.target_gib \in 0..1000
         /\ input.target_count \in 0..16
         /\ input.price_date_valid \in BOOLEAN
         /\ input.price_scope_valid \in BOOLEAN
         /\ input.target \in {Missing} \cup 0..100000
         /\ input.exclusion \in Exclusions
    /\ \A input \in {HappyInput, NoObsInput, BoundaryInput, ProtectedInput} :
         /\ input.kind = "memory-optimized"
    /\ AccInput.kind = "accelerated-computing"
    /\ AccInput.count = 4
    /\ AccInput.pct = 5
    /\ AccBoundaryInput.count = 4
    /\ AccBoundaryInput.pct = 5
    /\ AccBoundaryInput.cost - AccBoundaryInput.target = Threshold

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
         (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" => RemediationValid(input))
    /\ Classify(ComputeInput) = "not-eligible"
     /\ Classify(HappyInput) = "priced"
     /\ Classify(SameCapacityTargetInput) = "not-assessed"
     /\ Classify(InsufficientCapacityTargetInput) = "not-assessed"
    /\ RemediationValid(HappyInput)
    /\ ~RemediationValid(SameCapacityTargetInput)
    /\ ~RemediationValid(InsufficientCapacityTargetInput)
    /\ Classify(AccInput) = "priced"
    /\ RemediationValid(AccInput)
    /\ Classify(Inst("underused-accelerator", "memory-optimized", 256, 32, 0,
                      Missing, 30, 50000, 25000, 128, 0, "none")) = "not-eligible"

ExclusionBlocksSavings ==
    \A input \in AllInputs :
        Classify(input) = "excluded" => PricedSavings(input) = 0
    /\ Classify(ProtectedInput) = "excluded"
    /\ PricedSavings(ProtectedInput) = 0

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(NoObsInput) = "not-assessed"
    /\ PricedSavings(NoObsInput) = 0
    /\ Classify(FutureDatedPriceInput) = "not-assessed"
    /\ PricedSavings(FutureDatedPriceInput) = 0
    /\ Classify(BadScopePriceInput) = "not-assessed"
    /\ PricedSavings(BadScopePriceInput) = 0
    /\ Classify(FuturePublicationAccInput) = "not-assessed"
    /\ PricedSavings(FuturePublicationAccInput) = 0
    /\ Classify(BadScopeAccInput) = "not-assessed"
    /\ PricedSavings(BadScopeAccInput) = 0

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input) /\ input.exclusion = "none"
         /\ input.price_date_valid /\ input.price_scope_valid
         /\ input.lookback # Missing /\ input.lookback >= RequiredMinDays
         /\ SignalPresent(input) /\ QuantitiesOk(input) /\ CostsPresent(input)
         /\ CostsValid(input) /\ RemediationValid(input) /\ SignalOk(input) =>
            (Classify(input) = "priced" <=> Delta(input) >= Threshold)
            /\ (Classify(input) = "below-threshold" <=> Delta(input) < Threshold))
    /\ Delta(HappyInput) = 25000
    /\ Delta(BoundaryInput) = Threshold
    /\ Delta(AccInput) = 20000
    /\ Delta(AccBoundaryInput) = Threshold
    /\ Classify(AccBoundaryInput) = "priced"
    /\ RemediationValid(AccBoundaryInput)
    /\ RemediationValid(BoundaryInput)
    /\ Classify(HappyInput) = "priced"
    /\ Classify(BoundaryInput) = "priced"
    /\ Classify(AccInput) = "priced"

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

HistoryDecisionEvidenceSound ==
    \A i \in 1..Len(history) :
        LET result == history[i]
            input == result.input
        IN /\ (result.classification = "priced" =>
                /\ Eligible(input)
                /\ RemediationValid(input)
                /\ input.exclusion = "none"
                /\ PriceEvidenceValid(input)
                /\ input.lookback # Missing
                /\ input.lookback >= RequiredMinDays
                /\ SignalPresent(input)
                /\ QuantitiesOk(input)
                /\ CostsValid(input)
                /\ SignalOk(input)
                /\ Delta(input) > 0
                /\ Delta(input) >= Threshold
                /\ result.savings = Delta(input))
           /\ (result.classification # "priced" => result.savings = 0)
           /\ (result.classification = "excluded" => input.exclusion # "none")

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "excluded" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)










HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(HappyInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 25000
    /\ history[2] = Result(HappyInput)
    /\ history[2] = history[1]
    /\ public_result = history[2]
    /\ consumer_result = public_result
    /\ publication = <<25000>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = Result(HappyInput)
    /\ history[1].classification = "priced"
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = history[1]
    /\ public_result = history[4]
    /\ consumer_result = public_result
    /\ publication = <<25000>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Threshold
    /\ public_result = history[1]
    /\ consumer_result = public_result
    /\ publication = <<Threshold>>

AcceleratorEdgeWitness ==
    /\ Scenario = "accelerator-edge"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1] = Result(AccBoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Threshold
    /\ public_result = history[1]
    /\ consumer_result = public_result
    /\ publication = <<Threshold>>

PriceFailureWitness ==
    /\ Scenario = "price-failure"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = Result(HappyInput)
    /\ history[1].classification = "priced"
    /\ history[2] = Result(FutureDatedPriceInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(BadScopePriceInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = history[1]
    /\ public_result = history[4]
    /\ consumer_result = public_result
    /\ publication = <<25000>>

AcceleratorPriceFailureWitness ==
    /\ Scenario = "accelerator-price-failure"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = Result(AccInput)
    /\ history[1].classification = "priced"
    /\ history[2] = Result(FuturePublicationAccInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(BadScopeAccInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = history[1]
    /\ public_result = history[4]
    /\ consumer_result = public_result
    /\ publication = <<20000>>

NegativeClassification ==
    CASE Scenario = "negative-memory-active-signal" -> "below-threshold"
      [] Scenario = "negative-accelerator-active-signal" -> "below-threshold"
      [] Scenario = "negative-below-threshold" -> "below-threshold"
      [] OTHER -> "not-assessed"

NegativeWitness ==
    /\ Scenario \in {"negative-no-observation", "negative-no-price",
                     "negative-no-target-price", "negative-below-threshold",
                     "negative-accelerator-no-observation", "negative-future-price",
                     "negative-bad-price-scope", "negative-accelerator-future-price",
                     "negative-accelerator-bad-price-scope",
                     "negative-memory-active-signal", "negative-accelerator-active-signal"}
    /\ phase = "done"
    /\ Classify(NegativeInput) = NegativeClassification
    /\ PricedSavings(NegativeInput) = 0
    /\ Len(history) = 2
    /\ history[1] = Result(PreviousValidInput)
    /\ history[1].classification = "priced"
    /\ history[2].input = NegativeInput
    /\ history[2].classification = NegativeClassification
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = public_result
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedPriceFailure == ~PriceFailureWitness
NotReachedAcceleratorEdge == ~AcceleratorEdgeWitness
NotReachedAcceleratorPriceFailure == ~AcceleratorPriceFailureWitness
NotReachedNegative == ~NegativeWitness
NamedNegativeOutcome ==
    CASE Scenario = "negative-below-threshold" ->
        Classify(NegativeInput) = "below-threshold"
      [] Scenario = "negative-memory-active-signal" ->
        Classify(NegativeInput) = "below-threshold"
      [] Scenario = "negative-accelerator-active-signal" ->
        Classify(NegativeInput) = "below-threshold"
      [] OTHER -> Classify(NegativeInput) = "not-assessed"
====