---- MODULE AssessmentWec201 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

StoppedCheck == "stopped-attached-charges"
CpuCheck == "low-peak-cpu-memory-headroom"
AssessmentID == "aws-inventory-v2-aiwec201"
CurInputID == "aws-inventory-v2-aie06"
ConsumerID == "aws-inventory-v2-aitsavings"
Missing == -999999
MissingTarget == "missing"
NoSavings == -999998
SavingsDomain == {Missing, NoSavings} \cup (0..2000)

CheckID(input) ==
    IF input.check = StoppedCheck
    THEN "ec2.stopped_attached_charges"
    ELSE "ec2.low_peak_cpu_memory_headroom"


Checks == {"stopped-attached-charges", "low-peak-cpu-memory-headroom"}
States == {"running", "stopped"}
Protections == {"unprotected", "retained", "protected"}
Classifications == {"not-assessed", "finding-unpriced", "not-eligible", "not-matched"}
RateDomain == {-1, 0, 5, 10, 1000, Missing}
CostDomain == {-1, 0, 150, 400, 600, 601, 700, 1000, Missing}
PercentDomain == {0, 5, 20, 40, 50, 100, 101, 200, 250, 251, 400, 600, 700, 800, 1000, Missing}

CpuCeiling == 100
MemCeiling == 250
WindowHours == 720

Input(check, state, gib, rate, eip, cpu, mem, window, cur, tgt, prot, inv) ==
      [check |-> check, state |-> state, stopped_hours |-> IF state = "stopped" THEN 25 ELSE Missing,
      inv |-> inv,
      gib |-> gib, rate |-> rate, eip |-> eip,
      cpu |-> cpu, mem |-> mem, window |-> window, cur |-> cur, tgt |-> tgt,
      prot |-> prot,
      account |-> "123456789012", region |-> "us-east-1",
      resource_kind |-> "AWS::EC2::Instance",
      resource_id |-> IF state = "stopped" THEN "i-stopped" ELSE "i-running",
      evidence_id |-> IF state = "stopped" THEN "stop-evidence" ELSE "run-evidence",
      billing_period |-> "2026-12",
      target_instance_type |-> IF check = CpuCheck THEN "m6i.large" ELSE MissingTarget]




NegativeStoppedRate == Input(StoppedCheck, "stopped", 100, -1, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
NegativeEip == Input(StoppedCheck, "stopped", Missing, Missing, -1, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
NegativeStoppedGib == Input(StoppedCheck, "stopped", -1, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
NegativeCpuCost == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, -1, 600, "unprotected", "complete")
InvalidWindow == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, 719, 1000, 600, "unprotected", "complete")
ProtectedCpu == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, 1000, 600, "protected", "complete")

StoppedPriced == Input(StoppedCheck, "stopped", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
StoppedBoundary == Input(StoppedCheck, "stopped", 10, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
StoppedDurationBoundary == [StoppedBoundary EXCEPT !.stopped_hours = 24]
StoppedAboveDurationBoundary == [StoppedBoundary EXCEPT !.stopped_hours = 26]
StoppedMissingDuration == [StoppedBoundary EXCEPT !.stopped_hours = Missing]
StoppedInvalidDuration == [StoppedBoundary EXCEPT !.stopped_hours = -1]
StoppedNoEvidence == Input(StoppedCheck, "stopped", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", "missing")
StoppedEmptyInventory == [StoppedNoEvidence EXCEPT !.inv = "complete"]
StoppedWrongState == Input(StoppedCheck, "running", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
StoppedProtected == Input(StoppedCheck, "stopped", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "protected", "complete")
StoppedLargeCost == Input(StoppedCheck, "stopped", 1000, 1000, 1000, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
MissingAttachedRate == Input(StoppedCheck, "stopped", 100, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
OrphanedRateWithEip == Input(StoppedCheck, "stopped", Missing, 10, 150, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
MissingCpu == Input(CpuCheck, "running", Missing, Missing, Missing, Missing, 40, WindowHours, 1000, 600, "unprotected", "complete")
MissingMemory == Input(CpuCheck, "running", Missing, Missing, Missing, 5, Missing, WindowHours, 1000, 600, "unprotected", "complete")
MissingCurrentCost == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, Missing, 600, "unprotected", "complete")
MissingTargetCost == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, 1000, Missing, "unprotected", "complete")
CpuBoundary == Input(CpuCheck, "running", Missing, Missing, Missing, 100, 250, WindowHours, 700, 600, "unprotected", "complete")
CpuAboveBoundary == Input(CpuCheck, "running", Missing, Missing, Missing, 101, 250, WindowHours, 700, 600, "unprotected", "complete")
CpuPriced == Input(CpuCheck, "running", Missing, Missing, Missing, 50, 200, WindowHours, 1000, 600, "unprotected", "complete")
CpuNoMatchHighCpu == Input(CpuCheck, "running", Missing, Missing, Missing, 800, 200, WindowHours, 1000, 600, "unprotected", "complete")
CpuNoMatchLowHeadroom == Input(CpuCheck, "running", Missing, Missing, Missing, 50, 251, WindowHours, 1000, 600, "unprotected", "complete")
CpuNotCheaper == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, 600, 600, "unprotected", "complete")
CpuMissingWindow == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, Missing, 1000, 600, "unprotected", "complete")
CpuMissingTargetType == [CpuPriced EXCEPT !.target_instance_type = MissingTarget]

CpuMissingScope == [CpuPriced EXCEPT !.evidence_id = ""]
CpuWrongState == Input(CpuCheck, "stopped", Missing, Missing, Missing, 5, 40, WindowHours, 1000, 600, "unprotected", "complete")
AllInputs == {StoppedPriced, StoppedBoundary, StoppedDurationBoundary, StoppedAboveDurationBoundary,
              StoppedMissingDuration,
              StoppedInvalidDuration, StoppedNoEvidence, StoppedWrongState, StoppedEmptyInventory,
              StoppedProtected, StoppedLargeCost, MissingAttachedRate, CpuPriced,
              CpuNoMatchHighCpu, CpuNoMatchLowHeadroom, CpuNotCheaper, CpuMissingWindow, CpuWrongState,
              MissingCpu, MissingMemory, MissingCurrentCost, MissingTargetCost,
              CpuBoundary, CpuAboveBoundary, NegativeStoppedRate, NegativeEip,
              NegativeStoppedGib, NegativeCpuCost, InvalidWindow, ProtectedCpu,
              OrphanedRateWithEip, CpuMissingTargetType, CpuMissingScope}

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
     input |-> [Input("", "", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
         EXCEPT !.account = "", !.region = "", !.resource_id = "", !.evidence_id = "", !.billing_period = ""]]

RequiredState(check) == IF check = StoppedCheck THEN "stopped" ELSE "running"

DependencyScope(input) ==
    input.account # "" /\ input.region # "" /\ input.resource_id # ""
        /\ input.evidence_id # "" /\ input.billing_period # ""

AttachedEvidence(input) == input.gib # Missing \/ input.eip # Missing

StoppedDelta(input) ==
    LET ebs == IF input.gib # Missing
               THEN input.gib * (IF input.rate # Missing THEN input.rate ELSE 0)
               ELSE 0
        eip == IF input.eip # Missing THEN input.eip ELSE 0
    IN ebs + eip

CpuDelta(input) == input.cur - input.tgt


StoppedArithmeticClassify(input) ==
    IF input.stopped_hours = Missing
    THEN "not-assessed"
    ELSE IF input.stopped_hours < 0
         THEN "not-assessed"
         ELSE IF input.stopped_hours <= 24
              THEN "not-eligible"
    ELSE IF input.gib = Missing /\ input.rate # Missing
    THEN "not-assessed"
    ELSE IF input.inv = "missing"
    THEN "not-assessed"
    ELSE IF ~AttachedEvidence(input)
    THEN "not-matched"
    ELSE IF input.gib # Missing /\ input.gib < 0
         THEN "not-assessed"
         ELSE IF input.gib # Missing /\ input.rate = Missing
              THEN "not-assessed"
              ELSE IF (input.gib # Missing /\ input.rate # Missing /\ input.rate < 0)
                       \/ (input.eip # Missing /\ input.eip < 0)
                   THEN "not-assessed"
                   ELSE "unbound-price-evidence"

CpuArithmeticClassify(input) ==
    IF input.cpu = Missing \/ input.mem = Missing \/ input.window = Missing
          \/ input.cur = Missing \/ input.tgt = Missing
    THEN "not-assessed"
    ELSE IF input.cpu < 0 \/ input.cpu > 1000 \/ input.mem < 0 \/ input.mem > 1000
             \/ input.window < WindowHours \/ input.cur < 0 \/ input.tgt < 0
         THEN "not-assessed"
         ELSE IF input.cpu > CpuCeiling \/ input.mem > MemCeiling
              THEN "not-matched"
              ELSE IF input.tgt >= input.cur
                   THEN "not-matched"
                        ELSE "unbound-price-evidence"
ArithmeticClassify(input) ==
    IF input.state # RequiredState(input.check)
    THEN "not-eligible"
    ELSE IF input.check = StoppedCheck
         THEN StoppedArithmeticClassify(input)
         ELSE CpuArithmeticClassify(input)

Classify(input) ==
    IF input.state # RequiredState(input.check)
    THEN "not-eligible"
    ELSE IF ~DependencyScope(input)
    THEN "not-assessed"
    ELSE IF input.check = CpuCheck /\ input.target_instance_type = MissingTarget
    THEN "not-assessed"
    ELSE IF ArithmeticClassify(input) = "unbound-price-evidence"
    THEN "finding-unpriced"
    ELSE ArithmeticClassify(input)




ConsumerReason(input, classification) ==
    IF input.state # RequiredState(input.check)
    THEN ""
    ELSE IF ~DependencyScope(input)
    THEN "missing-dependency-scope"
    ELSE IF input.check = CpuCheck /\ input.target_instance_type = MissingTarget
    THEN "missing-target-instance-type"
    ELSE IF ArithmeticClassify(input) = "unbound-price-evidence"
         THEN ""
    ELSE IF classification # "not-assessed"
         THEN ""
    ELSE IF input.check = StoppedCheck
         THEN IF input.stopped_hours = Missing
              THEN "missing-observation-window"
              ELSE IF input.stopped_hours < 0
                   THEN "invalid-quantity"
                   ELSE IF input.inv = "missing"
                        THEN "missing-attached-charge"
                        ELSE IF input.gib = Missing /\ input.rate # Missing
                             THEN "invalid-rate"
                   ELSE IF input.gib # Missing /\ input.gib < 0
                        THEN "invalid-quantity"
                        ELSE IF input.gib # Missing /\ input.rate = Missing
                             THEN "missing-attached-charge"
                             ELSE IF (input.gib # Missing /\ input.rate # Missing /\ input.rate < 0)
                                      \/ (input.eip # Missing /\ input.eip < 0)
                                  THEN "invalid-rate"
                                  ELSE ""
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
                                  ELSE IF input.cpu < 0 \/ input.cpu > 1000 \/ input.mem < 0
                                      \/ input.mem > 1000 \/ input.window < WindowHours
                                  THEN "invalid-quantity"
                                  ELSE IF input.cur < 0 \/ input.tgt < 0
                                       THEN "invalid-rate"
                                       ELSE ""

ConsumerClassify(input) == Classify(input)

Reason(input, classification) ==
    IF input.state # RequiredState(input.check)
    THEN ""
    ELSE IF ~DependencyScope(input)
    THEN "missing-dependency-scope"
    ELSE IF input.check = CpuCheck /\ input.target_instance_type = MissingTarget
    THEN "missing-target-instance-type"
    ELSE IF ArithmeticClassify(input) = "unbound-price-evidence"
         THEN ""
    ELSE IF classification # "not-assessed"
         THEN ""
    ELSE IF input.check = StoppedCheck
         THEN IF input.stopped_hours = Missing
              THEN "missing-observation-window"
              ELSE IF input.stopped_hours < 0
                   THEN "invalid-quantity"
                   ELSE IF input.inv = "missing"
                        THEN "missing-attached-charge"
                        ELSE IF input.gib = Missing /\ input.rate # Missing
                             THEN "invalid-rate"
                   ELSE IF input.gib # Missing /\ input.gib < 0
                        THEN "invalid-quantity"
                        ELSE IF input.gib # Missing /\ input.rate = Missing
                             THEN "missing-attached-charge"
                             ELSE IF (input.gib # Missing /\ input.rate # Missing /\ input.rate < 0)
                                      \/ (input.eip # Missing /\ input.eip < 0)
                                  THEN "invalid-rate"
                                  ELSE ""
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
                                  ELSE IF input.cpu < 0 \/ input.cpu > 1000 \/ input.mem < 0
                                      \/ input.mem > 1000 \/ input.window < WindowHours
                                  THEN "invalid-quantity"
                                  ELSE IF input.cur < 0 \/ input.tgt < 0
                                       THEN "invalid-rate"
                                       ELSE ""


Delta(input) == IF input.check = StoppedCheck THEN StoppedDelta(input) ELSE CpuDelta(input)

PricedSavings(input) ==
    IF Classify(input) \in {"not-assessed", "finding-unpriced"}
    THEN Missing
    ELSE NoSavings

Guidance(input) == ""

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
        guidance == ""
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
        Classify(input) \in {"not-assessed", "finding-unpriced", "not-eligible", "not-matched"}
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
     input |-> [Input("", "", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", "complete")
         EXCEPT !.account = "", !.region = "", !.resource_id = "", !.evidence_id = "", !.billing_period = ""]]


Calls ==
    CASE Scenario = "happy" -> <<StoppedPriced, CpuPriced>>
      [] Scenario = "failure" -> <<StoppedPriced, StoppedNoEvidence, MissingAttachedRate, MissingCpu, MissingMemory, CpuMissingWindow, MissingCurrentCost, MissingTargetCost, NegativeStoppedRate, NegativeEip, NegativeStoppedGib, NegativeCpuCost, InvalidWindow, CpuMissingTargetType, CpuMissingScope, StoppedPriced>>
      [] Scenario = "edge" -> <<StoppedBoundary, StoppedLargeCost, ProtectedCpu, CpuAboveBoundary, StoppedDurationBoundary, StoppedAboveDurationBoundary>>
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
          /\ publication' = <<>>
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

UnboundScalarPricesAreNeverClaimed ==
    \A input \in AllInputs :
        ArithmeticClassify(input) = "unbound-price-evidence"
            => PricedSavings(input) = Missing /\ Guidance(input) = ""
    /\ \A input2 \in AllInputs :
        (ArithmeticClassify(input2) = "unbound-price-evidence"
         /\ input2.state = RequiredState(input2.check)
         /\ DependencyScope(input2)
         /\ ~(input2.check = CpuCheck /\ input2.target_instance_type = MissingTarget))
        => (Classify(input2) = "finding-unpriced"
            /\ Reason(input2, Classify(input2)) = "")

SavingsTypes ==
    /\ \A input \in AllInputs :
         (Classify(input) = "not-assessed" => PricedSavings(input) = Missing)
    /\ \A input \in AllInputs :
         (Classify(input) = "finding-unpriced" => PricedSavings(input) = Missing)
    /\ \A input \in AllInputs :
         (Classify(input) \in {"not-matched", "not-eligible"}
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
    /\ publication = <<>>
    /\ public_result.savings \in SavingsDomain
    /\ consumer_result.savings \in SavingsDomain

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ (input.target_instance_type = MissingTarget \/ input.target_instance_type = "m6i.large")
         /\ input.check \in Checks
         /\ input.state \in States
         /\ input.prot \in Protections
         /\ input.inv \in {"missing", "complete"}
         /\ (input.gib = Missing \/ input.gib \in (-1000)..1000)
         /\ input.rate \in RateDomain
         /\ input.eip \in CostDomain
         /\ (input.stopped_hours = Missing \/ input.stopped_hours \in (-1)..10000)
         /\ input.cpu \in PercentDomain
         /\ input.mem \in PercentDomain
         /\ (input.window = Missing \/ input.window \in 0..10000)
         /\ input.cur \in CostDomain
         /\ input.tgt \in CostDomain

ThresholdEitherSide ==
    /\ ArithmeticClassify(CpuBoundary) = "unbound-price-evidence"
    /\ Classify(CpuBoundary) = "finding-unpriced"
    /\ Classify(CpuAboveBoundary) = "not-matched"
    /\ ArithmeticClassify(CpuNoMatchLowHeadroom) = "not-matched"

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (input.state # RequiredState(input.check) => Classify(input) = "not-eligible")
    /\ Classify(StoppedWrongState) = "not-eligible"
    /\ Classify(CpuWrongState) = "not-eligible"
    /\ ArithmeticClassify(StoppedPriced) = "unbound-price-evidence"
    /\ ArithmeticClassify(CpuPriced) = "unbound-price-evidence"
    /\ Classify(StoppedPriced) = "finding-unpriced"
    /\ PricedSavings(StoppedPriced) = Missing
    /\ Classify(CpuPriced) = "finding-unpriced"
    /\ PricedSavings(CpuPriced) = Missing
    /\ Classify(StoppedBoundary) = "finding-unpriced"
    /\ PricedSavings(StoppedBoundary) = Missing
    /\ Classify(CpuBoundary) = "finding-unpriced"
    /\ PricedSavings(CpuBoundary) = Missing

StoppedHoursAreStrictlyAbove24 ==
    /\ Classify(StoppedDurationBoundary) = "not-eligible"
    /\ Classify(StoppedAboveDurationBoundary) = "finding-unpriced"
    /\ Reason(StoppedAboveDurationBoundary, Classify(StoppedAboveDurationBoundary)) = ""

StoppedNoEvidenceHasNoSavings ==
    /\ (\A input \in AllInputs :
        (input.check = StoppedCheck /\ ~AttachedEvidence(input) /\ input.inv = "missing" => Classify(input) = "not-assessed"))
    /\ (\A input \in AllInputs :
        (input.check = StoppedCheck /\ ~AttachedEvidence(input) /\ input.inv = "complete" => Classify(input) = "not-matched"))
    /\ Classify(StoppedNoEvidence) = "not-assessed"
    /\ PricedSavings(StoppedNoEvidence) = Missing
    /\ Classify(StoppedMissingDuration) = "not-assessed"
    /\ Reason(StoppedMissingDuration, Classify(StoppedMissingDuration)) = "missing-observation-window"
    /\ PricedSavings(StoppedMissingDuration) = Missing
    /\ Classify(StoppedInvalidDuration) = "not-assessed"
    /\ Reason(StoppedInvalidDuration, Classify(StoppedInvalidDuration)) = "invalid-quantity"
    /\ PricedSavings(StoppedInvalidDuration) = Missing
    /\ Classify(StoppedDurationBoundary) = "not-eligible"
    /\ Classify(StoppedBoundary) = "finding-unpriced"
    /\ Classify(StoppedAboveDurationBoundary) = "finding-unpriced"
    /\ Reason(StoppedAboveDurationBoundary, Classify(StoppedAboveDurationBoundary)) = ""

CpuGatesAreExact ==
    \A input \in AllInputs :
        (/\ input.check = CpuCheck
         /\ input.state = "running"
         /\ input.target_instance_type # MissingTarget
         /\ DependencyScope(input)
         /\ input.cpu # Missing
         /\ input.mem # Missing
         /\ input.window # Missing
         /\ input.cur # Missing
         /\ input.tgt # Missing
         /\ input.cpu \in 0..1000
         /\ input.mem \in 0..1000
         /\ input.window >= WindowHours
         /\ input.cur >= 0
         /\ input.tgt >= 0)
        => ((ArithmeticClassify(input) = "not-matched")
            <=> ((input.cpu > CpuCeiling) \/ (input.mem > MemCeiling) \/ (input.tgt >= input.cur)))
    /\ Classify(CpuNoMatchHighCpu) = "not-matched"
    /\ Classify(CpuNoMatchLowHeadroom) = "not-matched"
    /\ Classify(CpuNotCheaper) = "not-matched"
    /\ ArithmeticClassify(CpuPriced) = "unbound-price-evidence"
    /\ Classify(CpuPriced) = "finding-unpriced"
    /\ PricedSavings(CpuPriced) = Missing
    /\ ConsumerProjection(CpuNotCheaper) = NoConsumerResult
    /\ Classify(CpuAboveBoundary) = "not-matched"
    /\ ArithmeticClassify(CpuBoundary) = "unbound-price-evidence"
    /\ Classify(CpuBoundary) = "finding-unpriced"
    /\ PricedSavings(CpuBoundary) = Missing
    /\ Classify(CpuMissingWindow) = "not-assessed"
    /\ Classify(MissingCpu) = "not-assessed"
    /\ Classify(MissingMemory) = "not-assessed"
    /\ Classify(MissingCurrentCost) = "not-assessed"
    /\ Classify(MissingTargetCost) = "not-assessed"
    /\ Classify(CpuMissingTargetType) = "not-assessed"
    /\ Classify(CpuMissingScope) = "not-assessed"
    /\ Classify(MissingAttachedRate) = "not-assessed"

NoScalarPriceClaims ==
    \A input \in AllInputs :
        ArithmeticClassify(input) = "unbound-price-evidence" =>
            PricedSavings(input) = Missing
                /\ Guidance(input) = "" /\ ConsumerProjection(input).savings = Missing
    /\ \A input2 \in AllInputs :
        (ArithmeticClassify(input2) = "unbound-price-evidence"
         /\ input2.state = RequiredState(input2.check)
         /\ DependencyScope(input2)
         /\ ~(input2.check = CpuCheck /\ input2.target_instance_type = MissingTarget))
        => Classify(input2) = "finding-unpriced"
    /\ ArithmeticClassify(StoppedPriced) = "unbound-price-evidence"
    /\ ArithmeticClassify(CpuPriced) = "unbound-price-evidence"
    /\ Classify(StoppedPriced) = "finding-unpriced"
    /\ Classify(CpuPriced) = "finding-unpriced"
    /\ Classify(StoppedBoundary) = "finding-unpriced"
    /\ Classify(CpuBoundary) = "finding-unpriced"
    /\ Classify(StoppedLargeCost) = "finding-unpriced"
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


ProtectionBlocksGuidance ==
    \A input \in AllInputs : Guidance(input) = ""
    /\ Guidance(StoppedPriced) = ""
    /\ Guidance(StoppedProtected) = ""
    /\ Guidance(CpuNoMatchHighCpu) = ""
    /\ Classify(NegativeStoppedRate) = "not-assessed"
    /\ Classify(NegativeEip) = "not-assessed"
    /\ Classify(NegativeStoppedGib) = "not-assessed"
    /\ Classify(NegativeCpuCost) = "not-assessed"
    /\ Classify(InvalidWindow) = "not-assessed"
    /\ Classify(StoppedLargeCost) = "finding-unpriced"
    /\ Classify(CpuMissingTargetType) = "not-assessed"
    /\ Classify(CpuMissingScope) = "not-assessed"
    /\ Classify(ProtectedCpu) = "finding-unpriced"
    /\ Guidance(ProtectedCpu) = ""
    /\ Reason(CpuMissingTargetType, Classify(CpuMissingTargetType)) = "missing-target-instance-type"
    /\ Reason(CpuMissingScope, Classify(CpuMissingScope)) = "missing-dependency-scope"
    /\ PricedSavings(StoppedLargeCost) = Missing

InventoryCompletenessDistinguishesUnavailableFromEmpty ==
    /\ Classify(StoppedNoEvidence) = "not-assessed"
    /\ Reason(StoppedNoEvidence, Classify(StoppedNoEvidence)) = "missing-attached-charge"
    /\ Classify(StoppedEmptyInventory) = "not-matched"
    /\ Reason(StoppedEmptyInventory, Classify(StoppedEmptyInventory)) = ""
    /\ ConsumerProjection(StoppedNoEvidence).reason
        # ConsumerProjection(StoppedEmptyInventory).reason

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
                    => ConsumerProjection(input).reason # "")
                /\ (ConsumerProjection(input).classification = "finding-unpriced"
                    => ConsumerProjection(input).reason = ""))

NoUnverifiedPublication ==
    /\ (public_result.savings \in {Missing, NoSavings} => publication = <<>>)
    /\ (public_result.classification = "not-assessed" => public_result.savings = Missing)
    /\ (public_result.classification = "finding-unpriced" => public_result.savings = Missing)
    /\ (public_result.classification = "not-matched" => public_result.savings = NoSavings)
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "finding-unpriced" => publication = <<>>)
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
    /\ UnboundScalarPricesAreNeverClaimed
    /\ PublicScalarInputsAreUnpriced
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(StoppedPriced)
    /\ history[1].check_id = "ec2.stopped_attached_charges"
    /\ history[1].classification = "finding-unpriced"
    /\ history[1].account = "123456789012"
    /\ history[1].region = "us-east-1"
    /\ history[1].resource_kind = "AWS::EC2::Instance"
    /\ history[1].resource_id = "i-stopped"
    /\ history[1].evidence_id = "stop-evidence"
    /\ history[1].billing_period = "2026-12"
    /\ history[1].reason = ""
    /\ history[1].savings = Missing
    /\ history[2] = Result(CpuPriced)
    /\ history[2].check_id = "ec2.low_peak_cpu_memory_headroom"
    /\ history[2].classification = "finding-unpriced"
    /\ history[2].account = "123456789012"
    /\ history[2].region = "us-east-1"
    /\ history[2].resource_kind = "AWS::EC2::Instance"
    /\ history[2].resource_id = "i-running"
    /\ history[2].evidence_id = "run-evidence"
    /\ history[2].billing_period = "2026-12"
    /\ history[2].reason = ""
    /\ history[2].savings = Missing
    /\ public_result = history[2]
    /\ consumer_result = ConsumerProjection(CpuPriced)
    /\ consumer_result.check_id = "ec2.low_peak_cpu_memory_headroom"
    /\ consumer_result.classification = "finding-unpriced"
    /\ consumer_result.reason = ""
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
    /\ UnboundScalarPricesAreNeverClaimed
    /\ PublicScalarInputsAreUnpriced
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 16
    /\ history[1] = Result(StoppedPriced)
    /\ history[1].classification = "finding-unpriced"
    /\ history[1].reason = ""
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
    /\ history[14].check_id = "ec2.low_peak_cpu_memory_headroom"
    /\ history[14].classification = "not-assessed"
    /\ history[14].reason = "missing-target-instance-type"
    /\ history[14].savings = Missing
    /\ history[15] = Result(CpuMissingScope)
    /\ history[15].check_id = "ec2.low_peak_cpu_memory_headroom"
    /\ history[15].classification = "not-assessed"
    /\ history[15].reason = "missing-dependency-scope"
    /\ history[15].input.evidence_id = ""
    /\ history[15].savings = Missing
    /\ history[16].check_id = "ec2.stopped_attached_charges"
    /\ history[16].classification = "finding-unpriced"
    /\ history[16].reason = ""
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
    /\ consumer_result.check_id = "ec2.stopped_attached_charges"
    /\ consumer_result.account = "123456789012"
    /\ consumer_result.region = "us-east-1"
    /\ consumer_result.resource_kind = "AWS::EC2::Instance"
    /\ consumer_result.resource_id = "i-stopped"
    /\ consumer_result.evidence_id = "stop-evidence"
    /\ consumer_result.billing_period = "2026-12"
    /\ consumer_result.classification = "finding-unpriced"
    /\ consumer_result.reason = ""
    /\ consumer_result.savings = Missing
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ UnboundScalarPricesAreNeverClaimed
    /\ PublicScalarInputsAreUnpriced
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 6
    /\ history[1] = Result(StoppedBoundary)
    /\ history[1].classification = "finding-unpriced"
    /\ history[1].savings = Missing
    /\ Classify(StoppedDurationBoundary) = "not-eligible"
    /\ StoppedArithmeticClassify(StoppedDurationBoundary) = "not-eligible"
    /\ history[2] = Result(StoppedLargeCost)
    /\ history[2].classification = "finding-unpriced"
    /\ history[2].reason = ""
    /\ history[2].input.gib = 1000
    /\ history[2].input.rate = 1000
    /\ history[2].input.eip = 1000
    /\ StoppedDelta(history[2].input) = 1001000
    /\ history[2].savings = Missing
    /\ history[3] = Result(ProtectedCpu)
    /\ history[3].classification = "finding-unpriced"
    /\ history[3].savings = Missing
    /\ history[3].guidance = ""
    /\ Classify(CpuAboveBoundary) = "not-matched"
    /\ history[4] = NoResult
    /\ history[5] = NoResult
    /\ history[6] = Result(StoppedAboveDurationBoundary)
    /\ history[6].classification = "finding-unpriced"
    /\ history[6].reason = ""
    /\ history[6].check_id = "ec2.stopped_attached_charges"
    /\ history[6].input.stopped_hours = 26
    /\ history[6].savings = Missing
    /\ Classify(StoppedDurationBoundary) = "not-eligible"
    /\ StoppedArithmeticClassify(StoppedDurationBoundary) = "not-eligible"
    /\ public_result = history[6]
    /\ consumer_result = ConsumerProjection(StoppedAboveDurationBoundary)
    /\ ConsumerProjection(CpuAboveBoundary) = NoConsumerResult
    /\ ConsumerProjection(StoppedDurationBoundary) = NoConsumerResult
    /\ ConsumerProjection(StoppedAboveDurationBoundary).classification =
        ConsumerProjection(StoppedBoundary).classification
    /\ ConsumerProjection(StoppedAboveDurationBoundary).reason =
        ConsumerProjection(StoppedBoundary).reason
    /\ ConsumerProjection(StoppedAboveDurationBoundary).savings =
        ConsumerProjection(StoppedBoundary).savings
    /\ publication = <<>>

NotReachedHappyWitness == ~HappyWitness
NotReachedFailureWitness == ~FailureWitness
NotReachedEdgeWitness == ~EdgeWitness

================