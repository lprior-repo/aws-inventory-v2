//! Public-consumer regressions for the two deployed Backup waste checks.
//!
//! These fixtures exercise the library boundary rather than the private
//! classifier module. Both findings are configuration hygiene: the public
//! result must retain its evidence projection and an explicit unpriced reason,
//! never a synthetic savings amount.

use inventory_assessment::waste::wbackup03::{
    AMI_CHAIN_SOURCE, CheckId, CheckResult, DUPLICATE_SCHEDULE_COUNT,
    DUPLICATE_SCHEDULE_LOOKBACK_DAYS, Disposition, EconomicEffect, EvidenceSummary, FindingClass,
    FindingReason, MissingField, NoEconomicClaimReason, NoFindingReason, NotAssessedReason,
    Observed, PLAN_SCHEDULE_SOURCE, PredicateObserved, ProtectionState, Remediation, ResourceKind,
    STALE_AMI_AGE_DAYS, Wbackup03Evidence, evaluate_pack, evaluate_wbackup03,
};

const WINDOW_END: i64 = 19_404;

fn ami(day: i64) -> Wbackup03Evidence {
    Wbackup03Evidence {
        kind: ResourceKind::AmiBackingChain,
        subject_id: "arn:aws:ec2:us-east-1:111122223333:image/ami-public-stale".to_string(),
        window_start_epoch_day: Observed::Known(WINDOW_END - STALE_AMI_AGE_DAYS),
        window_end_epoch_day: Observed::Known(WINDOW_END),
        newest_snapshot_epoch_day: Observed::Known(day),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        entries_complete: Observed::Known(false),
        schedules_complete: Observed::Known(false),
        schedule_value: Observed::Known(false),
        occurrence_count: Observed::Missing,
        protection: Observed::Known(ProtectionState::Unprotected),
    }
}

fn plan(occurrence_count: i64) -> Wbackup03Evidence {
    Wbackup03Evidence {
        kind: ResourceKind::BackupPlan,
        subject_id: "arn:aws:backup:us-east-1:111122223333:backup-plan:dup-public".to_string(),
        window_start_epoch_day: Observed::Known(WINDOW_END - DUPLICATE_SCHEDULE_LOOKBACK_DAYS),
        window_end_epoch_day: Observed::Known(WINDOW_END),
        newest_snapshot_epoch_day: Observed::Missing,
        chain_complete: Observed::Known(false),
        chain_nonempty: Observed::Known(false),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(occurrence_count),
        protection: Observed::Known(ProtectionState::Unprotected),
    }
}

fn assert_unknown_without_projection(
    result: &CheckResult,
    id: CheckId,
    subject_id: &str,
    reason: NotAssessedReason,
) {
    assert_eq!(result.id, id);
    assert_eq!(result.disposition, Disposition::NotAssessed(reason));
    assert_eq!(
        result.evidence,
        EvidenceSummary {
            subject_id: subject_id.to_string(),
            newest_snapshot_present: false,
            newest_age_days: None,
            occurrence_count: None,
        }
    );
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert_eq!(result.remediation, None);
}

#[test]
fn stale_ami_exact_threshold_either_side() {
    let valid_ev = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    let valid = CheckResult {
        id: CheckId::StaleAmiBackingChain,
        disposition: Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::StaleAmiBackingChain,
        },
        evidence: EvidenceSummary {
            subject_id: valid_ev.subject_id.clone(),
            newest_snapshot_present: true,
            newest_age_days: Some(STALE_AMI_AGE_DAYS),
            occurrence_count: None,
        },
        economic_effect: EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote,
        ),
        remediation: Some(Remediation::OwnerReviewStaleAmiChain),
    };

    // Valid, then the same accepted subject through the consuming pack boundary.
    assert_eq!(evaluate_wbackup03(&valid_ev), valid);
    assert_eq!(
        evaluate_pack(&[valid_ev.clone(), valid_ev.clone()]),
        vec![valid.clone()]
    );

    // A missing required dependency is unknown and publishes no stale projection.
    let mut missing = valid_ev.clone();
    missing.chain_complete = Observed::Missing;
    assert_unknown_without_projection(
        &evaluate_wbackup03(&missing),
        CheckId::StaleAmiBackingChain,
        &missing.subject_id,
        NotAssessedReason::MissingEvidence(MissingField::ChainCompleteness),
    );

    // An incomplete chain scope is also not a finding or a savings claim.
    let mut incomplete = valid_ev.clone();
    incomplete.chain_complete = Observed::Known(false);
    let incomplete_result = evaluate_wbackup03(&incomplete);
    assert_eq!(
        incomplete_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: AMI_CHAIN_SOURCE,
            window_end_epoch_day: WINDOW_END,
        })
    );
    assert_eq!(
        incomplete_result.evidence,
        EvidenceSummary {
            subject_id: incomplete.subject_id.clone(),
            newest_snapshot_present: false,
            newest_age_days: None,
            occurrence_count: None,
        }
    );
    assert_eq!(
        incomplete_result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert_eq!(incomplete_result.remediation, None);

    // The active below-threshold counterexample is a no-match, not a stale hit.
    let mut below_ev = ami(WINDOW_END - STALE_AMI_AGE_DAYS + 1);
    below_ev.subject_id.push_str("-below");
    let below = evaluate_wbackup03(&below_ev);
    assert_eq!(
        below,
        CheckResult {
            id: CheckId::StaleAmiBackingChain,
            disposition: Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::NewestAgeDays(89),
                threshold_or_counterexample: PredicateObserved::AgeThresholdDays(90),
            }),
            evidence: EvidenceSummary {
                subject_id: below_ev.subject_id.clone(),
                newest_snapshot_present: true,
                newest_age_days: Some(89),
                occurrence_count: None,
            },
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoVerifiedOpportunity,
            ),
            remediation: None,
        }
    );

    // Recovery returns the original accepted result, with no residue from rejection.
    assert_eq!(evaluate_wbackup03(&valid_ev), valid);

    let mut above_ev = ami(WINDOW_END - STALE_AMI_AGE_DAYS - 1);
    above_ev.subject_id.push_str("-above");
    let above = evaluate_wbackup03(&above_ev);
    assert_eq!(
        above,
        CheckResult {
            id: CheckId::StaleAmiBackingChain,
            disposition: Disposition::Finding {
                class: FindingClass::Waste,
                reason: FindingReason::StaleAmiBackingChain,
            },
            evidence: EvidenceSummary {
                subject_id: above_ev.subject_id.clone(),
                newest_snapshot_present: true,
                newest_age_days: Some(91),
                occurrence_count: None,
            },
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote,
            ),
            remediation: Some(Remediation::OwnerReviewStaleAmiChain),
        }
    );

    // Distinct subjects remain one result per subject and deployed check ID.
    assert_eq!(
        evaluate_pack(&[valid_ev, below_ev, above_ev]),
        vec![valid, below, above]
    );
}

#[test]
fn duplicate_schedules_exact_threshold_either_side() {
    let valid_ev = plan(DUPLICATE_SCHEDULE_COUNT);
    let valid = CheckResult {
        id: CheckId::DuplicatePolicySchedules,
        disposition: Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::DuplicatePolicySchedules,
        },
        evidence: EvidenceSummary {
            subject_id: valid_ev.subject_id.clone(),
            newest_snapshot_present: false,
            newest_age_days: None,
            occurrence_count: Some(DUPLICATE_SCHEDULE_COUNT),
        },
        economic_effect: EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoBilledQuantityForScheduleCount,
        ),
        remediation: Some(Remediation::OwnerReviewDuplicateSchedules),
    };

    assert_eq!(evaluate_wbackup03(&valid_ev), valid);
    assert_eq!(
        evaluate_pack(&[valid_ev.clone(), valid_ev.clone()]),
        vec![valid.clone()]
    );

    // Missing duplicate evidence is unknown and has no projected occurrence count.
    let mut missing = valid_ev.clone();
    missing.occurrence_count = Observed::Missing;
    assert_unknown_without_projection(
        &evaluate_wbackup03(&missing),
        CheckId::DuplicatePolicySchedules,
        &missing.subject_id,
        NotAssessedReason::MissingEvidence(MissingField::DuplicateCount),
    );

    // A short observation interval cannot turn the raw count into a finding.
    let mut short = valid_ev.clone();
    short.window_start_epoch_day =
        Observed::Known(WINDOW_END - DUPLICATE_SCHEDULE_LOOKBACK_DAYS + 1);
    let short_result = evaluate_wbackup03(&short);
    assert_eq!(
        short_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: PLAN_SCHEDULE_SOURCE,
            window_end_epoch_day: WINDOW_END,
        })
    );
    assert_eq!(
        short_result.evidence,
        EvidenceSummary {
            subject_id: short.subject_id.clone(),
            newest_snapshot_present: false,
            newest_age_days: None,
            occurrence_count: Some(DUPLICATE_SCHEDULE_COUNT),
        }
    );
    assert_eq!(
        short_result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert_eq!(short_result.remediation, None);

    // A complete distinct-schedule counterexample is an explicit no-match.
    let mut distinct_ev = valid_ev.clone();
    distinct_ev.subject_id.push_str("-distinct");
    distinct_ev.schedule_value = Observed::Known(false);
    let distinct = evaluate_wbackup03(&distinct_ev);
    assert_eq!(
        distinct,
        CheckResult {
            id: CheckId::DuplicatePolicySchedules,
            disposition: Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::ScheduleValuesDistinct,
                threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
            }),
            evidence: EvidenceSummary {
                subject_id: distinct_ev.subject_id.clone(),
                newest_snapshot_present: false,
                newest_age_days: None,
                occurrence_count: Some(DUPLICATE_SCHEDULE_COUNT),
            },
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoVerifiedOpportunity,
            ),
            remediation: None,
        }
    );

    assert_eq!(evaluate_wbackup03(&valid_ev), valid);

    let mut below_ev = plan(DUPLICATE_SCHEDULE_COUNT - 1);
    below_ev.subject_id.push_str("-below");
    let below = evaluate_wbackup03(&below_ev);
    assert_eq!(
        below,
        CheckResult {
            id: CheckId::DuplicatePolicySchedules,
            disposition: Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::DuplicateCount(1),
                threshold_or_counterexample: PredicateObserved::DuplicateThreshold(2),
            }),
            evidence: EvidenceSummary {
                subject_id: below_ev.subject_id.clone(),
                newest_snapshot_present: false,
                newest_age_days: None,
                occurrence_count: Some(1),
            },
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoVerifiedOpportunity,
            ),
            remediation: None,
        }
    );

    let mut above_ev = plan(DUPLICATE_SCHEDULE_COUNT + 1);
    above_ev.subject_id.push_str("-above");
    let above = evaluate_wbackup03(&above_ev);
    assert_eq!(
        above,
        CheckResult {
            id: CheckId::DuplicatePolicySchedules,
            disposition: Disposition::Finding {
                class: FindingClass::Waste,
                reason: FindingReason::DuplicatePolicySchedules,
            },
            evidence: EvidenceSummary {
                subject_id: above_ev.subject_id.clone(),
                newest_snapshot_present: false,
                newest_age_days: None,
                occurrence_count: Some(3),
            },
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoBilledQuantityForScheduleCount,
            ),
            remediation: Some(Remediation::OwnerReviewDuplicateSchedules),
        }
    );

    assert_eq!(
        evaluate_pack(&[valid_ev, below_ev, above_ev]),
        vec![valid, below, above]
    );
}

#[test]
fn protection_and_retention_block_cleanup_guidance() {
    for state in [
        ProtectionState::LegalHold,
        ProtectionState::VaultLock,
        ProtectionState::RetainedPolicy,
    ] {
        let mut ami_ev = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
        ami_ev.protection = Observed::Known(state);
        assert_eq!(
            evaluate_wbackup03(&ami_ev),
            CheckResult {
                id: CheckId::StaleAmiBackingChain,
                disposition: Disposition::Finding {
                    class: FindingClass::Exclusion,
                    reason: FindingReason::ProtectedResource,
                },
                evidence: EvidenceSummary {
                    subject_id: ami_ev.subject_id.clone(),
                    newest_snapshot_present: true,
                    newest_age_days: Some(STALE_AMI_AGE_DAYS),
                    occurrence_count: None,
                },
                economic_effect: EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity,
                ),
                remediation: None,
            }
        );

        let mut plan_ev = plan(DUPLICATE_SCHEDULE_COUNT);
        plan_ev.protection = Observed::Known(state);
        assert_eq!(
            evaluate_wbackup03(&plan_ev),
            CheckResult {
                id: CheckId::DuplicatePolicySchedules,
                disposition: Disposition::Finding {
                    class: FindingClass::Exclusion,
                    reason: FindingReason::ProtectedResource,
                },
                evidence: EvidenceSummary {
                    subject_id: plan_ev.subject_id.clone(),
                    newest_snapshot_present: false,
                    newest_age_days: None,
                    occurrence_count: Some(DUPLICATE_SCHEDULE_COUNT),
                },
                economic_effect: EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity,
                ),
                remediation: None,
            }
        );
    }
}
