---- MODULE AssessmentWebs06 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwebs06"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"ebs.legacy_magnetic_rate_gap", "ebs.oversized_filesystem_guest"}
VolumeTypes == {"standard", "gp2", "gp3", "io1", "io2"}
Classifications == {"priced", "below-threshold", "not-assessed", "no-finding", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 80000, 100000}
Threshold == 0
MaxModeledObservationHours == 720

ProtectionStates == {"unprotected", "deletion-protected", "retained", "unobserved"}

StandardVol(gib, lookback, performance) == [type |-> "standard", subject |-> "vol-0abc1234", gib |-> gib, used |-> -1, allocated |-> -1, window |-> FALSE, lookback |-> lookback, protection |-> "unprotected", supported_target |-> -1, documented_performance |-> performance, exclusion_observations |-> <<"no", "no", "no", "no", "no", "no">>]
Gp3Vol(gib, used, allocated, window, protection, lookback, supported_target, exclusions) ==
    [type |-> "gp3", subject |-> "vol-0abc1234", gib |-> gib, used |-> used, allocated |-> allocated, window |-> window, lookback |-> lookback, protection |-> protection, supported_target |-> supported_target, documented_performance |-> "yes", exclusion_observations |-> exclusions]

PriceIndexDigest == "price-index-sha256"
PricePublicationTimestamp == "2026-12-20T00:00:00Z"
PriceSourceDate == "2026-12-20"
Rates(magnetic, gp3) == [magnetic |-> magnetic, gp3 |-> gp3, currency |-> "USD", unit |-> "GB-Mo", region |-> "us-east-1", term |-> "OnDemand", effective |-> TRUE, index_digest |-> PriceIndexDigest, publication_timestamp |-> PricePublicationTimestamp, source_date |-> PriceSourceDate]
FullRates == Rates(100000, 80000)
NoMagneticRates == Rates(MissingRate, 80000)
WrongCurrencyRates == [FullRates EXCEPT !.currency = "EUR"]
WrongUnitRates == [FullRates EXCEPT !.unit = "hours"]
PriceEvidenceOK(rates) == rates.currency = "USD" /\ rates.unit = "GB-Mo" /\ rates.region = "us-east-1" /\ rates.term = "OnDemand" /\ rates.effective = TRUE
ModeledObservationRange(input) == input.vol.lookback >= 0
GuestUtilizationAdmissible(input) == input.check = "ebs.legacy_magnetic_rate_gap" \/ (input.vol.gib >= 500 /\ input.vol.used >= 0 /\ input.vol.used * 100 <= input.vol.allocated * 20)
PriceInputQualified(input) == PriceEvidenceOK(input.rates)
ProvenanceMatches(input) ==
    LET finding == input.finding
    IN /\ finding.evidence_reference = input.rates.index_digest
       /\ finding.source_namespace = "aws-price-index"
       /\ finding.source_timestamp = input.rates.publication_timestamp
       /\ finding.source_date = input.rates.source_date
       /\ finding.source_region = input.rates.region
       /\ finding.source_check = input.check
       /\ finding.source_uri_prefix = "cur://"

Eligible(input) ==
    \/ input.check = "ebs.legacy_magnetic_rate_gap" /\ input.vol.type = "standard"
    \/ input.check = "ebs.oversized_filesystem_guest" /\ input.vol.type = "gp3"

GuestObserved(input) == input.vol.used >= 0
GuestUsage(input) == input.vol.used
WindowComplete(input) == input.vol.window
CompleteThirtyDayWindow(input) == input.check = "ebs.legacy_magnetic_rate_gap" \/ (input.vol.lookback = 720 /\ WindowComplete(input))
ExclusionsComplete(input) == \A i \in 1..Len(input.vol.exclusion_observations) : input.vol.exclusion_observations[i] \in {"yes", "no"}
Excluded(input) == \E i \in 1..Len(input.vol.exclusion_observations) : input.vol.exclusion_observations[i] = "yes"
DocumentedPerformanceAdmissible(input) ==
    input.check = "ebs.oversized_filesystem_guest" \/ input.vol.documented_performance = "yes"
RatesPresent(input) ==
    PriceInputQualified(input) /\
    IF input.check = "ebs.legacy_magnetic_rate_gap"
    THEN /\ input.rates.magnetic # MissingRate
         /\ input.rates.gp3 # MissingRate
    ELSE input.rates.gp3 # MissingRate

TruncatedMicros(raw) == IF raw >= 0 THEN raw \div 10000 ELSE -((-raw) \div 10000)

LegacyDelta(input) == TruncatedMicros(input.vol.gib * (input.rates.magnetic - input.rates.gp3))

MaxOf(a, b) == IF a >= b THEN a ELSE b
Removable(input) == MaxOf(input.vol.gib - input.vol.supported_target, 0)
OversizedDelta(input) == TruncatedMicros(Removable(input) * input.rates.gp3)

Delta(input) ==
    IF input.check = "ebs.legacy_magnetic_rate_gap"
    THEN LegacyDelta(input)
    ELSE OversizedDelta(input)

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF input.vol.protection = "unobserved"
         THEN "not-assessed"
    ELSE IF input.vol.protection # "unprotected"
         THEN "not-eligible"
    ELSE IF ~ExclusionsComplete(input)
         THEN "not-assessed"
    ELSE IF Excluded(input)
         THEN "not-eligible"
    ELSE IF input.check = "ebs.legacy_magnetic_rate_gap" /\ input.vol.documented_performance = "unknown"
         THEN "not-assessed"
    ELSE IF input.check = "ebs.legacy_magnetic_rate_gap" /\ ~DocumentedPerformanceAdmissible(input)
         THEN "not-eligible"
    ELSE IF input.vol.lookback < 1
         THEN "not-assessed"
    ELSE IF input.check = "ebs.oversized_filesystem_guest" /\ ~GuestObserved(input)
         THEN "not-assessed"
    ELSE IF ~RatesPresent(input)
         THEN "not-assessed"
    ELSE IF ~CompleteThirtyDayWindow(input)
         THEN "not-assessed"
    ELSE IF ~GuestUtilizationAdmissible(input)
         THEN "not-eligible"
    ELSE IF input.check = "ebs.oversized_filesystem_guest"
              /\ (input.vol.supported_target < GuestUsage(input)
                   \/ input.vol.supported_target <= 0
                   \/ input.vol.supported_target > input.vol.gib)
         THEN "not-assessed"
    ELSE IF input.check = "ebs.oversized_filesystem_guest" /\ Removable(input) = 0
         THEN "no-finding"
    ELSE IF Delta(input) > 0
         THEN "priced"
    ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
Input(check, vol, rates) ==
    LET raw == [check |-> check, vol |-> vol, rates |-> rates, threshold |-> Threshold]
        classification == Classify(raw)
        amount_kind == IF classification = "priced" THEN "gross" ELSE "absent"
    IN [check |-> raw.check,
        vol |-> raw.vol,
        rates |-> raw.rates,
        threshold |-> raw.threshold,
        finding |-> [complete |-> TRUE,
                     count |-> 1,
                     rule |-> raw.check,
                     version |-> "2",
                     subject |-> raw.vol.subject,
                     period |-> 24,
                     currency |-> raw.rates.currency,
                     billing_period |-> "monthly",
                     provenance_valid |-> PriceEvidenceOK(raw.rates),
                     evidence_reference |-> raw.rates.index_digest,
                     source_namespace |-> "aws-price-index",
                     source_timestamp |-> raw.rates.publication_timestamp,
                     source_date |-> raw.rates.source_date,
                     source_region |-> raw.rates.region,
                     source_check |-> raw.check,
                     source_uri_prefix |-> "cur://",
                     resource_matches |-> TRUE,
                     region_matches |-> raw.rates.region = "us-east-1",
                     amount_kind |-> amount_kind,
                     gross |-> IF amount_kind = "gross" THEN PricedSavings(raw) ELSE 0]]

ClearExclusions == <<"no", "no", "no", "no", "no", "no">>
IncompleteExclusions == <<"no", "unknown", "no", "no", "no", "no">>
ExcludedResource == <<"no", "no", "no", "no", "no", "yes">>
MagneticInput == Input("ebs.legacy_magnetic_rate_gap", StandardVol(100, 24, "yes"), FullRates)
BoundaryInput == Input("ebs.legacy_magnetic_rate_gap", StandardVol(100, 24, "yes"), FullRates)
BelowBoundaryInput == Input("ebs.legacy_magnetic_rate_gap", StandardVol(100, 24, "yes"), [FullRates EXCEPT !.magnetic = 80000])
NoMagneticInput == Input("ebs.legacy_magnetic_rate_gap", StandardVol(100, 24, "yes"), NoMagneticRates)
UnboundMagneticInput == [MagneticInput EXCEPT !.finding.subject = "vol-other"]
WrongDigestInput == [MagneticInput EXCEPT !.finding.evidence_reference = "different-price-index-sha256"]
WrongSourceNamespaceInput == [MagneticInput EXCEPT !.finding.source_namespace = "other-index"]
WrongSourceTimestampInput == [MagneticInput EXCEPT !.finding.source_timestamp = "2026-12-19T00:00:00Z"]
WrongSourceDateInput == [MagneticInput EXCEPT !.finding.source_date = "2026-12-19"]
WrongSourceRegionInput == [MagneticInput EXCEPT !.finding.source_region = "us-west-2"]
WrongSourceCheckInput == [MagneticInput EXCEPT !.finding.source_check = "ebs.oversized_filesystem_guest"]
WrongSourceScopeInput == [MagneticInput EXCEPT !.finding.source_uri_prefix = "s3://"]
WrongCurrencyInput == Input("ebs.legacy_magnetic_rate_gap", StandardVol(100, 24, "yes"), WrongCurrencyRates)
WrongUnitInput == Input("ebs.legacy_magnetic_rate_gap", StandardVol(100, 24, "yes"), WrongUnitRates)
Gp2Input == Input("ebs.legacy_magnetic_rate_gap", Gp3Vol(100, 0, 100, TRUE, "unprotected", 24, 0, ClearExclusions), FullRates)
OversizedInput == Input("ebs.oversized_filesystem_guest", Gp3Vol(1000, 100, 1000, TRUE, "unprotected", 720, 200, ClearExclusions), FullRates)
IncompleteWindowInput == Input("ebs.oversized_filesystem_guest", Gp3Vol(1000, 100, 1000, FALSE, "unprotected", 720, 200, ClearExclusions), FullRates)
NoUsageInput == Input("ebs.oversized_filesystem_guest", Gp3Vol(1000, -1, 1000, TRUE, "unprotected", 720, -1, ClearExclusions), FullRates)
UnderProvisionedTargetInput == Input("ebs.oversized_filesystem_guest", Gp3Vol(1000, 100, 1000, TRUE, "unprotected", 720, 1200, ClearExclusions), FullRates)
BelowUsedTargetInput == Input("ebs.oversized_filesystem_guest", Gp3Vol(1000, 100, 1000, TRUE, "unprotected", 720, 99, ClearExclusions), FullRates)
ZeroTargetInput == Input("ebs.oversized_filesystem_guest", Gp3Vol(1000, 100, 1000, TRUE, "unprotected", 720, 0, ClearExclusions), FullRates)
IncompleteLegacyVol == [StandardVol(100, 24, "yes") EXCEPT !.exclusion_observations = IncompleteExclusions]
ExcludedLegacyVol == [StandardVol(100, 24, "yes") EXCEPT !.exclusion_observations = ExcludedResource]
UnknownPerformanceVol == StandardVol(100, 24, "unknown")
IncompatiblePerformanceVol == StandardVol(100, 24, "no")
IncompleteExclusionInput == Input("ebs.legacy_magnetic_rate_gap", IncompleteLegacyVol, FullRates)
ExcludedLegacyInput == Input("ebs.legacy_magnetic_rate_gap", ExcludedLegacyVol, FullRates)
UnknownPerformanceInput == Input("ebs.legacy_magnetic_rate_gap", UnknownPerformanceVol, FullRates)
IncompatiblePerformanceInput == Input("ebs.legacy_magnetic_rate_gap", IncompatiblePerformanceVol, FullRates)
DuplicateEvidenceInput == [MagneticInput EXCEPT !.finding.count = 2]
IncompleteFindingInput == [MagneticInput EXCEPT !.finding.complete = FALSE]
MalformedIdentityInput == [MagneticInput EXCEPT !.finding.version = "wrong"]
MissingIntervalInput == Input("ebs.legacy_magnetic_rate_gap", StandardVol(100, 0, "yes"), FullRates)
MaxIntervalInput == Input("ebs.legacy_magnetic_rate_gap", StandardVol(100, MaxModeledObservationHours, "yes"), FullRates)
AboveModeledIntervalInput == Input("ebs.legacy_magnetic_rate_gap", StandardVol(100, MaxModeledObservationHours + 1, "yes"), FullRates)
AboveModeledOversizedInput == Input("ebs.oversized_filesystem_guest", Gp3Vol(1000, 100, 1000, TRUE, "unprotected", MaxModeledObservationHours + 1, 200, ClearExclusions), FullRates)
MissingOversizedIntervalInput == Input("ebs.oversized_filesystem_guest", Gp3Vol(1000, 100, 1000, TRUE, "unprotected", 719, 200, ClearExclusions), FullRates)
ProtectedOversizedInput == Input("ebs.oversized_filesystem_guest", Gp3Vol(1000, 100, 1000, TRUE, "retained", 720, 200, ClearExclusions), FullRates)
AllInputs == {
    MagneticInput, BoundaryInput, BelowBoundaryInput, NoMagneticInput,
    UnboundMagneticInput, WrongDigestInput, WrongSourceNamespaceInput,
    WrongSourceTimestampInput,
    WrongSourceDateInput, WrongSourceRegionInput, WrongSourceCheckInput,
    WrongSourceScopeInput, WrongCurrencyInput, WrongUnitInput, Gp2Input,
    OversizedInput, IncompleteWindowInput, NoUsageInput, DuplicateEvidenceInput,
    IncompleteFindingInput, MalformedIdentityInput, MissingIntervalInput,
    MaxIntervalInput, AboveModeledIntervalInput, AboveModeledOversizedInput,
    MissingOversizedIntervalInput, ProtectedOversizedInput,
    UnderProvisionedTargetInput, BelowUsedTargetInput, ZeroTargetInput,
    IncompleteExclusionInput, ExcludedLegacyInput,
    UnknownPerformanceInput, IncompatiblePerformanceInput
}
GuidanceOf(input) ==
    IF Classify(input) = "priced"
    THEN IF input.vol.protection = "unprotected" THEN "actionable" ELSE "blocked"
    ELSE "none"

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     guidance |-> GuidanceOf(input),
     input |-> input]

IntakeIdentityAdmitted(input) ==
    LET finding == input.finding
    IN /\ finding.complete
       /\ finding.count = 1
       /\ finding.rule = input.check
       /\ finding.version = "2"
       /\ finding.subject = input.vol.subject
       /\ finding.period = 24
       /\ finding.currency = "USD"
       /\ finding.billing_period = "monthly"
       /\ finding.resource_matches
       /\ finding.region_matches
       /\ (finding.amount_kind = "absent"
            \/ (finding.amount_kind = "gross"
                /\ finding.provenance_valid
                /\ ProvenanceMatches(input)
                /\ finding.gross = PricedSavings(input)))

IntakeResult(input) ==
    IF IntakeIdentityAdmitted(input)
    THEN Result(input)
    ELSE [classification |-> "not-assessed",
          savings |-> 0,
          guidance |-> "none",
          input |-> input]

IntakePublication(result) ==
    IF IntakeIdentityAdmitted(result.input) /\ result.classification = "priced"
    THEN <<result.savings>>
    ELSE <<>>

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     guidance |-> "none",
     input |-> [check |-> "", vol |-> Gp3Vol(0, 0, 0, TRUE, "unprotected", 24, 0, ClearExclusions), rates |-> Rates(MissingRate, MissingRate), threshold |-> Threshold,
          finding |-> [complete |-> FALSE,
                       count |-> 0,
                       rule |-> "",
                       version |-> "",
                       subject |-> "",
                       period |-> 0,
                       currency |-> "",
                       billing_period |-> "",
                       provenance_valid |-> FALSE,
                       evidence_reference |-> "",
                       source_namespace |-> "",
                       source_timestamp |-> "",
                       source_date |-> "",
                       source_region |-> "",
                       source_check |-> "",
                       source_uri_prefix |-> "",
                       resource_matches |-> FALSE,
                       region_matches |-> FALSE,
                       amount_kind |-> "absent",
                       gross |-> 0]]]

Calls ==
    CASE Scenario = "happy" -> <<MagneticInput, OversizedInput>>
      [] Scenario = "failure" -> <<MagneticInput, WrongDigestInput>>
      [] Scenario = "edge" -> <<BoundaryInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs} \cup {IntakeResult(i) : i \in AllInputs}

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
       IN LET consumer == IntakeResult(Calls[call])
          IN /\ public_result' = result
             /\ consumer_result' = consumer
             /\ history' = Append(history, result)
             /\ publication' = IntakePublication(consumer)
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
    \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.vol.type \in VolumeTypes
         /\ input.vol.gib \in 0..1000
         /\ input.vol.used \in -1..1000
         /\ input.vol.allocated \in -1..1000
         /\ input.vol.lookback \in 0..(MaxModeledObservationHours + 1)
         /\ input.vol.protection \in ProtectionStates
         /\ input.vol.documented_performance \in {"yes", "no", "unknown"}
         /\ input.vol.exclusion_observations \in [1..6 -> {"yes", "no", "unknown"}]
         /\ input.vol.supported_target \in -1..1200
         /\ input.rates.magnetic \in RateDomain
         /\ input.rates.gp3 \in RateDomain
         /\ input.rates.currency \in {"USD", "EUR"}
         /\ input.rates.unit \in {"GB-Mo", "hours"}
         /\ input.rates.region \in {"us-east-1", "us-west-2"}
         /\ input.rates.term = "OnDemand"
         /\ input.rates.effective \in {TRUE, FALSE}
         /\ input.rates.index_digest = PriceIndexDigest
         /\ input.rates.publication_timestamp = PricePublicationTimestamp
         /\ input.rates.source_date = PriceSourceDate
         /\ input.rates.index_digest = PriceIndexDigest
         /\ input.threshold = Threshold
         /\ input.finding.complete \in {TRUE, FALSE}
         /\ input.finding.count \in 0..2
         /\ input.finding.version \in {"2", "wrong"}
         /\ input.finding.resource_matches \in {TRUE, FALSE}
         /\ input.finding.region_matches \in {TRUE, FALSE}
         /\ input.finding.amount_kind \in {"gross", "absent", "uncertain", "incremental"}
         /\ input.finding.period \in {0, 24}
         /\ input.finding.billing_period \in {"monthly", "annual"}
         /\ input.finding.currency \in {"USD", "EUR"}
         /\ input.finding.provenance_valid \in {TRUE, FALSE}
         /\ input.finding.evidence_reference \in {PriceIndexDigest, "different-price-index-sha256", ""}
         /\ input.finding.source_namespace \in {"aws-price-index", "other-index", ""}
         /\ input.finding.source_timestamp \in {PricePublicationTimestamp, "2026-12-19T00:00:00Z", ""}
         /\ input.finding.source_date \in {PriceSourceDate, "2026-12-19", ""}
         /\ input.finding.source_region \in {"us-east-1", "us-west-2", ""}
         /\ input.finding.source_check \in Checks \cup {""}
         /\ input.finding.source_uri_prefix \in {"cur://", "s3://", ""}
         /\ input.finding.gross \in 0..10000
         /\ input.finding.subject \in {"vol-0abc1234", "vol-other"}
         /\ input.finding.rule \in Checks

EligibilityIsolatesCheck ==
    (\A input \in AllInputs :
        ~Eligible(input) => Classify(input) = "not-eligible")
    /\ Classify(Gp2Input) = "not-eligible"
    /\ Classify(OversizedInput) = "priced"
    /\ Classify(MagneticInput) = "priced"
     /\ Classify(ProtectedOversizedInput) = "not-eligible"
     /\ GuidanceOf(ProtectedOversizedInput) = "none"
     /\ Classify(UnderProvisionedTargetInput) = "not-assessed"
     /\ Classify(BelowUsedTargetInput) = "not-assessed"
     /\ Classify(ZeroTargetInput) = "not-assessed"
     /\ Removable(UnderProvisionedTargetInput) = 0
     /\ Removable(BelowUsedTargetInput) = 901
     /\ Removable(ZeroTargetInput) = 1000

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Classify(input) \in {"priced", "below-threshold"}
            /\ (input.check = "ebs.legacy_magnetic_rate_gap" \/ (GuestObserved(input) /\ WindowComplete(input)))
            /\ ~ (input.check = "ebs.oversized_filesystem_guest" /\ Removable(input) = 0) =>
            (Classify(input) = "priced" <=> Delta(input) > 0)
            /\ (Classify(input) = "below-threshold" <=> Delta(input) <= 0))
    /\ LegacyDelta(MagneticInput) = 200
    /\ LegacyDelta(BoundaryInput) = 200
    /\ LegacyDelta(BelowBoundaryInput) = 0
    /\ OversizedDelta(OversizedInput) = 6400
    /\ Classify(MagneticInput) = "priced"
    /\ Classify(BoundaryInput) = "priced"
     /\ Classify(BelowBoundaryInput) = "below-threshold"
     /\ PricedSavings(BelowBoundaryInput) = 0
     /\ Classify(OversizedInput) = "priced"
     /\ Delta(OversizedInput) = (Removable(OversizedInput) * FullRates.gp3) \div 10000
     /\ PricedSavings(OversizedInput) = 6400

PriceEvidenceRejectsInvalidOffers ==
    /\ Classify(WrongCurrencyInput) = "not-assessed"
    /\ Classify(WrongUnitInput) = "not-assessed"
    /\ PricedSavings(WrongCurrencyInput) = 0
    /\ PricedSavings(WrongUnitInput) = 0
    /\ Classify(WrongDigestInput) = "priced"
    /\ Classify(WrongSourceNamespaceInput) = "priced"
    /\ Classify(WrongSourceTimestampInput) = "priced"
    /\ Classify(WrongSourceDateInput) = "priced"
    /\ Classify(WrongSourceRegionInput) = "priced"
    /\ Classify(WrongSourceCheckInput) = "priced"
    /\ Classify(WrongSourceScopeInput) = "priced"
    /\ ~ProvenanceMatches(WrongDigestInput)
    /\ ~ProvenanceMatches(WrongSourceNamespaceInput)
    /\ ~ProvenanceMatches(WrongSourceTimestampInput)
    /\ ~ProvenanceMatches(WrongSourceDateInput)
    /\ ~ProvenanceMatches(WrongSourceRegionInput)
    /\ ~ProvenanceMatches(WrongSourceCheckInput)
    /\ ~ProvenanceMatches(WrongSourceScopeInput)
    /\ ~IntakeIdentityAdmitted(WrongDigestInput)
    /\ ~IntakeIdentityAdmitted(WrongSourceNamespaceInput)
    /\ ~IntakeIdentityAdmitted(WrongSourceTimestampInput)
    /\ ~IntakeIdentityAdmitted(WrongSourceDateInput)
    /\ ~IntakeIdentityAdmitted(WrongSourceRegionInput)
    /\ ~IntakeIdentityAdmitted(WrongSourceCheckInput)
    /\ ~IntakeIdentityAdmitted(WrongSourceScopeInput)
    /\ IntakeResult(WrongDigestInput).savings = 0
    /\ IntakeResult(WrongSourceNamespaceInput).savings = 0
    /\ IntakeResult(WrongSourceTimestampInput).savings = 0
    /\ IntakeResult(WrongSourceDateInput).savings = 0
    /\ IntakeResult(WrongSourceRegionInput).savings = 0
    /\ IntakeResult(WrongSourceCheckInput).savings = 0
    /\ IntakeResult(WrongSourceScopeInput).savings = 0

NotAssessedHasNoSavings ==
    (\A input \in AllInputs :
        Classify(input) \in {"not-assessed", "no-finding", "not-eligible"} => PricedSavings(input) = 0)
    /\ Classify(NoMagneticInput) = "not-assessed"
    /\ PricedSavings(NoMagneticInput) = 0
    /\ Classify(IncompleteWindowInput) = "not-assessed"
    /\ Classify(NoUsageInput) = "not-assessed"
    /\ Classify(MissingOversizedIntervalInput) = "not-assessed"
    /\ PricedSavings(MissingOversizedIntervalInput) = 0
    /\ IntakeResult(UnboundMagneticInput).classification = "not-assessed"
    /\ IntakeResult(UnboundMagneticInput).savings = 0
    /\ IntakeResult(DuplicateEvidenceInput).classification = "not-assessed"
    /\ IntakeResult(DuplicateEvidenceInput).savings = 0
    /\ IntakeResult(IncompleteFindingInput).classification = "not-assessed"
    /\ IntakeResult(IncompleteFindingInput).savings = 0
    /\ IntakeResult(MalformedIdentityInput).classification = "not-assessed"
    /\ IntakeResult(MalformedIdentityInput).savings = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

GuidanceFollowsProtection ==
    \A input \in AllInputs :
        (Classify(input) = "priced" =>
            (GuidanceOf(input) = "actionable" <=> input.vol.protection = "unprotected")
            /\ GuidanceOf(input) \in {"actionable", "blocked"})

RemovableNeverNegative ==
    \A input \in AllInputs :
        input.check = "ebs.oversized_filesystem_guest" => Removable(input) >= 0
    /\ Removable(OversizedInput) = 800

ModeledObservationRangeIsBounded ==
    \A input \in AllInputs : ModeledObservationRange(input)
    /\ Classify(MissingIntervalInput) = "not-assessed"
    /\ PricedSavings(MissingIntervalInput) = 0
    /\ Classify(MaxIntervalInput) = "priced"
    /\ PricedSavings(MaxIntervalInput) = 200
    /\ Classify(AboveModeledIntervalInput) = "priced"
    /\ PricedSavings(AboveModeledIntervalInput) = 200
    /\ Classify(AboveModeledOversizedInput) = "not-assessed"
    /\ PricedSavings(AboveModeledOversizedInput) = 0

SupportedTargetIsAnIndependentAdmissibleInput ==
    /\ OversizedInput.vol.supported_target = 200
    /\ OversizedInput.vol.supported_target # OversizedInput.vol.used
    /\ OversizedInput.vol.supported_target >= OversizedInput.vol.used
    /\ OversizedInput.vol.supported_target <= OversizedInput.vol.gib
    /\ Classify(OversizedInput) = "priced"
    /\ BelowUsedTargetInput.vol.supported_target < BelowUsedTargetInput.vol.used
    /\ Classify(BelowUsedTargetInput) = "not-assessed"
    /\ UnderProvisionedTargetInput.vol.supported_target > UnderProvisionedTargetInput.vol.gib
    /\ Classify(UnderProvisionedTargetInput) = "not-assessed"
    /\ ZeroTargetInput.vol.supported_target = 0
    /\ Classify(ZeroTargetInput) = "not-assessed"

ControlEvidenceGatesHold ==
    /\ Classify(IncompleteExclusionInput) = "not-assessed"
    /\ Classify(ExcludedLegacyInput) = "not-eligible"
    /\ Classify(UnknownPerformanceInput) = "not-assessed"
    /\ Classify(IncompatiblePerformanceInput) = "not-eligible"
    /\ Classify(IncompleteWindowInput) = "not-assessed"
    /\ Classify(NoUsageInput) = "not-assessed"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => consumer_result = IntakeResult(history[Len(history)].input))
    /\ (consumer_result.classification = "priced" => IntakeIdentityAdmitted(consumer_result.input))
    /\ (Len(history) > 0 /\ ~IntakeIdentityAdmitted(consumer_result.input) => consumer_result.savings = 0)

NoUnverifiedPublication ==
    /\ (consumer_result.classification = "not-assessed" => publication = <<>>)
    /\ (consumer_result.classification = "not-eligible" => publication = <<>>)
    /\ (consumer_result.classification = "no-finding" => publication = <<>>)
    /\ (consumer_result.classification = "below-threshold" => publication = <<>>)
    /\ (consumer_result.classification = "priced" => publication = <<consumer_result.savings>>)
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
    /\ history[2].savings = 6400
    /\ history[2].guidance = "actionable"
    /\ public_result = history[2]
    /\ consumer_result = IntakeResult(OversizedInput)
    /\ consumer_result.classification = "priced"
    /\ publication = <<6400>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MagneticInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[2] = Result(WrongDigestInput)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 200
    /\ ~IntakeIdentityAdmitted(history[2].input)
    /\ ~ProvenanceMatches(history[2].input)
    /\ IntakeResult(history[2].input).classification = "not-assessed"
    /\ IntakeResult(history[2].input).savings = 0
    /\ public_result = history[2]
    /\ public_result.classification = "priced"
    /\ public_result.savings = 200
    /\ consumer_result = IntakeResult(WrongDigestInput)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.savings = 0
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ LegacyDelta(BoundaryInput) = 200
    /\ public_result = history[1]
    /\ consumer_result = IntakeResult(BoundaryInput)
    /\ publication = <<200>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
