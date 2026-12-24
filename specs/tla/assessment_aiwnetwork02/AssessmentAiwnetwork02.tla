---- MODULE AssessmentAiwnetwork02 ----
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "zones", "network"}
ASSUME Scenario \in Scenarios

NatID == "network.nat_zero_traffic"
EndpointID == "network.endpoint_zero_traffic"
IDs == {NatID, EndpointID}
Scale == 1
LookbackHours(id) == 720
IsMissing(value) == value = "missing"



Subject(id) == [account |-> "123456789012", region |-> "us-east-1", resource_id |-> IF id = NatID THEN "nat-0123456789abcdef0" ELSE "vpce-0123456789abcdef0"]
IsMetricSample(value) ==
    IF DOMAIN value # {"namespace", "name", "account", "region", "resource_id", "datapoint_count",
        "period_seconds", "observed_timestamps", "source", "unit", "statistic", "interval", "observed_value"}
    THEN FALSE
    ELSE
        /\ value.namespace \in STRING
        /\ value.name \in STRING
        /\ value.account \in STRING
        /\ value.region \in STRING
        /\ (value.resource_id \in STRING \/ value.resource_id = "missing")
        /\ value.datapoint_count \in Int
        /\ value.period_seconds \in Int
        /\ value.observed_timestamps \in Seq(Int)
        /\ value.source \in STRING
        /\ value.unit \in STRING
        /\ value.statistic \in STRING
        /\ value.interval \in STRING
        /\ value.observed_value \in Int
TimestampSeries(id, period) ==
    [index \in 1..(LookbackHours(id) * (3600 \div period)) |->
        100 * 3600 + (index - 1) * period]
ContinuousCoverage(id, sample) ==
    IF ~IsMetricSample(sample) THEN FALSE
    ELSE IF sample.datapoint_count < 0 \/ sample.period_seconds < 1
        \/ Len(sample.observed_timestamps) = 0 THEN FALSE
    ELSE IF sample.period_seconds < 1 \/ sample.period_seconds > 3600 THEN FALSE
    ELSE IF 3600 % sample.period_seconds # 0 THEN FALSE
    ELSE LET period == sample.period_seconds
        timestamps == sample.observed_timestamps
        expected == LookbackHours(id) * (3600 \div period)
        start == 100 * 3600
        end == start + LookbackHours(id) * 3600
    IN
        /\ sample.datapoint_count = expected
        /\ Len(timestamps) = expected
        /\ timestamps[1] = start
        /\ timestamps[expected] = end - period
        /\ \A index \in 1..(expected - 1):
            timestamps[index + 1] - timestamps[index] = period
MetricSample(id, namespace, name, unit, statistic, observed) ==
    [namespace |-> namespace, name |-> name, account |-> Subject(id).account,
     region |-> Subject(id).region, resource_id |-> Subject(id).resource_id,
     datapoint_count |-> LookbackHours(id), period_seconds |-> 3600,
     observed_timestamps |-> TimestampSeries(id, 3600), source |-> "CloudWatch",
     unit |-> unit, statistic |-> statistic, interval |-> "valid",
     observed_value |-> observed]
NatMetric(name) == MetricSample(NatID, "AWS/NATGateway", name, "Bytes", "Sum", 0)
NatConnectionMetric == MetricSample(NatID, "AWS/NATGateway", "ActiveConnectionCount", "Count", "Average", 0)
EndpointMetric == MetricSample(EndpointID, "AWS/PrivateLinkEndpoints", "BytesProcessed", "Bytes", "Sum", 0)
EndpointRequestMetric == MetricSample(EndpointID, "AWS/PrivateLinkEndpoints", "RequestCount", "Count", "Sum", 0)
NatMetrics ==
    [bytes_in_from_source |-> NatMetric("BytesInFromSource"),
     bytes_in_from_destination |-> NatMetric("BytesInFromDestination"),
     bytes_out_to_source |-> NatMetric("BytesOutToSource"),
     bytes_out_to_destination |-> NatMetric("BytesOutToDestination"),
     active_connection_count |-> NatConnectionMetric]
EndpointMetrics == [bytes_processed |-> EndpointMetric,
                    request_count |-> EndpointRequestMetric]
NetworkUsage(id) ==
    [subject |-> Subject(id),
     no_route_or_dr_need |-> "yes",
     no_service_consumer_or_route |-> "yes",
     not_shared |-> "yes",
     no_private_dns |-> "yes",
     not_standby |-> "yes"]
IsMetricOrMissing(value) == IsMetricSample(value)
IsNatMetrics(value) ==
    IF DOMAIN value # {"bytes_in_from_source", "bytes_in_from_destination",
        "bytes_out_to_source", "bytes_out_to_destination", "active_connection_count"} THEN FALSE
    ELSE
        /\ IsMetricOrMissing(value.bytes_in_from_source)
        /\ IsMetricOrMissing(value.bytes_in_from_destination)
        /\ IsMetricOrMissing(value.bytes_out_to_source)
        /\ IsMetricOrMissing(value.bytes_out_to_destination)
        /\ IsMetricOrMissing(value.active_connection_count)
IsEndpointMetrics(value) ==
    IF DOMAIN value # {"bytes_processed", "request_count"} THEN FALSE
    ELSE IsMetricOrMissing(value.bytes_processed)
        /\ IsMetricOrMissing(value.request_count)
IsMetrics(id, value) == IF id = NatID THEN IsNatMetrics(value)
    ELSE IsEndpointMetrics(value)
IsPrice(value) ==
    IF DOMAIN value # {"status", "component", "quantity", "unit", "currency",
        "source", "rate_identity", "provenance", "interval", "rate"}
    THEN FALSE
    ELSE
        /\ value.status \in STRING
        /\ value.component \in STRING
        /\ value.quantity \in Int
        /\ value.unit \in STRING
        /\ value.currency \in STRING
        /\ value.source \in STRING
        /\ value.rate_identity \in STRING
        /\ value.provenance \in Seq(STRING)
        /\ value.interval \in STRING
        /\ value.rate \in Int
ExpectedPriceComponent(id) ==
    IF id = NatID THEN "NatGatewayHours" ELSE "VpcEndpointHours"
NatIndexedFixtureRate == 45
EndpointIndexedFixtureRate == 10
NatAlternativeFixtureRate == 50
EndpointZoneEvidence(subject, zones) ==
    [subject_key |-> subject, zones |-> zones]
IsEndpointZoneEvidence(evidence) ==
    IF DOMAIN evidence # {"subject_key", "zones"} THEN FALSE ELSE
        \/ evidence = EndpointZoneEvidence(Subject(EndpointID), {})
        \/ evidence = EndpointZoneEvidence(Subject(EndpointID), {"use1-az1"})
        \/ evidence = EndpointZoneEvidence(Subject(EndpointID), {"use1-az2"})
        \/ evidence = EndpointZoneEvidence(Subject(EndpointID), {"use1-az1", "use1-az2"})
        \/ evidence = EndpointZoneEvidence([account |-> "210987654321", region |-> "us-east-1", resource_id |-> "vpce-0123456789abcdef0"], {"use1-az1"})
HasEndpointZoneEvidence(input) ==
    IF (IsEndpointZoneEvidence(input.endpoint_zone_evidence))
    THEN input.endpoint_zone_evidence.subject_key = input.subject
        /\ input.endpoint_zone_evidence.zones # {}
    ELSE FALSE

MissingEndpointPriceZones(input) == IF input.id = EndpointID
    THEN ~HasEndpointZoneEvidence(input)
    ELSE FALSE
EndpointZoneCount(input) ==
    IF (IsEndpointZoneEvidence(input.endpoint_zone_evidence))
    THEN Cardinality(input.endpoint_zone_evidence.zones)
    ELSE 0
EndpointZoneQuantity(evidence, subject) ==
    IF (IsEndpointZoneEvidence(evidence))
    THEN IF evidence.subject_key = subject /\ evidence.zones # {}
        THEN LookbackHours(EndpointID) * Cardinality(evidence.zones)
        ELSE 0
    ELSE 0
IndexedFixtureQuantity(input) ==
    IF input.id = NatID THEN LookbackHours(input.id)
    ELSE EndpointZoneQuantity(input.endpoint_zone_evidence, input.subject)
Observation(id, kind, interval, metrics, scope, protection, retention, endpoint_zone_evidence, price) ==
    [id |-> id, subject |-> Subject(id), kind |-> kind, deployed |-> "deployed",
     interval |-> interval, metrics |-> metrics, scope |-> scope,
     protection |-> protection, retention |-> retention,
     endpoint_zone_evidence |-> endpoint_zone_evidence,
     network_usage |-> NetworkUsage(id),
     price |-> [status |-> price,
                component |-> ExpectedPriceComponent(id),
                 rate |-> IF price = "priced"
                          THEN IF id = NatID THEN 45 ELSE 10
                         ELSE 0,
                quantity |-> IF price = "priced" THEN IF id = NatID THEN LookbackHours(id) ELSE EndpointZoneQuantity(endpoint_zone_evidence, Subject(id)) ELSE 0,
                unit |-> "Hours", currency |-> "USD", source |-> "AwsPriceList",
                rate_identity |-> IF price = "priced"
                                  THEN IF id = NatID THEN "T1/NAT-SKU.T1.SharedRate/SharedRate" ELSE "T1/EP-SKU.T1.SharedRate/SharedRate"
                                  ELSE "none",
                provenance |-> IF price = "priced"
                               THEN <<"IndexedAwsRateIdentity",
                                       IF id = NatID THEN "T1/NAT-SKU.T1.SharedRate/SharedRate" ELSE "T1/EP-SKU.T1.SharedRate/SharedRate">>
                               ELSE <<>>,
                interval |-> interval]]

NatZeroPriced == Observation(NatID, "nat", "valid", NatMetrics, "complete", "none", "none", EndpointZoneEvidence(Subject(NatID), {"use1-az1"}), "priced")
NatStaleRateIdentity == [NatZeroPriced EXCEPT !.price.provenance = <<>>]
EndpointZeroPriced == Observation(EndpointID, "endpoint", "valid", EndpointMetrics, "complete", "none", "none", EndpointZoneEvidence(Subject(EndpointID), {"use1-az1"}), "priced")
EndpointSkuAbsent == [EndpointZeroPriced EXCEPT
    !.price.status = "sku-absent",
    !.price.rate_identity = "none",
    !.price.provenance = <<>>]
EndpointStaleRateIdentity == [EndpointZeroPriced EXCEPT !.price.provenance = <<>>]
EndpointZeroUnpriced == [EndpointZeroPriced EXCEPT !.endpoint_zone_evidence = EndpointZoneEvidence([account |-> "missing", region |-> "missing", resource_id |-> "missing"], {})]
EndpointZeroZeroZones == [EndpointZeroPriced EXCEPT
    !.endpoint_zone_evidence = EndpointZoneEvidence(Subject(EndpointID), {})]
EndpointWrongZoneSubject == [EndpointZeroPriced EXCEPT
    !.endpoint_zone_evidence = EndpointZoneEvidence([account |-> "210987654321", region |-> "us-east-1", resource_id |-> "vpce-0123456789abcdef0"], {"use1-az1"})]
EndpointTwoZones == [EndpointZeroPriced EXCEPT
    !.endpoint_zone_evidence = EndpointZoneEvidence(Subject(EndpointID), {"use1-az1", "use1-az2"}),
    !.price.quantity = LookbackHours(EndpointID) * 2 * Scale]
NatMissingNetworkEvidence == [NatZeroPriced EXCEPT !.network_usage.no_route_or_dr_need = "missing"]
NatForeignNetworkUsage == [NatZeroPriced EXCEPT !.network_usage.subject = Subject(EndpointID)]
NatRouteOrDrNeed == [NatZeroPriced EXCEPT !.network_usage.no_route_or_dr_need = "no"]
EndpointMissingNetworkEvidence == [EndpointZeroPriced EXCEPT !.network_usage.not_shared = "missing"]
EndpointNetworkInUse == [EndpointZeroPriced EXCEPT !.network_usage.not_shared = "no"]
NatSkuAbsent == [NatZeroPriced EXCEPT
    !.price.status = "sku-absent",
    !.price.rate_identity = "none",
    !.price.provenance = <<>>]
NatAlternativeRate == [NatZeroPriced EXCEPT
    !.price.rate_identity = "T1/NAT-SKU.T1.AlternativeRate/AlternativeRate",
    !.price.rate = 50,
    !.price.provenance = <<"IndexedAwsRateIdentity", "T1/NAT-SKU.T1.AlternativeRate/AlternativeRate">>]
NatMismatchedRateProvenance == [NatAlternativeRate EXCEPT
    !.price.provenance = <<"IndexedAwsRateIdentity", "T1/NAT-SKU.T1.SharedRate/SharedRate">>]
NatMissingInterval == [NatZeroPriced EXCEPT !.interval = "missing"]
NatActive == [NatZeroPriced EXCEPT         !.metrics.bytes_in_from_source.observed_value = 1]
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
EndpointNonzeroTraffic == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.observed_value = 1]
EndpointBadPriceQuantity == [EndpointZeroPriced EXCEPT !.price.quantity = 1]
EndpointProtected == [EndpointZeroPriced EXCEPT !.protection = "protected"]
NatMissingBytesInFromSource == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.observed_value = -1]
NatMissingBytesInFromDestination == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_destination.observed_value = -1]
NatMissingBytesOutToSource == [NatZeroPriced EXCEPT !.metrics.bytes_out_to_source.observed_value = -1]
NatMissingBytesOutToDestination == [NatZeroPriced EXCEPT !.metrics.bytes_out_to_destination.observed_value = -1]
NatBadPriceComponent == [NatZeroPriced EXCEPT !.price.component = "VpcEndpointHours"]
NatBadPriceUnit == [NatZeroPriced EXCEPT !.price.unit = "Bytes"]
NatBadPriceCurrency == [NatZeroPriced EXCEPT !.price.currency = "EUR"]
NatBadPriceSource == [NatZeroPriced EXCEPT !.price.source = "Other"]
NatBadPriceProvenance == [NatZeroPriced EXCEPT !.price.provenance = <<"Other">>]
EndpointBadPriceComponent == [EndpointZeroPriced EXCEPT !.price.component = "NatGatewayHours"]
EndpointBadPriceUnit == [EndpointZeroPriced EXCEPT !.price.unit = "Bytes"]
EndpointBadPriceCurrency == [EndpointZeroPriced EXCEPT !.price.currency = "EUR"]
EndpointBadPriceSource == [EndpointZeroPriced EXCEPT !.price.source = "Other"]
EndpointBadPriceProvenance == [EndpointZeroPriced EXCEPT !.price.provenance = <<"Other">>]
NatWrongResource == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.resource_id = "another-gateway"]
EndpointWrongResource == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.resource_id = "another-gateway"]
NatMissingResource == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.resource_id = "missing"]
EndpointMissingResource == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.resource_id = "missing"]
NatMissingDatapoints == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.datapoint_count = -1]
EndpointMissingDatapoints == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.datapoint_count = -1]
NatShortDatapoints == [NatZeroPriced EXCEPT !.metrics.bytes_in_from_source.datapoint_count = 335]
EndpointShortDatapoints == [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.datapoint_count = 167]
EndpointCompleteHalfHourly ==
    [EndpointZeroPriced EXCEPT
        !.metrics.bytes_processed.datapoint_count = 1440,
        !.metrics.bytes_processed.period_seconds = 1800,
        !.metrics.bytes_processed.observed_timestamps = TimestampSeries(EndpointID, 1800)]
EndpointClusteredDatapoints ==
    [EndpointZeroPriced EXCEPT !.metrics.bytes_processed.observed_timestamps =
        [index \in 1..1440 |-> 360000]]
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
                                   EndpointNonzeroTraffic, EndpointBadPriceQuantity,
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
                                   EndpointDuplicateDatapoints,
                                   EndpointZeroUnpriced, EndpointWrongZoneSubject, EndpointZeroZeroZones,
                                   EndpointZeroPriced, EndpointTwoZones, EndpointNonzeroTraffic,
                                   EndpointZeroPriced, EndpointNonzeroTraffic, EndpointZeroPriced>>
      [] Scenario = "edge" -> <<EndpointZeroPriced, EndpointProtected>>
       [] Scenario = "recovery" -> <<NatZeroPriced, NatSkuAbsent, NatZeroPriced,
                                     NatAlternativeRate, NatMismatchedRateProvenance,
                                     NatStaleRateIdentity, EndpointZeroPriced,
                                     EndpointSkuAbsent, EndpointZeroPriced,
                                     EndpointNonzeroTraffic, EndpointZeroPriced,
                                     EndpointStaleRateIdentity, EndpointZeroPriced>>
      [] Scenario = "zones" -> <<EndpointZeroUnpriced, EndpointZeroZeroZones, EndpointWrongZoneSubject, EndpointZeroPriced, EndpointTwoZones, EndpointNonzeroTraffic, EndpointZeroPriced>>
      [] Scenario = "network" -> <<NatMissingNetworkEvidence, NatForeignNetworkUsage, NatRouteOrDrNeed,
                                   EndpointMissingNetworkEvidence, EndpointNetworkInUse>>
CallLimit == Len(Calls)

ExpectedKind(id) == IF id = NatID THEN "nat" ELSE "endpoint"

MetricStatus(input, sample, namespace, name) ==
    IF ~IsMetricSample(sample) THEN "MissingObservation"
    ELSE IF IsMissing(sample.namespace) THEN "MissingMetricIdentity"
    ELSE IF sample.namespace # namespace THEN "MetricIdentityMismatch"
    ELSE IF IsMissing(sample.name) THEN "MissingMetricIdentity"
    ELSE IF sample.name # name THEN "MetricIdentityMismatch"
    ELSE IF IsMissing(sample.account) THEN "MissingMetricAccount"
    ELSE IF sample.account # input.subject.account THEN "MetricAccountMismatch"
    ELSE IF IsMissing(sample.region) THEN "MissingMetricRegion"
    ELSE IF sample.region # input.subject.region THEN "MetricRegionMismatch"
    ELSE IF IsMissing(sample.resource_id) THEN "MissingMetricResource"
    ELSE IF sample.resource_id # input.subject.resource_id THEN "MetricResourceMismatch"
    ELSE IF sample.datapoint_count < 0 \/ sample.period_seconds < 1
        \/ Len(sample.observed_timestamps) = 0 THEN "MissingDatapointCoverage"
    ELSE IF ~ContinuousCoverage(input.id, sample) THEN "IncompleteDatapointCoverage"
    ELSE IF IsMissing(sample.source) THEN "MissingSource"
    ELSE IF sample.source # "CloudWatch" THEN "WrongSource"
    ELSE IF IsMissing(sample.unit) THEN "MissingUnit"
    ELSE IF sample.unit # (IF name = "ActiveConnectionCount" \/ name = "RequestCount" THEN "Count" ELSE "Bytes") THEN "WrongUnit"
    ELSE IF IsMissing(sample.statistic) THEN "MissingStatistic"
    ELSE IF sample.statistic # (IF name = "ActiveConnectionCount" THEN "Average" ELSE "Sum") THEN "MetricIdentityMismatch"
    ELSE IF IsMissing(sample.interval) THEN "MissingInterval"
    ELSE IF sample.interval # input.interval THEN "ObservationIntervalMismatch"
    ELSE IF sample.observed_value = -1 THEN "MissingObservation"
    ELSE IF sample.observed_value < 0 THEN "negative"
    ELSE IF sample.observed_value > 0 THEN "active"
    ELSE "ok"

MetricsStatus(input) ==
    IF ~IsMetrics(input.id, input.metrics) THEN "MissingMetrics"
    ELSE IF input.id \notin IDs THEN "MissingMetricIdentity"
    ELSE IF input.id = NatID THEN
        LET first == MetricStatus(input, input.metrics.bytes_in_from_source,
                                    "AWS/NATGateway", "BytesInFromSource") IN
        IF first # "ok" THEN first ELSE
        LET second == MetricStatus(input, input.metrics.bytes_in_from_destination,
                                     "AWS/NATGateway", "BytesInFromDestination") IN
        IF second # "ok" THEN second ELSE
        LET third == MetricStatus(input, input.metrics.bytes_out_to_source,
                                     "AWS/NATGateway", "BytesOutToSource") IN
        IF third # "ok" THEN third ELSE
        LET fourth == MetricStatus(input, input.metrics.bytes_out_to_destination,
                         "AWS/NATGateway", "BytesOutToDestination") IN
        IF fourth # "ok" THEN fourth ELSE
            MetricStatus(input, input.metrics.active_connection_count,
                         "AWS/NATGateway", "ActiveConnectionCount")
    ELSE
        LET bytes == MetricStatus(input, input.metrics.bytes_processed,
                                  "AWS/PrivateLinkEndpoints", "BytesProcessed") IN
        IF bytes # "ok" THEN bytes ELSE
            MetricStatus(input, input.metrics.request_count,
                         "AWS/PrivateLinkEndpoints", "RequestCount")

Observed(input) ==
    IF ~IsMetrics(input.id, input.metrics) THEN "unknown"
    ELSE CASE MetricsStatus(input) = "ok" -> "zero"
           [] MetricsStatus(input) = "active" -> "active"
           [] MetricsStatus(input) = "negative" -> "negative"
           [] OTHER -> "unknown"

Unknown(id, reason, input) ==
    [id |-> id, status |-> "unknown", reason |-> reason, evidence |-> "none",
     observed |-> Observed(input), amount_known |-> FALSE, amount |-> 0, cleanup |-> "none",
     rate_identity |-> "none", provenance |-> <<>>, quantity |-> 0]
NoMatch(id, reason, input) ==
    [id |-> id, status |-> "no-match", reason |-> reason, evidence |-> "none",
     observed |-> Observed(input), amount_known |-> FALSE, amount |-> 0, cleanup |-> "none",
     rate_identity |-> "none", provenance |-> <<>>, quantity |-> 0]
Matched(input, reason) ==
    [id |-> input.id, status |-> "match", reason |-> reason, evidence |-> "bound",
     observed |-> Observed(input), amount_known |-> reason = "priced",
     amount |-> IF reason = "priced" THEN input.price.rate * IndexedFixtureQuantity(input) ELSE 0,
     cleanup |-> IF reason = "protected" THEN "protected"
                 ELSE IF reason = "retained" THEN "retained" ELSE "none",
     rate_identity |-> IF reason = "priced" THEN input.price.rate_identity ELSE "none",
     provenance |-> IF reason = "priced" THEN input.price.provenance ELSE <<>>,
     quantity |-> IF reason = "priced" THEN IndexedFixtureQuantity(input) ELSE 0]

PriceDecision(input) ==
    IF ~IsPrice(input.price) THEN "unpriced"
    ELSE IF IsMissing(input.protection) THEN "unpriced"
    ELSE IF input.protection = "protected" THEN "protected"
    ELSE IF IsMissing(input.retention) THEN "unpriced"
    ELSE IF input.retention = "retained" THEN "retained"
    ELSE IF IsMissing(input.price.status) THEN "unpriced"
    ELSE IF input.price.status = "sku-absent" THEN "PriceSkuAbsent"
    ELSE IF input.price.status # "priced" THEN "unpriced"
    ELSE IF IsMissing(input.price.component) THEN "unpriced"
    ELSE IF input.price.component # ExpectedPriceComponent(input.id) THEN "unpriced"
    ELSE IF MissingEndpointPriceZones(input) THEN "unpriced"
    ELSE IF input.price.quantity # IndexedFixtureQuantity(input) THEN "unpriced"
    ELSE IF IsMissing(input.price.unit) THEN "unpriced"
    ELSE IF input.price.unit # "Hours" THEN "unpriced"
    ELSE IF IsMissing(input.price.currency) THEN "unpriced"
    ELSE IF input.price.currency # "USD" THEN "unpriced"
    ELSE IF IsMissing(input.price.source) THEN "unpriced"
    ELSE IF input.price.source # "AwsPriceList" THEN "unpriced"
    ELSE IF IsMissing(input.price.rate_identity) THEN "unpriced"
    ELSE IF (input.id = NatID /\ input.price.rate_identity \notin {"T1/NAT-SKU.T1.SharedRate/SharedRate", "T1/NAT-SKU.T1.AlternativeRate/AlternativeRate"}) \/ (input.id = EndpointID /\ input.price.rate_identity # "T1/EP-SKU.T1.SharedRate/SharedRate") THEN "unpriced"
    ELSE IF input.price.provenance = <<>> THEN "unpriced"
    ELSE IF Len(input.price.provenance) # 2 THEN "unpriced"
    ELSE IF input.price.provenance[1] # "IndexedAwsRateIdentity" THEN "unpriced"
    ELSE IF input.price.provenance[2] # input.price.rate_identity THEN "unpriced"
    ELSE IF IsMissing(input.price.interval) THEN "unpriced"
    ELSE IF IsMissing(input.interval) THEN "unpriced"
    ELSE IF input.price.interval # input.interval THEN "unpriced"
    ELSE IF input.price.rate # (IF input.price.rate_identity = "T1/NAT-SKU.T1.AlternativeRate/AlternativeRate"
                                     /\ input.id = NatID
                                 THEN 50
                                 ELSE IF input.id = NatID THEN NatIndexedFixtureRate ELSE EndpointIndexedFixtureRate) THEN "unpriced"
    ELSE IF input.price.rate < 0 THEN "unpriced"
    ELSE "priced"

Evaluate(input) ==
    IF input.id \notin IDs THEN Unknown("none", "MissingObservation", input)
    ELSE IF IsMissing(input.kind) THEN Unknown(input.id, "MissingKind", input)
    ELSE IF input.kind # ExpectedKind(input.id) THEN NoMatch(input.id, "IneligibleKind", input)
    ELSE IF IsMissing(input.deployed) THEN Unknown(input.id, "MissingDeployment", input)
    ELSE IF input.deployed # "deployed" THEN NoMatch(input.id, "NotDeployed", input)
    ELSE IF IsMissing(input.interval) THEN Unknown(input.id, "MissingInterval", input)
    ELSE IF input.interval = "invalid" THEN Unknown(input.id, "InvalidObservation", input)
    ELSE IF input.interval # "valid" THEN Unknown(input.id, "ObservationIntervalMismatch", input)
    ELSE IF ~IsMetrics(input.id, input.metrics) THEN Unknown(input.id, "MissingMetrics", input)
    ELSE IF MetricsStatus(input) = "MissingMetrics" THEN Unknown(input.id, "MissingMetrics", input)
    ELSE IF MetricsStatus(input) = "active" THEN NoMatch(input.id, "ActiveTraffic", input)
    ELSE IF MetricsStatus(input) = "negative" THEN Unknown(input.id, "InvalidObservation", input)
    ELSE IF MetricsStatus(input) = "WrongSource" THEN NoMatch(input.id, "WrongSource", input)
    ELSE IF MetricsStatus(input) = "WrongUnit" THEN NoMatch(input.id, "WrongUnit", input)
    ELSE IF MetricsStatus(input) # "ok" THEN Unknown(input.id, MetricsStatus(input), input)
    ELSE IF IsMissing(input.scope) THEN Unknown(input.id, "MissingDependencyScope", input)
    ELSE IF input.scope # "complete" THEN Unknown(input.id, "IncompleteDependencyScope", input)
    ELSE IF IsMissing(input.protection) THEN Unknown(input.id, "MissingProtection", input)
    ELSE IF IsMissing(input.retention) THEN Unknown(input.id, "MissingRetention", input)
    ELSE IF input.network_usage.subject # input.subject THEN Unknown(input.id, "NetworkUsageSubjectMismatch", input)
    ELSE IF input.id = NatID /\ IsMissing(input.network_usage.no_route_or_dr_need)
        THEN Unknown(input.id, "MissingNetworkUsageEvidence", input)
    ELSE IF input.id = NatID /\ input.network_usage.no_route_or_dr_need = "no"
        THEN NoMatch(input.id, "RouteOrDisasterRecoveryNeed", input)
    ELSE IF input.id = EndpointID /\ (IsMissing(input.network_usage.no_service_consumer_or_route)
        \/ IsMissing(input.network_usage.not_shared)
        \/ IsMissing(input.network_usage.no_private_dns)
        \/ IsMissing(input.network_usage.not_standby))
        THEN Unknown(input.id, "MissingNetworkUsageEvidence", input)
    ELSE IF input.id = EndpointID /\ (input.network_usage.no_service_consumer_or_route = "no"
        \/ input.network_usage.not_shared = "no" \/ input.network_usage.no_private_dns = "no"
        \/ input.network_usage.not_standby = "no")
        THEN NoMatch(input.id, "EndpointInUseOrExcluded", input)
    ELSE Matched(input, PriceDecision(input))

NoResult ==
    [id |-> "none", status |-> "none", reason |-> "none", evidence |-> "none",
     observed |-> "unknown", amount_known |-> FALSE, amount |-> 0, cleanup |-> "none",
     rate_identity |-> "none", provenance |-> <<>>, quantity |-> 0]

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
            "MissingMetricAccount", "MetricAccountMismatch", "MissingMetricRegion", "MetricRegionMismatch",
            "MissingMetricResource", "MetricResourceMismatch", "MissingDatapointCoverage",
            "IncompleteDatapointCoverage", "MissingSource", "WrongSource", "MissingUnit",
            "WrongUnit", "MissingStatistic", "MissingObservation", "ActiveTraffic",
            "MissingDependencyScope", "IncompleteDependencyScope", "MissingProtection",
            "MissingRetention", "MissingNetworkUsageEvidence", "NetworkUsageSubjectMismatch",
            "RouteOrDisasterRecoveryNeed", "EndpointInUseOrExcluded", "priced", "unpriced",
            "PriceSkuAbsent", "protected", "retained"}
ResultDomain ==
    [id: IDs \cup {"none"}, status: Statuses, reason: Reasons,
     evidence: {"none", "bound"}, observed: {"zero", "active", "negative", "unknown"},
     amount_known: BOOLEAN,      amount: 0..36000, cleanup: {"none", "protected", "retained"},
     rate_identity: {"none", "T1/NAT-SKU.T1.SharedRate/SharedRate", "T1/NAT-SKU.T1.AlternativeRate/AlternativeRate", "T1/EP-SKU.T1.SharedRate/SharedRate"},
     quantity: 0..1440,
    provenance: {<<>>, <<"IndexedAwsRateIdentity", "T1/NAT-SKU.T1.SharedRate/SharedRate">>,
                 <<"IndexedAwsRateIdentity", "T1/NAT-SKU.T1.AlternativeRate/AlternativeRate">>,
                 <<"IndexedAwsRateIdentity", "T1/EP-SKU.T1.SharedRate/SharedRate">>}]

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ result \in ResultDomain

SelectedRateIdentityIsBound ==
    /\ (result.reason = "priced" =>
        /\ result.rate_identity # "none"
        /\ result.provenance = <<"IndexedAwsRateIdentity", result.rate_identity>>
        /\ result.quantity > 0
        /\ result.quantity = IndexedFixtureQuantity(Calls[IF phase = "done" THEN call ELSE call - 1]))
    /\ (result.reason = "priced" => result.amount = 32400 \/ result.amount = 7200 \/ result.amount = 14400 \/ result.amount = 36000)
    /\ (result.reason \in {"PriceSkuAbsent", "unpriced"} =>
        /\ result.rate_identity = "none"
        /\ result.provenance = <<>>
        /\ result.quantity = 0)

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
        /\ result.amount = result.quantity * (IF result.rate_identity = "T1/NAT-SKU.T1.AlternativeRate/AlternativeRate"
            THEN 50
            ELSE IF result.id = NatID THEN 45 ELSE 10)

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
    /\ result.amount = 32400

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
    /\ result.provenance = <<>>

EndpointFailureRecoveryAfterAdverseWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Calls[call - 1] = EndpointNonzeroTraffic
    /\ Calls[call] = EndpointZeroPriced
    /\ result = Evaluate(EndpointZeroPriced)
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "priced"
    /\ result.amount_known
    /\ result.amount = 1680

FailureRecoveryAfterAdverseWitness ==
    /\ Scenario = "failure"
    /\ phase = "ready"
    /\ call = 41
    /\ Calls[call - 1] = NatZeroPriced
    /\ result = Evaluate(NatZeroPriced)
    /\ result.id = NatID
    /\ result.status = "match"
    /\ result.reason = "priced"
    /\ result.amount_known
    /\ result.amount = 32400
RecoverySameRateWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 4
    /\ result.reason = "priced"
    /\ result = Evaluate(NatZeroPriced)
    /\ result.amount = 32400
    /\ result.rate_identity = "T1/NAT-SKU.T1.SharedRate/SharedRate"
    /\ result.provenance = <<"IndexedAwsRateIdentity", "T1/NAT-SKU.T1.SharedRate/SharedRate">>
    /\ result.amount_known
    /\ result.amount = 32400
    /\ result.provenance = <<"IndexedAwsRateIdentity", "T1/NAT-SKU.T1.SharedRate/SharedRate">>

RecoveryAlternativeRateWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 5
    /\ result.reason = "priced"
    /\ result.amount_known
    /\ result.amount = 36000
    /\ result.rate_identity = "T1/NAT-SKU.T1.AlternativeRate/AlternativeRate"
    /\ result.provenance = <<"IndexedAwsRateIdentity", "T1/NAT-SKU.T1.AlternativeRate/AlternativeRate">>

RecoveryMismatchedRateIsUnpricedWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 6
    /\ result.reason = "unpriced"
    /\ result.rate_identity = "none"
    /\ result.provenance = <<>>
    /\ ~result.amount_known


RecoveryEndpointSkuAbsentWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 9
    /\ result.amount = 0
    /\ result = Evaluate(EndpointSkuAbsent)
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "PriceSkuAbsent"
    /\ ~result.amount_known
    /\ result.rate_identity = "none"
    /\ result.provenance = <<>>
RecoveryEndpointAfterAdverseWitness ==
    /\ Scenario = "recovery"
    /\ phase = "ready"
    /\ call = 12
    /\ Calls[call - 2] = EndpointNonzeroTraffic
    /\ result = Evaluate(EndpointZeroPriced)
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "priced"
    /\ result.amount_known
    /\ result.amount = 7200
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
    /\ result.provenance = <<>>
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
    /\ result.provenance = <<>>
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
    /\ result.amount = 7200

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

EndpointMissingZonesWitness ==
    /\ Scenario = "zones"
    /\ phase = "ready"
    /\ call = 2
    /\ Calls[call - 1].endpoint_zone_evidence = EndpointZoneEvidence([account |-> "missing", region |-> "missing", resource_id |-> "missing"], {})
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "unpriced"
    /\ ~result.amount_known
    /\ result.amount = 0

EndpointZeroZonesWitness ==
    /\ Scenario = "zones"
    /\ phase = "ready"
    /\ call = IF Scenario = "zones" THEN 3 ELSE 41
    /\ Calls[call - 1].endpoint_zone_evidence = EndpointZoneEvidence(Subject(EndpointID), {})
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "unpriced"
    /\ ~result.amount_known
    /\ result.amount = 0

EndpointWrongZoneSubjectWitness ==
    /\ Scenario \in {"zones", "failure"}
    /\ phase = "ready"
    /\ call = IF Scenario = "zones" THEN 4 ELSE 41
    /\ IsEndpointZoneEvidence(Calls[call - 1].endpoint_zone_evidence)
    /\ Calls[call - 1].endpoint_zone_evidence.subject_key # Calls[call - 1].subject
    /\ Calls[call - 1].endpoint_zone_evidence.subject_key.resource_id = Calls[call - 1].subject.resource_id
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "unpriced"
    /\ ~result.amount_known
    /\ result.amount = 0
EndpointMultiZonesWitness ==
    /\ Scenario = "zones"
    /\ phase = "ready"
    /\ call = 6
    /\ Calls[call - 1].endpoint_zone_evidence = EndpointZoneEvidence(Subject(EndpointID), {"use1-az1", "use1-az2"})
    /\ Calls[call - 1].price.quantity = LookbackHours(EndpointID) * 2
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "priced"
    /\ result.amount_known
    /\ result.quantity = 1440
    /\ result.amount = 14400
EndpointZoneRecoveryWitness ==
    /\ Scenario = "zones"
    /\ phase = "done"
    /\ call = 7
    /\ Calls[call - 1] = EndpointNonzeroTraffic
    /\ Calls[call] = EndpointZeroPriced
    /\ Calls[call].endpoint_zone_evidence.subject_key = Calls[call].subject
    /\ result = Evaluate(EndpointZeroPriced)
    /\ result.id = EndpointID
    /\ result.status = "match"
    /\ result.reason = "priced"
    /\ result.amount_known
    /\ result.amount = 7200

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
NotReachedEndpointFailureRecoveryAfterAdverse == ~EndpointFailureRecoveryAfterAdverseWitness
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
NotReachedEndpointMissingZones == ~EndpointMissingZonesWitness
NotReachedEndpointZeroZones == ~EndpointZeroZonesWitness
NotReachedEndpointMultiZones == ~EndpointMultiZonesWitness
NotReachedEndpointWrongZoneSubject == ~EndpointWrongZoneSubjectWitness
NotReachedEndpointZoneRecovery == ~EndpointZoneRecoveryWitness

NetworkNatMissingEvidenceWitness ==
    /\ Scenario = "network"
    /\ phase = "ready"
    /\ call = 2
    /\ result.id = NatID
    /\ result.status = "unknown"
    /\ result.reason = "MissingNetworkUsageEvidence"
    /\ ~result.amount_known

NetworkNatForeignUsageWitness ==
    /\ Scenario = "network"
    /\ phase = "ready"
    /\ call = 3
    /\ result.id = NatID
    /\ result.status = "unknown"
    /\ result.reason = "NetworkUsageSubjectMismatch"
    /\ ~result.amount_known

NetworkNatRouteOrDrNeedWitness ==
    /\ Scenario = "network"
    /\ phase = "ready"
    /\ call = 4
    /\ result.id = NatID
    /\ result.status = "no-match"
    /\ result.reason = "RouteOrDisasterRecoveryNeed"
    /\ ~result.amount_known

NetworkEndpointMissingEvidenceWitness ==
    /\ Scenario = "network"
    /\ phase = "ready"
    /\ call = 5
    /\ result.id = EndpointID
    /\ result.status = "unknown"
    /\ result.reason = "MissingNetworkUsageEvidence"
    /\ ~result.amount_known

NetworkEndpointInUseWitness ==
    /\ Scenario = "network"
    /\ phase = "done"
    /\ call = 5
    /\ result.id = EndpointID
    /\ result.status = "no-match"
    /\ result.reason = "EndpointInUseOrExcluded"
    /\ ~result.amount_known

NotReachedNetworkNatMissingEvidence == ~NetworkNatMissingEvidenceWitness
NotReachedNetworkNatForeignUsage == ~NetworkNatForeignUsageWitness
NotReachedNetworkNatRouteOrDrNeed == ~NetworkNatRouteOrDrNeedWitness
NotReachedNetworkEndpointMissingEvidence == ~NetworkEndpointMissingEvidenceWitness
NotReachedNetworkEndpointInUse == ~NetworkEndpointInUseWitness
====
