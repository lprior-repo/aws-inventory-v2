use super::consumer::{
    BatchError, BoundaryOutcome, BoundaryRow, RdsPricingRequest, UnpricedReason,
    project_row_unbound,
};
use super::consumer::{
    project_batch as project_batch_bound, project_row_public as project_row_bound,
};
use super::decision::{Classification, MonthlyRate, classify, threshold_classification};
use super::{CheckId, NotAssessedReason, Protection, RdsEvidence, ResourceKind};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode, STABLE_ID_BYTES,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use crate::prices::{
    p01::Currency,
    p02::{PriceIndex, PriceInstant, ingest_offer_file},
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use std::sync::LazyLock;

fn project_row_unbound_test(row: &BoundaryRow<'_>) -> BoundaryOutcome {
    project_row_unbound(row)
}

fn project_batch_unbound_test(
    rows: &[BoundaryRow<'_>],
) -> Result<Vec<BoundaryOutcome>, super::consumer::BatchError> {
    super::consumer::project_batch_unbound(rows)
}

const THRESHOLD: i128 = 100;
const RATE: i128 = 730_000;
const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"RDS-SKU":{"sku":"RDS-SKU","productFamily":"Database Instance","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1","databaseEngine":"MySQL","instanceType":"db.t3.micro"}},"OTHER-RDS-SKU":{"sku":"OTHER-RDS-SKU","productFamily":"Database Instance","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1","databaseEngine":"MySQL","instanceType":"db.m5.large"}}},"terms":{"OnDemand":{"RDS-SKU":{"RDS-SKU.T1":{"sku":"RDS-SKU","offerTermCode":"T1","effectiveDate":"2025-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"RDS-SKU.T1.Hourly":{"rateCode":"RDS-SKU.T1.Hourly","description":"RDS instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.001"}}}}},"OTHER-RDS-SKU":{"OTHER-RDS-SKU.T1":{"sku":"OTHER-RDS-SKU","offerTermCode":"T1","effectiveDate":"2025-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"OTHER-RDS-SKU.T1.Hourly":{"rateCode":"OTHER-RDS-SKU.T1.Hourly","description":"RDS instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.01"}}}}}}}}"#;

static PRICE_INDEX: LazyLock<PriceIndex> = LazyLock::new(|| {
    ingest_offer_file(Partition::Aws, Region::parse("us-east-1").unwrap(), OFFER)
        .expect("valid test AWS Price List offer")
});
static REGION: LazyLock<Region> = LazyLock::new(|| Region::parse("us-east-1").unwrap());

fn pricing(resource_digest: [u8; 32]) -> RdsPricingRequest<'static> {
    RdsPricingRequest {
        price_index: &PRICE_INDEX,
        partition: Partition::Aws,
        region: &REGION,
        currency: Currency::USD,
        at: PriceInstant::parse("2026-02-01T00:00:00Z").unwrap(),
        resource_digest,
        sku: "RDS-SKU",
        dimension_code: "RDS-SKU.T1.Hourly",
        dimensions: &[
            ("databaseEngine", "MySQL"),
            ("instanceType", "db.t3.micro"),
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonRDS"),
        ],
        term_type: "OnDemand",
        term_attributes: &[],
        applicable_to: &[],
    }
}

fn deployed_reader() -> RdsEvidence {
    reader(Some(0), Some(720))
}

fn deployed_proxy() -> RdsEvidence {
    proxy(Some(0), Some(720))
}

fn reader(connections: Option<i128>, lookback: Option<i128>) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::ReaderInstance,
        connections_in_window: connections,
        connection_metrics_complete: Some(true),
        billed_reader_hours_scaled: Some(7_300_000_000_000),
        billed_resource_digest: Some([7; 32]),
        backend_connections_in_window: None,
        is_reader: Some(true),
        no_failover_duty: Some(true),
        no_read_capacity_duty: Some(true),
        lookback_hours: lookback,
        target_references_complete: Some(true),
        consumer_scope_complete: Some(true),
        has_registered_consumer: Some(false),
        has_latent_consumer: Some(false),
        has_dr_consumer: Some(false),
        owner_confirmed_no_consumer: Some(true),
        protection: None,
        deployed_resource_digest: Some([7; 32]),
        price_identity_digest: super::consumer::request_price_identity_digest(&[
            ("databaseEngine", "MySQL"),
            ("instanceType", "db.t3.micro"),
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonRDS"),
        ]),
        proxy_class_digest: None,
    }
}

fn proxy(connections: Option<i128>, lookback: Option<i128>) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::Proxy,
        connection_metrics_complete: Some(true),
        billed_reader_hours_scaled: None,
        billed_resource_digest: None,
        backend_connections_in_window: Some(0),
        is_reader: None,
        price_identity_digest: None,
        proxy_class_digest: None,
        ..reader(connections, lookback)
    }
}

fn resolved() -> MonthlyRate {
    MonthlyRate::unbound(Some(RATE))
}

fn missing() -> MonthlyRate {
    MonthlyRate::unbound(None)
}

#[test]
fn idle_reader_matches_only_idle_reader_id() {
    let e = reader(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), THRESHOLD),
        Classification::Priced {
            monthly_savings: RATE
        }
    );
    assert_eq!(
        classify(CheckId::UnusedProxy, &e, &resolved(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn unused_proxy_matches_only_unused_proxy_id() {
    let e = proxy(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::UnusedProxy, &e, &resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable)
    );
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn one_reader_connection_is_a_near_miss() {
    let evidence = reader(Some(1), Some(720));
    assert_eq!(
        classify(CheckId::IdleReader, &evidence, &resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        project_row_unbound_test(&row(CheckId::IdleReader, evidence, resolved())),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::BelowThreshold,
        }
    );
}

#[test]
fn active_reader_is_a_counterexample_with_no_match() {
    let e = reader(Some(1), Some(720));
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
    let row = row(CheckId::IdleReader, e, resolved());
    assert_eq!(
        project_row_unbound_test(&row),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::BelowThreshold,
        }
    );
}

#[test]
fn missing_connections_is_not_assessed() {
    let e = reader(None, Some(720));
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingConnections)
    );
}

#[test]
fn missing_lookback_interval_is_not_assessed() {
    let e = reader(Some(0), None);
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    );
    assert_eq!(
        project_row_unbound_test(&row(CheckId::IdleReader, e, resolved())),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingLookbackHours),
        }
    );
}

#[test]
fn short_lookback_is_invalid_for_both_ids_through_consumer() {
    let cases = [
        (CheckId::IdleReader, reader(Some(0), Some(719))),
        (CheckId::UnusedProxy, proxy(Some(0), Some(719))),
    ];
    for (check, evidence) in cases {
        let outcome = project_row_unbound_test(&row(check, evidence, resolved()));
        assert_eq!(
            outcome,
            BoundaryOutcome::NotPriced {
                check,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::InvalidQuantity),
            }
        );
        assert_eq!(outcome.monthly_savings(), None);
    }
}

#[test]
fn exact_zero_is_the_only_idle_reader_connection_count() {
    for connections in [Some(1), Some(2), Some(5)] {
        let evidence = reader(connections, Some(720));
        assert_eq!(
            classify(CheckId::IdleReader, &evidence, &resolved(), THRESHOLD),
            Classification::BelowThreshold { delta: 0 }
        );
        let outcome = project_row_unbound_test(&row(CheckId::IdleReader, evidence, resolved()));
        assert_eq!(
            outcome,
            BoundaryOutcome::NotPriced {
                check: CheckId::IdleReader,
                reason: UnpricedReason::BelowThreshold,
            }
        );
        assert_eq!(outcome.monthly_savings(), None);
    }
}

#[test]
fn reader_duty_must_be_proven_and_clear() {
    for evidence in [
        RdsEvidence {
            no_failover_duty: None,
            ..reader(Some(0), Some(720))
        },
        RdsEvidence {
            no_read_capacity_duty: None,
            ..reader(Some(0), Some(720))
        },
        RdsEvidence {
            no_failover_duty: Some(false),
            ..reader(Some(0), Some(720))
        },
        RdsEvidence {
            no_read_capacity_duty: Some(false),
            ..reader(Some(0), Some(720))
        },
    ] {
        let expected =
            if evidence.no_failover_duty.is_none() || evidence.no_read_capacity_duty.is_none() {
                Classification::NotAssessed(NotAssessedReason::MissingReaderDutyEvidence)
            } else {
                Classification::BelowThreshold { delta: 0 }
            };
        assert_eq!(
            classify(CheckId::IdleReader, &evidence, &resolved(), THRESHOLD),
            expected
        );
        assert!(
            project_row_unbound_test(&row(CheckId::IdleReader, evidence, resolved()))
                .monthly_savings()
                .is_none()
        );
    }
    for evidence in [
        RdsEvidence {
            no_failover_duty: Some(false),
            ..reader(Some(0), Some(720))
        },
        RdsEvidence {
            no_read_capacity_duty: Some(false),
            ..reader(Some(0), Some(720))
        },
    ] {
        assert_eq!(
            classify(CheckId::IdleReader, &evidence, &resolved(), THRESHOLD),
            Classification::BelowThreshold { delta: 0 }
        );
    }
}

#[test]
fn proxy_missing_reference_and_consumer_evidence_is_not_assessed() {
    let cases = [
        (
            RdsEvidence {
                connection_metrics_complete: None,
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingConnectionMetrics,
        ),
        (
            RdsEvidence {
                connection_metrics_complete: Some(false),
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingConnectionMetrics,
        ),
        (
            RdsEvidence {
                backend_connections_in_window: None,
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingProxyMetrics,
        ),
        (
            RdsEvidence {
                target_references_complete: None,
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingProxyReferences,
        ),
        (
            RdsEvidence {
                consumer_scope_complete: None,
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingProxyReferences,
        ),
        (
            RdsEvidence {
                has_registered_consumer: None,
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingProxyConsumerEvidence,
        ),
        (
            RdsEvidence {
                has_latent_consumer: None,
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingProxyConsumerEvidence,
        ),
        (
            RdsEvidence {
                has_dr_consumer: None,
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingProxyConsumerEvidence,
        ),
        (
            RdsEvidence {
                owner_confirmed_no_consumer: None,
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingProxyConsumerEvidence,
        ),
        (
            RdsEvidence {
                target_references_complete: Some(false),
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingProxyReferences,
        ),
        (
            RdsEvidence {
                consumer_scope_complete: Some(false),
                ..proxy(Some(0), Some(720))
            },
            NotAssessedReason::MissingProxyReferences,
        ),
    ];
    for (evidence, reason) in cases {
        assert_eq!(
            classify(CheckId::UnusedProxy, &evidence, &resolved(), THRESHOLD),
            Classification::NotAssessed(reason)
        );
        assert!(
            project_row_unbound_test(&row(CheckId::UnusedProxy, evidence, resolved()))
                .monthly_savings()
                .is_none()
        );
    }
    for evidence in [
        RdsEvidence {
            has_registered_consumer: Some(true),
            ..proxy(Some(0), Some(720))
        },
        RdsEvidence {
            has_latent_consumer: Some(true),
            ..proxy(Some(0), Some(720))
        },
        RdsEvidence {
            has_dr_consumer: Some(true),
            ..proxy(Some(0), Some(720))
        },
    ] {
        assert_eq!(
            classify(CheckId::UnusedProxy, &evidence, &resolved(), THRESHOLD),
            Classification::BelowThreshold { delta: 0 }
        );
        assert!(
            project_row_unbound_test(&row(CheckId::UnusedProxy, evidence, resolved()))
                .monthly_savings()
                .is_none()
        );
    }
    for evidence in [
        RdsEvidence {
            target_references_complete: Some(false),
            ..proxy(Some(0), Some(720))
        },
        RdsEvidence {
            consumer_scope_complete: Some(false),
            ..proxy(Some(0), Some(720))
        },
    ] {
        assert_eq!(
            classify(CheckId::UnusedProxy, &evidence, &resolved(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingProxyReferences)
        );
        assert!(
            project_row_unbound_test(&row(CheckId::UnusedProxy, evidence, resolved()))
                .monthly_savings()
                .is_none()
        );
    }
}

#[test]
fn proxy_missing_target_or_consumer_scope_is_not_assessed() {
    for evidence in [
        RdsEvidence {
            target_references_complete: None,
            ..proxy(Some(0), Some(720))
        },
        RdsEvidence {
            consumer_scope_complete: None,
            ..proxy(Some(0), Some(720))
        },
        RdsEvidence {
            owner_confirmed_no_consumer: None,
            ..proxy(Some(0), Some(720))
        },
    ] {
        let result = project_row_unbound_test(&row(CheckId::UnusedProxy, evidence, resolved()));
        assert!(matches!(
            result,
            BoundaryOutcome::NotPriced {
                reason: UnpricedReason::NotAssessed(_),
                ..
            }
        ));
        assert_eq!(result.monthly_savings(), None);
    }
}

#[test]
fn proxy_one_client_connection_is_a_near_miss() {
    let evidence = proxy(Some(1), Some(720));
    assert_eq!(
        classify(CheckId::UnusedProxy, &evidence, &resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn missing_deployed_identity_is_not_assessed() {
    let e = RdsEvidence {
        deployed_resource_digest: None,
        ..reader(Some(0), Some(720))
    };
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
}

#[test]
fn billed_reader_quantity_must_be_present_nonnegative_and_bound_to_deployed_resource() {
    let baseline = reader(Some(0), Some(720));
    for evidence in [
        RdsEvidence {
            billed_reader_hours_scaled: None,
            ..baseline
        },
        RdsEvidence {
            billed_reader_hours_scaled: Some(-1),
            ..baseline
        },
        RdsEvidence {
            billed_resource_digest: Some([8; 32]),
            ..baseline
        },
    ] {
        let expected = if evidence.billed_reader_hours_scaled == Some(-1) {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity)
        };
        assert_eq!(
            classify(CheckId::IdleReader, &evidence, &resolved(), THRESHOLD),
            expected
        );
    }
}

#[test]
fn missing_monthly_rate_is_not_assessed_no_savings_claimed() {
    let e = reader(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleReader, &e, &missing(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate)
    );
}

#[test]
fn negative_quantities_are_invalid() {
    let e = reader(Some(-1), Some(720));
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let next_e = reader(Some(0), Some(-720));
    assert_eq!(
        classify(CheckId::IdleReader, &next_e, &resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn a_supplied_scalar_cannot_override_the_catalog_quote() {
    let e = reader(Some(0), Some(720));
    assert_eq!(
        project_row_unbound_test(&row(
            CheckId::IdleReader,
            e,
            MonthlyRate::unbound(Some(i128::MAX))
        )),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: [7; 32],
            monthly_savings: RATE,
        }
    );
}

#[test]
fn reader_role_must_be_proven_for_idle_reader_pricing() {
    let mut false_role = reader(Some(0), Some(720));
    false_role.is_reader = Some(false);
    let mut unknown_role = reader(Some(0), Some(720));
    unknown_role.is_reader = None;

    for evidence in [false_role, unknown_role] {
        assert_eq!(
            classify(CheckId::IdleReader, &evidence, &resolved(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingReaderRole)
        );
        assert!(
            project_row_unbound_test(&row(CheckId::IdleReader, evidence, resolved()))
                .monthly_savings()
                .is_none()
        );
    }
}

#[test]
fn negative_rate_is_not_a_resolved_rate() {
    let e = reader(Some(0), Some(720));
    let rate = MonthlyRate::unbound(Some(-1));
    assert_eq!(
        classify(CheckId::IdleReader, &e, &rate, THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    assert_eq!(
        project_row_unbound_test(&row(CheckId::IdleReader, e, rate)),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: [7; 32],
            monthly_savings: RATE,
        }
    );
}

#[test]
fn rejected_case_after_valid_case_has_no_stale_result() {
    let good = row(CheckId::IdleReader, reader(Some(0), Some(720)), resolved());
    let bad = row(CheckId::IdleReader, reader(None, Some(720)), resolved());
    let first = project_row_unbound_test(&good);
    assert!(first.monthly_savings().is_some());
    let second = project_row_unbound_test(&bad);
    assert_eq!(
        second,
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingConnections),
        }
    );
    assert!(second.monthly_savings().is_none());
    assert_eq!(project_row_unbound_test(&good), first);
}

#[test]
fn rejection_then_recovery_recomputes_for_both_ids() {
    let cases = [
        (
            CheckId::IdleReader,
            reader(Some(0), Some(720)),
            reader(Some(0), Some(719)),
        ),
        (
            CheckId::UnusedProxy,
            proxy(Some(0), Some(720)),
            proxy(Some(0), Some(0)),
        ),
    ];
    for (check, valid, invalid) in cases {
        let good = row(check, valid, resolved());
        let bad = row(check, invalid, resolved());
        let expected = if check == CheckId::IdleReader {
            BoundaryOutcome::Priced {
                check,
                deployed_resource_digest: [7; 32],
                monthly_savings: RATE,
            }
        } else {
            BoundaryOutcome::NotPriced {
                check,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
            }
        };
        assert_eq!(project_row_unbound_test(&good), expected);
        assert_eq!(project_row_unbound_test(&bad).monthly_savings(), None);
    }
}

#[test]
fn protection_blocks_cleanup_guidance() {
    let e = RdsEvidence {
        protection: Some(Protection::DeletionProtection),
        ..reader(Some(0), Some(720))
    };
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    );
    let next_e = RdsEvidence {
        protection: Some(Protection::BackupRetention),
        ..proxy(Some(0), Some(720))
    };
    assert_eq!(
        classify(CheckId::UnusedProxy, &next_e, &resolved(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    );
    let active = RdsEvidence {
        protection: Some(Protection::DeletionProtection),
        ..reader(Some(1), Some(720))
    };
    assert_eq!(
        classify(CheckId::IdleReader, &active, &resolved(), THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
}

#[test]
fn threshold_decision_is_exclusive() {
    assert_eq!(
        threshold_classification(THRESHOLD, THRESHOLD),
        Classification::Priced {
            monthly_savings: THRESHOLD
        }
    );
    assert_eq!(
        threshold_classification(THRESHOLD - 1, THRESHOLD),
        Classification::BelowThreshold {
            delta: THRESHOLD - 1
        }
    );
    assert_eq!(
        threshold_classification(0, THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-1, THRESHOLD),
        Classification::BelowThreshold { delta: -1 }
    );
}

#[test]
fn savings_below_threshold_do_not_flag() {
    let e = reader(Some(0), Some(720));
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), RATE + 1),
        Classification::BelowThreshold { delta: RATE }
    );
    assert_eq!(
        classify(CheckId::IdleReader, &e, &resolved(), RATE),
        Classification::Priced {
            monthly_savings: RATE
        }
    );
}

fn row(check: CheckId, evidence: RdsEvidence, _rate: MonthlyRate) -> BoundaryRow<'static> {
    let resource_digest = evidence.deployed_resource_digest.unwrap_or([7; 32]);
    BoundaryRow {
        check,
        evidence,
        pricing: pricing(resource_digest),
        savings_threshold: THRESHOLD,
    }
}

fn finding(rule_id: &'static [u8], resource_id: &'static str) -> Finding {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
        .expect("valid test context");
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })
    .expect("valid test envelope");
    let kind = if rule_id == CheckId::IdleReader.finding_rule_id() {
        "AWS::RDS::DBInstance"
    } else {
        "AWS::RDS::Proxy"
    };
    let resource = resource(kind, resource_id);
    let subject = resource.id.as_str().as_bytes();
    Finding::new(&crate::evidence::fact::FindingInput {
        rule_id,
        rule_version: b"1",
        subject_key: &subject,
        evidence_source: b"wrds02-test",
        evidence_reference: EvidenceReference::from_bytes([0; STABLE_ID_BYTES]),
        period: 1,
        envelope,
    })
    .expect("valid test finding")
}

fn resource(kind: &'static str, resource_id: &'static str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account"),
        region: Region::parse("us-east-1").expect("valid region"),
        kind: Kind::parse(kind).expect("valid kind"),
        id: ResourceId::parse(resource_id).expect("valid resource id"),
    }
}

#[test]
fn public_projection_binds_each_policy_result_to_current_report_findings() {
    let reader_finding = finding(CheckId::IdleReader.finding_rule_id(), "db-reader");
    let proxy_finding = finding(CheckId::UnusedProxy.finding_rule_id(), "proxy-unused");
    let reader_resource = resource("AWS::RDS::DBInstance", "db-reader");
    let proxy_resource = resource("AWS::RDS::Proxy", "proxy-unused");
    let findings = [&reader_finding, &proxy_finding];
    let resources = [reader_resource.clone(), proxy_resource.clone()];
    let view = report_view(&findings, &resources);
    let mut reader_row = row(CheckId::IdleReader, reader(Some(0), Some(720)), resolved());
    reader_row.evidence.deployed_resource_digest = Some(*reader_resource.digest().as_bytes());
    reader_row.evidence.billed_resource_digest = Some(*reader_resource.digest().as_bytes());
    reader_row.pricing.resource_digest = *reader_resource.digest().as_bytes();
    let mut proxy_row = row(CheckId::UnusedProxy, proxy(Some(0), Some(720)), resolved());
    proxy_row.evidence.deployed_resource_digest = Some(*proxy_resource.digest().as_bytes());
    proxy_row.pricing.resource_digest = *proxy_resource.digest().as_bytes();

    let reader_bound = project_row_bound(&view, &reader_row).expect("current reader finding");
    assert_eq!(
        reader_bound.finding().finding().stable_id(),
        reader_finding.stable_id()
    );
    assert_eq!(
        reader_bound.outcome(),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: *reader_resource.digest().as_bytes(),
            monthly_savings: RATE,
        }
    );
    let mut amount_buffer = String::new();
    let recommendation = reader_bound
        .savings_recommendation(&mut amount_buffer)
        .expect("priced policy result binds its amount to report savings input");
    assert_eq!(recommendation.finding_id(), reader_finding.stable_id());
    assert_eq!(
        recommendation.amount().expect("priced amount").as_str(),
        "0.73"
    );

    let proxy_bound = project_row_bound(&view, &proxy_row).expect("current proxy finding");
    assert_eq!(
        proxy_bound.finding().finding().stable_id(),
        proxy_finding.stable_id()
    );
    assert_eq!(
        proxy_bound.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );
    let mut proxy_amount_buffer = String::new();
    let proxy_recommendation = proxy_bound
        .savings_recommendation(&mut proxy_amount_buffer)
        .expect("unpriced proxy remains representable without amount");
    assert_eq!(proxy_recommendation.finding_id(), proxy_finding.stable_id());
    assert_eq!(proxy_recommendation.amount(), None);
}

fn public_boundary_oracle(
    check: CheckId,
    evidence: RdsEvidence,
    reader_quote_available: bool,
    savings_threshold: i128,
) -> BoundaryOutcome {
    if !matches!(
        (check, evidence.kind),
        (CheckId::IdleReader, ResourceKind::ReaderInstance)
            | (CheckId::UnusedProxy, ResourceKind::Proxy)
    ) {
        return BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotEligible,
        };
    }
    if evidence.deployed_resource_digest.is_none() {
        return BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
        };
    }
    if evidence.connection_metrics_complete != Some(true) {
        return BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingConnectionMetrics),
        };
    }
    if matches!(evidence.connections_in_window, Some(value) if value < 0)
        || matches!(evidence.backend_connections_in_window, Some(value) if value < 0)
        || matches!(evidence.lookback_hours, Some(value) if value < 720)
    {
        return BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::InvalidQuantity),
        };
    }
    let Some(connections) = evidence.connections_in_window else {
        return BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingConnections),
        };
    };
    if evidence.lookback_hours.is_none() {
        return BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingLookbackHours),
        };
    }
    if connections != 0 {
        return BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::BelowThreshold,
        };
    }
    if evidence.protection.is_some() {
        return BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::RetentionProtected),
        };
    }
    match check {
        CheckId::IdleReader if !reader_quote_available => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        },
        CheckId::IdleReader if RATE > 0 && RATE >= savings_threshold => {
            let deployed_resource_digest = match evidence.deployed_resource_digest {
                Some(digest) => digest,
                None => {
                    return BoundaryOutcome::NotPriced {
                        check,
                        reason: UnpricedReason::NotAssessed(
                            NotAssessedReason::MissingDeployedIdentity,
                        ),
                    };
                }
            };
            BoundaryOutcome::Priced {
                check,
                deployed_resource_digest,
                monthly_savings: RATE,
            }
        }
        CheckId::IdleReader => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::BelowThreshold,
        },
        CheckId::UnusedProxy => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        },
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(20261220),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_boundary_pricing_threshold_oracle_is_exact_on_both_sides(
        savings_threshold in (RATE - 1)..=(RATE + 1),
    ) {
        let reader_finding = finding(CheckId::IdleReader.finding_rule_id(), "db-reader");
        let reader_resource = resource("AWS::RDS::DBInstance", "db-reader");
        let findings = [&reader_finding];
        let resources = [reader_resource.clone()];
        let view = report_view(&findings, &resources);
        let mut evidence = reader(Some(0), Some(720));
        evidence.deployed_resource_digest = Some(*reader_resource.digest().as_bytes());
        evidence.billed_resource_digest = Some(*reader_resource.digest().as_bytes());
        let mut policy_row = row(CheckId::IdleReader, evidence, resolved());
        policy_row.pricing.resource_digest = *reader_resource.digest().as_bytes();
        policy_row.savings_threshold = savings_threshold;
        let outcome = project_row_bound(&view, &policy_row)
            .map(|bound| (bound.outcome(), bound.monthly_savings()));
        let expected = if RATE > 0 && RATE >= savings_threshold {
            BoundaryOutcome::Priced {
                check: CheckId::IdleReader,
                deployed_resource_digest: *reader_resource.digest().as_bytes(),
                monthly_savings: RATE,
            }
        } else {
            BoundaryOutcome::NotPriced {
                check: CheckId::IdleReader,
                reason: UnpricedReason::BelowThreshold,
            }
        };
        let expected_savings = expected.monthly_savings();
        prop_assert_eq!(outcome, Ok((expected, expected_savings)));
    }

    #[test]
    fn public_boundary_matches_independent_evidence_oracle(
        reader_connections in prop_oneof![Just(None), (-2_i16..=8).prop_map(|n| Some(i128::from(n)))],
        reader_hours in prop_oneof![Just(None), (-1_i16..=744).prop_map(|n| Some(i128::from(n)))],
        reader_protected in any::<bool>(),
        proxy_connections in prop_oneof![Just(None), (-2_i16..=8).prop_map(|n| Some(i128::from(n)))],
        proxy_hours in prop_oneof![Just(None), (-1_i16..=744).prop_map(|n| Some(i128::from(n)))],
        proxy_protected in any::<bool>(),
        reader_threshold in 0_i128..=(RATE * 2),
    ) {
        let reader_finding = finding(CheckId::IdleReader.finding_rule_id(), "db-reader");
        let proxy_finding = finding(CheckId::UnusedProxy.finding_rule_id(), "proxy-unused");
        let reader_resource = resource("AWS::RDS::DBInstance", "db-reader");
        let proxy_resource = resource("AWS::RDS::Proxy", "proxy-unused");
        let findings = [&reader_finding, &proxy_finding];
        let resources = [reader_resource.clone(), proxy_resource.clone()];
        let view = report_view(&findings, &resources);

        let mut reader_evidence = reader(reader_connections, reader_hours);
        reader_evidence.protection = reader_protected.then_some(Protection::DeletionProtection);
        reader_evidence.deployed_resource_digest = Some(*reader_resource.digest().as_bytes());
        reader_evidence.billed_resource_digest = Some(*reader_resource.digest().as_bytes());
        let mut reader_row = row(CheckId::IdleReader, reader_evidence, resolved());
        reader_row.pricing.resource_digest = *reader_resource.digest().as_bytes();
        reader_row.savings_threshold = i128::from(reader_threshold);
        let reader_expected = public_boundary_oracle(
            CheckId::IdleReader,
            reader_evidence,
            true,
            i128::from(reader_threshold),
        );
        let reader_actual = project_row_bound(&view, &reader_row).map(|bound| {
            (
                bound.outcome(),
                bound.finding().finding().rule_id(),
            )
        });
        prop_assert_eq!(
            reader_actual,
            Ok((reader_expected, CheckId::IdleReader.finding_rule_id()))
        );
        reader_row.pricing.sku = "ABSENT-SKU";
        let no_quote_expected = public_boundary_oracle(
            CheckId::IdleReader,
            reader_evidence,
            false,
            i128::from(reader_threshold),
        );
        let no_quote_actual = project_row_bound(&view, &reader_row)
            .map(|bound| (bound.outcome(), bound.monthly_savings()));
        prop_assert_eq!(no_quote_actual, Ok((no_quote_expected, None)));

        let mut proxy_evidence = proxy(proxy_connections, proxy_hours);
        proxy_evidence.protection = proxy_protected.then_some(Protection::BackupRetention);
        proxy_evidence.deployed_resource_digest = Some(*proxy_resource.digest().as_bytes());
        let mut proxy_row = row(CheckId::UnusedProxy, proxy_evidence, resolved());
        proxy_row.pricing.resource_digest = *proxy_resource.digest().as_bytes();
        let proxy_expected = public_boundary_oracle(
            CheckId::UnusedProxy,
            proxy_evidence,
            false,
            i128::from(reader_threshold),
        );
        let proxy_actual = project_row_bound(&view, &proxy_row).map(|bound| {
            (
                bound.check(),
                bound.finding().finding().rule_id(),
                bound.outcome(),
            )
        });
        prop_assert_eq!(
            proxy_actual,
            Ok((
                CheckId::UnusedProxy,
                CheckId::UnusedProxy.finding_rule_id(),
                proxy_expected,
            ))
        );
    }
}

#[test]
fn public_bound_projection_rejects_stale_evidence_and_duplicate_proxy_then_recovers() {
    let reader_finding = finding(CheckId::IdleReader.finding_rule_id(), "db-reader");
    let proxy_finding = finding(CheckId::UnusedProxy.finding_rule_id(), "proxy-unused");
    let reader_resource = resource("AWS::RDS::DBInstance", "db-reader");
    let proxy_resource = resource("AWS::RDS::Proxy", "proxy-unused");
    let reader_digest = *reader_resource.digest().as_bytes();
    let proxy_digest = *proxy_resource.digest().as_bytes();
    let findings = [&reader_finding, &proxy_finding];
    let resources = [reader_resource, proxy_resource];
    let view = report_view(&findings, &resources);
    let mut valid_reader = row(CheckId::IdleReader, reader(Some(0), Some(720)), resolved());
    valid_reader.evidence.deployed_resource_digest = Some(reader_digest);
    valid_reader.evidence.billed_resource_digest = Some(reader_digest);
    valid_reader.pricing.resource_digest = reader_digest;

    let accepted = project_row_bound(&view, &valid_reader).expect("current reader binding");
    assert_eq!(
        accepted.outcome(),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: reader_digest,
            monthly_savings: RATE,
        }
    );

    let mut missing_interval = row(
        CheckId::IdleReader,
        RdsEvidence {
            lookback_hours: None,
            ..reader(Some(0), Some(720))
        },
        resolved(),
    );
    missing_interval.evidence.deployed_resource_digest = Some(reader_digest);
    missing_interval.evidence.billed_resource_digest = Some(reader_digest);
    missing_interval.pricing.resource_digest = reader_digest;
    let rejected = project_row_bound(&view, &missing_interval)
        .expect("stale observation does not invalidate resource binding");
    assert_eq!(
        rejected.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingLookbackHours),
        }
    );
    assert_eq!(rejected.monthly_savings(), None);

    let mut active_reader = row(CheckId::IdleReader, reader(Some(1), Some(720)), resolved());
    active_reader.evidence.deployed_resource_digest = Some(reader_digest);
    active_reader.evidence.billed_resource_digest = Some(reader_digest);
    active_reader.pricing.resource_digest = reader_digest;
    assert_eq!(
        project_row_bound(&view, &active_reader)
            .expect("active reader still matches its finding")
            .outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::BelowThreshold,
        }
    );

    assert_eq!(
        project_row_bound(&view, &valid_reader)
            .expect("recovery uses the same current finding")
            .outcome(),
        accepted.outcome()
    );

    let mut proxy_row = row(CheckId::UnusedProxy, proxy(Some(0), Some(720)), resolved());
    proxy_row.evidence.deployed_resource_digest = Some(proxy_digest);
    proxy_row.pricing.resource_digest = proxy_digest;
    let proxy_accepted = project_row_bound(&view, &proxy_row).expect("current proxy binding");
    assert_eq!(
        proxy_accepted.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );
    let mut missing_proxy_interval = row(
        CheckId::UnusedProxy,
        RdsEvidence {
            lookback_hours: None,
            ..proxy(Some(0), Some(720))
        },
        resolved(),
    );
    missing_proxy_interval.evidence.deployed_resource_digest = Some(proxy_digest);
    missing_proxy_interval.pricing.resource_digest = proxy_digest;
    let rejected_proxy = project_row_bound(&view, &missing_proxy_interval)
        .expect("missing proxy observation does not invalidate resource binding");
    assert_eq!(
        rejected_proxy.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingLookbackHours),
        }
    );
    assert_eq!(rejected_proxy.monthly_savings(), None);
    assert_eq!(
        project_row_bound(&view, &proxy_row)
            .expect("proxy recovers after missing interval")
            .outcome(),
        proxy_accepted.outcome()
    );
    assert_eq!(
        project_batch_bound(&view, &[proxy_row, missing_proxy_interval]),
        Err(BatchError::DuplicateBinding)
    );
    assert_eq!(
        project_row_bound(&view, &proxy_row)
            .expect("proxy recovers after duplicate rejection")
            .outcome(),
        proxy_accepted.outcome()
    );
    let mut active_proxy = row(CheckId::UnusedProxy, proxy(Some(1), Some(720)), resolved());
    active_proxy.evidence.deployed_resource_digest = Some(proxy_digest);
    active_proxy.pricing.resource_digest = proxy_digest;
    assert_eq!(
        project_row_bound(&view, &active_proxy)
            .expect("active proxy still binds its current finding")
            .outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::BelowThreshold,
        }
    );
    let mut stale_proxy = row(
        CheckId::UnusedProxy,
        RdsEvidence {
            lookback_hours: None,
            ..proxy(Some(0), Some(720))
        },
        resolved(),
    );
    stale_proxy.evidence.deployed_resource_digest = Some(proxy_digest);
    stale_proxy.pricing.resource_digest = proxy_digest;
    assert_eq!(
        project_row_bound(&view, &stale_proxy)
            .expect("stale proxy still binds its current finding")
            .outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingLookbackHours),
        }
    );
    assert_eq!(
        project_row_bound(&view, &proxy_row)
            .expect("proxy recovers after stale observation")
            .outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );
    assert_eq!(
        project_batch_bound(&view, &[proxy_row, proxy_row]),
        Err(BatchError::DuplicateBinding)
    );
    assert_eq!(
        project_row_bound(&view, &valid_reader)
            .expect("valid public projection recovers after duplicate rejection")
            .outcome(),
        accepted.outcome()
    );
}

#[test]
fn public_row_rejects_quote_for_wrong_observed_price_identity() {
    let reader_finding = finding(CheckId::IdleReader.finding_rule_id(), "db-reader");
    let reader_resource = resource("AWS::RDS::DBInstance", "db-reader");
    let findings = [&reader_finding];
    let resources = [reader_resource.clone()];
    let view = report_view(&findings, &resources);
    let digest = *reader_resource.digest().as_bytes();
    let mut reader_row = row(CheckId::IdleReader, reader(Some(0), Some(720)), resolved());
    reader_row.evidence.deployed_resource_digest = Some(digest);
    reader_row.evidence.billed_resource_digest = Some(digest);
    reader_row.pricing.resource_digest = digest;
    let accepted = project_row_bound(&view, &reader_row).expect("matching current finding");
    assert_eq!(accepted.monthly_savings(), Some(RATE));

    let mut wrong_identity = reader_row;
    wrong_identity.pricing.dimensions = &[
        ("databaseEngine", "MySQL"),
        ("instanceType", "db.m5.large"),
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonRDS"),
    ];
    wrong_identity.pricing.sku = "OTHER-RDS-SKU";
    wrong_identity.pricing.dimension_code = "OTHER-RDS-SKU.T1.Hourly";
    wrong_identity.evidence.price_identity_digest =
        super::consumer::request_price_identity_digest(&[
            ("databaseEngine", "MySQL"),
            ("instanceType", "db.t3.micro"),
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonRDS"),
        ]);
    let rejected = project_row_bound(&view, &wrong_identity).expect("finding is still current");
    assert_eq!(
        rejected.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );
    assert_eq!(rejected.monthly_savings(), None);
    assert_eq!(
        rejected.finding().finding().stable_id(),
        reader_finding.stable_id()
    );
    assert_eq!(
        project_row_bound(&view, &reader_row)
            .expect("matching quote recovers after identity mismatch")
            .outcome(),
        accepted.outcome()
    );
}

#[test]
fn public_row_rejects_non_usd_quote_even_with_matching_resource_and_recovers() {
    let reader_finding = finding(CheckId::IdleReader.finding_rule_id(), "db-reader");
    let reader_resource = resource("AWS::RDS::DBInstance", "db-reader");
    let findings = [&reader_finding];
    let resources = [reader_resource.clone()];
    let view = report_view(&findings, &resources);
    let digest = *reader_resource.digest().as_bytes();
    let mut reader_row = row(CheckId::IdleReader, reader(Some(0), Some(720)), resolved());
    reader_row.evidence.deployed_resource_digest = Some(digest);
    reader_row.evidence.billed_resource_digest = Some(digest);
    reader_row.pricing.resource_digest = digest;

    let accepted = project_row_bound(&view, &reader_row).expect("matching report finding");
    assert_eq!(
        accepted.outcome(),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: digest,
            monthly_savings: RATE,
        }
    );
    assert_eq!(
        accepted.finding().finding().stable_id(),
        reader_finding.stable_id()
    );

    let mut eur_row = reader_row;
    eur_row.pricing.currency = Currency::EUR;
    let rejected = project_row_bound(&view, &eur_row).expect("same resource remains bound");
    assert_eq!(
        rejected.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );
    assert_eq!(rejected.monthly_savings(), None);
    assert_eq!(
        rejected.finding().finding().stable_id(),
        reader_finding.stable_id()
    );

    assert_eq!(
        project_row_bound(&view, &reader_row)
            .expect("USD case recovers after EUR rejection")
            .outcome(),
        accepted.outcome()
    );
}

#[test]
fn public_batch_rejects_unbound_rows_atomically_and_recovers() {
    let reader_finding = finding(CheckId::IdleReader.finding_rule_id(), "db-reader");
    let proxy_finding = finding(CheckId::UnusedProxy.finding_rule_id(), "proxy-unused");
    let reader_resource = resource("AWS::RDS::DBInstance", "db-reader");
    let proxy_resource = resource("AWS::RDS::Proxy", "proxy-unused");
    let findings = [&reader_finding, &proxy_finding];
    let resources = [reader_resource.clone(), proxy_resource.clone()];
    let view = report_view(&findings, &resources);
    let mut reader_row = row(CheckId::IdleReader, reader(Some(0), Some(720)), resolved());
    reader_row.evidence.deployed_resource_digest = Some(*reader_resource.digest().as_bytes());
    reader_row.evidence.billed_resource_digest = Some(*reader_resource.digest().as_bytes());
    reader_row.pricing.resource_digest = *reader_resource.digest().as_bytes();
    let mut proxy_row = row(CheckId::UnusedProxy, proxy(Some(0), Some(720)), resolved());
    proxy_row.evidence.deployed_resource_digest = Some(*proxy_resource.digest().as_bytes());
    proxy_row.pricing.resource_digest = *proxy_resource.digest().as_bytes();
    let mut outside_view_row = row(
        CheckId::IdleReader,
        RdsEvidence {
            deployed_resource_digest: Some([99; 32]),
            billed_resource_digest: Some([99; 32]),
            ..reader(Some(0), Some(720))
        },
        resolved(),
    );
    outside_view_row.pricing.resource_digest = [99; 32];

    assert_eq!(
        project_batch_bound(&view, &[reader_row, outside_view_row]),
        Err(BatchError::FindingUnavailable)
    );
    let mut missing_lookback = row(
        CheckId::IdleReader,
        RdsEvidence {
            lookback_hours: None,
            ..reader(Some(0), Some(720))
        },
        resolved(),
    );
    missing_lookback.evidence.deployed_resource_digest = Some(*reader_resource.digest().as_bytes());
    missing_lookback.evidence.billed_resource_digest = Some(*reader_resource.digest().as_bytes());
    missing_lookback.pricing.resource_digest = *reader_resource.digest().as_bytes();
    assert_eq!(
        project_batch_bound(&view, &[reader_row, missing_lookback]),
        Err(BatchError::DuplicateBinding)
    );
    let recovered = project_batch_bound(&view, &[reader_row, proxy_row]).map(|rows| {
        rows.into_iter()
            .map(|outcome| {
                (
                    outcome.check(),
                    outcome.finding().finding().stable_id(),
                    outcome.outcome(),
                )
            })
            .collect::<Vec<_>>()
    });
    let expected = vec![
        (
            CheckId::IdleReader,
            reader_finding.stable_id(),
            BoundaryOutcome::Priced {
                check: CheckId::IdleReader,
                deployed_resource_digest: *reader_resource.digest().as_bytes(),
                monthly_savings: RATE,
            },
        ),
        (
            CheckId::UnusedProxy,
            proxy_finding.stable_id(),
            BoundaryOutcome::NotPriced {
                check: CheckId::UnusedProxy,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
            },
        ),
    ];
    assert_eq!(recovered, Ok(expected));
}

fn report_view<'a>(
    findings: &'a [&'a Finding],
    resources: &'a [ResourceKey],
) -> AssessmentView<'a> {
    let source = b"wrds02-test";
    let coverage: Vec<_> = resources
        .iter()
        .enumerate()
        .filter(|(index, resource)| !resources[..*index].contains(*resource))
        .map(|(_, resource)| {
            ResourceCoverageEvidence::new(resource, Eligibility::Eligible, true, source)
        })
        .collect();
    let links: Vec<_> = resources
        .iter()
        .enumerate()
        .filter(|(index, resource)| !resources[..*index].contains(*resource))
        .map(|(_, resource)| (resource, source.as_slice()))
        .collect();
    let bindings: Vec<_> = findings
        .iter()
        .zip(resources)
        .enumerate()
        .filter(|(index, (finding, resource))| {
            !findings[..*index].iter().zip(&resources[..*index]).any(
                |(prior_finding, prior_resource)| {
                    prior_finding.stable_id() == finding.stable_id() && prior_resource == *resource
                },
            )
        })
        .map(|(_, (finding, resource))| FindingResourceBinding::new(finding, resource))
        .collect();
    let count = u32::try_from(coverage.len()).expect("fixture count fits");
    let mut builder = ViewBuilder::new();
    builder
        .add_section_with_finding_resources(
            SectionInput {
                id: "wrds02",
                status: if count == 0 {
                    SectionStatus::Partial
                } else {
                    SectionStatus::Complete
                },
                findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: count,
                    observed: count,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &links,
                scope_explanations: &[],
                observed_at_ms: 1,
            },
            &bindings,
        )
        .expect("valid report view");
    builder.finish()
}

fn unpriced_price_row(check: CheckId, evidence: RdsEvidence) -> BoundaryRow<'static> {
    let digest = evidence.deployed_resource_digest.unwrap_or([7; 32]);
    let mut request = pricing(digest);
    request.sku = "ABSENT-SKU";
    BoundaryRow {
        check,
        evidence,
        pricing: request,
        savings_threshold: THRESHOLD,
    }
}

#[test]
fn production_quote_rejects_missing_sku_currency_date_and_resource_binding() {
    let evidence = reader(Some(0), Some(720));
    assert_eq!(
        project_row_unbound_test(&row(
            CheckId::UnusedProxy,
            proxy(Some(0), Some(720)),
            resolved(),
        )),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );

    let mut missing_sku = row(CheckId::IdleReader, evidence, resolved());
    missing_sku.pricing.sku = "ABSENT-SKU";
    let mut wrong_currency = row(CheckId::IdleReader, evidence, resolved());
    wrong_currency.pricing.currency = Currency::EUR;
    let mut wrong_date = row(CheckId::IdleReader, evidence, resolved());
    wrong_date.pricing.at = PriceInstant::parse("2024-12-31T00:00:00Z").unwrap();
    let mut wrong_resource = row(CheckId::IdleReader, evidence, resolved());
    wrong_resource.pricing.resource_digest = [8; 32];
    let mut wrong_scope = row(CheckId::IdleReader, evidence, resolved());
    wrong_scope.pricing.region = &Region::Global;
    let mut wrong_unit = row(CheckId::IdleReader, evidence, resolved());
    wrong_unit.pricing.dimension_code = "RDS-SKU.T1.Storage";
    let mut unrelated_sku = row(CheckId::IdleReader, evidence, resolved());
    unrelated_sku.pricing.sku = "OTHER-RDS-SKU";
    unrelated_sku.pricing.dimension_code = "OTHER-RDS-SKU.T1.Hourly";
    let mut missing_term = row(CheckId::IdleReader, evidence, resolved());
    missing_term.pricing.term_type = "Reserved";

    for adverse in [
        missing_sku,
        wrong_currency,
        wrong_date,
        wrong_resource,
        wrong_scope,
        wrong_unit,
        missing_term,
        unrelated_sku,
    ] {
        assert_eq!(
            project_row_unbound_test(&adverse),
            BoundaryOutcome::NotPriced {
                check: CheckId::IdleReader,
                reason: UnpricedReason::NotAssessed(
                    if adverse.pricing.resource_digest != [7; 32] {
                        NotAssessedReason::PriceResourceMismatch
                    } else {
                        NotAssessedReason::PriceQuoteUnavailable
                    }
                ),
            }
        );
        assert_eq!(project_row_unbound_test(&adverse).monthly_savings(), None);
    }

    let recovered = row(
        CheckId::IdleReader,
        evidence,
        MonthlyRate::unbound(Some(i128::MAX)),
    );
    let proxy_no_savings = row(CheckId::UnusedProxy, proxy(Some(0), Some(720)), resolved());
    assert_eq!(
        project_row_unbound_test(&proxy_no_savings),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );
    assert_eq!(
        project_row_unbound_test(&recovered),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: [7; 32],
            monthly_savings: RATE,
        }
    );
}

#[test]
fn boundary_projects_each_id_with_its_own_evidence() {
    let reader_row = row(CheckId::IdleReader, deployed_reader(), resolved());
    let proxy_row = row(CheckId::UnusedProxy, deployed_proxy(), resolved());
    let outcomes = project_batch_unbound_test(&[reader_row, proxy_row]).expect("batch projects");
    assert_eq!(
        outcomes,
        vec![
            BoundaryOutcome::Priced {
                check: CheckId::IdleReader,
                deployed_resource_digest: [7; 32],
                monthly_savings: RATE,
            },
            BoundaryOutcome::NotPriced {
                check: CheckId::UnusedProxy,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
            },
        ]
    );
}

#[test]
fn boundary_emits_explicit_unpriced_reasons() {
    let unpriced = unpriced_price_row(CheckId::IdleReader, reader(Some(0), Some(720)));
    assert_eq!(
        project_row_unbound_test(&unpriced),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );
    let foreign = row(CheckId::IdleReader, proxy(Some(0), Some(720)), resolved());
    assert_eq!(
        project_row_unbound_test(&foreign),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotEligible,
        }
    );
    let inverse_foreign = row(CheckId::UnusedProxy, reader(Some(0), Some(720)), resolved());
    assert_eq!(
        project_row_unbound_test(&inverse_foreign),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotEligible,
        }
    );
    let duplicate_identity = row(CheckId::IdleReader, reader(Some(0), Some(720)), resolved());
    let empty_findings: [&Finding; 0] = [];
    let empty_resources: [ResourceKey; 0] = [];
    let empty_view = report_view(&empty_findings, &empty_resources);
    assert_eq!(
        project_row_bound(&empty_view, &duplicate_identity),
        Err(super::consumer::BoundaryBindingError::FindingUnavailable)
    );
    let duplicate_finding = finding(CheckId::IdleReader.finding_rule_id(), "db-reader");
    let duplicate_resource = resource("AWS::RDS::DBInstance", "db-reader");
    let duplicate_findings = [&duplicate_finding, &duplicate_finding];
    let duplicate_resources = [duplicate_resource.clone(), duplicate_resource];
    let duplicate_view = report_view(&duplicate_findings, &duplicate_resources);
    assert_eq!(
        project_row_bound(&duplicate_view, &duplicate_identity),
        Err(super::consumer::BoundaryBindingError::FindingUnavailable)
    );
}

#[test]
fn raw_quantities_without_an_authoritative_quote_are_unpriced_for_each_id() {
    let cases = [
        (CheckId::IdleReader, reader(Some(0), Some(720))),
        (CheckId::UnusedProxy, proxy(Some(0), Some(720))),
    ];
    for (check, evidence) in cases {
        let unpriced = unpriced_price_row(check, evidence);
        let outcome = project_row_unbound_test(&unpriced);
        assert_eq!(
            outcome,
            BoundaryOutcome::NotPriced {
                check,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
            }
        );
        assert_eq!(outcome.monthly_savings(), None);
    }
}
#[test]
fn duplicate_binding_fails_closed_but_distinct_checks_project() {
    let reader_row = row(CheckId::IdleReader, reader(Some(0), Some(720)), resolved());
    assert_eq!(
        project_batch_unbound_test(&[reader_row, reader_row]),
        Err(BatchError::DuplicateBinding)
    );
    let proxy_row = row(CheckId::UnusedProxy, proxy(Some(0), Some(720)), resolved());
    let outcomes =
        project_batch_unbound_test(&[reader_row, proxy_row]).expect("distinct checks project");
    assert_eq!(
        outcomes,
        vec![
            BoundaryOutcome::Priced {
                check: CheckId::IdleReader,
                deployed_resource_digest: [7; 32],
                monthly_savings: RATE,
            },
            BoundaryOutcome::NotPriced {
                check: CheckId::UnusedProxy,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
            },
        ]
    );
}

#[test]
fn repeated_binding_across_batch_calls_recovers_independently() {
    let cases = [
        (
            CheckId::IdleReader,
            reader(Some(0), Some(720)),
            reader(Some(0), Some(719)),
        ),
        (
            CheckId::UnusedProxy,
            proxy(Some(0), Some(720)),
            proxy(Some(0), Some(0)),
        ),
    ];

    for (check, valid_evidence, invalid_evidence) in cases {
        let valid = row(check, valid_evidence, resolved());
        let invalid = row(check, invalid_evidence, resolved());
        let first = project_batch_unbound_test(&[valid]).expect("first batch call");
        let unpriced =
            project_batch_unbound_test(&[invalid]).expect("invalid evidence is unpriced");
        assert_eq!(
            unpriced,
            vec![BoundaryOutcome::NotPriced {
                check,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::InvalidQuantity),
            }]
        );
        let recovered =
            project_batch_unbound_test(&[valid]).expect("repeated key is allowed across calls");
        let expected = if check == CheckId::IdleReader {
            vec![BoundaryOutcome::Priced {
                check,
                deployed_resource_digest: [7; 32],
                monthly_savings: RATE,
            }]
        } else {
            vec![BoundaryOutcome::NotPriced {
                check,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
            }]
        };
        assert_eq!(recovered, expected);
        assert_eq!(recovered, first);
    }
}

#[test]
fn check_ids_are_stable() {
    assert_eq!(CheckId::IdleReader.as_str(), "rds.idle_reader");
    assert_eq!(CheckId::IdleReader.finding_rule_id(), b"rds.idle_reader");
    assert_eq!(CheckId::UnusedProxy.as_str(), "rds.unused_proxy");
    assert_eq!(CheckId::UnusedProxy.finding_rule_id(), b"rds.unused_proxy");
    let reader = reader(Some(0), Some(720));
    let proxy = proxy(Some(0), Some(720));
    assert_eq!(
        project_row_unbound_test(&row(CheckId::IdleReader, reader, resolved())),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: [7; 32],
            monthly_savings: RATE
        },
    );
    assert_eq!(
        project_row_unbound_test(&row(CheckId::UnusedProxy, proxy, resolved())),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable)
        },
    );
}

#[test]
fn check_ids_match_the_public_finding_boundary() {
    let check_ids = [CheckId::IdleReader, CheckId::UnusedProxy];
    assert_eq!(
        check_ids.map(|check| (check.as_str(), check.finding_rule_id())),
        [
            ("rds.idle_reader", b"rds.idle_reader".as_slice()),
            ("rds.unused_proxy", b"rds.unused_proxy".as_slice()),
        ]
    );
}
