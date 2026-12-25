---- MODULE AssessmentWds06 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwrds06"
CurInputID == "aws-inventory-v2-aip07"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"extended-support-premium", "previous-generation-delta"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Classes == {"current", "previous", "unknown"}
MissingRate == -1
RateDomain == {MissingRate, -2400000, 600000, 1200000, 2400000, 3000000}
Threshold == 100
Hours == 720

DbInstance(class, extended, running, lookback) ==
    [class |-> class, extended |-> extended, running |-> running, lookback |-> lookback]

Rates(base, premium, previous, current) ==
    [base |-> base, premium |-> premium, previous |-> previous, current |-> current]
FullRates == Rates(2400000, 600000, 3000000, 1200000)
NoPremiumRates == Rates(2400000, MissingRate, 3000000, 1200000)
NoCurrentRates == Rates(2400000, 600000, 3000000, MissingRate)
PreviousOnlyRates == Rates(MissingRate, MissingRate, 3000000, 1200000)
RatesInvalid == Rates(-2400000, 600000, 3000000, 1200000)

Input(check, db, rates, source, reference, measured_for) ==
    [check |-> check, db |-> db, rates |-> rates, threshold |-> Threshold,
     source |-> source, reference |-> reference, measured_for |-> measured_for]

ThresholdInput(check, db, rates, threshold, source, reference, measured_for) ==
    [check |-> check, db |-> db, rates |-> rates, threshold |-> threshold,
     source |-> source, reference |-> reference, measured_for |-> measured_for]

FindingSource == "aws-rds-observation"
FindingReference == "rds-evidence-reference"
UnrelatedReference == "other-evidence-reference"

EvidenceMatchesFinding(input) ==
    input.source = FindingSource
    /\ input.reference = FindingReference
    /\ input.measured_for = input.db

PremiumDb == DbInstance("current", TRUE, Hours, Hours)
NoWindowDb == DbInstance("current", FALSE, Hours, Hours)
PreviousDb == DbInstance("previous", FALSE, Hours, Hours)
CurrentDb == DbInstance("current", FALSE, Hours, Hours)
UnobservedDb == DbInstance("unknown", FALSE, Hours, Hours)
ShrunkIntervalDb == DbInstance("current", TRUE, Hours + 1, Hours)
MissingLookbackDb == DbInstance("previous", FALSE, Hours, MissingRate)
BoundInput(check, db, rates) ==
    [check |-> check, db |-> db, rates |-> rates, threshold |-> Threshold,
     source |-> FindingSource, reference |-> FindingReference, measured_for |-> db]

ZeroLookbackDb == DbInstance("previous", FALSE, 0, 0)

PremiumInput == BoundInput("extended-support-premium", PremiumDb, FullRates)
NoPremiumInput == BoundInput("extended-support-premium", PremiumDb, NoPremiumRates)
ShrunkIntervalInput == BoundInput("extended-support-premium", ShrunkIntervalDb, FullRates)

PreviousInput == BoundInput("previous-generation-delta", PreviousDb, FullRates)
PreviousWithoutPremiumInput == BoundInput("previous-generation-delta", PreviousDb, PreviousOnlyRates)
NoCurrentInput == BoundInput("previous-generation-delta", PreviousDb, NoCurrentRates)
MissingLookbackInput == BoundInput("previous-generation-delta", MissingLookbackDb, FullRates)
ZeroLookbackInput == BoundInput("previous-generation-delta", ZeroLookbackDb, NoCurrentRates)
ThresholdBoundaryBelowInput == ThresholdInput("previous-generation-delta", PreviousDb, FullRates,
    129601, FindingSource, FindingReference, PreviousDb)
ThresholdBoundaryExactInput == ThresholdInput("previous-generation-delta", PreviousDb, FullRates,
    129600, FindingSource, FindingReference, PreviousDb)
ThresholdBoundaryAboveInput == ThresholdInput("previous-generation-delta", PreviousDb, FullRates,
    129599, FindingSource, FindingReference, PreviousDb)
CurrentInput == BoundInput("previous-generation-delta", CurrentDb, FullRates)
UnobservedInput == BoundInput("previous-generation-delta", UnobservedDb, FullRates)
UnsupportedSourceInput == Input("previous-generation-delta", PreviousDb, FullRates,
                                "unrelated-source", FindingReference, PreviousDb)
UnrelatedReferenceInput == Input("previous-generation-delta", PreviousDb, FullRates,
                                 FindingSource, UnrelatedReference, PreviousDb)
WrongSubjectInput == Input("previous-generation-delta", PreviousDb, FullRates,
                          FindingSource, FindingReference, CurrentDb)

InvalidThresholdInput == ThresholdInput("previous-generation-delta", PreviousDb, FullRates,
    -1, FindingSource, FindingReference, PreviousDb)
NoWindowInput == BoundInput("extended-support-premium", NoWindowDb, FullRates)

AllInputs == {PremiumInput, NoPremiumInput, ShrunkIntervalInput,
              PreviousInput, PreviousWithoutPremiumInput, NoCurrentInput,
              CurrentInput, UnobservedInput, InvalidThresholdInput,
              NoWindowInput, MissingLookbackInput, ZeroLookbackInput,
              ThresholdBoundaryBelowInput, ThresholdBoundaryExactInput,
              ThresholdBoundaryAboveInput, UnrelatedReferenceInput,
              WrongSubjectInput, UnsupportedSourceInput}

RatesPresent(input) ==
    IF input.check = "extended-support-premium"
    THEN input.rates.base # MissingRate
         /\ input.rates.premium # MissingRate
    ELSE input.rates.previous # MissingRate
         /\ input.rates.current # MissingRate

RatesNonNegative(input) ==
    (input.rates.base = MissingRate \/ input.rates.base >= 0)
    /\ (input.rates.premium = MissingRate \/ input.rates.premium >= 0)
    /\ (input.rates.previous = MissingRate \/ input.rates.previous >= 0)
    /\ (input.rates.current = MissingRate \/ input.rates.current >= 0)

QuantitiesValid(input) ==
    input.db.running >= 0 /\ input.db.lookback >= 0
    /\ input.db.running <= input.db.lookback

PremiumEligible(input) == input.db.extended
PreviousGenerationEligible(input) == input.db.class = "previous"

Eligible(input) ==
    CASE input.check = "extended-support-premium" -> PremiumEligible(input)
      [] input.check = "previous-generation-delta" -> PreviousGenerationEligible(input)

TruncatedMicros(raw) == IF raw >= 0 THEN raw \div 10000 ELSE -((-raw) \div 10000)

PremiumDelta(input) == TruncatedMicros(input.db.running * input.rates.premium)
PreviousDelta(input) ==
    TruncatedMicros(input.db.running * (input.rates.previous - input.rates.current))


Delta(input) ==
    IF input.check = "extended-support-premium"
    THEN PremiumDelta(input)
    ELSE PreviousDelta(input)


Classify(input) ==
    IF ~EvidenceMatchesFinding(input)
    THEN "not-assessed"
    ELSE IF input.db.lookback = MissingRate
    THEN "not-assessed"
    ELSE IF input.db.lookback = 0
         THEN "not-assessed"
         ELSE IF ~QuantitiesValid(input)
         THEN "not-assessed"
    ELSE IF ~RatesNonNegative(input)
         THEN "not-assessed"
         ELSE IF ~Eligible(input)
              THEN "not-eligible"
              ELSE IF ~RatesPresent(input)
                   THEN "not-assessed"
                   ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
                        THEN "priced"
                        ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0

RawResult(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

PublicUnpriced(input) ==
    [classification |-> "not-assessed",
     savings |-> 0,
     input |-> input,
     error |-> "missing-authenticated-rds-usage"]

PublicError(kind, input) ==
    [classification |-> "not-assessed",
     savings |-> 0,
     input |-> input,
     error |-> kind]

ErrorKinds == {"finding-rule-mismatch"}

Project(input) ==
    IF EvidenceMatchesFinding(input)
    THEN PublicUnpriced(input)
    ELSE PublicError("finding-rule-mismatch", input)

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> Input("", DbInstance("current", FALSE, 0, 0),
                     Rates(MissingRate, MissingRate, MissingRate, MissingRate),
                     "", "", DbInstance("current", FALSE, 0, 0)),
     error |-> "none"]

PublicDomain ==
    {NoResult} \cup {PublicUnpriced(i) : i \in AllInputs}
        \cup {PublicError(kind, i) : kind \in ErrorKinds, i \in AllInputs}

Calls ==
    CASE Scenario = "happy" -> <<PremiumInput, PreviousInput, PremiumInput>>
      [] Scenario = "failure" -> <<PremiumInput, NoPremiumInput, ShrunkIntervalInput>>
      [] Scenario = "edge" -> <<PreviousInput, CurrentInput, UnobservedInput>>
      [] Scenario = "recovery" -> <<MissingLookbackInput, ZeroLookbackInput, PreviousInput>>
CallLimit == Len(Calls)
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
    /\ LET projected == Project(Calls[call])
       IN /\ public_result' = projected
          /\ consumer_result' = projected
          /\ history' = Append(history, projected)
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

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in PublicDomain
    /\ consumer_result \in PublicDomain
    /\ history \in Seq(PublicDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..500000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.db.class \in Classes
         /\ input.source \in {FindingSource, "unrelated-source"}
         /\ input.reference \in {FindingReference, UnrelatedReference}
         /\ input.measured_for \in {PremiumDb, PreviousDb, CurrentDb, UnobservedDb,
                                    NoWindowDb, ShrunkIntervalDb, MissingLookbackDb,
                                    ZeroLookbackDb}
         /\ input.db.running \in 0..2000
         /\ input.db.lookback \in {MissingRate} \cup 0..2000
         /\ input.rates.base \in RateDomain
         /\ input.rates.premium \in RateDomain
         /\ input.rates.previous \in RateDomain
         /\ input.rates.current \in RateDomain
         /\ input.threshold \in -1..200000

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible" \/ Classify(input) = "not-assessed")
    /\ Classify(PremiumInput) = "priced"
    /\ Classify(PreviousInput) = "priced"
    /\ Classify(PreviousWithoutPremiumInput) = "priced"
    /\ Classify(CurrentInput) = "not-eligible"
    /\ Classify(UnobservedInput) = "not-eligible"
    /\ Classify(NoWindowInput) = "not-eligible"
    /\ Classify(UnrelatedReferenceInput) = "not-assessed"
    /\ Classify(WrongSubjectInput) = "not-assessed"
    /\ Classify(UnsupportedSourceInput) = "not-assessed"
    /\ Project(PremiumInput).classification = "not-assessed"
    /\ Project(PreviousInput).classification = "not-assessed"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (EvidenceMatchesFinding(input) /\ Eligible(input) /\ QuantitiesValid(input)
            /\ input.db.lookback > 0 /\ RatesPresent(input) /\ RatesNonNegative(input) =>
            (Classify(input) = "priced" <=> (Delta(input) > 0 /\ Delta(input) >= input.threshold))
            /\ (Classify(input) = "below-threshold" <=> (Delta(input) <= 0 \/ Delta(input) < input.threshold)))
     /\ Delta(ThresholdBoundaryBelowInput) = 129600
     /\ Delta(ThresholdBoundaryExactInput) = 129600
     /\ Delta(ThresholdBoundaryAboveInput) = 129600
     /\ ThresholdBoundaryBelowInput.threshold = 129601
     /\ ThresholdBoundaryExactInput.threshold = 129600
     /\ ThresholdBoundaryAboveInput.threshold = 129599
     /\ Classify(ThresholdBoundaryBelowInput) = "below-threshold"
     /\ Classify(ThresholdBoundaryExactInput) = "priced"
     /\ Classify(ThresholdBoundaryAboveInput) = "priced"
    /\ Delta(PremiumInput) = (Hours * 600000) \div 10000
    /\ Delta(PreviousInput) = (Hours * (3000000 - 1200000)) \div 10000
    /\ Delta(PreviousWithoutPremiumInput) = (Hours * (3000000 - 1200000)) \div 10000
    /\ Classify(PremiumInput) = "priced"
    /\ Classify(PreviousInput) = "priced"
    /\ Project(ThresholdBoundaryBelowInput).classification = "not-assessed"
    /\ Project(ThresholdBoundaryExactInput).classification = "not-assessed"
    /\ Project(ThresholdBoundaryAboveInput).classification = "not-assessed"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(NoPremiumInput) = "not-assessed"
    /\ Classify(NoCurrentInput) = "not-assessed"
    /\ Classify(ShrunkIntervalInput) = "not-assessed"
    /\ PricedSavings(NoPremiumInput) = 0
    /\ PricedSavings(ShrunkIntervalInput) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Project(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])
    /\ Project(PremiumInput).classification = "not-assessed"
    /\ Project(PremiumInput).savings = 0
    /\ Project(PremiumInput).error = "missing-authenticated-rds-usage"
    /\ Project(PreviousInput).classification = "not-assessed"
    /\ Project(PreviousInput).savings = 0
    /\ Project(PreviousInput).error = "missing-authenticated-rds-usage"
    /\ Project(UnrelatedReferenceInput).error = "finding-rule-mismatch"

NoUnverifiedPublication ==
    publication = <<>>

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Project(PremiumInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[1].error = "missing-authenticated-rds-usage"
    /\ history[2] = Project(PreviousInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].error = "missing-authenticated-rds-usage"
    /\ history[3] = history[1]
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Project(PremiumInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[1].error = "missing-authenticated-rds-usage"
    /\ history[2] = Project(NoPremiumInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].error = "missing-authenticated-rds-usage"
    /\ history[3] = Project(ShrunkIntervalInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Project(PreviousInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[1].error = "missing-authenticated-rds-usage"
    /\ history[2] = Project(CurrentInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].error = "missing-authenticated-rds-usage"
    /\ history[3] = Project(UnobservedInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ Delta(PreviousInput) >= Threshold
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Project(MissingLookbackInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[1].error = "missing-authenticated-rds-usage"
    /\ history[2] = Project(ZeroLookbackInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].error = "missing-authenticated-rds-usage"
    /\ history[3] = Project(PreviousInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>
    /\ Classify(PreviousInput) = "priced"

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness


====
