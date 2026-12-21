---- MODULE AssessmentWec201 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec201"
CurInputID == "aws-inventory-v2-aie06"
ConsumerID == "aws-inventory-v2-aitsavings"

CheckID(input) ==
    IF input.check = StoppedCheck
    THEN "wec201.stopped_with_attached_charges"
    ELSE "wec201.low_peak_cpu_memory_headroom"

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
      prot |-> prot, priceBinding |-> "unbound",
      account |-> "123456789012", region |-> "us-east-1",
      resource_kind |-> "AWS::EC2::Instance",
      resource_id |-> IF state = "stopped" THEN "i-stopped" ELSE "i-running",
      evidence_id |-> IF state = "stopped" THEN "stop-evidence" ELSE "run-evidence",
      billing_period |-> "2026-12",
      target_instance_type |-> IF check = CpuCheck THEN "m6i.large" ELSE Missing,
      account_scope |-> "complete", region_scope |-> "complete",
      resource_scope |-> "complete", evidence_scope |-> "complete",
      period_scope |-> "complete"]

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
StoppedLargeCost == Input(StoppedCheck, "stopped", 1000, 1000, 1000, Missing, Missing, Missing, Missing, Missing, "unprotected")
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
CpuMissingTargetType == [CpuPriced EXCEPT !.target_instance_type = Missing]
CpuMissingScope == [CpuPriced EXCEPT !.resource_scope = "missing"]
CpuWrongState == Input(CpuCheck, "stopped", Missing, Missing, Missing, 5, 40, WindowHours, 1000, 600, "unprotected")
AllInputs == {StoppedPriced, StoppedBoundary, StoppedNoEvidence, StoppedWrongState,
              StoppedProtected, StoppedLargeCost, MissingAttachedRate, CpuPriced,
              CpuNoMatchHighCpu, CpuNoMatchLowHeadroom, CpuMissingWindow, CpuWrongState,
              MissingCpu, MissingMemory, MissingCurrentCost, MissingTargetCost,
              CpuBoundary, CpuAboveBoundary, NegativeStoppedRate, NegativeEip,
              NegativeStoppedGib, NegativeCpuCost, InvalidWindow, ProtectedCpu,
              OrphanedRateWithEip, CpuMissingTargetType, CpuMissingScope}

RequiredState(check) == IF check = StoppedCheck THEN "stopped" ELSE "running"

DependencyScope(input) ==
    input.account_scope = "complete" /\ input.region_scope = "complete"
        /\ input.resource_scope = "complete" /\ input.evidence_scope = "complete"
        /\ input.period_scope = "complete"

AttachedEvidence(input) == input.gib # Missing \/ input.eip # Missing

StoppedDelta(input) ==
    LET ebs == IF input.gib # Missing
               THEN input.gib * (IF input.rate # Missing THEN input.rate ELSE 0)
               ELSE 0
        eip == IF input.eip # Missing THEN input.eip ELSE 0
    IN ebs + eip

CpuDelta(input) == input.cur - input.tgt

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
    IF input.state # RequiredState(input.check)
    THEN "not-eligible"
    ELSE IF ~DependencyScope(input)
    THEN "not-assessed"
    ELSE IF input.check = CpuCheck /\ input.target_instance_type = Missing
    THEN "not-assessed"
    ELSE IF input.priceBinding = "unbound"
         /\ ArithmeticClassify(input) \in {"priced", "below-threshold"}
    THEN "not-assessed"
    ELSE ArithmeticClassify(input)

// The report consumer projects public evidence into its own result shape. It
// does not copy the producer result record; IDs and rejection reasons are
// materialized as consumer-facing fields.
ConsumerReason(input, classification) ==
    IF input.state # RequiredState(input.check)
    THEN ""
    ELSE IF ~DependencyScope(input)
    THEN "missing-dependency-scope"
    ELSE IF input.check = CpuCheck /\ input.target_instance_type = Missing
    THEN "missing-target-instance-type"
    ELSE IF input.priceBinding = "unbound"
         /\ ArithmeticClassify(input) \in {"priced", "below-threshold"}
         THEN "unbound-price-evidence"
    ELSE IF classification # "not-assessed"
         THEN ""
    ELSE IF input.check = StoppedCheck
         THEN IF input.gib = Missing /\ input.rate # Missing
              THEN "invalid-rate"
              ELSE IF ~AttachedEvidence(input)
                   THEN "missing-attached-charge"
                   ELSE IF input.gib # Missing /\ input.gib < 0
                        THEN "invalid-quantity"
                        ELSE IF input.gib # Missing /\ input.rate = Missing
                             THEN "missing-attached-charge"
                             ELSE IF (input.gib # Missing /\ input.rate # Missing /\ input.rate < 0)
                                      \/ (input.eip # Missing /\ input.eip < 0)
                                  THEN "invalid-rate"
                                  ELSE "unbound-price-evidence"
    ELSE IF input.cpu = Missing
         THEN "missing-peak-cpu"
         ELSE IF input.mem = Missing
              THEN "missing-memory-percent"
              ELSE IF input.window = Missing
                   THEN "missing-observation-window"
                   ELSE IF input.cur = Missing
                        THEN "missing-current-cost"
                        ELSE IF input.tgt = Missing
                             THEN "missing-target-cost"
                             ELSE IF input.cpu < 0 \/ input.cpu > 100 \/ input.mem < 0
                                      \/ input.mem > 100 \/ input.window <= 0
                                  THEN "invalid-quantity"
                                  ELSE IF input.cur < 0 \/ input.tgt < 0
                                       THEN "invalid-rate"
                                       ELSE "unbound-price-evidence"

ConsumerClassify(input) ==
    IF input.state # RequiredState(input.check)
    THEN "not-eligible"
    ELSE IF ~DependencyScope(input)
    THEN "not-assessed"
    ELSE IF input.check = CpuCheck /\ input.target_instance_type = Missing
    THEN "not-assessed"
    ELSE IF input.priceBinding = "unbound"
         /\ ArithmeticClassify(input) \in {"priced", "below-threshold"}
         THEN "not-assessed"
         ELSE ArithmeticClassify(input)

Reason(input, classification) ==
    IF input.state # RequiredState(input.check)
    THEN ""
    ELSE IF ~DependencyScope(input)
    THEN "missing-dependency-scope"
    ELSE IF input.check = CpuCheck /\ input.target_instance_type = Missing
    THEN "missing-target-instance-type"
    ELSE IF input.priceBinding = "unbound"
         /\ ArithmeticClassify(input) \in {"priced", "below-threshold"}
         THEN "unbound-price-evidence"
    ELSE IF classification # "not-assessed"
         THEN ""
    ELSE IF input.check = StoppedCheck
         THEN IF input.gib = Missing /\ input.rate # Missing
              THEN "invalid-rate"
              ELSE IF ~AttachedEvidence(input)
                   THEN "missing-attached-charge"
                    ELSE IF input.gib # Missing /\ input.gib < 0
                         THEN "invalid-quantity"
                        ELSE IF input.gib # Missing /\ input.rate = Missing
                             THEN "missing-attached-charge"
                             ELSE IF (input.gib # Missing /\ input.rate # Missing /\ input.rate < 0)
                                      \/ (input.eip # Missing /\ input.eip < 0)
                                  THEN "invalid-rate"
                                  ELSE "unbound-price-evidence"
    ELSE IF input.cpu = Missing
         THEN "missing-peak-cpu"
         ELSE IF input.mem = Missing
              THEN "missing-memory-percent"
              ELSE IF input.window = Missing
                   THEN "missing-observation-window"
                   ELSE IF input.cur = Missing
                        THEN "missing-current-cost"
                        ELSE IF input.tgt = Missing
                             THEN "missing-target-cost"
                             ELSE IF input.cpu < 0 \/ input.cpu > 100 \/ input.mem < 0
                                      \/ input.mem > 100 \/ input.window <= 0
                                  THEN "invalid-quantity"
                                  ELSE IF input.cur < 0 \/ input.tgt < 0
                                       THEN "invalid-rate"
                                       ELSE "unbound-price-evidence"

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
    [check_id |-> CheckID(input),
     account |-> input.account,
     region |-> input.region,
     resource_kind |-> input.resource_kind,
     resource_id |-> input.resource_id,
     evidence_id |-> input.evidence_id,
     billing_period |-> input.billing_period,
     classification |-> Classify(input),
     reason |-> Reason(input, Classify(input)),
     savings |-> PricedSavings(input),
     guidance |-> Guidance(input),
     input |-> input]

ConsumerProjection(input) ==
    LET classification == ConsumerClassify(input)
        savings == IF classification = "not-assessed" THEN Missing
                   ELSE PricedSavings(input)
        guidance == IF classification = "priced" /\ input.prot = "unprotected"
                    THEN "clean-up" ELSE ""
    IN IF classification = "not-matched" \/ classification = "not-eligible"
       THEN NoConsumerResult
       ELSE [check_id |-> CheckID(input),
             account |-> input.account,
             region |-> input.region,
             resource_kind |-> input.resource_kind,
             resource_id |-> input.resource_id,
             evidence_id |-> input.evidence_id,
             billing_period |-> input.billing_period,
             classification |-> classification,
             reason |-> ConsumerReason(input, classification),
             savings |-> savings,
             guidance |-> guidance,
             input |-> input]

PublicScalarInputsAreUnpriced ==
    \A input \in AllInputs :
        input.priceBinding = "unbound" =>
            Classify(input) \in {"not-assessed", "not-eligible", "not-matched"}
                /\ PricedSavings(input) \in {Missing, NoSavings}
                /\ Guidance(input) = ""

NoResult ==
    [check_id |-> "",
     account |-> "",
     region |-> "",
     resource_kind |-> "",
     resource_id |-> "",
     evidence_id |-> "",
     billing_period |-> "",
     classification |-> "not-eligible",
     reason |-> "",
     savings |-> Missing,
     guidance |-> "",
     input |-> Input("", "", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")]

NoConsumerResult ==
    [check_id |-> "",
     account |-> "",
     region |-> "",
     resource_kind |-> "",
     resource_id |-> "",
     evidence_id |-> "",
     billing_period |-> "",
     classification |-> "not-eligible",
     reason |-> "",
     savings |-> Missing,
     guidance |-> "",
     input |-> Input("", "", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected")]

Calls ==
    CASE Scenario = "happy" -> <<StoppedPriced, CpuPriced>>
      [] Scenario = "failure" -> <<StoppedPriced, StoppedNoEvidence, MissingAttachedRate, MissingCpu, MissingMemory, CpuMissingWindow, MissingCurrentCost, MissingTargetCost, NegativeStoppedRate, NegativeEip, NegativeStoppedGib, NegativeCpuCost, InvalidWindow, CpuMissingTargetType, CpuMissingScope, StoppedPriced>>
      [] Scenario = "edge" -> <<StoppedBoundary, StoppedLargeCost, ProtectedCpu, CpuAboveBoundary>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoConsumerResult
    /\ history = <<>>
    /\ publication = <<>>

ExpectedResult(input) ==
    IF Classify(input) = "not-matched" \/ Classify(input) = "not-eligible"
    THEN NoResult
    ELSE Result(input)

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == ExpectedResult(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = ConsumerProjection(Calls[call])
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
    /\ consumer_result \in {NoConsumerResult} \cup {ConsumerProjection(i) : i \in AllInputs}
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..2000} \cup {<<>>}
    /\ NoSavings \notin 0..2000

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.target_instance_type = Missing \/ input.target_instance_type = "m6i.large"
         /\ input.account_scope \in {"complete", "missing"}
         /\ input.region_scope \in {"complete", "missing"}
         /\ input.resource_scope \in {"complete", "missing"}
         /\ input.evidence_scope \in {"complete", "missing"}
         /\ input.period_scope \in {"complete", "missing"}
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
         /\ input.target_instance_type # Missing /\ DependencyScope(input)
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
    /\ Classify(CpuMissingTargetType) = "not-assessed"
    /\ Classify(CpuMissingScope) = "not-assessed"
    /\ Classify(MissingAttachedRate) = "not-assessed"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (ArithmeticClassify(input) \in {"priced", "below-threshold"} =>
            (ArithmeticClassify(input) = "priced" <=> Delta(input) > 0 /\ Delta(input) >= SavingsThreshold))
    /\ StoppedDelta(StoppedPriced) = 1000
    /\ StoppedDelta(StoppedBoundary) = SavingsThreshold
    /\ StoppedDelta(StoppedLargeCost) = 1001000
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
    /\ Classify(StoppedLargeCost) = "not-assessed"
    /\ Classify(CpuMissingTargetType) = "not-assessed"
    /\ Classify(CpuMissingScope) = "not-assessed"
    /\ Classify(ProtectedCpu) = "not-assessed"
    /\ Guidance(ProtectedCpu) = ""
    /\ Reason(CpuMissingTargetType, Classify(CpuMissingTargetType)) = "missing-target-instance-type"
    /\ Reason(CpuMissingScope, Classify(CpuMissingScope)) = "missing-dependency-scope"
    /\ PricedSavings(StoppedLargeCost) = Missing

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = ExpectedResult(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result.check_id = public_result.check_id
    /\ consumer_result.account = public_result.account
    /\ consumer_result.region = public_result.region
    /\ consumer_result.resource_kind = public_result.resource_kind
    /\ consumer_result.resource_id = public_result.resource_id
    /\ consumer_result.evidence_id = public_result.evidence_id
    /\ consumer_result.billing_period = public_result.billing_period
    /\ consumer_result.classification = public_result.classification
    /\ consumer_result.reason = public_result.reason
    /\ (Len(history) > 0 /\ ConsumerProjection(history[Len(history)].input) # NoConsumerResult =>
        consumer_result.check_id = CheckID(history[Len(history)].input)
            /\ consumer_result.reason = ConsumerReason(
                history[Len(history)].input,
                consumer_result.classification))
    /\ consumer_result.savings = public_result.savings
    /\ consumer_result.guidance = public_result.guidance
    /\ (Len(history) = 0 => consumer_result = NoConsumerResult)
    /\ (Len(history) > 0 =>
        consumer_result = ConsumerProjection(history[Len(history)].input))
    /\ \A input \in AllInputs :
        (Classify(input) \notin {"not-matched", "not-eligible"} =>
            ConsumerProjection(input).check_id = CheckID(input)
                /\ (ConsumerProjection(input).classification = "not-assessed"
                    => ConsumerProjection(input).reason # ""))

NoUnverifiedPublication ==
    /\ (public_result.savings \in {Missing, NoSavings} => publication = <<>>)
    /\ (public_result.classification = "not-assessed" => public_result.savings = Missing)
    /\ (public_result.classification = "not-matched" => public_result.savings = NoSavings)
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-matched" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result # NoResult /\ public_result.classification = "not-eligible" =>
        public_result.savings = NoSavings)
    /\ (public_result.classification = "below-threshold" => public_result.savings = NoSavings)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result = NoResult => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ UnboundPricesAreNeverClaimed
    /\ PublicScalarInputsAreUnpriced
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(StoppedPriced)
    /\ history[1].check_id = "wec201.stopped_with_attached_charges"
    /\ history[1].classification = "not-assessed"
    /\ history[1].account = "123456789012"
    /\ history[1].region = "us-east-1"
    /\ history[1].resource_kind = "AWS::EC2::Instance"
    /\ history[1].resource_id = "i-stopped"
    /\ history[1].evidence_id = "stop-evidence"
    /\ history[1].billing_period = "2026-12"
    /\ history[1].reason = "unbound-price-evidence"
    /\ history[1].savings = Missing
    /\ history[2] = Result(CpuPriced)
    /\ history[2].check_id = "wec201.low_peak_cpu_memory_headroom"
    /\ history[2].classification = "not-assessed"
    /\ history[2].account = "123456789012"
    /\ history[2].region = "us-east-1"
    /\ history[2].resource_kind = "AWS::EC2::Instance"
    /\ history[2].resource_id = "i-running"
    /\ history[2].evidence_id = "run-evidence"
    /\ history[2].billing_period = "2026-12"
    /\ history[2].reason = "unbound-price-evidence"
    /\ history[2].savings = Missing
    /\ public_result = history[2]
    /\ consumer_result = ConsumerProjection(CpuPriced)
    /\ consumer_result.check_id = "wec201.low_peak_cpu_memory_headroom"
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.reason = "unbound-price-evidence"
    /\ consumer_result.account = "123456789012"
    /\ consumer_result.region = "us-east-1"
    /\ consumer_result.resource_kind = "AWS::EC2::Instance"
    /\ consumer_result.resource_id = "i-running"
    /\ consumer_result.evidence_id = "run-evidence"
    /\ consumer_result.billing_period = "2026-12"
    /\ consumer_result.savings = Missing
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ UnboundPricesAreNeverClaimed
    /\ PublicScalarInputsAreUnpriced
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 16
    /\ history[1] = Result(StoppedPriced)
    /\ history[1].classification = "not-assessed"
    /\ history[1].reason = "unbound-price-evidence"
    /\ history[1].savings = Missing
    /\ history[2] = Result(StoppedNoEvidence)
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "missing-attached-charge"
    /\ history[2].savings = Missing
    /\ history[3] = Result(MissingAttachedRate)
    /\ history[3].classification = "not-assessed"
    /\ history[4] = Result(MissingCpu)
    /\ history[4].classification = "not-assessed"
    /\ history[4].reason = "missing-peak-cpu"
    /\ history[5] = Result(MissingMemory)
    /\ history[5].classification = "not-assessed"
    /\ history[5].reason = "missing-memory-percent"
    /\ history[6] = Result(CpuMissingWindow)
    /\ history[6].classification = "not-assessed"
    /\ history[6].reason = "missing-observation-window"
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
    /\ history[14] = Result(CpuMissingTargetType)
    /\ history[14].check_id = "wec201.low_peak_cpu_memory_headroom"
    /\ history[14].classification = "not-assessed"
    /\ history[14].reason = "missing-target-instance-type"
    /\ history[14].savings = Missing
    /\ history[15] = Result(CpuMissingScope)
    /\ history[15].check_id = "wec201.low_peak_cpu_memory_headroom"
    /\ history[15].classification = "not-assessed"
    /\ history[15].reason = "missing-dependency-scope"
    /\ history[15].input.resource_scope = "missing"
    /\ history[15].savings = Missing
    /\ history[16].check_id = "wec201.stopped_with_attached_charges"
    /\ history[16].classification = "not-assessed"
    /\ history[16].reason = "unbound-price-evidence"
    /\ history[2].reason = "missing-attached-charge"
    /\ history[3].reason = "missing-attached-charge"
    /\ history[9].reason = "invalid-rate"
    /\ history[10].reason = "invalid-rate"
    /\ history[11].reason = "invalid-quantity"
    /\ history[12].reason = "invalid-rate"
    /\ history[13].reason = "invalid-quantity"
    /\ history[4].reason = "missing-peak-cpu"
    /\ history[5].reason = "missing-memory-percent"
    /\ history[6].reason = "missing-observation-window"
    /\ history[16].savings = Missing
    /\ public_result = history[16]
    /\ consumer_result = ConsumerProjection(StoppedPriced)
    /\ consumer_result.check_id = "wec201.stopped_with_attached_charges"
    /\ consumer_result.account = "123456789012"
    /\ consumer_result.region = "us-east-1"
    /\ consumer_result.resource_kind = "AWS::EC2::Instance"
    /\ consumer_result.resource_id = "i-stopped"
    /\ consumer_result.evidence_id = "stop-evidence"
    /\ consumer_result.billing_period = "2026-12"
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.reason = "unbound-price-evidence"
    /\ consumer_result.savings = Missing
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
    /\ history[2] = Result(StoppedLargeCost)
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "unbound-price-evidence"
    /\ history[2].input.gib = 1000
    /\ history[2].input.rate = 1000
    /\ history[2].input.eip = 1000
    /\ StoppedDelta(history[2].input) = 1001000
    /\ history[2].savings = Missing
    /\ history[3] = Result(ProtectedCpu)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = Missing
    /\ history[3].guidance = ""
    /\ Classify(CpuAboveBoundary) = "not-matched"
    /\ history[4] = NoResult
    /\ public_result = NoResult
    /\ consumer_result = NoConsumerResult
    /\ ConsumerProjection(CpuAboveBoundary) = NoConsumerResult
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
================