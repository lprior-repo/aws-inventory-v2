---- MODULE AssessmentWcloudwatch04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "unknown",
              "unverified-rate", "wrong-currency", "wrong-unit", "stale-rate",
              "same-day-stale-rate", "future-publication-instant", "wrong-publication",
              "wrong-effective-interval", "wrong-region", "wrong-sku", "unbound-arbitrary-sku",
              "wrong-price-dimension", "wrong-dimension-unit", "future-publication",
              "wrong-service", "wrong-family", "wrong-resource-kind", "unknown-sku"}
ASSUME Scenario \in Scenarios
AssessmentID == "aws-inventory-v2-aiwcloudwatch04"
\* Refinement map: each Calls[call] is one production classify(check, evidence,
\* policy, rate) and savings_recommendations projection. publication abstracts
\* the report::csv::savings::encode_savings_csv output. Identity and provenance
\* Resource and complete offer binding are checked in Rust consumer tests;
\* this model checks arbitrary symbol equality as an offer-index binding, not
\* against a reserved AWS SKU; caller-only arbitrary symbols have a separate
\* negative witness. Service, product family, resource kind, source, date and
\* instant assumptions match executable gates. Publication-before-observation
\* remains explicit. Synthetic values are not an AWS catalog claim.

CheckIDs == {"wcloudwatch04.dormant_dashboard",
             "wcloudwatch04.unused_metric_stream"}
Kinds == {"dashboard", "metric-stream"}
Classifications == {"priced", "below-threshold", "not-assessed",
                    "not-eligible", "unpriced-hygiene"}
Missing == -1
RateDomain == {Missing, 1, 3, 99, 100}
ObservedDate == "observation-date"
ObservedInstant == "observation-instant"

Dashboard(days, protection) ==
    [kind |-> "dashboard", updateDays |-> days, deliveryDays |-> Missing,
     records |-> 0, rate |-> Missing, protection |-> protection]
Stream(days, records, rate, protection) ==
    [     kind |-> "metric-stream", updateDays |-> Missing, deliveryDays |-> days,
     resourceKind |-> "metric-stream",
     records |-> records, rate |-> rate, offerVerified |-> rate # Missing,
     sourceBound |-> rate # Missing,
     offerService |-> IF rate = Missing THEN "unknown" ELSE "AmazonCloudWatch",
     offerFamily |-> IF rate = Missing THEN "unknown" ELSE "Metrics",
     offerRegion |-> IF rate = Missing THEN "unknown" ELSE "resource-region",
     offerSku |-> IF rate = Missing THEN "unknown" ELSE "arbitrary-indexed-symbol",
     requestedSku |-> IF rate = Missing THEN "unknown" ELSE "arbitrary-indexed-symbol",
     rateDimension |-> IF rate = Missing THEN "unknown" ELSE "MetricUpdate",
     rateCurrency |-> IF rate = Missing THEN "unknown" ELSE "USD",
     rateUnit |-> IF rate = Missing THEN "unknown" ELSE "MetricUpdate",
     rateDate |-> IF rate = Missing THEN "unknown" ELSE ObservedDate,
     rateInstant |-> IF rate = Missing THEN "unknown" ELSE ObservedInstant,
     offerPublication |-> IF rate = Missing THEN "unknown" ELSE "observed-publication",
     publicationAvailable |-> rate # Missing,
     offerEffective |-> IF rate = Missing THEN "unknown" ELSE "observation-instant",
     protection |-> protection]

DashInput == [check |-> "wcloudwatch04.dormant_dashboard",
              ev |-> Dashboard(91, "clear"), lookback |-> 90, threshold |-> 100]
DashBoundaryInput == [check |-> "wcloudwatch04.dormant_dashboard",
                      ev |-> Dashboard(90, "clear"), lookback |-> 90, threshold |-> 100]
\* TLC models costs in millions of USD micros. Its rate 3 represents the existing
\* synthetic indexed $0.003 offer converted to 3,000,000 USD micros per thousand
\* updates. 34,000 records therefore cost 102 model units; the witness derives
\* its threshold from that indexed offer and quantity, rather than a new price.
StreamInput == [check |-> "wcloudwatch04.unused_metric_stream",
                ev |-> Stream(8, 1000000, 3, "clear"), lookback |-> 7, threshold |-> 100]
WrongCurrencyInput == [check |-> "wcloudwatch04.unused_metric_stream",
                       ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.rateCurrency = "EUR"],
                       lookback |-> 7, threshold |-> 100]
WrongUnitInput == [check |-> "wcloudwatch04.unused_metric_stream",
                   ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.rateUnit = "Requests"],
                   lookback |-> 7, threshold |-> 100]
StaleRateInput == [check |-> "wcloudwatch04.unused_metric_stream",
                   ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.rateDate = "previous-date"],
                   lookback |-> 7, threshold |-> 100]
SameDayStaleRateInput == [check |-> "wcloudwatch04.unused_metric_stream",
                          ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.rateInstant = "previous-instant"],
                          lookback |-> 7, threshold |-> 100]
FuturePublicationInstantInput == [check |-> "wcloudwatch04.unused_metric_stream",
                                  ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT
                                      !.offerPublication = "future-publication-instant",
                                      !.publicationAvailable = FALSE],
                                  lookback |-> 7, threshold |-> 100]
WrongPublicationInput == [check |-> "wcloudwatch04.unused_metric_stream",
                          ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.offerPublication = "future-publication"],
                          lookback |-> 7, threshold |-> 100]
FuturePublicationInput == [check |-> "wcloudwatch04.unused_metric_stream",
                           ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT
                               !.offerPublication = "next-day-publication"],
                           lookback |-> 7, threshold |-> 100]
WrongEffectiveIntervalInput == [check |-> "wcloudwatch04.unused_metric_stream",
                                ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.offerEffective = "previous-effective-interval"],
                                lookback |-> 7, threshold |-> 100]
StreamBoundaryInput == [check |-> "wcloudwatch04.unused_metric_stream",
                        ev |-> Stream(7, 1000000, 3, "clear"), lookback |-> 7, threshold |-> 100]
InvalidThresholdInput == [check |-> "wcloudwatch04.unused_metric_stream",
                          ev |-> Stream(7, 0, 3, "clear"), lookback |-> 7, threshold |-> 0]
StreamEqualInput == [check |-> "wcloudwatch04.unused_metric_stream",
                     ev |-> Stream(8, 34000, 3, "clear"), lookback |-> 7, threshold |-> 102]
StreamBelowInput == [check |-> "wcloudwatch04.unused_metric_stream",
                     ev |-> Stream(8, 33000, 3, "clear"), lookback |-> 7, threshold |-> 102]
StreamAboveInput == [check |-> "wcloudwatch04.unused_metric_stream",
                     ev |-> Stream(8, 35000, 3, "clear"), lookback |-> 7, threshold |-> 102]
UnboundArbitrarySkuInput == [check |-> "wcloudwatch04.unused_metric_stream",
                             ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT
                                 !.offerVerified = FALSE,
                                 !.offerSku = "arbitrary-unbound-symbol",
                                 !.requestedSku = "arbitrary-unbound-symbol"],
                             lookback |-> 7, threshold |-> 100]
UnknownOfferSkuInput == [check |-> "wcloudwatch04.unused_metric_stream",
                         ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT
                             !.offerSku = "unknown"],
                         lookback |-> 7, threshold |-> 100]
UnboundSourceInput == [check |-> "wcloudwatch04.unused_metric_stream",
                       ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.sourceBound = FALSE],
                       lookback |-> 7, threshold |-> 100]
NoRateInput == [check |-> "wcloudwatch04.unused_metric_stream",
                ev |-> Stream(8, 1000000, Missing, "clear"), lookback |-> 7, threshold |-> 100]
UnverifiedRateInput == [check |-> "wcloudwatch04.unused_metric_stream",
                       ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.offerVerified = FALSE],
                       lookback |-> 7, threshold |-> 100]
WrongRegionInput == [check |-> "wcloudwatch04.unused_metric_stream",
                     ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.offerRegion = "different-region"],
                     lookback |-> 7, threshold |-> 100]
WrongSkuInput == [check |-> "wcloudwatch04.unused_metric_stream",
                  ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT
                      !.requestedSku = "unbound-caller-sku"],
                  lookback |-> 7, threshold |-> 100]
WrongServiceInput == [check |-> "wcloudwatch04.unused_metric_stream",
                      ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT
                          !.offerService = "OtherService"],
                      lookback |-> 7, threshold |-> 100]
WrongFamilyInput == [check |-> "wcloudwatch04.unused_metric_stream",
                     ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT
                         !.offerFamily = "OtherFamily"],
                     lookback |-> 7, threshold |-> 100]
WrongResourceKindInput == [check |-> "wcloudwatch04.unused_metric_stream",
                           ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT
                               !.resourceKind = "dashboard"],
                           lookback |-> 7, threshold |-> 100]
WrongPriceDimensionInput == [check |-> "wcloudwatch04.unused_metric_stream",
                             ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT !.rateDimension = "Requests"],
                             lookback |-> 7, threshold |-> 100]
WrongDimensionUnitInput == [check |-> "wcloudwatch04.unused_metric_stream",
                            ev |-> [Stream(8, 1000000, 3, "clear") EXCEPT
                                !.rateUnit = "MetricStream"],
                            lookback |-> 7, threshold |-> 100]
NoObservationInput == [check |-> "wcloudwatch04.unused_metric_stream",
                       ev |-> Stream(Missing, 1000000, 3, "clear"), lookback |-> 7, threshold |-> 100]
NoProtectionInput == [check |-> "wcloudwatch04.unused_metric_stream",
                      ev |-> Stream(8, 1000000, 3, "unknown"), lookback |-> 7, threshold |-> 100]
MissingRecordsInput == [check |-> "wcloudwatch04.unused_metric_stream",
                        ev |-> Stream(8, Missing, 3, "clear"), lookback |-> 7, threshold |-> 100]
ProtectedDashInput == [check |-> "wcloudwatch04.dormant_dashboard",
                       ev |-> Dashboard(91, "protected"), lookback |-> 90, threshold |-> 100]
ProtectedStreamInput == [check |-> "wcloudwatch04.unused_metric_stream",
                         ev |-> Stream(8, 1000000, 3, "protected"), lookback |-> 7, threshold |-> 100]
ActiveStreamInput == [check |-> "wcloudwatch04.unused_metric_stream",
                      ev |-> Stream(7, 1000000, 3, "clear"), lookback |-> 7, threshold |-> 100]
WrongKindInput == [check |-> "wcloudwatch04.dormant_dashboard",
                   ev |-> Stream(30, 1000000, 3, "clear"), lookback |-> 90, threshold |-> 100]
AllInputs == {DashInput, DashBoundaryInput, StreamInput, StreamBoundaryInput,
              StreamEqualInput, StreamBelowInput, StreamAboveInput,
              UnboundArbitrarySkuInput, UnknownOfferSkuInput, UnboundSourceInput,
              NoRateInput, UnverifiedRateInput,
              WrongCurrencyInput, WrongUnitInput, StaleRateInput, SameDayStaleRateInput,
              FuturePublicationInstantInput, WrongPublicationInput,
              WrongServiceInput, WrongFamilyInput, WrongResourceKindInput,
              WrongEffectiveIntervalInput, WrongRegionInput, WrongSkuInput,
              WrongPriceDimensionInput, WrongDimensionUnitInput, FuturePublicationInput,
              NoObservationInput, NoProtectionInput, MissingRecordsInput, ProtectedDashInput,
              ProtectedStreamInput, ActiveStreamInput, WrongKindInput}

ExpectedKind(input) ==
    IF input.check = "wcloudwatch04.dormant_dashboard"
    THEN "dashboard" ELSE "metric-stream"
Observed(input) ==
    IF input.check = "wcloudwatch04.dormant_dashboard"
    THEN input.ev.updateDays >= 0 ELSE input.ev.deliveryDays >= 0
StrictlyDormant(input) ==
    IF input.check = "wcloudwatch04.dormant_dashboard"
    THEN input.ev.updateDays > input.lookback
    ELSE input.ev.deliveryDays > input.lookback
Cost(input) ==
    ((input.ev.records \div 1000)
       + (IF input.ev.records % 1000 > 0 THEN 1 ELSE 0)) * input.ev.rate

Classify(input) ==
    IF input.ev.kind # ExpectedKind(input) THEN "not-eligible"
    ELSE IF input.ev.protection = "protected" THEN "not-eligible"
    ELSE IF input.ev.protection = "unknown" THEN "not-assessed"
    ELSE IF ~Observed(input) THEN "not-assessed"
    ELSE IF input.lookback <= 0 THEN "not-assessed"
    ELSE IF input.check = "wcloudwatch04.unused_metric_stream" /\ input.threshold <= 0 THEN "not-assessed"
    ELSE IF ~StrictlyDormant(input) THEN "not-eligible"
    ELSE IF input.check = "wcloudwatch04.dormant_dashboard" THEN "unpriced-hygiene"
    ELSE IF input.ev.records = Missing THEN "not-assessed"
    ELSE IF input.ev.records < 0 THEN "not-assessed"
    ELSE IF input.ev.rate = Missing THEN "not-assessed"
    ELSE IF ~input.ev.offerVerified THEN "not-assessed"
    ELSE IF ~input.ev.sourceBound THEN "not-assessed"
    ELSE IF input.ev.resourceKind # "metric-stream" THEN "not-assessed"
    ELSE IF input.ev.offerService # "AmazonCloudWatch" THEN "not-assessed"
    ELSE IF input.ev.offerFamily # "Metrics" THEN "not-assessed"
    ELSE IF input.ev.offerRegion # "resource-region" THEN "not-assessed"
    ELSE IF input.ev.offerSku = "unknown" THEN "not-assessed"
    ELSE IF input.ev.requestedSku # input.ev.offerSku THEN "not-assessed"
    ELSE IF input.ev.rateDimension # "MetricUpdate" THEN "not-assessed"
    ELSE IF input.ev.rateCurrency # "USD" THEN "not-assessed"
    ELSE IF input.ev.rateUnit # "MetricUpdate" THEN "not-assessed"
    ELSE IF input.ev.rateDate # ObservedDate THEN "not-assessed"
    ELSE IF input.ev.rateInstant # ObservedInstant THEN "not-assessed"
    ELSE IF ~input.ev.publicationAvailable THEN "not-assessed"
    ELSE IF input.ev.offerPublication # "observed-publication" THEN "not-assessed"
    ELSE IF input.ev.offerEffective # "observation-instant" THEN "not-assessed"
    ELSE IF input.ev.rate < 0 THEN "not-assessed"
    ELSE IF Cost(input) > 0 /\ Cost(input) >= input.threshold THEN "priced"
    ELSE "below-threshold"

Savings(input) == IF Classify(input) = "priced" THEN Cost(input) ELSE 0
Result(input) == [classification |-> Classify(input), savings |-> Savings(input)]
NoResult == [classification |-> "not-eligible", savings |-> 0]

Calls ==
    CASE Scenario = "happy" -> <<StreamInput, StreamInput>>
      [] Scenario = "failure" -> <<StreamInput, UnverifiedRateInput>>
      [] Scenario = "edge" -> <<StreamEqualInput, StreamBelowInput>>
      [] Scenario = "recovery" -> <<StreamInput, ActiveStreamInput, StreamInput>>
      [] Scenario = "unknown" -> <<MissingRecordsInput>>
      [] Scenario = "unverified-rate" -> <<UnverifiedRateInput>>
      [] Scenario = "wrong-currency" -> <<WrongCurrencyInput>>
      [] Scenario = "wrong-unit" -> <<WrongUnitInput>>
      [] Scenario = "stale-rate" -> <<StaleRateInput>>
      [] Scenario = "wrong-region" -> <<WrongRegionInput>>
      [] Scenario = "wrong-sku" -> <<WrongSkuInput>>
      [] Scenario = "wrong-service" -> <<WrongServiceInput>>
      [] Scenario = "wrong-family" -> <<WrongFamilyInput>>
      [] Scenario = "wrong-resource-kind" -> <<WrongResourceKindInput>>
      [] Scenario = "unknown-sku" -> <<UnknownOfferSkuInput>>
      [] Scenario = "unbound-arbitrary-sku" -> <<UnboundArbitrarySkuInput>>
      [] Scenario = "unbound-source" -> <<UnboundSourceInput>>
      [] Scenario = "same-day-stale-rate" -> <<SameDayStaleRateInput>>
      [] Scenario = "future-publication-instant" -> <<FuturePublicationInstantInput>>
      [] Scenario = "wrong-publication" -> <<WrongPublicationInput>>
      [] Scenario = "wrong-effective-interval" -> <<WrongEffectiveIntervalInput>>
      [] Scenario = "wrong-price-dimension" -> <<WrongPriceDimensionInput>>
      [] Scenario = "wrong-dimension-unit" -> <<WrongDimensionUnitInput>>
      [] Scenario = "future-publication" -> <<FuturePublicationInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

VARIABLES phase, call, publicResult, consumerResult, history, publication
vars == <<phase, call, publicResult, consumerResult, history, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ publicResult = NoResult
    /\ consumerResult = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ publicResult' = result
          /\ consumerResult' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>> ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ publicResult \in ResultDomain
    /\ consumerResult \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<102>>, <<105>>, <<3000>>, <<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in CheckIDs
         /\ input.ev.kind \in Kinds
         /\ input.ev.protection \in {"clear", "protected", "unknown"}
         /\ input.ev.records = Missing \/ input.ev.records >= 0
         /\ input.ev.rate = Missing \/ input.ev.rate >= 0
         /\ (input.ev.kind = "dashboard" \/ input.ev.offerVerified \in BOOLEAN)
         /\ (input.ev.kind = "dashboard" \/ input.ev.sourceBound \in BOOLEAN)
         /\ (input.ev.kind = "dashboard" \/ input.ev.resourceKind \in STRING)
         /\ (input.ev.kind = "dashboard" \/ input.ev.offerService \in STRING)
         /\ (input.ev.kind = "dashboard" \/ input.ev.offerFamily \in STRING)
         /\ (input.ev.kind = "dashboard" \/ input.ev.offerSku \in STRING)
         /\ (input.ev.kind = "dashboard" \/ input.ev.requestedSku \in STRING)
         /\ (input.ev.kind = "dashboard" \/ input.ev.publicationAvailable \in BOOLEAN)
         /\ input.lookback \in {7, 90}
         /\ input.threshold \in {0, 100, 102}
    /\ RateDomain = {Missing, 1, 3, 99, 100}

EligibilityIsolatesCheck ==
    /\ Classify(DashInput) = "unpriced-hygiene"
    /\ Classify(StreamInput) = "priced"
    /\ Classify(WrongKindInput) = "not-eligible"
    /\ Classify(ProtectedDashInput) = "not-eligible"
    /\ Classify(ProtectedStreamInput) = "not-eligible"
    /\ Classify(NoProtectionInput) = "not-assessed"

ThresholdEitherSide ==
    /\ Cost(StreamEqualInput) = 102
    /\ Classify(StreamEqualInput) = "priced"
    /\ Savings(StreamEqualInput) = 102
    /\ Cost(StreamBelowInput) = 99
    /\ Classify(StreamBelowInput) = "below-threshold"
    /\ Cost(StreamAboveInput) = 105
    /\ Classify(StreamAboveInput) = "priced"
    /\ (Classify(StreamBoundaryInput) = "not-eligible")

NotAssessedHasNoSavings ==
    /\ Classify(NoRateInput) = "not-assessed"
    /\ Classify(UnverifiedRateInput) = "not-assessed"
    /\ Classify(WrongCurrencyInput) = "not-assessed"
    /\ Classify(WrongUnitInput) = "not-assessed"
    /\ Classify(StaleRateInput) = "not-assessed"
    /\ Classify(SameDayStaleRateInput) = "not-assessed"
    /\ Classify(FuturePublicationInstantInput) = "not-assessed"
    /\ Classify(WrongPublicationInput) = "not-assessed"
    /\ Classify(WrongEffectiveIntervalInput) = "not-assessed"
    /\ Classify(FuturePublicationInput) = "not-assessed"
    /\ Classify(WrongDimensionUnitInput) = "not-assessed"
    /\ Savings(FuturePublicationInput) = 0
    /\ Classify(WrongRegionInput) = "not-assessed"
    /\ Classify(WrongSkuInput) = "not-assessed"
    /\ Classify(UnboundArbitrarySkuInput) = "not-assessed"
    /\ Classify(UnknownOfferSkuInput) = "not-assessed"
    /\ Classify(UnboundSourceInput) = "not-assessed"
    /\ Classify(WrongServiceInput) = "not-assessed"
    /\ Classify(WrongFamilyInput) = "not-assessed"
    /\ Classify(WrongResourceKindInput) = "not-assessed"
    /\ Classify(WrongPriceDimensionInput) = "not-assessed"
    /\ Classify(WrongDimensionUnitInput) = "not-assessed"
    /\ Classify(NoObservationInput) = "not-assessed"
    /\ Classify(NoProtectionInput) = "not-assessed"
    /\ Classify(MissingRecordsInput) = "not-assessed"
    /\ Classify(InvalidThresholdInput) = "not-assessed"
    /\ Savings(InvalidThresholdInput) = 0
    /\ Classify(StreamBelowInput) = "below-threshold"
    /\ Classify(DashInput) = "unpriced-hygiene"
    /\ Savings(NoRateInput) = 0
    /\ Savings(UnverifiedRateInput) = 0
    /\ Savings(UnknownOfferSkuInput) = 0
    /\ Savings(WrongCurrencyInput) = 0
    /\ Savings(WrongUnitInput) = 0
    /\ Savings(StaleRateInput) = 0
    /\ Savings(SameDayStaleRateInput) = 0
    /\ Savings(FuturePublicationInstantInput) = 0
    /\ Savings(WrongRegionInput) = 0
    /\ Savings(WrongSkuInput) = 0
    /\ Savings(WrongPriceDimensionInput) = 0
    /\ Savings(WrongDimensionUnitInput) = 0
    /\ Savings(FuturePublicationInput) = 0
    /\ Savings(WrongPublicationInput) = 0
    /\ Savings(WrongEffectiveIntervalInput) = 0
    /\ Savings(NoObservationInput) = 0
    /\ Savings(NoProtectionInput) = 0
    /\ Savings(MissingRecordsInput) = 0

HygieneIsUnpriced ==
    /\ Classify(DashInput) = "unpriced-hygiene"
    /\ Savings(DashInput) = 0
    /\ Classify(DashBoundaryInput) = "not-eligible"

PricedSavingsEqualsCost ==
    \A input \in AllInputs :
        Classify(input) = "priced" => Savings(input) = Cost(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => publicResult = NoResult)
    /\ (Len(history) > 0 => publicResult = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumerResult = publicResult
    /\ (Len(history) > 0 => consumerResult = history[Len(history)])

NoUnverifiedPublication ==
    /\ (publicResult.classification \in {"not-assessed", "not-eligible", "unpriced-hygiene", "below-threshold"}
        => publication = <<>>)
    /\ (publicResult.classification = "priced" => publication = <<publicResult.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(StreamInput)
    /\ history[2] = Result(StreamInput)
    /\ history[1] = history[2]
    /\ history[2].classification = "priced"
    /\ history[2].savings = 3000
    /\ publicResult = history[2]
    /\ consumerResult = history[2]
    /\ publication = <<3000>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(StreamInput)
    /\ history[2] = Result(UnverifiedRateInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ publicResult = history[2]
    /\ consumerResult = history[2]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(StreamEqualInput)
    /\ history[2] = Result(StreamBelowInput)
    /\ history[1].classification = "priced"
    /\ history[2].classification = "below-threshold"
    /\ history[1].savings = 100
    /\ history[2].savings = 0
    /\ publicResult = history[2]
    /\ consumerResult = history[2]
    /\ publication = <<>>

MissingRecordsWitness ==
    /\ Scenario = "unknown"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1] = Result(MissingRecordsInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ publicResult = history[1]
    /\ consumerResult = history[1]
    /\ publication = <<>>

RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(StreamInput)
    /\ history[2] = Result(ActiveStreamInput)
    /\ history[3] = Result(StreamInput)
    /\ history[1].classification = "priced"
    /\ history[2].classification = "not-eligible"
    /\ history[3].classification = "priced"
    /\ publicResult = history[3]
    /\ consumerResult = history[3]
    /\ publication = <<3000>>

RecoveryActiveNoSavingsWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 3
    /\ Len(history) = 2
    /\ history[2] = Result(ActiveStreamInput)
    /\ history[2].classification = "not-eligible"
    /\ history[2].savings = 0
    /\ publicResult = history[2]
    /\ consumerResult = history[2]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedRecoveryActiveNoSavings == ~RecoveryActiveNoSavingsWitness

NotReachedMissingRecords == ~MissingRecordsWitness

SingleUnpricedWitness(scenario, input) ==
    /\ Scenario = scenario
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(input)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ publicResult = history[1]
    /\ consumerResult = history[1]
    /\ publication = <<>>

UnverifiedRateWitness == SingleUnpricedWitness("unverified-rate", UnverifiedRateInput)
WrongCurrencyWitness == SingleUnpricedWitness("wrong-currency", WrongCurrencyInput)
WrongUnitWitness == SingleUnpricedWitness("wrong-unit", WrongUnitInput)
StaleRateWitness == SingleUnpricedWitness("stale-rate", StaleRateInput)
WrongRegionWitness == SingleUnpricedWitness("wrong-region", WrongRegionInput)
WrongSkuWitness == SingleUnpricedWitness("wrong-sku", WrongSkuInput)
UnboundArbitrarySkuWitness == SingleUnpricedWitness("unbound-arbitrary-sku", UnboundArbitrarySkuInput)
UnknownOfferSkuWitness == SingleUnpricedWitness("unknown-sku", UnknownOfferSkuInput)
UnboundSourceWitness == SingleUnpricedWitness("unbound-source", UnboundSourceInput)
WrongServiceWitness == SingleUnpricedWitness("wrong-service", WrongServiceInput)
WrongFamilyWitness == SingleUnpricedWitness("wrong-family", WrongFamilyInput)
WrongResourceKindWitness == SingleUnpricedWitness("wrong-resource-kind", WrongResourceKindInput)
WrongPriceDimensionWitness == SingleUnpricedWitness("wrong-price-dimension", WrongPriceDimensionInput)
WrongDimensionUnitWitness == SingleUnpricedWitness("wrong-dimension-unit", WrongDimensionUnitInput)
SameDayStaleRateWitness == SingleUnpricedWitness("same-day-stale-rate", SameDayStaleRateInput)
FuturePublicationInstantWitness == SingleUnpricedWitness("future-publication-instant", FuturePublicationInstantInput)
WrongPublicationWitness == SingleUnpricedWitness("wrong-publication", WrongPublicationInput)
WrongEffectiveIntervalWitness == SingleUnpricedWitness("wrong-effective-interval", WrongEffectiveIntervalInput)
FuturePublicationWitness == SingleUnpricedWitness("future-publication", FuturePublicationInput)

NotReachedUnverifiedRate == ~UnverifiedRateWitness
NotReachedWrongCurrency == ~WrongCurrencyWitness
NotReachedWrongUnit == ~WrongUnitWitness
NotReachedStaleRate == ~StaleRateWitness
NotReachedWrongRegion == ~WrongRegionWitness
NotReachedWrongSku == ~WrongSkuWitness
NotReachedUnboundArbitrarySku == ~UnboundArbitrarySkuWitness
NotReachedUnknownOfferSku == ~UnknownOfferSkuWitness
NotReachedUnboundSource == ~UnboundSourceWitness
NotReachedWrongService == ~WrongServiceWitness
NotReachedWrongFamily == ~WrongFamilyWitness
NotReachedWrongResourceKind == ~WrongResourceKindWitness
NotReachedWrongPriceDimension == ~WrongPriceDimensionWitness
NotReachedWrongDimensionUnit == ~WrongDimensionUnitWitness
NotReachedSameDayStaleRate == ~SameDayStaleRateWitness
NotReachedFuturePublicationInstant == ~FuturePublicationInstantWitness
NotReachedWrongPublication == ~WrongPublicationWitness
NotReachedWrongEffectiveInterval == ~WrongEffectiveIntervalWitness
NotReachedFuturePublication == ~FuturePublicationWitness
====
