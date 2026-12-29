#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::waste::wnetwork02;
use inventory_assessment::waste::wnetwork02::{
    Assessment, AssessmentInput, AwsSource, BatchError, CheckId, CleanupBlock, Currency,
    DependencyScope, Evaluation, Interval, Match, MetricEvidence, MetricName, MetricNamespace,
    MetricSample, NetworkKind, NoMatchReason, Observation, PriceComponent, PriceComponentId,
    PriceDecision, PriceProvenance, PriceSource, Protection, Retention, Statistic, Subject, Unit,
    UnknownReason, UnpricedReason, assess, assess_batch, evaluate as evaluate_subject, policy,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_core::record::{ContentHash, FieldId, Key, Record, Value};
use inventory_read::StoredResource;
use std::collections::BTreeMap;

const NAT: CheckId = CheckId::NatSustainedZeroTraffic;
const ENDPOINT: CheckId = CheckId::EndpointSustainedZeroTraffic;
const SUBJECT: Subject<'static> = Subject {
    account: "123456789012",
    region: "us-east-1",
    resource_id: "nat-0123456789abcdef0",
};

const fn timestamp_series<const N: usize>(start_hour: i64, period_seconds: i64) -> [i64; N] {
    let mut timestamps = [0; N];
    let mut index = 0;
    while index < N {
        timestamps[index] = start_hour * 3600 + index as i64 * period_seconds;
        index += 1;
    }
    timestamps
}

static NAT_TIMESTAMPS: [i64; 720] = timestamp_series(100, 3600);
static ENDPOINT_TIMESTAMPS: [i64; 720] = timestamp_series(100, 3600);

fn observed_timestamps(id: CheckId) -> &'static [i64] {
    match id {
        NAT => &NAT_TIMESTAMPS,
        ENDPOINT => &ENDPOINT_TIMESTAMPS,
    }
}

fn kind(id: CheckId) -> NetworkKind {
    match id {
        NAT => NetworkKind::NatGateway,
        ENDPOINT => NetworkKind::VpcEndpoint,
    }
}

fn interval(id: CheckId) -> Interval {
    Interval {
        start_hour: 100,
        end_hour: 100 + policy(id).lookback_hours,
    }
}

fn evaluate<'a>(
    id: CheckId,
    observation: Observation<'a>,
    price: Option<PriceComponent>,
) -> Evaluation<'a> {
    evaluate_subject(id, SUBJECT, observation, price)
}

fn sample_for_subject(
    subject: Subject<'static>,
    id: CheckId,
    name: MetricName,
    bytes: i128,
) -> MetricSample<'static> {
    MetricSample {
        namespace: Some(match id {
            NAT => MetricNamespace::NatGateway,
            ENDPOINT => MetricNamespace::PrivateLinkEndpoints,
        }),
        name: Some(name),
        account: Some(subject.account),
        region: Some(subject.region),
        resource_id: Some(subject.resource_id),
        datapoint_count: u64::try_from(policy(id).lookback_hours).ok(),
        period_seconds: Some(3600),
        observed_timestamps: Some(observed_timestamps(id)),
        source: Some(AwsSource::CloudWatch),
        unit: Some(match name {
            MetricName::BytesInFromSource
            | MetricName::BytesInFromDestination
            | MetricName::BytesOutToSource
            | MetricName::BytesOutToDestination
            | MetricName::BytesProcessed => Unit::Bytes,
            MetricName::ActiveConnectionCount | MetricName::RequestCount => Unit::Count,
            MetricName::Other => Unit::Other,
        }),
        statistic: Some(match name {
            MetricName::ActiveConnectionCount => Statistic::Average,
            _ => Statistic::Sum,
        }),
        interval: Some(interval(id)),
        observed_value: Some(bytes),
    }
}

fn sample(id: CheckId, name: MetricName, bytes: i128) -> MetricSample<'static> {
    sample_for_subject(SUBJECT, id, name, bytes)
}

fn with_coverage<'a>(
    sample: MetricSample<'a>,
    period_seconds: u64,
    observed_timestamps: &'a [i64],
) -> MetricSample<'a> {
    MetricSample {
        datapoint_count: u64::try_from(observed_timestamps.len()).ok(),
        period_seconds: Some(period_seconds),
        observed_timestamps: Some(observed_timestamps),
        ..sample
    }
}

fn nat_metrics(_id: CheckId, samples: [MetricSample; 5]) -> MetricEvidence {
    let [
        bytes_in_from_source,
        bytes_in_from_destination,
        bytes_out_to_source,
        bytes_out_to_destination,
        active_connection_count,
    ] = samples;
    MetricEvidence::Nat {
        bytes_in_from_source: Some(bytes_in_from_source),
        bytes_in_from_destination: Some(bytes_in_from_destination),
        bytes_out_to_source: Some(bytes_out_to_source),
        bytes_out_to_destination: Some(bytes_out_to_destination),
        active_connection_count: Some(active_connection_count),
    }
}

fn metrics_for_subject(
    id: CheckId,
    subject: Subject<'static>,
    bytes: i128,
) -> MetricEvidence<'static> {
    match id {
        NAT => nat_metrics(
            id,
            [
                sample_for_subject(subject, id, MetricName::BytesInFromSource, bytes),
                sample_for_subject(subject, id, MetricName::BytesInFromDestination, bytes),
                sample_for_subject(subject, id, MetricName::BytesOutToSource, bytes),
                sample_for_subject(subject, id, MetricName::BytesOutToDestination, bytes),
                sample_for_subject(subject, id, MetricName::ActiveConnectionCount, bytes),
            ],
        ),
        ENDPOINT => MetricEvidence::Endpoint {
            bytes_processed: Some(sample_for_subject(
                subject,
                id,
                MetricName::BytesProcessed,
                bytes,
            )),
            request_count: Some(sample_for_subject(
                subject,
                id,
                MetricName::RequestCount,
                bytes,
            )),
        },
    }
}

fn metrics(id: CheckId, bytes: i128) -> MetricEvidence<'static> {
    metrics_for_subject(id, SUBJECT, bytes)
}

fn fixture_resource_for(
    subject: Subject<'_>,
    kind: &str,
    id: &str,
    record: Record,
) -> StoredResource {
    StoredResource {
        key: ResourceKey {
            account: AccountId::parse(subject.account).expect("fixture account is valid"),
            region: Region::parse(subject.region).expect("fixture region is valid"),
            kind: Kind::parse(kind).expect("fixture kind is valid"),
            id: ResourceId::parse(id).expect("fixture resource ID is valid"),
        },
        name: None,
        content_hash: ContentHash::from_bytes([0; 32]),
        record,
        first_seen_ms: 0,
        last_changed_ms: 0,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    }
}

fn fixture_resource(kind: &str, id: &str, record: Record) -> StoredResource {
    fixture_resource_for(SUBJECT, kind, id, record)
}

fn endpoint_zone_evidence(
    subject: Subject<'static>,
    subnet_zone_pairs: &[(&str, &str)],
) -> wnetwork02::EndpointZoneEvidence<'static> {
    let subnet_ids_field = FieldId::new(1).expect("fixture field ID is valid");
    let subnet_zone_field = FieldId::new(2).expect("fixture field ID is valid");
    let endpoint_record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(subnet_ids_field),
        Value::List(
            subnet_zone_pairs
                .iter()
                .map(|(subnet_id, _)| Value::Text((*subnet_id).to_owned()))
                .collect(),
        ),
    )])))
    .expect("fixture endpoint record encodes");
    let endpoint = fixture_resource_for(
        subject,
        "AWS::EC2::VPCEndpoint",
        subject.resource_id,
        endpoint_record,
    );
    let subnets: Vec<_> = subnet_zone_pairs
        .iter()
        .map(|(subnet_id, zone)| {
            let record = Record::encode(&Value::Map(BTreeMap::from([(
                Key::Field(subnet_zone_field),
                Value::Text((*zone).to_owned()),
            )])))
            .expect("fixture subnet record encodes");
            fixture_resource_for(subject, "AWS::EC2::Subnet", subnet_id, record)
        })
        .collect();
    let subnet_refs: Vec<_> = subnets.iter().collect();
    wnetwork02::EndpointZoneEvidence::from_inventory(
        &endpoint,
        subject,
        subnet_ids_field,
        &subnet_refs,
        subnet_zone_field,
    )
    .expect("fixture endpoint joins all subnet inventory zones")
}
fn observation_for_subject(id: CheckId, subject: Subject<'static>) -> Observation<'static> {
    Observation {
        kind: Some(kind(id)),
        deployed: Some(true),
        interval: Some(interval(id)),
        metrics: Some(metrics_for_subject(id, subject, 0)),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Some(Protection::None),
        retention: Some(Retention::None),
        endpoint_zones: (id == ENDPOINT)
            .then(|| endpoint_zone_evidence(subject, &[("subnet-0123456789abcdef0", "use1-az1")])),
        network_usage: Some(wnetwork02::NetworkUsageEvidence {
            subject,
            no_route_or_dr_need: Some(true),
            no_service_consumer_or_route: Some(true),
            not_shared: Some(true),
            no_private_dns: Some(true),
            not_standby: Some(true),
        }),
    }
}

fn observation(id: CheckId) -> Observation<'static> {
    observation_for_subject(id, SUBJECT)
}

fn endpoint_observation_with_sample<'a>(sample: MetricSample<'a>) -> Observation<'a> {
    Observation {
        metrics: Some(MetricEvidence::Endpoint {
            bytes_processed: Some(sample),
            request_count: Some(sample_for_subject(
                SUBJECT,
                ENDPOINT,
                MetricName::RequestCount,
                0,
            )),
        }),
        ..observation(ENDPOINT)
    }
}

fn price(id: CheckId) -> PriceComponent {
    PriceComponent {
        component: match id {
            NAT => PriceComponentId::NatGatewayHours,
            ENDPOINT => PriceComponentId::VpcEndpointHours,
        },
        quantity: match i128::from(policy(id).lookback_hours).checked_mul(10_000_000_000) {
            Some(quantity) => quantity,
            None => {
                assert!(false, "fixed test quantity fits scaled i128");
                0
            }
        },
        rate_minor_per_hour: 100,
        currency: Currency::Usd,
        unit: Unit::Hours,
        interval: interval(id),
        source: PriceSource::AwsPriceList,
        provenance: Some(PriceProvenance::IndexedAwsRate),
    }
}

fn expected_savings(id: CheckId) -> i128 {
    match i128::from(policy(id).lookback_hours).checked_mul(100) {
        Some(savings) => savings,
        None => {
            assert!(false, "fixed test savings fit i128");
            0
        }
    }
}

fn input_for_subject(id: CheckId, subject: Subject<'static>) -> AssessmentInput<'static> {
    AssessmentInput {
        id,
        subject,
        observation: observation_for_subject(id, subject),
        price: Some(price(id)),
    }
}

fn input(id: CheckId) -> AssessmentInput<'static> {
    input_for_subject(id, SUBJECT)
}

fn assert_isolated_match(id: CheckId, result: Evaluation<'static>) {
    let Evaluation::Match(matched) = result else {
        assert!(false, "expected isolated match for {id:?}, got {result:?}");
        return;
    };
    assert_eq!(matched.id, id);
    assert_eq!(matched.evidence.kind, kind(id));
    assert_eq!(matched.evidence.observed_value, 0);
    assert_eq!(matched.decision, PriceDecision::Priced(price(id)));
    assert_eq!(result.savings_minor(), Some(expected_savings(id)));
}

#[test]
fn each_id_isolates_its_own_deployed_example_through_public_api() {
    for id in [NAT, ENDPOINT] {
        assert_isolated_match(id, evaluate(id, observation(id), Some(price(id))));
        let assessment = assess(input(id));
        let Assessment::Match { subject, matched } = assessment else {
            assert!(false, "public consumer did not return a match");
            continue;
        };
        assert_eq!(subject, SUBJECT);
        assert_eq!(matched.id, id);
        assert!(matched.evidence.deployed);
        assert_eq!(matched.evidence.source, AwsSource::CloudWatch);
        assert_eq!(matched.evidence.unit, Unit::Bytes);
        assert_eq!(matched.evidence.interval, interval(id));
        assert_eq!(matched.evidence.dependency_scope, DependencyScope::Complete);
        assert_eq!(matched.decision, PriceDecision::Priced(price(id)));

        let other = if id == NAT { ENDPOINT } else { NAT };
        assert_eq!(
            evaluate(other, observation(id), Some(price(id))),
            Evaluation::NoMatch(NoMatchReason::IneligibleKind),
        );
    }
}

#[test]
fn every_nat_direction_is_required_and_any_active_series_rejects_the_match() {
    for index in 0..4 {
        let mut missing = observation(NAT);
        missing.metrics = Some(match index {
            0 => MetricEvidence::Nat {
                bytes_in_from_source: None,
                bytes_in_from_destination: Some(sample(NAT, MetricName::BytesInFromDestination, 0)),
                bytes_out_to_source: Some(sample(NAT, MetricName::BytesOutToSource, 0)),
                bytes_out_to_destination: Some(sample(NAT, MetricName::BytesOutToDestination, 0)),
                active_connection_count: Some(sample(NAT, MetricName::ActiveConnectionCount, 0)),
            },
            1 => MetricEvidence::Nat {
                bytes_in_from_source: Some(sample(NAT, MetricName::BytesInFromSource, 0)),
                bytes_in_from_destination: None,
                bytes_out_to_source: Some(sample(NAT, MetricName::BytesOutToSource, 0)),
                bytes_out_to_destination: Some(sample(NAT, MetricName::BytesOutToDestination, 0)),
                active_connection_count: Some(sample(NAT, MetricName::ActiveConnectionCount, 0)),
            },
            2 => MetricEvidence::Nat {
                bytes_in_from_source: Some(sample(NAT, MetricName::BytesInFromSource, 0)),
                bytes_in_from_destination: Some(sample(NAT, MetricName::BytesInFromDestination, 0)),
                bytes_out_to_source: None,
                bytes_out_to_destination: Some(sample(NAT, MetricName::BytesOutToDestination, 0)),
                active_connection_count: Some(sample(NAT, MetricName::ActiveConnectionCount, 0)),
            },
            _ => MetricEvidence::Nat {
                bytes_in_from_source: Some(sample(NAT, MetricName::BytesInFromSource, 0)),
                bytes_in_from_destination: Some(sample(NAT, MetricName::BytesInFromDestination, 0)),
                bytes_out_to_source: Some(sample(NAT, MetricName::BytesOutToSource, 0)),
                bytes_out_to_destination: None,
                active_connection_count: Some(sample(NAT, MetricName::ActiveConnectionCount, 0)),
            },
        });
        assert_eq!(
            evaluate(NAT, missing, Some(price(NAT))),
            Evaluation::Unknown(UnknownReason::MissingObservation)
        );

        let mut samples = [
            sample(NAT, MetricName::BytesInFromSource, 0),
            sample(NAT, MetricName::BytesInFromDestination, 0),
            sample(NAT, MetricName::BytesOutToSource, 0),
            sample(NAT, MetricName::BytesOutToDestination, 0),
            sample(NAT, MetricName::ActiveConnectionCount, 0),
        ];
        let Some(sample) = samples.get_mut(index) else {
            assert!(false, "test index must select a NAT metric sample");
            return;
        };
        sample.observed_value = Some(1);
        let mut active = observation(NAT);
        active.metrics = Some(nat_metrics(NAT, samples));
        assert_eq!(
            evaluate(NAT, active, Some(price(NAT))),
            Evaluation::NoMatch(NoMatchReason::ActiveTraffic)
        );
    }
}

#[test]
fn missing_or_adverse_network_reference_evidence_is_non_actionable() {
    let mut missing = observation(NAT);
    missing.network_usage = None;
    assert_eq!(
        evaluate(NAT, missing, Some(price(NAT))),
        Evaluation::Unknown(UnknownReason::MissingNetworkUsageEvidence)
    );

    let mut nat_required = observation(NAT);
    if let Some(usage) = nat_required.network_usage.as_mut() {
        usage.no_route_or_dr_need = Some(false);
    }
    assert_eq!(
        evaluate(NAT, nat_required, Some(price(NAT))),
        Evaluation::NoMatch(NoMatchReason::RouteOrDisasterRecoveryNeed)
    );

    for field in 0..4 {
        let mut endpoint = observation(ENDPOINT);
        if let Some(usage) = endpoint.network_usage.as_mut() {
            match field {
                0 => usage.no_service_consumer_or_route = Some(false),
                1 => usage.not_shared = Some(false),
                2 => usage.no_private_dns = Some(false),
                _ => usage.not_standby = Some(false),
            }
        }
        assert_eq!(
            evaluate(ENDPOINT, endpoint, Some(price(ENDPOINT))),
            Evaluation::NoMatch(NoMatchReason::EndpointInUseOrExcluded)
        );
    }

    for field in 0..4 {
        let mut endpoint = observation(ENDPOINT);
        if let Some(usage) = endpoint.network_usage.as_mut() {
            match field {
                0 => usage.no_service_consumer_or_route = None,
                1 => usage.not_shared = None,
                2 => usage.no_private_dns = None,
                _ => usage.not_standby = None,
            }
        }
        assert_eq!(
            evaluate(ENDPOINT, endpoint, Some(price(ENDPOINT))),
            Evaluation::Unknown(UnknownReason::MissingNetworkUsageEvidence)
        );
    }
}

#[test]
fn nat_route_flag_absent_or_network_usage_from_another_subject_is_non_actionable() {
    let mut route_unknown = observation(NAT);
    if let Some(usage) = route_unknown.network_usage.as_mut() {
        usage.no_route_or_dr_need = None;
    }
    let result = evaluate(NAT, route_unknown, Some(price(NAT)));
    assert_eq!(
        result,
        Evaluation::Unknown(UnknownReason::MissingNetworkUsageEvidence)
    );
    assert_eq!(result.savings_minor(), None);

    let foreign_subjects = [
        Subject {
            account: "210987654321",
            ..SUBJECT
        },
        Subject {
            region: "us-west-2",
            ..SUBJECT
        },
        Subject {
            resource_id: "nat-9876543210fedcba0",
            ..SUBJECT
        },
    ];
    for id in [NAT, ENDPOINT] {
        for foreign in foreign_subjects {
            let mut obs = observation(id);
            if let Some(usage) = obs.network_usage.as_mut() {
                usage.subject = foreign;
            }
            let result = evaluate(id, obs, Some(price(id)));
            assert_eq!(
                result,
                Evaluation::Unknown(UnknownReason::NetworkUsageSubjectMismatch)
            );
            assert_eq!(result.savings_minor(), None);
        }
    }
}

#[test]
fn missing_connection_or_request_metric_is_not_assessed() {
    let mut nat = observation(NAT);
    if let Some(MetricEvidence::Nat {
        active_connection_count,
        ..
    }) = nat.metrics.as_mut()
    {
        *active_connection_count = None;
    }
    assert_eq!(
        evaluate(NAT, nat, Some(price(NAT))),
        Evaluation::Unknown(UnknownReason::MissingObservation)
    );

    let mut endpoint = observation(ENDPOINT);
    if let Some(MetricEvidence::Endpoint { request_count, .. }) = endpoint.metrics.as_mut() {
        *request_count = None;
    }
    assert_eq!(
        evaluate(ENDPOINT, endpoint, Some(price(ENDPOINT))),
        Evaluation::Unknown(UnknownReason::MissingObservation)
    );
}

#[test]
fn one_active_connection_or_one_endpoint_request_prevents_zero_traffic_match() {
    let mut nat = observation(NAT);
    nat.metrics = Some(nat_metrics(
        NAT,
        [
            sample(NAT, MetricName::BytesInFromSource, 0),
            sample(NAT, MetricName::BytesInFromDestination, 0),
            sample(NAT, MetricName::BytesOutToSource, 0),
            sample(NAT, MetricName::BytesOutToDestination, 0),
            sample(NAT, MetricName::ActiveConnectionCount, 1),
        ],
    ));
    assert_eq!(
        evaluate(NAT, nat, Some(price(NAT))),
        Evaluation::NoMatch(NoMatchReason::ActiveTraffic)
    );

    let mut endpoint = observation(ENDPOINT);
    if let Some(MetricEvidence::Endpoint { request_count, .. }) = endpoint.metrics.as_mut() {
        *request_count = Some(sample(ENDPOINT, MetricName::RequestCount, 1));
    }
    assert_eq!(
        evaluate(ENDPOINT, endpoint, Some(price(ENDPOINT))),
        Evaluation::NoMatch(NoMatchReason::ActiveTraffic)
    );
}

#[test]
fn metric_identity_source_unit_statistic_and_full_interval_are_bound() {
    let mutations: [(UnknownReason, u8); 6] = [
        (UnknownReason::MissingMetricIdentity, 0),
        (UnknownReason::MetricIdentityMismatch, 1),
        (UnknownReason::MissingSource, 2),
        (UnknownReason::MissingUnit, 3),
        (UnknownReason::MissingStatistic, 4),
        (UnknownReason::ObservationIntervalMismatch, 5),
    ];
    for (reason, field) in mutations {
        let mut changed = sample(ENDPOINT, MetricName::BytesProcessed, 0);
        match field {
            0 => changed.namespace = None,
            1 => changed.name = Some(MetricName::BytesInFromSource),
            2 => changed.source = None,
            3 => changed.unit = None,
            4 => changed.statistic = None,
            5 => {
                changed.interval = Some(Interval {
                    start_hour: 101,
                    end_hour: 821,
                })
            }
            _ => unreachable!(),
        }
        let mut invalid = observation(ENDPOINT);
        invalid.metrics = Some(MetricEvidence::Endpoint {
            bytes_processed: Some(changed),
            request_count: Some(sample(ENDPOINT, MetricName::RequestCount, 0)),
        });
        assert_eq!(
            evaluate(ENDPOINT, invalid, Some(price(ENDPOINT))),
            Evaluation::Unknown(reason)
        );
    }

    for (reason, mutate) in [
        (UnknownReason::MissingMetricAccount, 0),
        (UnknownReason::MetricAccountMismatch, 1),
        (UnknownReason::MissingMetricRegion, 2),
        (UnknownReason::MetricRegionMismatch, 3),
    ] {
        let mut changed = sample(ENDPOINT, MetricName::BytesProcessed, 0);
        match mutate {
            0 => changed.account = None,
            1 => changed.account = Some("210987654321"),
            2 => changed.region = None,
            _ => changed.region = Some("us-west-2"),
        }
        let mut invalid = observation(ENDPOINT);
        invalid.metrics = Some(MetricEvidence::Endpoint {
            bytes_processed: Some(changed),
            request_count: Some(sample(ENDPOINT, MetricName::RequestCount, 0)),
        });
        assert_eq!(
            evaluate(ENDPOINT, invalid, Some(price(ENDPOINT))),
            Evaluation::Unknown(reason)
        );
    }

    let mut wrong_namespace = sample(ENDPOINT, MetricName::BytesProcessed, 0);
    wrong_namespace.namespace = Some(MetricNamespace::NatGateway);
    let mut invalid = observation(ENDPOINT);
    invalid.metrics = Some(MetricEvidence::Endpoint {
        bytes_processed: Some(wrong_namespace),
        request_count: Some(sample(ENDPOINT, MetricName::RequestCount, 0)),
    });
    assert_eq!(
        evaluate(ENDPOINT, invalid, Some(price(ENDPOINT))),
        Evaluation::Unknown(UnknownReason::MetricIdentityMismatch)
    );

    let mut wrong_scope = observation(NAT);
    wrong_scope.metrics = Some(MetricEvidence::Endpoint {
        bytes_processed: Some(sample(NAT, MetricName::BytesProcessed, 0)),
        request_count: Some(sample(NAT, MetricName::RequestCount, 0)),
    });
    assert_eq!(
        evaluate(NAT, wrong_scope, Some(price(NAT))),
        Evaluation::Unknown(UnknownReason::MetricScopeMismatch)
    );
}

#[test]
fn metric_resource_and_datapoint_coverage_are_bound_to_the_subject() {
    for id in [NAT, ENDPOINT] {
        let other = Subject {
            resource_id: "another-resource",
            ..SUBJECT
        };
        let wrong_resource = observation_for_subject(id, other);
        assert_eq!(
            evaluate_subject(id, SUBJECT, wrong_resource, Some(price(id))),
            Evaluation::Unknown(UnknownReason::MetricResourceMismatch),
        );

        let mut missing_resource = observation(id);
        match missing_resource.metrics.as_mut() {
            Some(MetricEvidence::Nat {
                bytes_in_from_source,
                ..
            }) => {
                let Some(sample) = bytes_in_from_source.as_mut() else {
                    assert!(false, "fixture NAT sample is present");
                    return;
                };
                sample.resource_id = None;
            }
            Some(MetricEvidence::Endpoint {
                bytes_processed, ..
            }) => {
                let Some(sample) = bytes_processed.as_mut() else {
                    assert!(false, "fixture endpoint sample is present");
                    return;
                };
                sample.resource_id = None;
            }
            None => {
                assert!(false, "fixture metrics are present");
                return;
            }
        }
        assert_eq!(
            evaluate(id, missing_resource, Some(price(id))),
            Evaluation::Unknown(UnknownReason::MissingMetricResource),
        );

        let expected_count = u64::try_from(policy(id).lookback_hours).ok();
        let below_expected_count = expected_count.and_then(|count| count.checked_sub(1));
        let too_many = expected_count.and_then(|count| count.checked_add(1));
        for (count, reason) in [
            (None, UnknownReason::MissingDatapointCoverage),
            (Some(0), UnknownReason::IncompleteDatapointCoverage),
            (
                below_expected_count,
                UnknownReason::IncompleteDatapointCoverage,
            ),
            (too_many, UnknownReason::IncompleteDatapointCoverage),
        ] {
            let mut incomplete = observation(id);
            match incomplete.metrics.as_mut() {
                Some(MetricEvidence::Nat {
                    bytes_in_from_source,
                    ..
                }) => {
                    let Some(sample) = bytes_in_from_source.as_mut() else {
                        assert!(false, "fixture NAT sample is present");
                        return;
                    };
                    sample.datapoint_count = count;
                }
                Some(MetricEvidence::Endpoint {
                    bytes_processed, ..
                }) => {
                    let Some(sample) = bytes_processed.as_mut() else {
                        assert!(false, "fixture endpoint sample is present");
                        return;
                    };
                    sample.datapoint_count = count;
                }
                None => {
                    assert!(false, "fixture metrics are present");
                    return;
                }
            }
            assert_eq!(
                evaluate(id, incomplete, Some(price(id))),
                Evaluation::Unknown(reason)
            );
        }

        let valid_for_other = observation_for_subject(id, other);
        assert!(matches!(
            evaluate_subject(id, other, valid_for_other, Some(price(id))),
            Evaluation::Match(_),
        ));
    }
}

#[test]
fn nat_coverage_rejects_incomplete_series_individually() {
    let valid = observation(NAT);
    let mut variants = [
        MetricName::BytesInFromSource,
        MetricName::BytesInFromDestination,
        MetricName::BytesOutToSource,
        MetricName::BytesOutToDestination,
        MetricName::ActiveConnectionCount,
    ]
    .map(|name| {
        let mut changed = valid;
        let Some(MetricEvidence::Nat {
            bytes_in_from_source,
            bytes_in_from_destination,
            bytes_out_to_source,
            bytes_out_to_destination,
            active_connection_count,
        }) = changed.metrics.as_mut()
        else {
            assert!(false, "NAT fixture must use all four metric series");
            return changed;
        };
        if name == MetricName::ActiveConnectionCount {
            let Some(connections) = active_connection_count.as_mut() else {
                assert!(false, "NAT connection metric is present");
                return changed;
            };
            connections.datapoint_count = Some(719);
            return changed;
        }
        let sample = match name {
            MetricName::BytesInFromSource => bytes_in_from_source,
            MetricName::BytesInFromDestination => bytes_in_from_destination,
            MetricName::BytesOutToSource => bytes_out_to_source,
            MetricName::BytesOutToDestination => bytes_out_to_destination,
            _ => {
                assert!(false, "selected series is a required NAT metric");
                return changed;
            }
        };
        let Some(sample) = sample.as_mut() else {
            assert!(false, "every required NAT metric is present");
            return changed;
        };
        sample.datapoint_count = Some(719);
        changed
    });

    for incomplete in &mut variants {
        let result = evaluate_subject(NAT, SUBJECT, *incomplete, Some(price(NAT)));
        assert_eq!(
            result,
            Evaluation::Unknown(UnknownReason::IncompleteDatapointCoverage)
        );
        assert_eq!(result.savings_minor(), None);
        let assessed = assess(AssessmentInput {
            observation: *incomplete,
            ..input(NAT)
        });
        assert!(matches!(
            assessed,
            Assessment::Unknown {
                reason: UnknownReason::IncompleteDatapointCoverage,
                ..
            }
        ));
        assert_eq!(assessed.savings_minor(), None);
    }
}

#[test]
fn endpoint_missing_or_zero_availability_zones_never_proves_a_billable_endpoint() {
    let mut missing = observation(ENDPOINT);
    missing.endpoint_zones = None;
    let Evaluation::Match(matched) = evaluate(ENDPOINT, missing, Some(price(ENDPOINT))) else {
        assert!(
            false,
            "valid traffic with missing zone evidence remains a match"
        );
        return;
    };
    assert_eq!(
        matched.decision,
        PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity)
    );
    assert_eq!(matched.decision_savings(), None);
}

fn assert_nat_incomplete_coverage_leaves_no_savings(name: MetricName, timestamps: &[i64]) {
    let base = observation(NAT);
    let Some(MetricEvidence::Nat {
        bytes_in_from_source,
        bytes_in_from_destination,
        bytes_out_to_source,
        bytes_out_to_destination,
        active_connection_count,
    }) = base.metrics
    else {
        assert!(
            false,
            "NAT fixture must use all four byte series and connections"
        );
        return;
    };
    let selected = match name {
        MetricName::BytesInFromSource => bytes_in_from_source,
        MetricName::BytesInFromDestination => bytes_in_from_destination,
        MetricName::BytesOutToSource => bytes_out_to_source,
        MetricName::BytesOutToDestination => bytes_out_to_destination,
        MetricName::ActiveConnectionCount => active_connection_count,
        _ => {
            assert!(false, "selected series is a required NAT metric");
            return;
        }
    };
    let Some(mut selected) = selected else {
        assert!(false, "selected NAT sample must be present");
        return;
    };
    selected = with_coverage(selected, 3600, timestamps);
    let mut changed = base;
    let Some(MetricEvidence::Nat {
        bytes_in_from_source,
        bytes_in_from_destination,
        bytes_out_to_source,
        bytes_out_to_destination,
        active_connection_count,
    }) = changed.metrics.as_mut()
    else {
        assert!(
            false,
            "NAT fixture must use all four byte series and connections"
        );
        return;
    };
    match name {
        MetricName::BytesInFromSource => *bytes_in_from_source = Some(selected),
        MetricName::BytesInFromDestination => *bytes_in_from_destination = Some(selected),
        MetricName::BytesOutToSource => *bytes_out_to_source = Some(selected),
        MetricName::BytesOutToDestination => *bytes_out_to_destination = Some(selected),
        MetricName::ActiveConnectionCount => *active_connection_count = Some(selected),
        _ => {
            assert!(false, "selected series is a required NAT metric");
            return;
        }
    }
    let result = evaluate(NAT, changed, Some(price(NAT)));
    assert_eq!(
        result,
        Evaluation::Unknown(UnknownReason::IncompleteDatapointCoverage)
    );
    assert_eq!(result.savings_minor(), None);
    let assessed = assess(AssessmentInput {
        observation: changed,
        ..input(NAT)
    });
    assert!(matches!(
        assessed,
        Assessment::Unknown {
            reason: UnknownReason::IncompleteDatapointCoverage,
            ..
        }
    ));
    assert_eq!(assessed.savings_minor(), None);
}

#[test]
fn nat_coverage_rejects_gapped_and_duplicate_series_with_no_savings() {
    for name in [
        MetricName::BytesInFromSource,
        MetricName::BytesInFromDestination,
        MetricName::BytesOutToSource,
        MetricName::BytesOutToDestination,
        MetricName::ActiveConnectionCount,
    ] {
        let mut gapped = NAT_TIMESTAMPS.to_vec();
        for timestamp in gapped.iter_mut().skip(40) {
            *timestamp = timestamp.saturating_add(3600);
        }
        assert_nat_incomplete_coverage_leaves_no_savings(name, &gapped);

        let mut duplicated = NAT_TIMESTAMPS.to_vec();
        if let Some(previous) = duplicated.get(39).copied() {
            if let Some(current) = duplicated.get_mut(40) {
                *current = previous;
            }
        }
        assert_nat_incomplete_coverage_leaves_no_savings(name, &duplicated);
    }
}

#[test]
fn endpoint_zone_evidence_cannot_be_reused_across_accounts_with_same_resource_id() {
    let endpoint_a = Subject {
        account: "123456789012",
        region: "us-east-1",
        resource_id: "vpce-0123456789abcdef0",
    };
    let endpoint_b = Subject {
        account: "210987654321",
        region: "us-east-1",
        resource_id: endpoint_a.resource_id,
    };
    let valid_b = assess(input_for_subject(ENDPOINT, endpoint_b));
    assert_eq!(valid_b.savings_minor(), Some(expected_savings(ENDPOINT)));
    let evidence_a = endpoint_zone_evidence(
        endpoint_a,
        &[
            ("subnet-0123456789abcdef0", "use1-az1"),
            ("subnet-1123456789abcdef0", "use1-az2"),
        ],
    );
    let endpoint_b_observation = Observation {
        endpoint_zones: Some(evidence_a),
        ..observation_for_subject(ENDPOINT, endpoint_b)
    };
    let rejected = evaluate_subject(
        ENDPOINT,
        endpoint_b,
        endpoint_b_observation,
        Some(price(ENDPOINT)),
    );
    assert!(matches!(
        rejected,
        Evaluation::Match(Match {
            decision: PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity),
            ..
        })
    ));
    assert_eq!(rejected.savings_minor(), None);
    let result = assess(AssessmentInput {
        id: ENDPOINT,
        subject: endpoint_b,
        observation: endpoint_b_observation,
        price: Some(price(ENDPOINT)),
    });
    assert!(matches!(
        result,
        Assessment::Match {
            matched: Match {
                decision: PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity),
                ..
            },
            ..
        }
    ));
    assert_eq!(result.savings_minor(), None);
    let recovered_b = assess(input_for_subject(ENDPOINT, endpoint_b));
    assert_eq!(
        recovered_b.savings_minor(),
        Some(expected_savings(ENDPOINT))
    );
}

#[test]
fn coverage_uses_period_and_observed_timestamps_not_datapoint_count_alone() {
    let hours = 720usize;
    let start = 100 * 3600;

    let clustered = vec![start; hours];
    let clustered_sample = with_coverage(
        sample(ENDPOINT, MetricName::BytesProcessed, 0),
        3600,
        &clustered,
    );
    assert_eq!(
        evaluate(
            ENDPOINT,
            endpoint_observation_with_sample(clustered_sample),
            Some(price(ENDPOINT))
        ),
        Evaluation::Unknown(UnknownReason::IncompleteDatapointCoverage),
    );

    let mut gapped = ENDPOINT_TIMESTAMPS.to_vec();
    let Some(timestamp) = gapped.get_mut(40) else {
        assert!(false, "gapped fixture must contain sample 40");
        return;
    };
    let Some(gapped_timestamp) = timestamp.checked_add(3600) else {
        assert!(false, "fixed fixture timestamp must not overflow");
        return;
    };
    *timestamp = gapped_timestamp;
    let gapped_sample = with_coverage(
        sample(ENDPOINT, MetricName::BytesProcessed, 0),
        3600,
        &gapped,
    );
    assert_eq!(
        evaluate(
            ENDPOINT,
            endpoint_observation_with_sample(gapped_sample),
            Some(price(ENDPOINT))
        ),
        Evaluation::Unknown(UnknownReason::IncompleteDatapointCoverage),
    );

    let mut gapped_nat = NAT_TIMESTAMPS.to_vec();
    for index in 40..gapped_nat.len() {
        let Some(timestamp) = gapped_nat.get_mut(index) else {
            assert!(false, "NAT gap suffix index is in bounds");
            return;
        };
        let Some(shifted) = timestamp.checked_add(3600) else {
            assert!(false, "NAT shifted timestamps fit i64");
            return;
        };
        *timestamp = shifted;
    }
    for name in [
        MetricName::BytesInFromSource,
        MetricName::BytesInFromDestination,
        MetricName::BytesOutToSource,
        MetricName::BytesOutToDestination,
        MetricName::ActiveConnectionCount,
    ] {
        assert_nat_incomplete_coverage_leaves_no_savings(name, &gapped_nat);
    }

    let mut duplicated_nat = NAT_TIMESTAMPS.to_vec();
    let Some(previous) = duplicated_nat.get(39).copied() else {
        assert!(false, "NAT duplicate fixture has timestamp 39");
        return;
    };
    let Some(timestamp) = duplicated_nat.get_mut(40) else {
        assert!(false, "NAT duplicate fixture has timestamp 40");
        return;
    };
    *timestamp = previous;
    for name in [
        MetricName::BytesInFromSource,
        MetricName::BytesInFromDestination,
        MetricName::BytesOutToSource,
        MetricName::BytesOutToDestination,
        MetricName::ActiveConnectionCount,
    ] {
        assert_nat_incomplete_coverage_leaves_no_savings(name, &duplicated_nat);
    }
    let mut duplicated = ENDPOINT_TIMESTAMPS.to_vec();
    let Some(previous_timestamp) = duplicated.get(39).copied() else {
        assert!(false, "duplicate fixture must contain sample 39");
        return;
    };
    let Some(timestamp) = duplicated.get_mut(40) else {
        assert!(false, "duplicate fixture must contain sample 40");
        return;
    };
    *timestamp = previous_timestamp;
    let duplicated_sample = with_coverage(
        sample(ENDPOINT, MetricName::BytesProcessed, 0),
        3600,
        &duplicated,
    );
    assert_eq!(
        evaluate(
            ENDPOINT,
            endpoint_observation_with_sample(duplicated_sample),
            Some(price(ENDPOINT))
        ),
        Evaluation::Unknown(UnknownReason::IncompleteDatapointCoverage),
    );

    let period_seconds: u64 = 1800;
    let Some(sample_count) = hours.checked_mul(2) else {
        assert!(false, "fixed coverage hours fit usize");
        return;
    };
    let Ok(period_seconds_i64) = i64::try_from(period_seconds) else {
        assert!(false, "fixed coverage period fits i64");
        return;
    };
    let period_seconds_u64 = period_seconds;
    let higher_frequency: Vec<i64> = (0..sample_count)
        .filter_map(|index| {
            let index = i64::try_from(index).ok()?;
            start.checked_add(index.checked_mul(period_seconds_i64)?)
        })
        .collect();
    let complete_sample = with_coverage(
        sample(ENDPOINT, MetricName::BytesProcessed, 0),
        period_seconds_u64,
        &higher_frequency,
    );
    let result = evaluate(
        ENDPOINT,
        endpoint_observation_with_sample(complete_sample),
        Some(price(ENDPOINT)),
    );
    assert!(matches!(result, Evaluation::Match(_)));
    assert_eq!(result.savings_minor(), Some(expected_savings(ENDPOINT)));
}

#[test]
fn missing_period_or_observed_timestamps_is_missing_coverage() {
    let mut missing_period = sample(ENDPOINT, MetricName::BytesProcessed, 0);
    missing_period.period_seconds = None;
    assert_eq!(
        evaluate(
            ENDPOINT,
            endpoint_observation_with_sample(missing_period),
            Some(price(ENDPOINT)),
        ),
        Evaluation::Unknown(UnknownReason::MissingDatapointCoverage),
    );

    let mut missing_timestamps = sample(ENDPOINT, MetricName::BytesProcessed, 0);
    missing_timestamps.observed_timestamps = None;
    assert_eq!(
        evaluate(
            ENDPOINT,
            endpoint_observation_with_sample(missing_timestamps),
            Some(price(ENDPOINT)),
        ),
        Evaluation::Unknown(UnknownReason::MissingDatapointCoverage),
    );
}

#[test]
fn missing_observation_fields_and_invalid_values_are_unknown() {
    for id in [NAT, ENDPOINT] {
        let cases = [
            (UnknownReason::MissingKind, 0),
            (UnknownReason::MissingDeployment, 1),
            (UnknownReason::MissingInterval, 2),
            (UnknownReason::MissingMetrics, 3),
            (UnknownReason::MissingDependencyScope, 4),
            (UnknownReason::MissingProtection, 5),
            (UnknownReason::MissingRetention, 6),
        ];
        for (reason, field) in cases {
            let mut missing = observation(id);
            match field {
                0 => missing.kind = None,
                1 => missing.deployed = None,
                2 => missing.interval = None,
                3 => missing.metrics = None,
                4 => missing.dependency_scope = None,
                5 => missing.protection = None,
                6 => missing.retention = None,
                _ => unreachable!(),
            }
            let result = evaluate(id, missing, Some(price(id)));
            assert_eq!(result, Evaluation::Unknown(reason));
            assert_eq!(result.savings_minor(), None);
        }

        let mut negative = observation(id);
        negative.metrics = Some(metrics(id, -1));
        assert_eq!(
            evaluate(id, negative, Some(price(id))),
            Evaluation::Unknown(UnknownReason::InvalidObservation)
        );
    }
}

#[test]
fn active_non_deployed_partial_scope_and_wrong_lookback_do_not_match() {
    for id in [NAT, ENDPOINT] {
        let mut active = observation(id);
        active.metrics = Some(metrics(id, 1));
        assert_eq!(
            evaluate(id, active, Some(price(id))),
            Evaluation::NoMatch(NoMatchReason::ActiveTraffic)
        );

        let mut excluded = observation(id);
        excluded.deployed = Some(false);
        assert_eq!(
            evaluate(id, excluded, Some(price(id))),
            Evaluation::NoMatch(NoMatchReason::NotDeployed)
        );

        let mut partial = observation(id);
        partial.dependency_scope = Some(DependencyScope::Partial);
        assert_eq!(
            evaluate(id, partial, Some(price(id))),
            Evaluation::Unknown(UnknownReason::IncompleteDependencyScope)
        );

        let mut short = observation(id);
        short.interval = Some(Interval {
            start_hour: 100,
            end_hour: 99 + policy(id).lookback_hours,
        });
        assert_eq!(
            evaluate(id, short, Some(price(id))),
            Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch)
        );
    }
}

#[test]
fn rejected_case_immediately_after_success_has_no_stale_result() {
    for id in [NAT, ENDPOINT] {
        assert_isolated_match(id, evaluate(id, observation(id), Some(price(id))));
        let mut removed = observation(id);
        removed.metrics = None;
        assert_eq!(
            assess(AssessmentInput {
                observation: removed,
                ..input(id)
            }),
            Assessment::Unknown {
                subject: SUBJECT,
                id,
                reason: UnknownReason::MissingMetrics
            }
        );
        let mut active = observation(id);
        active.metrics = Some(metrics(id, 1));
        assert_eq!(
            assess(AssessmentInput {
                observation: active,
                ..input(id)
            }),
            Assessment::NoMatch {
                subject: SUBJECT,
                id,
                reason: NoMatchReason::ActiveTraffic
            }
        );
        assert_isolated_match(id, evaluate(id, observation(id), Some(price(id))));
    }
}

#[derive(Debug)]
enum BatchDiagnostic {
    Batch(BatchError),
    NonCanonicalOrder,
    WrongLength,
    MissingSavings,
}

#[test]
fn duplicate_batch_collapses_and_reordering_is_canonical() -> Result<(), BatchDiagnostic> {
    let nat = input(NAT);
    let endpoint = input_for_subject(
        ENDPOINT,
        Subject {
            resource_id: "vpce-0123456789abcdef0",
            ..SUBJECT
        },
    );
    let forward = assess_batch(&[nat, endpoint, nat]).map_err(BatchDiagnostic::Batch)?;
    let reverse = assess_batch(&[endpoint, nat, endpoint]).map_err(BatchDiagnostic::Batch)?;
    if forward != reverse {
        return Err(BatchDiagnostic::NonCanonicalOrder);
    }
    if forward.len() != 2 {
        return Err(BatchDiagnostic::WrongLength);
    }
    if forward
        .iter()
        .any(|assessment| assessment.savings_minor().is_none())
    {
        return Err(BatchDiagnostic::MissingSavings);
    }
    Ok(())
}

#[test]
fn conflicting_duplicate_rejects_whole_batch() {
    let mut changed = input(NAT);
    changed.observation.metrics = Some(metrics(NAT, 1));
    assert!(assess_batch(&[input(NAT), changed]).is_err());
}

#[test]
fn assessment_batch_enforces_its_input_bound() {
    let inputs = vec![input(NAT); wnetwork02::MAX_ASSESSMENT_BATCH_INPUTS];
    let Ok(assessments) = assess_batch(&inputs) else {
        assert!(false, "batch at its documented bound is accepted");
        return;
    };
    assert_eq!(assessments.len(), 1);
    assert_eq!(assessments[0].savings_minor(), Some(expected_savings(NAT)));

    let oversized = vec![input(NAT); wnetwork02::MAX_ASSESSMENT_BATCH_INPUTS + 1];
    assert_eq!(assess_batch(&oversized), Err(BatchError::TooManyInputs));
}

#[test]
fn protection_and_retention_block_cleanup_and_savings() {
    for id in [NAT, ENDPOINT] {
        for (protection, retention, block) in [
            (
                Protection::Protected,
                Retention::None,
                CleanupBlock::Protected,
            ),
            (
                Protection::None,
                Retention::Retained,
                CleanupBlock::Retained,
            ),
        ] {
            let mut blocked = observation(id);
            blocked.protection = Some(protection);
            blocked.retention = Some(retention);
            let result = evaluate(id, blocked, Some(price(id)));
            let Evaluation::Match(matched) = result else {
                assert!(false, "expected evidence match");
                continue;
            };
            assert_eq!(matched.decision, PriceDecision::CleanupBlocked(block));
            assert_eq!(result.savings_minor(), None);
        }
    }
}

#[test]
fn missing_or_unbound_price_is_explicitly_unpriced() {
    for id in [NAT, ENDPOINT] {
        let result = evaluate(id, observation(id), None);
        let Evaluation::Match(matched) = result else {
            assert!(false, "expected match");
            continue;
        };
        assert_eq!(
            matched.decision,
            PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence)
        );

        let mutations = [
            (UnpricedReason::ComponentMismatch, 0),
            (UnpricedReason::UnprovenQuantity, 1),
            (UnpricedReason::WrongPriceUnit, 2),
            (UnpricedReason::PriceIntervalMismatch, 3),
            (UnpricedReason::WrongPriceSource, 4),
            (UnpricedReason::WrongPriceCurrency, 5),
            (UnpricedReason::MissingProvenance, 6),
            (UnpricedReason::InvalidAmount, 7),
        ];
        for (reason, field) in mutations {
            let mut invalid = price(id);
            match field {
                0 => invalid.component = PriceComponentId::Other,
                1 => invalid.quantity = invalid.quantity.saturating_sub(1),
                2 => invalid.unit = Unit::Bytes,
                3 => {
                    let Some(end_hour) = invalid.interval.end_hour.checked_add(1) else {
                        assert!(false, "fixed price interval must permit one-hour extension");
                        continue;
                    };
                    invalid.interval.end_hour = end_hour;
                }
                4 => invalid.source = PriceSource::Other,
                5 => invalid.currency = Currency::Eur,
                6 => invalid.provenance = None,
                7 => invalid.rate_minor_per_hour = -1,
                _ => continue,
            }
            let result = evaluate(id, observation(id), Some(invalid));
            let Evaluation::Match(matched) = result else {
                assert!(false, "expected match");
                continue;
            };
            assert_eq!(matched.decision, PriceDecision::Unpriced(reason));
            assert_eq!(result.savings_minor(), None);
        }
    }
}

#[test]
fn savings_are_rate_derived_and_credible_zero_price_is_not_unknown() {
    for id in [NAT, ENDPOINT] {
        let mut changed_rate = price(id);
        changed_rate.rate_minor_per_hour = 200;
        let result = evaluate(id, observation(id), Some(changed_rate));
        let Some(doubled_savings) = expected_savings(id).checked_mul(2) else {
            assert!(false, "fixed savings fixture must fit i128");
            continue;
        };
        assert_eq!(result.savings_minor(), Some(doubled_savings));

        let mut free = price(id);
        free.rate_minor_per_hour = 0;
        let result = evaluate(id, observation(id), Some(free));
        assert_eq!(result.savings_minor(), Some(0));
        let mut missing = observation(id);
        missing.metrics = None;
        assert_eq!(evaluate(id, missing, Some(free)).savings_minor(), None);
    }
}

#[path = "aiwnetwork02/real_price_consumer.rs"]
mod real_price_consumer;
