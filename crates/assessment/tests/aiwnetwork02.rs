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

use inventory_assessment::waste::wnetwork02::{
    Assessment, AssessmentInput, AwsSource, BatchError, CheckId, CleanupBlock, Currency,
    EndpointZoneEvidence,
    DependencyScope, Evaluation, Interval, MetricEvidence, MetricName, MetricNamespace,
    MetricSample, Match, NetworkKind, NoMatchReason, Observation, PriceComponent, PriceComponentId,
    PriceDecision, PriceProvenance, PriceSource, Protection, Retention, Statistic, Subject, Unit,
    UnknownReason, UnpricedReason, assess, assess_batch, evaluate, policy,
};

const NAT: CheckId = CheckId::NatSustainedZeroTraffic;
const ENDPOINT: CheckId = CheckId::EndpointSustainedZeroTraffic;
const SUBJECT: Subject<'static> = Subject {
    account: "123456789012",
    region: "us-east-1",
    resource_id: "nat-0123456789abcdef0",
};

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

fn sample(id: CheckId, name: MetricName, bytes: i128) -> MetricSample {
    MetricSample {
        namespace: Some(match id {
            NAT => MetricNamespace::NatGateway,
            ENDPOINT => MetricNamespace::PrivateLinkEndpoints,
        }),
        name: Some(name),
        source: Some(AwsSource::CloudWatch),
        unit: Some(Unit::Bytes),
        statistic: Some(Statistic::Sum),
        interval: Some(interval(id)),
        observed_bytes: Some(bytes),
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

fn metrics(id: CheckId, bytes: i128) -> MetricEvidence {
    match id {
        NAT => nat_metrics(
            id,
            [
                sample(id, MetricName::BytesInFromSource, bytes),
                sample(id, MetricName::BytesInFromDestination, bytes),
                sample(id, MetricName::BytesOutToSource, bytes),
                sample(id, MetricName::BytesOutToDestination, bytes),
            ],
        ),
        ENDPOINT => MetricEvidence::Endpoint {
            bytes_processed: Some(sample(id, MetricName::BytesProcessed, bytes)),
        },
    }
}

fn observation(id: CheckId) -> Observation {
    Observation {
        kind: Some(kind(id)),
        deployed: Some(true),
        interval: Some(interval(id)),
        metrics: Some(metrics(id, 0)),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        endpoint_zones: match id {
            ENDPOINT => Some(EndpointZoneEvidence {
                distinct_azs: 1,
                resource_id: "vpce-0123456789abcdef0".to_owned(),
            }),
            NAT => None,
        },
    }
}

fn observation_no_zones(id: CheckId) -> Observation {
    let mut obs = observation(id);
    obs.endpoint_zones = None;
    obs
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

fn input(id: CheckId) -> AssessmentInput<'static> {
    AssessmentInput {
        id,
        subject: SUBJECT,
        observation: observation(id),
        price: Some(price(id)),
    }
}

fn assert_isolated_match(id: CheckId, result: Evaluation) {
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
fn missing_observation_fields_and_invalid_values_are_unknown() {
    for id in [NAT, ENDPOINT] {
        let cases = [
            (UnknownReason::MissingKind, 0),
            (UnknownReason::MissingDeployment, 1),
            (UnknownReason::MissingInterval, 2),
            (UnknownReason::MissingMetrics, 3),
            (UnknownReason::MissingDependencyScope, 4),
        ];
        for (reason, field) in cases {
            let mut missing = observation(id);
            match field {
                0 => missing.kind = None,
                1 => missing.deployed = None,
                2 => missing.interval = None,
                3 => missing.metrics = None,
                4 => missing.dependency_scope = None,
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
    let endpoint = AssessmentInput {
        subject: Subject {
            resource_id: "vpce-0123456789abcdef0",
            ..SUBJECT
        },
        ..input(ENDPOINT)
    };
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
            blocked.protection = protection;
            blocked.retention = retention;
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
            let next_result = evaluate(id, observation(id), Some(invalid));
            let Evaluation::Match(match_matched) = next_result else {
                panic!("expected match");
            };
            assert_eq!(match_matched.decision, PriceDecision::Unpriced(reason));
            assert_eq!(next_result.savings_minor(), None);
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
        let next_result = evaluate(id, observation(id), Some(free));
        assert_eq!(next_result.savings_minor(), Some(0));
        let mut missing = observation(id);
        missing.metrics = None;
        assert_eq!(evaluate(id, missing, Some(free)).savings_minor(), None);
    }
}

mod real_price_consumer {
    use super::*;
    use inventory_assessment::evidence::fact::EvidenceReference;
    use inventory_assessment::prices::p01::Currency as PriceCurrency;
    use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
    use inventory_assessment::prices::p06::{
        ComponentRateSpec, NetworkingComponent, NetworkingFixedQuery,
    };
    use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
    use inventory_assessment::waste::wnetwork02::{
        FixedAssessmentError, FixedAssessmentInput, assess_fixed, project_fixed_savings,
    };
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    use inventory_fleet_core::Partition;
    use serde_json::{Map, json};

    const REGION: &str = "us-east-1";

    fn offer_bytes() -> Vec<u8> {
        let mut products = Map::new();
        for (sku, service) in [
            ("NAT-SKU", "AmazonNAT"),
            ("EIP-SKU", "AmazonEC2"),
            ("EP-SKU", "AmazonVPC"),
            ("LB-SKU", "AWSAppELB"),
        ] {
            products.insert(
                sku.to_owned(),
                json!({"sku": sku, "attributes": {
                    "regionCode": REGION, "servicecode": service
                }}),
            );
        }
        let mut terms = Map::new();
        for (sku, rate_code, amount) in [
            ("NAT-SKU", "NAT-SKU.T1.SharedRate", "0.045"),
            ("EIP-SKU", "EIP-SKU.T1.SharedRate", "0.005"),
            ("EP-SKU", "EP-SKU.T1.SharedRate", "0.010"),
            ("LB-SKU", "LB-SKU.T1.SharedRate", "0.025"),
        ] {
            let mut dimensions = Map::new();
            dimensions.insert(
                rate_code.to_owned(),
                json!({
                    "rateCode": rate_code,
                    "description": "fixed hourly component",
                    "unit": "Hrs",
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }),
            );
            let mut offer_terms = Map::new();
            offer_terms.insert(
                format!("{sku}.T1"),
                json!({
                    "sku": sku,
                    "offerTermCode": "T1",
                    "effectiveDate": "2025-01-01T00:00:00Z",
                    "termAttributes": {},
                    "priceDimensions": dimensions
                }),
            );
            terms.insert(sku.to_owned(), json!(offer_terms));
        }
        serde_json::to_vec(&json!({
            "formatVersion": "v1.0",
            "publicationDate": "2026-03-01T00:00:00Z",
            "products": products,
            "terms": {"OnDemand": terms}
        }))
        .expect("fixture offer serializes")
    }

    fn spec<'a>(
        component: NetworkingComponent,
        sku: &'a str,
        service_code: &'a str,
        dimensions: &'a [(&'a str, &'a str)],
        rate_code: &'a str,
    ) -> ComponentRateSpec<'a> {
        ComponentRateSpec {
            component,
            sku,
            service_code,
            dimensions,
            dimension_code: rate_code,
            term_type: "OnDemand",
            term_attributes: &[],
            applicable_to: &[],
        }
    }

    #[test]
    fn indexed_fixed_rates_flow_through_the_real_consumer_for_both_checks() {
        let index: PriceIndex = ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION).expect("fixture region"),
            &offer_bytes(),
        )
        .expect("fixture offer indexes");
        let region = Region::parse(REGION).expect("fixture region");
        let nat_dims = [("regionCode", REGION), ("servicecode", "AmazonNAT")];
        let eip_dims = [("regionCode", REGION), ("servicecode", "AmazonEC2")];
        let ep_dims = [("regionCode", REGION), ("servicecode", "AmazonVPC")];
        let lb_dims = [("regionCode", REGION), ("servicecode", "AWSAppELB")];
        let specs = [
            spec(
                NetworkingComponent::PublicIpv4,
                "EIP-SKU",
                "AmazonEC2",
                &eip_dims,
                "EIP-SKU.T1.SharedRate",
            ),
            spec(
                NetworkingComponent::NatGateway,
                "NAT-SKU",
                "AmazonNAT",
                &nat_dims,
                "NAT-SKU.T1.SharedRate",
            ),
            spec(
                NetworkingComponent::VpcEndpoint,
                "EP-SKU",
                "AmazonVPC",
                &ep_dims,
                "EP-SKU.T1.SharedRate",
            ),
            spec(
                NetworkingComponent::LoadBalancer,
                "LB-SKU",
                "AWSAppELB",
                &lb_dims,
                "LB-SKU.T1.SharedRate",
            ),
        ];
        let query = NetworkingFixedQuery {
            partition: Partition::Aws,
            region: &region,
            currency: PriceCurrency::USD,
            at: PriceInstant::parse("2025-06-01T00:00:00Z").expect("fixture instant"),
            components: specs,
        };
        for (id, expected, monthly) in [
            (NAT, 151_200_000_000, "32.85"),
            (ENDPOINT, 16_800_000_000, "7.3"),
        ] {
            let input = FixedAssessmentInput {
                id,
                subject: SUBJECT,
                observation: observation(id),
                index: &index,
                query,
            };
            let assessment =
                assess_fixed(input).expect("indexed charge is bound to the observation");
            assert_eq!(assessment.savings_minor(), Some(expected));

            let key = ResourceKey {
                account: AccountId::parse(SUBJECT.account).expect("fixture account"),
                region: Region::parse(SUBJECT.region).expect("fixture region"),
                kind: Kind::parse(policy(id).kind.aws_kind()).expect("fixture kind"),
                id: ResourceId::parse(SUBJECT.resource_id).expect("fixture resource"),
            };
            let csv = project_fixed_savings(
                input,
                &key,
                EvidenceReference::from_bytes([7; 32]),
                1_735_689_600_000,
                true,
            )
            .expect("real report path accepts priced evidence")
            .expect("idle resource matches");
            assert_eq!(
                csv,
                format!("{SAVINGS_CSV_HEADER}123456789012,{monthly},USD,monthly,known\r\n")
            );

            let mut missing = observation(id);
            missing.metrics = None;
            let unknown_input = FixedAssessmentInput {
                observation: missing,
                ..input
            };
            let unknown = assess_fixed(unknown_input).expect("observation errors precede pricing");
            assert!(matches!(
                unknown,
                Assessment::Unknown {
                    reason: UnknownReason::MissingMetrics,
                    ..
                }
            ));
            assert_eq!(unknown.savings_minor(), None);
            let unknown_csv = project_fixed_savings(
                unknown_input,
                &key,
                EvidenceReference::from_bytes([7; 32]),
                1_735_689_600_000,
                true,
            )
            .expect("real report path preserves adverse evidence")
            .expect("unknown evidence remains explicit");
            assert_eq!(
                unknown_csv,
                format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
            );
        }
    }

    #[test]
    fn priced_usd_monthly_accepted_unpriced_unchanged() {
        let index: PriceIndex = ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION).expect("fixture region"),
            &offer_bytes(),
        )
        .expect("fixture offer indexes");
        let region = Region::parse(REGION).expect("fixture region");
        let nat_dims = [("regionCode", REGION), ("servicecode", "AmazonNAT")];
        let specs = [
            spec(
                NetworkingComponent::NatGateway,
                "NAT-SKU",
                "AmazonNAT",
                &nat_dims,
                "NAT-SKU.T1.SharedRate",
            ),
        ];
        let query = NetworkingFixedQuery {
            partition: Partition::Aws,
            region: &region,
            currency: PriceCurrency::USD,
            at: PriceInstant::parse("2025-06-01T00:00:00Z").expect("fixture instant"),
            components: specs,
        };
        let input = FixedAssessmentInput {
            id: NAT,
            subject: SUBJECT,
            observation: observation(NAT),
            index: &index,
            query,
        };
        let key = ResourceKey {
            account: AccountId::parse(SUBJECT.account).expect("fixture account"),
            region: Region::parse(SUBJECT.region).expect("fixture region"),
            kind: Kind::parse(policy(NAT).kind.aws_kind()).expect("fixture kind"),
            id: ResourceId::parse(SUBJECT.resource_id).expect("fixture resource"),
        };
        let csv = project_fixed_savings(
            input,
            &key,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .expect("real report path accepts priced evidence")
        .expect("idle resource matches");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,32.85,USD,monthly,known\r\n")
        );
        let mut missing = observation(NAT);
        missing.metrics = None;
        let unknown_input = FixedAssessmentInput {
            observation: missing,
            ..input
        };
        let unknown_csv = project_fixed_savings(
            unknown_input,
            &key,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .expect("real report path preserves adverse evidence")
        .expect("unknown evidence remains explicit");
        assert_eq!(
            unknown_csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
        );
    }

    #[test]
    fn real_consumer_rejects_wrong_service_and_region() {
        let index: PriceIndex = ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION).expect("fixture region"),
            &offer_bytes(),
        )
        .expect("fixture offer indexes");
        let region = Region::parse(REGION).expect("fixture region");
        let nat_dims = [("regionCode", REGION), ("servicecode", "AmazonNAT")];
        let eip_dims = [("regionCode", REGION), ("servicecode", "AmazonEC2")];
        let ep_dims = [("regionCode", REGION), ("servicecode", "AmazonVPC")];
        let lb_dims = [("regionCode", REGION), ("servicecode", "AWSAppELB")];
        let specs = [
            spec(
                NetworkingComponent::PublicIpv4,
                "EIP-SKU",
                "AmazonEC2",
                &eip_dims,
                "EIP-SKU.T1.SharedRate",
            ),
            spec(
                NetworkingComponent::NatGateway,
                "NAT-SKU",
                "AmazonNAT",
                &nat_dims,
                "NAT-SKU.T1.SharedRate",
            ),
            spec(
                NetworkingComponent::VpcEndpoint,
                "EP-SKU",
                "AmazonVPC",
                &ep_dims,
                "EP-SKU.T1.SharedRate",
            ),
            spec(
                NetworkingComponent::LoadBalancer,
                "LB-SKU",
                "AWSAppELB",
                &lb_dims,
                "LB-SKU.T1.SharedRate",
            ),
        ];
        let query = NetworkingFixedQuery {
            partition: Partition::Aws,
            region: &region,
            currency: PriceCurrency::USD,
            at: PriceInstant::parse("2025-06-01T00:00:00Z").expect("fixture instant"),
            components: specs,
        };
        let mut wrong_service = specs;
        wrong_service[1].service_code = "AmazonEC2";
        let error = assess_fixed(FixedAssessmentInput {
            id: NAT,
            subject: SUBJECT,
            observation: observation(NAT),
            index: &index,
            query: NetworkingFixedQuery {
                components: wrong_service,
                ..query
            },
        });
        assert!(matches!(error, Err(FixedAssessmentError::ServiceMismatch)));

        let next_error = assess_fixed(FixedAssessmentInput {
            id: NAT,
            subject: Subject {
                region: "us-west-2",
                ..SUBJECT
            },
            observation: observation(NAT),
            index: &index,
            query,
        });
        assert!(matches!(
            next_error,
            Err(FixedAssessmentError::RegionMismatch)
        ));
    }
#[path = "aiwnetwork02/real_price_consumer.rs"]
mod real_price_consumer;

fn endpoint_zones(n: u32) -> Observation {
    let mut obs = observation(ENDPOINT);
    obs.endpoint_zones = Some(wnetwork02::EndpointZoneEvidence {
        distinct_azs: n,
        resource_id: "vpce-0123456789abcdef0".to_owned(),
    });
    obs
}

#[test]
fn endpoint_one_zone_quantity_is_hours_times_zones() {
    let mut p = price(ENDPOINT);
    p.quantity = i128::from(policy(ENDPOINT).lookback_hours) * 10_000_000_000;
    let result = evaluate(ENDPOINT, endpoint_zones(1), Some(p));
    assert_eq!(result.savings_minor(), Some(i128::from(policy(ENDPOINT).lookback_hours) * 100));
}

#[test]
fn endpoint_three_zone_quantity_is_hours_times_zones() {
    let mut p = price(ENDPOINT);
    p.quantity = 3 * i128::from(policy(ENDPOINT).lookback_hours) * 10_000_000_000;
    let result = evaluate(ENDPOINT, endpoint_zones(3), Some(p));
    assert_eq!(result.savings_minor(), Some(3 * i128::from(policy(ENDPOINT).lookback_hours) * 100));
}

#[test]
fn endpoint_quantity_without_zones_is_unpriced() {
    let mut p = price(ENDPOINT);
    p.quantity = i128::from(policy(ENDPOINT).lookback_hours) * 10_000_000_000;
    let result = evaluate(ENDPOINT, observation_no_zones(ENDPOINT), Some(p));
    assert!(matches!(result, Evaluation::Match(Match { decision: PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity), .. })));
}

#[test]
fn batch_length_mismatch_is_conflict_not_silent_drop() {
    let nat = input(NAT);
    let mut changed = input(NAT);
    changed.price = Some({
        let mut p = price(NAT);
        p.quantity += 1;
        p
    });
    assert!(assess_batch(&[nat, changed]).is_err());
}
