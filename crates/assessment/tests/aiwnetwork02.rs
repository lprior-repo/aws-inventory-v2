use inventory_assessment::waste::wnetwork02::{
    Assessment, AssessmentInput, AwsSource, BatchError, CheckId, CleanupBlock, Currency,
    DependencyScope, Evaluation, Interval, Match, MetricEvidence, MetricName, MetricNamespace,
    MetricSample, NetworkKind, NoMatchReason, Observation, PriceComponent, PriceComponentId,
    PriceDecision, PriceProvenance, PriceSource, Protection, Retention, Statistic, Subject, Unit,
    UnknownReason, UnpricedReason, assess, assess_batch, evaluate as evaluate_subject, policy,
};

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

static NAT_TIMESTAMPS: [i64; 336] = timestamp_series(100, 3600);
static ENDPOINT_TIMESTAMPS: [i64; 168] = timestamp_series(100, 3600);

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
        resource_id: Some(subject.resource_id),
        datapoint_count: Some(policy(id).lookback_hours as u64),
        period_seconds: Some(3600),
        observed_timestamps: Some(observed_timestamps(id)),
        source: Some(AwsSource::CloudWatch),
        unit: Some(Unit::Bytes),
        statistic: Some(Statistic::Sum),
        interval: Some(interval(id)),
        observed_bytes: Some(bytes),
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
        datapoint_count: Some(observed_timestamps.len() as u64),
        period_seconds: Some(period_seconds),
        observed_timestamps: Some(observed_timestamps),
        ..sample
    }
}

fn nat_metrics(id: CheckId, samples: [MetricSample; 4]) -> MetricEvidence {
    MetricEvidence::Nat {
        bytes_in_from_source: Some(samples[0]),
        bytes_in_from_destination: Some(samples[1]),
        bytes_out_to_source: Some(samples[2]),
        bytes_out_to_destination: Some(samples[3]),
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
            ],
        ),
        ENDPOINT => MetricEvidence::Endpoint {
            bytes_processed: Some(sample_for_subject(
                subject,
                id,
                MetricName::BytesProcessed,
                bytes,
            )),
        },
    }
}

fn metrics(id: CheckId, bytes: i128) -> MetricEvidence<'static> {
    metrics_for_subject(id, SUBJECT, bytes)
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
    }
}

fn observation(id: CheckId) -> Observation<'static> {
    observation_for_subject(id, SUBJECT)
}

fn endpoint_observation_with_sample<'a>(sample: MetricSample<'a>) -> Observation<'a> {
    Observation {
        metrics: Some(MetricEvidence::Endpoint {
            bytes_processed: Some(sample),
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
        quantity: i128::from(policy(id).lookback_hours) * 10_000_000_000,
        rate_minor_per_hour: 100,
        currency: Currency::Usd,
        unit: Unit::Hours,
        interval: interval(id),
        source: PriceSource::AwsPriceList,
        provenance: Some(PriceProvenance::IndexedAwsRate),
    }
}

fn expected_savings(id: CheckId) -> i128 {
    i128::from(policy(id).lookback_hours) * 100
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
        panic!("expected isolated match for {id:?}, got {result:?}");
    };
    assert_eq!(matched.id, id);
    assert_eq!(matched.evidence.kind, kind(id));
    assert_eq!(matched.evidence.observed_bytes, 0);
    assert_eq!(matched.decision, PriceDecision::Priced(price(id)));
    assert_eq!(result.savings_minor(), Some(expected_savings(id)));
}

#[test]
fn each_id_isolates_its_own_deployed_example_through_public_api() {
    for id in [NAT, ENDPOINT] {
        assert_isolated_match(id, evaluate(id, observation(id), Some(price(id))));
        let assessment = assess(input(id));
        let Assessment::Match { subject, matched } = assessment else {
            panic!("public consumer did not return a match");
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
            },
            1 => MetricEvidence::Nat {
                bytes_in_from_source: Some(sample(NAT, MetricName::BytesInFromSource, 0)),
                bytes_in_from_destination: None,
                bytes_out_to_source: Some(sample(NAT, MetricName::BytesOutToSource, 0)),
                bytes_out_to_destination: Some(sample(NAT, MetricName::BytesOutToDestination, 0)),
            },
            2 => MetricEvidence::Nat {
                bytes_in_from_source: Some(sample(NAT, MetricName::BytesInFromSource, 0)),
                bytes_in_from_destination: Some(sample(NAT, MetricName::BytesInFromDestination, 0)),
                bytes_out_to_source: None,
                bytes_out_to_destination: Some(sample(NAT, MetricName::BytesOutToDestination, 0)),
            },
            _ => MetricEvidence::Nat {
                bytes_in_from_source: Some(sample(NAT, MetricName::BytesInFromSource, 0)),
                bytes_in_from_destination: Some(sample(NAT, MetricName::BytesInFromDestination, 0)),
                bytes_out_to_source: Some(sample(NAT, MetricName::BytesOutToSource, 0)),
                bytes_out_to_destination: None,
            },
        });
        assert_eq!(
            evaluate(NAT, missing, Some(price(NAT))),
            Evaluation::Unknown(UnknownReason::MissingObservation)
        );

        let names = [
            MetricName::BytesInFromSource,
            MetricName::BytesInFromDestination,
            MetricName::BytesOutToSource,
            MetricName::BytesOutToDestination,
        ];
        let mut samples = [
            sample(NAT, names[0], 0),
            sample(NAT, names[1], 0),
            sample(NAT, names[2], 0),
            sample(NAT, names[3], 0),
        ];
        samples[index].observed_bytes = Some(1);
        let mut active = observation(NAT);
        active.metrics = Some(nat_metrics(NAT, samples));
        assert_eq!(
            evaluate(NAT, active, Some(price(NAT))),
            Evaluation::NoMatch(NoMatchReason::ActiveTraffic)
        );
    }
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
                    start_hour: 100,
                    end_hour: 267,
                })
            }
            _ => unreachable!(),
        }
        let mut invalid = observation(ENDPOINT);
        invalid.metrics = Some(MetricEvidence::Endpoint {
            bytes_processed: Some(changed),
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
    });
    assert_eq!(
        evaluate(ENDPOINT, invalid, Some(price(ENDPOINT))),
        Evaluation::Unknown(UnknownReason::MetricIdentityMismatch)
    );

    let mut wrong_scope = observation(NAT);
    wrong_scope.metrics = Some(MetricEvidence::Endpoint {
        bytes_processed: Some(sample(NAT, MetricName::BytesProcessed, 0)),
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
        match missing_resource.metrics.as_mut().expect("metrics") {
            MetricEvidence::Nat {
                bytes_in_from_source,
                ..
            } => {
                bytes_in_from_source.as_mut().expect("sample").resource_id = None;
            }
            MetricEvidence::Endpoint { bytes_processed } => {
                bytes_processed.as_mut().expect("sample").resource_id = None;
            }
        }
        assert_eq!(
            evaluate(id, missing_resource, Some(price(id))),
            Evaluation::Unknown(UnknownReason::MissingMetricResource),
        );

        for (count, reason) in [
            (None, UnknownReason::MissingDatapointCoverage),
            (Some(0), UnknownReason::IncompleteDatapointCoverage),
            (
                Some(policy(id).lookback_hours as u64 - 1),
                UnknownReason::IncompleteDatapointCoverage,
            ),
        ] {
            let mut incomplete = observation(id);
            match incomplete.metrics.as_mut().expect("metrics") {
                MetricEvidence::Nat {
                    bytes_in_from_source,
                    ..
                } => {
                    bytes_in_from_source
                        .as_mut()
                        .expect("sample")
                        .datapoint_count = count;
                }
                MetricEvidence::Endpoint { bytes_processed } => {
                    bytes_processed.as_mut().expect("sample").datapoint_count = count;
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
fn coverage_uses_period_and_observed_timestamps_not_datapoint_count_alone() {
    let hours = policy(ENDPOINT).lookback_hours as usize;
    let start = interval(ENDPOINT).start_hour * 3600;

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
    gapped[40] += 3600;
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

    let mut duplicated = ENDPOINT_TIMESTAMPS.to_vec();
    duplicated[40] = duplicated[39];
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

    let period_seconds = 1800;
    let higher_frequency: Vec<i64> = (0..hours * 2)
        .map(|index| start + index as i64 * period_seconds)
        .collect();
    let complete_sample = with_coverage(
        sample(ENDPOINT, MetricName::BytesProcessed, 0),
        period_seconds as u64,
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
                panic!("expected evidence match");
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
            panic!("expected match");
        };
        assert_eq!(
            matched.decision,
            PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence)
        );

        let mutations: [(UnpricedReason, u8); 8] = [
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
                1 => invalid.quantity -= 1,
                2 => invalid.unit = Unit::Bytes,
                3 => invalid.interval.end_hour += 1,
                4 => invalid.source = PriceSource::Other,
                5 => invalid.currency = Currency::Eur,
                6 => invalid.provenance = None,
                7 => invalid.rate_minor_per_hour = -1,
                _ => unreachable!(),
            }
            let result = evaluate(id, observation(id), Some(invalid));
            let Evaluation::Match(matched) = result else {
                panic!("expected match");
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
        assert_eq!(result.savings_minor(), Some(expected_savings(id) * 2));

        let mut free = price(id);
        free.rate_minor_per_hour = 0;
        let result = evaluate(id, observation(id), Some(free));
        assert_eq!(result.savings_minor(), Some(0));
        let mut missing = observation(id);
        missing.metrics = None;
        assert_eq!(evaluate(id, missing, Some(free)).savings_minor(), None);
    }
}

mod real_price_consumer;
