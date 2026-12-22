use super::consumer::{
    WS304_OBSERVED_AT_MS, WS304_RULE_VERSION, project_ws304_report, project_ws304_savings,
    record_ws304_findings,
};
use super::{
    CheckId, Classification, NotAssessedReason, ObjectEvidence, PricingEvidenceStatus,
    PricingUnavailableReason, Remediation, ResourceKind, StorageClass, Ws304Policy, Ws304Rates,
    evaluate_ws304, publish_ws304_savings, row_for,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, MAX_LOG_ENTRIES, NextAction, ObservationInput, ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use crate::report::csv::savings::SAVINGS_CSV_HEADER;
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use std::error::Error;

const fn object(storage_class: StorageClass, stored_gib: Option<i128>) -> ObjectEvidence {
    ObjectEvidence {
        subject_id: 42,
        resource_kind: ResourceKind::Object,
        storage_class,
        scope_complete: true,
        stored_gib,
        last_accessed_days_ago: Some(60),
        retrieval_cost_month: None,
        retention_locked: false,
    }
}

const fn ia_object(gib: i128) -> ObjectEvidence {
    object(StorageClass::StandardIa, Some(gib))
}

const fn archive_object(gib: i128, retrieval: i128) -> ObjectEvidence {
    ObjectEvidence {
        subject_id: 7,
        last_accessed_days_ago: Some(120),
        retrieval_cost_month: Some(retrieval),
        ..object(StorageClass::DeepArchive, Some(gib))
    }
}

fn checked<T>(values: &[T], index: usize) -> Result<&T, std::io::Error> {
    values
        .get(index)
        .ok_or_else(|| std::io::Error::other("expected test fixture element"))
}

#[test]
fn legacy_cold_ia_rate_cannot_create_a_price() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(items.len(), 2);
    assert_eq!(checked(&items, 0)?.check, CheckId::ColdIaObjects);
    assert_eq!(
        checked(&items, 0)?.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        checked(&items, 0)?.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
    assert_eq!(
        checked(&items, 1)?.check,
        CheckId::ArchiveRetrievalBreakeven
    );
    assert_eq!(
        checked(&items, 1)?.classification,
        Classification::NotEligible
    );
    Ok(())
}

#[test]
fn legacy_archive_rate_cannot_create_a_price() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[archive_object(500, 90)], &policy, &rates)?;
    assert_eq!(checked(&items, 0)?.check, CheckId::ColdIaObjects);
    assert_eq!(
        checked(&items, 0)?.classification(),
        Classification::NotEligible
    );
    assert_eq!(
        checked(&items, 1)?.check,
        CheckId::ArchiveRetrievalBreakeven
    );
    assert_eq!(
        checked(&items, 1)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(checked(&items, 1)?.subject_id, 7);
    let outside_lookback = evaluate_ws304(
        &[ObjectEvidence {
            last_accessed_days_ago: Some(89),
            ..archive_object(500, 120)
        }],
        &policy,
        &rates,
    )?;
    assert_eq!(
        checked(&outside_lookback, 1)?.classification,
        Classification::NotEligible
    );
    Ok(())
}

#[test]
fn lookback_boundaries_and_policy_validity_are_isolated_per_check() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let ia = evaluate_ws304(
        &[
            ObjectEvidence {
                last_accessed_days_ago: Some(29),
                ..ia_object(100)
            },
            ObjectEvidence {
                subject_id: 43,
                last_accessed_days_ago: Some(30),
                ..ia_object(100)
            },
            ObjectEvidence {
                subject_id: 44,
                last_accessed_days_ago: Some(31),
                ..ia_object(100)
            },
        ],
        &policy,
        &rates,
    )?;
    assert_eq!(checked(&ia, 0)?.classification, Classification::NotEligible);
    assert_eq!(
        checked(&ia, 2)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        checked(&ia, 4)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );

    let archive = evaluate_ws304(
        &[
            ObjectEvidence {
                subject_id: 51,
                last_accessed_days_ago: Some(89),
                ..archive_object(100, 0)
            },
            ObjectEvidence {
                subject_id: 52,
                last_accessed_days_ago: Some(90),
                ..archive_object(100, 0)
            },
            ObjectEvidence {
                subject_id: 53,
                last_accessed_days_ago: Some(91),
                ..archive_object(100, 0)
            },
        ],
        &policy,
        &rates,
    )?;
    assert_eq!(
        checked(&archive, 1)?.classification,
        Classification::NotEligible
    );
    assert_eq!(
        checked(&archive, 3)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        checked(&archive, 5)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );

    for threshold in [-1, 0, 1] {
        let ia_policy = Ws304Policy {
            cold_ia_threshold: threshold,
            ..policy
        };
        let archive_policy = Ws304Policy {
            archive_break_even_threshold: threshold,
            ..policy
        };
        let ia_result = evaluate_ws304(&[ia_object(100)], &ia_policy, &rates)?;
        let archive_result = evaluate_ws304(&[archive_object(100, 0)], &archive_policy, &rates)?;
        let expected = if threshold < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        };
        assert_eq!(checked(&ia_result, 0)?.classification, expected);
        assert_eq!(checked(&archive_result, 1)?.classification, expected);
        assert!(publish_ws304_savings(&ia_result).lines.is_empty());
        assert!(publish_ws304_savings(&archive_result).lines.is_empty());
    }
    Ok(())
}

#[test]
fn missing_quantity_is_unknown_and_has_no_savings() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let evidence = ObjectEvidence {
        stored_gib: None,
        ..ia_object(100)
    };
    let items = evaluate_ws304(&[evidence], &policy, &rates)?;
    assert_eq!(checked(&items, 0)?.check, CheckId::ColdIaObjects);
    assert_eq!(
        checked(&items, 0)?.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingQuantity)
    );
    assert_eq!(publish_ws304_savings(&items), Default::default());
    Ok(())
}

#[test]
fn missing_observation_and_scope_are_unknown_without_savings() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let missing_observation = ObjectEvidence {
        last_accessed_days_ago: None,
        ..ia_object(100)
    };
    let incomplete_scope = ObjectEvidence {
        scope_complete: false,
        ..archive_object(500, 120)
    };
    let items = evaluate_ws304(&[missing_observation, incomplete_scope], &policy, &rates)?;
    assert_eq!(
        checked(&items, 0)?.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(
        checked(&items, 3)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    assert!(publish_ws304_savings(&items).lines.is_empty());
    Ok(())
}

#[test]
fn negative_access_age_is_invalid_for_both_eligible_checks() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let ia = ObjectEvidence {
        last_accessed_days_ago: Some(-1),
        ..ia_object(100)
    };
    let archive = ObjectEvidence {
        last_accessed_days_ago: Some(-1),
        ..archive_object(500, 120)
    };
    let items = evaluate_ws304(&[ia, archive], &policy, &rates)?;

    assert_eq!(
        checked(&items, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        checked(&items, 3)?.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert!(publish_ws304_savings(&items).lines.is_empty());
    Ok(())
}

#[test]
fn lookback_boundary_and_wrong_resource_kind_fail_closed() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let ia_at = ObjectEvidence {
        last_accessed_days_ago: Some(30),
        ..ia_object(100)
    };
    let ia_before = ObjectEvidence {
        subject_id: 43,
        last_accessed_days_ago: Some(29),
        ..ia_object(100)
    };
    let bucket = ObjectEvidence {
        subject_id: 44,
        resource_kind: ResourceKind::Bucket,
        ..ia_object(100)
    };
    let items = evaluate_ws304(&[ia_at, ia_before, bucket], &policy, &rates)?;
    assert_eq!(
        checked(&items, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        checked(&items, 2)?.classification,
        Classification::NotEligible
    );
    assert_eq!(
        checked(&items, 4)?.classification,
        Classification::NotEligible
    );
    Ok(())
}

#[test]
fn locked_archive_remains_unpriced_without_authoritative_rate() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let locked = ObjectEvidence {
        retention_locked: true,
        ..archive_object(500, 120)
    };
    let items = evaluate_ws304(&[locked], &policy, &rates)?;
    assert_eq!(
        checked(&items, 1)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(checked(&items, 1)?.subject_id, 7);
    assert!(items.iter().all(|item| matches!(
        item.classification,
        Classification::NotAssessed(_) | Classification::NotEligible
    )));
    Ok(())
}

#[test]
fn publication_deduplicates_untrusted_repeated_items() {
    let item = super::consumer::Ws304Item::test_item(
        42,
        CheckId::ColdIaObjects,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::DeleteObject),
        },
    );
    let publication = publish_ws304_savings(&[item, item]);
    assert!(publication.lines.is_empty());
    assert_eq!(publication.total_monthly_savings, 0);
}

#[test]
fn missing_rate_is_not_assessed_and_never_priced() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates {
        ia_per_gib_month: None,
        archive_per_gib_month: Some(1),
    };
    let items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(
        checked(&items, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let publication = publish_ws304_savings(&items);
    assert!(publication.lines.is_empty());
    assert_eq!(publication.total_monthly_savings, 0);
    Ok(())
}

#[test]
fn negative_stored_size_is_rejected_not_priced() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(-5)], &policy, &rates)?;
    assert_eq!(
        checked(&items, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    Ok(())
}

#[test]
fn exact_duplicate_subject_collapses_to_one_item_per_check() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let evidence = ia_object(100);
    let items = evaluate_ws304(&[evidence, evidence], &policy, &rates)?;
    assert_eq!(items.len(), 2);
    assert_eq!(checked(&items, 0)?.check, CheckId::ColdIaObjects);
    assert_eq!(
        checked(&items, 1)?.check,
        CheckId::ArchiveRetrievalBreakeven
    );
    Ok(())
}

#[test]
fn conflicting_subject_evidence_is_rejected_in_either_order() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let standard = ObjectEvidence {
        stored_gib: Some(101),
        ..ia_object(100)
    };
    let cold_ia = ia_object(100);
    assert_eq!(
        evaluate_ws304(&[standard, cold_ia], &policy, &rates),
        Err(super::consumer::EvaluationError::ConflictingEvidence { subject_id: 42 })
    );
    assert_eq!(
        evaluate_ws304(&[cold_ia, standard], &policy, &rates),
        Err(super::consumer::EvaluationError::ConflictingEvidence { subject_id: 42 })
    );
    Ok(())
}

#[test]
fn retention_lock_does_not_supply_an_authoritative_rate() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let mut locked = ia_object(100);
    locked.retention_locked = true;
    let items = evaluate_ws304(&[locked], &policy, &rates)?;
    assert_eq!(
        checked(&items, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn scalar_rate_cannot_assess_a_threshold_component() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy {
        cold_ia_threshold: 500,
        ..Ws304Policy::default_policy()
    };
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(
        checked(&items, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert!(publish_ws304_savings(&items).lines.is_empty());
    Ok(())
}

#[test]
fn publish_fails_closed_on_total_overflow() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy {
        cold_ia_threshold: 1,
        ..Ws304Policy::default_policy()
    };
    let rates = Ws304Rates::resolved(1, 1);
    let big = i128::MAX;
    let first = ObjectEvidence {
        subject_id: 1,
        ..ia_object(big)
    };
    let second = ObjectEvidence {
        subject_id: 2,
        ..ia_object(big)
    };
    let items = evaluate_ws304(&[first, second], &policy, &rates)?;
    let publication = publish_ws304_savings(&items);
    assert!(publication.lines.is_empty());
    assert_eq!(publication.total_monthly_savings, 0);
    Ok(())
}

fn bind_test_findings<'a>(
    findings: &[&'a Finding],
    resources: [&'a ResourceKey; 2],
) -> Result<Vec<FindingResourceBinding<'a>>, Box<dyn Error>> {
    let mut bindings = Vec::with_capacity(findings.len());
    for finding in findings {
        let resource = resources
            .iter()
            .find(|resource| resource.id.as_str().as_bytes() == finding.subject_key())
            .ok_or_else(|| std::io::Error::other("finding has no matching test resource"))?;
        bindings.push(FindingResourceBinding::new(finding, resource));
    }
    Ok(bindings)
}

fn ws304_view<'a>(
    log: &'a FindingLog,
    ia_key: &'a ResourceKey,
    archive_key: &'a ResourceKey,
) -> Result<(AssessmentView<'a>, ShareSafeReport<'a>), Box<dyn Error>> {
    let cold_findings: Vec<&Finding> = log
        .entries()
        .iter()
        .filter(|finding| finding.rule_id() == CheckId::ColdIaObjects.as_str().as_bytes())
        .collect();
    let archive_findings: Vec<&Finding> = log
        .entries()
        .iter()
        .filter(|finding| {
            finding.rule_id() == CheckId::ArchiveRetrievalBreakeven.as_str().as_bytes()
        })
        .collect();
    let source = row_for(CheckId::ColdIaObjects).aws_source.as_bytes();
    let archive_source = row_for(CheckId::ArchiveRetrievalBreakeven)
        .aws_source
        .as_bytes();
    let cold_coverage = [
        ResourceCoverageEvidence::new(ia_key, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(archive_key, Eligibility::Eligible, true, source),
    ];
    let archive_coverage = [
        ResourceCoverageEvidence::new(ia_key, Eligibility::Eligible, true, archive_source),
        ResourceCoverageEvidence::new(archive_key, Eligibility::Eligible, true, archive_source),
    ];

    let cold_bindings = bind_test_findings(&cold_findings, [ia_key, archive_key])?;
    let archive_bindings = bind_test_findings(&archive_findings, [ia_key, archive_key])?;
    let mut builder = ViewBuilder::new();
    for (id, findings, coverage, evidence_source, bindings) in [
        (
            "savings-cold-ia",
            &cold_findings,
            &cold_coverage,
            source,
            &cold_bindings,
        ),
        (
            "savings-archive-retrieval",
            &archive_findings,
            &archive_coverage,
            archive_source,
            &archive_bindings,
        ),
    ] {
        let source_links = [(ia_key, evidence_source), (archive_key, evidence_source)];
        builder.add_section_with_finding_resources(
            SectionInput {
                id,
                status: SectionStatus::Partial,
                findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: 2,
                    observed: 2,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms: WS304_OBSERVED_AT_MS,
            },
            bindings,
        )?;
    }
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    Ok((view, safe))
}

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Object")?,
        id: ResourceId::parse("s3-obj-42")?,
    })
}

fn archive_resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Object")?,
        id: ResourceId::parse("s3-obj-7")?,
    })
}

#[test]
fn findings_record_one_entry_per_subject_check_pair() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 7, b"123456789012")?;
    assert_eq!(log.entries().len(), 2);
    record_ws304_findings(&mut log, &items, 7, b"123456789012")?;
    assert_eq!(log.entries().len(), 2);
    Ok(())
}

#[test]
fn ws304_batch_second_record_failure_does_not_publish_first() -> Result<(), Box<dyn Error>> {
    let mut log = FindingLog::new();
    let archive_rule = CheckId::ArchiveRetrievalBreakeven.as_str().as_bytes();
    let archive_source = row_for(CheckId::ArchiveRetrievalBreakeven)
        .aws_source
        .as_bytes();
    log.record_observation(ObservationInput {
        rule_id: archive_rule,
        rule_version: WS304_RULE_VERSION,
        subject_key: b"s3-obj-42",
        evidence_source: archive_source,
        evidence_reference: EvidenceReference::from_bytes([1; 32]),
        period: 7,
        context: EvidenceContext::known(Eligibility::Eligible, b"123456789012")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    assert!(
        log.record_observation(ObservationInput {
            rule_id: archive_rule,
            rule_version: WS304_RULE_VERSION,
            subject_key: b"s3-obj-42",
            evidence_source: archive_source,
            evidence_reference: EvidenceReference::from_bytes([2; 32]),
            period: 7,
            context: EvidenceContext::unknown_scope(Eligibility::Unknown),
            coverage_class: CoverageClass::Unreadable,
            reason_code: ReasonCode::SourceUnreadable,
            observed_at_ms: 2,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Absent,
        })
        .is_err()
    );
    assert!(log.entries().is_empty());

    let items = evaluate_ws304(
        &[ia_object(100)],
        &Ws304Policy::default_policy(),
        &Ws304Rates::resolved(1, 1),
    )?;
    let error = record_ws304_findings(&mut log, &items, 7, b"123456789012")
        .expect_err("stale second WS304 observation must be rejected");
    assert!(matches!(
        error,
        super::consumer::Ws304IntakeError::Log(FactError::RevokedObservation)
    ));
    assert!(log.entries().is_empty());
    Ok(())
}

#[test]
fn ws304_batch_capacity_failure_does_not_publish_first_item() -> Result<(), Box<dyn Error>> {
    let mut log = FindingLog::new();
    let context = EvidenceContext::known(Eligibility::Eligible, b"123456789012")?;
    for index in 0..MAX_LOG_ENTRIES - 1 {
        let subject_key = format!("filler-{index}");
        log.record_observation(ObservationInput {
            rule_id: b"filler",
            rule_version: b"1",
            subject_key: subject_key.as_bytes(),
            evidence_source: b"fixture",
            evidence_reference: EvidenceReference::from_bytes([0; 32]),
            period: 1,
            context,
            coverage_class: CoverageClass::NoCoverage,
            reason_code: ReasonCode::FieldAbsent,
            observed_at_ms: 0,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Absent,
        })?;
    }
    assert_eq!(log.len(), MAX_LOG_ENTRIES - 1);
    let items = evaluate_ws304(
        &[ia_object(100)],
        &Ws304Policy::default_policy(),
        &Ws304Rates::resolved(1, 1),
    )?;
    let error = record_ws304_findings(&mut log, &items, 7, b"123456789012")
        .expect_err("second WS304 record exceeds remaining capacity");
    assert!(matches!(
        error,
        super::consumer::Ws304IntakeError::Log(FactError::LogFull { .. })
    ));
    assert_eq!(log.len(), MAX_LOG_ENTRIES - 1);
    assert!(!log.entries().iter().any(|finding| {
        finding.rule_id() == CheckId::ColdIaObjects.as_str().as_bytes()
            || finding.rule_id() == CheckId::ArchiveRetrievalBreakeven.as_str().as_bytes()
    }));
    Ok(())
}

#[test]
fn unbound_scalar_rates_do_not_create_currency_evidence() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy {
        cold_ia_threshold: 1,
        ..Ws304Policy::default_policy()
    };
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(1)], &policy, &rates)?;
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 9, b"123456789012")?;
    let unpriced_finding = log
        .entries()
        .iter()
        .find(|finding| finding.rule_id() == CheckId::ColdIaObjects.as_str().as_bytes())
        .ok_or("unknown-amount finding missing")?;
    assert_eq!(
        unpriced_finding.envelope().coverage_class(),
        CoverageClass::NoCoverage,
    );
    assert_eq!(
        unpriced_finding.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    assert_eq!(
        checked(&items, 0)?.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
    assert_eq!(
        unpriced_finding.envelope().amount_basis(),
        AmountBasis::Absent,
    );
    let ia_key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    assert_eq!(
        project_ws304_savings(&view, &safe, &items, 9)?,
        SAVINGS_CSV_HEADER
    );
    let report = project_ws304_report(&view, &safe, &items, 9)?;
    assert_eq!(report.savings_csv, SAVINGS_CSV_HEADER);
    assert_eq!(report.items.len(), items.len());
    assert_eq!(checked(&report.items, 0)?.check, CheckId::ColdIaObjects);
    assert_eq!(
        checked(&report.items, 0)?.subject_id,
        checked(&items, 0)?.subject_id
    );
    assert_eq!(
        checked(&report.items, 0)?.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
    assert_eq!(
        checked(&report.items, 0)?.classification,
        checked(&items, 0)?.classification
    );
    assert!(project_ws304_report(&view, &safe, &items, 8).is_err());
    let wrong_report = {
        let other_items = [super::consumer::Ws304Item::test_item(
            42,
            CheckId::ColdIaObjects,
            checked(&items, 0)?.classification,
        )];
        let mut other_log = FindingLog::new();
        record_ws304_findings(&mut other_log, &other_items, 9, b"123456789012")?;
        let (_, other_safe) = ws304_view(&other_log, &ia_key, &archive_key)?;
        project_ws304_report(&view, &other_safe, &items, 9).is_err()
    };
    assert!(wrong_report);
    let wrong_ia_key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Object")?,
        id: ResourceId::parse("s3-obj-43")?,
    };
    assert!(ws304_view(&log, &wrong_ia_key, &archive_key).is_err());
    let wrong_subject = [super::consumer::Ws304Item::test_item(
        43,
        CheckId::ColdIaObjects,
        checked(&items, 0)?.classification,
    )];
    assert!(project_ws304_report(&view, &safe, &wrong_subject, 9).is_err());
    let duplicate_items = [checked(&items, 0)?.clone(), checked(&items, 0)?.clone()];
    assert!(project_ws304_report(&view, &safe, &duplicate_items, 9).is_err());
    Ok(())
}

#[test]
fn unbound_rates_never_project_candidate_savings() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(100), archive_object(500, 120)], &policy, &rates)?;
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 7, b"123456789012")?;
    let key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &key, &archive_key)?;
    let csv = project_ws304_savings(&view, &safe, &items, 7)?;
    let body = csv
        .strip_prefix(SAVINGS_CSV_HEADER)
        .ok_or("header missing")?;
    assert_eq!(body.matches('\r').count(), 0);
    assert!(!csv.contains("1.00"));
    assert!(!csv.contains("3.80"));
    Ok(())
}

#[test]
fn unpriced_items_project_no_rows() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates {
        ia_per_gib_month: None,
        archive_per_gib_month: None,
    };
    let items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 7, b"123456789012")?;
    let key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &key, &archive_key)?;
    let csv = project_ws304_savings(&view, &safe, &items, 7)?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn no_quote_evidence_rejects_caller_supplied_priced_item() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let unknown = ObjectEvidence {
        last_accessed_days_ago: None,
        ..ia_object(100)
    };
    let unknown_items = evaluate_ws304(&[unknown], &policy, &rates)?;
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &unknown_items, 8, b"123456789012")?;
    let ia_key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    let fabricated = [super::consumer::Ws304Item::test_item(
        42,
        CheckId::ColdIaObjects,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::DeleteObject),
        },
    )];
    assert!(project_ws304_savings(&view, &safe, &fabricated, 8).is_err());
    Ok(())
}

#[test]
fn no_catalog_quote_cannot_be_promoted_and_remains_unpriced() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy {
        cold_ia_threshold: 500,
        ..Ws304Policy::default_policy()
    };
    let rates = Ws304Rates::resolved(1, 1);
    let ia_key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let mut log = FindingLog::new();

    let accepted = evaluate_ws304(&[ia_object(600)], &policy, &rates)?;
    assert_eq!(
        checked(&accepted, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        checked(&accepted, 0)?.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
    let archive = evaluate_ws304(&[archive_object(500, 120)], &policy, &rates)?;
    assert_eq!(
        checked(&archive, 1)?.check,
        CheckId::ArchiveRetrievalBreakeven
    );
    assert_eq!(
        checked(&archive, 1)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        checked(&archive, 1)?.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
    assert_eq!(publish_ws304_savings(&accepted), Default::default());
    assert_eq!(publish_ws304_savings(&archive), Default::default());
    record_ws304_findings(&mut log, &accepted, 7, b"123456789012")?;
    record_ws304_findings(&mut log, &archive, 7, b"123456789012")?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    assert_eq!(
        project_ws304_savings(&view, &safe, &accepted, 7)?,
        SAVINGS_CSV_HEADER
    );
    assert_eq!(
        project_ws304_savings(&view, &safe, &archive, 7)?,
        SAVINGS_CSV_HEADER
    );
    let ia_report = project_ws304_report(&view, &safe, &accepted, 7)?;
    let ia_evidence = ia_report
        .items
        .iter()
        .find(|item| item.check == CheckId::ColdIaObjects)
        .ok_or("cold IA report evidence missing")?;
    assert_eq!(
        ia_evidence.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
    let archive_report = project_ws304_report(&view, &safe, &archive, 7)?;
    let archive_evidence = archive_report
        .items
        .iter()
        .find(|item| item.check == CheckId::ArchiveRetrievalBreakeven)
        .ok_or("archive report evidence missing")?;
    assert_eq!(
        archive_evidence.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
    drop((view, safe));

    let below = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(
        checked(&below, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    record_ws304_findings(&mut log, &below, 8, b"123456789012")?;
    let recorded = log
        .entries()
        .iter()
        .find(|finding| {
            finding.rule_id() == CheckId::ColdIaObjects.as_str().as_bytes() && finding.period() == 8
        })
        .ok_or("unpriced-candidate finding missing")?;
    assert_eq!(
        recorded.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(recorded.envelope().reason_code(), ReasonCode::FieldAbsent);
    assert_eq!(recorded.envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(
        recorded.envelope().next_action(),
        NextAction::CollectMissing
    );
    assert!(matches!(
        Envelope::new(
            recorded.envelope().context(),
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            WS304_OBSERVED_AT_MS,
            1000,
            AmountBasis::Gross {
                usd_micros: 1_000_000
            },
        ),
        Err(FactError::EnvelopeInconsistent { .. })
    ));

    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    let public = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == CheckId::ColdIaObjects.as_str().as_bytes()
                && finding.finding().period() == 8
        })
        .ok_or("public unknown finding missing")?;
    assert_eq!(public.next_action(), NextAction::CollectMissing);
    let forged = [super::consumer::Ws304Item::test_item(
        42,
        CheckId::ColdIaObjects,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::DeleteObject),
        },
    )];
    assert!(project_ws304_savings(&view, &safe, &forged, 8).is_err());
    drop((view, safe));

    let recovered = evaluate_ws304(&[ia_object(600)], &policy, &rates)?;
    assert_eq!(
        checked(&recovered, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(publish_ws304_savings(&recovered), Default::default());
    record_ws304_findings(&mut log, &recovered, 9, b"123456789012")?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    let csv = project_ws304_savings(&view, &safe, &recovered, 9)?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn untyped_gross_observation_cannot_be_promoted() -> Result<(), Box<dyn Error>> {
    let mut log = FindingLog::new();
    log.record_observation(ObservationInput {
        rule_id: CheckId::ColdIaObjects.as_str().as_bytes(),
        rule_version: WS304_RULE_VERSION,
        subject_key: b"s3-obj-42",
        evidence_source: row_for(CheckId::ColdIaObjects).aws_source.as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([41; 32]),
        period: 8,
        context: EvidenceContext::known(Eligibility::Eligible, b"123456789012")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: WS304_OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 1_000_000,
        },
    })?;
    assert_eq!(
        log.entries()[0].envelope().coverage_class(),
        CoverageClass::Fresh
    );
    let forged = [super::consumer::Ws304Item::test_item(
        42,
        CheckId::ColdIaObjects,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::DeleteObject),
        },
    )];
    let ia_key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    assert!(project_ws304_savings(&view, &safe, &forged, 8).is_err());
    Ok(())
}

#[test]
fn duplicate_records_collapse_but_conflicts_fail_in_either_order() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let ia = ia_object(100);
    let duplicate_items = evaluate_ws304(&[ia, ia], &policy, &rates)?;
    assert_eq!(duplicate_items.len(), 2);
    for check in [CheckId::ColdIaObjects, CheckId::ArchiveRetrievalBreakeven] {
        assert_eq!(
            duplicate_items
                .iter()
                .filter(|item| item.subject_id == ia.subject_id && item.check == check)
                .count(),
            1,
            "duplicate observations must yield exactly one result per check and subject"
        );
    }
    assert!(publish_ws304_savings(&duplicate_items).lines.is_empty());
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &duplicate_items, 7, b"123456789012")?;
    assert_eq!(log.entries().len(), 2);
    let ia_key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    assert_eq!(
        project_ws304_savings(&view, &safe, &duplicate_items, 7)?,
        SAVINGS_CSV_HEADER
    );
    drop((view, safe));

    let stale = ObjectEvidence {
        storage_class: StorageClass::Standard,
        ..ia
    };
    let ia_first = evaluate_ws304(&[ia, stale], &policy, &rates);
    let stale_first = evaluate_ws304(&[stale, ia], &policy, &rates);
    let expected = Err(super::consumer::EvaluationError::ConflictingEvidence { subject_id: 42 });
    assert_eq!(ia_first, expected);
    assert_eq!(stale_first, expected);
    Ok(())
}

#[test]
fn conflicting_batch_after_valid_batch_publishes_no_partial_result() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let accepted = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(accepted.len(), 2);
    assert_eq!(
        checked(&accepted, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(publish_ws304_savings(&accepted), Default::default());
    assert_eq!(checked(&accepted, 0)?.subject_id, 42);
    assert_eq!(checked(&accepted, 0)?.check, CheckId::ColdIaObjects);
    assert_eq!(
        checked(&accepted, 0)?.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );

    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &accepted, 7, b"123456789012")?;
    assert_eq!(log.entries().len(), 2);
    for check in [CheckId::ColdIaObjects, CheckId::ArchiveRetrievalBreakeven] {
        assert_eq!(
            log.entries()
                .iter()
                .filter(|finding| {
                    finding.subject_key() == b"s3-obj-42"
                        && finding.rule_id() == check.as_str().as_bytes()
                })
                .count(),
            1,
            "the accepted batch records exactly one finding per check and subject"
        );
    }
    let ia_key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    assert_eq!(
        project_ws304_savings(&view, &safe, &accepted, 7)?,
        SAVINGS_CSV_HEADER
    );
    drop((view, safe));

    let standard = ObjectEvidence {
        storage_class: StorageClass::Standard,
        ..ia_object(100)
    };
    assert_eq!(
        evaluate_ws304(&[ia_object(100), standard], &policy, &rates),
        Err(super::consumer::EvaluationError::ConflictingEvidence { subject_id: 42 })
    );
    assert_eq!(
        publish_ws304_savings(&accepted),
        Default::default(),
        "the preceding valid but unpriced result must not become savings on rejection"
    );
    assert_eq!(
        log.entries().len(),
        2,
        "a rejected batch cannot append partial findings"
    );
    let recovered = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(recovered.len(), 2);
    record_ws304_findings(&mut log, &recovered, 8, b"123456789012")?;
    assert_eq!(log.entries().len(), 4);
    assert_eq!(publish_ws304_savings(&recovered), Default::default());
    Ok(())
}

#[test]
fn archive_report_rejects_stale_findings_then_projects_recovery() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let accepted = evaluate_ws304(&[archive_object(500, 120)], &policy, &rates)?;
    assert_eq!(
        checked(&accepted, 1)?.check,
        CheckId::ArchiveRetrievalBreakeven
    );
    assert_eq!(
        checked(&accepted, 1)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(publish_ws304_savings(&accepted), Default::default());

    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &accepted, 7, b"123456789012")?;
    let ia_key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    let accepted_report = project_ws304_report(&view, &safe, &accepted, 7)?;
    assert_eq!(accepted_report.savings_csv, SAVINGS_CSV_HEADER);
    assert_eq!(
        checked(&accepted_report.items, 1)?.check,
        CheckId::ArchiveRetrievalBreakeven
    );
    assert_eq!(
        checked(&accepted_report.items, 1)?.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );

    let conflicting = ObjectEvidence {
        storage_class: StorageClass::Standard,
        ..archive_object(500, 120)
    };
    let rejected = evaluate_ws304(&[archive_object(500, 120), conflicting], &policy, &rates);
    assert_eq!(
        rejected,
        Err(super::consumer::EvaluationError::ConflictingEvidence { subject_id: 7 })
    );
    assert!(
        rejected.is_err(),
        "a rejected batch has no reportable items"
    );
    assert_eq!(publish_ws304_savings(&accepted), Default::default());
    assert_eq!(log.entries().len(), 2);
    assert!(
        project_ws304_report(&view, &safe, &accepted, 8).is_err(),
        "items from before the rejected archive batch cannot be projected for its period"
    );
    drop((view, safe));

    let recovered = evaluate_ws304(&[archive_object(500, 120)], &policy, &rates)?;
    assert_eq!(
        checked(&recovered, 1)?.check,
        CheckId::ArchiveRetrievalBreakeven
    );
    assert_eq!(
        checked(&recovered, 1)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    record_ws304_findings(&mut log, &recovered, 8, b"123456789012")?;
    assert_eq!(log.entries().len(), 4);
    assert_eq!(publish_ws304_savings(&recovered), Default::default());
    let (recovered_view, recovered_safe) = ws304_view(&log, &ia_key, &archive_key)?;
    let recovered_report = project_ws304_report(&recovered_view, &recovered_safe, &recovered, 8)?;
    assert_eq!(recovered_report.savings_csv, SAVINGS_CSV_HEADER);
    assert_eq!(recovered_report.items.len(), 2);
    assert_eq!(
        checked(&recovered_report.items, 1)?.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
    Ok(())
}

#[test]
fn rejected_current_observation_cannot_reuse_prior_savings() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let accepted = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    let missing = ObjectEvidence {
        last_accessed_days_ago: None,
        ..ia_object(100)
    };
    let rejected = evaluate_ws304(&[missing], &policy, &rates)?;
    assert_eq!(checked(&rejected, 0)?.check, CheckId::ColdIaObjects);
    assert_eq!(
        checked(&rejected, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(publish_ws304_savings(&rejected), Default::default());
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &accepted, 7, b"123456789012")?;
    record_ws304_findings(&mut log, &rejected, 8, b"123456789012")?;
    assert_eq!(log.entries().len(), 4);
    let current_unknown = log
        .entries()
        .iter()
        .find(|finding| {
            finding.rule_id() == CheckId::ColdIaObjects.as_str().as_bytes() && finding.period() == 8
        })
        .ok_or("current unknown finding missing after accepted observation")?;
    assert_eq!(
        current_unknown.envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(publish_ws304_savings(&rejected), Default::default());
    let key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &key, &archive_key)?;
    let csv = project_ws304_savings(&view, &safe, &rejected, 8)?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    let recovered = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(
        checked(&recovered, 0)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(publish_ws304_savings(&recovered), Default::default());
    assert!(project_ws304_savings(&view, &safe, &recovered, 8).is_err());
    drop((view, safe));
    record_ws304_findings(&mut log, &recovered, 9, b"123456789012")?;
    let (view, safe) = ws304_view(&log, &key, &archive_key)?;
    let csv = project_ws304_savings(&view, &safe, &recovered, 9)?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(304_2026),
        ..ProptestConfig::default()
    })]

    #[test]
    fn legacy_rates_never_price_cold_ia(gib in 0i128..10_000, rate in -10i128..10) {
        let policy = Ws304Policy::default_policy();
        let rates = Ws304Rates::resolved(rate, rate);
        let items = evaluate_ws304(&[ia_object(gib)], &policy, &rates)?;
        prop_assert_eq!(checked(&items, 0)?.check, CheckId::ColdIaObjects);
        prop_assert_eq!(checked(&items, 0)?.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingRate));
        prop_assert_eq!(checked(&items, 0)?.pricing_evidence(),
            PricingEvidenceStatus::Unavailable(
                PricingUnavailableReason::NoAuthoritativeCatalogQuote));
        prop_assert!(publish_ws304_savings(&items).lines.is_empty());
    }

    #[test]
    fn legacy_rates_never_price_archive(gib in 0i128..10_000, retrieval in 0i128..10_000, rate in -10i128..10) {
        let policy = Ws304Policy::default_policy();
        let rates = Ws304Rates::resolved(rate, rate);
        let items = evaluate_ws304(&[archive_object(gib, retrieval)], &policy, &rates)?;
        prop_assert_eq!(checked(&items, 1)?.check, CheckId::ArchiveRetrievalBreakeven);
        prop_assert_eq!(checked(&items, 1)?.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingRate));
        prop_assert_eq!(checked(&items, 1)?.pricing_evidence(),
            PricingEvidenceStatus::Unavailable(
                PricingUnavailableReason::NoAuthoritativeCatalogQuote));
        prop_assert!(publish_ws304_savings(&items).lines.is_empty());
    }

    #[test]
    fn extreme_policy_inputs_match_independent_gates_and_never_publish_savings(
        quantity_index in 0u8..5,
        access_index in 0u8..5,
        retrieval_index in 0u8..5,
        threshold_index in 0u8..5,
        lookback_index in 0u8..5,
        rate_index in 0u8..5,
    ) {
        const EXTREMES: [i128; 5] = [i128::MIN, -1, 0, 1, i128::MAX];
        let quantity = *checked(&EXTREMES, usize::from(quantity_index))?;
        let access = *checked(&EXTREMES, usize::from(access_index))?;
        let retrieval = *checked(&EXTREMES, usize::from(retrieval_index))?;
        let threshold = *checked(&EXTREMES, usize::from(threshold_index))?;
        let lookback = *checked(&EXTREMES, usize::from(lookback_index))?;
        let rate = *checked(&EXTREMES, usize::from(rate_index))?;
        let policy = Ws304Policy {
            cold_ia_threshold: threshold,
            archive_break_even_threshold: threshold,
            cold_ia_lookback_days: lookback,
            archive_lookback_days: lookback,
        };
        let rates = Ws304Rates::resolved(rate, rate);
        let ia = ObjectEvidence {
            stored_gib: Some(quantity),
            last_accessed_days_ago: Some(access),
            ..ia_object(quantity)
        };
        let archive = ObjectEvidence {
            stored_gib: Some(quantity),
            last_accessed_days_ago: Some(access),
            retrieval_cost_month: Some(retrieval),
            ..archive_object(quantity, retrieval)
        };
        let items = evaluate_ws304(&[ia, archive], &policy, &rates)?;
        prop_assert_eq!(items.len(), 4);
        prop_assert_eq!(checked(&items, 0)?.check, CheckId::ColdIaObjects);
        prop_assert_eq!(checked(&items, 1)?.check, CheckId::ArchiveRetrievalBreakeven);
        prop_assert_eq!(checked(&items, 2)?.check, CheckId::ColdIaObjects);
        prop_assert_eq!(checked(&items, 3)?.check, CheckId::ArchiveRetrievalBreakeven);
        for (index, item) in items.iter().enumerate() {
            let (expected_check, expected_subject, class, days, gate, lookback) = match index {
                0 => (CheckId::ColdIaObjects, 42, StorageClass::StandardIa, access, threshold, lookback),
                1 => (CheckId::ArchiveRetrievalBreakeven, 42, StorageClass::StandardIa, access, threshold, lookback),
                2 => (CheckId::ColdIaObjects, 7, StorageClass::DeepArchive, access, threshold, lookback),
                _ => (CheckId::ArchiveRetrievalBreakeven, 7, StorageClass::DeepArchive, access, threshold, lookback),
            };
            prop_assert_eq!(item.check, expected_check);
            prop_assert_eq!(item.subject_id, expected_subject);
            let eligible = match expected_check {
                CheckId::ColdIaObjects => matches!(class, StorageClass::StandardIa | StorageClass::OneZoneIa),
                CheckId::ArchiveRetrievalBreakeven => matches!(class, StorageClass::GlacierFlexibleRetrieval | StorageClass::DeepArchive),
            };
            let expected_classification = if !eligible {
                Classification::NotEligible
            } else if days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if lookback <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if days < lookback {
                Classification::NotEligible
            } else if quantity < 0 || (matches!(expected_check, CheckId::ArchiveRetrievalBreakeven) && retrieval < 0) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if gate < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else {
                Classification::NotAssessed(NotAssessedReason::MissingRate)
            };
            prop_assert_eq!(item.classification(), expected_classification);
            let expected_pricing = if expected_classification ==
                Classification::NotAssessed(NotAssessedReason::MissingRate) {
                PricingEvidenceStatus::Unavailable(
                    PricingUnavailableReason::NoAuthoritativeCatalogQuote)
            } else {
                PricingEvidenceStatus::NotRequired
            };
            prop_assert_eq!(item.pricing_evidence(), expected_pricing);
        }
        let publication = publish_ws304_savings(&items);
        prop_assert!(publication.lines.is_empty());
        prop_assert_eq!(publication.total_monthly_savings, 0);
    }
}
