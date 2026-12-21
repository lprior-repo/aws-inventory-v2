---- MODULE AssessmentAiwnetwork02 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery"}
ASSUME Scenario \in Scenarios

NatID == "wnetwork02.nat_sustained_zero_traffic"
EndpointID == "wnetwork02.endpoint_sustained_zero_traffic"
IDs == {NatID, EndpointID}
Scale == 10000000000
LookbackHours(id) == IF id = NatID THEN 336 ELSE 168

Subject(id) == IF id = NatID THEN "nat-0123456789abcdef0" ELSE "vpce-0123456789abcdef0"
TimestampSeries(id, period) ==
    [index \in 1..(LookbackHours(id) * (3600 \div period)) |->
        100 * 3600 + (index - 1) * period]
ContinuousCoverage(id, sample) ==
    LET period == sample.period_seconds
        timestamps == sample.observed_timestamps
        expected == LookbackHours(id) * (3600 \div period)
        start == 100 * 3600
        end == start + LookbackHours(id) * 3600
    IN
        /\ period \in 1..3600
        /\ 3600 % period = 0
        /\ sample.datapoint_count = expected
        /\ Len(timestamps) = expected
        /\ timestamps[1] = start
        /\ timestamps[expected] = end - period
        /\ \A index \in 1..(expected - 1):
            timestamps[index + 1] - timestamps[index] = period
MetricSample(id, namespace, name, observed) ==
    [namespace |-> namespace, name |-> name, resource_id |-> Subject(id),
     datapoint_count |-> LookbackHours(id), period_seconds |-> 3600,
     observed_timestamps |-> TimestampSeries(id, 3600), source |-> "CloudWatch",
     unit |-> "Bytes", statistic |-> "Sum", interval |-> "valid",
     observed_bytes |-> observed]
NatMetric(name) == MetricSample(NatID, "AWS/NATGateway", name, 0)
EndpointMetric == MetricSample(EndpointID, "AWS/PrivateLinkEndpoints", "BytesProcessed", 0)
NatMetrics ==
    [bytes_in_from_source |-> NatMetric("BytesInFromSource"),
     bytes_in_from_destination |-> NatMetric("BytesInFromDestination"),
     bytes_out_to_source |-> NatMetric("BytesOutToSource"),
     bytes_out_to_destination |-> NatMetric("BytesOutToDestination")]
EndpointMetrics == [bytes_processed |-> EndpointMetric]
ExpectedPriceComponent(id) ==
    IF id = NatID THEN "NatGatewayHours" ELSE "VpcEndpointHours"

Observation(id, kind, interval, metrics, scope, protection, retention, price) ==
    [id |-> id, subject |-> Subject(id), kind |-> kind, deployed |-> "deployed",
     interval |-> interval, metrics |-> metrics, scope |-> scope,
     protection |-> protection, retention |-> retention,
     price |-> [status |-> price,
                component |-> ExpectedPriceComponent(id),
                rate |-> IF price = "priced" THEN 100 ELSE 0,
                quantity |-> IF price = "priced" THEN LookbackHours(id) * Scale ELSE 0,
                unit |-> "Hours", currency |-> "USD", source |-> "AwsPriceList",
                rate_identity |-> IF price = "priced"
                                  THEN IF id = NatID THEN "NAT-rate-A" ELSE "ENDPOINT-rate-A"
                                  ELSE "none",
                provenance |-> IF price = "priced"
                               THEN <<"IndexedAwsRateIdentity",
                                      IF id = NatID THEN "NAT-rate-A" ELSE "ENDPOINT-rate-A">>
                               ELSE "none",
                interval |-> interval]]

NatZeroPriced == Observation(NatID, "nat", "valid", NatMetrics, "complete", "none", "none", "priced")
NatStaleRateIdentity == [NatZeroPriced EXCEPT !.price.provenance = "none"]
EndpointZeroPriced == Observation(EndpointID, "endpoint", "valid", EndpointMetrics, "complete", "none", "none", "priced")
EndpointActive == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.observed_bytes = 1]
EndpointSkuAbsent == [EndpointZeroPriced EXCEPT
    !.price.status = "sku-absent",
    !.price.rate_identity = "none",
    !.price.provenance = "none"]
EndpointStaleRateIdentity == [EndpointZeroPriced EXCEPT !.price.provenance = "none"]
EndpointZeroUnpriced == [EndpointZeroPriced EXCEPT !.price.status = "missing"]
NatSkuAbsent == [NatZeroPriced EXCEPT
    !.price.status = "sku-absent",
    !.price.rate_identity = "none",
    !.price.provenance = "none"]
NatAlternativeRate == [NatZeroPriced EXCEPT
    !.price.rate_identity = "NAT-rate-B",
    !.price.rate = 200,
    !.price.provenance = <<"IndexedAwsRateIdentity", "NAT-rate-B">>]
NatMismatchedRateProvenance == [NatAlternativeRate EXCEPT
    !.price.provenance = <<"IndexedAwsRateIdentity", "NAT-rate-A">>]
NatMissingInterval == [NatZeroPriced EXCEPT !.interval = "missing"]
NatActive == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.observed_bytes = 1]
NatWrongIdentity == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.name = "BytesProcessed"]
NatShortMetricLookback == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.interval = "short"]
NatBadPriceQuantity == [NatZeroPriced EXCEPT !.price.quantity = 1]
NatMissingProtection == [NatZeroPriced EXCEPT !.protection = "missing"]
NatMissingRetention == [NatZeroPriced EXCEPT !.retention = "missing"]
EndpointMissingInterval == [EndpointZeroPriced EXCEPT !.interval = "missing"]
EndpointMissingScope == [EndpointZeroPriced EXCEPT !.scope = "missing"]
EndpointMissingProtection == [EndpointZeroPriced EXCEPT !.protection = "missing"]
EndpointMissingRetention == [EndpointZeroPriced EXCEPT !.retention = "missing"]
EndpointWrongIdentity == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.name = "BytesInFromSource"]
EndpointWrongNamespace == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.namespace = "AWS/NATGateway"]
EndpointShortMetricLookback == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.interval = "short"]
EndpointActive == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.observed_bytes = 1]
EndpointBadPriceQuantity == [EndpointZeroPriced EXCEPT !.price.quantity = 1]
EndpointProtected == [EndpointZeroPriced EXCEPT !.protection = "protected"]
NatMissingBytesInFromSource == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source = "missing"]
NatMissingBytesInFromDestination == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_destination = "missing"]
NatMissingBytesOutToSource == [NatZeroPriced EXCEPT !.metrics.bytes_out_to_source = "missing"]
NatMissingBytesOutToDestination == [NatZeroPriced EXCEPT !.metrics.bytes_out_to_destination = "missing"]
NatBadPriceComponent == [NatZeroPriced EXCEPT !.price.component = "VpcEndpointHours"]
NatBadPriceUnit == [NatZeroPriced EXCEPT !.price.unit = "Bytes"]
NatBadPriceCurrency == [NatZeroPriced EXCEPT !.price.currency = "EUR"]
NatBadPriceSource == [NatZeroPriced EXCEPT !.price.source = "Other"]
NatBadPriceProvenance == [NatZeroPriced EXCEPT !.price.provenance = "Other"]
EndpointBadPriceComponent == [EndpointZeroPriced EXCEPT !.price.component = "NatGatewayHours"]
EndpointBadPriceUnit == [EndpointZeroPriced EXCEPT !.price.unit = "Bytes"]
EndpointBadPriceCurrency == [EndpointZeroPriced EXCEPT !.price.currency = "EUR"]
EndpointBadPriceSource == [EndpointZeroPriced EXCEPT !.price.source = "Other"]
EndpointBadPriceProvenance == [EndpointZeroPriced EXCEPT !.price.provenance = "Other"]
NatWrongResource == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.resource_id = "another-gateway"]
EndpointWrongResource == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.resource_id = "another-gateway"]
NatMissingResource == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.resource_id = "missing"]
EndpointMissingResource == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.resource_id = "missing"]
NatMissingDatapoints == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.datapoint_count = "missing"]
EndpointMissingDatapoints == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.datapoint_count = "missing"]
NatShortDatapoints == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.datapoint_count = 335]
EndpointShortDatapoints == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.datapoint_count = 167]
EndpointCompleteHalfHourly ==
    [EndpointZeroPriced EXCEPT
        !.metrics.bytes_processed.datapoint_count = 336,
        !.metrics.bytes_processed.period_seconds = 1800,
        !.metrics.bytes_processed.observed_timestamps = TimestampSeries(EndpointID, 1800)]
EndpointClusteredDatapoints ==
    [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.observed_timestamps =
        [index \in 1..168 |-> 360000]]
EndpointGappedDatapoints ==
    LET series == EndpointMetric.observed_timestamps IN
    [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.observed_timestamps =
        [series EXCEPT ![41] = series[41] + 3600]]
EndpointDuplicateDatapoints ==
    LET series == EndpointMetric.observed_timestamps IN
    [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.observed_timestamps =
        [series EXCEPT ![41] = series[40]]]

Calls ==
    CASE Scenario = "happy" -> <<NatZeroPriced, EndpointCompleteHalfHourly, EndpointZeroUnpriced>>
       [] Scenario = "failure" -> <<NatZeroPriced, NatMissingInterval, NatActive,
                                   NatWrongIdentity, NatShortMetricLookback, NatBadPriceQuantity,
                                   NatMissingProtection, NatMissingRetention,
                                   EndpointMissingInterval, EndpointMissingScope,
                                   EndpointMissingProtection, EndpointMissingRetention,
                                   EndpointWrongIdentity, EndpointShortMetricLookback,
                                   EndpointActive, EndpointBadPriceQuantity,
                                   NatMissingBytesInFromSource, NatMissingBytesInFromDestination,
                                   NatMissingBytesOutToSource, NatMissingBytesOutToDestination,
                                   EndpointWrongNamespace,
                                   NatBadPriceComponent, NatBadPriceUnit, NatBadPriceCurrency,
                                   NatBadPriceSource, NatBadPriceProvenance,
                                   EndpointBadPriceComponent, EndpointBadPriceUnit,
                                   EndpointBadPriceCurrency, EndpointBadPriceSource,
                                   EndpointBadPriceProvenance,
                                   NatWrongResource, EndpointWrongResource,
                                   NatMissingResource, EndpointMissingResource,
                                   NatMissingDatapoints, EndpointMissingDatapoints,
                                   NatShortDatapoints, EndpointShortDatapoints, NatZeroPriced,
                                   EndpointClusteredDatapoints, EndpointGappedDatapoints,
                                   EndpointDuplicateDatapoints, NatActive, NatZeroPriced>>
      [] Scenario = "edge" -> <<EndpointZeroPriced, EndpointProtected>>
       [] Scenario = "recovery" -> <<NatZeroPriced, NatSkuAbsent, NatZeroPriced,
                                     NatAlternativeRate, NatMismatchedRateProvenance,
                                     NatStaleRateIdentity, EndpointZeroPriced,
                                     EndpointSkuAbsent, EndpointZeroPriced,
                                     EndpointActive, EndpointZeroPriced,
                                     EndpointStaleRateIdentity, EndpointZeroPriced>>
CallLimit == Len(Calls)

ExpectedKind(id) == IF id = NatID THEN "nat" ELSE "endpoint"
MetricStatus(input, sample, namespace, name) ==
    IF sample = "missing" THEN "MissingObservation"
    ELSE IF sample.namespace = "missing" THEN "MissingMetricIdentity"
    ELSE IF sample.namespace # namespace THEN "MetricIdentityMismatch"
    ELSE IF sample.name = "missing" THEN "MissingMetricIdentity"
    ELSE IF sample.name # name THEN "MetricIdentityMismatch"
    ELSE IF sample.resource_id = "missing" THEN "MissingMetricResource"
    ELSE IF sample.resource_id # input.subject THEN "MetricResourceMismatch"
    ELSE IF sample.datapoint_count = "missing"
        OR sample.period_seconds = "missing"
        OR sample.observed_timestamps = "missing" THEN "MissingDatapointCoverage"
    ELSE IF ~ContinuousCoverage(input.id, sample) THEN "IncompleteDatapointCoverage"
    ELSE IF sample.source = "missing" THEN "MissingSource"
    ELSE IF sample.source # "CloudWatch" THEN "WrongSource"
    ELSE IF sample.unit = "missing" THEN "MissingUnit"
    ELSE IF sample.unit # "Bytes" THEN "WrongUnit"
    ELSE IF sample.statistic = "missing" THEN "MissingStatistic"
    ELSE IF sample.statistic # "Sum" THEN "MetricIdentityMismatch"
    ELSE IF sample.interval = "missing" THEN "MissingInterval"
    ELSE IF sample.interval # input.interval THEN "ObservationIntervalMismatch"
    ELSE IF sample.observed_bytes = "missing" THEN "MissingObservation"
    ELSE IF sample.observed_bytes < 0 THEN "negative"
    ELSE IF sample.observed_bytes > 0 THEN "active"
    ELSE "ok"

MetricsStatus(input) ==
    IF input.id = NatID THEN
        LET first == MetricStatus(input, input.metrics.bytes_in_from_source,
                                    "AWS/NATGateway", "BytesInFromSource") IN
        IF first # "ok" THEN first ELSE
        LET second == MetricStatus(input, input.metrics.bytes_in_from_destination,
                                     "AWS/NATGateway", "BytesInFromDestination") IN
        IF second # "ok" THEN second ELSE
        LET third == MetricStatus(input, input.metrics.bytes_out_to_source,
                                    "AWS/NATGateway", "BytesOutToSource") IN
        IF third # "ok" THEN third ELSE
            MetricStatus(input, input.metrics.bytes_out_to_destination,
                         "AWS/NATGateway", "BytesOutToDestination")
    ELSE MetricStatus(input, input.metrics.bytes_processed,
                      "AWS/PrivateLinkEndpoints", "BytesProcessed")

Observed(input) ==
    IF input.metrics = "missing" THEN "unknown"
    ELSE CASE MetricsStatus(input) = "ok" -> "zero"
           [] MetricsStatus(input) = "active" -> "active"
           [] MetricsStatus(input) = "negative" -> "negative"
           [] OTHER -> "unknown"

Unknown(id, reason, input) ==
    [id |-> id, status |-> "unknown", reason |-> reason, evidence |-> "none",
     observed |-> Observed(input), amount_known |-> FALSE, amount |-> 0, cleanup |-> "none",
     rate_identity |-> "none", provenance |-> "none"]
NoMatch(id, reason, input) ==
    [id |-> id, status |-> "no-match", reason |-> reason, evidence |-> "none",
     observed |-> Observed(input), amount_known |-> FALSE, amount |-> 0, cleanup |-> "none",
     rate_identity |-> "none", provenance |-> "none"]
Matched(input, reason) ==
    [id |-> input.id, status |-> "match", reason |-> reason, evidence |-> "bound",
     observed |-> Observed(input), amount_known |-> reason = "priced",
     amount |-> IF reason = "priced" THEN input.price.rate * LookbackHours(input.id) ELSE 0,
     cleanup |-> IF reason = "protected" THEN "protected"
                 ELSE IF reason = "retained" THEN "retained" ELSE "none",
     rate_identity |-> IF reason = "priced" THEN input.price.rate_identity ELSE "none",
     provenance |-> IF reason = "priced" THEN input.price.provenance ELSE "none"]

PriceDecision(input) ==
    IF input.protection = "protected" THEN "protected"
    ELSE IF input.retention = "retained" THEN "retained"
    ELSE IF input.price.status = "sku-absent" THEN "PriceSkuAbsent"
    ELSE IF input.price.status # "priced" THEN "unpriced"
    ELSE IF input.price.component # ExpectedPriceComponent(input.id) THEN "unpriced"
    ELSE IF input.price.quantity # LookbackHours(input.id) * Scale THEN "unpriced"
    ELSE IF input.price.unit # "Hours" THEN "unpriced"
    ELSE IF input.price.currency # "USD" THEN "unpriced"
    ELSE IF input.price.source # "AwsPriceList" THEN "unpriced"
    ELSE IF input.price.provenance # <<"IndexedAwsRateIdentity", input.price.rate_identity>> THEN "unpriced"
    ELSE IF input.price.interval # input.interval THEN "unpriced"
    ELSE IF input.price.rate < 0 THEN "unpriced"
    ELSE "priced"

Evaluate(input) ==
    IF input.kind = "missing" THEN Unknown(input.id, "MissingKind", input)
    ELSE IF input.kind # ExpectedKind(input.id) THEN NoMatch(input.id, "IneligibleKind", input)
    ELSE IF input.deployed = "missing" THEN Unknown(input.id, "MissingDeployment", input)
    ELSE IF input.deployed # "deployed" THEN NoMatch(input.id, "NotDeployed", input)
    ELSE IF input.interval = "missing" THEN Unknown(input.id, "MissingInterval", input)
    ELSE IF input.interval = "invalid" THEN Unknown(input.id, "InvalidObservation", input)
    ELSE IF input.interval # "valid" THEN Unknown(input.id, "ObservationIntervalMismatch", input)
    ELSE IF input.metrics = "missing" THEN Unknown(input.id, "MissingMetrics", input)
    ELSE IF MetricsStatus(input) = "active" THEN NoMatch(input.id, "ActiveTraffic", input)
    ELSE IF MetricsStatus(input) = "negative" THEN Unknown(input.id, "InvalidObservation", input)
    ELSE IF MetricsStatus(input) = "WrongSource" THEN NoMatch(input.id, "WrongSource", input)
    ELSE IF MetricsStatus(input) = "WrongUnit" THEN NoMatch(input.id, "WrongUnit", input)
    ELSE IF MetricsStatus(input) # "ok" THEN Unknown(input.id, MetricsStatus(input), input)
    ELSE IF input.scope = "missing" THEN Unknown(input.id, "MissingDependencyScope", input)
    ELSE IF input.scope # "complete" THEN Unknown(input.id, "IncompleteDependencyScope", input)
    ELSE IF input.protection = "missing" THEN Unknown(input.id, "MissingProtection", input)
    ELSE IF input.retention = "missing" THEN Unknown(input.id, "MissingRetention", input)
    ELSE Assessment(input)

Assessment(input) ==
    Matched(input, PriceDecision(input))

NoResult ==
    [id |-> "none", status |-> "none", reason |-> "none", evidence |-> "none",
     observed |-> "unknown", amount_known |-> FALSE, amount |-> 0, cleanup |-> "none",
     rate_identity |-> "none", provenance |-> "none"]

VARIABLES phase, call, result
vars == <<phase, call, result>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ result = NoResult

EvaluateCall ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ result' = Evaluate(Calls[call])
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == EvaluateCall \/ Terminal
Spec == Init /\ [][Next]_vars

Statuses == {"none", "unknown", "no-match", "match"}
Reasons == {"none", "MissingKind", "IneligibleKind", "MissingDeployment", "NotDeployed",
            "MissingInterval", "InvalidObservation", "ObservationIntervalMismatch",
            "MissingMetrics", "MissingMetricIdentity", "MetricIdentityMismatch",
            "MissingMetricResource", "MetricResourceMismatch", "MissingDatapointCoverage",
            "IncompleteDatapointCoverage", "MissingSource", "WrongSource", "MissingUnit",
            "WrongUnit", "MissingStatistic", "MissingObservation", "ActiveTraffic",
            "MissingDependencyScope", "IncompleteDependencyScope", "MissingProtection",
            "MissingRetention", "priced", "unpriced", "PriceSkuAbsent", "protected", "retained"}
ResultDomain ==
    [id: IDs \cup {"none"}, status: Statuses, reason: Reasons,
     evidence: {"none", "bound"}, observed: {"zero", "active", "negative", "unknown"},
     amount_known: BOOLEAN, amount: 0..67200, cleanup: {"none", "protected", "retained"},
     rate_identity: {"none", "NAT-rate-A", "NAT-rate-B", "ENDPOINT-rate-A"},
     provenance: {"none", <<"IndexedAwsRateIdentity", "NAT-rate-A">>,
                  <<"IndexedAwsRateIdentity", "NAT-rate-B">>,
                  <<"IndexedAwsRateIdentity", "ENDPOINT-rate-A">>}]

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ result \in ResultDomain

SelectedRateIdentityIsBound ==
    /\ (result.reason = "priced" =>
        /\ result.rate_identity # "none"
        /\ result.provenance = <<"IndexedAwsRateIdentity", result.rate_identity>>)
    /\ (result.reason \in {"PriceSkuAbsent", "unpriced"} =>
        /\ result.rate_identity = "none"
        /\ result.provenance = "none")

PriceSkuAbsentHasNoSavings ==
    result.reason = "PriceSkuAbsent" =>
        /\ result.status = "match"
        /\ ~result.amount_known
        /\ result.amount = 0

NoSavingsUnlessPriced ==
    result.amount_known =>
        /\ result.status = "match"
        /\ result.reason = "priced"
        /\ result.evidence = "bound"
        /\ result.observed = "zero"
        /\ result.amount = IF result.rate_identity = "NAT-rate-B"
                        THEN 200 * LookbackHours(result.id)
                        ELSE 100 * LookbackHours(result.id)

UnknownHasNoSavings ==
    result.status = "unknown" =>
        /\ ~result.amount_known
        /\ result.amount = 0
        /\ result.evidence = "none"

NoMatchHasNoSavings ==
    result.status = "no-match" =>
        /\ ~result.amount_known
        /\ result.amount = 0
        /\ result.evidence = "none"

PublishedResult ==
    /\ (phase = "ready" /\ call = 1) => result = NoResult
    /\ (phase = "done" \/ call > 1) =>
        result = Evaluate(Calls[IF phase = "done" THEN call ELSE call - 1])

HappyNatWitness ==
    /\ Scenario = "happy"
    /\ phase = "ready"
    /\ call = 2
    /\ result = Evaluate(NatZeroPriced)
    /\ result.id = NatID
    /\ result.amount_known
    /\ result.amount = 33600

RecoveryAbsentSkuWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 3
    /\ result.id = NatID
    /\ result.status = "match"
    /\ result.reason = "PriceSkuAbsent"
    /\ ~result.amount_known
    /\ result.amount = 0
    /\ result.rate_identity = "none"
    /\ result.provenance = "none"

FailureRecoveryAfterAdverseWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Calls[call - 1] = NatActive
    /\ result = Evaluate(NatZeroPriced)
    /\ result.id = NatID
    /\ result.status = "match"
    /\ result.reason = "priced"
    /\ result.amount_known
    /\ result.amount = 33600

RecoverySameRateWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 4
    /\ result.reason = "priced"
    /\ result.rate_identity = "NAT-rate-A"
    /\ result.provenance = <<"IndexedAwsRateIdentity", "NAT-rate-A">>
    /\ result.amount_known

RecoveryAlternativeRateWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 5
    /\ result.reason = "priced"
    /\ result.amount_known
    /\ result.amount = 67200
    /\ result.rate_identity = "NAT-rate-B"
    /\ result.provenance = <<"IndexedAwsRateIdentity", "NAT-rate-B">>
    /\ result.amount_known
    /\ result.amount = 67200

RecoveryMismatchedRateIsUnpricedWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 6
    /\ result.reason = "unpriced"
    /\ result.rate_identity = "none"
    /\ result.provenance = "none"
    /\ ~result.amount_known


RecoveryEndpointSkuAbsentWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 8
    /\ result.amount = 0
    /\ result = Evaluate(EndpointSkuAbsent)
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "PriceSkuAbsent"
    /\ ~result.amount_known
    /\ result.rate_identity = "none"
    /\ result.provenance = "none"

RecoveryEndpointAfterAdverseWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 12
    /\ Calls[call - 2] = EndpointActive
    /\ result = Evaluate(EndpointZeroPriced)
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "priced"
    /\ result.amount_known
    /\ result.amount = 16800

RecoveryEndpointStaleRateIdentityIsUnpricedWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 13
    /\ Calls[call - 2] = EndpointZeroPriced
    /\ Calls[call - 1] = EndpointStaleRateIdentity
    /\ result = Evaluate(EndpointStaleRateIdentity)
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "unpriced"
    /\ result.rate_identity = "none"
    /\ result.provenance = "none"
    /\ ~result.amount_known

RecoveryStaleRateIdentityIsUnpricedWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 7
    /\ Calls[call - 1] = NatStaleRateIdentity
    /\ result = Evaluate(NatStaleRateIdentity)
    /\ result.id = NatID
    /\ result.status = "match"
    /\ result.reason = "unpriced"
    /\ result.rate_identity = "none"
    /\ result.provenance = "none"
    /\ ~result.amount_known
    /\ result.amount = 0
HappyEndpointWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "unpriced"
    /\ result.evidence = "bound"
    /\ ~result.amount_known

HappyEndpointHalfHourlyWitness ==
    /\ Scenario = "happy"
    /\ phase = "ready"
    /\ call = 3
    /\ result = Evaluate(EndpointCompleteHalfHourly)
    /\ result.status = "match"
    /\ result.reason = "priced"
    /\ result.amount = 16800

FailureUnknownWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 3
    /\ result.status = "unknown"
    /\ result.reason = "MissingInterval"
    /\ ~result.amount_known

FailureActiveWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 4
    /\ result.status = "no-match"
    /\ result.reason = "ActiveTraffic"
    /\ ~result.amount_known

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.cleanup = "protected"
    /\ ~result.amount_known

EndpointFailureUnknownWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 10
    /\ result.id = EndpointID
    /\ result.status = "unknown"
    /\ result.reason = "MissingInterval"
    /\ ~result.amount_known

EndpointFailureActiveWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 16
    /\ result.id = EndpointID
    /\ result.status = "no-match"
    /\ result.reason = "ActiveTraffic"
    /\ ~result.amount_known

NatMissingProtectionWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 8
    /\ result.id = NatID
    /\ result.reason = "MissingProtection"
    /\ ~result.amount_known

EndpointMissingProtectionWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 12
    /\ result.id = EndpointID
    /\ result.reason = "MissingProtection"
    /\ ~result.amount_known

NatMissingRetentionWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 9
    /\ result.id = NatID
    /\ result.reason = "MissingRetention"
    /\ ~result.amount_known

EndpointMissingRetentionWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 13
    /\ result.id = EndpointID
    /\ result.reason = "MissingRetention"
    /\ ~result.amount_known

NatWrongResourceWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 33
    /\ result.id = NatID
    /\ result.status = "unknown"
    /\ result.reason = "MetricResourceMismatch"
    /\ ~result.amount_known

EndpointWrongResourceWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 34
    /\ result.id = EndpointID
    /\ result.status = "unknown"
    /\ result.reason = "MetricResourceMismatch"
    /\ ~result.amount_known

NatShortDatapointsWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 39
    /\ result.id = NatID
    /\ result.status = "unknown"
    /\ result.reason = "IncompleteDatapointCoverage"
    /\ ~result.amount_known

EndpointShortDatapointsWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 40
    /\ result.id = EndpointID
    /\ result.status = "unknown"
    /\ result.reason = "IncompleteDatapointCoverage"
    /\ ~result.amount_known

EndpointClusteredDatapointsWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 42
    /\ result = Evaluate(EndpointClusteredDatapoints)
    /\ result.status = "unknown"
    /\ result.reason = "IncompleteDatapointCoverage"
    /\ ~result.amount_known

EndpointGappedDatapointsWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 43
    /\ result = Evaluate(EndpointGappedDatapoints)
    /\ result.status = "unknown"
    /\ result.reason = "IncompleteDatapointCoverage"
    /\ ~result.amount_known

EndpointDuplicateDatapointsWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 44
    /\ result = Evaluate(EndpointDuplicateDatapoints)
    /\ result.status = "unknown"
    /\ result.reason = "IncompleteDatapointCoverage"
    /\ ~result.amount_known

NotReachedRecoveryAbsentSku == ~RecoveryAbsentSkuWitness
NotReachedRecoveryEndpointSkuAbsent == ~RecoveryEndpointSkuAbsentWitness
NotReachedRecoverySameRate == ~RecoverySameRateWitness
NotReachedRecoveryAlternativeRate == ~RecoveryAlternativeRateWitness
NotReachedRecoveryMismatchedRateIsUnpriced == ~RecoveryMismatchedRateIsUnpricedWitness
NotReachedRecoveryStaleRateIdentityIsUnpriced == ~RecoveryStaleRateIdentityIsUnpricedWitness
NotReachedRecoveryEndpointStaleRateIdentityIsUnpriced == ~RecoveryEndpointStaleRateIdentityIsUnpricedWitness
NotReachedRecoveryEndpointAfterAdverse == ~RecoveryEndpointAfterAdverseWitness
NotReachedHappyNat == ~HappyNatWitness
NotReachedHappyEndpoint == ~HappyEndpointWitness
NotReachedHappyEndpointHalfHourly == ~HappyEndpointHalfHourlyWitness
NotReachedFailureUnknown == ~FailureUnknownWitness
NotReachedFailureActive == ~FailureActiveWitness
NotReachedFailureRecoveryAfterAdverse == ~FailureRecoveryAfterAdverseWitness
NotReachedEdge == ~EdgeWitness
NotReachedEndpointFailureUnknown == ~EndpointFailureUnknownWitness
NotReachedEndpointFailureActive == ~EndpointFailureActiveWitness
NotReachedNatMissingProtection == ~NatMissingProtectionWitness
NotReachedEndpointMissingProtection == ~EndpointMissingProtectionWitness
NotReachedNatMissingRetention == ~NatMissingRetentionWitness
NotReachedEndpointMissingRetention == ~EndpointMissingRetentionWitness
NotReachedNatWrongResource == ~NatWrongResourceWitness
NotReachedEndpointWrongResource == ~EndpointWrongResourceWitness
NotReachedNatShortDatapoints == ~NatShortDatapointsWitness
NotReachedEndpointShortDatapoints == ~EndpointShortDatapointsWitness
NotReachedEndpointClusteredDatapoints == ~EndpointClusteredDatapointsWitness
NotReachedEndpointGappedDatapoints == ~EndpointGappedDatapointsWitness
NotReachedEndpointDuplicateDatapoints == ~EndpointDuplicateDatapointsWitness
====
