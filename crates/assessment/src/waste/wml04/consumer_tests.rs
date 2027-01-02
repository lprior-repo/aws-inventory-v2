use std::error::Error;

use super::consumer::{SavingsProjectionError, project_savings_batch, project_savings_row};
use super::{
    CheckId, Classification, NotAssessedReason, OnDemandRate, WorkloadEvidence, WorkloadKind,
};
use crate::evidence::fact::{AmountBasis, Envelope, EvidenceReference, Finding};
use crate::evidence::view::{
    AssessmentView, FindingView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, ViewBuilder,
};
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn with_live_report<T>(
    cost_consent: bool,
    redact_account: bool,
    check: CheckId,
    evidence_id: u8,
    run: impl FnOnce(
        &AssessmentView<'_>,
        &ShareSafeReport<'_>,
        FindingView<'_>,
    ) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let account = AccountId::parse("123456789012")?;
    let key = ResourceKey {
        account: account.clone(),
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0abc1234")?,
    };
    let source = b"cloudwatch://lookback";
    let findings = [
        fixture_finding(CheckId::GpuInferenceHeadroom, evidence_id, 11)?,
        fixture_finding(CheckId::IdleAsyncEndpoint, evidence_id ^ 0x80, 12)?,
    ];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        crate::evidence::fact::Eligibility::Eligible,
        true,
        source,
    )];
    let finding_refs = [&findings[0], &findings[1]];
    let mut builder = ViewBuilder::new();
    let source_links = [(&key, source.as_slice())];
    builder.add_section(SectionInput {
        id: "savings",
        status: crate::evidence::view::SectionStatus::Partial,
        findings: &finding_refs,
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
    let accounts = if redact_account {
        vec![account.clone()]
    } else {
        Vec::new()
    };
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let inner_policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    let safe = share_view(&view, &inner_policy)?;
    let view_finding = view
        .findings()
        .find(|finding| finding.finding().rule_id() == check.finding_rule_id())
        .ok_or("missing view finding")?;
    run(&view, &safe, view_finding)
}

fn fixture_finding(
    check: CheckId,
    evidence_id: u8,
    period: u64,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: crate::evidence::fact::EvidenceContext::known(
            crate::evidence::fact::Eligibility::Eligible,
            b"aws/123456789012",
        )?,
        coverage_class: crate::evidence::fact::CoverageClass::Fresh,
        reason_code: crate::evidence::fact::ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Ok(Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: check.finding_rule_id(),
        rule_version: b"2",
        subject_key: b"i-0abc1234",
        evidence_source: b"cloudwatch://lookback",
        evidence_reference: EvidenceReference::from_bytes([evidence_id; 32]),
        period,
        envelope,
    })?)
}

fn deployed_digest() -> [u8; 32] {
    let key = ResourceKey {
        account: AccountId::parse("123456789012").expect("test fixture account"),
        region: Region::parse("us-east-1").expect("test fixture region"),
        kind: Kind::parse("AWS::EC2::Instance").expect("test fixture kind"),
        id: ResourceId::parse("i-0abc1234").expect("test fixture ID"),
    };
    *key.digest().as_bytes()
}

fn bound_rate(finding: FindingView<'_>, usage_hours: i128) -> Result<OnDemandRate, Box<dyn Error>> {
    const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2024-12-01T00:00:00Z","products":{"SKU":{"sku":"SKU","productFamily":"Compute Instance","attributes":{"servicecode":"AmazonEC2","instanceType":"g5.xlarge","operatingSystem":"Linux","platform":"NA","regionCode":"us-east-1","tenancy":"Shared","licenseModel":"No License required"}}},"terms":{"OnDemand":{"SKU":{"SKU.TERM":{"sku":"SKU","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"SKU.TERM.HOURLY":{"rateCode":"SKU.TERM.HOURLY","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.234567"}}}}}}}}"#;
    bound_rate_offer(finding, usage_hours, OFFER)
}

fn bound_rate_offer(
    finding: FindingView<'_>,
    usage_hours: i128,
    offer: &[u8],
) -> Result<OnDemandRate, Box<dyn Error>> {
    use crate::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
    use crate::prices::p02::{PriceInstant, ingest_offer_file};
    use crate::prices::p04::{
        EC2_FAMILY, Ec2Query, LicenseModel, OperatingSystem, Platform, Tenancy, price_ec2_hours,
    };
    use inventory_fleet_core::Partition;

    let region = Region::parse("us-east-1")?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), offer)?;
    let hours = UsageQuantity::new(
        Unit::Hours,
        DecimalScaled::from_scaled(
            usage_hours
                .checked_mul(10_000_000_000)
                .ok_or("hour overflow")?,
        ),
    )?;
    let query = Ec2Query {
        partition: Partition::Aws,
        family: EC2_FAMILY,
        instance_type: "g5.xlarge",
        platform: Platform::Linux,
        region: &region,
        operating_system: OperatingSystem::Linux,
        tenancy: Tenancy::Shared,
        license_model: LicenseModel::NoLicenseRequired,
        hours,
        currency: Currency::USD,
        at: PriceInstant::parse("2024-12-01T00:00:00Z")?,
    };
    let price = price_ec2_hours(&index, query)?;
    Ok(OnDemandRate::from_ec2_quote(
        &price,
        &finding,
        "g5.xlarge",
        usage_hours,
    )?)
}

fn gpu_evidence() -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::GpuInference,
        observed_invocations: Some(50_000),
        lookback_hours: Some(744),
        gpu_utilization_observed: true,
        peak_gpu_utilization_percent: Some(30),
        min_gpu_utilization_percent: Some(0),
        endpoint_invocations_observed: false,
        endpoint_hours: None,
        retention_protection: false,
        instance_type_digest: Some(*blake3::hash(b"g5.xlarge").as_bytes()),
        deployed_resource_digest: Some(deployed_digest()),
    }
}

fn endpoint_evidence() -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::AsyncEndpoint,
        observed_invocations: Some(0),
        lookback_hours: Some(744),
        gpu_utilization_observed: false,
        peak_gpu_utilization_percent: None,
        min_gpu_utilization_percent: None,
        endpoint_invocations_observed: true,
        endpoint_hours: Some(20),
        retention_protection: false,
        instance_type_digest: None,
        deployed_resource_digest: Some(deployed_digest()),
    }
}

#[test]
fn live_report_projection_and_evidence_recovery() -> Result<(), Box<dyn Error>> {
    with_live_report(
        true,
        false,
        CheckId::GpuInferenceHeadroom,
        17,
        |view, safe, finding| {
            let evidence = gpu_evidence();
            let rate = bound_rate(finding, 223)?;
            let priced = project_savings_row(
                view,
                safe,
                &(
                    CheckId::GpuInferenceHeadroom,
                    finding,
                    evidence,
                    rate,
                    1_000_000,
                ),
            )?;
            assert!(priced.contains("275.308441,USD,monthly,"));
            let unobserved = project_savings_row(
                view,
                safe,
                &(
                    CheckId::GpuInferenceHeadroom,
                    finding,
                    WorkloadEvidence {
                        gpu_utilization_observed: false,
                        ..gpu_evidence()
                    },
                    rate,
                    1_000_000,
                ),
            );
            assert!(matches!(
                unobserved,
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingGpuUtilization)
                ))
            ));
            let below_threshold = project_savings_row(
                view,
                safe,
                &(
                    CheckId::GpuInferenceHeadroom,
                    finding,
                    evidence,
                    rate,
                    i128::MAX,
                ),
            );
            assert!(matches!(
                below_threshold,
                Err(SavingsProjectionError::NotPriced(
                    Classification::BelowThreshold { .. }
                ))
            ));
            let recovered = project_savings_row(
                view,
                safe,
                &(
                    CheckId::GpuInferenceHeadroom,
                    finding,
                    evidence,
                    rate,
                    1_000_000,
                ),
            )?;
            assert_eq!(recovered, priced);
            Ok(())
        },
    )
}

#[test]
fn endpoint_projection_without_ec2_identity_requires_sagemaker_binding()
-> Result<(), Box<dyn Error>> {
    with_live_report(
        true,
        false,
        CheckId::IdleAsyncEndpoint,
        17,
        |view, safe, finding| {
            let priced = project_savings_row(
                view,
                safe,
                &(
                    CheckId::IdleAsyncEndpoint,
                    finding,
                    endpoint_evidence(),
                    OnDemandRate::unbound(Some(12_345_670_000)),
                    1,
                ),
            );
            assert!(matches!(
                priced,
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingRateBinding)
                ))
            ));
            assert!(matches!(
                project_savings_row(
                    view,
                    safe,
                    &(
                        CheckId::IdleAsyncEndpoint,
                        finding,
                        endpoint_evidence(),
                        OnDemandRate::unbound(Some(12_345_670_000)),
                        1_000_000,
                    ),
                ),
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingRateBinding)
                ))
            ));
            let missing_interval = project_savings_row(
                view,
                safe,
                &(
                    CheckId::IdleAsyncEndpoint,
                    finding,
                    WorkloadEvidence {
                        lookback_hours: None,
                        ..endpoint_evidence()
                    },
                    OnDemandRate::unbound(Some(12_345_670_000)),
                    1,
                ),
            );
            assert!(matches!(
                missing_interval,
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                ))
            ));
            let active = project_savings_row(
                view,
                safe,
                &(
                    CheckId::IdleAsyncEndpoint,
                    finding,
                    WorkloadEvidence {
                        observed_invocations: Some(1),
                        ..endpoint_evidence()
                    },
                    OnDemandRate::unbound(Some(12_345_670_000)),
                    1_000_000,
                ),
            );
            assert!(matches!(
                active,
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotEligible
                ))
            ));
            assert!(priced.is_err());
            assert!(matches!(
                project_savings_row(
                    view,
                    safe,
                    &(
                        CheckId::GpuInferenceHeadroom,
                        finding,
                        endpoint_evidence(),
                        bound_rate(finding, 223)?,
                        1_000_000,
                    ),
                ),
                Err(SavingsProjectionError::FindingRuleMismatch)
            ));
            Ok(())
        },
    )
}

#[test]
fn foreign_finding_is_rejected() -> Result<(), Box<dyn Error>> {
    with_live_report(
        true,
        false,
        CheckId::GpuInferenceHeadroom,
        17,
        |view, safe, _finding| {
            with_live_report(
                true,
                false,
                CheckId::GpuInferenceHeadroom,
                18,
                |_, _, foreign| {
                    assert!(matches!(
                        project_savings_row(
                            view,
                            safe,
                            &(
                                CheckId::GpuInferenceHeadroom,
                                foreign,
                                gpu_evidence(),
                                OnDemandRate::unbound(Some(12_345_670_000)),
                                1_000_000,
                            ),
                        ),
                        Err(SavingsProjectionError::NotCurrentFinding)
                    ));
                    Ok(())
                },
            )
        },
    )
}

#[test]
fn duplicate_binding_fails_but_distinct_check_projects() -> Result<(), Box<dyn Error>> {
    with_live_report(
        true,
        false,
        CheckId::GpuInferenceHeadroom,
        17,
        |view, safe, finding| {
            let row = (
                CheckId::GpuInferenceHeadroom,
                finding,
                gpu_evidence(),
                bound_rate(finding, 223)?,
                1_000_000,
            );
            assert!(matches!(
                project_savings_batch(view, safe, &[row, row]),
                Err(SavingsProjectionError::DuplicateBinding)
            ));
            let endpoint = view
                .findings()
                .find(|candidate| {
                    candidate.finding().rule_id() == CheckId::IdleAsyncEndpoint.finding_rule_id()
                })
                .ok_or("missing endpoint finding")?;
            let distinct = (
                CheckId::IdleAsyncEndpoint,
                endpoint,
                endpoint_evidence(),
                OnDemandRate::unbound(Some(12_345_670_000)),
                1,
            );
            assert!(matches!(
                project_savings_batch(view, safe, &[row, distinct]),
                Err(SavingsProjectionError::BatchRowNotPriced)
            ));
            let gpu_only = project_savings_batch(view, safe, &[row])?;
            assert_eq!(gpu_only.matches("\r\n").count(), 2);
            assert_eq!(gpu_only.matches("275.308441,USD,monthly,").count(), 1);
            Ok(())
        },
    )
}

#[test]
fn sub_micro_bound_price_projects_floored_amount() -> Result<(), Box<dyn Error>> {
    with_live_report(
        true,
        false,
        CheckId::GpuInferenceHeadroom,
        17,
        |view, safe, finding| {
            const SUB_MICRO: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2024-12-01T00:00:00Z","products":{"SKU":{"sku":"SKU","productFamily":"Compute Instance","attributes":{"servicecode":"AmazonEC2","instanceType":"g5.xlarge","operatingSystem":"Linux","platform":"NA","regionCode":"us-east-1","tenancy":"Shared","licenseModel":"No License required"}}},"terms":{"OnDemand":{"SKU":{"SKU.TERM":{"sku":"SKU","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"SKU.TERM.HOURLY":{"rateCode":"SKU.TERM.HOURLY","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000012345"}}}}}}}}"#;
            let rate = bound_rate_offer(finding, 223, SUB_MICRO)?;
            let priced = project_savings_row(
                view,
                safe,
                &(
                    CheckId::GpuInferenceHeadroom,
                    finding,
                    gpu_evidence(),
                    rate,
                    1,
                ),
            )?;
            assert!(priced.contains("0.000275,USD,monthly,"));
            Ok(())
        },
    )
}

#[test]
fn overflowing_bound_rate_has_no_price() -> Result<(), Box<dyn Error>> {
    with_live_report(
        true,
        false,
        CheckId::GpuInferenceHeadroom,
        17,
        |view, safe, finding| {
            let result = project_savings_row(
                view,
                safe,
                &(
                    CheckId::GpuInferenceHeadroom,
                    finding,
                    gpu_evidence(),
                    OnDemandRate::unbound(Some(i128::MAX)),
                    1,
                ),
            );
            assert!(matches!(
                result,
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                ))
            ));
            Ok(())
        },
    )
}
