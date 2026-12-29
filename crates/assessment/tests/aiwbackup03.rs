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

use inventory_assessment::waste::wbackup03::{
    AMI_CHAIN_SOURCE, BackupSchedulePair, CheckId, CheckResult, DUPLICATE_SCHEDULE_COUNT,
    DUPLICATE_SCHEDULE_LOOKBACK_DAYS, Disposition, EconomicEffect, EvidenceSummary, FindingClass,
    FindingReason, MissingField, NoEconomicClaimReason, NoFindingReason, NotAssessedReason,
    Observed, PLAN_SCHEDULE_SOURCE, PredicateObserved, ProtectionState, Remediation, ResourceKind,
    STALE_AMI_AGE_DAYS, Wbackup03Evidence, evaluate_pack, evaluate_wbackup03,
};

const WINDOW_END: i64 = 19_404;

fn ami(day: i64) -> Wbackup03Evidence {
    Wbackup03Evidence {
        kind: ResourceKind::AmiBackingChain,
        subject_id: "test:ec2:us-east-1:image/ami-public-stale".to_string(),
        window_start_epoch_day: Observed::Known(WINDOW_END - STALE_AMI_AGE_DAYS),
        window_end_epoch_day: Observed::Known(WINDOW_END),
        newest_snapshot_epoch_day: Observed::Known(day),
        ami_creation_epoch_days: Observed::Known(vec![day]),
        live_launch_template_reference: Observed::Known(false),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        entries_complete: Observed::Known(false),
        schedules_complete: Observed::Known(false),
        schedule_pairs: Observed::Missing,
        protection: Observed::Known(ProtectionState::Unprotected),
    }
}

fn schedule_pair(rule_id: &str, frequency: &str, expression: &str) -> BackupSchedulePair {
    BackupSchedulePair {
        rule_id: rule_id.to_string(),
        active: Observed::Known(true),
        vault_id: "vault-primary".to_string(),
        resource_selector_id: "selector-production".to_string(),
        frequency: frequency.to_string(),
        expression: expression.to_string(),
        retention_days: 35,
    }
}

fn plan(occurrence_count: i64) -> Wbackup03Evidence {
    Wbackup03Evidence {
        kind: ResourceKind::BackupPlan,
        subject_id: "test:backup:us-east-1:backup-plan/dup-public".to_string(),
        window_start_epoch_day: Observed::Known(WINDOW_END - DUPLICATE_SCHEDULE_LOOKBACK_DAYS),
        window_end_epoch_day: Observed::Known(WINDOW_END),
        newest_snapshot_epoch_day: Observed::Missing,
        ami_creation_epoch_days: Observed::Missing,
        live_launch_template_reference: Observed::Missing,
        chain_complete: Observed::Known(false),
        chain_nonempty: Observed::Known(false),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_pairs: Observed::Known(
            (0..occurrence_count.max(0))
                .map(|index| {
                    schedule_pair(
                        &format!("entry-{index}-rule-1"),
                        "daily",
                        "cron(0 1 * * ? *)",
                    )
                })
                .collect(),
        ),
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

    assert_eq!(evaluate_wbackup03(&valid_ev), valid);

    let mut repeated_rule_identity = plan(DUPLICATE_SCHEDULE_COUNT);
    repeated_rule_identity
        .subject_id
        .push_str("-duplicate-rule-id");
    repeated_rule_identity.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-1", "daily", "cron(0 1 * * ? *)"),
        schedule_pair("rule-1", "daily", "cron(0 1 * * ? *)"),
    ]);
    let same_entry_result = evaluate_wbackup03(&repeated_rule_identity);
    assert_eq!(
        same_entry_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SchedulePairs
        ))
    );
    assert_eq!(same_entry_result.evidence.occurrence_count, None);
    assert_eq!(same_entry_result.remediation, None);
    assert_eq!(
        evaluate_pack(&[valid_ev.clone(), valid_ev.clone()]),
        vec![valid.clone()]
    );

    let mut missing = valid_ev.clone();
    missing.chain_complete = Observed::Missing;
    assert_unknown_without_projection(
        &evaluate_wbackup03(&missing),
        CheckId::StaleAmiBackingChain,
        &missing.subject_id,
        NotAssessedReason::MissingEvidence(MissingField::ChainCompleteness),
    );

    let mut empty = valid_ev.clone();
    empty.subject_id.push_str("-empty");
    empty.newest_snapshot_epoch_day = Observed::Missing;
    empty.chain_nonempty = Observed::Known(false);
    let empty_result = evaluate_wbackup03(&empty);
    assert_eq!(
        empty_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::NewestSnapshot
        ))
    );
    assert_eq!(empty_result.evidence.newest_age_days, None);
    assert_eq!(
        empty_result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert_eq!(empty_result.remediation, None);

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

    let mut below_ev = ami(WINDOW_END - STALE_AMI_AGE_DAYS + 1);
    below_ev.subject_id.push_str("-below");
    let below = evaluate_wbackup03(&below_ev);
    assert_eq!(
        below,
        CheckResult {
            id: CheckId::StaleAmiBackingChain,
            disposition: Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::NewestAgeDays(90),
                threshold_or_counterexample: PredicateObserved::AgeThresholdDays(91),
            }),
            evidence: EvidenceSummary {
                subject_id: below_ev.subject_id.clone(),
                newest_snapshot_present: true,
                newest_age_days: Some(90),
                occurrence_count: None,
            },
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoVerifiedOpportunity,
            ),
            remediation: None,
        }
    );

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
                newest_age_days: Some(92),
                occurrence_count: None,
            },
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote,
            ),
            remediation: Some(Remediation::OwnerReviewStaleAmiChain),
        }
    );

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
    let mut conflicting = valid_ev.clone();
    conflicting.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-1", "daily", "cron(0 1 * * ? *)"),
        schedule_pair("rule-2", "daily", "cron(0 2 * * ? *)"),
    ]);
    let conflict = evaluate_pack(&[valid_ev.clone(), conflicting.clone()]);
    assert_eq!(conflict.len(), 1);
    assert_eq!(
        conflict.first().map(|result| result.disposition),
        Some(Disposition::NotAssessed(
            NotAssessedReason::ConflictingEvidence
        ))
    );
    let Some(conflict_result) = conflict.first() else {
        assert_eq!(conflict.len(), 1);
        return;
    };
    assert_eq!(
        conflict_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence)
    );
    assert_eq!(conflict_result.evidence.occurrence_count, None);
    assert_eq!(
        conflict_result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert_eq!(conflict_result.remediation, None);
    assert_eq!(
        evaluate_pack(&[conflicting.clone(), valid_ev.clone()]),
        conflict
    );
    assert_eq!(
        evaluate_pack(&[valid_ev.clone(), conflicting, valid_ev.clone()]),
        conflict
    );
    assert_eq!(
        evaluate_pack(std::slice::from_ref(&valid_ev)),
        vec![valid.clone()]
    );

    let mut missing = valid_ev.clone();
    missing.schedule_pairs = Observed::Missing;
    let mut missing_one_rule = valid_ev.clone();
    missing_one_rule.subject_id.push_str("-missing-one-rule");
    missing_one_rule.entries_complete = Observed::Known(false);
    assert!(matches!(
        evaluate_wbackup03(&missing_one_rule).disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: PLAN_SCHEDULE_SOURCE,
            window_end_epoch_day: WINDOW_END,
        })
    ));
    let mut missing_rule = valid_ev.clone();
    missing_rule.subject_id.push_str("-missing-rule");
    missing_rule.schedules_complete = Observed::Known(false);
    assert!(matches!(
        evaluate_wbackup03(&missing_rule).disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: PLAN_SCHEDULE_SOURCE,
            window_end_epoch_day: WINDOW_END,
        })
    ));
    assert_unknown_without_projection(
        &evaluate_wbackup03(&missing),
        CheckId::DuplicatePolicySchedules,
        &missing.subject_id,
        NotAssessedReason::MissingEvidence(MissingField::SchedulePairs),
    );

    let mut incomplete_schedules = valid_ev.clone();
    incomplete_schedules.subject_id.push_str("-partial");
    incomplete_schedules.schedules_complete = Observed::Known(false);
    let incomplete_schedules_result = evaluate_wbackup03(&incomplete_schedules);
    assert_eq!(
        incomplete_schedules_result.id,
        CheckId::DuplicatePolicySchedules
    );
    assert_eq!(
        incomplete_schedules_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: PLAN_SCHEDULE_SOURCE,
            window_end_epoch_day: WINDOW_END,
        })
    );
    assert_eq!(incomplete_schedules_result.evidence.occurrence_count, None);
    assert_eq!(
        incomplete_schedules_result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert_eq!(incomplete_schedules_result.remediation, None);
    assert_eq!(
        evaluate_pack(&[incomplete_schedules.clone()]),
        vec![incomplete_schedules_result.clone()]
    );
    assert_eq!(
        evaluate_pack(&[valid_ev.clone(), incomplete_schedules]),
        vec![valid.clone(), incomplete_schedules_result]
    );
    assert_eq!(evaluate_wbackup03(&valid_ev), valid);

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
            occurrence_count: None,
        }
    );
    assert_eq!(
        short_result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert_eq!(short_result.remediation, None);

    let mut distinct_ev = valid_ev.clone();
    distinct_ev.subject_id.push_str("-distinct");
    distinct_ev.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-daily", "daily", "cron(0 1 * * ? *)"),
        schedule_pair("rule-weekly", "weekly", "cron(0 1 ? * MON *)"),
    ]);
    let distinct = evaluate_wbackup03(&distinct_ev);
    let mut inactive_counterexample = plan(DUPLICATE_SCHEDULE_COUNT);
    inactive_counterexample
        .subject_id
        .push_str("-inactive-counterexample");
    if let Observed::Known(pairs) = &mut inactive_counterexample.schedule_pairs {
        pairs[1].active = Observed::Known(false);
    }
    assert!(matches!(
        evaluate_wbackup03(&inactive_counterexample).disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::DuplicateCount(1),
            threshold_or_counterexample: PredicateObserved::DuplicateThreshold(2),
        })
    ));
    assert_eq!(
        evaluate_wbackup03(&inactive_counterexample)
            .evidence
            .occurrence_count,
        Some(1)
    );

    let mut active_duplicate_with_inactive_extra = plan(3);
    active_duplicate_with_inactive_extra
        .subject_id
        .push_str("-two-active-one-inactive");
    if let Observed::Known(pairs) = &mut active_duplicate_with_inactive_extra.schedule_pairs {
        pairs[2].active = Observed::Known(false);
    }
    assert!(matches!(
        evaluate_wbackup03(&active_duplicate_with_inactive_extra).disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::DuplicatePolicySchedules,
        }
    ));
    assert_eq!(
        evaluate_wbackup03(&active_duplicate_with_inactive_extra)
            .evidence
            .occurrence_count,
        Some(2)
    );

    let mut unknown_active_state = plan(DUPLICATE_SCHEDULE_COUNT);
    unknown_active_state
        .subject_id
        .push_str("-unknown-active-state");
    if let Observed::Known(pairs) = &mut unknown_active_state.schedule_pairs {
        pairs[1].active = Observed::Partial;
    }
    assert!(matches!(
        evaluate_wbackup03(&unknown_active_state).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SchedulePairs
        ))
    ));
    assert_eq!(
        evaluate_wbackup03(&unknown_active_state)
            .evidence
            .occurrence_count,
        None
    );
    let mut same_frequency_distinct_expression = valid_ev.clone();
    same_frequency_distinct_expression
        .subject_id
        .push_str("-same-frequency-distinct-expression");
    same_frequency_distinct_expression.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-a", "daily", "cron(0 1 * * ? *)"),
        schedule_pair("rule-b", "daily", "cron(0 2 * * ? *)"),
    ]);
    let same_frequency_result = evaluate_wbackup03(&same_frequency_distinct_expression);
    assert!(matches!(
        same_frequency_result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::ScheduleValuesDistinct,
            threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
        })
    ));
    assert_eq!(same_frequency_result.evidence.occurrence_count, Some(2));

    let mut different_vault = valid_ev.clone();
    different_vault.subject_id.push_str("-different-vault");
    let mut different_vault_pair = schedule_pair("rule-b", "daily", "cron(0 1 * * ? *)");
    different_vault_pair.vault_id = "vault-secondary".to_string();
    different_vault.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-a", "daily", "cron(0 1 * * ? *)"),
        different_vault_pair,
    ]);
    let different_vault_result = evaluate_wbackup03(&different_vault);
    assert_eq!(
        different_vault_result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::ScheduleValuesDistinct,
            threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
        })
    );
    assert_eq!(different_vault_result.evidence.occurrence_count, Some(2));

    let mut different_selector = valid_ev.clone();
    different_selector
        .subject_id
        .push_str("-different-selector");
    let mut different_selector_pair = schedule_pair("rule-b", "daily", "cron(0 1 * * ? *)");
    different_selector_pair.resource_selector_id = "selector-staging".to_string();
    different_selector.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-a", "daily", "cron(0 1 * * ? *)"),
        different_selector_pair,
    ]);
    let different_selector_result = evaluate_wbackup03(&different_selector);
    assert_eq!(
        different_selector_result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::ScheduleValuesDistinct,
            threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
        })
    );
    assert_eq!(different_selector_result.evidence.occurrence_count, Some(2));

    let mut different_retention = valid_ev.clone();
    different_retention
        .subject_id
        .push_str("-different-retention");
    let mut different_retention_pair = schedule_pair("rule-b", "daily", "cron(0 1 * * ? *)");
    different_retention_pair.retention_days = 90;
    different_retention.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-a", "daily", "cron(0 1 * * ? *)"),
        different_retention_pair,
    ]);
    let different_retention_result = evaluate_wbackup03(&different_retention);
    assert_eq!(
        different_retention_result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::ScheduleValuesDistinct,
            threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
        })
    );
    assert_eq!(
        different_retention_result.evidence.occurrence_count,
        Some(2)
    );

    let mut different_expression = valid_ev.clone();
    different_expression
        .subject_id
        .push_str("-different-expression");
    different_expression.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-a", "daily", "cron(0 1 * * ? *)"),
        schedule_pair("rule-b", "daily", "cron(0 2 * * ? *)"),
    ]);
    let different_expression_result = evaluate_wbackup03(&different_expression);
    assert_eq!(
        different_expression_result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::ScheduleValuesDistinct,
            threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
        })
    );
    assert_eq!(
        different_expression_result.evidence.occurrence_count,
        Some(2)
    );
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
                occurrence_count: Some(2),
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
fn duplicate_schedule_identity_requires_matching_scope_and_retention() {
    let mut baseline = plan(DUPLICATE_SCHEDULE_COUNT);
    assert!(matches!(
        evaluate_wbackup03(&baseline).disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::DuplicatePolicySchedules,
        }
    ));

    for mismatch in ["retention", "vault", "selector"] {
        let Observed::Known(pairs) = &mut baseline.schedule_pairs else {
            return;
        };
        let Some(pair) = pairs.get_mut(1) else {
            return;
        };
        match mismatch {
            "retention" => pair.retention_days += 1,
            "vault" => pair.vault_id.push_str("-other"),
            _ => pair.resource_selector_id.push_str("-other"),
        }
        assert!(matches!(
            evaluate_wbackup03(&baseline).disposition,
            Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::ScheduleValuesDistinct,
                threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
            })
        ));
        let Observed::Known(pairs) = &mut baseline.schedule_pairs else {
            return;
        };
        let Some(pair) = pairs.get_mut(1) else {
            return;
        };
        pair.retention_days = 35;
        pair.vault_id = "vault-primary".to_string();
        pair.resource_selector_id = "selector-production".to_string();
    }

    baseline.schedules_complete = Observed::Known(false);
    assert!(matches!(
        evaluate_wbackup03(&baseline).disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: PLAN_SCHEDULE_SOURCE,
            window_end_epoch_day: WINDOW_END,
        })
    ));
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
