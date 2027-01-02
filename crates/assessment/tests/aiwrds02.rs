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

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode, STABLE_ID_BYTES,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::waste::wrds02::{
    BatchError, BoundaryBindingError, BoundaryOutcome, BoundaryRow, CheckId, NotAssessedReason,
    Protection, RdsEvidence, RdsPricingRequest, ResourceKind, UnpricedReason, project_batch,
    project_row_public,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const SOURCE: &[u8] = b"wrds02-integration";
const RATE: i128 = 730_000;
const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"RDS-SKU":{"sku":"RDS-SKU","productFamily":"Database Instance","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1","databaseEngine":"MySQL","instanceType":"db.t3.micro"}},"OTHER-RDS-SKU":{"sku":"OTHER-RDS-SKU","productFamily":"Database Instance","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1","databaseEngine":"MySQL","instanceType":"db.m5.large"}}},"terms":{"OnDemand":{"RDS-SKU":{"RDS-SKU.T1":{"sku":"RDS-SKU","offerTermCode":"T1","effectiveDate":"2025-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"RDS-SKU.T1.Hourly":{"rateCode":"RDS-SKU.T1.Hourly","description":"RDS instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.001"}}}}},"OTHER-RDS-SKU":{"OTHER-RDS-SKU.T1":{"sku":"OTHER-RDS-SKU","offerTermCode":"T1","effectiveDate":"2025-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"OTHER-RDS-SKU.T1.Hourly":{"rateCode":"OTHER-RDS-SKU.T1.Hourly","description":"RDS instance hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.01"}}}}}}}}"#;

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(format!(
                "assertion failed: {} == {}; left={left:?}, right={right:?}",
                stringify!($left),
                stringify!($right)
            )
            .into());
        }
    };
}
const DIMENSIONS: &[(&str, &str)] = &[
    ("databaseEngine", "MySQL"),
    ("instanceType", "db.t3.micro"),
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonRDS"),
];

fn reader_price_identity() -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/wrds02/price-identity/v1\0");
    for value in ["MySQL", "db.t3.micro", "us-east-1"] {
        hasher.update(value.as_bytes());
        hasher.update(b"\0");
    }
    *hasher.finalize().as_bytes()
}

fn resource(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn finding(check: CheckId, subject: &str) -> Result<Finding, Box<dyn Error>> {
    let deployed = resource(
        match check {
            CheckId::IdleReader => "AWS::RDS::DBInstance",
            CheckId::UnusedProxy => "AWS::RDS::Proxy",
        },
        subject,
    )?;
    scoped_finding_for_resource(check, &deployed)
}

fn unscoped_finding(check: CheckId, subject: &str) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::unknown_scope(Eligibility::Eligible);
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.finding_rule_id(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: SOURCE,
            evidence_reference: EvidenceReference::from_bytes([0; STABLE_ID_BYTES]),
            period: 1,
            envelope,
        },
    )?)
}

fn current_view<'a>(
    finding: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let bindings = [FindingResourceBinding::new(finding, resource)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wrds02-integration",
            status: SectionStatus::Partial,
            findings: &[finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &[(resource, SOURCE)],
            scope_explanations: &[],
            observed_at_ms: 1,
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn current_unscoped_view<'a>(
    finding: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let bindings = [FindingResourceBinding::new(finding, resource)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wrds02-unscoped-integration",
            status: SectionStatus::Partial,
            findings: &[finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &[(resource, SOURCE)],
            scope_explanations: &[],
            observed_at_ms: 1,
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn scoped_finding_for_resource(
    check: CheckId,
    resource: &ResourceKey,
) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(
        Eligibility::Eligible,
        format!("aws/{}", resource.account.as_str()).as_bytes(),
    )?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    let subject = resource.id.as_str().as_bytes();
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.finding_rule_id(),
            rule_version: b"1",
            subject_key: subject,
            evidence_source: SOURCE,
            evidence_reference: EvidenceReference::from_bytes([0; STABLE_ID_BYTES]),
            period: 1,
            envelope,
        },
    )?)
}

fn price_index(region: &Region) -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(Partition::Aws, region.clone(), OFFER)?)
}

fn pricing<'a>(
    index: &'a PriceIndex,
    region: &'a Region,
    resource_digest: [u8; 32],
) -> Result<RdsPricingRequest<'a>, Box<dyn Error>> {
    Ok(RdsPricingRequest {
        price_index: index,
        partition: Partition::Aws,
        region,
        currency: Currency::USD,
        at: PriceInstant::parse("2026-02-01T00:00:00Z")?,
        resource_digest,
        sku: "RDS-SKU",
        dimension_code: "RDS-SKU.T1.Hourly",
        dimensions: DIMENSIONS,
        term_type: "OnDemand",
        term_attributes: &[],
        applicable_to: &[],
    })
}

fn reader_evidence(resource: &ResourceKey) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::ReaderInstance,
        connections_in_window: Some(0),
        backend_connections_in_window: None,
        connection_metrics_complete: Some(true),
        billed_reader_hours_scaled: Some(7_300_000_000_000),
        billed_resource_digest: Some(*resource.digest().as_bytes()),
        is_reader: Some(true),
        no_failover_duty: Some(true),
        no_read_capacity_duty: Some(true),
        lookback_hours: Some(720),
        target_references_complete: None,
        consumer_scope_complete: None,
        has_registered_consumer: None,
        has_latent_consumer: None,
        has_dr_consumer: None,
        owner_confirmed_no_consumer: None,
        protection: None,
        deployed_resource_digest: Some(*resource.digest().as_bytes()),
        price_identity_digest: Some(reader_price_identity()),
        proxy_class_digest: None,
    }
}

fn proxy_evidence(resource: &ResourceKey) -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::Proxy,
        connections_in_window: Some(0),
        backend_connections_in_window: Some(0),
        connection_metrics_complete: Some(true),
        billed_reader_hours_scaled: None,
        billed_resource_digest: None,
        is_reader: None,
        no_failover_duty: None,
        no_read_capacity_duty: None,
        lookback_hours: Some(720),
        target_references_complete: Some(true),
        consumer_scope_complete: Some(true),
        has_registered_consumer: Some(false),
        has_latent_consumer: Some(false),
        has_dr_consumer: Some(false),
        owner_confirmed_no_consumer: Some(true),
        protection: None,
        deployed_resource_digest: Some(*resource.digest().as_bytes()),
        price_identity_digest: None,
        proxy_class_digest: None,
    }
}

fn row<'a>(
    check: CheckId,
    evidence: RdsEvidence,
    pricing: RdsPricingRequest<'a>,
    savings_threshold: i128,
) -> BoundaryRow<'a> {
    BoundaryRow {
        check,
        evidence,
        pricing,
        savings_threshold,
    }
}

fn assert_binding(
    bound: &inventory_assessment::waste::wrds02::BoundBoundaryOutcome<'_>,
    finding: &Finding,
    resource: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    ensure_eq!(bound.finding().finding().stable_id(), finding.stable_id());
    ensure_eq!(bound.finding().resource(), resource);
    Ok(())
}

fn assert_recommendation(
    bound: &inventory_assessment::waste::wrds02::BoundBoundaryOutcome<'_>,
    finding: &Finding,
    expected_amount: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let mut amount_buffer = String::new();
    let recommendation = bound.savings_recommendation(&mut amount_buffer)?;
    ensure_eq!(recommendation.finding_id(), finding.stable_id());
    ensure_eq!(
        recommendation.amount().map(|amount| amount.as_str()),
        expected_amount
    );
    ensure_eq!(recommendation.currency().as_str(), "USD");
    ensure_eq!(recommendation.billing_period(), BillingPeriod::Monthly);
    Ok(())
}

#[test]
fn idle_reader_public_consumer_covers_recovery_threshold_and_duplicate_boundaries()
-> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = price_index(&region)?;
    let deployed = resource("AWS::RDS::DBInstance", "db-reader")?;
    let finding = finding(CheckId::IdleReader, "db-reader")?;
    let view = current_view(&finding, &deployed)?;
    let evidence = reader_evidence(&deployed);
    let digest = *deployed.digest().as_bytes();
    let request = pricing(&index, &region, digest)?;
    let valid = row(CheckId::IdleReader, evidence, request, RATE);
    let priced = BoundaryOutcome::Priced {
        check: CheckId::IdleReader,
        deployed_resource_digest: digest,
        monthly_savings: RATE,
    };

    let first = project_row_public(&view, &valid)?;
    assert_binding(&first, &finding, &deployed)?;
    ensure_eq!(first.outcome(), priced);
    ensure_eq!(first.monthly_savings(), Some(RATE));
    assert_recommendation(&first, &finding, Some("0.73"))?;

    let repeated = project_row_public(&view, &valid)?;
    let half_billed_hours = RdsEvidence {
        billed_reader_hours_scaled: Some(3_650_000_000_000),
        billed_resource_digest: Some(digest),
        ..evidence
    };
    let half_billed = row(CheckId::IdleReader, half_billed_hours, request, RATE / 2);
    let half_billed = project_row_public(&view, &half_billed)?;
    ensure_eq!(
        half_billed.outcome(),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: digest,
            monthly_savings: RATE / 2,
        }
    );
    ensure_eq!(half_billed.monthly_savings(), Some(RATE / 2));
    assert_recommendation(&half_billed, &finding, Some("0.365"))?;

    for (evidence, reason) in [
        (
            RdsEvidence {
                billed_reader_hours_scaled: None,
                ..evidence
            },
            NotAssessedReason::MissingBilledQuantity,
        ),
        (
            RdsEvidence {
                billed_reader_hours_scaled: Some(-1),
                ..evidence
            },
            NotAssessedReason::InvalidQuantity,
        ),
        (
            RdsEvidence {
                billed_resource_digest: Some([11; 32]),
                ..evidence
            },
            NotAssessedReason::MissingBilledQuantity,
        ),
        (
            RdsEvidence {
                connection_metrics_complete: None,
                ..evidence
            },
            NotAssessedReason::MissingConnectionMetrics,
        ),
        (
            RdsEvidence {
                connection_metrics_complete: Some(false),
                ..evidence
            },
            NotAssessedReason::MissingConnectionMetrics,
        ),
    ] {
        let guarded = row(CheckId::IdleReader, evidence, request, RATE);
        let guarded = project_row_public(&view, &guarded)?;
        ensure_eq!(
            guarded.outcome(),
            BoundaryOutcome::NotPriced {
                check: CheckId::IdleReader,
                reason: UnpricedReason::NotAssessed(reason),
            }
        );
        ensure_eq!(guarded.monthly_savings(), None);
        assert_recommendation(&guarded, &finding, None)?;
    }

    ensure_eq!(repeated.outcome(), first.outcome());
    ensure_eq!(repeated.monthly_savings(), Some(RATE));

    let mut missing_interval = evidence;
    missing_interval.lookback_hours = None;
    let adverse = row(CheckId::IdleReader, missing_interval, request, RATE);
    let adverse = project_row_public(&view, &adverse)?;
    ensure_eq!(
        adverse.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingLookbackHours),
        }
    );
    ensure_eq!(adverse.monthly_savings(), None);
    assert_recommendation(&adverse, &finding, None)?;

    let missing_connections = RdsEvidence {
        connections_in_window: None,
        ..evidence
    };
    let missing_connections = row(CheckId::IdleReader, missing_connections, request, RATE);
    let missing_connections = project_row_public(&view, &missing_connections)?;
    ensure_eq!(
        missing_connections.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingConnections),
        }
    );
    ensure_eq!(missing_connections.monthly_savings(), None);
    assert_recommendation(&missing_connections, &finding, None)?;

    let writer_evidence = RdsEvidence {
        is_reader: Some(false),
        ..evidence
    };
    let writer = row(CheckId::IdleReader, writer_evidence, request, RATE);
    let writer = project_row_public(&view, &writer)?;
    ensure_eq!(
        writer.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingReaderRole),
        }
    );
    ensure_eq!(writer.monthly_savings(), None);
    assert_recommendation(&writer, &finding, None)?;

    let unknown_reader = RdsEvidence {
        is_reader: None,
        ..evidence
    };
    let unknown_reader = row(CheckId::IdleReader, unknown_reader, request, RATE);
    let unknown_reader = project_row_public(&view, &unknown_reader)?;
    ensure_eq!(
        unknown_reader.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingReaderRole),
        }
    );
    ensure_eq!(unknown_reader.monthly_savings(), None);
    assert_recommendation(&unknown_reader, &finding, None)?;

    let eur_request = RdsPricingRequest {
        currency: Currency::EUR,
        ..request
    };
    let eur_row = row(CheckId::IdleReader, evidence, eur_request, RATE);
    let eur_result = project_row_public(&view, &eur_row)?;
    ensure_eq!(
        eur_result.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );
    ensure_eq!(eur_result.monthly_savings(), None);
    assert_recommendation(&eur_result, &finding, None)?;

    let global = Region::Global;
    let wrong_scope_request = RdsPricingRequest {
        region: &global,
        ..request
    };
    let one_connection = row(
        CheckId::IdleReader,
        RdsEvidence {
            connections_in_window: Some(1),
            ..evidence
        },
        request,
        RATE,
    );
    let one_connection = project_row_public(&view, &one_connection)?;
    assert_binding(&one_connection, &finding, &deployed)?;
    ensure_eq!(
        one_connection.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::BelowThreshold,
        }
    );
    ensure_eq!(one_connection.monthly_savings(), None);
    assert_recommendation(&one_connection, &finding, None)?;

    let missing_reader_role = RdsEvidence {
        is_reader: None,
        ..evidence
    };
    let missing_reader_role = row(CheckId::IdleReader, missing_reader_role, request, RATE);
    let missing_reader_role = project_row_public(&view, &missing_reader_role)?;
    assert_binding(&missing_reader_role, &finding, &deployed)?;
    ensure_eq!(
        missing_reader_role.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingReaderRole),
        }
    );
    ensure_eq!(missing_reader_role.monthly_savings(), None);
    assert_recommendation(&missing_reader_role, &finding, None)?;

    let no_failover = RdsEvidence {
        no_failover_duty: Some(false),
        ..evidence
    };
    let no_failover = row(CheckId::IdleReader, no_failover, request, RATE);
    let no_failover = project_row_public(&view, &no_failover)?;
    ensure_eq!(
        no_failover.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::BelowThreshold,
        }
    );
    ensure_eq!(no_failover.monthly_savings(), None);
    assert_recommendation(&no_failover, &finding, None)?;

    let no_read_capacity = RdsEvidence {
        no_read_capacity_duty: Some(false),
        ..evidence
    };
    let missing_failover = RdsEvidence {
        no_failover_duty: None,
        ..evidence
    };
    let missing_failover = row(CheckId::IdleReader, missing_failover, request, RATE);
    let missing_failover = project_row_public(&view, &missing_failover)?;
    assert_binding(&missing_failover, &finding, &deployed)?;
    ensure_eq!(
        missing_failover.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingReaderDutyEvidence),
        }
    );
    ensure_eq!(missing_failover.monthly_savings(), None);
    assert_recommendation(&missing_failover, &finding, None)?;

    let missing_read_capacity = RdsEvidence {
        no_read_capacity_duty: None,
        ..evidence
    };
    let missing_read_capacity = row(CheckId::IdleReader, missing_read_capacity, request, RATE);
    let missing_read_capacity = project_row_public(&view, &missing_read_capacity)?;
    assert_binding(&missing_read_capacity, &finding, &deployed)?;
    ensure_eq!(
        missing_read_capacity.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingReaderDutyEvidence),
        }
    );
    ensure_eq!(missing_read_capacity.monthly_savings(), None);
    assert_recommendation(&missing_read_capacity, &finding, None)?;
    let no_read_capacity = row(CheckId::IdleReader, no_read_capacity, request, RATE);
    let no_read_capacity = project_row_public(&view, &no_read_capacity)?;
    ensure_eq!(
        no_read_capacity.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::BelowThreshold,
        }
    );
    ensure_eq!(no_read_capacity.monthly_savings(), None);
    assert_recommendation(&no_read_capacity, &finding, None)?;

    let wrong_scope = row(CheckId::IdleReader, evidence, wrong_scope_request, RATE);
    let wrong_scope = project_row_public(&view, &wrong_scope)?;
    ensure_eq!(
        wrong_scope.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
        }
    );
    ensure_eq!(wrong_scope.monthly_savings(), None);

    let active_evidence = RdsEvidence {
        connections_in_window: Some(1),
        ..evidence
    };
    let active = row(CheckId::IdleReader, active_evidence, request, RATE);
    let active = project_row_public(&view, &active)?;
    ensure_eq!(
        active.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::BelowThreshold,
        }
    );

    let protected_evidence = RdsEvidence {
        protection: Some(Protection::DeletionProtection),
        ..evidence
    };
    let protected = row(CheckId::IdleReader, protected_evidence, request, RATE);
    let protected = project_row_public(&view, &protected)?;
    assert_binding(&protected, &finding, &deployed)?;
    ensure_eq!(
        protected.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::RetentionProtected),
        }
    );
    ensure_eq!(protected.monthly_savings(), None);
    assert_recommendation(&protected, &finding, None)?;

    let recovered = project_row_public(&view, &valid)?;
    assert_binding(&recovered, &finding, &deployed)?;
    ensure_eq!(recovered.outcome(), priced);
    ensure_eq!(recovered.monthly_savings(), Some(RATE));
    assert_recommendation(&recovered, &finding, Some("0.73"))?;

    for (threshold, expected) in [
        (RATE - 1, priced),
        (RATE, priced),
        (
            RATE + 1,
            BoundaryOutcome::NotPriced {
                check: CheckId::IdleReader,
                reason: UnpricedReason::BelowThreshold,
            },
        ),
    ] {
        let boundary = row(CheckId::IdleReader, evidence, request, threshold);
        let bound = project_row_public(&view, &boundary)?;
        ensure_eq!(bound.outcome(), expected);
        ensure_eq!(bound.monthly_savings(), expected.monthly_savings());
    }

    ensure_eq!(
        project_batch(&view, &[valid, valid]),
        Err(BatchError::DuplicateBinding)
    );
    let batch = project_batch(&view, &[valid])?;
    ensure_eq!(batch.len(), 1);
    let batch_bound = batch
        .first()
        .ok_or_else(|| std::io::Error::other("missing batch result"))?;
    ensure_eq!(batch_bound.outcome(), priced);

    let wrong_check = row(CheckId::UnusedProxy, evidence, request, RATE);
    ensure_eq!(
        project_row_public(&view, &wrong_check),
        Err(BoundaryBindingError::FindingUnavailable)
    );
    Ok(())
}

#[test]
fn same_local_id_in_distinct_account_scopes_keeps_full_resource_bindings()
-> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = price_index(&region)?;
    let first_resource = resource("AWS::RDS::DBInstance", "db-reader")?;
    let second_resource = ResourceKey {
        account: AccountId::parse("987654321098")?,
        ..first_resource.clone()
    };
    let first_finding = scoped_finding_for_resource(CheckId::IdleReader, &first_resource)?;
    let second_finding = scoped_finding_for_resource(CheckId::IdleReader, &second_resource)?;
    let findings = [&first_finding, &second_finding];
    let coverage = [
        ResourceCoverageEvidence::new(&first_resource, Eligibility::Eligible, true, SOURCE),
        ResourceCoverageEvidence::new(&second_resource, Eligibility::Eligible, true, SOURCE),
    ];
    let bindings = [
        FindingResourceBinding::new(&first_finding, &first_resource),
        FindingResourceBinding::new(&second_finding, &second_resource),
    ];
    let source_links = [(&first_resource, SOURCE), (&second_resource, SOURCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wrds02-scoped-integration",
            status: SectionStatus::Complete,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1,
        },
        &bindings,
    )?;
    let view = builder.finish();

    let first_digest = *first_resource.digest().as_bytes();
    let second_digest = *second_resource.digest().as_bytes();
    let first_evidence = reader_evidence(&first_resource);
    let second_evidence = reader_evidence(&second_resource);
    let first_request = pricing(&index, &region, first_digest)?;
    let second_request = pricing(&index, &region, second_digest)?;
    let first_row = row(CheckId::IdleReader, first_evidence, first_request, RATE);
    let second_row = row(CheckId::IdleReader, second_evidence, second_request, RATE);

    let projected = project_batch(&view, &[first_row, second_row])?;
    ensure_eq!(projected.len(), 2);
    let first_bound = projected
        .first()
        .ok_or_else(|| std::io::Error::other("missing first result"))?;
    let second_bound = projected
        .get(1)
        .ok_or_else(|| std::io::Error::other("missing second result"))?;
    assert_binding(first_bound, &first_finding, &first_resource)?;
    assert_binding(second_bound, &second_finding, &second_resource)?;
    ensure_eq!(
        first_bound.outcome(),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: first_digest,
            monthly_savings: RATE,
        }
    );
    ensure_eq!(
        second_bound.outcome(),
        BoundaryOutcome::Priced {
            check: CheckId::IdleReader,
            deployed_resource_digest: second_digest,
            monthly_savings: RATE,
        }
    );
    assert_recommendation(first_bound, &first_finding, Some("0.73"))?;
    assert_recommendation(second_bound, &second_finding, Some("0.73"))?;

    ensure_eq!(
        project_batch(&view, &[first_row, first_row]),
        Err(BatchError::DuplicateBinding)
    );
    let mut adverse_evidence = first_evidence;
    adverse_evidence.lookback_hours = None;
    let adverse_row = row(CheckId::IdleReader, adverse_evidence, first_request, RATE);
    ensure_eq!(
        project_batch(&view, &[first_row, adverse_row]),
        Err(BatchError::DuplicateBinding)
    );
    ensure_eq!(
        project_batch(&view, &[adverse_row, first_row]),
        Err(BatchError::DuplicateBinding)
    );
    let adverse = project_row_public(&view, &adverse_row)?;
    ensure_eq!(
        adverse.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::IdleReader,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingLookbackHours),
        }
    );
    let recovered = project_row_public(&view, &first_row)?;
    ensure_eq!(recovered.outcome(), first_bound.outcome());
    ensure_eq!(recovered.finding().resource(), &first_resource);

    let identical_finding = scoped_finding_for_resource(CheckId::IdleReader, &first_resource)?;
    let identical_findings = [&identical_finding, &identical_finding];
    let identical_bindings = [
        FindingResourceBinding::new(&identical_finding, &first_resource),
        FindingResourceBinding::new(&identical_finding, &second_resource),
    ];
    let mut ambiguous_builder = ViewBuilder::new();
    ensure_eq!(
        ambiguous_builder.add_section_with_finding_resources(
            SectionInput {
                id: "wrds02-ambiguous-integration",
                status: SectionStatus::Partial,
                findings: &identical_findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: 2,
                    observed: 2,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms: 1,
            },
            &identical_bindings,
        ),
        Err(inventory_assessment::evidence::view::ViewError::FindingWithoutEvidence)
    );

    let unscoped_finding = unscoped_finding(CheckId::IdleReader, "db-reader")?;
    let unscoped_view = current_unscoped_view(&unscoped_finding, &first_resource)?;
    let first_digest = *first_resource.digest().as_bytes();
    let unscoped_row = row(
        CheckId::IdleReader,
        reader_evidence(&first_resource),
        pricing(&index, &region, first_digest)?,
        RATE,
    );
    let unscoped_result = project_row_public(&unscoped_view, &unscoped_row)?;
    ensure_eq!(unscoped_result.finding().resource(), &first_resource);

    let wrong_binding = [FindingResourceBinding::new(
        &first_finding,
        &second_resource,
    )];
    let mut wrong_binding_builder = ViewBuilder::new();
    let mismatch_coverage = [ResourceCoverageEvidence::new(
        &second_resource,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let mismatch_links = [(&second_resource, SOURCE)];
    ensure_eq!(
        wrong_binding_builder.add_section_with_finding_resources(
            SectionInput {
                id: "wrds02-mismatched-scoped-binding",
                status: SectionStatus::Partial,
                findings: &[&first_finding],
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &mismatch_coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &mismatch_links,
                scope_explanations: &[],
                observed_at_ms: 1,
            },
            &wrong_binding,
        ),
        Err(inventory_assessment::evidence::view::ViewError::FindingWithoutEvidence)
    );
    Ok(())
}

#[test]
fn unused_proxy_public_consumer_keeps_explicit_unpriced_recovery() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = price_index(&region)?;
    let deployed = resource("AWS::RDS::Proxy", "proxy-unused")?;
    let finding = finding(CheckId::UnusedProxy, "proxy-unused")?;
    let view = current_view(&finding, &deployed)?;
    let evidence = proxy_evidence(&deployed);
    let request = pricing(&index, &region, *deployed.digest().as_bytes())?;
    let valid = row(CheckId::UnusedProxy, evidence, request, RATE);
    let unpriced = BoundaryOutcome::NotPriced {
        check: CheckId::UnusedProxy,
        reason: UnpricedReason::NotAssessed(NotAssessedReason::PriceQuoteUnavailable),
    };

    let first = project_row_public(&view, &valid)?;
    assert_binding(&first, &finding, &deployed)?;
    ensure_eq!(first.outcome(), unpriced);
    ensure_eq!(first.monthly_savings(), None);
    assert_recommendation(&first, &finding, None)?;

    let repeated = project_row_public(&view, &valid)?;
    ensure_eq!(repeated.outcome(), unpriced);
    ensure_eq!(repeated.monthly_savings(), None);

    let mut missing_interval = evidence;
    missing_interval.lookback_hours = None;
    let adverse = row(CheckId::UnusedProxy, missing_interval, request, RATE);
    let adverse = project_row_public(&view, &adverse)?;
    ensure_eq!(
        adverse.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingLookbackHours),
        }
    );
    ensure_eq!(adverse.monthly_savings(), None);
    assert_recommendation(&adverse, &finding, None)?;

    let missing_connections = RdsEvidence {
        connections_in_window: None,
        ..evidence
    };
    let missing_connections = row(CheckId::UnusedProxy, missing_connections, request, RATE);
    let missing_connections = project_row_public(&view, &missing_connections)?;
    ensure_eq!(
        missing_connections.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingConnections),
        }
    );
    ensure_eq!(missing_connections.monthly_savings(), None);
    assert_recommendation(&missing_connections, &finding, None)?;

    let one_connection_evidence = RdsEvidence {
        connections_in_window: Some(1),
        ..evidence
    };
    let one_connection = row(CheckId::UnusedProxy, one_connection_evidence, request, RATE);
    let one_connection = project_row_public(&view, &one_connection)?;
    assert_binding(&one_connection, &finding, &deployed)?;
    ensure_eq!(
        one_connection.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::BelowThreshold,
        }
    );
    ensure_eq!(one_connection.monthly_savings(), None);
    assert_recommendation(&one_connection, &finding, None)?;

    let missing_target_refs = RdsEvidence {
        target_references_complete: None,
        ..evidence
    };
    let missing_target_refs = row(CheckId::UnusedProxy, missing_target_refs, request, RATE);
    let missing_target_refs = project_row_public(&view, &missing_target_refs)?;
    assert_binding(&missing_target_refs, &finding, &deployed)?;
    ensure_eq!(
        missing_target_refs.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingProxyReferences),
        }
    );
    ensure_eq!(missing_target_refs.monthly_savings(), None);
    assert_recommendation(&missing_target_refs, &finding, None)?;

    let incomplete_target_refs = RdsEvidence {
        target_references_complete: Some(false),
        ..evidence
    };
    let incomplete_target_refs = row(CheckId::UnusedProxy, incomplete_target_refs, request, RATE);
    let incomplete_target_refs = project_row_public(&view, &incomplete_target_refs)?;
    assert_binding(&incomplete_target_refs, &finding, &deployed)?;
    ensure_eq!(
        incomplete_target_refs.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingProxyReferences),
        }
    );
    ensure_eq!(incomplete_target_refs.monthly_savings(), None);
    assert_recommendation(&incomplete_target_refs, &finding, None)?;

    let missing_consumer_scope = RdsEvidence {
        consumer_scope_complete: None,
        ..evidence
    };
    let missing_consumer_scope = row(CheckId::UnusedProxy, missing_consumer_scope, request, RATE);
    let missing_consumer_scope = project_row_public(&view, &missing_consumer_scope)?;
    assert_binding(&missing_consumer_scope, &finding, &deployed)?;
    ensure_eq!(
        missing_consumer_scope.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingProxyReferences),
        }
    );
    ensure_eq!(missing_consumer_scope.monthly_savings(), None);
    assert_recommendation(&missing_consumer_scope, &finding, None)?;

    let incomplete_consumer_scope = RdsEvidence {
        consumer_scope_complete: Some(false),
        ..evidence
    };
    let incomplete_consumer_scope = row(
        CheckId::UnusedProxy,
        incomplete_consumer_scope,
        request,
        RATE,
    );
    let incomplete_consumer_scope = project_row_public(&view, &incomplete_consumer_scope)?;
    assert_binding(&incomplete_consumer_scope, &finding, &deployed)?;
    ensure_eq!(
        incomplete_consumer_scope.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingProxyReferences),
        }
    );
    ensure_eq!(incomplete_consumer_scope.monthly_savings(), None);
    assert_recommendation(&incomplete_consumer_scope, &finding, None)?;

    let active_evidence = RdsEvidence {
        connections_in_window: Some(1),
        ..evidence
    };
    let active = row(CheckId::UnusedProxy, active_evidence, request, RATE);
    let active = project_row_public(&view, &active)?;
    ensure_eq!(
        active.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::BelowThreshold,
        }
    );

    for evidence in [
        RdsEvidence {
            target_references_complete: None,
            ..evidence
        },
        RdsEvidence {
            consumer_scope_complete: None,
            ..evidence
        },
        RdsEvidence {
            owner_confirmed_no_consumer: None,
            ..evidence
        },
    ] {
        let result = row(CheckId::UnusedProxy, evidence, request, RATE);
        let result = project_row_public(&view, &result)?;
        assert_binding(&result, &finding, &deployed)?;
        assert!(matches!(
            result.outcome(),
            BoundaryOutcome::NotPriced {
                reason: UnpricedReason::NotAssessed(_),
                ..
            }
        ));
        ensure_eq!(result.monthly_savings(), None);
        assert_recommendation(&result, &finding, None)?;
    }

    let no_owner_confirmation = RdsEvidence {
        owner_confirmed_no_consumer: None,
        ..evidence
    };
    let no_owner_confirmation = row(CheckId::UnusedProxy, no_owner_confirmation, request, RATE);
    let no_owner_confirmation = project_row_public(&view, &no_owner_confirmation)?;
    assert_binding(&no_owner_confirmation, &finding, &deployed)?;
    ensure_eq!(
        no_owner_confirmation.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingProxyConsumerEvidence),
        }
    );
    ensure_eq!(no_owner_confirmation.monthly_savings(), None);
    assert_recommendation(&no_owner_confirmation, &finding, None)?;
    let missing_metrics = RdsEvidence {
        connection_metrics_complete: None,
        ..evidence
    };
    let missing_metrics = row(CheckId::UnusedProxy, missing_metrics, request, RATE);
    let missing_metrics = project_row_public(&view, &missing_metrics)?;
    assert_binding(&missing_metrics, &finding, &deployed)?;
    ensure_eq!(
        missing_metrics.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingConnectionMetrics),
        }
    );
    ensure_eq!(missing_metrics.monthly_savings(), None);
    assert_recommendation(&missing_metrics, &finding, None)?;

    let registered_consumer = RdsEvidence {
        has_registered_consumer: Some(true),
        ..evidence
    };
    let registered_consumer = row(CheckId::UnusedProxy, registered_consumer, request, RATE);
    let registered_consumer = project_row_public(&view, &registered_consumer)?;
    assert_binding(&registered_consumer, &finding, &deployed)?;
    ensure_eq!(
        registered_consumer.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::BelowThreshold,
        }
    );
    ensure_eq!(registered_consumer.monthly_savings(), None);
    assert_recommendation(&registered_consumer, &finding, None)?;

    let latent_consumer = RdsEvidence {
        has_latent_consumer: Some(true),
        ..evidence
    };
    let latent_consumer = row(CheckId::UnusedProxy, latent_consumer, request, RATE);
    let latent_consumer = project_row_public(&view, &latent_consumer)?;
    assert_binding(&latent_consumer, &finding, &deployed)?;
    ensure_eq!(
        latent_consumer.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::BelowThreshold,
        }
    );
    ensure_eq!(latent_consumer.monthly_savings(), None);
    assert_recommendation(&latent_consumer, &finding, None)?;

    let dr_consumer = RdsEvidence {
        has_dr_consumer: Some(true),
        ..evidence
    };
    let dr_consumer = row(CheckId::UnusedProxy, dr_consumer, request, RATE);
    let dr_consumer = project_row_public(&view, &dr_consumer)?;
    assert_binding(&dr_consumer, &finding, &deployed)?;
    ensure_eq!(
        dr_consumer.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::BelowThreshold,
        }
    );
    ensure_eq!(dr_consumer.monthly_savings(), None);
    assert_recommendation(&dr_consumer, &finding, None)?;

    let protected_evidence = RdsEvidence {
        protection: Some(Protection::BackupRetention),
        ..evidence
    };
    let protected = row(CheckId::UnusedProxy, protected_evidence, request, RATE);
    let protected = project_row_public(&view, &protected)?;
    assert_binding(&protected, &finding, &deployed)?;
    ensure_eq!(
        protected.outcome(),
        BoundaryOutcome::NotPriced {
            check: CheckId::UnusedProxy,
            reason: UnpricedReason::NotAssessed(NotAssessedReason::RetentionProtected),
        }
    );
    ensure_eq!(protected.monthly_savings(), None);
    assert_recommendation(&protected, &finding, None)?;

    let recovered = project_row_public(&view, &valid)?;
    assert_binding(&recovered, &finding, &deployed)?;
    ensure_eq!(recovered.outcome(), unpriced);
    ensure_eq!(recovered.monthly_savings(), None);
    assert_recommendation(&recovered, &finding, None)?;
    ensure_eq!(
        project_batch(&view, &[valid, valid]),
        Err(BatchError::DuplicateBinding)
    );

    let wrong_check = row(CheckId::IdleReader, evidence, request, RATE);
    ensure_eq!(
        project_row_public(&view, &wrong_check),
        Err(BoundaryBindingError::FindingUnavailable)
    );
    Ok(())
}
