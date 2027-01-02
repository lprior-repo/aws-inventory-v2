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

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wml01::consumer::{
    MAX_SAVINGS_RECOMMENDATIONS_BOUND, ProjectionError, project_savings_batch, project_savings_row,
};
use inventory_assessment::waste::wml01::{
    CheckId, Classification, ELIGIBLE_KIND, EndpointEvidence, NotAssessedReason, OBSERVATION_DAYS,
    PairedQuoteError, QuoteBinding, RateQuote, SignalSource, classify, instance_type_digest,
    price_paired_quote, required_minimum_replicas,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use std::error::Error;

const SAGEMAKER_SKU: &str = "SKU";
const SAGEMAKER_RATE_CODE: &str = "SKU.TERM.HOURLY";
const SAGEMAKER_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"SKU":{"sku":"SKU","productFamily":"ML Instance","attributes":{"servicecode":"AmazonSageMaker","instanceType":"ml.m5.large","regionCode":"us-east-1","location":"US East (N. Virginia)"}}},"terms":{"OnDemand":{"SKU":{"SKU.TERM":{"sku":"SKU","offerTermCode":"TERM","effectiveDate":"2026-12-01T00:00:00Z","termAttributes":{},"priceDimensions":{"SKU.TERM.HOURLY":{"rateCode":"SKU.TERM.HOURLY","description":"ml.m5.large hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.5"}}}}}}}}"#;

fn finding(check: CheckId, reference: u8, period: u64) -> Result<Finding, Box<dyn Error>> {
    finding_in(b"aws/123456789012", check, reference, period)
}

fn finding_in(
    scope: &[u8],
    check: CheckId,
    reference: u8,
    period: u64,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.finding_rule_id(),
            rule_version: b"1",
            subject_key: b"ep-0abc1234",
            evidence_source: b"sagemaker://endpoint-metrics",
            evidence_reference: EvidenceReference::from_bytes([reference; 32]),
            period,
            envelope,
        },
    )?)
}

fn sagemaker_index() -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        SAGEMAKER_OFFER,
    )?)
}

fn evidence(
    finding: FindingView<'_>,
    check: CheckId,
    configured: u64,
    samples: [Option<i128>; OBSERVATION_DAYS],
) -> EndpointEvidence {
    EndpointEvidence {
        deployed_digest: Some(*finding.resource().digest().as_bytes()),
        period: Some(finding.finding().period()),
        evidence_reference: Some(
            *finding
                .finding()
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
        ),
        finding_id: Some(*finding.stable_id().as_bytes()),
        kind: ELIGIBLE_KIND,
        source: Some(match check {
            CheckId::IdleEndpoint => SignalSource::CloudWatchDailyInvocations,
            CheckId::OversizedInferenceMinimum => SignalSource::CloudWatchDailyP95Concurrency,
        }),
        daily_invocations: (check == CheckId::IdleEndpoint).then_some(samples),
        daily_p95_concurrent_requests: (check == CheckId::OversizedInferenceMinimum)
            .then_some(samples),
        configured_min_replicas: Some(configured),
        instance_type_digest: Some(instance_type_digest("ml.m5.large")),
        standby_owner: Some(false),
        production_or_scheduled: Some(false),
        excluded_capacity_floor: false,
    }
}

fn quote(
    index: &PriceIndex,
    finding: FindingView<'_>,
    baseline: u64,
    alternative: u64,
) -> Result<RateQuote, Box<dyn Error>> {
    let binding = QuoteBinding::new(
        *finding.resource().digest().as_bytes(),
        *finding.stable_id().as_bytes(),
        *finding
            .finding()
            .selected_provenance()
            .evidence_reference()
            .as_bytes(),
        finding.finding().period(),
        instance_type_digest("ml.m5.large"),
        baseline,
        alternative,
    )
    .ok_or("quote quantities must be ordered baseline >= alternative")?;
    let region = Region::parse("us-east-1")?;
    let candidates = [RateCandidate {
        sku: SAGEMAKER_SKU,
        dimension_code: SAGEMAKER_RATE_CODE,
    }];
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonSageMaker"),
        ("instanceType", "ml.m5.large"),
        ("location", "US East (N. Virginia)"),
    ];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: "AmazonSageMaker",
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: PriceInstant::parse("2026-12-24T00:00:00Z")?,
        tier: 0,
    };
    Ok(price_paired_quote(index, binding, query)?)
}

#[test]
fn paired_quote_rejects_rate_for_another_instance_type() -> Result<(), Box<dyn Error>> {
    let index = sagemaker_index()?;
    let binding = QuoteBinding::new(
        [1; 32],
        [2; 32],
        [3; 32],
        30,
        instance_type_digest("ml.c5.large"),
        4,
        0,
    )
    .ok_or("quote quantities must be ordered baseline >= alternative")?;
    let region = Region::parse("us-east-1")?;
    let candidates = [RateCandidate {
        sku: SAGEMAKER_SKU,
        dimension_code: SAGEMAKER_RATE_CODE,
    }];
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonSageMaker"),
        ("instanceType", "ml.m5.large"),
        ("location", "US East (N. Virginia)"),
    ];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: "AmazonSageMaker",
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: PriceInstant::parse("2026-12-24T00:00:00Z")?,
        tier: 0,
    };
    assert_eq!(
        price_paired_quote(&index, binding, query).err(),
        Some(PairedQuoteError::InstanceTypeMismatch)
    );
    Ok(())
}

#[test]
fn contract_ids_and_required_minimum_boundaries() {
    assert_eq!(CheckId::IdleEndpoint.as_str(), "ml.idle_sagemaker_endpoint");
    assert_eq!(
        CheckId::OversizedInferenceMinimum.as_str(),
        "ml.oversized_inference_minimum"
    );
    assert_eq!(required_minimum_replicas(2), Some(3));
    assert_eq!(required_minimum_replicas(3), Some(4));
    assert_eq!(
        required_minimum_replicas(14_757_395_258_967_641_292),
        Some(u64::MAX),
    );
    assert_eq!(required_minimum_replicas(14_757_395_258_967_641_293), None);
}

#[test]
fn public_classifier_rejects_incomplete_windows_and_preserves_recovery()
-> Result<(), Box<dyn Error>> {
    let index = sagemaker_index()?;
    let account = AccountId::parse("123456789012")?;
    let key = ResourceKey {
        account,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(ELIGIBLE_KIND)?,
        id: ResourceId::parse("ep-0abc1234")?,
    };
    let idle = finding(CheckId::IdleEndpoint, 17, 30)?;
    let over = finding(CheckId::OversizedInferenceMinimum, 18, 30)?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"sagemaker://endpoint-metrics",
    )];
    let findings = [&idle, &over];
    let source_links = [(&key, b"sagemaker://endpoint-metrics".as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "ml",
        status: SectionStatus::Complete,
        findings: &findings,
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
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let idle_view = view
        .findings()
        .find(|candidate| candidate.finding().rule_id() == CheckId::IdleEndpoint.finding_rule_id())
        .ok_or("idle finding missing")?;
    let over_view = view
        .findings()
        .find(|candidate| {
            candidate.finding().rule_id() == CheckId::OversizedInferenceMinimum.finding_rule_id()
        })
        .ok_or("oversized finding missing")?;
    let idle_ev = evidence(
        idle_view,
        CheckId::IdleEndpoint,
        4,
        [Some(0); OBSERVATION_DAYS],
    );
    let idle_quote = quote(&index, idle_view, 4, 0)?;
    assert_eq!(
        classify(CheckId::IdleEndpoint, &idle_ev, idle_quote),
        Classification::Priced {
            monthly_savings_micros: 1_440_000_000
        }
    );
    let idle_csv = project_savings_row(
        CheckId::IdleEndpoint,
        &view,
        &safe,
        idle_view,
        idle_ev,
        idle_quote,
    )?;
    assert!(idle_csv.contains("123456789012,1440.000000,USD,monthly,"));

    let mut production = idle_ev;
    production.production_or_scheduled = Some(true);
    assert_eq!(
        classify(CheckId::IdleEndpoint, &production, idle_quote),
        Classification::NotEligible
    );
    let mut unknown_eligibility = idle_ev;
    unknown_eligibility.production_or_scheduled = None;
    assert_eq!(
        classify(CheckId::IdleEndpoint, &unknown_eligibility, idle_quote),
        Classification::NotAssessed(NotAssessedReason::MissingEndpointEligibility)
    );

    let mut one_invocation = [Some(0); OBSERVATION_DAYS];
    one_invocation[0] = Some(1);
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &evidence(idle_view, CheckId::IdleEndpoint, 4, one_invocation),
            idle_quote
        ),
        Classification::NotEligible
    );
    let mut incomplete = [Some(0); OBSERVATION_DAYS];
    incomplete[29] = None;
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &evidence(idle_view, CheckId::IdleEndpoint, 4, incomplete),
            idle_quote
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );

    let over_ev = evidence(
        over_view,
        CheckId::OversizedInferenceMinimum,
        4,
        [Some(2); OBSERVATION_DAYS],
    );
    let over_quote = quote(&index, over_view, 4, 3)?;
    let over_csv = project_savings_row(
        CheckId::OversizedInferenceMinimum,
        &view,
        &safe,
        over_view,
        over_ev,
        over_quote,
    )?;
    assert!(over_csv.contains("123456789012,360.000000,USD,monthly,"));
    let p95_three = evidence(
        over_view,
        CheckId::OversizedInferenceMinimum,
        4,
        [Some(3); OBSERVATION_DAYS],
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &p95_three,
            quote(&index, over_view, 4, 4)?
        ),
        Classification::NotEligible
    );
    let mut missing_p95 = [Some(2); OBSERVATION_DAYS];
    missing_p95[12] = None;
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &evidence(
                over_view,
                CheckId::OversizedInferenceMinimum,
                4,
                missing_p95
            ),
            over_quote
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );

    let rejected = project_savings_row(
        CheckId::OversizedInferenceMinimum,
        &view,
        &safe,
        idle_view,
        idle_ev,
        idle_quote,
    );
    assert_eq!(rejected, Err(ProjectionError::FindingRuleMismatch));
    let recovered = project_savings_row(
        CheckId::IdleEndpoint,
        &view,
        &safe,
        idle_view,
        idle_ev,
        idle_quote,
    )?;
    assert_eq!(recovered, idle_csv);
    let over_row = (
        CheckId::OversizedInferenceMinimum,
        over_view,
        over_ev,
        over_quote,
    );
    let single = project_savings_batch(&view, &safe, &[over_row])?;
    assert_eq!(single.matches("\r\n").count(), 2);
    let same_endpoint = project_savings_batch(
        &view,
        &safe,
        &[
            (CheckId::IdleEndpoint, idle_view, idle_ev, idle_quote),
            (
                CheckId::OversizedInferenceMinimum,
                over_view,
                over_ev,
                over_quote,
            ),
        ],
    );
    assert_eq!(same_endpoint, Err(ProjectionError::DuplicateBinding));
    let duplicate = project_savings_batch(
        &view,
        &safe,
        &[
            (CheckId::IdleEndpoint, idle_view, idle_ev, idle_quote),
            (CheckId::IdleEndpoint, idle_view, idle_ev, idle_quote),
        ],
    );
    assert_eq!(duplicate, Err(ProjectionError::DuplicateBinding));

    let oversized_batch = vec![
        (CheckId::IdleEndpoint, idle_view, idle_ev, idle_quote);
        MAX_SAVINGS_RECOMMENDATIONS_BOUND + 1
    ];
    assert_eq!(
        project_savings_batch(&view, &safe, &oversized_batch),
        Err(ProjectionError::TooManyRows)
    );
    Ok(())
}

#[test]
fn projection_rejects_findings_outside_the_assessment_view() -> Result<(), Box<dyn Error>> {
    let index = sagemaker_index()?;
    let account = AccountId::parse("123456789012")?;
    let key = ResourceKey {
        account,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(ELIGIBLE_KIND)?,
        id: ResourceId::parse("ep-0abc1234")?,
    };
    let current = finding(CheckId::IdleEndpoint, 17, 30)?;
    let foreign = finding(CheckId::IdleEndpoint, 19, 29)?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"sagemaker://endpoint-metrics",
    )];
    let source_links = [(&key, b"sagemaker://endpoint-metrics".as_slice())];

    let current_findings = [&current];
    let mut current_builder = ViewBuilder::new();
    current_builder.add_section(SectionInput {
        id: "ml",
        status: SectionStatus::Complete,
        findings: &current_findings,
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
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let view = current_builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe = share_view(&view, &policy)?;

    let foreign_findings = [&foreign];
    let mut foreign_builder = ViewBuilder::new();
    foreign_builder.add_section(SectionInput {
        id: "ml",
        status: SectionStatus::Complete,
        findings: &foreign_findings,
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
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let foreign_view_set = foreign_builder.finish();
    let foreign_view = foreign_view_set
        .findings()
        .next()
        .ok_or("foreign finding missing")?;
    let foreign_ev = evidence(
        foreign_view,
        CheckId::IdleEndpoint,
        4,
        [Some(0); OBSERVATION_DAYS],
    );
    let foreign_quote = quote(&index, foreign_view, 4, 0)?;
    assert_eq!(
        project_savings_row(
            CheckId::IdleEndpoint,
            &view,
            &safe,
            foreign_view,
            foreign_ev,
            foreign_quote,
        ),
        Err(ProjectionError::NotCurrentFinding)
    );
    Ok(())
}

#[test]
fn projection_rejects_quote_priced_for_another_region() -> Result<(), Box<dyn Error>> {
    let index = sagemaker_index()?;
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-west-2")?,
        kind: Kind::parse(ELIGIBLE_KIND)?,
        id: ResourceId::parse("ep-0abc1234")?,
    };
    let idle = finding(CheckId::IdleEndpoint, 17, 30)?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"sagemaker://endpoint-metrics",
    )];
    let source_links = [(&key, b"sagemaker://endpoint-metrics".as_slice())];
    let findings = [&idle];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "ml",
        status: SectionStatus::Complete,
        findings: &findings,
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
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let idle_view = view.findings().next().ok_or("idle finding missing")?;
    let idle_ev = evidence(
        idle_view,
        CheckId::IdleEndpoint,
        4,
        [Some(0); OBSERVATION_DAYS],
    );
    let idle_quote = quote(&index, idle_view, 4, 0)?;
    assert_eq!(
        project_savings_row(
            CheckId::IdleEndpoint,
            &view,
            &safe,
            idle_view,
            idle_ev,
            idle_quote,
        ),
        Err(ProjectionError::PricingScopeMismatch)
    );
    Ok(())
}

#[test]
fn projection_rejects_quote_priced_for_another_instance_type() -> Result<(), Box<dyn Error>> {
    let index = sagemaker_index()?;
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(ELIGIBLE_KIND)?,
        id: ResourceId::parse("ep-0abc1234")?,
    };
    let idle = finding(CheckId::IdleEndpoint, 17, 30)?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"sagemaker://endpoint-metrics",
    )];
    let source_links = [(&key, b"sagemaker://endpoint-metrics".as_slice())];
    let findings = [&idle];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "ml",
        status: SectionStatus::Complete,
        findings: &findings,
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
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let idle_view = view.findings().next().ok_or("idle finding missing")?;
    let idle_ev = evidence(
        idle_view,
        CheckId::IdleEndpoint,
        4,
        [Some(0); OBSERVATION_DAYS],
    );
    let idle_quote = quote(&index, idle_view, 4, 0)?;
    let other_instance = EndpointEvidence {
        instance_type_digest: Some(instance_type_digest("ml.c5.large")),
        ..idle_ev
    };
    assert_eq!(
        classify(CheckId::IdleEndpoint, &other_instance, idle_quote),
        Classification::NotAssessed(NotAssessedReason::MissingQuoteBinding)
    );
    assert_eq!(
        project_savings_row(
            CheckId::IdleEndpoint,
            &view,
            &safe,
            idle_view,
            other_instance,
            idle_quote,
        ),
        Err(ProjectionError::QuoteBindingMismatch)
    );
    Ok(())
}

#[test]
fn batch_encodes_distinct_endpoints_once_in_row_order() -> Result<(), Box<dyn Error>> {
    let index = sagemaker_index()?;
    let idle = finding(CheckId::IdleEndpoint, 17, 30)?;
    let over = finding_in(
        b"aws/210987654321",
        CheckId::OversizedInferenceMinimum,
        18,
        30,
    )?;
    let key = |account: &str| -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse(account)?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse(ELIGIBLE_KIND)?,
            id: ResourceId::parse("ep-0abc1234")?,
        })
    };
    let idle_key = key("123456789012")?;
    let over_key = key("210987654321")?;
    let mut builder = ViewBuilder::new();
    for (id, finding, key) in [("idle", &idle, &idle_key), ("over", &over, &over_key)] {
        builder.add_section(SectionInput {
            id,
            status: SectionStatus::Complete,
            findings: &[finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[ResourceCoverageEvidence::new(
                key,
                Eligibility::Eligible,
                true,
                b"sagemaker://endpoint-metrics",
            )],
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &[(key, b"sagemaker://endpoint-metrics".as_slice())],
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })?;
    }
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let row = |check: CheckId, sample, alternative| -> Result<_, Box<dyn Error>> {
        let bound = view
            .findings()
            .find(|candidate| candidate.finding().rule_id() == check.finding_rule_id())
            .ok_or("finding missing")?;
        Ok((
            check,
            bound,
            evidence(bound, check, 4, [Some(sample); OBSERVATION_DAYS]),
            quote(&index, bound, 4, alternative)?,
        ))
    };
    let idle_row = row(CheckId::IdleEndpoint, 0, 0)?;
    let over_row = row(CheckId::OversizedInferenceMinimum, 2, 3)?;
    let idle_csv = project_savings_batch(&view, &safe, &[idle_row])?;
    let over_csv = project_savings_batch(&view, &safe, &[over_row])?;
    let body = |csv: &str| csv.split_once("\r\n").map(|(_, body)| body.to_owned());
    let over_body = body(&over_csv).ok_or("missing row")?;
    let idle_body = body(&idle_csv).ok_or("missing row")?;
    assert!(idle_body.starts_with("123456789012,1440.000000,"));
    assert!(over_body.starts_with("210987654321,360.000000,"));
    assert_eq!(
        project_savings_batch(&view, &safe, &[idle_row, over_row])?,
        format!("{idle_csv}{over_body}")
    );
    assert_eq!(
        project_savings_batch(&view, &safe, &[over_row, idle_row])?,
        format!("{over_csv}{idle_body}")
    );

    let mut unbound = over_row;
    unbound.2.evidence_reference = None;
    assert_eq!(
        project_savings_batch(&view, &safe, &[idle_row, unbound, idle_row]),
        Err(ProjectionError::EvidenceBindingMismatch)
    );
    assert_eq!(
        project_savings_batch(&view, &safe, &[idle_row, idle_row, unbound]),
        Err(ProjectionError::DuplicateBinding)
    );
    Ok(())
}
