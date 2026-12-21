---- MODULE AssessmentWec201 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec201"
CurInputID == "aws-inventory-v2-aie06"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"stopped-attached-charges", "low-peak-cpu-memory-headroom"}
States == {"running", "stopped"}
Protections == {"unprotected", "retained", "protected"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible", "not-matched"}
PriceBinding == {"unbound"}
Missing == "missing"
NoSavings == "no-savings"
RateDomain == {Missing, -1, 0, 5, 10, 1000}
CostDomain == {Missing, -1, 0, 400, 600, 1000}
PercentDomain == {Missing, 0, 5, 40, 70, 80, 100}

SavingsThreshold == 100
CpuCeiling == 10
MemCeiling == 60
WindowHours == 720

Input(check, state, gib, rate, eip, cpu, mem, window, cur, tgt, prot) ==
    [check |-> check, state |-> state, gib |-> gib, rate |-> rate, eip |-> eip,
     cpu |-> cpu, mem |-> mem, window |-> window, cur |-> cur, tgt |-> tgt,
     prot |-> prot, priceBinding |-> "unbound"]

StoppedCheck == "stopped-attached-charges"
CpuCheck == "low-peak-cpu-memory-headroom"
NegativeStoppedRate == Input(StoppedCheck, "stopped", 100, -1, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")
NegativeEip == Input(StoppedCheck, "stopped", Missing, Missing, -1, Missing, Missing, Missing, Missing, Missing, "unprotected")
NegativeStoppedGib == Input(StoppedCheck, "stopped", -1, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")
NegativeCpuCost == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, -1, 600, "unprotected")
InvalidWindow == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, 0, 1000, 600, "unprotected")
ProtectedCpu == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, 1000, 600, "protected")

StoppedPriced == Input(StoppedCheck, "stopped", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")
StoppedBoundary == Input(StoppedCheck, "stopped", 10, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")
StoppedNoEvidence == Input(StoppedCheck, "stopped", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")
StoppedWrongState == Input(StoppedCheck, "running", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")
StoppedProtected == Input(StoppedCheck, "stopped", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "protected")
StoppedOverflow == Input(StoppedCheck, "stopped", 1000, 1000, 1000, Missing, Missing, Missing, Missing, Missing, "unprotected")
MissingAttachedRate == Input(StoppedCheck, "stopped", 100, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")
OrphanedRateWithEip == Input(StoppedCheck, "stopped", Missing, 10, 150, Missing, Missing, Missing, Missing, Missing, "unprotected")
MissingCpu == Input(CpuCheck, "running", Missing, Missing, Missing, Missing, 40, WindowHours, 1000, 600, "unprotected")
MissingMemory == Input(CpuCheck, "running", Missing, Missing, Missing, 5, Missing, WindowHours, 1000, 600, "unprotected")
MissingCurrentCost == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, Missing, 600, "unprotected")
MissingTargetCost == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, 1000, Missing, "unprotected")
CpuBoundary == Input(CpuCheck, "running", Missing, Missing, Missing, 10, 60, WindowHours, 700, 600, "unprotected")
CpuAboveBoundary == Input(CpuCheck, "running", Missing, Missing, Missing, 11, 60, WindowHours, 700, 600, "unprotected")
CpuPriced == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, 1000, 600, "unprotected")
CpuNoMatchHighCpu == Input(CpuCheck, "running", Missing, Missing, Missing, 80, 40, WindowHours, 1000, 600, "unprotected")
CpuNoMatchLowHeadroom == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 70, WindowHours, 1000, 600, "unprotected")
CpuMissingWindow == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, Missing, 1000, 600, "unprotected")
CpuWrongState == Input(CpuCheck, "stopped", Missing, Missing, Missing, 5, 40, WindowHours, 1000, 600, "unprotected")
AllInputs == {StoppedPriced, StoppedBoundary, StoppedNoEvidence, StoppedWrongState,
              StoppedProtected, StoppedOverflow, MissingAttachedRate, CpuPriced,
              CpuNoMatchHighCpu, CpuNoMatchLowHeadroom, CpuMissingWindow, CpuWrongState,
              MissingCpu, MissingMemory, MissingCurrentCost, MissingTargetCost,
              CpuBoundary, CpuAboveBoundary, NegativeStoppedRate, NegativeEip,
              NegativeStoppedGib, NegativeCpuCost, InvalidWindow, ProtectedCpu,
              OrphanedRateWithEip}

RequiredState(check) == IF check = StoppedCheck THEN "stopped" ELSE "running"

AttachedEvidence(input) == input.gib # Missing \/ input.eip # Missing

StoppedDelta(input) ==
    (IF input.gib # Missing
     THEN input.gib * (IF input.rate # Missing THEN input.rate ELSE 0)
     ELSE 0)
    + (IF input.eip # Missing THEN input.eip ELSE 0)

CpuDelta(input) == input.cur - input.tgt

ArithmeticSafe(input) ==
    IF input.check = StoppedCheck
    THEN IF input.gib = Missing
         THEN TRUE
         ELSE IF input.rate = Missing
              THEN TRUE
              ELSE IF input.gib * input.rate > 2000
                   THEN FALSE
                   ELSE IF input.eip = Missing
                        THEN TRUE
                        ELSE IF input.eip > 1000
                             THEN FALSE
                             ELSE input.gib * input.rate + input.eip <= 2000
    ELSE TRUE

ArithmeticClassify(input) ==
    IF input.state # RequiredState(input.check)
    THEN "not-eligible"
    ELSE IF input.check = StoppedCheck
         THEN OldClassify(input)
         ELSE IF input.cpu = Missing \/ input.mem = Missing \/ input.window = Missing
                   \/ input.cur = Missing \/ input.tgt = Missing
              THEN "not-assessed"
              ELSE IF input.cpu < 0 \/ input.cpu > 100 \/ input.mem < 0 \/ input.mem > 100
                        \/ input.window <= 0 \/ input.cur < 0 \/ input.tgt < 0
                   THEN "not-assessed"
                   ELSE IF input.cpu > CpuCeiling \/ input.mem > MemCeiling
                        THEN "not-matched"
                        ELSE OldClassify(input)

Classify(input) ==
    IF input.priceBinding = "unbound"
         /\ ArithmeticClassify(input) \in {"priced", "below-threshold"}
    THEN "not-assessed"
    ELSE ArithmeticClassify(input)

// This policy model has only unbound scalar inputs; no fictitious quote source,
// date or currency is admitted as evidence.

OldClassify(input) ==
    IF input.state # RequiredState(input.check)
    THEN "not-eligible"
    ELSE IF input.check = StoppedCheck
         THEN IF input.gib = Missing /\ input.rate # Missing
              THEN "not-assessed"
              ELSE IF ~AttachedEvidence(input)
              THEN "not-assessed"
              ELSE IF input.gib # Missing /\ input.gib < 0
                   THEN "not-assessed"
                   ELSE IF input.gib # Missing /\ input.rate = Missing
                        THEN "not-assessed"
                          ELSE IF (input.gib # Missing /\ input.rate # Missing /\ input.rate < 0)
                                 \/ (input.eip # Missing /\ input.eip < 0)
                             THEN "not-assessed"
                             ELSE IF ~ArithmeticSafe(input)
                                  THEN "not-assessed"
                                  ELSE IF StoppedDelta(input) > 0 /\ StoppedDelta(input) >= SavingsThreshold
                                       THEN "priced"
                                       ELSE "below-threshold"
         ELSE IF input.cpu = Missing THEN "not-assessed"
              ELSE IF input.mem = Missing THEN "not-assessed"
                   ELSE IF input.window = Missing THEN "not-assessed"
                        ELSE IF input.cur = Missing THEN "not-assessed"
                             ELSE IF input.tgt = Missing THEN "not-assessed"
            ELSE IF input.cpu < 0 \/ input.cpu > 100 \/ input.mem < 0 \/ input.mem > 100 \/ input.window <= 0
                                       THEN "not-assessed"
                                       ELSE IF input.cur < 0 \/ input.tgt < 0
                                            THEN "not-assessed"
                                            ELSE IF input.cpu > CpuCeiling
                                                     \/ input.mem > MemCeiling
                                                 THEN "not-matched"
                                                 ELSE IF CpuDelta(input) > 0 /\ CpuDelta(input) >= SavingsThreshold
                                                      THEN "priced"
                                                      ELSE "below-threshold"

Delta(input) == IF input.check = StoppedCheck THEN StoppedDelta(input) ELSE CpuDelta(input)

PricedSavings(input) ==
    IF Classify(input) = "not-assessed"
    THEN Missing
    ELSE NoSavings

Guidance(input) ==
    IF Classify(input) = "priced" /\ input.prot = "unprotected"
    THEN "clean-up"
    ELSE ""

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     guidance |-> Guidance(input),
     input |-> input]

PublicScalarInputsAreUnpriced ==
    \A input \in AllInputs :
        input.priceBinding = "unbound" =>
            Classify(input) \in {"not-assessed", "not-eligible", "not-matched"}
                /\ PricedSavings(input) \in {Missing, NoSavings}
                /\ Guidance(input) = ""

NoResult ==
    [classification |-> "not-eligible",
     savings |-> Missing,
     guidance |-> "",
     input |-> Input("", "", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")]

Calls ==
    CASE Scenario = "happy" -> <<StoppedPriced, CpuPriced>>
      [] Scenario = "failure" -> <<StoppedPriced, StoppedNoEvidence, MissingAttachedRate, MissingCpu, MissingMemory, CpuMissingWindow, MissingCurrentCost, MissingTargetCost, NegativeStoppedRate, NegativeEip, NegativeStoppedGib, NegativeCpuCost, InvalidWindow>>
      [] Scenario = "edge" -> <<StoppedBoundary, StoppedOverflow, ProtectedCpu, CpuAboveBoundary>>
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

UnboundPricesAreNeverClaimed ==
    \A input \in AllInputs :
        (input.priceBinding = "unbound"
            /\ ArithmeticClassify(input) \in {"priced", "below-threshold"}
            => Classify(input) = "not-assessed" /\ PricedSavings(input) = Missing)

SavingsTypes ==
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" => PricedSavings(input) \in 1..2000)
    /\ \A input \in AllInputs :
         (Classify(input) = "not-assessed" => PricedSavings(input) = Missing)
    /\ \A input \in AllInputs :
         (Classify(input) \in {"not-matched", "below-threshold", "not-eligible"}
          => PricedSavings(input) = NoSavings)
    /\ NoResult.savings = Missing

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
    /\ publication \in {<<n>> : n \in 0..2000} \cup {<<>>}
    /\ NoSavings \notin 0..2000

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.state \in States
         /\ input.prot \in Protections
         /\ input.priceBinding \in PriceBinding
         /\ input.gib \in -1000..1000 \/ input.gib = Missing
         /\ input.rate \in RateDomain
         /\ input.eip \in CostDomain
         /\ input.cpu \in PercentDomain
         /\ input.mem \in PercentDomain
         /\ input.window \in 0..10000 \/ input.window = Missing
         /\ input.cur \in CostDomain
         /\ input.tgt \in CostDomain
    /\ \A input \in AllInputs : input.check = StoppedCheck
         => input.window = Missing

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (input.state = RequiredState(input.check) <=> Classify(input) # "not-eligible")
    /\ Classify(StoppedWrongState) = "not-eligible"
    /\ Classify(CpuWrongState) = "not-eligible"
    /\ ArithmeticClassify(StoppedPriced) = "priced"
    /\ ArithmeticClassify(CpuPriced) = "priced"
    /\ Classify(StoppedPriced) = "not-assessed"
    /\ Classify(CpuPriced) = "not-assessed"
    /\ Classify(StoppedBoundary) = "not-assessed"
    /\ Classify(CpuBoundary) = "not-assessed"

StoppedNoEvidenceHasNoSavings ==
    \A input \in AllInputs :
        (input.check = StoppedCheck /\ ~AttachedEvidence(input) => Classify(input) = "not-assessed")
    /\ Classify(StoppedNoEvidence) = "not-assessed"
    /\ PricedSavings(StoppedNoEvidence) = Missing

CpuGatesAreExact ==
    \A input \in AllInputs :
        (input.check = CpuCheck /\ input.state = "running"
         /\ input.cpu # Missing /\ input.mem # Missing
         /\ input.window # Missing /\ input.cur # Missing /\ input.tgt # Missing
         /\ input.cpu \in 0..100 /\ input.mem \in 0..100 /\ input.window > 0
         /\ input.cur >= 0 /\ input.tgt >= 0
         => (Classify(input) = "not-matched" <=> input.cpu > CpuCeiling \/ input.mem > MemCeiling))
    /\ Classify(CpuNoMatchHighCpu) = "not-matched"
    /\ Classify(CpuNoMatchLowHeadroom) = "not-matched"
    /\ Classify(CpuAboveBoundary) = "not-matched"
    /\ Classify(CpuBoundary) = "not-assessed"
    /\ Classify(CpuMissingWindow) = "not-assessed"
    /\ Classify(MissingCpu) = "not-assessed"
    /\ Classify(MissingMemory) = "not-assessed"
    /\ Classify(MissingCurrentCost) = "not-assessed"
    /\ Classify(MissingTargetCost) = "not-assessed"
    /\ Classify(MissingAttachedRate) = "not-assessed"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (ArithmeticClassify(input) \in {"priced", "below-threshold"} =>
            (ArithmeticClassify(input) = "priced" <=> Delta(input) > 0 /\ Delta(input) >= SavingsThreshold))
    /\ StoppedDelta(StoppedPriced) = 1000
    /\ StoppedDelta(StoppedBoundary) = SavingsThreshold
    /\ CpuDelta(CpuPriced) = 400
    /\ ArithmeticClassify(StoppedBoundary) = "priced"
    /\ ArithmeticClassify(CpuBoundary) = "priced"
    /\ Classify(StoppedBoundary) = "not-assessed"
    /\ Classify(CpuBoundary) = "not-assessed"
    /\ UnboundPricesAreNeverClaimed
    /\ Classify(CpuAboveBoundary) = "not-matched"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = Missing
    /\ Classify(StoppedNoEvidence) = "not-assessed"
    /\ Classify(MissingAttachedRate) = "not-assessed"
    /\ Classify(MissingCpu) = "not-assessed"
    /\ Classify(MissingMemory) = "not-assessed"
    /\ Classify(CpuMissingWindow) = "not-assessed"
    /\ Classify(MissingCurrentCost) = "not-assessed"
    /\ Classify(MissingTargetCost) = "not-assessed"
    /\ Classify(OrphanedRateWithEip) = "not-assessed"
    /\ PricedSavings(OrphanedRateWithEip) = Missing

NotMatchedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-matched" => PricedSavings(input) = NoSavings
    /\ Classify(CpuNoMatchHighCpu) = "not-matched"
    /\ PricedSavings(CpuNoMatchHighCpu) = NoSavings
    /\ Classify(CpuAboveBoundary) = "not-matched"
    /\ PricedSavings(CpuAboveBoundary) = NoSavings

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)
    /\ \A input \in AllInputs :
        input.priceBinding = "unbound" => Classify(input) # "priced"

ProtectionBlocksGuidance ==
    \A input \in AllInputs :
        (Classify(input) = "priced" /\ input.prot # "unprotected" => Guidance(input) = "")
    /\ Guidance(StoppedPriced) = ""
    /\ Guidance(StoppedProtected) = ""
    /\ Guidance(CpuNoMatchHighCpu) = ""
    /\ Classify(NegativeStoppedRate) = "not-assessed"
    /\ Classify(NegativeEip) = "not-assessed"
    /\ Classify(NegativeStoppedGib) = "not-assessed"
    /\ Classify(NegativeCpuCost) = "not-assessed"
    /\ Classify(InvalidWindow) = "not-assessed"
    /\ Classify(StoppedOverflow) = "not-assessed"
    /\ Classify(ProtectedCpu) = "not-assessed"
    /\ Guidance(ProtectedCpu) = ""
    /\ PricedSavings(StoppedOverflow) = Missing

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
    /\ (public_result.savings \in {Missing, NoSavings} => publication = <<>>)
    /\ (public_result.classification = "not-assessed" => public_result.savings = Missing)
    /\ (public_result.classification = "not-matched" => public_result.savings = NoSavings)
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-matched" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => public_result.savings = NoSavings)
    /\ (public_result.classification = "below-threshold" => public_result.savings = NoSavings)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ UnboundPricesAreNeverClaimed
    /\ PublicScalarInputsAreUnpriced
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(StoppedPriced)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = Missing
    /\ history[2] = Result(CpuPriced)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = Missing
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ UnboundPricesAreNeverClaimed
    /\ PublicScalarInputsAreUnpriced
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 13
    /\ history[1] = Result(StoppedPriced)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = Missing
    /\ history[2] = Result(StoppedNoEvidence)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = Missing
    /\ history[3] = Result(MissingAttachedRate)
    /\ history[3].classification = "not-assessed"
    /\ history[4] = Result(MissingCpu)
    /\ history[4].classification = "not-assessed"
    /\ history[5] = Result(MissingMemory)
    /\ history[5].classification = "not-assessed"
    /\ history[6] = Result(CpuMissingWindow)
    /\ history[6].classification = "not-assessed"
    /\ history[7] = Result(MissingCurrentCost)
    /\ history[7].classification = "not-assessed"
    /\ history[8] = Result(MissingTargetCost)
    /\ history[8].classification = "not-assessed"
    /\ history[9] = Result(NegativeStoppedRate)
    /\ history[9].classification = "not-assessed"
    /\ history[10] = Result(NegativeEip)
    /\ history[10].classification = "not-assessed"
    /\ history[11] = Result(NegativeStoppedGib)
    /\ history[11].classification = "not-assessed"
    /\ history[12] = Result(NegativeCpuCost)
    /\ history[12].classification = "not-assessed"
    /\ history[13] = Result(InvalidWindow)
    /\ history[13].classification = "not-assessed"
    /\ history[13].savings = Missing
    /\ public_result = history[13]
    /\ consumer_result = history[13]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ UnboundPricesAreNeverClaimed
    /\ PublicScalarInputsAreUnpriced
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(StoppedBoundary)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = Missing
    /\ StoppedDelta(StoppedBoundary) = SavingsThreshold
    /\ history[2] = Result(StoppedOverflow)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = Missing
    /\ history[3] = Result(ProtectedCpu)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = Missing
    /\ history[3].guidance = ""
    /\ history[4] = Result(CpuAboveBoundary)
    /\ history[4].classification = "not-matched"
    /\ history[4].savings = NoSavings
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
================