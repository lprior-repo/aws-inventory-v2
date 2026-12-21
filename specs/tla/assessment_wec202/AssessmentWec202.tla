---- MODULE AssessmentWec202 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "price-failure", "accelerator-price-failure", "accelerator-edge"}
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

(* The finite model abstracts EC2 quote resolution to publication-instant and
   scope validity bits; it checks classifier/publication behavior, not resolver internals. *)
Inst(check, kind, gib, peak, count, pct, lookback, cost, target, exclusion) ==
    [check |-> check, kind |-> kind, gib |-> gib, peak |-> peak, count |-> count,
     pct |-> pct, lookback |-> lookback, price_date_valid |-> TRUE,
     price_scope_valid |-> TRUE, cost |-> cost, target |-> target,
     exclusion |-> exclusion]

MemInst(gib, peak, cost, target, exclusion) ==
    Inst("oversized-memory", "memory-optimized", gib, peak, 0, Missing, 30,
         cost, target, exclusion)
AccInst(count, pct, cost, target, exclusion) ==
    Inst("underused-accelerator", "accelerated-computing", 96, Missing, count,
         pct, 30, cost, target, exclusion)

HappyInput == MemInst(256, 32, 50000, 25000, "none")
NoObsInput == MemInst(256, Missing, 50000, 25000, "none")
MissingSourcePriceInput == MemInst(256, 32, Missing, 25000, "none")
MissingTargetPriceInput == MemInst(256, 32, 50000, Missing, "none")
BoundaryInput == MemInst(50, 12, 11000, 10000, "none")
ProtectedInput == MemInst(256, 32, 50000, 25000, "protection")
AccInput == AccInst(4, 5, 60000, 40000, "none")
AccBoundaryInput == AccInst(4, 5, 41000, 40000, "none")
FuturePublicationAccInput == [AccInput EXCEPT !.price_date_valid = FALSE]
BadScopeAccInput == [AccInput EXCEPT !.price_scope_valid = FALSE]
ComputeInput == Inst("oversized-memory", "compute-optimized", 256, 32, 0,
                      Missing, 30, 50000, 25000, "none")
FutureDatedPriceInput == [HappyInput EXCEPT !.price_date_valid = FALSE]
BadScopePriceInput == [HappyInput EXCEPT !.price_scope_valid = FALSE]
AllInputs == {HappyInput, NoObsInput, MissingSourcePriceInput,
               MissingTargetPriceInput, BoundaryInput, ProtectedInput,
               AccInput, AccBoundaryInput, FuturePublicationAccInput, BadScopeAccInput,
               ComputeInput, FutureDatedPriceInput, BadScopePriceInput}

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
                                       ELSE IF ~SignalOk(input)
                                            THEN "below-threshold"
                                            ELSE IF Delta(input) >= Threshold
                                                 THEN "priced"
                                                 ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> Inst("", "", 0, Missing, 0, Missing, Missing, Missing, Missing, "none")]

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
         /\ input.count \in 0..16
         /\ input.pct \in {Missing} \cup 0..100
         /\ input.lookback \in {Missing} \cup 0..60
         /\ input.cost \in {Missing} \cup 0..100000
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
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(ComputeInput) = "not-eligible"
    /\ Classify(HappyInput) = "priced"
    /\ Classify(AccInput) = "priced"
    /\ Classify(Inst("underused-accelerator", "memory-optimized", 256, 32, 0,
                      Missing, 30, 50000, 25000, "none")) = "not-eligible"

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
         /\ CostsValid(input) =>
            (Classify(input) = "priced" <=> Delta(input) >= Threshold)
            /\ (Classify(input) = "below-threshold" <=> Delta(input) < Threshold))
    /\ Delta(HappyInput) = 25000
    /\ Delta(BoundaryInput) = Threshold
    /\ Delta(AccInput) = 20000
    /\ Delta(AccBoundaryInput) = Threshold
    /\ Classify(AccBoundaryInput) = "priced"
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
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(HappyInput)
    /\ history[2] = Result(HappyInput)
    /\ history[1] = history[2]
    /\ history[1].classification = "priced"
    /\ history[1].savings = 25000
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<25000>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(HappyInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 25000
    /\ history[2] = Result(MissingSourcePriceInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(MissingTargetPriceInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(HappyInput)
    /\ history[4].classification = "priced"
    /\ history[4].savings = 25000
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = <<25000>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1000
    /\ Delta(BoundaryInput) = Threshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<1000>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

AcceleratorEdgeWitness ==
    /\ Scenario = "accelerator-edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(AccBoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Threshold
    /\ Delta(AccBoundaryInput) = Threshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<Threshold>>

NotReachedAcceleratorEdge == ~AcceleratorEdgeWitness

AcceleratorPriceFailureWitness ==
    /\ Scenario = "accelerator-price-failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(AccInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 20000
    /\ history[2] = Result(FuturePublicationAccInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(BadScopeAccInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(AccInput)
    /\ history[4].classification = "priced"
    /\ history[4].savings = 20000
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = <<20000>>

NotReachedAcceleratorPriceFailure == ~AcceleratorPriceFailureWitness


PriceFailureWitness ==
    /\ Scenario = "price-failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(HappyInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 25000
    /\ history[2] = Result(FutureDatedPriceInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(BadScopePriceInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(HappyInput)
    /\ history[4].classification = "priced"
    /\ history[4].savings = 25000
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = <<25000>>

NotReachedPriceFailure == ~PriceFailureWitness
====