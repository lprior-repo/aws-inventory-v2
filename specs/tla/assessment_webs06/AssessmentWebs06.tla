---- MODULE AssessmentWebs06 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwebs06"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"legacy-magnetic-gap", "oversized-filesystem"}
VolumeTypes == {"standard", "gp2", "gp3", "io1", "io2"}
Classifications == {"priced", "below-threshold", "not-assessed", "no-finding", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 8, 10}
Threshold == 100
HeadroomNum == 115
HeadroomDen == 100
\* Finite exploration bound only; production semantics require any positive interval.
MaxModeledObservationHours == 720

ProtectionStates == {"unprotected", "deletion-protected", "retained", "unobserved"}

StandardVol(gib, lookback) == [type |-> "standard", gib |-> gib, used |-> -1, window |-> FALSE, lookback |-> lookback, protection |-> "unprotected"]
Gp3Vol(gib, used, window, protection, lookback) ==
    [type |-> "gp3", gib |-> gib, used |-> used, window |-> window, lookback |-> lookback, protection |-> protection]

Rates(magnetic, gp3) == [magnetic |-> magnetic, gp3 |-> gp3, currency |-> "USD", unit |-> "GB-Mo", region |-> "us-east-1", term |-> "OnDemand", effective |-> TRUE]
FullRates == Rates(10, 8)
NoMagneticRates == Rates(MissingRate, 8)
WrongCurrencyRates == [FullRates EXCEPT !.currency = "EUR"]
WrongUnitRates == [FullRates EXCEPT !.unit = "hours"]
PriceEvidenceOK(rates) == rates.currency = "USD" /\ rates.unit = "GB-Mo" /\ rates.region = "us-east-1" /\ rates.term = "OnDemand" /\ rates.effective = TRUE

Input(check, vol, rates) ==
    [check |-> check, vol |-> vol, rates |-> rates, threshold |-> Threshold]


MagneticInput == Input("legacy-magnetic-gap", StandardVol(100, 24), FullRates)
BoundaryInput == Input("legacy-magnetic-gap", StandardVol(50, 24), FullRates)
NoMagneticInput == Input("legacy-magnetic-gap", StandardVol(100, 24), NoMagneticRates)
WrongCurrencyInput == Input("legacy-magnetic-gap", StandardVol(100, 24), WrongCurrencyRates)
WrongUnitInput == Input("legacy-magnetic-gap", StandardVol(100, 24), WrongUnitRates)
Gp2Input == Input("legacy-magnetic-gap", Gp3Vol(100, 0, TRUE, "unprotected", 24), FullRates)
OversizedInput == Input("oversized-filesystem", Gp3Vol(1000, 100, TRUE, "unprotected", 24), FullRates)
IncompleteWindowInput == Input("oversized-filesystem", Gp3Vol(1000, 100, FALSE, "unprotected", 24), FullRates)
NoUsageInput == Input("oversized-filesystem", Gp3Vol(1000, -1, TRUE, "unprotected", 24), FullRates)
MissingIntervalInput == Input("legacy-magnetic-gap", StandardVol(100, 0), FullRates)
MaxIntervalInput == Input("legacy-magnetic-gap", StandardVol(100, MaxModeledObservationHours), FullRates)
AboveModeledIntervalInput == Input("legacy-magnetic-gap", StandardVol(100, MaxModeledObservationHours + 1), FullRates)
AboveModeledOversizedInput == Input("oversized-filesystem", Gp3Vol(1000, 100, TRUE, "unprotected", MaxModeledObservationHours + 1), FullRates)
AllInputs == {MagneticInput, BoundaryInput, NoMagneticInput, Gp2Input, OversizedInput, IncompleteWindowInput, NoUsageInput, MissingIntervalInput, MaxIntervalInput, AboveModeledIntervalInput, AboveModeledOversizedInput, WrongCurrencyInput, WrongUnitInput}

ModeledObservationRange(input) == input.vol.lookback \in 0..(MaxModeledObservationHours + 1)
PriceInputQualified(input) == PriceEvidenceOK(input.rates)

Eligible(input) ==
    \/ input.check = "legacy-magnetic-gap" /\ input.vol.type = "standard"
    \/ input.check = "oversized-filesystem" /\ input.vol.type = "gp3"

GuestObserved(input) == input.vol.used >= 0
WindowComplete(input) == input.vol.window
RatesPresent(input) ==
    \* legacy needs both magnetic and gp3; oversized needs gp3 only.
    PriceInputQualified(input) /\
    IF input.check = "legacy-magnetic-gap"
    THEN /\ input.rates.magnetic # MissingRate
         /\ input.rates.gp3 # MissingRate
    ELSE input.rates.gp3 # MissingRate

\* legacy delta: gib * (magnetic - gp3)
LegacyDelta(input) == input.vol.gib * (input.rates.magnetic - input.rates.gp3)

MaxOf(a, b) == IF a >= b THEN a ELSE b
\* ceil(1.15 * used) as integer math, used >= 0.
Target(used) == (used * HeadroomNum + HeadroomDen - 1) \div HeadroomDen
Removable(input) == MaxOf(input.vol.gib - Target(input.vol.used), 0)
OversizedDelta(input) == Removable(input) * input.rates.gp3

Delta(input) ==
    IF input.check = "legacy-magnetic-gap"
    THEN LegacyDelta(input)
    ELSE OversizedDelta(input)

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF input.vol.lookback < 1
         THEN "not-assessed"
         ELSE IF input.check = "oversized-filesystem" /\ ~GuestObserved(input)
         THEN "not-assessed"
         ELSE IF input.check = "oversized-filesystem" /\ ~WindowComplete(input)
              THEN "not-assessed"
              ELSE IF ~RatesPresent(input)
                   THEN "not-assessed"
                   ELSE IF input.check = "oversized-filesystem" /\ Removable(input) = 0
                        THEN "no-finding"
                        ELSE IF Delta(input) >= input.threshold
                             THEN "priced"
                             ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0

GuidanceOf(input) ==
    IF Classify(input) = "priced"
    THEN IF input.vol.protection = "unprotected" THEN "actionable" ELSE "blocked"
    ELSE "none"

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     guidance |-> GuidanceOf(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     guidance |-> "none",
     input |-> Input("", Gp3Vol(0, 0, TRUE, "unprotected", 24), Rates(MissingRate, MissingRate))]

Calls ==
    CASE Scenario = "happy" -> <<MagneticInput, OversizedInput>>
      [] Scenario = "failure" -> <<MagneticInput, NoMagneticInput>>
      [] Scenario = "edge" -> <<BoundaryInput>>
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
    /\ publication \in {<<n>> : n \in 0..10000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.vol.type \in VolumeTypes
         /\ input.vol.gib \in 0..1000
         /\ input.vol.used \in -1..1000
         /\ input.vol.lookback \in 0..(MaxModeledObservationHours + 1)
         /\ input.vol.protection \in ProtectionStates
          /\ input.rates.magnetic \in RateDomain
          /\ input.rates.gp3 \in RateDomain
          /\ input.rates.currency \in {"USD", "EUR"}
          /\ input.rates.unit \in {"GB-Mo", "hours"}
          /\ input.rates.region \in {"us-east-1", "us-west-2"}
          /\ input.rates.term = "OnDemand"
          /\ input.rates.effective \in {TRUE, FALSE}
          /\ input.threshold = Threshold

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(Gp2Input) = "not-eligible"
    /\ Classify(OversizedInput) = "priced"
    /\ Classify(MagneticInput) = "priced"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Classify(input) \in {"priced", "below-threshold"}
            /\ (input.check = "legacy-magnetic-gap" \/ (GuestObserved(input) /\ WindowComplete(input)))
            /\ ~ (input.check = "oversized-filesystem" /\ Removable(input) = 0) =>
            (Classify(input) = "priced" <=> Delta(input) >= input.threshold)
            /\ (Classify(input) = "below-threshold" <=> Delta(input) < input.threshold))
    /\ LegacyDelta(MagneticInput) = 200
    /\ LegacyDelta(BoundaryInput) = 100
    /\ OversizedDelta(OversizedInput) = 7080
    /\ Classify(MagneticInput) = "priced"
    /\ Classify(BoundaryInput) = "priced"
    /\ Classify(OversizedInput) = "priced"

PriceEvidenceRejectsInvalidOffers ==
    /\ Classify(WrongCurrencyInput) = "not-assessed"
    /\ Classify(WrongUnitInput) = "not-assessed"
    /\ PricedSavings(WrongCurrencyInput) = 0
    /\ PricedSavings(WrongUnitInput) = 0

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) \in {"not-assessed", "no-finding", "not-eligible"} => PricedSavings(input) = 0
    /\ Classify(NoMagneticInput) = "not-assessed"
    /\ PricedSavings(NoMagneticInput) = 0
    /\ Classify(IncompleteWindowInput) = "not-assessed"
    /\ Classify(NoUsageInput) = "not-assessed"

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

GuidanceFollowsProtection ==
    \A input \in AllInputs :
        (Classify(input) = "priced" =>
            (GuidanceOf(input) = "actionable" <=> input.vol.protection = "unprotected")
            /\ GuidanceOf(input) \in {"actionable", "blocked"})

\* Oversized removable capacity is never negative: ceil-based target can
\* exceed provisioned, and the clamp keeps the delta at zero or positive.
RemovableNeverNegative ==
    \A input \in AllInputs :
        input.check = "oversized-filesystem" => Removable(input) >= 0
    /\ Removable(OversizedInput) = 885

\* The target with 15% headroom never underestimates usage: target(used) >= used.
ModeledObservationRangeIsBounded ==
    /\ \A input \in AllInputs : ModeledObservationRange(input)
    /\ Classify(MissingIntervalInput) = "not-assessed"
    /\ PricedSavings(MissingIntervalInput) = 0
    /\ Classify(MaxIntervalInput) = "priced"
    /\ PricedSavings(MaxIntervalInput) = 200
    /\ Classify(AboveModeledIntervalInput) = "priced"
    /\ PricedSavings(AboveModeledIntervalInput) = 200
    /\ Classify(AboveModeledOversizedInput) = "priced"
    /\ PricedSavings(AboveModeledOversizedInput) = 7080

HeadroomNeverShrinks ==
    \A used \in 0..1000 :
        Target(used) >= used
    /\ Target(100) = 115
    /\ Target(0) = 0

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
    /\ (public_result.classification = "no-finding" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MagneticInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[1].guidance = "actionable"
    /\ history[2] = Result(OversizedInput)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 7080
    /\ history[2].guidance = "actionable"
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<7080>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MagneticInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[2] = Result(NoMagneticInput)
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
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ LegacyDelta(BoundaryInput) = Threshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<100>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
