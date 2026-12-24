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

MetricsLookback == 90
AlarmsLookback == 14
MinRetentionDays == 15
MaxBillableUnits == 100000
MetricsGate == 10000
AlarmsGate == 10000
MaxLookback == 90
MaxCount == 100

Metric(count, points, refs, lookback, rate, protection, retention) ==
    [kind |-> "custom-metric", ns |-> "custom", count |-> count,
     points |-> points, refs |-> refs, akind |-> "standard",
     metric_present |-> 0, orphaned |-> 0, lookback |-> lookback,
     rate |-> rate, currency |-> "USD", unit |-> "Metrics",
     service |-> "AmazonCloudWatch", term |-> "OnDemand",
     region |-> "us-east-1", source |-> "sha256:catalog-v1",
     sku |-> "cloudwatch-metrics", dimension |-> "metrics",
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
     catalog_date |-> 20261220,
     effective_date |-> 20261220, resolved_on |-> 20261220,
     protection |-> protection, retention |-> 0,
     rate_failure |-> "none"]

Input(check, ev) == [check |-> check, ev |-> ev, billing_period |-> "monthly",
                     subject |-> IF check = "unused-custom-metrics"
                                 THEN "metric-a" ELSE "alarm-a"]

\* Both deployed happy examples with catalog-bound USD-micros rates.
MetricPricedInput == Input("unused-custom-metrics",
    Metric(40, 0, 0, 90, 2000000, 0, 1))
AlarmPricedInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 3, 0, 14, 10000000, 0))

\* The classifier still knows monthly cost, but the savings CSV boundary
\* rejects a request to label that amount as annual without conversion.
AlarmAnnualProjectionInput == [AlarmPricedInput EXCEPT !.billing_period = "annual"]
\* Adverse: the resolved rate removed (MissingValue) => not assessed.
MetricNoRateInput == [Input("unused-custom-metrics",
    Metric(40, 0, 0, 90, MissingValue, 0, 1)) EXCEPT !.ev.rate_failure = MissingRateReason]
MetricExcludedInput == Input("unused-custom-metrics",
    Metric(40, 0, 0, 90, 2000000, 1, 1))
MetricRecoveryInput == Input("unused-custom-metrics",
    Metric(50, 0, 0, 90, 2000000, 0, 1))
MetricSiblingPricedInput == [MetricPricedInput EXCEPT !.subject = "metric-b"]
AlarmNoRateInput == [Input("orphaned-paid-alarms",
    Alarm("standard", 0, 3, 0, 14, MissingValue, 0)) EXCEPT !.ev.rate_failure = CurrencyAbsentReason]
AlarmRecoveryInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 1, 0, 14, 10000000, 0))
AlarmExcludedInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 3, 0, 14, 10000000, 1))
MetricWrongUnitInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.unit = "Alarms"])
MetricWrongCurrencyInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.currency = "EUR"])
MetricWrongRegionInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.region = "eu-west-1"])
MetricUndatedQuoteInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.catalog_date = 20250101,
        !.effective_date = 20260101])
MetricUnknownSkuInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.sku = ""])
MetricUnknownDimensionInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.dimension = ""])
MetricWrongSkuInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.sku = "unrelated-sku"])
MetricWrongDimensionInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.dimension = "unrelated-dimension"])
MetricWrongServiceInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.service = "AmazonEC2"])
MetricStaleEvaluationInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.resolved_on = 20261219])
MetricExpiredQuoteInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.effective_date = 20261221])
 MetricFutureCatalogInput == Input("unused-custom-metrics",
     [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.catalog_date = 20261221])
MetricWrongSourceInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.source = "sha256:other-catalog"])
MetricMissingSourceInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.source = ""])
MetricImpossibleDateInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.resolved_on = 20250229])
MetricWrongTermInput == Input("unused-custom-metrics",
    [Metric(40, 0, 0, 90, 2000000, 0, 1) EXCEPT !.term = "Reserved"])
\* Edge: cost exactly at the gate, plus zero-count adverse inputs.
MetricBoundaryInput == Input("unused-custom-metrics",
    Metric(1, 0, 0, 90, 10000, 0, 1))
MetricBelowBoundaryInput == Input("unused-custom-metrics",
    Metric(0, 0, 0, 90, 10000, 0, 1))
AlarmZeroCountInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 0, 0, 14, 10000000, 0))
AlarmBoundaryInput == Input("orphaned-paid-alarms",
    Alarm("standard", 0, 1, 0, 14, 10000, 0))

AllInputs == {MetricPricedInput, MetricSiblingPricedInput, AlarmPricedInput, MetricNoRateInput,
               MetricRecoveryInput, MetricExcludedInput, AlarmNoRateInput,
               AlarmRecoveryInput, AlarmExcludedInput, MetricBoundaryInput, MetricBelowBoundaryInput,
               AlarmBoundaryInput, AlarmZeroCountInput, MetricWrongUnitInput,
               MetricWrongCurrencyInput, MetricWrongRegionInput,
               MetricUndatedQuoteInput, MetricUnknownSkuInput, MetricUnknownDimensionInput,
               MetricWrongSkuInput, MetricWrongDimensionInput, MetricMissingSourceInput,
               MetricWrongServiceInput, MetricStaleEvaluationInput,
               MetricExpiredQuoteInput, MetricFutureCatalogInput,
               MetricWrongSourceInput, MetricImpossibleDateInput,
               MetricWrongTermInput, AlarmAnnualProjectionInput}

\* The signal gates, mirroring cargo `classify` in wcloudwatch03.rs.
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

RateAuthorized(input) ==
    input.ev.rate # MissingValue
      /\ input.ev.currency = "USD"
      /\ input.ev.unit = (IF input.check = "unused-custom-metrics" THEN "Metrics" ELSE "Alarms")
      /\ input.ev.service = "AmazonCloudWatch"
      /\ input.ev.term = "OnDemand"
      /\ input.ev.region = "us-east-1"
      /\ input.ev.sku = SkuFor(input)
      /\ input.ev.dimension = DimensionFor(input)
      /\ input.ev.source = "sha256:catalog-v1"
      /\ CalendarDateValid(input.ev.effective_date)
      /\ CalendarDateValid(input.ev.catalog_date)
      /\ CalendarDateValid(input.ev.resolved_on)
      /\ input.ev.effective_date <= input.ev.resolved_on
      /\ input.ev.catalog_date <= input.ev.resolved_on
      /\ input.ev.resolved_on = 20261220
RatesPresent(input) == RateAuthorized(input)

Cost(input) ==
    IF input.check = "unused-custom-metrics"
    THEN input.ev.count * input.ev.rate
    ELSE input.ev.orphaned * input.ev.rate
MonthlyCost(input) == IF RatesPresent(input) THEN Cost(input) ELSE 0

CountInRange(input) ==
    IF input.check = "unused-custom-metrics"
    THEN input.ev.count >= 0 /\ input.ev.count <= MaxBillableUnits
    ELSE input.ev.orphaned >= 0 /\ input.ev.orphaned <= MaxBillableUnits

\* A zero proven quantity is not an eligible billable resource.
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
    /\ public_result = [classification |-> "none", savings |-> 0,
                        check |-> "", input |-> MetricPricedInput,
                        subject |-> "metric-a", reason |-> "none",
                        billing_period |-> "monthly"]
    /\ consumer_result = public_result
    /\ history = <<>>
    /\ publication = <<>>
    /\ active_savings = [key \in ResourceKeys |-> 0]
    /\ current_results = [key \in ResourceKeys |-> "none"]
    /\ savings_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
            nextSavings == [active_savings EXCEPT
                ![ResultKey(result)] = IF result.classification = "priced"
                    THEN result.savings ELSE 0]
       IN /\ public_result' = result
          /\ consumer_result' = result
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
    /\ public_result \in ResultDomain \/ public_result.check = ""
    /\ consumer_result \in ResultDomain \/ consumer_result.check = ""
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..1000000000} \cup {<<>>}
    /\ active_savings \in [ResourceKeys -> 0..1000000000]
    /\ current_results \in [ResourceKeys -> ({"none"} \cup ResultDomain)]
    /\ savings_history \in Seq([ResourceKeys -> 0..1000000000])
    /\ Len(savings_history) = Len(history)

EvidenceTypes ==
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
        /\ input.ev.rate \in {MissingValue, 1, 2, 10, 10000, 2000000, 10000000}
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

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result.check = "")
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoStaleSavings ==
    \A key \in ResourceKeys :
        IF current_results[key] = "none"
        THEN active_savings[key] = 0
        ELSE IF current_results[key].classification # "priced"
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
    /\ consumer_result = history[2]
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
    /\ active_savings[ResultKey(Result(MetricExcludedInput))] = 0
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
    /\ active_savings[<<"orphaned-paid-alarms", "alarm-a">>] = 0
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
