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

fn two_findings(findings: &[Finding]) -> Result<(&Finding, &Finding), Box<dyn std::error::Error>> {
    match findings {
        [first, second] => Ok((first, second)),
        _ => Err("expected exactly two findings".into()),
    }
}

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
            let check_code = match check {
                CheckId::InventoryDestination => 0u8,
                CheckId::AnalyticsExport => 1u8,
            };
            let reference_byte = u8::try_from(*period)
                .ok()
                .and_then(|period_byte| period_byte.checked_add(check_code))
                .and_then(|value| value.checked_add(1))
                .ok_or("test period reference is out of range")?;
            findings.push(Finding::new(
                check.as_str().as_bytes(),
                b"1",
                key.id.as_str().as_bytes(),
                source,
                EvidenceReference::from_bytes([reference_byte; 32]),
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

fn with_conflicting_findings<T>(
    run: impl FnOnce(&AssessmentView<'_>) -> Result<T, Box<dyn std::error::Error>>,
) -> Result<T, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let key = ResourceKey {
        account,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse("shared-bucket")?,
    };
    let first = Finding::new(
        CheckId::InventoryDestination.as_str().as_bytes(),
        b"1",
        key.id.as_str().as_bytes(),
        b"aws-config://s3-bucket",
        EvidenceReference::from_bytes([21; 32]),
        7,
        Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            AmountBasis::Gross { usd_micros: 1 },
        )?,
    )?;
    let second = Finding::new(
        CheckId::InventoryDestination.as_str().as_bytes(),
        b"2",
        key.id.as_str().as_bytes(),
        b"aws-config://s3-bucket",
        EvidenceReference::from_bytes([22; 32]),
        7,
        Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            AmountBasis::Gross { usd_micros: 1 },
        )?,
    )?;
    let findings = [&first, &second];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"aws-config://s3-bucket",
    )];
    let links = [(&key, b"aws-config://s3-bucket".as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "s3",
        status: crate::evidence::view::SectionStatus::Partial,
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
                subject_key: [match check {
                    CheckId::InventoryDestination => 0,
                    CheckId::AnalyticsExport => 1,
                }; 16],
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
        assert!(consumed.iter().all(|item| {
            item.resource.id.as_str() == "shared-bucket"
                && item.resource.account.as_str() == "123456789012"
                && item.resource.region.as_str() == "us-east-1"
        }));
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
            assert_eq!(item.findings.len(), 2);
            let (first, second) = two_findings(&item.findings)?;
            assert_eq!(first, second);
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
fn report_consumer_retains_distinct_provenance_as_conflict()
-> Result<(), Box<dyn std::error::Error>> {
    with_conflicting_findings(|view| {
        let consumed = assess_report(view)?;
        assert_eq!(consumed.len(), 1);
        let item = consumed.first().ok_or("missing report assessment")?;
        let (first, second) = two_findings(&item.findings)?;
        assert_eq!(item.resource.id.as_str(), "shared-bucket");
        assert_eq!(item.resource.account.as_str(), "123456789012");
        assert_eq!(item.resource.region.as_str(), "us-east-1");
        assert_eq!(item.period, 7);
        assert_eq!(item.findings.len(), 2);
        assert_eq!(first.evidence_source(), b"aws-config://s3-bucket");
        assert_eq!(second.evidence_source(), b"aws-config://s3-bucket");
        assert_ne!(
            first.selected_provenance().evidence_reference(),
            second.selected_provenance().evidence_reference()
        );
        assert_eq!(first.rule_id(), second.rule_id());
        assert_eq!(first.period(), second.period());
        assert!(item.findings.iter().any(|finding| finding.rule_version() == b"1"));
        assert!(item.findings.iter().any(|finding| finding.rule_version() == b"2"));
        for finding in &item.findings {
            assert_eq!(
                finding.rule_id(),
                CheckId::InventoryDestination.as_str().as_bytes()
            );
            assert!(finding.rule_version() == b"1" || finding.rule_version() == b"2");
            assert_eq!(finding.subject_key(), b"shared-bucket");
        }
        assert_ne!(first.stable_id(), second.stable_id());
        assert!(matches!(item.outcome, Consumed::Conflict { count: 2 }));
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
        let mut periods = consumed.iter().map(|item| item.period);
        assert_eq!(
            (periods.next(), periods.next()),
            (Some(11), Some(12))
        );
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
