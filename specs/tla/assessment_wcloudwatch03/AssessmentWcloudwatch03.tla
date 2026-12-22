---- MODULE AssessmentWcloudwatch03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "subjects"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcloudwatch03"
ConsumerID == "aws-inventory-v2-aitssavings"

Checks == {"unused-custom-metrics", "orphaned-paid-alarms"}
ResourceKinds == {"custom-metric", "alarm"}
NamespaceClasses == {"custom", "aws"}
AlarmKinds == {"standard", "high-resolution", "composite"}
MissingValue == -1
MissingRateReason == "missing-rate"
CurrencyAbsentReason == "currency-absent"
UnsupportedBillingPeriodReason == "unsupported-billing-period"

MetricsLookback == 30
AlarmsLookback == 14
MinRetentionDays == 15
MaxBillableUnits == 100000
MetricsGate == 10000
AlarmsGate == 10000
MaxLookback == 60
MaxCount == 100
ModeledSavings == {0, 10000, 30000, 10000000, 30000000, 80000000, 100000000}
ModeledRates == {10000, 2000000, 10000000}

Metric(count, points, refs, lookback, rate, protection, retention) ==
    [kind |-> "custom-metric", ns |-> "custom", count |-> count,
     points |-> points, refs |-> refs, akind |-> "standard",
     metric_present |-> 0, orphaned |-> 0, lookback |-> lookback,
     rate |-> rate, currency |-> "USD", unit |-> "Metrics",
     service |-> "AmazonCloudWatch", term |-> "OnDemand",
     region |-> "us-east-1", source |-> "sha256:catalog-v1",
     sku |-> "cloudwatch-metrics", dimension |-> "metrics",
     rate_alarm_kind |-> "none",
     catalog_date |-> 20261220,
     effective_date |-> 20261220, resolved_on |-> 20261220,
     protection |-> protection, retention |-> retention,
     rate_failure |-> "none"]
Alarm(kind, present, count, refs, lookback, rate, protection) ==
    [kind |-> "alarm", ns |-> "custom", count |-> 0,
     points |-> 0, refs |-> refs, akind |-> kind,
     metric_present |-> present, orphaned |-> count, lookback |-> lookback,
     rate |-> rate, currency |-> "USD", unit |-> "Alarms",
     service |-> "AmazonCloudWatch", term |-> "OnDemand",
     region |-> "us-east-1", source |-> "sha256:catalog-v1",
     sku |-> "cloudwatch-alarms", dimension |-> "alarms",
     rate_alarm_kind |-> kind,
     catalog_date |-> 20261220,
     effective_date |-> 20261220, resolved_on |-> 20261220,
     protection |-> protection, retention |-> 0,
     rate_failure |-> "none"]

Input(check, ev) == [check |-> check, ev |-> ev, billing_period |-> "monthly",
                     subject |-> IF check = "unused-custom-metrics"
                                 THEN "metric-a" ELSE "alarm-a",
                     subject_region |-> "us-east-1", observed_date |-> 20261220]

MetricPricedInput == Input("unused-custom-metrics",
    Metric(40, 0, 0, 30, 2000000, 0, 1))
AlarmPricedInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 3, 0, 14, 10000000, 0))

AlarmAnnualProjectionInput == [AlarmPricedInput EXCEPT !.billing_period = "annual"]
AlarmWrongTierInput == [Input("orphaned-paid-alarms",
    Alarm("high-resolution", 0, 3, 0, 14, 10000000, 0)) EXCEPT
        !.ev = [@ EXCEPT !.rate_alarm_kind = "standard"]]
MetricNoRateInput == [Input("unused-custom-metrics",
    Metric(40, 0, 0, 30, MissingValue, 0, 1)) EXCEPT !.ev.rate_failure = MissingRateReason]
MetricExcludedInput == Input("unused-custom-metrics",
    Metric(40, 0, 0, 30, 2000000, 1, 1))
MetricRecoveryInput == Input("unused-custom-metrics",
    Metric(50, 0, 0, 30, 2000000, 0, 1))
MetricSiblingPricedInput == [MetricPricedInput EXCEPT !.subject = "metric-b"]
AlarmNoRateInput == [Input("orphaned-paid-alarms",
    Alarm("standard", 0, 3, 0, 14, MissingValue, 0)) EXCEPT !.ev.rate_failure = CurrencyAbsentReason]
AlarmRecoveryInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 1, 0, 14, 10000000, 0))
AlarmExcludedInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 3, 0, 14, 10000000, 1))
MetricWrongUnitInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.unit = "Alarms"])
MetricWrongCurrencyInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.currency = "EUR"])
MetricWrongRegionInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.region = "eu-west-1"])
MetricWrongObservationRegionInput == [MetricPricedInput EXCEPT !.subject_region = "eu-west-1"]
MetricWrongObservationDateInput == [MetricPricedInput EXCEPT !.observed_date = 20261221]
AlarmWrongObservationRegionInput == [AlarmPricedInput EXCEPT !.subject_region = "eu-west-1"]
AlarmWrongObservationDateInput == [AlarmPricedInput EXCEPT !.observed_date = 20261221]
MetricMissingObservationRegionInput == [MetricPricedInput EXCEPT !.subject_region = ""]
MetricMissingObservationDateInput == [MetricPricedInput EXCEPT !.observed_date = MissingValue]
AlarmMissingObservationRegionInput == [AlarmPricedInput EXCEPT !.subject_region = ""]
AlarmMissingObservationDateInput == [AlarmPricedInput EXCEPT !.observed_date = MissingValue]
MetricEuWestPricedInput == [MetricPricedInput EXCEPT
    !.subject_region = "eu-west-1", !.ev.region = "eu-west-1"]
MetricUndatedQuoteInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.catalog_date = 20250101,
        !.effective_date = 20260101])
MetricUnknownSkuInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.sku = ""])
MetricUnknownDimensionInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.dimension = ""])
MetricWrongSkuInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.sku = "unrelated-sku"])
MetricWrongDimensionInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.dimension = "unrelated-dimension"])
MetricWrongServiceInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.service = "AmazonEC2"])
MetricStaleEvaluationInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.resolved_on = 20261219])
MetricExpiredQuoteInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.effective_date = 20261221])
 MetricFutureCatalogInput == Input("unused-custom-metrics",
     [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.catalog_date = 20261221])
MetricWrongSourceInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.source = "sha256:other-catalog"])
MetricMissingSourceInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.source = ""])
MetricImpossibleDateInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.resolved_on = 20250229])
MetricWrongTermInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 30, 2000000, 0, 1) EXCEPT !.term = "Reserved"])
MetricBoundaryInput == Input("unused-custom-metrics",
    Metric(1, 0, 0, 30, 10000, 0, 1))
MetricBelowBoundaryInput == Input("unused-custom-metrics",
    Metric(0, 0, 0, 30, 10000, 0, 1))
AlarmZeroCountInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 0, 0, 14, 10000000, 0))
AlarmBoundaryInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 1, 0, 14, 10000, 0))

AllInputs == {MetricPricedInput, MetricSiblingPricedInput, AlarmPricedInput, MetricNoRateInput,
               MetricRecoveryInput, MetricExcludedInput, AlarmNoRateInput,
               AlarmRecoveryInput, AlarmExcludedInput, MetricBoundaryInput, MetricBelowBoundaryInput,
               AlarmBoundaryInput, AlarmZeroCountInput, MetricWrongUnitInput,
               MetricWrongCurrencyInput, MetricWrongRegionInput,
               MetricWrongObservationRegionInput, MetricWrongObservationDateInput,
               AlarmWrongObservationRegionInput, AlarmWrongObservationDateInput,
               MetricMissingObservationRegionInput, MetricMissingObservationDateInput,
               AlarmMissingObservationRegionInput, AlarmMissingObservationDateInput,
               MetricEuWestPricedInput,
               MetricUndatedQuoteInput, MetricUnknownSkuInput, MetricUnknownDimensionInput,
               MetricWrongSkuInput, MetricWrongDimensionInput, MetricMissingSourceInput,
               MetricWrongServiceInput, MetricStaleEvaluationInput,
               MetricExpiredQuoteInput, MetricFutureCatalogInput,
               MetricWrongSourceInput, MetricImpossibleDateInput,
               MetricWrongTermInput, AlarmAnnualProjectionInput,
               AlarmWrongTierInput}

MonthlyCost(input) ==
    IF input.check = "unused-custom-metrics"
    THEN input.ev.count * input.ev.rate
    ELSE input.ev.orphaned * input.ev.rate

ExclusionOf(input) ==
    IF input.ev.protection = 1
    THEN "protection"
    ELSE IF input.check = "unused-custom-metrics"
         /\ input.ev.retention >= MinRetentionDays
    THEN "retention"
    ELSE "none"

SignalHolds(input) ==
    IF input.check = "unused-custom-metrics"
    THEN input.ev.points = 0 /\ input.ev.refs = 0
    ELSE input.ev.metric_present = 0 /\ input.ev.refs = 0

LookbackOk(input) ==
    IF input.check = "unused-custom-metrics"
    THEN input.ev.lookback >= MetricsLookback
    ELSE input.ev.lookback >= AlarmsLookback

CalendarDateValid(date) ==
    LET year == date \div 10000
        month == (date \div 100) % 100
        day == date % 100
        leap == year % 400 = 0 \/ (year % 4 = 0 /\ year % 100 # 0)
        maxDay == IF month \in {1, 3, 5, 7, 8, 10, 12} THEN 31
                  ELSE IF month \in {4, 6, 9, 11} THEN 30
                  ELSE IF month = 2 THEN IF leap THEN 29 ELSE 28
                  ELSE 0
    IN year >= 1970 /\ day >= 1 /\ day <= maxDay

SkuFor(input) == IF input.check = "unused-custom-metrics"
    THEN "cloudwatch-metrics" ELSE "cloudwatch-alarms"
DimensionFor(input) == IF input.check = "unused-custom-metrics"
    THEN "metrics" ELSE "alarms"
UnitFor(input) == IF input.check = "unused-custom-metrics"
    THEN "Metrics" ELSE "Alarms"

RateAuthorized(input) ==
    input.ev.rate # MissingValue
      /\ input.ev.currency = "USD"
      /\ input.ev.unit = (UnitFor(input))
      /\ (input.check = "unused-custom-metrics" => input.ev.rate_alarm_kind = "none")
      /\ (input.check = "orphaned-paid-alarms" =>
            input.ev.rate_alarm_kind = input.ev.akind
                /\ input.ev.rate_alarm_kind \in {"standard", "high-resolution"})
      /\ input.ev.service = "AmazonCloudWatch"
      /\ input.ev.term = "OnDemand"
      /\ input.ev.region = input.subject_region
      /\ input.ev.sku = SkuFor(input)
      /\ input.ev.dimension = DimensionFor(input)
      /\ input.ev.source = "sha256:catalog-v1"
      /\ CalendarDateValid(input.ev.effective_date)
      /\ CalendarDateValid(input.ev.catalog_date)
      /\ CalendarDateValid(input.ev.resolved_on)
      /\ input.ev.effective_date <= input.ev.resolved_on
      /\ input.ev.catalog_date <= input.ev.resolved_on
      /\ input.ev.resolved_on = input.observed_date
RatesPresent(input) == RateAuthorized(input)

CountInRange(input) ==
    IF input.check = "unused-custom-metrics"
    THEN input.ev.count >= 0 /\ input.ev.count <= MaxBillableUnits
    ELSE input.ev.orphaned >= 0 /\ input.ev.orphaned <= MaxBillableUnits

NonZeroQuantity(input) ==
    IF input.check = "unused-custom-metrics"
    THEN input.ev.count > 0
    ELSE input.ev.orphaned > 0

Classify(input) ==
    IF ExclusionOf(input) = "protection"
    THEN "excluded"
    ELSE IF ExclusionOf(input) = "retention"
    THEN "excluded"
    ELSE IF ~SignalHolds(input)
    THEN "not-eligible"
    ELSE IF ~CountInRange(input)
    THEN "not-assessed"
    ELSE IF ~NonZeroQuantity(input)
    THEN "not-eligible"
    ELSE IF ~LookbackOk(input)
    THEN "not-assessed"
    ELSE IF ~RatesPresent(input)
    THEN "not-assessed"
    ELSE IF MonthlyCost(input) >=
            (IF input.check = "unused-custom-metrics"
             THEN MetricsGate ELSE AlarmsGate)
    THEN "priced"
    ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN MonthlyCost(input) ELSE 0

RuleFor(input) == IF input.check = "unused-custom-metrics"
    THEN "wcloudwatch03.unused_custom_metrics"
    ELSE "wcloudwatch03.orphaned_paid_alarms"

ConsumerPack(input) ==
    LET classification == Classify(input)
        reason == IF RatesPresent(input) THEN "none"
                 ELSE IF input.ev.rate_failure = CurrencyAbsentReason
                      THEN CurrencyAbsentReason ELSE MissingRateReason
        findings == IF classification = "priced"
                    THEN {[check_id |-> RuleFor(input), subject |-> input.subject,
                            monthly_savings |-> MonthlyCost(input)]}
                    ELSE {}
    IN IF input.billing_period # "monthly"
       THEN [status |-> "rejected", reason |-> UnsupportedBillingPeriodReason, findings |-> {}]
       ELSE IF classification = "not-assessed"
            THEN [status |-> "rejected", reason |-> reason, findings |-> {}]
            ELSE [status |-> "published", reason |-> "none", findings |-> findings]

ConsumerDomain == {ConsumerPack(input) : input \in AllInputs}

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     reason |-> IF RatesPresent(input) THEN "none"
               ELSE IF input.ev.rate_failure = CurrencyAbsentReason
                    THEN CurrencyAbsentReason ELSE MissingRateReason,
     check |-> input.check,
     subject |-> input.subject,
     billing_period |-> input.billing_period,
     input |-> input]

EmptyResult ==
    [classification |-> "none", savings |-> 0, reason |-> "none",
     check |-> "", subject |-> "", billing_period |-> "monthly",
     input |-> MetricExcludedInput]
EmptyConsumerResult == ConsumerPack(MetricExcludedInput)
CsvPublishable(result) ==
    result.classification = "priced" /\ result.billing_period = "monthly"

Calls ==
    CASE Scenario = "happy" -> <<MetricPricedInput, AlarmPricedInput>>
      [] Scenario = "failure" -> <<MetricPricedInput, MetricNoRateInput,
                                    MetricRecoveryInput, MetricExcludedInput,
                                    MetricRecoveryInput, AlarmPricedInput, AlarmNoRateInput,
                                    AlarmRecoveryInput, AlarmExcludedInput, AlarmRecoveryInput>>
      [] Scenario = "edge" -> <<MetricBoundaryInput, MetricBelowBoundaryInput>>
      [] Scenario = "subjects" -> <<MetricPricedInput, MetricSiblingPricedInput,
                                     MetricNoRateInput, MetricPricedInput>>
CallLimit == Len(Calls)
ResultDomain == {Result(i) : i \in AllInputs}
CurrentResultDomain == ResultDomain \cup {EmptyResult}
CurrentConsumerDomain == ConsumerDomain \cup {EmptyConsumerResult}

ResourceKeys == {<<"unused-custom-metrics", "metric-a">>,
                 <<"unused-custom-metrics", "metric-b">>,
                 <<"orphaned-paid-alarms", "alarm-a">>}
ResultKey(result) == <<result.check, result.subject>>

VARIABLES phase, call, public_result, consumer_result, history, publication,
          active_savings, current_results, savings_history
vars == <<phase, call, public_result, consumer_result, history, publication,
          active_savings, current_results, savings_history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = EmptyResult
    /\ consumer_result = EmptyConsumerResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ active_savings = [key \in ResourceKeys |-> 0]
    /\ current_results = [key \in ResourceKeys |-> EmptyResult]
    /\ savings_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
            nextSavings == [active_savings EXCEPT
                ![ResultKey(result)] = IF result.classification = "priced"
                    THEN result.savings ELSE 0]
       IN /\ public_result' = result
          /\ consumer_result' = ConsumerPack(Calls[call])
          /\ history' = Append(history, result)
          /\ active_savings' = nextSavings
          /\ savings_history' = Append(savings_history, nextSavings)
          /\ current_results' = [current_results EXCEPT ![ResultKey(result)] = result]
          /\ publication' = IF CsvPublishable(result)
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
    /\ public_result \in CurrentResultDomain
    /\ consumer_result \in CurrentConsumerDomain
    /\ Len(history) <= CallLimit
    /\ \A i \in 1..Len(history) : history[i] \in ResultDomain
    /\ (Len(publication) = 0 \/ Len(publication) = 1)
    /\ (Len(publication) = 0 \/ Head(publication) \in ModeledSavings)
    /\ DOMAIN active_savings = ResourceKeys
    /\ \A key \in ResourceKeys : active_savings[key] \in ModeledSavings
    /\ DOMAIN current_results = ResourceKeys
    /\ \A key \in ResourceKeys : current_results[key] \in CurrentResultDomain
    /\ Len(savings_history) = Len(history)
    /\ \A i \in 1..Len(savings_history) :
        /\ DOMAIN savings_history[i] = ResourceKeys
        /\ \A key \in ResourceKeys : savings_history[i][key] \in ModeledSavings

EvidenceTypes ==
    /\ MetricPricedInput.ev.rate \in ModeledRates
    /\ MetricRecoveryInput.ev.rate \in ModeledRates
    /\ AlarmPricedInput.ev.rate \in ModeledRates
    /\ AlarmRecoveryInput.ev.rate \in ModeledRates
    /\ MetricBoundaryInput.ev.rate = MetricsGate
    /\ AlarmBoundaryInput.ev.rate = AlarmsGate
    /\ \A input \in AllInputs :
        /\ input.check \in Checks
        /\ input.ev.kind \in ResourceKinds
        /\ input.ev.ns \in NamespaceClasses
        /\ input.ev.akind \in AlarmKinds
        /\ input.ev.count \in 0..MaxCount
        /\ input.ev.orphaned \in 0..MaxCount
        /\ input.ev.points \in 0..MaxCount
        /\ input.ev.refs \in 0..MaxCount
        /\ input.ev.lookback \in 0..MaxLookback
        /\ input.ev.rate \in {MissingValue} \cup ModeledRates
        /\ input.ev.rate_failure \in {"none", MissingRateReason, CurrencyAbsentReason}
        /\ input.ev.protection \in {0, 1}
        /\ input.ev.retention \in 0..MaxLookback
    /\ MetricPricedInput.ev.count = 40
    /\ AlarmPricedInput.ev.orphaned = 3
    /\ MetricNoRateInput.ev.rate_failure = MissingRateReason
    /\ AlarmNoRateInput.ev.rate_failure = CurrencyAbsentReason
    /\ MonthlyCost(MetricPricedInput) = 80000000
    /\ MonthlyCost(AlarmPricedInput) = 30000000

EligibilityIsolatesCheck ==
    /\ Classify(MetricPricedInput) = "priced"
    /\ Classify(MetricEuWestPricedInput) = "priced"
    /\ Result(MetricEuWestPricedInput).savings = 80000000
    /\ Classify(AlarmPricedInput) = "priced"
    /\ MetricPricedInput.check = "unused-custom-metrics"
    /\ AlarmPricedInput.check = "orphaned-paid-alarms"
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" => input.check \in Checks)

ThresholdEitherSide ==
    /\ \A input \in AllInputs :
         (SignalHolds(input) /\ CountInRange(input) /\ NonZeroQuantity(input)
          /\ LookbackOk(input) /\ RatesPresent(input) /\ ExclusionOf(input) = "none") =>
            ((Classify(input) = "priced") <=>
             MonthlyCost(input) >=
                (IF input.check = "unused-custom-metrics"
                 THEN MetricsGate ELSE AlarmsGate))
    /\ MonthlyCost(MetricBoundaryInput) = MetricsGate
    /\ Classify(MetricBoundaryInput) = "priced"
    /\ Classify(MetricBelowBoundaryInput) = "not-eligible"
    /\ Classify(AlarmZeroCountInput) = "not-eligible"
    /\ MonthlyCost(AlarmBoundaryInput) = AlarmsGate
    /\ Classify(AlarmBoundaryInput) = "priced"

NotAssessedHasNoSavings ==
    /\ \A input \in AllInputs :
         (Classify(input) = "not-assessed" => PricedSavings(input) = 0)
    /\ Classify(MetricWrongObservationRegionInput) = "not-assessed"
    /\ Classify(MetricWrongObservationDateInput) = "not-assessed"
    /\ Classify(AlarmWrongObservationRegionInput) = "not-assessed"
    /\ Classify(AlarmWrongObservationDateInput) = "not-assessed"
    /\ Classify(MetricMissingObservationRegionInput) = "not-assessed"
    /\ Classify(MetricMissingObservationDateInput) = "not-assessed"
    /\ Classify(AlarmMissingObservationRegionInput) = "not-assessed"
    /\ Classify(AlarmMissingObservationDateInput) = "not-assessed"
    /\ Classify(MetricNoRateInput) = "not-assessed"
    /\ Result(MetricNoRateInput).reason = MissingRateReason
    /\ Classify(AlarmNoRateInput) = "not-assessed"
    /\ Result(AlarmNoRateInput).reason = CurrencyAbsentReason
    /\ PricedSavings(MetricNoRateInput) = 0
    /\ PricedSavings(AlarmNoRateInput) = 0

ExcludedHasNoSavings ==
    /\ \A input \in AllInputs :
         (Classify(input) = "excluded" => PricedSavings(input) = 0)

NotEligibleHasNoSavings ==
    /\ \A input \in AllInputs :
         (Classify(input) = "not-eligible" => PricedSavings(input) = 0)

PricedSavingsEqualsCost ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = MonthlyCost(input)
QuoteScopeBound ==
    \A input \in AllInputs :
        Classify(input) = "priced" =>
            /\ input.ev.region = input.subject_region
            /\ input.ev.resolved_on = input.observed_date

HistoryMatchesCalls ==
    /\ (phase = "ready" /\ call = 1 => public_result = EmptyResult)
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = EmptyResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) = 0 =>
          public_result = EmptyResult /\ consumer_result = EmptyConsumerResult)
    /\ (Len(history) > 0 =>
          /\ public_result = Result(public_result.input)
          /\ consumer_result = ConsumerPack(public_result.input)
          /\ consumer_result = ConsumerPack(history[Len(history)].input)
          /\ (public_result.classification = "priced" /\ public_result.billing_period = "monthly" =>
                consumer_result.status = "published"
                    /\ Cardinality(consumer_result.findings) = 1
                    /\ \A finding \in consumer_result.findings :
                          finding.check_id = RuleFor(public_result.input)
                              /\ finding.subject = public_result.subject
                              /\ finding.monthly_savings = public_result.savings)
          /\ (public_result.classification = "priced" /\ public_result.billing_period # "monthly" =>
                consumer_result.status = "rejected"
                    /\ consumer_result.reason = UnsupportedBillingPeriodReason
                    /\ consumer_result.findings = {})
          /\ (public_result.classification = "not-assessed" =>
                consumer_result.status = "rejected"
                    /\ consumer_result.reason = public_result.reason
                    /\ consumer_result.findings = {})
          /\ (public_result.classification \in {"not-eligible", "excluded", "below-threshold"} =>
                consumer_result.status = "published" /\ consumer_result.findings = {}))
    /\ Classify(AlarmWrongTierInput) = "not-assessed"
    /\ ConsumerPack(AlarmWrongTierInput).findings = {}
    /\ Classify(AlarmAnnualProjectionInput) = "priced"
    /\ ConsumerPack(AlarmAnnualProjectionInput).status = "rejected"
    /\ ConsumerPack(AlarmAnnualProjectionInput).reason = UnsupportedBillingPeriodReason
    /\ ConsumerPack(AlarmAnnualProjectionInput).findings = {}

NoStaleSavings ==
    \A key \in ResourceKeys :
        IF current_results[key].classification # "priced"
        THEN active_savings[key] = 0
        ELSE active_savings[key] = current_results[key].savings

NoUnverifiedPublication ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "excluded" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (CsvPublishable(public_result) => publication = <<public_result.savings>>)
    /\ (~CsvPublishable(public_result) => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MetricPricedInput)
    /\ history[1].check = "unused-custom-metrics"
    /\ history[1].classification = "priced"
    /\ history[1].savings = 80000000
    /\ history[2] = Result(AlarmPricedInput)
    /\ history[2].check = "orphaned-paid-alarms"
    /\ history[2].classification = "priced"
    /\ history[2].savings = 30000000
    /\ public_result = history[2]
    /\ consumer_result = ConsumerPack(AlarmPricedInput)
    /\ publication = <<30000000>>

SubjectWitness ==
    /\ Scenario = "subjects"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(MetricPricedInput)
    /\ history[1].savings = 80000000
    /\ history[2] = Result(MetricSiblingPricedInput)
    /\ history[2].subject = "metric-b"
    /\ history[2].savings = 80000000
    /\ history[3] = Result(MetricNoRateInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[3].reason = MissingRateReason
    /\ savings_history[3][<<"unused-custom-metrics", "metric-a">>] = 0
    /\ savings_history[3][<<"unused-custom-metrics", "metric-b">>] = 80000000
    /\ active_savings[<<"unused-custom-metrics", "metric-b">>] = 80000000
    /\ current_results[<<"unused-custom-metrics", "metric-b">>] = Result(MetricSiblingPricedInput)
    /\ history[4] = Result(MetricPricedInput)
    /\ history[4].classification = "priced"
    /\ history[4].savings = 80000000
    /\ active_savings[<<"unused-custom-metrics", "metric-a">>] = 80000000
    /\ current_results[<<"unused-custom-metrics", "metric-a">>] = Result(MetricPricedInput)

NotReachedSubjects == ~SubjectWitness

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 10
    /\ history[1] = Result(MetricPricedInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 80000000
    /\ history[2] = Result(MetricNoRateInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = MissingRateReason
    /\ history[2].savings = 0
    /\ savings_history[2][ResultKey(Result(MetricPricedInput))] = 0
    /\ history[3] = Result(MetricRecoveryInput)
    /\ history[3].classification = "priced"
    /\ history[3].savings = 100000000
    /\ active_savings[ResultKey(Result(MetricRecoveryInput))] = 100000000
    /\ history[4] = Result(MetricExcludedInput)
    /\ history[4].classification = "excluded"
    /\ savings_history[4][ResultKey(Result(MetricExcludedInput))] = 0
    /\ history[5] = Result(MetricRecoveryInput)
    /\ history[5].classification = "priced"
    /\ history[5].savings = 100000000
    /\ history[6] = Result(AlarmPricedInput)
    /\ history[6].classification = "priced"
    /\ history[6].savings = 30000000
    /\ history[7] = Result(AlarmNoRateInput)
    /\ history[7].classification = "not-assessed"
    /\ history[7].reason = CurrencyAbsentReason
    /\ history[7].savings = 0
    /\ savings_history[7][<<"orphaned-paid-alarms", "alarm-a">>] = 0
    /\ history[8] = Result(AlarmRecoveryInput)
    /\ history[8].classification = "priced"
    /\ history[8].savings = 10000000
    /\ active_savings[<<"orphaned-paid-alarms", "alarm-a">>] = 10000000
    /\ history[9] = Result(AlarmExcludedInput)
    /\ history[9].classification = "excluded"
    /\ savings_history[9][<<"orphaned-paid-alarms", "alarm-a">>] = 0
    /\ history[10] = Result(AlarmRecoveryInput)
    /\ history[10].classification = "priced"
    /\ history[10].savings = 10000000
    /\ active_savings[<<"unused-custom-metrics", "metric-a">>] = 100000000
    /\ active_savings[<<"orphaned-paid-alarms", "alarm-a">>] = 10000000
    /\ publication = <<10000000>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MetricBoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = MetricsGate
    /\ MonthlyCost(MetricBoundaryInput) = MetricsGate
    /\ history[2] = Result(MetricBelowBoundaryInput)
    /\ history[2].classification = "not-eligible"
    /\ history[2].savings = 0
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
