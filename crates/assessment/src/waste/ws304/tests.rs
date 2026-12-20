//! ws304 consumer tests: valid → rejected → recovered over the shared
//! FindingLog intake and the existing savings CSV projection.

use super::consumer::{
    WS304_OBSERVED_AT_MS, WS304_RULE_VERSION, project_ws304_savings, record_ws304_findings,
};
use super::{
    CheckId, Classification, NotAssessedReason, ObjectEvidence, PricingEvidenceStatus,
    PricingUnavailableReason, Remediation, ResourceKind, StorageClass, Ws304Policy, Ws304Rates,
    evaluate_ws304, publish_ws304_savings, row_for,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingDisposition, FindingLog, NextAction, ObservationInput, ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use crate::report::csv::savings::SAVINGS_CSV_HEADER;
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use std::error::Error;

/// Builds a proven evidence fixture: an object in one storage class with
/// proven quantities.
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

#[test]
fn priced_cold_ia_meets_threshold() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].check, CheckId::ColdIaObjects);
    assert_eq!(
        items[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        items[0].pricing_evidence(),
        PricingEvidenceStatus::Unavailable(
            PricingUnavailableReason::NoAuthoritativeCatalogQuote
        )
    );
    assert_eq!(
        items[0].classification,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::DeleteObject)
        }
    );
    assert_eq!(items[1].check, CheckId::ArchiveRetrievalBreakeven);
    assert_eq!(items[1].classification, Classification::NotEligible);
    Ok(())
}

#[test]
fn archive_break_even_prices_storage_minus_retrieval() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[archive_object(500, 120)], &policy, &rates)?;
    assert_eq!(items[0].check, CheckId::ColdIaObjects);
    assert_eq!(items[0].classification(), Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert_eq!(items[1].check, CheckId::ArchiveRetrievalBreakeven);
    assert_eq!(
        items[1].classification,
        Classification::Priced {
            monthly_savings: 380,
            remediation: Some(Remediation::RestoreAndDelete)
        }
    );
    assert_eq!(items[1].subject_id, 7);
    Ok(())
}

#[test]
fn exact_and_adjacent_thresholds_are_isolated_per_check() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let ia = evaluate_ws304(
        &[
            ia_object(9),
            ObjectEvidence {
                subject_id: 43,
                ..ia_object(10)
            },
            ObjectEvidence {
                subject_id: 44,
                ..ia_object(11)
            },
        ],
        &policy,
        &rates,
    )?;
    assert_eq!(
        ia[0].classification,
        Classification::BelowThreshold { monthly_cost: 9 }
    );
    assert_eq!(
        ia[2].classification,
        Classification::Priced {
            monthly_savings: 10,
            remediation: Some(Remediation::DeleteObject)
        }
    );
    assert_eq!(
        ia[4].classification,
        Classification::Priced {
            monthly_savings: 11,
            remediation: Some(Remediation::DeleteObject)
        }
    );

    let archive_at = ObjectEvidence {
        subject_id: 51,
        ..archive_object(100, 99)
    };
    let archive_below = ObjectEvidence {
        subject_id: 52,
        ..archive_object(100, 100)
    };
    let archive_above = ObjectEvidence {
        subject_id: 53,
        ..archive_object(100, 98)
    };
    let archive = evaluate_ws304(&[archive_at, archive_below, archive_above], &policy, &rates)?;
    assert_eq!(
        archive[1].classification,
        Classification::Priced {
            monthly_savings: 1,
            remediation: Some(Remediation::RestoreAndDelete)
        }
    );
    assert_eq!(
        archive[3].classification,
        Classification::BelowThreshold { monthly_cost: 0 }
    );
    assert_eq!(
        archive[5].classification,
        Classification::Priced {
            monthly_savings: 2,
            remediation: Some(Remediation::RestoreAndDelete)
        }
    );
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
        items[0].classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(
        items[3].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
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
        items[0].classification,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::DeleteObject)
        }
    );
    assert_eq!(items[2].classification, Classification::NotEligible);
    assert_eq!(items[4].classification, Classification::NotEligible);
    Ok(())
}

#[test]
fn locked_archive_prices_without_cleanup_guidance() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let locked = ObjectEvidence {
        retention_locked: true,
        ..archive_object(500, 120)
    };
    let items = evaluate_ws304(&[locked], &policy, &rates)?;
    assert_eq!(
        items[1].classification,
        Classification::Priced {
            monthly_savings: 380,
            remediation: None
        }
    );
    assert_eq!(items[1].subject_id, 7);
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
    assert_eq!(publication.lines.len(), 1);
    assert_eq!(publication.total_monthly_savings, 100);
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
        items[0].classification,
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
        items[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    Ok(())
}

#[test]
fn duplicate_subject_collapses_to_one_item_per_check() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(100), ia_object(40)], &policy, &rates)?;
    assert_eq!(items.len(), 2);
    assert_eq!(
        items[0].classification,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::DeleteObject)
        }
    );
    Ok(())
}

#[test]
fn retention_lock_suppresses_guidance_but_keeps_price() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let mut locked = ia_object(100);
    locked.retention_locked = true;
    let items = evaluate_ws304(&[locked], &policy, &rates)?;
    assert_eq!(
        items[0].classification,
        Classification::Priced {
            monthly_savings: 100,
            remediation: None
        }
    );
    Ok(())
}

#[test]
fn below_threshold_carries_the_component_without_a_claim() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy {
        cold_ia_threshold: 500,
        ..Ws304Policy::default_policy()
    };
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(
        items[0].classification,
        Classification::BelowThreshold { monthly_cost: 100 }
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

/// View binding each ws304 finding to its matching S3 object and source link,
/// then projected through cost-consented redaction.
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

    let mut builder = ViewBuilder::new();
    for (id, findings, coverage, evidence_source) in [
        ("savings-cold-ia", &cold_findings, &cold_coverage, source),
        (
            "savings-archive-retrieval",
            &archive_findings,
            &archive_coverage,
            archive_source,
        ),
    ] {
        let source_links = [(ia_key, evidence_source), (archive_key, evidence_source)];
        builder.add_section(SectionInput {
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
        })?;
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
    // Recording again at the same period is a duplicate, never a second claim.
    record_ws304_findings(&mut log, &items, 7, b"123456789012")?;
    assert_eq!(log.entries().len(), 2);
    Ok(())
}

#[test]
fn hundredths_convert_to_micros_and_decimal_dollars() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy {
        cold_ia_threshold: 1,
        ..Ws304Policy::default_policy()
    };
    let rates = Ws304Rates::resolved(1, 1);
    let items = evaluate_ws304(&[ia_object(1)], &policy, &rates)?;
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 9, b"123456789012")?;
    let priced_finding = log
        .entries()
        .iter()
        .find(|finding| finding.rule_id() == CheckId::ColdIaObjects.as_str().as_bytes())
        .ok_or("priced finding missing")?;
    assert_eq!(
        priced_finding.envelope().amount_basis(),
        crate::evidence::fact::AmountBasis::Gross { usd_micros: 10_000 },
    );
    let ia_key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    let csv = project_ws304_savings(&view, &safe, &items, 9)?;
    assert!(csv.contains("0.01"));
    Ok(())
}

#[test]
fn savings_projection_binds_priced_findings_only() -> Result<(), Box<dyn Error>> {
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
    assert_eq!(body.matches('\r').count(), 2);
    assert!(csv.contains("1.00"));
    assert!(csv.contains("3.80"));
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
fn absent_basis_rejects_caller_supplied_priced_item() -> Result<(), Box<dyn Error>> {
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
fn below_threshold_cannot_be_promoted_and_actual_recovery_projects() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy {
        cold_ia_threshold: 500,
        ..Ws304Policy::default_policy()
    };
    let rates = Ws304Rates::resolved(1, 1);
    let ia_key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let mut log = FindingLog::new();

    let accepted = evaluate_ws304(&[ia_object(600)], &policy, &rates)?;
    record_ws304_findings(&mut log, &accepted, 7, b"123456789012")?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    assert!(project_ws304_savings(&view, &safe, &accepted, 7)?.contains("6.00"));
    drop((view, safe));

    let below = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(
        below[0].classification,
        Classification::BelowThreshold { monthly_cost: 100 }
    );
    record_ws304_findings(&mut log, &below, 8, b"123456789012")?;
    let recorded = log
        .entries()
        .iter()
        .find(|finding| {
            finding.rule_id() == CheckId::ColdIaObjects.as_str().as_bytes()
                && finding.period() == 8
        })
        .ok_or("below-threshold finding missing")?;
    assert_eq!(recorded.envelope().disposition(), FindingDisposition::BelowThreshold);
    assert_eq!(recorded.envelope().coverage_class(), CoverageClass::Fresh);
    assert_eq!(recorded.envelope().reason_code(), ReasonCode::None);
    assert_eq!(recorded.envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(recorded.envelope().next_action(), NextAction::ReviewEligibility);
    assert!(matches!(
        Envelope::new_with_disposition(
            recorded.envelope().context(),
            CoverageClass::Fresh,
            ReasonCode::None,
            WS304_OBSERVED_AT_MS,
            1000,
            AmountBasis::Gross { usd_micros: 1_000_000 },
            FindingDisposition::BelowThreshold,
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
        .ok_or("public below-threshold finding missing")?;
    assert_eq!(public.next_action(), NextAction::ReviewEligibility);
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
        recovered[0].classification,
        Classification::Priced {
            monthly_savings: 600,
            remediation: Some(Remediation::DeleteObject)
        }
    );
    record_ws304_findings(&mut log, &recovered, 9, b"123456789012")?;
    let (view, safe) = ws304_view(&log, &ia_key, &archive_key)?;
    let csv = project_ws304_savings(&view, &safe, &recovered, 9)?;
    assert!(csv.contains("6.00"));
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
        amount_basis: AmountBasis::Gross { usd_micros: 1_000_000 },
    })?;
    assert_eq!(
        log.entries()[0].envelope().disposition(),
        FindingDisposition::Unspecified
    );
    let forged = [super::consumer::Ws304Item::test_item(
        42,
        CheckId::ColdIaObjects,
        Classification::Priced {
            monthly_savings: 100,
            remediation: Some(Remediation::DeleteObject),
        },
    )];
    let (view, safe) = ws304_view(&log, &resource_key()?, &archive_resource_key()?)?;
    assert!(project_ws304_savings(&view, &safe, &forged, 8).is_err());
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
    assert_eq!(rejected[0].check, CheckId::ColdIaObjects);
    assert_eq!(
        rejected[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(publish_ws304_savings(&rejected), Default::default());
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &accepted, 7, b"123456789012")?;
    record_ws304_findings(&mut log, &rejected, 8, b"123456789012")?;
    let key = resource_key()?;
    let archive_key = archive_resource_key()?;
    let (view, safe) = ws304_view(&log, &key, &archive_key)?;
    let csv = project_ws304_savings(&view, &safe, &rejected, 8)?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    let recovered = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert!(project_ws304_savings(&view, &safe, &recovered, 8).is_err());
    drop((view, safe));
    record_ws304_findings(&mut log, &recovered, 9, b"123456789012")?;
    let (view, safe) = ws304_view(&log, &key, &archive_key)?;
    let csv = project_ws304_savings(&view, &safe, &recovered, 9)?;
    assert!(csv.contains("1.00"));
    Ok(())
}

proptest! {
    #[test]
    fn priced_components_always_meet_the_threshold(gib in 1i128..10_000, rate in 1i128..10) {
        let policy = Ws304Policy::default_policy();
        let rates = Ws304Rates::resolved(rate, rate);
        let items = evaluate_ws304(&[ia_object(gib)], &policy, &rates)?;
        let Classification::Priced { monthly_savings, remediation } = items[0].classification()
        else {
            prop_assert!(matches!(items[0].classification, Classification::BelowThreshold { .. }), "expected below-threshold classification");
            return Ok(());
        };
        prop_assert_eq!(monthly_savings, gib * rate);
        prop_assert!(monthly_savings >= policy.cold_ia_threshold);
        prop_assert!(remediation.is_some());
    }

    #[test]
    fn archive_delta_never_prices_a_loss(gib in 1i128..10_000, retrieval in 0i128..10_000) {
        let policy = Ws304Policy::default_policy();
        let rates = Ws304Rates::resolved(1, 1);
        let items = evaluate_ws304(&[archive_object(gib, retrieval)], &policy, &rates)?;
        let archive = items
            .iter()
            .find(|item| {
                item.check == CheckId::ArchiveRetrievalBreakeven && item.subject_id == 7
            })
            .ok_or_else(|| TestCaseError::fail("archive result missing"))?;
        if let Classification::Priced { monthly_savings, .. } = archive.classification() {
            prop_assert_eq!(monthly_savings, gib - retrieval);
            prop_assert!(monthly_savings > 0);
        } else {
            prop_assert!(
                matches!(
                    archive.classification,
                    Classification::BelowThreshold { .. } | Classification::NotAssessed(_)
                ),
                "expected below-threshold or not-assessed classification"
            );
        }
    }
}
