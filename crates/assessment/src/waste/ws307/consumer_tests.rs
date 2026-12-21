use super::{
    AssessmentInput, CheckId, Classification, Consumed, DependencyScope, HygieneEvidence,
    NotAssessedReason, ResourceKind, assess, assess_report,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    ViewBuilder,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn with_report<T>(
    checks: &[CheckId],
    periods: &[u64],
    run: impl FnOnce(&AssessmentView<'_>) -> Result<T, Box<dyn std::error::Error>>,
) -> Result<T, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let key = ResourceKey {
        account,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse("shared-bucket")?,
    };
    let source = b"aws-config://s3-bucket";
    let mut findings = Vec::new();
    for check in checks {
        for period in periods {
            findings.push(Finding::new(
                check.as_str().as_bytes(),
                b"1",
                key.id.as_str().as_bytes(),
                source,
                EvidenceReference::from_bytes([*period as u8 + *check as u8 + 1; 32]),
                *period,
                Envelope::new(
                    EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
                    CoverageClass::Fresh,
                    ReasonCode::None,
                    1_735_689_600_000,
                    1000,
                    AmountBasis::Gross { usd_micros: 1 },
                )?,
            )?);
        }
    }
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source.as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "s3",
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
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let view = builder.finish();
    run(&view)
}

#[test]
fn public_assessment_without_authoritative_price_has_no_savings() {
    for check in [CheckId::InventoryDestination, CheckId::AnalyticsExport] {
        let evidence = HygieneEvidence {
            successful_deliveries: Some(0),
            export_reads: Some(0),
            retained_gib: 30,
            lookback_days: 14,
            retention_lock: false,
        };
        let dependency_scope = Some(match check {
            CheckId::InventoryDestination => DependencyScope::InventoryDestination,
            CheckId::AnalyticsExport => DependencyScope::AnalyticsExport,
        });
        let result = assess(
            check,
            AssessmentInput {
                subject_key: [check as u8; 16],
                kind: ResourceKind::S3Bucket,
                dependency_scope,
                evidence,
            },
        );
        assert_eq!(
            result.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert_eq!(result.rate_per_gib_month(), None);
    }
}

#[test]
fn report_consumer_keeps_each_policy_for_one_shared_resource()
-> Result<(), Box<dyn std::error::Error>> {
    let checks = [CheckId::InventoryDestination, CheckId::AnalyticsExport];
    with_report(&checks, &[7], |view| {
        assert_eq!(view.findings().count(), 2);
        let consumed = assess_report(view)?;
        assert_eq!(consumed.len(), 2);
        for check in checks {
            let item = consumed
                .iter()
                .find(|item| matches!(item.outcome, Consumed::Deduplicated { result, .. } if result.check() == check))
                .ok_or("missing policy outcome for shared resource")?;
            assert_eq!(item.period, 7);
            let Consumed::Deduplicated {
                result,
                duplicates: 0,
            } = item.outcome
            else {
                return Err("each policy ID must produce one independent outcome".into());
            };
            assert_eq!(result.id(), check.as_str());
            assert_eq!(result.rate_per_gib_month(), None);
            assert_eq!(result.evidence().successful_deliveries, None);
            assert_eq!(result.evidence().export_reads, None);
            assert_eq!(
                result.classification(),
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
            );
        }
        Ok(())
    })?;
    Ok(())
}

#[test]
fn report_consumer_deduplicates_only_within_policy_and_period()
-> Result<(), Box<dyn std::error::Error>> {
    let checks = [CheckId::InventoryDestination, CheckId::AnalyticsExport];
    with_report(&checks, &[7, 7], |view| {
        assert_eq!(view.findings().count(), 4);
        let consumed = assess_report(view)?;
        assert_eq!(consumed.len(), 2);
        for check in checks {
            let item = consumed
                .iter()
                .find(|item| matches!(item.outcome, Consumed::Deduplicated { result, .. } if result.check() == check))
                .ok_or("missing policy outcome for shared resource")?;
            assert_eq!(item.period, 7);
            let Consumed::Deduplicated {
                result,
                duplicates: 1,
            } = item.outcome
            else {
                return Err(
                    "duplicate findings must coalesce only within their policy and period".into(),
                );
            };
            assert_eq!(result.id(), check.as_str());
            assert_eq!(result.evidence().successful_deliveries, None);
            assert_eq!(result.evidence().export_reads, None);
            assert_eq!(result.rate_per_gib_month(), None);
            assert_eq!(
                result.classification(),
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
            );
        }
        Ok(())
    })?;
    Ok(())
}

#[test]
fn report_consumer_preserves_distinct_periods_for_same_resource_and_policy()
-> Result<(), Box<dyn std::error::Error>> {
    let checks = [CheckId::InventoryDestination];
    with_report(&checks, &[11, 12], |view| {
        assert_eq!(view.findings().count(), 2);
        let consumed = assess_report(view)?;
        assert_eq!(consumed.len(), 2);
        assert_eq!((consumed[0].period, consumed[1].period), (11, 12));
        for item in consumed {
            let Consumed::Deduplicated {
                result,
                duplicates: 0,
            } = item.outcome
            else {
                return Err("distinct periods must remain separate results".into());
            };
            assert_eq!(result.check(), CheckId::InventoryDestination);
            assert_eq!(result.rate_per_gib_month(), None);
            assert_eq!(
                result.classification(),
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
            );
        }
        Ok(())
    })?;
    Ok(())
}
