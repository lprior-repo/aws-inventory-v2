use super::{
    AssessmentInput, CheckId, Classification, Consumed, DependencyScope, HygieneEvidence,
    NotAssessedReason, ReportObservation, ResourceKind, assess, assess_report,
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
    check: CheckId,
    run: impl FnOnce(&AssessmentView<'_>) -> Result<T, Box<dyn std::error::Error>>,
) -> Result<T, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let key = ResourceKey {
        account: account.clone(),
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse(match check {
            CheckId::InventoryDestination => "bucket-inventory",
            CheckId::AnalyticsExport => "bucket-analytics",
        })?,
    };
    let source = b"aws-config://s3-bucket";
    let finding = Finding::new(
        check.as_str().as_bytes(),
        b"1",
        key.id.as_str().as_bytes(),
        source,
        EvidenceReference::from_bytes([check as u8 + 1; 32]),
        1,
        Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            AmountBasis::Gross { usd_micros: 1 },
        )?,
    )?;
    let findings = [&finding];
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
fn report_consumer_joins_collector_observation_by_subject_and_id_then_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    for check in [CheckId::InventoryDestination, CheckId::AnalyticsExport] {
        with_report(check, |view| {
            let finding = view.findings().next().ok_or("fixture finding missing")?;
            let dependency_scope = Some(match check {
                CheckId::InventoryDestination => DependencyScope::InventoryDestination,
                CheckId::AnalyticsExport => DependencyScope::AnalyticsExport,
            });
            let evidence = HygieneEvidence {
                successful_deliveries: Some(0),
                export_reads: Some(0),
                retained_gib: 30,
                lookback_days: 14,
                retention_lock: false,
            };
            let valid = [ReportObservation {
                resource: finding.resource(),
                check,
                dependency_scope,
                evidence,
            }];
            let first = assess_report(view, &valid)?;
            let repeated_valid = assess_report(view, &valid)?;
            assert_eq!(repeated_valid, first);
            assert_eq!(first.len(), 1);
            let Consumed::Deduplicated {
                result,
                duplicates: 0,
            } = first[0]
            else {
                return Err("expected one valid observation result".into());
            };
            assert_eq!(result.check(), check);
            assert_eq!(result.id(), check.as_str());
            assert_eq!(result.evidence(), evidence);
            assert_eq!(result.rate_per_gib_month(), None);
            assert_eq!(
                result.classification(),
                Classification::NotAssessed(NotAssessedReason::MissingRate)
            );

            let active_evidence = match check {
                CheckId::InventoryDestination => HygieneEvidence {
                    successful_deliveries: Some(1),
                    ..evidence
                },
                CheckId::AnalyticsExport => HygieneEvidence {
                    export_reads: Some(1),
                    ..evidence
                },
            };
            let rejected = [ReportObservation {
                evidence: active_evidence,
                ..valid[0]
            }];
            let second = assess_report(view, &rejected)?;
            let Consumed::Deduplicated {
                result: rejected_result,
                duplicates: 0,
            } = second[0]
            else {
                return Err("expected active evidence result".into());
            };
            assert_eq!(rejected_result.check(), check);
            assert_eq!(rejected_result.id(), check.as_str());
            assert_eq!(rejected_result.evidence(), active_evidence);
            assert_eq!(
                rejected_result.classification(),
                Classification::NotEligible(super::NotEligibleReason::Active)
            );
            assert_eq!(rejected_result.rate_per_gib_month(), None);
            assert_eq!(assess_report(view, &rejected)?, second);

            let recovered = assess_report(view, &valid)?;
            assert_eq!(recovered, first);
            let mut duplicate_observations = valid.to_vec();
            duplicate_observations.push(ReportObservation {
                evidence: HygieneEvidence {
                    retained_gib: 31,
                    ..evidence
                },
                ..valid[0]
            });
            assert!(matches!(
                assess_report(view, &duplicate_observations)?[0],
                Consumed::Conflict { count: 2 }
            ));
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn report_consumer_preserves_only_matching_id_and_never_invents_price()
-> Result<(), Box<dyn std::error::Error>> {
    for check in [CheckId::InventoryDestination, CheckId::AnalyticsExport] {
        with_report(check, |view| {
            let consumed = assess_report(view, &[])?;
            let repeated = assess_report(view, &[])?;
            assert_eq!(repeated, consumed);
            assert_eq!(consumed.len(), 1);
            let Consumed::Deduplicated {
                result,
                duplicates: 0,
            } = consumed[0]
            else {
                return Err("expected one result for the matching deployed finding".into());
            };
            assert_eq!(result.id(), check.as_str());
            assert_eq!(result.check(), check);
            assert_eq!(
                result.classification(),
                super::Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
            );
            assert_eq!(result.rate_per_gib_month(), None);
            assert_eq!(result.evidence().successful_deliveries, None);
            assert_eq!(result.evidence().export_reads, None);
            Ok(())
        })?;
    }
    Ok(())
}
