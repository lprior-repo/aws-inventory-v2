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
Missing == -1
RateDomain == {Missing, 0, 5, 10, 1000}
CostDomain == {Missing, 0, 400, 600, 1000}
PercentDomain == {Missing, 0, 5, 40, 70, 80, 100}

SavingsThreshold == 100
CpuCeiling == 10
MemCeiling == 60
WindowHours == 720

StoppedCheck == "stopped-attached-charges"
CpuCheck == "low-peak-cpu-memory-headroom"

Input(check, state, gib, rate, eip, cpu, mem, window, cur, tgt, prot, hours, inv) ==
    [check |-> check, state |-> state, gib |-> gib, rate |-> rate, eip |-> eip,
     cpu |-> cpu, mem |-> mem, window |-> window, cur |-> cur, tgt |-> tgt,
     prot |-> prot, hours |-> hours, inv |-> inv]

StoppedPriced == Input(StoppedCheck, "stopped", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", 48, "complete")
StoppedBoundary == Input(StoppedCheck, "stopped", 10, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", 48, "complete")
StoppedNoEvidence == Input(StoppedCheck, "stopped", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", 48, "missing")
StoppedCompleteEmpty == Input(StoppedCheck, "stopped", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", 48, "complete")
StoppedWrongState == Input(StoppedCheck, "running", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", 48, "complete")
StoppedProtected == Input(StoppedCheck, "stopped", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "protected", 48, "complete")
StoppedMissingDuration == Input(StoppedCheck, "stopped", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", Missing, "complete")
StoppedInvalidDuration == Input(StoppedCheck, "stopped", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", -2, "complete")
StoppedShortDuration == Input(StoppedCheck, "stopped", 100, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", 24, "complete")
StoppedAboveDurationBoundary == Input(StoppedCheck, "stopped", 10, 10, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", 25, "complete")
CpuPriced == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, 1000, 600, "unprotected", Missing, "missing")
CpuBoundary == Input(CpuCheck, "running", Missing, Missing, Missing, CpuCeiling, MemCeiling, WindowHours, 1000, 600, "unprotected", Missing, "missing")
CpuAboveCpuBoundary == Input(CpuCheck, "running", Missing, Missing, Missing, 11, MemCeiling, WindowHours, 1000, 600, "unprotected", Missing, "missing")
CpuAboveMemBoundary == Input(CpuCheck, "running", Missing, Missing, Missing, CpuCeiling, 61, WindowHours, 1000, 600, "unprotected", Missing, "missing")
CpuNotCheaper == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours, 600, 700, "unprotected", Missing, "missing")
CpuNoMatchHighCpu == Input(CpuCheck, "running", Missing, Missing, Missing, 80, 40, WindowHours, 1000, 600, "unprotected", Missing, "missing")
CpuNoMatchLowHeadroom == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 70, WindowHours, 1000, 600, "unprotected", Missing, "missing")
CpuMissingWindow == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, Missing, 1000, 600, "unprotected", Missing, "missing")
CpuShortWindow == Input(CpuCheck, "running", Missing, Missing, Missing, 5, 40, WindowHours - 1, 1000, 600, "unprotected", Missing, "missing")
CpuWrongState == Input(CpuCheck, "stopped", Missing, Missing, Missing, 5, 40, WindowHours, 1000, 600, "unprotected", Missing, "missing")
AllInputs == {StoppedPriced, StoppedBoundary, StoppedNoEvidence, StoppedCompleteEmpty,
              StoppedWrongState, StoppedProtected, StoppedMissingDuration,
              StoppedInvalidDuration, StoppedShortDuration,
              StoppedAboveDurationBoundary, CpuPriced, CpuBoundary,
              CpuAboveCpuBoundary, CpuAboveMemBoundary, CpuNotCheaper,
              CpuNoMatchHighCpu, CpuNoMatchLowHeadroom, CpuMissingWindow,
              CpuShortWindow, CpuWrongState}

RequiredState(check) == IF check = StoppedCheck THEN "stopped" ELSE "running"

AttachedEvidence(input) == input.gib # Missing \/ input.eip # Missing

StoppedDelta(input) ==
    (IF input.gib # Missing
     THEN input.gib * (IF input.rate # Missing THEN input.rate ELSE 0)
     ELSE 0)
    + (IF input.eip # Missing THEN input.eip ELSE 0)

CpuDelta(input) == input.cur - input.tgt

Classify(input) ==
    IF input.state # RequiredState(input.check)
    THEN "not-eligible"
    ELSE IF input.check = StoppedCheck
         THEN IF input.hours = Missing THEN "not-assessed"
              ELSE IF input.hours < 0 THEN "not-assessed"
              ELSE IF input.hours <= 24 THEN "not-eligible"
              ELSE IF input.inv # "complete"
                   THEN "not-assessed"
                   ELSE IF ~AttachedEvidence(input)
                        THEN "not-matched"
                        ELSE IF input.gib # Missing /\ input.gib < 0
                             THEN "not-assessed"
                             ELSE IF input.gib # Missing /\ input.rate = Missing
                                  THEN "not-assessed"
                                  ELSE IF (input.gib # Missing /\ input.rate < 0)
                                           \/ (input.eip # Missing /\ input.eip < 0)
                                       THEN "not-assessed"
                                       ELSE IF StoppedDelta(input) >= SavingsThreshold
                                            THEN "priced"
                                            ELSE "below-threshold"
         ELSE IF input.cpu = Missing THEN "not-assessed"
              ELSE IF input.mem = Missing THEN "not-assessed"
                   ELSE IF input.window = Missing THEN "not-assessed"
                        ELSE IF input.cur = Missing THEN "not-assessed"
                             ELSE IF input.tgt = Missing THEN "not-assessed"
                                  ELSE IF input.cpu < 0 \/ input.cpu > 100
                                             \/ input.mem < 0 \/ input.mem > 100
                                             \/ input.window < WindowHours
                                       THEN "not-assessed"
                                       ELSE IF input.cur < 0 \/ input.tgt < 0
                                            THEN "not-assessed"
                                            ELSE IF input.cpu > CpuCeiling
                                                     \/ input.mem > MemCeiling
                                                 THEN "not-matched"
                                                 ELSE IF CpuDelta(input) >= SavingsThreshold
                                                      THEN "priced"
                                                      ELSE "below-threshold"

Delta(input) == IF input.check = StoppedCheck THEN StoppedDelta(input) ELSE CpuDelta(input)

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0

Guidance(input) ==
    IF Classify(input) = "priced" /\ input.prot = "unprotected"
    THEN "clean-up"
    ELSE ""

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     guidance |-> Guidance(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     guidance |-> "",
     input |-> Input("", "", Missing, Missing, Missing, Missing, Missing, Missing, Missing, Missing, "unprotected", Missing, "missing")]

Calls ==
    CASE Scenario = "happy" -> <<StoppedPriced, CpuPriced>>
      [] Scenario = "failure" -> <<StoppedPriced, StoppedNoEvidence>>
      [] Scenario = "edge" -> <<StoppedBoundary>>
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
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..2000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.state \in States
         /\ input.prot \in Protections
         /\ input.gib \in 0..1000 \/ input.gib = Missing
         /\ input.rate \in RateDomain
         /\ input.eip \in CostDomain
         /\ input.cpu \in PercentDomain
         /\ input.mem \in PercentDomain
         /\ input.window \in 0..10000 \/ input.window = Missing
         /\ input.cur \in CostDomain
         /\ input.tgt \in CostDomain
         /\ input.hours \in {-2, Missing, 24, 25, 48, 10000}
         /\ input.inv \in {"complete", "missing"}
    /\ \A input \in AllInputs : input.check = StoppedCheck
         => input.window = Missing
    /\ \A input \in AllInputs : input.check = CpuCheck
         => input.hours = Missing

EligibilityIsolatesCheck ==
    /\ (\A input \in AllInputs :
        (input.state # RequiredState(input.check) => Classify(input) = "not-eligible"))
    /\ (\A input \in AllInputs :
        (input.check = StoppedCheck /\ input.hours # Missing /\ input.hours >= 0
         /\ input.hours <= 24 => Classify(input) = "not-eligible"))
    /\ (\A input \in AllInputs :
        (input.state = RequiredState(input.check)
         /\ (input.check # StoppedCheck \/ input.hours = Missing \/ input.hours < 0
             \/ input.hours > 24)
         => Classify(input) # "not-eligible"))
    /\ Classify(StoppedWrongState) = "not-eligible"
    /\ Classify(CpuWrongState) = "not-eligible"
    /\ Classify(StoppedShortDuration) = "not-eligible"
    /\ Classify(StoppedPriced) = "priced"
    /\ Classify(CpuPriced) = "priced"

StoppedNoEvidenceHasNoSavings ==
    \A input \in AllInputs :
        (input.check = StoppedCheck /\ input.inv # "complete" /\ ~AttachedEvidence(input)
         => Classify(input) = "not-assessed")
    /\ Classify(StoppedNoEvidence) = "not-assessed"
    /\ PricedSavings(StoppedNoEvidence) = 0
    /\ Classify(StoppedCompleteEmpty) = "not-matched"
    /\ PricedSavings(StoppedCompleteEmpty) = 0
    /\ Classify(StoppedMissingDuration) = "not-assessed"
    /\ Classify(StoppedInvalidDuration) = "not-assessed"
    /\ Classify(StoppedShortDuration) = "not-eligible"
    /\ Classify(StoppedAboveDurationBoundary) = "priced"

CpuGatesAreExact ==
    \A input \in AllInputs :
        (input.check = CpuCheck /\ input.state = "running"
         /\ input.cpu # Missing /\ input.mem # Missing
         /\ input.window # Missing /\ input.cur # Missing /\ input.tgt # Missing
         /\ input.cpu \in 0..100 /\ input.mem \in 0..100 /\ input.window >= WindowHours
         /\ input.cur >= 0 /\ input.tgt >= 0
         => (Classify(input) = "not-matched" <=> input.cpu > CpuCeiling \/ input.mem > MemCeiling))
    /\ Classify(CpuNoMatchHighCpu) = "not-matched"
    /\ Classify(CpuNoMatchLowHeadroom) = "not-matched"
    /\ Classify(CpuBoundary) = "priced"
    /\ Classify(CpuAboveCpuBoundary) = "not-matched"
    /\ Classify(CpuAboveMemBoundary) = "not-matched"
    /\ Classify(CpuNotCheaper) = "below-threshold"
    /\ Classify(CpuMissingWindow) = "not-assessed"
    /\ Classify(CpuShortWindow) = "not-assessed"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Classify(input) \in {"priced", "below-threshold"} =>
            (Classify(input) = "priced" <=> Delta(input) >= SavingsThreshold))
    /\ StoppedDelta(StoppedPriced) = 1000
    /\ StoppedDelta(StoppedBoundary) = SavingsThreshold
    /\ CpuDelta(CpuPriced) = 400
    /\ Classify(StoppedBoundary) = "priced"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(StoppedNoEvidence) = "not-assessed"
    /\ PricedSavings(StoppedNoEvidence) = 0

NotMatchedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-matched" => PricedSavings(input) = 0
    /\ Classify(CpuNoMatchHighCpu) = "not-matched"
    /\ PricedSavings(CpuNoMatchHighCpu) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

ProtectionBlocksGuidance ==
    \A input \in AllInputs :
        (Classify(input) = "priced" /\ input.prot # "unprotected" => Guidance(input) = "")
    /\ Guidance(StoppedPriced) = "clean-up"
    /\ Guidance(StoppedProtected) = ""
    /\ Guidance(CpuNoMatchHighCpu) = ""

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
    /\ (public_result.classification = "not-matched" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(StoppedPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1000
    /\ history[2] = Result(CpuPriced)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 400
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<400>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(StoppedPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1000
    /\ history[2] = Result(StoppedNoEvidence)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(StoppedBoundary)
    /\ history[1].classification = "priced"
    /\ history[1].savings = SavingsThreshold
    /\ StoppedDelta(StoppedBoundary) = SavingsThreshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<SavingsThreshold>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
================