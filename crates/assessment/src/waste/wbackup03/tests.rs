use super::*;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

const WINDOW_END: i64 = 19_404;

#[test]
fn evaluate_pack_keeps_ami_and_backup_plan_checks_separate() {
    let mut second_ami = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    second_ami.subject_id.push_str("-2");
    let inputs = [
        ami(WINDOW_END - STALE_AMI_AGE_DAYS),
        plan(DUPLICATE_SCHEDULE_COUNT),
        second_ami,
    ];
    let results = evaluate_pack(&inputs);
    let [first, second, third] = results.as_slice() else {
        assert_eq!(results.len(), 3);
        return;
    };
    let [first_input, second_input, third_input] = inputs.as_slice() else {
        assert_eq!(inputs.len(), 3);
        return;
    };
    assert_eq!(first.id, CheckId::StaleAmiBackingChain);
    assert_eq!(first.evidence.subject_id, first_input.subject_id);
    assert_eq!(
        first.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::StaleAmiBackingChain,
        }
    );
    assert_eq!(first.evidence.newest_age_days, Some(STALE_AMI_AGE_DAYS));
    assert_eq!(
        first.economic_effect,
        EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
        )
    );
    assert_eq!(
        first.remediation,
        Some(Remediation::OwnerReviewStaleAmiChain)
    );

    assert_eq!(second.id, CheckId::DuplicatePolicySchedules);
    assert_eq!(second.evidence.subject_id, second_input.subject_id);
    assert_eq!(
        second.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::DuplicatePolicySchedules,
        }
    );
    assert_eq!(
        second.evidence.occurrence_count,
        Some(DUPLICATE_SCHEDULE_COUNT)
    );
    assert_eq!(
        second.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoBilledQuantityForScheduleCount)
    );
    assert_eq!(
        second.remediation,
        Some(Remediation::OwnerReviewDuplicateSchedules)
    );

    assert_eq!(third.id, CheckId::StaleAmiBackingChain);
    assert_eq!(third.evidence.subject_id, third_input.subject_id);
    assert_eq!(
        third.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::StaleAmiBackingChain,
        }
    );
    assert_eq!(third.evidence.newest_age_days, Some(STALE_AMI_AGE_DAYS));
    assert_eq!(
        third.economic_effect,
        EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
        )
    );
    assert_eq!(
        third.remediation,
        Some(Remediation::OwnerReviewStaleAmiChain)
    );
}

#[test]
fn evaluate_pack_keeps_same_subject_separate_across_check_ids() {
    let ami_evidence = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    let mut plan_evidence = plan(DUPLICATE_SCHEDULE_COUNT);
    plan_evidence.subject_id = ami_evidence.subject_id.clone();

    let results = evaluate_pack(&[ami_evidence.clone(), plan_evidence.clone()]);

    assert_eq!(results.len(), 2);
    let [ami_result, plan_result] = results.as_slice() else {
        assert_eq!(results.len(), 2);
        return;
    };
    assert_eq!(ami_result.id, CheckId::StaleAmiBackingChain);
    assert_eq!(ami_result.evidence.subject_id, ami_evidence.subject_id);
    assert_eq!(
        ami_result.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::StaleAmiBackingChain,
        }
    );
    assert_eq!(
        ami_result.evidence.newest_age_days,
        Some(STALE_AMI_AGE_DAYS)
    );
    assert_eq!(
        ami_result.economic_effect,
        EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
        )
    );

    assert_eq!(plan_result.id, CheckId::DuplicatePolicySchedules);
    assert_eq!(plan_result.evidence.subject_id, plan_evidence.subject_id);
    assert_eq!(
        plan_result.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::DuplicatePolicySchedules,
        }
    );
    assert_eq!(
        plan_result.evidence.occurrence_count,
        Some(DUPLICATE_SCHEDULE_COUNT)
    );
    assert_eq!(
        plan_result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoBilledQuantityForScheduleCount)
    );
}

#[test]
fn wrong_kind_evidence_has_no_check_specific_signals() {
    let plan_as_ami = plan(DUPLICATE_SCHEDULE_COUNT);
    let ami_result = classify(CheckId::StaleAmiBackingChain, &plan_as_ami);
    assert_eq!(
        ami_result.disposition,
        Disposition::NoFinding(NoFindingReason::NotEligible)
    );
    assert!(!ami_result.evidence.newest_snapshot_present);
    assert_eq!(ami_result.evidence.newest_age_days, None);
    assert_eq!(ami_result.evidence.occurrence_count, None);

    let ami_as_plan = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    let plan_result = classify(CheckId::DuplicatePolicySchedules, &ami_as_plan);
    assert_eq!(
        plan_result.disposition,
        Disposition::NoFinding(NoFindingReason::NotEligible)
    );
    assert!(!plan_result.evidence.newest_snapshot_present);
    assert_eq!(plan_result.evidence.newest_age_days, None);
    assert_eq!(plan_result.evidence.occurrence_count, None);
}

#[test]
fn result_evidence_contains_only_signals_for_its_check() {
    let ami_evidence = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    let mut plan_evidence = plan(DUPLICATE_SCHEDULE_COUNT);
    plan_evidence.chain_nonempty = Observed::Known(false);

    let ami_result = evaluate_wbackup03(&ami_evidence);
    assert_eq!(
        ami_result.evidence.newest_age_days,
        Some(STALE_AMI_AGE_DAYS)
    );
    assert!(ami_result.evidence.newest_snapshot_present);
    assert_eq!(ami_result.evidence.occurrence_count, None);

    let plan_result = evaluate_wbackup03(&plan_evidence);
    assert_eq!(plan_result.evidence.newest_age_days, None);
    assert!(!plan_result.evidence.newest_snapshot_present);
    assert_eq!(
        plan_result.evidence.occurrence_count,
        Some(DUPLICATE_SCHEDULE_COUNT)
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, rng_seed: RngSeed::Fixed(30103), ..ProptestConfig::default() })]

    #[test]
    fn pack_results_match_single_item_consumer_for_every_mixed_check_permutation(
        rotation in 0usize..3,
        reverse in any::<bool>(),
    ) {
        let mut second_ami = ami(WINDOW_END - STALE_AMI_AGE_DAYS - 1);
        second_ami.subject_id.push_str("-2");
        let inputs = [
            ami(WINDOW_END - STALE_AMI_AGE_DAYS),
            plan(DUPLICATE_SCHEDULE_COUNT),
            second_ami,
        ];
        let indices = if reverse {
            [(rotation + 2) % 3, (rotation + 1) % 3, rotation]
        } else {
            [rotation, (rotation + 1) % 3, (rotation + 2) % 3]
        };
        let permuted: Vec<_> = indices
            .iter()
            .filter_map(|index| inputs.get(*index).cloned())
            .collect();
        prop_assert_eq!(permuted.len(), 3);
        let mut packed = evaluate_pack(&permuted);
        packed.sort_by(|left, right| {
            left.id.as_str().cmp(right.id.as_str())
                .then_with(|| left.evidence.subject_id.cmp(&right.evidence.subject_id))
        });

        prop_assert_eq!(packed.len(), 3);
        prop_assert_eq!(
            packed.iter().map(|result| result.id.as_str()).collect::<Vec<_>>(),
            vec![
                "backup.duplicate_policy_schedules",
                "backup.stale_ami_backing_chain",
                "backup.stale_ami_backing_chain",
            ]
        );
        let expected = [
            (
                "test:backup:us-east-1:backup-plan/dup",
                CheckId::DuplicatePolicySchedules,
                FindingReason::DuplicatePolicySchedules,
                None,
                Some(DUPLICATE_SCHEDULE_COUNT),
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoBilledQuantityForScheduleCount),
                Some(Remediation::OwnerReviewDuplicateSchedules),
            ),
            (
                "test:ec2:us-east-1:image/ami-stale",
                CheckId::StaleAmiBackingChain,
                FindingReason::StaleAmiBackingChain,
                Some(STALE_AMI_AGE_DAYS),
                None,
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote),
                Some(Remediation::OwnerReviewStaleAmiChain),
            ),
            (
                "test:ec2:us-east-1:image/ami-stale-2",
                CheckId::StaleAmiBackingChain,
                FindingReason::StaleAmiBackingChain,
                Some(STALE_AMI_AGE_DAYS + 1),
                None,
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote),
                Some(Remediation::OwnerReviewStaleAmiChain),
            ),
        ];
        for (result, (subject, id, reason, age, count, effect, remediation)) in
            packed.iter().zip(expected)
        {
            prop_assert_eq!(result.id, id);
            prop_assert_eq!(result.id.as_str(), match id {
                CheckId::StaleAmiBackingChain => "backup.stale_ami_backing_chain",
                CheckId::DuplicatePolicySchedules => "backup.duplicate_policy_schedules",
            });
            prop_assert_eq!(result.evidence.subject_id.as_str(), subject);
            prop_assert_eq!(
                result.disposition,
                Disposition::Finding { class: FindingClass::Waste, reason }
            );
            prop_assert_eq!(result.evidence.newest_age_days, age);
            prop_assert_eq!(result.evidence.occurrence_count, count);
            prop_assert_eq!(result.economic_effect, effect);
            prop_assert_eq!(result.remediation, remediation);
        }
    }
}

#[test]
fn policy_table_binds_distinct_backup_signals_and_non_billing_outcomes() {
    assert_eq!(POLICY_SPECS.len(), 2);
    let Some(ami_policy) = policy_for(CheckId::StaleAmiBackingChain) else {
        assert!(false, "AMI policy exists");
        return;
    };
    assert_eq!(ami_policy.id.as_str(), "backup.stale_ami_backing_chain");
    assert_eq!(ami_policy.eligible_kind, ResourceKind::AmiBackingChain);
    assert_eq!(ami_policy.threshold, 91);
    assert_eq!(ami_policy.lookback_days, 91);
    assert!(ami_policy.aws_source.contains("DescribeImages"));
    assert!(ami_policy.aws_source.contains("DescribeSnapshots"));
    assert!(ami_policy.signal.contains("every AMI CreationDate"));
    assert!(ami_policy.signal.contains("backing snapshot StartTime"));
    assert!(
        ami_policy
            .account_region_scope
            .contains("account and EC2 region")
    );
    assert!(ami_policy.pricing_authority.contains("none"));
    assert!(
        ami_policy.pricing_source.contains("no applicable")
            || ami_policy.pricing_source.contains("none applicable")
    );
    assert!(ami_policy.pricing_effective_date.contains("not applicable"));
    assert!(ami_policy.pricing_unit.contains("none"));
    assert!(ami_policy.pricing_currency.contains("none"));
    assert!(ami_policy.pricing_scope.contains("none"));

    let Some(duplicate_policy) = policy_for(CheckId::DuplicatePolicySchedules) else {
        assert!(false, "plan policy exists");
        return;
    };
    assert_eq!(
        duplicate_policy.id.as_str(),
        "backup.duplicate_policy_schedules"
    );
    assert_eq!(duplicate_policy.eligible_kind, ResourceKind::BackupPlan);
    assert_eq!(duplicate_policy.threshold, 2);
    assert_eq!(duplicate_policy.lookback_days, 30);
    assert!(duplicate_policy.aws_source.contains("ListBackupPlans"));
    assert!(duplicate_policy.aws_source.contains("GetBackupPlan"));
    assert!(
        duplicate_policy
            .signal
            .contains("vault, selector, schedule, and retention tuples")
    );
    assert!(
        duplicate_policy
            .account_region_scope
            .contains("account and AWS Backup region")
    );
    assert!(duplicate_policy.pricing_authority.contains("none"));
    assert!(duplicate_policy.pricing_source.contains("none applicable"));
    assert!(
        duplicate_policy
            .pricing_effective_date
            .contains("not applicable")
    );
    assert!(duplicate_policy.pricing_unit.contains("none"));
    assert!(duplicate_policy.pricing_currency.contains("none"));
    assert!(duplicate_policy.pricing_scope.contains("none"));

    let ami_result = evaluate_wbackup03(&ami(WINDOW_END - STALE_AMI_AGE_DAYS));
    assert_eq!(ami_result.id, CheckId::StaleAmiBackingChain);
    assert_eq!(
        ami_result.evidence.subject_id,
        "test:ec2:us-east-1:image/ami-stale"
    );
    assert!(ami_result.evidence.newest_snapshot_present);
    assert_eq!(ami_result.evidence.newest_age_days, Some(91));
    assert_eq!(
        ami_result.economic_effect,
        EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
        )
    );
    let duplicate_result = evaluate_wbackup03(&plan(DUPLICATE_SCHEDULE_COUNT));
    assert_eq!(duplicate_result.id, CheckId::DuplicatePolicySchedules);
    assert_eq!(
        duplicate_result.evidence.subject_id,
        "test:backup:us-east-1:backup-plan/dup"
    );
    assert_eq!(duplicate_result.evidence.occurrence_count, Some(2));
    assert_eq!(
        duplicate_result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoBilledQuantityForScheduleCount)
    );
}

#[test]
fn duplicate_schedule_lookback_and_dependencies_fail_closed() {
    let mut missing_start = plan(DUPLICATE_SCHEDULE_COUNT);
    let mut missing_end = plan(DUPLICATE_SCHEDULE_COUNT);
    missing_end.window_end_epoch_day = Observed::Partial;
    assert_eq!(
        evaluate_wbackup03(&missing_end).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::BackupPlanWindowEnd
        ))
    );
    let mut missing_protection = plan(DUPLICATE_SCHEDULE_COUNT);
    missing_protection.protection = Observed::Missing;
    assert_eq!(
        evaluate_wbackup03(&missing_protection).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ProtectionState
        ))
    );
    missing_start.window_start_epoch_day = Observed::Missing;
    assert_eq!(
        evaluate_wbackup03(&missing_start).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::PlanWindowStart
        ))
    );

    let mut short = plan(DUPLICATE_SCHEDULE_COUNT);
    short.window_start_epoch_day =
        Observed::Known(WINDOW_END - DUPLICATE_SCHEDULE_LOOKBACK_DAYS + 1);
    assert!(matches!(
        evaluate_wbackup03(&short).disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage { .. })
    ));

    let mut missing_dependency = plan(DUPLICATE_SCHEDULE_COUNT);
    missing_dependency.schedules_complete = Observed::Partial;
    assert_eq!(evaluate_wbackup03(&missing_dependency).remediation, None);
    assert!(matches!(
        evaluate_wbackup03(&missing_dependency).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::BackupPlanScheduleSet
        ))
    ));
    assert_eq!(
        evaluate_wbackup03(&missing_dependency).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

fn ami(day: i64) -> Wbackup03Evidence {
    Wbackup03Evidence {
        kind: ResourceKind::AmiBackingChain,
        subject_id: "test:ec2:us-east-1:image/ami-stale".to_string(),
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

fn plan(n: i64) -> Wbackup03Evidence {
    Wbackup03Evidence {
        kind: ResourceKind::BackupPlan,
        subject_id: "test:backup:us-east-1:backup-plan/dup".to_string(),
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
            (0..n.max(0))
                .map(|index| schedule_pair(&format!("rule-{index}"), "daily", "cron(0 1 * * ? *)"))
                .collect(),
        ),
        protection: Observed::Known(ProtectionState::Unprotected),
    }
}

#[test]
fn missing_backup_and_ami_evidence_reports_the_missing_dependency() {
    let mut missing_plan_window = plan(DUPLICATE_SCHEDULE_COUNT);
    missing_plan_window.window_end_epoch_day = Observed::Missing;
    assert_eq!(
        evaluate_wbackup03(&missing_plan_window).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::BackupPlanWindowEnd
        ))
    );

    let mut missing_plan_entries = plan(DUPLICATE_SCHEDULE_COUNT);
    missing_plan_entries.entries_complete = Observed::Partial;
    assert_eq!(
        evaluate_wbackup03(&missing_plan_entries).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::BackupPlanEntries
        ))
    );
    assert_eq!(
        evaluate_wbackup03(&missing_plan_entries).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert!(
        evaluate_wbackup03(&missing_plan_entries)
            .remediation
            .is_none()
    );

    let mut missing_ami_window = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    missing_ami_window.window_start_epoch_day = Observed::Missing;
    assert_eq!(
        evaluate_wbackup03(&missing_ami_window).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ChainWindowStart
        ))
    );

    let mut missing_snapshot = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    missing_snapshot.newest_snapshot_epoch_day = Observed::Partial;
    assert_eq!(
        evaluate_wbackup03(&missing_snapshot).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::NewestSnapshot
        ))
    );
    assert_eq!(
        evaluate_wbackup03(&missing_snapshot).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert!(evaluate_wbackup03(&missing_snapshot).remediation.is_none());
}

#[test]
fn stale_ami_requires_every_ami_in_the_chain_to_be_stale_and_unreferenced() {
    let snapshot_is_stale_but_ami_is_fresh = Wbackup03Evidence {
        newest_snapshot_epoch_day: Observed::Known(WINDOW_END - STALE_AMI_AGE_DAYS),
        ami_creation_epoch_days: Observed::Known(vec![WINDOW_END - STALE_AMI_AGE_DAYS + 1]),
        ..ami(WINDOW_END - STALE_AMI_AGE_DAYS)
    };
    assert_eq!(
        evaluate_wbackup03(&snapshot_is_stale_but_ami_is_fresh).disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::NewestAmiAgeDays(STALE_AMI_AGE_DAYS - 1),
            threshold_or_counterexample: PredicateObserved::AgeThresholdDays(STALE_AMI_AGE_DAYS),
        })
    );

    let young_parent_in_old_chain = Wbackup03Evidence {
        newest_snapshot_epoch_day: Observed::Known(WINDOW_END - STALE_AMI_AGE_DAYS),
        ami_creation_epoch_days: Observed::Known(vec![
            WINDOW_END - STALE_AMI_AGE_DAYS,
            WINDOW_END - STALE_AMI_AGE_DAYS + 1,
        ]),
        ..ami(WINDOW_END - STALE_AMI_AGE_DAYS)
    };
    assert_eq!(
        evaluate_wbackup03(&young_parent_in_old_chain).disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::NewestAmiAgeDays(STALE_AMI_AGE_DAYS - 1),
            threshold_or_counterexample: PredicateObserved::AgeThresholdDays(STALE_AMI_AGE_DAYS),
        })
    );

    let live_reference = Wbackup03Evidence {
        live_launch_template_reference: Observed::Known(true),
        ..ami(WINDOW_END - STALE_AMI_AGE_DAYS)
    };
    assert_eq!(
        evaluate_wbackup03(&live_reference).disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::LiveLaunchTemplateReference,
            threshold_or_counterexample: PredicateObserved::LiveLaunchTemplateReference,
        })
    );

    let missing_reference_closure = Wbackup03Evidence {
        live_launch_template_reference: Observed::Partial,
        ..ami(WINDOW_END - STALE_AMI_AGE_DAYS)
    };
    assert_eq!(
        evaluate_wbackup03(&missing_reference_closure).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::LaunchTemplateReferences,
        ))
    );

    let missing_creation_date = Wbackup03Evidence {
        ami_creation_epoch_days: Observed::Missing,
        ..ami(WINDOW_END - STALE_AMI_AGE_DAYS)
    };
    assert_eq!(
        evaluate_wbackup03(&missing_creation_date).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::AmiCreationDate,
        ))
    );
}

#[test]
fn stale_ami_exact_threshold_either_side() {
    let at = evaluate_wbackup03(&ami(WINDOW_END - STALE_AMI_AGE_DAYS));
    assert!(matches!(
        at.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::StaleAmiBackingChain,
        }
    ));
    assert_eq!(
        at.economic_effect,
        EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
        )
    );
    assert_eq!(at.remediation, Some(Remediation::OwnerReviewStaleAmiChain));

    let below = evaluate_wbackup03(&ami(WINDOW_END - STALE_AMI_AGE_DAYS + 1));
    assert!(matches!(
        below.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::NewestAgeDays(90),
            threshold_or_counterexample: PredicateObserved::AgeThresholdDays(91),
        })
    ));
    assert_eq!(
        below.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    assert_eq!(at.evidence.newest_age_days, Some(91));
    assert_eq!(below.evidence.newest_age_days, Some(90));

    let older = evaluate_wbackup03(&ami(WINDOW_END - STALE_AMI_AGE_DAYS - 1));
    assert!(matches!(
        older.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::StaleAmiBackingChain,
        }
    ));
    assert_eq!(older.evidence.newest_age_days, Some(92));
}

#[test]
fn stale_ami_empty_chain_without_creation_date_is_not_assessed() {
    let mut ev = ami(20_000);
    ev.window_start_epoch_day = Observed::Known(19_316);
    ev.window_end_epoch_day = Observed::Known(20_000);
    ev.newest_snapshot_epoch_day = Observed::Missing;
    ev.chain_nonempty = Observed::Known(false);
    let result = evaluate_wbackup03(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::NewestSnapshot
        ))
    );
    assert!(!result.evidence.newest_snapshot_present);
    assert_eq!(result.evidence.newest_age_days, None);
    assert_eq!(result.remediation, None);

    let mut incomplete = ev.clone();
    incomplete.chain_complete = Observed::Missing;
    let result = evaluate_wbackup03(&incomplete);
    assert!(matches!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ChainCompleteness
        ))
    ));
    assert!(!result.evidence.newest_snapshot_present);
    assert_eq!(result.evidence.newest_age_days, None);

    let mut protected = ev.clone();
    protected.protection = Observed::Known(ProtectionState::LegalHold);
    assert_eq!(
        evaluate_wbackup03(&protected).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::NewestSnapshot
        ))
    );
    assert_eq!(evaluate_wbackup03(&protected).remediation, None);

    let mut partial = ev.clone();
    partial.chain_complete = Observed::Known(false);
    let result = evaluate_wbackup03(&partial);
    assert!(matches!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage { .. })
    ));
    assert!(!result.evidence.newest_snapshot_present);
    assert_eq!(result.evidence.newest_age_days, None);

    let mut overridden = ev;
    overridden.newest_snapshot_epoch_day = Observed::Known(20_000);
    let result = evaluate_wbackup03(&overridden);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::NewestSnapshot
        ))
    );
    assert!(!result.evidence.newest_snapshot_present);
    assert_eq!(result.evidence.newest_age_days, None);
}

#[test]
fn stale_ami_hygiene_never_becomes_catalog_savings() {
    let result = evaluate_wbackup03(&ami(WINDOW_END - STALE_AMI_AGE_DAYS));
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
        )
    );
    assert_eq!(result.evidence.newest_age_days, Some(STALE_AMI_AGE_DAYS));
}

#[test]
fn stale_ami_protection_blocks_cleanup_guidance() {
    let mut ev = ami(WINDOW_END - STALE_AMI_AGE_DAYS - 1);
    ev.protection = Observed::Known(ProtectionState::LegalHold);
    let result = evaluate_wbackup03(&ev);
    assert!(matches!(
        result.disposition,
        Disposition::Finding {
            class: FindingClass::Exclusion,
            reason: FindingReason::ProtectedResource,
        }
    ));
    assert!(result.remediation.is_none());
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn stale_ami_requires_full_observation_lookback() {
    let mut ev = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    ev.window_start_epoch_day = Observed::Known(WINDOW_END - STALE_AMI_AGE_DAYS + 1);
    let result = evaluate_wbackup03(&ev);
    assert!(matches!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage { .. })
    ));
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert!(result.remediation.is_none());
}

#[test]
fn stale_ami_missing_evidence_is_not_assessed() {
    let mut ev = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    ev.newest_snapshot_epoch_day = Observed::Missing;
    let result = evaluate_wbackup03(&ev);
    assert!(matches!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::NewestSnapshot
        ))
    ));
    assert!(!result.evidence.newest_snapshot_present);
    assert_eq!(result.evidence.newest_age_days, None);

    let mut missing_chain_entries = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    missing_chain_entries.chain_nonempty = Observed::Partial;
    assert_eq!(
        evaluate_wbackup03(&missing_chain_entries).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ChainEntries
        ))
    );
    assert_eq!(
        evaluate_wbackup03(&missing_chain_entries).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert!(
        evaluate_wbackup03(&missing_chain_entries)
            .remediation
            .is_none()
    );

    let mut partial_chain = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    partial_chain.chain_complete = Observed::Known(false);
    let partial_chain_result = evaluate_wbackup03(&partial_chain);
    assert!(matches!(
        partial_chain_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage { .. })
    ));
    assert!(!partial_chain_result.evidence.newest_snapshot_present);
    assert_eq!(partial_chain_result.evidence.newest_age_days, None);

    let mut fresh = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    fresh.newest_snapshot_epoch_day = Observed::Known(WINDOW_END + 1);
    assert!(matches!(
        evaluate_wbackup03(&fresh).disposition,
        Disposition::NotAssessed(NotAssessedReason::InvalidObservation { .. })
    ));

    let mut reversed = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    reversed.window_start_epoch_day = Observed::Known(WINDOW_END + 1);
    assert_eq!(
        evaluate_wbackup03(&reversed).disposition,
        Disposition::NotAssessed(NotAssessedReason::InvalidObservation {
            newest_epoch_day: WINDOW_END + 1,
            lookback_epoch_day: WINDOW_END,
        })
    );
}

#[test]
fn duplicate_schedules_exact_threshold_either_side() {
    let mut inactive = plan(DUPLICATE_SCHEDULE_COUNT);
    if let Observed::Known(pairs) = &mut inactive.schedule_pairs {
        pairs[1].active = Observed::Known(false);
    }
    assert!(matches!(
        evaluate_wbackup03(&inactive).disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::DuplicateCount(1),
            threshold_or_counterexample: PredicateObserved::DuplicateThreshold(2),
        })
    ));
    assert_eq!(
        evaluate_wbackup03(&inactive).evidence.occurrence_count,
        Some(1)
    );

    let mut unknown_activity = plan(DUPLICATE_SCHEDULE_COUNT);
    if let Observed::Known(pairs) = &mut unknown_activity.schedule_pairs {
        pairs[1].active = Observed::Partial;
    }
    assert_eq!(
        evaluate_wbackup03(&unknown_activity).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SchedulePairs
        ))
    );
    let at = evaluate_wbackup03(&plan(DUPLICATE_SCHEDULE_COUNT));
    assert!(matches!(
        at.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::DuplicatePolicySchedules,
        }
    ));
    assert_eq!(
        at.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoBilledQuantityForScheduleCount)
    );
    assert_eq!(
        at.remediation,
        Some(Remediation::OwnerReviewDuplicateSchedules)
    );

    let below = evaluate_wbackup03(&plan(DUPLICATE_SCHEDULE_COUNT - 1));
    assert!(matches!(
        below.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::DuplicateCount(1),
            threshold_or_counterexample: PredicateObserved::DuplicateThreshold(2),
        })
    ));

    let above = evaluate_wbackup03(&plan(DUPLICATE_SCHEDULE_COUNT + 1));
    assert!(matches!(
        above.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::DuplicatePolicySchedules,
        }
    ));
    assert_eq!(above.evidence.occurrence_count, Some(3));
}

#[test]
fn duplicate_schedules_require_matching_scope_and_retention() {
    let field_changes: [fn(&mut BackupSchedulePair); 3] = [
        |pair| pair.vault_id = "vault-secondary".to_string(),
        |pair| pair.resource_selector_id = "selector-staging".to_string(),
        |pair| pair.retention_days = 90,
    ];
    for change in field_changes {
        let mut evidence = plan(DUPLICATE_SCHEDULE_COUNT);
        let Observed::Known(pairs) = &mut evidence.schedule_pairs else {
            panic!("test plan provides schedule pairs");
        };
        change(&mut pairs[1]);
        let result = evaluate_wbackup03(&evidence);
        assert!(matches!(
            result.disposition,
            Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::ScheduleValuesDistinct,
                threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
            })
        ));
        assert_eq!(
            result.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        );
        assert!(result.remediation.is_none());
    }
}

#[test]
fn duplicate_schedule_nonmatch_is_an_active_counterexample() {
    let mut ev = plan(DUPLICATE_SCHEDULE_COUNT);
    ev.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-daily", "daily", "cron(0 1 * * ? *)"),
        schedule_pair("rule-weekly", "weekly", "cron(0 1 ? * MON *)"),
    ]);
    let result = evaluate_wbackup03(&ev);
    assert_eq!(result.id, CheckId::DuplicatePolicySchedules);
    assert!(matches!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::ScheduleValuesDistinct,
            threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
        })
    ));
    assert_eq!(
        result.evidence.occurrence_count,
        Some(DUPLICATE_SCHEDULE_COUNT)
    );
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert!(result.remediation.is_none());
}

#[test]
fn duplicate_schedules_protection_blocks_cleanup_guidance() {
    let mut ev = plan(DUPLICATE_SCHEDULE_COUNT);
    ev.protection = Observed::Known(ProtectionState::VaultLock);
    let result = evaluate_wbackup03(&ev);
    assert!(matches!(
        result.disposition,
        Disposition::Finding {
            class: FindingClass::Exclusion,
            reason: FindingReason::ProtectedResource,
        }
    ));
    assert!(result.remediation.is_none());
}

#[test]
fn duplicate_schedules_missing_evidence_is_not_assessed() {
    let mut ev = plan(DUPLICATE_SCHEDULE_COUNT);
    ev.schedule_pairs = Observed::Missing;
    assert!(matches!(
        evaluate_wbackup03(&ev).disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SchedulePairs
        ))
    ));

    let mut zero_count = plan(DUPLICATE_SCHEDULE_COUNT);
    zero_count.schedule_pairs = Observed::Known(Vec::new());
    assert!(matches!(
        evaluate_wbackup03(&zero_count).disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::ScheduleValuesDistinct,
            threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
        })
    ));

    let mut no_sched = plan(DUPLICATE_SCHEDULE_COUNT);
    no_sched.schedule_pairs = Observed::Known(vec![
        schedule_pair("rule-daily", "daily", "cron(0 1 * * ? *)"),
        schedule_pair("rule-weekly", "weekly", "cron(0 1 ? * MON *)"),
    ]);
    assert!(matches!(
        evaluate_wbackup03(&no_sched).disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::ScheduleValuesDistinct,
            threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
        })
    ));
    assert_eq!(
        evaluate_wbackup03(&no_sched).economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    let mut partial_entries = plan(DUPLICATE_SCHEDULE_COUNT);
    partial_entries.entries_complete = Observed::Known(false);
    assert!(matches!(
        evaluate_wbackup03(&partial_entries).disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage { .. })
    ));
}

#[test]
fn checks_are_isolated_per_subject_kind() {
    let ami_result = classify(CheckId::DuplicatePolicySchedules, &ami(WINDOW_END - 100));
    assert!(matches!(
        ami_result.disposition,
        Disposition::NoFinding(NoFindingReason::NotEligible)
    ));
    let plan_result = classify(CheckId::StaleAmiBackingChain, &plan(2));
    assert!(matches!(
        plan_result.disposition,
        Disposition::NoFinding(NoFindingReason::NotEligible)
    ));
    assert_eq!(
        evaluate_wbackup03(&ami(WINDOW_END - 100)).id,
        CheckId::StaleAmiBackingChain
    );
    assert_eq!(
        evaluate_wbackup03(&plan(2)).id,
        CheckId::DuplicatePolicySchedules
    );
}

#[test]
fn pack_dedup_is_one_item_per_subject_and_id() {
    let dup = plan(2);
    let pack = evaluate_pack(&[dup.clone(), dup.clone()]);
    assert_eq!(pack.len(), 1);
    let Some(duplicate_result) = pack.first() else {
        assert_eq!(pack.len(), 1);
        return;
    };
    assert_eq!(duplicate_result.id, CheckId::DuplicatePolicySchedules);

    let stale = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    let stale_pack = evaluate_pack(&[stale.clone(), stale]);
    assert_eq!(stale_pack.len(), 1);
    let Some(ami_result) = stale_pack.first() else {
        assert_eq!(stale_pack.len(), 1);
        return;
    };
    assert_eq!(ami_result.id, CheckId::StaleAmiBackingChain);

    let mut other = dup.clone();
    other.subject_id = "test:backup:us-east-1:backup-plan/dup-2".to_string();
    let pack2 = evaluate_pack(&[dup, other, ami(WINDOW_END - 100)]);
    assert_eq!(pack2.len(), 3);
}
#[test]
fn conflicting_pack_evidence_fails_closed_in_either_order() {
    let stale = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    let mut stale_missing_end = stale.clone();
    stale_missing_end.window_end_epoch_day = Observed::Missing;
    let duplicate = plan(DUPLICATE_SCHEDULE_COUNT);
    let mut duplicate_missing_count = duplicate.clone();
    duplicate_missing_count.schedule_pairs = Observed::Missing;

    for (valid, conflicting, id) in [
        (stale, stale_missing_end, CheckId::StaleAmiBackingChain),
        (
            duplicate,
            duplicate_missing_count,
            CheckId::DuplicatePolicySchedules,
        ),
    ] {
        let forward = evaluate_pack(&[valid.clone(), conflicting.clone()]);
        let reverse = evaluate_pack(&[conflicting.clone(), valid.clone()]);
        let recovered_after_conflict = evaluate_pack(&[valid.clone(), conflicting, valid]);
        assert_eq!(forward.len(), 1);
        assert_eq!(reverse.len(), 1);
        assert_eq!(recovered_after_conflict.len(), 1);
        let (Some(forward_result), Some(reverse_result), Some(recovered_result)) = (
            forward.first(),
            reverse.first(),
            recovered_after_conflict.first(),
        ) else {
            assert!(
                false,
                "one-result length assertions above establish each result exists"
            );
            return;
        };
        assert_eq!(forward_result.id, id);
        assert_eq!(forward_result, reverse_result);
        assert_eq!(forward_result, recovered_result);
        assert_eq!(
            forward_result.disposition,
            Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
        assert_eq!(
            forward_result.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        );
        assert!(!forward_result.evidence.newest_snapshot_present);
        assert_eq!(forward_result.evidence.newest_age_days, None);
        assert_eq!(forward_result.evidence.occurrence_count, None);
        assert!(forward_result.remediation.is_none());
    }
}

#[test]
fn rejected_case_immediately_after_valid_case_is_clean() {
    let stale = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    let mut stale_rejected = stale.clone();
    stale_rejected.window_end_epoch_day = Observed::Missing;

    let duplicate = plan(DUPLICATE_SCHEDULE_COUNT);
    let mut duplicate_rejected = duplicate.clone();
    duplicate_rejected.schedule_pairs = Observed::Missing;

    let cases = [
        (
            CheckId::StaleAmiBackingChain,
            stale,
            stale_rejected,
            ami(WINDOW_END),
            MissingField::ChainWindowEnd,
        ),
        (
            CheckId::DuplicatePolicySchedules,
            duplicate,
            duplicate_rejected,
            plan(DUPLICATE_SCHEDULE_COUNT - 1),
            MissingField::SchedulePairs,
        ),
    ];

    for (id, valid_ev, rejected_ev, counterexample_ev, missing_field) in cases {
        let valid = evaluate_wbackup03(&valid_ev);
        assert_eq!(valid.id, id);
        assert!(matches!(
            valid.disposition,
            Disposition::Finding {
                class: FindingClass::Waste,
                ..
            }
        ));
        match id {
            CheckId::StaleAmiBackingChain => assert_eq!(
                valid.economic_effect,
                EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
                )
            ),
            CheckId::DuplicatePolicySchedules => assert_eq!(
                valid.economic_effect,
                EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoBilledQuantityForScheduleCount
                )
            ),
        }

        let rejected = evaluate_wbackup03(&rejected_ev);
        assert_eq!(rejected.id, id);
        assert_eq!(
            rejected.disposition,
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(missing_field))
        );
        assert_eq!(
            rejected.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        );
        assert!(rejected.remediation.is_none());

        let counterexample = evaluate_wbackup03(&counterexample_ev);
        assert_eq!(counterexample.id, id);
        assert!(matches!(
            counterexample.disposition,
            Disposition::NoFinding(NoFindingReason::PredicateFalse { .. })
        ));
        assert_eq!(
            counterexample.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        );
        assert!(counterexample.remediation.is_none());

        let recovered = evaluate_wbackup03(&valid_ev);
        assert_eq!(recovered, valid);
    }
}

#[test]
fn stale_ami_has_no_pricing_authority_or_billed_quantity() {
    let result = evaluate_wbackup03(&ami(WINDOW_END - STALE_AMI_AGE_DAYS));
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
        )
    );
}

#[test]
fn duplicate_schedule_evidence_adapter_preserves_resource_identity_and_unpriced_result() {
    let evidence = Wbackup03Evidence {
        kind: ResourceKind::BackupPlan,
        subject_id: "test:backup:us-east-1:backup-plan/caller-proof".to_string(),
        window_start_epoch_day: Observed::Known(19_374),
        window_end_epoch_day: Observed::Known(19_404),
        newest_snapshot_epoch_day: Observed::Missing,
        ami_creation_epoch_days: Observed::Missing,
        live_launch_template_reference: Observed::Missing,
        chain_complete: Observed::Known(false),
        chain_nonempty: Observed::Known(false),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_pairs: Observed::Known(vec![
            BackupSchedulePair {
                rule_id: "rule-a".to_string(),
                active: Observed::Known(true),
                vault_id: "vault-primary".to_string(),
                resource_selector_id: "selector-production".to_string(),
                frequency: "daily".to_string(),
                expression: "cron(0 1 * * ? *)".to_string(),
                retention_days: 35,
            },
            BackupSchedulePair {
                rule_id: "rule-b".to_string(),
                active: Observed::Known(true),
                vault_id: "vault-primary".to_string(),
                resource_selector_id: "selector-production".to_string(),
                frequency: "daily".to_string(),
                expression: "cron(0 1 * * ? *)".to_string(),
                retention_days: 35,
            },
        ]),
        protection: Observed::Known(ProtectionState::Unprotected),
    };

    let result = evaluate_wbackup03(&evidence);

    assert_eq!(
        result,
        CheckResult {
            id: CheckId::DuplicatePolicySchedules,
            disposition: Disposition::Finding {
                class: FindingClass::Waste,
                reason: FindingReason::DuplicatePolicySchedules,
            },
            evidence: EvidenceSummary {
                subject_id: "test:backup:us-east-1:backup-plan/caller-proof".to_string(),
                newest_snapshot_present: false,
                newest_age_days: None,
                occurrence_count: Some(2),
            },
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoBilledQuantityForScheduleCount,
            ),
            remediation: Some(Remediation::OwnerReviewDuplicateSchedules),
        }
    );
}

#[test]
fn duplicate_schedules_are_configuration_hygiene_without_billed_quantity() {
    let ev = plan(DUPLICATE_SCHEDULE_COUNT);
    let result = evaluate_wbackup03(&ev);
    assert!(matches!(
        result.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::DuplicatePolicySchedules,
        }
    ));
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoBilledQuantityForScheduleCount)
    );
}

#[test]
fn unpriced_findings_cannot_be_projected_to_savings() {
    let ami_result = evaluate_wbackup03(&ami(WINDOW_END - STALE_AMI_AGE_DAYS));
    assert_eq!(
        ami_result.economic_effect,
        EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
        )
    );
    let duplicate_result = evaluate_wbackup03(&plan(DUPLICATE_SCHEDULE_COUNT));
    assert_eq!(
        duplicate_result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoBilledQuantityForScheduleCount)
    );
}

#[test]
fn rejected_subject_is_refused_and_recovers_cleanly() {
    let stale = ami(WINDOW_END - STALE_AMI_AGE_DAYS);
    let duplicate = plan(DUPLICATE_SCHEDULE_COUNT);
    let mut stale_rejected = stale.clone();
    stale_rejected.window_end_epoch_day = Observed::Missing;
    let mut duplicate_rejected = duplicate.clone();
    duplicate_rejected.schedule_pairs = Observed::Missing;

    for (id, valid_ev, rejected_ev, missing_field) in [
        (
            CheckId::StaleAmiBackingChain,
            stale,
            stale_rejected,
            MissingField::ChainWindowEnd,
        ),
        (
            CheckId::DuplicatePolicySchedules,
            duplicate,
            duplicate_rejected,
            MissingField::SchedulePairs,
        ),
    ] {
        let valid = evaluate_wbackup03(&valid_ev);
        assert_eq!(
            valid.economic_effect,
            match id {
                CheckId::StaleAmiBackingChain => EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote
                ),
                CheckId::DuplicatePolicySchedules => EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoBilledQuantityForScheduleCount
                ),
            }
        );
        let rejected = evaluate_wbackup03(&rejected_ev);
        assert_eq!(
            rejected.disposition,
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(missing_field))
        );
        assert_eq!(
            rejected.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        );
        assert_eq!(evaluate_wbackup03(&valid_ev), valid);
    }
}
