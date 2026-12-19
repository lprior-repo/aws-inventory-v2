---- MODULE AssessmentWs306 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiws306"
CurInputID == "aws-inventory-v2-aiwebs02"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"replica-premium", "export-expiry"}
Signals == {"replica", "temporary-export"}
Tiers == {"standard", "infrequent-access"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 12, 23}

Threshold == 100
ReplicaRate(tier) ==
    IF tier = "standard" THEN 23 ELSE 12

ReplicaObjWithInterval(gib, replicaTier, sourceTier, observationIntervalMs) ==
    [signal |-> "replica", ageMs |-> 1000,
     observationIntervalMs |-> observationIntervalMs, ttlMs |-> -1,
     replicaTier |-> replicaTier, sourceTier |-> sourceTier, gib |-> gib]
ReplicaObj(gib, replicaTier, sourceTier) ==
    ReplicaObjWithInterval(gib, replicaTier, sourceTier, 1000)
ExportObjWithInterval(ageMs, ttlMs, observationIntervalMs) ==
    [signal |-> "temporary-export", ageMs |-> ageMs,
     observationIntervalMs |-> observationIntervalMs, ttlMs |-> ttlMs,
     replicaTier |-> "none", sourceTier |-> "none", gib |-> 0]
ExportObj(ageMs, ttlMs) == ExportObjWithInterval(ageMs, ttlMs, -1)

Rates(standard, ia) == [standard |-> standard, ia |-> ia]
FullRates == Rates(23, 12)
NoIaRates == Rates(23, MissingRate)

Input(check, obj, rates) ==
    [check |-> check, obj |-> obj, rates |-> rates, threshold |-> Threshold]

ReplicaInput == Input("replica-premium", ReplicaObj(100, "standard", "infrequent-access"), FullRates)
NoIaInput == Input("replica-premium", ReplicaObj(100, "standard", "infrequent-access"), NoIaRates)
BoundaryInput == Input("replica-premium", ReplicaObj(100, "standard", "standard"), FullRates)
ExportInput == Input("export-expiry", ExportObj(10000, 5000), FullRates)
FreshExportInput == Input("export-expiry", ExportObj(1000, 5000), FullRates)
ExportZeroIntervalInput == Input("export-expiry",
    ExportObjWithInterval(10000, 5000, 0), FullRates)
ExportInvalidIntervalInput == Input("export-expiry",
    ExportObjWithInterval(1000, 5000, -2), FullRates)
NoTtlInput == Input("export-expiry", ExportObj(10000, -1), FullRates)
MissingIntervalInput == Input("replica-premium",
    ReplicaObjWithInterval(100, "standard", "infrequent-access", -1), FullRates)
ZeroIntervalInput == Input("replica-premium",
    ReplicaObjWithInterval(100, "standard", "infrequent-access", 0), FullRates)
InvalidIntervalInput == Input("replica-premium",
    ReplicaObjWithInterval(100, "standard", "infrequent-access", -2), FullRates)
RecoveredIntervalInput == Input("replica-premium",
    ReplicaObjWithInterval(100, "standard", "infrequent-access", 2000), FullRates)
AllInputs == {ReplicaInput, NoIaInput, BoundaryInput, ExportInput, FreshExportInput,
              ExportZeroIntervalInput, ExportInvalidIntervalInput, NoTtlInput,
              MissingIntervalInput, ZeroIntervalInput, InvalidIntervalInput, RecoveredIntervalInput}

RateOf(rates, tier) == IF tier = "standard" THEN rates.standard ELSE rates.ia

Eligible(input) ==
    CASE input.check = "replica-premium" -> input.obj.signal = "replica"
      [] input.check = "export-expiry" -> input.obj.signal = "temporary-export"

TtlProven(obj) == obj.ttlMs >= 0

Premium(input) ==
    input.obj.gib * RateOf(input.rates, input.obj.replicaTier)
    - input.obj.gib * RateOf(input.rates, input.obj.sourceTier)

ReplicaEvidencePresent(input) ==
    /\ input.obj.observationIntervalMs > 0
    /\ input.obj.replicaTier \in Tiers
    /\ input.obj.sourceTier \in Tiers
    /\ input.obj.gib >= 0
    /\ RateOf(input.rates, input.obj.replicaTier) # MissingRate
    /\ RateOf(input.rates, input.obj.sourceTier) # MissingRate

QuantitiesValid(obj) == obj.ageMs >= 0 /\ (obj.ttlMs < 0 \/ obj.ttlMs >= 0)

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF input.check = "export-expiry"
         THEN IF ~TtlProven(input.obj)
              THEN "not-assessed"
              ELSE IF input.obj.ageMs > input.obj.ttlMs
                   THEN "priced"
                   ELSE "below-threshold"
         ELSE IF ~ReplicaEvidencePresent(input)
              THEN "not-assessed"
              ELSE IF Premium(input) >= input.threshold
                   THEN "priced"
                   ELSE "below-threshold"

PricedPremium(input) ==
    IF Classify(input) = "priced"
    THEN IF input.check = "export-expiry" THEN 0 ELSE Premium(input)
    ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     premium |-> PricedPremium(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     premium |-> 0,
     input |-> Input("", ExportObj(0, -1), Rates(MissingRate, MissingRate))]

Calls ==
    CASE Scenario = "happy" -> <<ReplicaInput, ReplicaInput>>
      [] Scenario = "failure" -> <<ReplicaInput, NoIaInput>>
      [] Scenario = "edge" -> <<ExportInput>>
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
          /\ publication' = IF result.classification = "priced" /\ result.premium > 0
                            THEN <<result.premium>>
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
         /\ input.obj.signal \in Signals
         /\ input.obj.ageMs >= 0
         /\ input.obj.gib >= 0
         /\ input.threshold = Threshold
    /\ \A obj \in {ReplicaObj(100, "standard", "infrequent-access"),
                   ReplicaObj(100, "standard", "standard"),
                   ExportObj(10000, 5000), ExportObj(1000, 5000), ExportObj(10000, -1)} :
         obj.ageMs >= 0

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(ExportInput) = "priced"
    /\ Classify(ReplicaInput) = "priced"
    /\ Classify(NoTtlInput) = "not-assessed"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input)
         /\ input.check = "replica-premium"
         /\ ReplicaEvidencePresent(input) =>
            (Classify(input) = "priced" <=> Premium(input) >= input.threshold)
            /\ (Classify(input) = "below-threshold" <=> Premium(input) < input.threshold))
    /\ Premium(ReplicaInput) = 1100
    /\ Premium(BoundaryInput) = 0
    /\ Classify(ReplicaInput) = "priced"
    /\ Classify(BoundaryInput) = "below-threshold"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedPremium(input) = 0
    /\ Classify(NoIaInput) = "not-assessed"
    /\ PricedPremium(NoIaInput) = 0

PricedPremiumEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedPremium(input) = Premium(input)

ExpiryNeverPrices ==
    \A input \in AllInputs :
        (input.check = "export-expiry" /\ Classify(input) = "priced"
         => PricedPremium(input) = 0)
    /\ (input.check = "export-expiry" => publication = <<>> \/ PricedPremium(input) = 0)

TtlUnknownNeverExpired ==
    \A input \in AllInputs :
        (input.check = "export-expiry" /\ ~TtlProven(input.obj)
         => Classify(input) = "not-assessed" /\ PricedPremium(input) = 0)
    /\ Classify(NoTtlInput) = "not-assessed"

ObservationIntervalRejectedAndRecovered ==
    /\ Classify(MissingIntervalInput) = "not-assessed"
    /\ Classify(ZeroIntervalInput) = "not-assessed"
    /\ Classify(InvalidIntervalInput) = "not-assessed"
    /\ Classify(RecoveredIntervalInput) = "priced"
    /\ PricedPremium(RecoveredIntervalInput) = 1100

ReplicaIntervalDoesNotContaminateExport ==
    /\ Classify(ExportZeroIntervalInput) = "priced"
    /\ PricedPremium(ExportZeroIntervalInput) = 0
    /\ Classify(ExportInvalidIntervalInput) = "below-threshold"
    /\ PricedPremium(ExportInvalidIntervalInput) = 0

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
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (public_result.classification = "priced" /\ public_result.premium > 0
        => publication = <<public_result.premium>>)
    /\ (public_result.classification = "priced" /\ public_result.premium = 0
        => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ReplicaInput)
    /\ history[2] = Result(ReplicaInput)
    /\ history[1] = history[2]
    /\ history[1].classification = "priced"
    /\ history[1].premium = 1100
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<1100>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ReplicaInput)
    /\ history[1].classification = "priced"
    /\ history[1].premium = 1100
    /\ history[2] = Result(NoIaInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].premium = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(ExportInput)
    /\ history[1].classification = "priced"
    /\ history[1].premium = 0
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

====
