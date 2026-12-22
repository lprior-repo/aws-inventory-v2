use super::*;
use crate::prices::p01::{Currency, DecimalScaled};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
use proptest::prelude::*;
use proptest::test_runner::RngSeed;
use std::fmt::Debug;

trait TestValue<T> {
    fn test_value(self) -> T;
}

impl<T> TestValue<T> for Option<T> {
    fn test_value(self) -> T {
        self.unwrap_or_else(|| panic!("expected test fixture value"))
    }
}

impl<T, E: Debug> TestValue<T> for Result<T, E> {
    fn test_value(self) -> T {
        self.unwrap_or_else(|error| panic!("test fixture construction failed: {error:?}"))
    }
}

fn checked<T>(values: &[T], index: usize) -> &T {
    match values.get(index) {
        Some(value) => value,
        None => panic!("test index {index} outside length {}", values.len()),
    }
}

fn csv_checked<'a>(values: &'a [&'a str], index: usize) -> &'a str {
    *checked(values, index)
}

fn check_id_text(id: CheckId) -> &'static str {
    std::str::from_utf8(id.finding_rule_id()).test_value()
}

fn publish_csv<'a>(
    id: CheckId,
    evidence: &'a Evidence<'a>,
    tag: u8,
    observed_at_ms: u64,
    log: &mut FindingLog,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut rows = publish_batch(
        &[PublicationRequest {
            id,
            evidence,
            observation: publication(tag, observed_at_ms),
        }],
        log,
    )?;
    rows.pop()
        .flatten()
        .ok_or_else(|| std::io::Error::other("publication produced no CSV row").into())
}

fn fixture() -> (ResourceKey, UsageQuantity) {
    let resource = ResourceKey {
        account: AccountId::parse("123456789012").test_value(),
        region: Region::parse("us-east-1").test_value(),
        kind: Kind::parse("AWS::EC2::Instance").test_value(),
        id: ResourceId::parse("i-0abc1234").test_value(),
    };
    let hours =
        UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(7_200_000_000_000)).test_value();
    (resource, hours)
}

fn evidence<'a>(
    resource: &'a ResourceKey,
    hours: UsageQuantity,
    price: Option<crate::prices::p04::Ec2Price<'a>>,
    plan_kind: PlanKind,
) -> Evidence<'a> {
    let cur2_usage = Cur2UsageEvidence {
        resource,
        period: 202612,
        hours,
    };
    Evidence {
        resource,
        subject_key: "i-0abc1234",
        deployed_instance_type: "m7i.large",
        platform: crate::prices::p04::Platform::Linux,
        operating_system: crate::prices::p04::OperatingSystem::Linux,
        tenancy: crate::prices::p04::Tenancy::Shared,
        license_model: crate::prices::p04::LicenseModel::NoLicenseRequired,
        price_partition: Partition::Aws,
        price_at: crate::prices::p02::PriceInstant::parse("2026-12-19T00:00:00Z").test_value(),
        currency: crate::prices::p01::Currency::USD,
        plan_kind,
        coverage_scope: CoverageScope::Unscoped,
        coverage_permille: Some(900),
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
        on_demand_usage: Some(cur2_usage),
        coverage_period: Some(202612),
        price: PriceEvidence { ec2: price },
        exclusion: None,
    }
}

fn price_index() -> crate::prices::p02::PriceIndex {
    let offer = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"S":{"sku":"S","productFamily":"Compute Instance","attributes":{"regionCode":"us-east-1","instanceType":"m7i.large","operatingSystem":"Linux","platform":"NA","tenancy":"Shared","licenseModel":"No License required","servicecode":"AmazonEC2"}}},"terms":{"OnDemand":{"S":{"S.od":{"sku":"S","offerTermCode":"od","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"S.od.hourly":{"rateCode":"S.od.hourly","description":"Hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.20","EUR":"0.20"}}}}}}}}"#;
    crate::prices::p02::ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").test_value(),
        offer,
    )
    .test_value()
}

fn priced<'a>(
    index: &'a crate::prices::p02::PriceIndex,
    hours: UsageQuantity,
) -> crate::prices::p04::Ec2Price<'a> {
    priced_in_currency(index, hours, Currency::USD)
}

fn priced_in_currency<'a>(
    index: &'a crate::prices::p02::PriceIndex,
    hours: UsageQuantity,
    currency: Currency,
) -> crate::prices::p04::Ec2Price<'a> {
    let region = Region::parse("us-east-1").test_value();
    crate::prices::p04::price_ec2_hours(
        index,
        crate::prices::p04::Ec2Query {
            partition: Partition::Aws,
            family: crate::prices::p04::EC2_FAMILY,
            instance_type: "m7i.large",
            platform: crate::prices::p04::Platform::Linux,
            region: &region,
            operating_system: crate::prices::p04::OperatingSystem::Linux,
            tenancy: crate::prices::p04::Tenancy::Shared,
            license_model: crate::prices::p04::LicenseModel::NoLicenseRequired,
            hours,
            currency,
            at: crate::prices::p02::PriceInstant::parse("2026-12-19T00:00:00Z").test_value(),
        },
    )
    .test_value()
}

#[test]
fn deployed_ec2_subject_isolated_and_exact_ec2_rate_prices_current_cost() {
    let (resource, hours) = fixture();
    let index = price_index();
    let price = priced(&index, hours);
    let compute = evidence(&resource, hours, Some(price), PlanKind::Compute);
    let assessed = assess_all(&compute);
    assert_eq!(
        checked(&assessed, 0).id,
        CheckId::ComputePlanUnscopedCoverage
    );
    assert_eq!(checked(&assessed, 0).resource, &resource);
    assert_eq!(checked(&assessed, 0).subject_key, resource.id.as_str());
    assert_eq!(
        checked(&assessed, 0).outcome,
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Priced(Money::new(
                1_440_000_000_000,
                crate::prices::p01::Currency::USD
            )),
        }
    );
    assert_eq!(checked(&assessed, 1).outcome, Outcome::NotEligible);
    let instance = evidence(&resource, hours, Some(price), PlanKind::Ec2Instance);
    let assessed = assess_all(&instance);
    assert_eq!(checked(&assessed, 0).outcome, Outcome::NotEligible);
    assert_eq!(
        checked(&assessed, 1).id,
        CheckId::Ec2InstancePlanUnscopedCoverage
    );
    assert_eq!(
        checked(&assessed, 1).outcome,
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Priced(Money::new(
                1_440_000_000_000,
                crate::prices::p01::Currency::USD
            )),
        }
    );
}

#[test]
fn exact_non_usd_quote_is_typed_unpriced_and_usd_observation_recovers() {
    let (resource, hours) = fixture();
    let index = price_index();
    let usd_price = priced(&index, hours);
    let eur_price = priced_in_currency(&index, hours, Currency::EUR);
    assert_eq!(eur_price.rate().amount().currency(), Currency::EUR);
    assert_eq!(eur_price.amount().currency(), Currency::EUR);

    for (id, plan_kind) in [
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute),
        (
            CheckId::Ec2InstancePlanUnscopedCoverage,
            PlanKind::Ec2Instance,
        ),
    ] {
        let valid = evidence(&resource, hours, Some(usd_price), plan_kind);
        let mut eur_evidence = evidence(&resource, hours, Some(eur_price), plan_kind);
        eur_evidence.currency = Currency::EUR;
        assert_eq!(
            assess(id, &eur_evidence).outcome,
            Outcome::Flagged {
                observed_on_demand_cost: ObservedCost::Unpriced(
                    NotAssessedReason::PriceCurrencyMismatch,
                ),
            }
        );

        let mut mismatched_currency = evidence(&resource, hours, Some(eur_price), plan_kind);
        mismatched_currency.currency = Currency::USD;
        assert_eq!(
            assess(id, &mismatched_currency).outcome,
            Outcome::Flagged {
                observed_on_demand_cost: ObservedCost::Unpriced(
                    NotAssessedReason::PriceCurrencyMismatch,
                ),
            }
        );

        let mut mismatch_log = FindingLog::new();
        let mismatch_csv = publish(
            id,
            &mismatched_currency,
            publication(30, 1),
            &mut mismatch_log,
        )
        .test_value()
        .test_value();
        assert!(mismatch_csv.contains("flagged_unpriced"));
        assert!(mismatch_csv.contains("price_currency_mismatch"));
        assert!(!mismatch_csv.contains("flagged_priced"));

        let mut log = FindingLog::new();
        let eur_csv = publish(id, &eur_evidence, publication(31, 1), &mut log)
            .test_value()
            .test_value();
        assert!(eur_csv.contains("flagged_unpriced"));
        assert!(eur_csv.contains("price_currency_mismatch"));
        assert!(!eur_csv.contains("flagged_priced"));
        assert_eq!(
            checked(log.entries(), 0).envelope().amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );

        let recovered_csv = publish(id, &valid, publication(32, 2), &mut log)
            .test_value()
            .test_value();
        assert!(recovered_csv.contains("flagged_priced"));
        assert!(recovered_csv.contains("144000000"));
        assert_eq!(log.len(), 1);
        assert_eq!(
            checked(log.entries(), 0).envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: 144_000_000,
            }
        );
        assert_eq!(checked(log.entries(), 0).envelope().observed_at_ms(), 2);
    }
}

#[test]
fn accepted_then_adverse_input_replaces_result_and_duplicate_id_is_unique() {
    let (resource, hours) = fixture();
    let mut accepted = evidence(&resource, hours, None, PlanKind::Compute);
    let first = assess_all(&accepted);
    let first_outcome = checked(&first, 0).outcome.clone();
    assert_eq!(checked(&first, 0).id, CheckId::ComputePlanUnscopedCoverage);
    assert_eq!(
        checked(&first, 0).outcome,
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(NotAssessedReason::MissingPrice),
        }
    );
    assert_eq!(checked(&first, 1).outcome, Outcome::NotEligible);
    let duplicate = assess_all(&accepted);
    assert_eq!(duplicate, first);
    drop(duplicate);
    assert_eq!(
        first
            .iter()
            .filter(|item| item.id == CheckId::ComputePlanUnscopedCoverage
                && item.subject_key == "i-0abc1234")
            .count(),
        1
    );

    drop(first);
    accepted.coverage_scope = CoverageScope::Unknown;
    let adverse = assess_all(&accepted);
    assert_eq!(
        checked(&adverse, 0).outcome,
        Outcome::NotAssessed(NotAssessedReason::MissingCoverageObservation)
    );
    assert_eq!(checked(&adverse, 1).outcome, Outcome::NotEligible);
    assert_ne!(checked(&adverse, 0).outcome, first_outcome);
    assert!(!matches!(
        checked(&adverse, 0).outcome,
        Outcome::Flagged { .. }
    ));
}

#[test]
fn price_mismatch_reports_specific_reason_and_never_prices() {
    let (resource, hours) = fixture();
    let index = price_index();
    let price = priced(&index, hours);

    let mut period = evidence(&resource, hours, Some(price), PlanKind::Compute);
    period.price_at = crate::prices::p02::PriceInstant::parse("2030-12-19T00:00:00Z").test_value();
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &period).outcome,
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(NotAssessedReason::PricePeriodMismatch)
        }
    );

    let mut dimensions = evidence(&resource, hours, Some(price), PlanKind::Compute);
    dimensions.deployed_instance_type = "c7i.large";
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &dimensions).outcome,
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(
                NotAssessedReason::PriceDimensionMismatch
            )
        }
    );
}

#[test]
fn missing_scope_interval_or_price_never_creates_savings() {
    let (resource, hours) = fixture();
    let mut missing_scope = evidence(&resource, hours, None, PlanKind::Compute);
    missing_scope.coverage_scope = CoverageScope::Unknown;
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &missing_scope).outcome,
        Outcome::NotAssessed(NotAssessedReason::MissingCoverageObservation)
    );
    let mut short = evidence(&resource, hours, None, PlanKind::Compute);
    short.lookback_hours = Some(719);
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &short).outcome,
        Outcome::NotAssessed(NotAssessedReason::IncompleteLookback)
    );
    let mut missing_interval = evidence(&resource, hours, None, PlanKind::Compute);
    missing_interval.lookback_hours = None;
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &missing_interval).outcome,
        Outcome::NotAssessed(NotAssessedReason::MissingLookback)
    );
    let unpriced = evidence(&resource, hours, None, PlanKind::Compute);
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &unpriced).outcome,
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(NotAssessedReason::MissingPrice)
        }
    );
}

#[test]
fn cur2_usage_resource_and_period_are_checked_for_both_check_families() {
    let (resource, hours) = fixture();
    let other_resource = ResourceKey {
        account: resource.account.clone(),
        region: resource.region.clone(),
        kind: resource.kind.clone(),
        id: ResourceId::parse("i-0def4567").test_value(),
    };
    let index = price_index();
    let price = priced(&index, hours);
    for (id, plan_kind) in [
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute),
        (
            CheckId::Ec2InstancePlanUnscopedCoverage,
            PlanKind::Ec2Instance,
        ),
    ] {
        let mut foreign = evidence(&resource, hours, Some(price), plan_kind);
        foreign.on_demand_usage = Some(Cur2UsageEvidence {
            resource: &other_resource,
            period: 202612,
            hours,
        });
        assert_eq!(
            assess(id, &foreign).outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingResourceBinding)
        );

        let mut wrong_period = evidence(&resource, hours, Some(price), plan_kind);
        wrong_period.on_demand_usage = Some(Cur2UsageEvidence {
            resource: &resource,
            period: 202611,
            hours,
        });
        assert_eq!(
            assess(id, &wrong_period).outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingPeriodBinding)
        );

        let mut missing_coverage_period = evidence(&resource, hours, Some(price), plan_kind);
        missing_coverage_period.coverage_period = None;
        assert_eq!(
            assess(id, &missing_coverage_period).outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingPeriodBinding)
        );

        let mut no_coverage_with_billing = evidence(&resource, hours, Some(price), plan_kind);
        no_coverage_with_billing.coverage_period = None;
        no_coverage_with_billing.on_demand_usage = Some(Cur2UsageEvidence {
            resource: &resource,
            period: 202612,
            hours,
        });
        assert_eq!(
            assess(id, &no_coverage_with_billing).outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingPeriodBinding)
        );

        let other_hours =
            UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(3_600_000_000_000))
                .test_value();
        let quoted_other_hours = priced(&index, other_hours);
        let mut quoted_mismatch = evidence(&resource, hours, Some(quoted_other_hours), plan_kind);
        quoted_mismatch.on_demand_usage = Some(Cur2UsageEvidence {
            resource: &resource,
            period: 202612,
            hours,
        });
        assert_eq!(
            assess(id, &quoted_mismatch).outcome,
            Outcome::Flagged {
                observed_on_demand_cost: ObservedCost::Unpriced(
                    NotAssessedReason::PriceUsageMismatch,
                ),
            }
        );
        assert_eq!(
            assess(id, &evidence(&resource, hours, Some(price), plan_kind)).outcome,
            Outcome::Flagged {
                observed_on_demand_cost: ObservedCost::Priced(price.amount()),
            }
        );
        let mut foreign_usage = evidence(&resource, hours, Some(price), plan_kind);
        foreign_usage.on_demand_usage = Some(Cur2UsageEvidence {
            resource: &other_resource,
            period: 202612,
            hours,
        });
        assert_eq!(
            assess(id, &foreign_usage).outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingResourceBinding)
        );
        let mut log = FindingLog::new();
        let published = publish(id, &foreign_usage, publication(8, 8), &mut log)
            .test_value()
            .test_value();
        assert!(published.contains("missing_resource_binding"));
        assert!(published.contains("not_assessed"));
        assert!(!published.contains("flagged_priced"));

        let mut published_foreign_usage = evidence(&resource, hours, Some(price), plan_kind);
        published_foreign_usage.on_demand_usage = Some(Cur2UsageEvidence {
            resource: &other_resource,
            period: 202612,
            hours,
        });
        let foreign_csv = publish(id, &published_foreign_usage, publication(9, 9), &mut log)
            .test_value()
            .test_value();
        assert!(foreign_csv.contains("missing_resource_binding"));
        assert!(foreign_csv.contains("not_assessed"));
        assert!(!foreign_csv.contains("flagged_priced"));

        let mut published_wrong_period = evidence(&resource, hours, Some(price), plan_kind);
        published_wrong_period.on_demand_usage = Some(Cur2UsageEvidence {
            resource: &resource,
            period: 202611,
            hours,
        });
        let wrong_period_csv = publish(id, &published_wrong_period, publication(10, 10), &mut log)
            .test_value()
            .test_value();
        assert!(wrong_period_csv.contains("missing_period_binding"));
        assert!(wrong_period_csv.contains("not_assessed"));
        assert!(!wrong_period_csv.contains("flagged_priced"));

        let mut published_price_mismatch =
            evidence(&resource, hours, Some(quoted_other_hours), plan_kind);
        published_price_mismatch.on_demand_usage = Some(Cur2UsageEvidence {
            resource: &resource,
            period: 202612,
            hours,
        });
        let mismatch_csv = publish(id, &published_price_mismatch, publication(11, 11), &mut log)
            .test_value()
            .test_value();
        assert!(mismatch_csv.contains("price_usage_mismatch"));
        assert!(mismatch_csv.contains("flagged_unpriced"));
        assert!(!mismatch_csv.contains("flagged_priced"));
    }
}

#[test]
fn missing_billing_dependencies_are_not_assessed_for_each_id() {
    let (resource, hours) = fixture();
    for (id, plan_kind) in [
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute),
        (
            CheckId::Ec2InstancePlanUnscopedCoverage,
            PlanKind::Ec2Instance,
        ),
    ] {
        let mut missing_period = evidence(&resource, hours, None, plan_kind);
        missing_period.coverage_period = None;

        let mut mismatched_period = evidence(&resource, hours, None, plan_kind);
        mismatched_period.coverage_period = Some(202611);
        assert_eq!(
            assess(id, &mismatched_period).outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingPeriodBinding)
        );
        assert_eq!(
            assess(id, &missing_period).outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingPeriodBinding)
        );

        let mut missing_usage = evidence(&resource, hours, None, plan_kind);
        missing_usage.on_demand_usage = None;
        assert_eq!(
            assess(id, &missing_usage).outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingPeriodBinding)
        );

        let mut overflow = evidence(&resource, hours, None, plan_kind);
        overflow.lookback_hours = Some(i128::MAX);
        assert_eq!(
            assess(id, &overflow).outcome,
            Outcome::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    assert_eq!(
        decision::validated_billed_hours(Some(202612), Some(202612), None, true, 720,),
        Err(NotAssessedReason::MissingBilledUsage)
    );
}

#[test]
fn publication_rejects_mislabeled_period_without_prior_finding_records_unknown() {
    let (resource, hours) = fixture();
    let index = price_index();
    let price = priced(&index, hours);
    let valid = evidence(&resource, hours, Some(price), PlanKind::Compute);
    let id = CheckId::ComputePlanUnscopedCoverage;
    let mut log = FindingLog::new();
    let mut mislabeled = publication(12, 2);
    mislabeled.period = 202611;

    assert_eq!(
        publish(id, &valid, mislabeled, &mut log),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    assert_eq!(log.len(), 1);
    let unknown = checked(log.entries(), 0);
    assert_eq!(unknown.rule_id(), id.finding_rule_id());
    assert_eq!(unknown.period(), 202612);
    assert_eq!(unknown.envelope().observed_at_ms(), 2);
    assert_eq!(
        unknown.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(unknown.envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(unknown.envelope().next_action(), NextAction::CollectMissing);
    assert_eq!(
        unknown.envelope().context().eligibility(),
        Eligibility::Eligible
    );
}

#[test]
fn publication_rejects_mislabeled_period_and_replaces_stale_pricing() {
    let (resource, hours) = fixture();
    let index = price_index();
    let price = priced(&index, hours);
    let valid = evidence(&resource, hours, Some(price), PlanKind::Compute);
    let id = CheckId::ComputePlanUnscopedCoverage;
    let mut log = FindingLog::new();

    let accepted = publish(id, &valid, publication(1, 1), &mut log)
        .test_value()
        .test_value();
    assert!(accepted.contains("flagged_priced"));
    assert!(accepted.contains("144000000"));
    assert_eq!(log.len(), 1);

    let mut mislabeled = publication(2, 2);
    mislabeled.period = 202611;
    mislabeled.evidence_reference = EvidenceReference::from_bytes([2; 32]);
    assert_eq!(
        publish(id, &valid, mislabeled, &mut log),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    assert_eq!(log.len(), 1);
    let invalidated = *log.entries().get(0).test_value();
    assert_eq!(invalidated.period(), 202612);
    assert_eq!(invalidated.envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(
        invalidated.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        invalidated.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    assert_eq!(
        invalidated.envelope().next_action(),
        NextAction::CollectMissing
    );
    assert_eq!(
        invalidated
            .selected_provenance()
            .evidence_reference()
            .as_bytes(),
        &[2; 32]
    );
    assert_eq!(invalidated.provenance().len(), 2);
    assert!(invalidated.provenance().iter().any(|source| {
        source.observation().amount_basis()
            == (AmountBasis::Gross {
                usd_micros: 144_000_000,
            })
    }));

    let recovered = publish_batch(
        &[PublicationRequest {
            id,
            evidence: &valid,
            observation: publication(3, 3),
        }],
        &mut log,
    )
    .test_value()
    .into_iter()
    .next()
    .test_value()
    .test_value();
    assert!(recovered.contains("flagged_priced"));
    assert!(recovered.contains("144000000"));
    assert_eq!(log.len(), 1);
    assert!(matches!(
        checked(log.entries(), 0).envelope().amount_basis(),
        AmountBasis::Gross {
            usd_micros: 144_000_000
        }
    ));

    let mut batch_valid = publication(4, 4);
    batch_valid.evidence_reference = EvidenceReference::from_bytes([4; 32]);
    let mut batch_mismatch = publication(5, 5);
    batch_mismatch.period = 202611;
    batch_mismatch.evidence_reference = EvidenceReference::from_bytes([5; 32]);
    let batch_requests = [
        PublicationRequest {
            id,
            evidence: &valid,
            observation: batch_valid,
        },
        PublicationRequest {
            id,
            evidence: &valid,
            observation: batch_mismatch,
        },
    ];
    assert_eq!(
        publish_batch(&batch_requests, &mut log),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    let invalidated = *log.entries().get(0).test_value();
    assert_eq!(invalidated.period(), 202612);
    assert_eq!(invalidated.envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(
        invalidated.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        invalidated.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    assert_eq!(
        invalidated.envelope().next_action(),
        NextAction::CollectMissing
    );
    assert_eq!(
        invalidated
            .selected_provenance()
            .evidence_reference()
            .as_bytes(),
        &[5; 32]
    );
    assert!(
        !invalidated
            .provenance()
            .iter()
            .any(|source| source.evidence_reference().as_bytes() == &[4; 32])
    );
    assert!(
        invalidated
            .provenance()
            .iter()
            .any(|source| source.evidence_reference().as_bytes() == &[1; 32])
    );

    let batch_recovery = publish_batch(
        &[PublicationRequest {
            id,
            evidence: &valid,
            observation: publication(6, 6),
        }],
        &mut log,
    )
    .test_value()
    .into_iter()
    .next()
    .test_value()
    .test_value();
    assert!(batch_recovery.contains("flagged_priced"));
    assert!(matches!(
        checked(log.entries(), 0).envelope().amount_basis(),
        AmountBasis::Gross {
            usd_micros: 144_000_000
        }
    ));

    let stale_baseline = *log.entries().get(0).test_value();
    let instance = evidence(&resource, hours, Some(price), PlanKind::Ec2Instance);
    let instance_id = CheckId::Ec2InstancePlanUnscopedCoverage;
    publish(instance_id, &instance, publication(10, 10), &mut log).test_value();
    let unrelated_baseline = *log
        .entries()
        .iter()
        .find(|finding| finding.rule_id() == instance_id.finding_rule_id())
        .test_value();
    let mut stale_mismatch = publication(11, 2);
    stale_mismatch.period = 202611;
    assert_eq!(
        publish(id, &valid, stale_mismatch, &mut log),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    assert_eq!(log.len(), 2);
    assert!(log.entries().contains(&stale_baseline));
    assert!(log.entries().contains(&unrelated_baseline));
    let still_selected = *log
        .entries()
        .iter()
        .find(|finding| finding.rule_id() == id.finding_rule_id())
        .test_value();
    assert_eq!(still_selected.envelope().observed_at_ms(), 6);
    assert!(matches!(
        still_selected.envelope().amount_basis(),
        AmountBasis::Gross {
            usd_micros: 144_000_000
        }
    ));
    assert!(
        !still_selected
            .provenance()
            .iter()
            .any(|source| { source.evidence_reference().as_bytes() == &[11; 32] })
    );

    let instance = evidence(
        &resource,
        hours,
        Some(priced(&index, hours)),
        PlanKind::Ec2Instance,
    );
    let instance_id = CheckId::Ec2InstancePlanUnscopedCoverage;
    let mut instance_log = FindingLog::new();
    assert!(
        publish(instance_id, &instance, publication(7, 7), &mut instance_log)
            .test_value()
            .is_some()
    );
    let mut instance_mismatch = publication(8, 8);
    instance_mismatch.period = 202611;
    assert_eq!(
        publish(instance_id, &instance, instance_mismatch, &mut instance_log),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    assert_eq!(
        checked(instance_log.entries(), 0).envelope().amount_basis(),
        AmountBasis::Absent
    );
    let instance_recovery = publish_batch(
        &[PublicationRequest {
            id: instance_id,
            evidence: &instance,
            observation: publication(9, 9),
        }],
        &mut instance_log,
    )
    .test_value()
    .into_iter()
    .next()
    .test_value()
    .test_value();
    assert!(instance_recovery.contains("flagged_priced"));
    assert!(matches!(
        checked(instance_log.entries(), 0).envelope().amount_basis(),
        AmountBasis::Gross {
            usd_micros: 144_000_000
        }
    ));
}

#[test]
fn stale_mislabeled_observation_is_rejected_without_replacing_newer_findings() {
    let (resource, hours) = fixture();
    let index = price_index();
    let price = priced(&index, hours);
    let compute = evidence(&resource, hours, Some(price), PlanKind::Compute);
    let instance = evidence(&resource, hours, Some(price), PlanKind::Ec2Instance);
    let compute_id = CheckId::ComputePlanUnscopedCoverage;
    let instance_id = CheckId::Ec2InstancePlanUnscopedCoverage;
    let mut log = FindingLog::new();

    publish(compute_id, &compute, publication(1, 1), &mut log).test_value();
    let mut newer_mismatch = publication(2, 2);
    newer_mismatch.period = 202611;
    assert_eq!(
        publish(compute_id, &compute, newer_mismatch, &mut log),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    assert_eq!(
        checked(log.entries(), 0).envelope().amount_basis(),
        AmountBasis::Absent
    );
    let recovered = publish(compute_id, &compute, publication(3, 3), &mut log)
        .test_value()
        .test_value();
    assert!(recovered.contains("flagged_priced"));
    publish(instance_id, &instance, publication(4, 4), &mut log).test_value();
    let before = *log
        .entries()
        .iter()
        .find(|finding| finding.rule_id() == compute_id.finding_rule_id())
        .test_value();
    let unrelated = *log
        .entries()
        .iter()
        .find(|finding| finding.rule_id() == instance_id.finding_rule_id())
        .test_value();

    let mut stale = publication(5, 2);
    stale.period = 202611;
    assert_eq!(
        publish(compute_id, &compute, stale, &mut log),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    assert_eq!(log.len(), 2);
    assert!(log.entries().contains(&before));
    assert!(log.entries().contains(&unrelated));
    let retained = *log
        .entries()
        .iter()
        .find(|finding| finding.rule_id() == compute_id.finding_rule_id())
        .test_value();
    assert_eq!(retained.envelope().observed_at_ms(), 3);
    assert!(matches!(
        retained.envelope().amount_basis(),
        AmountBasis::Gross {
            usd_micros: 144_000_000
        }
    ));
    assert!(
        !retained
            .provenance()
            .iter()
            .any(|source| source.evidence_reference().as_bytes() == &[5; 32])
    );
}

#[test]
fn public_batch_publishes_each_check_id_through_finding_log_and_csv() {
    let (resource, hours) = fixture();
    let index = price_index();
    let price = priced(&index, hours);
    let compute = evidence(&resource, hours, Some(price), PlanKind::Compute);
    let instance = evidence(&resource, hours, Some(price), PlanKind::Ec2Instance);
    let requests = [
        PublicationRequest {
            id: CheckId::ComputePlanUnscopedCoverage,
            evidence: &compute,
            observation: publication(21, 21),
        },
        PublicationRequest {
            id: CheckId::Ec2InstancePlanUnscopedCoverage,
            evidence: &instance,
            observation: publication(22, 22),
        },
    ];
    let mut log = FindingLog::new();
    let rows = publish_batch(&requests, &mut log).test_value();

    assert_eq!(log.len(), 2);
    assert_eq!(rows.len(), 2);
    for (index, id) in [
        CheckId::ComputePlanUnscopedCoverage,
        CheckId::Ec2InstancePlanUnscopedCoverage,
    ]
    .into_iter()
    .enumerate()
    {
        let csv = checked(&rows, index).as_deref().test_value();
        let fields: Vec<&str> = csv.lines().nth(1).test_value().split(',').collect();
        assert_eq!(csv_checked(&fields, 0), check_id_text(id));
        assert_eq!(csv_checked(&fields, 3), "202612");
        assert_eq!(csv_checked(&fields, 8), "144000000");
        assert_eq!(csv_checked(&fields, 10), "flagged_priced");
        assert_eq!(csv_checked(&fields, 9), "observed_on_demand_cost");
    }
    assert_ne!(
        checked(log.entries(), 0).rule_id(),
        checked(log.entries(), 1).rule_id()
    );
}

#[test]
fn each_plan_id_publication_replaces_success_after_lookback_and_scope_loss() {
    let (resource, hours) = fixture();
    let index = price_index();
    let price = priced(&index, hours);

    for (id, plan_kind) in [
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute),
        (
            CheckId::Ec2InstancePlanUnscopedCoverage,
            PlanKind::Ec2Instance,
        ),
    ] {
        let mut evidence = evidence(&resource, hours, Some(price), plan_kind);
        let mut log = FindingLog::new();
        let publish_one = |evidence: &Evidence<'_>, tag, observed_at_ms, log: &mut FindingLog| {
            publish_batch(
                &[PublicationRequest {
                    id,
                    evidence,
                    observation: publication(tag, observed_at_ms),
                }],
                log,
            )
            .test_value()
            .into_iter()
            .next()
            .test_value()
            .test_value()
        };

        let accepted = publish_one(&evidence, 1, 1, &mut log);
        let accepted_fields: Vec<&str> = accepted.lines().nth(1).test_value().split(',').collect();
        assert_eq!(csv_checked(&accepted_fields, 0), check_id_text(id));
        assert_eq!(csv_checked(&accepted_fields, 2), "i-0abc1234");
        assert_eq!(csv_checked(&accepted_fields, 8), "144000000");
        assert_eq!(csv_checked(&accepted_fields, 9), "observed_on_demand_cost");
        assert_eq!(csv_checked(&accepted_fields, 10), "flagged_priced");
        assert_eq!(log.len(), 1);

        evidence.lookback_hours = None;
        let missing_lookback = publish_one(&evidence, 2, 2, &mut log);
        let fields: Vec<&str> = missing_lookback
            .lines()
            .nth(1)
            .test_value()
            .split(',')
            .collect();
        assert_eq!(csv_checked(&fields, 0), check_id_text(id));
        assert_eq!(csv_checked(&fields, 7), "absent");
        assert_eq!(csv_checked(&fields, 10), "not_assessed");
        assert_eq!(csv_checked(&fields, 11), "missing_lookback");
        assert!(!missing_lookback.contains("flagged_priced"));
        assert_eq!(log.len(), 1);
        assert_eq!(
            checked(log.entries(), 0).envelope().amount_basis(),
            AmountBasis::Absent
        );
        assert_eq!(
            checked(log.entries(), 0).envelope().next_action(),
            NextAction::CollectMissing
        );

        evidence.lookback_hours = Some(REQUIRED_LOOKBACK_HOURS);
        evidence.coverage_permille = None;
        let missing_coverage = publish_one(&evidence, 3, 3, &mut log);
        let fields: Vec<&str> = missing_coverage
            .lines()
            .nth(1)
            .test_value()
            .split(',')
            .collect();
        assert_eq!(csv_checked(&fields, 0), check_id_text(id));
        assert_eq!(csv_checked(&fields, 5), "no_coverage");
        assert_eq!(csv_checked(&fields, 7), "absent");
        assert_eq!(csv_checked(&fields, 10), "not_assessed");
        assert_eq!(csv_checked(&fields, 11), "missing_coverage_observation");
        assert_eq!(log.len(), 1);
        assert_eq!(
            checked(log.entries(), 0).envelope().amount_basis(),
            AmountBasis::Absent
        );

        evidence.coverage_permille = Some(900);
        let recovered = publish_one(&evidence, 4, 4, &mut log);
        assert!(recovered.contains("flagged_priced"));
        assert_eq!(
            checked(log.entries(), 0).envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: 144_000_000,
            }
        );

        evidence.coverage_scope = CoverageScope::Unknown;
        let missing_scope = publish_one(&evidence, 5, 5, &mut log);
        let fields: Vec<&str> = missing_scope
            .lines()
            .nth(1)
            .test_value()
            .split(',')
            .collect();
        assert_eq!(csv_checked(&fields, 0), check_id_text(id));
        assert_eq!(csv_checked(&fields, 5), "no_coverage");
        assert_eq!(csv_checked(&fields, 7), "absent");
        assert_eq!(csv_checked(&fields, 10), "not_assessed");
        assert_eq!(csv_checked(&fields, 11), "missing_coverage_observation");
        assert_eq!(csv_checked(&fields, 15), "resolve_scope");
        assert!(!missing_scope.contains("flagged_priced"));
        assert_eq!(log.len(), 1);
        assert_eq!(
            checked(log.entries(), 0).envelope().amount_basis(),
            AmountBasis::Absent
        );
        assert_eq!(
            checked(log.entries(), 0).envelope().next_action(),
            NextAction::ResolveScope
        );

        evidence.coverage_scope = CoverageScope::Unscoped;
        let recovered = publish_one(&evidence, 6, 6, &mut log);
        assert!(recovered.contains("flagged_priced"));

        evidence.coverage_scope = CoverageScope::SubjectScoped;
        assert_eq!(assess(id, &evidence).outcome, Outcome::NotEligible);
        let scoped = publish_one(&evidence, 7, 7, &mut log);
        let fields: Vec<&str> = scoped.lines().nth(1).test_value().split(',').collect();
        assert_eq!(csv_checked(&fields, 0), check_id_text(id));
        assert_eq!(csv_checked(&fields, 7), "uncertain");
        assert_eq!(csv_checked(&fields, 10), "not_eligible");
        assert_eq!(csv_checked(&fields, 15), "review_eligibility");
        assert!(!scoped.contains("flagged_priced"));
        assert_eq!(log.len(), 1);
        assert_eq!(
            checked(log.entries(), 0).envelope().amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );
        assert_eq!(
            checked(log.entries(), 0).envelope().next_action(),
            NextAction::ReviewEligibility
        );
        assert_eq!(checked(log.entries(), 0).envelope().observed_at_ms(), 7);

        evidence.coverage_scope = CoverageScope::Unscoped;
        evidence.coverage_permille = Some(949);
        let below_threshold = publish_one(&evidence, 8, 8, &mut log);
        let fields: Vec<&str> = below_threshold
            .lines()
            .nth(1)
            .test_value()
            .split(',')
            .collect();
        assert_eq!(csv_checked(&fields, 10), "flagged_priced");
        let duplicate = PublicationRequest {
            id,
            evidence: &evidence,
            observation: publication(8, 8),
        };
        assert!(matches!(
            publish_batch(&[duplicate], &mut log),
            Err(PublicationError::DuplicateObservation(_))
        ));
        assert_eq!(log.len(), 1);
        assert_eq!(checked(log.entries(), 0).envelope().observed_at_ms(), 8);

        evidence.coverage_permille = Some(950);
        let threshold = publish_one(&evidence, 9, 9, &mut log);
        let fields: Vec<&str> = threshold.lines().nth(1).test_value().split(',').collect();
        assert_eq!(csv_checked(&fields, 7), "known_zero");
        assert_eq!(csv_checked(&fields, 8), "0");
        assert_eq!(csv_checked(&fields, 10), "below_threshold");
        assert!(!threshold.contains("observed_on_demand_cost"));

        evidence.coverage_permille = Some(951);
        let above_threshold = publish_one(&evidence, 10, 10, &mut log);
        let fields: Vec<&str> = above_threshold
            .lines()
            .nth(1)
            .test_value()
            .split(',')
            .collect();
        assert_eq!(csv_checked(&fields, 7), "known_zero");
        assert_eq!(csv_checked(&fields, 10), "below_threshold");
        assert_eq!(log.len(), 1);
    }
}

#[test]
fn bounded_lookback_hour_maximum_prices_and_overage_replaces_success_as_unknown() {
    let (resource, _) = fixture();
    let index = price_index();
    for (id, plan_kind) in [
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute),
        (
            CheckId::Ec2InstancePlanUnscopedCoverage,
            PlanKind::Ec2Instance,
        ),
    ] {
        let max_hours = UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(720_i128 * 10_000_000_000),
        )
        .test_value();
        let max_price = priced(&index, max_hours);
        let maximum = evidence(&resource, max_hours, Some(max_price), plan_kind);
        let mut log = FindingLog::new();
        let accepted = publish_batch(
            &[PublicationRequest {
                id,
                evidence: &maximum,
                observation: publication(1, 1),
            }],
            &mut log,
        )
        .test_value()
        .into_iter()
        .next()
        .test_value()
        .test_value();
        let fields: Vec<&str> = accepted.lines().nth(1).test_value().split(',').collect();
        assert_eq!(csv_checked(&fields, 0), check_id_text(id));
        assert_eq!(csv_checked(&fields, 7), "gross");
        assert_eq!(csv_checked(&fields, 8), "144000000");
        assert_eq!(csv_checked(&fields, 10), "flagged_priced");

        let over_max_hours = UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(721_i128 * 10_000_000_000),
        )
        .test_value();
        let over_max_price = priced(&index, over_max_hours);
        let over_max = evidence(&resource, over_max_hours, Some(over_max_price), plan_kind);
        let rejected = publish_batch(
            &[PublicationRequest {
                id,
                evidence: &over_max,
                observation: publication(2, 2),
            }],
            &mut log,
        )
        .test_value()
        .into_iter()
        .next()
        .test_value()
        .test_value();
        let fields: Vec<&str> = rejected.lines().nth(1).test_value().split(',').collect();
        assert_eq!(csv_checked(&fields, 0), check_id_text(id));
        assert_eq!(csv_checked(&fields, 5), "no_coverage");
        assert_eq!(csv_checked(&fields, 7), "absent");
        assert_eq!(csv_checked(&fields, 10), "not_assessed");
        assert_eq!(csv_checked(&fields, 11), "invalid_quantity");
        assert_eq!(csv_checked(&fields, 15), "collect_missing");
        assert_eq!(log.len(), 1);
        assert_eq!(
            checked(log.entries(), 0).envelope().amount_basis(),
            AmountBasis::Absent
        );
        assert_eq!(checked(log.entries(), 0).envelope().observed_at_ms(), 2);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, rng_seed: RngSeed::Fixed(20816), ..ProptestConfig::default() })]
    #[test]
    fn public_batch_preserves_bounded_hour_cost_and_replaces_adverse_state(
        hours in 1_u16..721_u16,
        coverage in 949_i128..952_i128,
    ) {
        let (resource, _) = fixture();
        let hours_value = i128::from(hours);
        let billed_hours = UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(hours_value * 10_000_000_000),
        ).test_value();
        let index = price_index();
        let price = priced(&index, billed_hours);

        for (id, plan_kind) in [
            (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute),
            (CheckId::Ec2InstancePlanUnscopedCoverage, PlanKind::Ec2Instance),
        ] {
            let mut evidence = evidence(&resource, billed_hours, Some(price), plan_kind);
            evidence.coverage_permille = Some(coverage);
            let mut log = FindingLog::new();
            let published = |evidence: &Evidence<'_>, tag, observed_at_ms, log: &mut FindingLog| {
                publish_batch(&[PublicationRequest {
                    id,
                    evidence,
                    observation: publication(tag, observed_at_ms),
                }], log)
                .test_value()
                .into_iter()
                .next()
                .test_value()
                .test_value()
            };
            let cost_micros = u64::from(hours) * 200_000;
            let expected_cost_micros = cost_micros.to_string();
            let accepted = published(&evidence, 1, 1, &mut log);
            let fields: Vec<&str> = accepted.lines().nth(1).test_value().split(',').collect();
            prop_assert_eq!(csv_checked(&fields, 0), check_id_text(id));
            prop_assert_eq!(csv_checked(&fields, 2), resource.id.as_str());
            if coverage < 950 {
                prop_assert_eq!(csv_checked(&fields, 7), "gross");
                prop_assert_eq!(csv_checked(&fields, 8), expected_cost_micros.as_str());
                prop_assert_eq!(csv_checked(&fields, 9), "observed_on_demand_cost");
                prop_assert_eq!(csv_checked(&fields, 10), "flagged_priced");
                prop_assert_eq!(
                    checked(log.entries(), 0).envelope().amount_basis(),
                    AmountBasis::Gross {
                        usd_micros: cost_micros,
                    },
                    "flagged coverage must price the observed hourly cost",
                );
            } else {
                prop_assert_eq!(csv_checked(&fields, 7), "known_zero");
                prop_assert_eq!(csv_checked(&fields, 8), "0");
                prop_assert_eq!(csv_checked(&fields, 10), "below_threshold");
                prop_assert_eq!(checked(log.entries(), 0).envelope().amount_basis(), AmountBasis::KnownZero);
            }
            prop_assert_eq!(log.len(), 1);

            evidence.lookback_hours = None;
            let adverse = published(&evidence, 2, 2, &mut log);
            let fields: Vec<&str> = adverse.lines().nth(1).test_value().split(',').collect();
            prop_assert_eq!(csv_checked(&fields, 0), check_id_text(id));
            prop_assert_eq!(csv_checked(&fields, 2), resource.id.as_str());
            prop_assert_eq!(csv_checked(&fields, 7), "absent");
            prop_assert_eq!(csv_checked(&fields, 10), "not_assessed");
            prop_assert_eq!(csv_checked(&fields, 11), "missing_lookback");
            prop_assert_eq!(csv_checked(&fields, 15), "collect_missing");
            prop_assert_eq!(log.len(), 1);
            prop_assert_eq!(checked(log.entries(), 0).envelope().amount_basis(), AmountBasis::Absent);
            prop_assert_eq!(checked(log.entries(), 0).envelope().observed_at_ms(), 2);

            evidence.lookback_hours = Some(REQUIRED_LOOKBACK_HOURS);
            let recovered = published(&evidence, 3, 3, &mut log);
            let fields: Vec<&str> = recovered.lines().nth(1).test_value().split(',').collect();
            prop_assert_eq!(csv_checked(&fields, 0), check_id_text(id));
            prop_assert_eq!(csv_checked(&fields, 2), resource.id.as_str());
            if coverage < 950 {
                prop_assert_eq!(csv_checked(&fields, 8), expected_cost_micros.as_str());
                prop_assert_eq!(csv_checked(&fields, 10), "flagged_priced");
                prop_assert_eq!(
                    checked(log.entries(), 0).envelope().amount_basis(),
                    AmountBasis::Gross {
                        usd_micros: cost_micros,
                    },
                    "flagged coverage must price the observed hourly cost",
                );
            } else {
                prop_assert_eq!(csv_checked(&fields, 8), "0");
                prop_assert_eq!(csv_checked(&fields, 10), "below_threshold");
                prop_assert_eq!(checked(log.entries(), 0).envelope().amount_basis(), AmountBasis::KnownZero);
            }

            evidence.coverage_scope = CoverageScope::SubjectScoped;
            let scoped = published(&evidence, 4, 4, &mut log);
            let fields: Vec<&str> = scoped.lines().nth(1).test_value().split(',').collect();
            prop_assert_eq!(csv_checked(&fields, 0), check_id_text(id));
            prop_assert_eq!(csv_checked(&fields, 2), resource.id.as_str());
            prop_assert_eq!(csv_checked(&fields, 7), "uncertain");
            prop_assert_eq!(csv_checked(&fields, 10), "not_eligible");
            prop_assert_eq!(csv_checked(&fields, 15), "review_eligibility");
            prop_assert!(!scoped.contains("flagged_priced"), "scoped coverage must not be priced");
            prop_assert_eq!(log.len(), 1);
            prop_assert_eq!(
                checked(log.entries(), 0).envelope().amount_basis(),
                AmountBasis::Uncertain { usd_micros: 0 },
                "subject-scoped coverage must not publish a priced amount",
            );
            prop_assert_eq!(checked(log.entries(), 0).envelope().observed_at_ms(), 4);
        }
    }
}

fn publication(tag: u8, observed_at_ms: u64) -> PublicationMetadata {
    PublicationMetadata {
        evidence_reference: EvidenceReference::from_bytes([tag; 32]),
        period: 202612,
        observed_at_ms,
        confidence_permille: 900,
    }
}

#[test]
fn both_ids_publish_valid_adverse_older_replay_and_new_valid_recovery() {
    let (resource, hours) = fixture();
    for (id, plan_kind) in [
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute),
        (
            CheckId::Ec2InstancePlanUnscopedCoverage,
            PlanKind::Ec2Instance,
        ),
    ] {
        let index = price_index();
        let price = priced(&index, hours);
        let priced_evidence = evidence(&resource, hours, Some(price), plan_kind);
        let initial_observation = publication(1, 1);
        let mut log = FindingLog::new();
        let initial_csv = publish(id, &priced_evidence, initial_observation, &mut log)
            .test_value()
            .test_value();
        assert!(initial_csv.contains("flagged_priced"));
        assert!(initial_csv.contains("observed_on_demand_cost"));
        assert!(initial_csv.contains(",assess,"));
        let initial = checked(log.entries(), 0);
        assert_eq!(initial.envelope().next_action(), NextAction::Assess);

        let adverse = evidence(&resource, hours, None, plan_kind);
        let adverse_observation = publication(2, 2);
        let adverse_csv = publish(id, &adverse, adverse_observation, &mut log)
            .test_value()
            .test_value();
        let adverse_fields: Vec<&str> =
            adverse_csv.lines().nth(1).test_value().split(',').collect();
        assert_eq!(csv_checked(&adverse_fields, 4), "2");
        assert_eq!(csv_checked(&adverse_fields, 5), "fresh");
        assert_eq!(csv_checked(&adverse_fields, 6), "none");
        assert_eq!(csv_checked(&adverse_fields, 7), "uncertain");
        assert_eq!(csv_checked(&adverse_fields, 8), "0");
        assert_eq!(csv_checked(&adverse_fields, 9), "uncertain");
        assert_eq!(csv_checked(&adverse_fields, 10), "flagged_unpriced");
        assert_eq!(csv_checked(&adverse_fields, 11), "missing_price");
        assert_eq!(csv_checked(&adverse_fields, 13), hex(&[2; 32]).as_str());
        assert_eq!(csv_checked(&adverse_fields, 15), "collect_missing");
        let adverse_retained = checked(log.entries(), 0);
        assert_eq!(adverse_retained.envelope().observed_at_ms(), 2);
        assert_eq!(
            adverse_retained.envelope().amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );
        assert_eq!(
            adverse_retained.envelope().next_action(),
            NextAction::CollectMissing
        );
        assert_eq!(
            adverse_retained
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            &[2; 32]
        );
        assert_eq!(adverse_retained.provenance().len(), 2);
        assert!(
            adverse_retained
                .provenance()
                .iter()
                .any(|source| source == initial.selected_provenance())
        );
        assert!(matches!(
            publish(id, &adverse, adverse_observation, &mut log),
            Err(PublicationError::DuplicateObservation(_))
        ));
        assert_eq!(checked(log.entries(), 0), adverse_retained);

        assert!(matches!(
            publish(id, &priced_evidence, initial_observation, &mut log),
            Err(PublicationError::Fact(FactError::RevokedObservation))
        ));
        assert_eq!(checked(log.entries(), 0), adverse_retained);

        let recovery_observation = publication(3, 3);
        let recovery_csv = publish(id, &priced_evidence, recovery_observation, &mut log)
            .test_value()
            .test_value();
        let recovery_fields: Vec<&str> = recovery_csv
            .lines()
            .nth(1)
            .test_value()
            .split(',')
            .collect();
        assert_eq!(csv_checked(&recovery_fields, 4), "3");
        assert_eq!(csv_checked(&recovery_fields, 7), "gross");
        assert_eq!(csv_checked(&recovery_fields, 8), "144000000");
        assert_eq!(csv_checked(&recovery_fields, 9), "observed_on_demand_cost");
        assert_eq!(csv_checked(&recovery_fields, 10), "flagged_priced");
        assert_eq!(csv_checked(&recovery_fields, 13), hex(&[3; 32]).as_str());
        assert_eq!(csv_checked(&recovery_fields, 15), "assess");
        assert_eq!(log.len(), 1);
        let recovered = checked(log.entries(), 0);
        assert_eq!(recovered.stable_id(), initial.stable_id());
        assert_eq!(recovered.observation_key(), initial.observation_key());
        assert_eq!(recovered.envelope().observed_at_ms(), 3);
        assert_eq!(recovered.envelope().next_action(), NextAction::Assess);
        assert_eq!(
            recovered.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: 144_000_000
            }
        );
        assert_eq!(
            recovered
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            &[3; 32]
        );
        assert_eq!(recovered.provenance().len(), 3);
        assert!(
            recovered
                .provenance()
                .iter()
                .any(|source| source == initial.selected_provenance())
        );
        assert!(
            recovered
                .provenance()
                .iter()
                .any(|source| source == adverse_retained.selected_provenance())
        );
        assert!(matches!(
            publish(id, &priced_evidence, recovery_observation, &mut log),
            Err(PublicationError::DuplicateObservation(_))
        ));
        assert_eq!(checked(log.entries(), 0), recovered);
    }
}

#[test]
fn every_adverse_class_publishes_its_truthful_selected_state() {
    let (resource, hours) = fixture();
    let mut below = evidence(&resource, hours, None, PlanKind::Compute);
    below.coverage_permille = Some(950);
    let mut ineligible = evidence(&resource, hours, None, PlanKind::Compute);
    ineligible.coverage_scope = CoverageScope::SubjectScoped;
    let mut protected = evidence(&resource, hours, None, PlanKind::Compute);
    protected.exclusion = Some(Exclusion::Protection);
    let mut retained = evidence(&resource, hours, None, PlanKind::Compute);
    retained.exclusion = Some(Exclusion::Retention);
    let mut unknown_scope = evidence(&resource, hours, None, PlanKind::Compute);
    unknown_scope.coverage_scope = CoverageScope::Unknown;
    let mut incomplete = evidence(&resource, hours, None, PlanKind::Compute);
    incomplete.lookback_hours = Some(719);
    let unpriced = evidence(&resource, hours, None, PlanKind::Compute);
    let uncertain = AmountBasis::Uncertain { usd_micros: 0 };
    let cases = [
        (
            below,
            Outcome::BelowThreshold,
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
            Eligibility::Eligible,
            NextAction::Assess,
            "below_threshold",
            "",
        ),
        (
            ineligible,
            Outcome::NotEligible,
            CoverageClass::Fresh,
            ReasonCode::None,
            uncertain,
            Eligibility::Unknown,
            NextAction::ReviewEligibility,
            "not_eligible",
            "",
        ),
        (
            protected,
            Outcome::NotAssessed(NotAssessedReason::Protected),
            CoverageClass::Fresh,
            ReasonCode::None,
            uncertain,
            Eligibility::Unknown,
            NextAction::ReviewEligibility,
            "not_assessed",
            "protected",
        ),
        (
            retained,
            Outcome::NotAssessed(NotAssessedReason::Retained),
            CoverageClass::Fresh,
            ReasonCode::None,
            uncertain,
            Eligibility::Unknown,
            NextAction::ReviewEligibility,
            "not_assessed",
            "retained",
        ),
        (
            unknown_scope,
            Outcome::NotAssessed(NotAssessedReason::MissingCoverageObservation),
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            Eligibility::Eligible,
            NextAction::ResolveScope,
            "not_assessed",
            "missing_coverage_observation",
        ),
        (
            incomplete,
            Outcome::NotAssessed(NotAssessedReason::IncompleteLookback),
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            Eligibility::Eligible,
            NextAction::CollectMissing,
            "not_assessed",
            "incomplete_lookback",
        ),
        (
            unpriced,
            Outcome::Flagged {
                observed_on_demand_cost: ObservedCost::Unpriced(NotAssessedReason::MissingPrice),
            },
            CoverageClass::Fresh,
            ReasonCode::None,
            uncertain,
            Eligibility::Eligible,
            NextAction::CollectMissing,
            "flagged_unpriced",
            "missing_price",
        ),
    ];

    for (
        evidence,
        outcome,
        coverage,
        reason,
        basis,
        eligibility,
        next_action,
        outcome_label,
        detail,
    ) in cases
    {
        assert_eq!(
            assess(CheckId::ComputePlanUnscopedCoverage, &evidence).outcome,
            outcome
        );
        let mut log = FindingLog::new();
        let csv = publish(
            CheckId::ComputePlanUnscopedCoverage,
            &evidence,
            publication(9, 9),
            &mut log,
        )
        .test_value()
        .test_value();
        assert_eq!(log.len(), 1);
        let retained = checked(log.entries(), 0);
        assert_eq!(retained.envelope().coverage_class(), coverage);
        assert_eq!(retained.envelope().reason_code(), reason);
        assert_eq!(retained.envelope().amount_basis(), basis);
        assert_eq!(retained.envelope().context().eligibility(), eligibility);
        assert_eq!(retained.envelope().next_action(), next_action);
        let fields: Vec<&str> = csv.lines().nth(1).test_value().split(',').collect();
        assert_eq!(csv_checked(&fields, 5), coverage_label(coverage));
        assert_eq!(csv_checked(&fields, 6), reason_label(reason));
        assert_eq!(csv_checked(&fields, 7), amount_fields(basis).0);
        assert_eq!(csv_checked(&fields, 10), outcome_label);
        assert_eq!(csv_checked(&fields, 11), detail);
        assert_eq!(csv_checked(&fields, 13), hex(&[9; 32]).as_str());
        assert_eq!(csv_checked(&fields, 15), next_action_label(next_action));
        assert!(!csv.contains("flagged_priced"));
        assert!(!csv.contains("observed_on_demand_cost"));
    }
}

#[test]
fn ec2_id_protection_and_retention_exclusions_publish_unknown_without_cleanup() {
    let (resource, hours) = fixture();
    let index = price_index();
    let price = priced(&index, hours);
    for (id, plan_kind) in [
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute),
        (
            CheckId::Ec2InstancePlanUnscopedCoverage,
            PlanKind::Ec2Instance,
        ),
    ] {
        for (exclusion, reason, detail) in [
            (
                Exclusion::Protection,
                NotAssessedReason::Protected,
                "protected",
            ),
            (
                Exclusion::Retention,
                NotAssessedReason::Retained,
                "retained",
            ),
        ] {
            let mut excluded = evidence(&resource, hours, Some(price), plan_kind);
            excluded.exclusion = Some(exclusion);
            assert_eq!(assess(id, &excluded).outcome, Outcome::NotAssessed(reason));

            let mut log = FindingLog::new();
            let csv = publish(id, &excluded, publication(8, 8), &mut log)
                .test_value()
                .test_value();
            assert_eq!(log.len(), 1);
            let finding = checked(log.entries(), 0);
            assert_eq!(finding.rule_id(), id.finding_rule_id());
            assert_eq!(
                finding.envelope().amount_basis(),
                AmountBasis::Uncertain { usd_micros: 0 }
            );
            assert_eq!(
                finding.envelope().context().eligibility(),
                Eligibility::Unknown
            );
            assert_eq!(
                finding.envelope().next_action(),
                NextAction::ReviewEligibility
            );
            let fields: Vec<&str> = csv.lines().nth(1).test_value().split(',').collect();
            assert_eq!(csv_checked(&fields, 10), "not_assessed");
            assert_eq!(csv_checked(&fields, 11), detail);
            assert_eq!(csv_checked(&fields, 15), "review_eligibility");
            assert!(!csv.contains("flagged_priced"));
            assert!(!csv.contains("observed_on_demand_cost"));
        }
    }
}

#[test]
fn positive_counterexamples_and_exclusions_do_not_flag() {
    let (resource, hours) = fixture();
    let mut scoped = evidence(&resource, hours, None, PlanKind::Compute);
    scoped.coverage_scope = CoverageScope::SubjectScoped;
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &scoped).outcome,
        Outcome::NotEligible
    );
    let mut covered = evidence(&resource, hours, None, PlanKind::Compute);
    covered.coverage_permille = Some(950);
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &covered).outcome,
        Outcome::BelowThreshold
    );
    let mut adjacent = evidence(&resource, hours, None, PlanKind::Compute);
    adjacent.coverage_permille = Some(949);
    assert!(matches!(
        assess(CheckId::ComputePlanUnscopedCoverage, &adjacent).outcome,
        Outcome::Flagged { .. }
    ));
    adjacent.coverage_permille = Some(951);
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &adjacent).outcome,
        Outcome::BelowThreshold
    );

    let instance_id = CheckId::Ec2InstancePlanUnscopedCoverage;
    let mut instance_boundary = evidence(&resource, hours, None, PlanKind::Ec2Instance);
    instance_boundary.coverage_permille = Some(949);
    assert!(matches!(
        assess(instance_id, &instance_boundary).outcome,
        Outcome::Flagged { .. }
    ));
    instance_boundary.coverage_permille = Some(950);
    assert_eq!(
        assess(instance_id, &instance_boundary).outcome,
        Outcome::BelowThreshold
    );
    instance_boundary.coverage_permille = Some(951);
    assert_eq!(
        assess(instance_id, &instance_boundary).outcome,
        Outcome::BelowThreshold
    );

    let mut active_counterexample = evidence(&resource, hours, None, PlanKind::Compute);
    active_counterexample.coverage_scope = CoverageScope::SubjectScoped;
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &active_counterexample).outcome,
        Outcome::NotEligible
    );
    let mut protected = evidence(&resource, hours, None, PlanKind::Compute);
    protected.exclusion = Some(Exclusion::Protection);
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &protected).outcome,
        Outcome::NotAssessed(NotAssessedReason::Protected)
    );
    let mut retained = evidence(&resource, hours, None, PlanKind::Compute);
    retained.exclusion = Some(Exclusion::Retention);
    assert_eq!(
        assess(CheckId::ComputePlanUnscopedCoverage, &retained).outcome,
        Outcome::NotAssessed(NotAssessedReason::Retained)
    );
}
