use super::{
    AssessmentInput, CheckId, Classification, DMS_RATE, DMS_SOURCE, MAX_SUBJECT_BYTES,
    NotAssessedReason, OtherError, OtherEvidence, Protection, ResourceKind, THRESHOLD, TestResult,
    UnitRate, assert_class, classify, definition, dms_evidence, dms_input, evaluate, missing_rate,
    one, pipeline_evidence, pipeline_input, rate_for, scope_reason, scope_value,
};

// ---- 1..=80: positive controls -------------------------------------------
// Each control classifies one input through evaluate() and asserts the exact
// outcome, so kind gating, protection, scope, lookback, quantity, rate and
// threshold all stay in the exercised path.

#[test]
fn p001_dms_priced_above_threshold() -> TestResult {
    assert_class(
        dms_input("dms-pos-01", dms_evidence(0, 31, 24)),
        Classification::Priced {
            monthly_savings: 24 * DMS_RATE,
        },
    )
}

#[test]
fn p002_dms_only_its_own_id() -> TestResult {
    assert_eq!(
        classify(
            CheckId::StaleCodepipeline,
            dms_evidence(0, 45, 36),
            rate_for(CheckId::StaleCodepipeline)
        ),
        Classification::NotEligible
    );
    assert_class(
        dms_input("dms-pos-02", dms_evidence(0, 45, 36)),
        Classification::Priced {
            monthly_savings: 36 * DMS_RATE,
        },
    )
}

#[test]
fn p003_dms_zero_dependents_is_eligible() -> TestResult {
    assert_class(
        dms_input("dms-pos-03", dms_evidence(0, 60, 12)),
        Classification::Priced {
            monthly_savings: 12 * DMS_RATE,
        },
    )
}

#[test]
fn p004_dms_first_day_past_lookback_flags() -> TestResult {
    let lookback = definition(CheckId::UnusedDmsInstance).lookback_days;
    assert_class(
        dms_input("dms-pos-04", dms_evidence(0, lookback + 1, 12)),
        Classification::Priced {
            monthly_savings: 12 * DMS_RATE,
        },
    )
}

#[test]
fn p005_dms_units_are_instance_hours() -> TestResult {
    assert_eq!(
        definition(CheckId::UnusedDmsInstance).unit,
        "instance-hours/month"
    );
    Ok(())
}

#[test]
fn p006_dms_rate_is_unit_micros_and_prices_only_proven_hours() -> TestResult {
    assert_eq!(DMS_RATE, 12);
    assert_class(
        dms_input("dms-pos-06", dms_evidence(0, 60, 12)),
        Classification::Priced {
            monthly_savings: 12 * DMS_RATE,
        },
    )
}

#[test]
fn p007_dms_remediation_present() -> TestResult {
    assert!(
        definition(CheckId::UnusedDmsInstance)
            .remediation
            .contains("delete")
    );
    Ok(())
}

#[test]
fn p008_dms_source_is_dms_kind() -> TestResult {
    assert_eq!(
        definition(CheckId::UnusedDmsInstance).kind,
        ResourceKind::DmsReplicationInstance
    );
    assert_eq!(ResourceKind::DmsReplicationInstance.as_str(), DMS_SOURCE);
    Ok(())
}

#[test]
fn p009_dms_large_quantity_prices() -> TestResult {
    assert_class(
        dms_input("dms-pos-09", dms_evidence(0, 90, 744)),
        Classification::Priced {
            monthly_savings: 744 * DMS_RATE,
        },
    )
}

#[test]
fn p010_dms_signal_names_dependents() -> TestResult {
    assert!(
        definition(CheckId::UnusedDmsInstance)
            .signal
            .contains("dependent")
    );
    Ok(())
}

#[test]
fn p011_pipeline_threshold_is_its_own() -> TestResult {
    assert_eq!(definition(CheckId::StaleCodepipeline).threshold, THRESHOLD);
    Ok(())
}

#[test]
fn p011a_pipeline_unit_rate_is_unavailable() -> TestResult {
    assert_eq!(rate_for(CheckId::StaleCodepipeline).per_unit, None);
    Ok(())
}

#[test]
fn p011b_pipeline_unpriced_reason_is_explicit() -> TestResult {
    // No resolved rate: staleness is proven but the priced join stays
    // explicit, never fabricated.
    assert_class(
        AssessmentInput {
            rate: missing_rate(CheckId::StaleCodepipeline),
            ..pipeline_input("cp-pos-11", pipeline_evidence(0, 120))
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn p012_pipeline_only_its_own_id() -> TestResult {
    assert_eq!(
        classify(
            CheckId::UnusedDmsInstance,
            pipeline_evidence(0, 120),
            rate_for(CheckId::UnusedDmsInstance)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        one(AssessmentInput {
            rate: missing_rate(CheckId::StaleCodepipeline),
            ..pipeline_input("cp-pos-12", pipeline_evidence(0, 120))
        })?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p013_pipeline_source_is_pipeline_kind() -> TestResult {
    assert_eq!(
        definition(CheckId::StaleCodepipeline).kind,
        ResourceKind::CodepipelinePipeline
    );
    assert_eq!(
        ResourceKind::CodepipelinePipeline.as_str(),
        "AWS::CodePipeline::Pipeline"
    );
    Ok(())
}

#[test]
fn p014_pipeline_units_are_pipeline_months() -> TestResult {
    assert_eq!(
        definition(CheckId::StaleCodepipeline).unit,
        "pipeline-months/month"
    );
    Ok(())
}

#[test]
fn p015_pipeline_lookback_is_its_own() -> TestResult {
    assert_eq!(definition(CheckId::StaleCodepipeline).lookback_days, 90);
    assert_ne!(
        definition(CheckId::StaleCodepipeline).lookback_days,
        definition(CheckId::UnusedDmsInstance).lookback_days
    );
    Ok(())
}

#[test]
fn p016_pipeline_remediation_present() -> TestResult {
    assert!(
        definition(CheckId::StaleCodepipeline)
            .remediation
            .contains("delete")
    );
    Ok(())
}

#[test]
fn p017_pipeline_zero_executions_is_eligible() -> TestResult {
    assert_class(
        AssessmentInput {
            rate: missing_rate(CheckId::StaleCodepipeline),
            ..pipeline_input("cp-pos-17", pipeline_evidence(0, 120))
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn p018_pipeline_first_day_past_lookback_flags() -> TestResult {
    let lookback = definition(CheckId::StaleCodepipeline).lookback_days;
    assert_eq!(
        one(AssessmentInput {
            rate: missing_rate(CheckId::StaleCodepipeline),
            ..pipeline_input("cp-pos-18", pipeline_evidence(0, lookback + 1))
        })?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p019_thresholds_positive() -> TestResult {
    for check in CheckId::ALL {
        assert!(definition(check).threshold > 0);
    }
    Ok(())
}

#[test]
fn p020_lookbacks_positive() -> TestResult {
    for check in CheckId::ALL {
        assert!(definition(check).lookback_days > 0);
    }
    Ok(())
}

#[test]
fn p021_definitions_are_id_isolated() -> TestResult {
    let dms = definition(CheckId::UnusedDmsInstance);
    let pipeline = definition(CheckId::StaleCodepipeline);
    assert_ne!(dms.id, pipeline.id);
    assert_ne!(dms.unit, pipeline.unit);
    assert_ne!(dms.signal, pipeline.signal);
    Ok(())
}

#[test]
fn p022_stable_ids_are_prefixed() -> TestResult {
    for check in CheckId::ALL {
        assert!(check.as_str().starts_with("other."));
    }
    assert_eq!(
        CheckId::UnusedDmsInstance.as_str(),
        "other.unused_dms_instance"
    );
    assert_eq!(
        CheckId::StaleCodepipeline.as_str(),
        "other.stale_codepipeline"
    );
    Ok(())
}

#[test]
fn p023_ids_are_distinct_and_complete() -> TestResult {
    assert_eq!(CheckId::ALL.len(), 2);
    assert_ne!(
        CheckId::UnusedDmsInstance.as_str(),
        CheckId::StaleCodepipeline.as_str()
    );
    Ok(())
}

#[test]
fn p024_exclusions_mention_protection() -> TestResult {
    for check in CheckId::ALL {
        assert!(definition(check).exclusions.contains("protection"));
    }
    Ok(())
}

#[test]
fn p025_dms_priced_join_is_exact() -> TestResult {
    assert_class(
        dms_input("dms-pos-25", dms_evidence(0, 50, 40)),
        Classification::Priced {
            monthly_savings: 40 * DMS_RATE,
        },
    )
}

#[test]
fn p026_dms_idle_days_large_prices() -> TestResult {
    assert!(one(dms_input("dms-pos-26", dms_evidence(0, 365, 24)))?.is_priced());
    Ok(())
}

#[test]
fn p027_pipeline_idle_days_large_remain_unpriced() -> TestResult {
    assert_eq!(
        one(pipeline_input("cp-pos-27", pipeline_evidence(0, 400)))?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p028_dms_minimal_complete_evidence_prices() -> TestResult {
    assert_class(
        dms_input("dms-pos-28", dms_evidence(0, 31, 9)),
        Classification::Priced {
            monthly_savings: 9 * DMS_RATE,
        },
    )
}

#[test]
fn p029_pipeline_minimal_complete_evidence_does_not_claim_billing() -> TestResult {
    assert_eq!(
        one(pipeline_input("cp-pos-29", pipeline_evidence(0, 91)))?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p030_dms_check_does_not_read_pipeline_scope() -> TestResult {
    let evidence = OtherEvidence {
        executions_in_lookback: Some(7),
        ..dms_evidence(0, 40, 24)
    };
    assert!(one(dms_input("dms-pos-30", evidence))?.is_priced());
    Ok(())
}

#[test]
fn p031_pipeline_does_not_read_dms_scope() -> TestResult {
    let evidence = OtherEvidence {
        dependents: Some(7),
        ..pipeline_evidence(0, 120)
    };
    assert_eq!(
        one(pipeline_input("cp-pos-31", evidence))?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p032_subject_is_only_identity() -> TestResult {
    let evidence = dms_evidence(0, 50, 24);
    let report = evaluate(&[
        dms_input("arn:dms:a", evidence),
        dms_input("arn:dms:b", evidence),
    ])?;
    assert_eq!(report.items().len(), 2);
    Ok(())
}

#[test]
fn p033_two_checks_one_subject_coexist() -> TestResult {
    let report = evaluate(&[
        dms_input("shared-subject", dms_evidence(0, 50, 24)),
        pipeline_input("shared-subject", pipeline_evidence(0, 120)),
    ])?;
    assert_eq!(report.items().len(), 2);
    assert!(
        report
            .item_for(CheckId::UnusedDmsInstance, "shared-subject")
            .is_some()
    );
    let pipeline = report
        .item_for(CheckId::StaleCodepipeline, "shared-subject")
        .ok_or("pipeline item missing")?;
    assert_eq!(
        pipeline.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p034_dms_priced_multiplication_is_exact() -> TestResult {
    assert_class(
        dms_input("dms-pos-34", dms_evidence(0, 50, 1_000)),
        Classification::Priced {
            monthly_savings: 1_000 * DMS_RATE,
        },
    )
}

#[test]
fn p035_zero_dependents_is_proof_not_missing() -> TestResult {
    let zero = classify(
        CheckId::UnusedDmsInstance,
        dms_evidence(0, 50, 24),
        rate_for(CheckId::UnusedDmsInstance),
    );
    let missing = classify(
        CheckId::UnusedDmsInstance,
        OtherEvidence {
            dependents: None,
            ..dms_evidence(0, 50, 24)
        },
        rate_for(CheckId::UnusedDmsInstance),
    );
    assert_ne!(zero, missing);
    Ok(())
}

#[test]
fn p036_zero_executions_is_proof_not_missing() -> TestResult {
    let zero = classify(
        CheckId::StaleCodepipeline,
        pipeline_evidence(0, 120),
        missing_rate(CheckId::StaleCodepipeline),
    );
    let missing = classify(
        CheckId::StaleCodepipeline,
        OtherEvidence {
            executions_in_lookback: None,
            ..pipeline_evidence(0, 120)
        },
        missing_rate(CheckId::StaleCodepipeline),
    );
    assert_ne!(zero, missing);
    Ok(())
}

#[test]
fn p037_dms_savings_total_sums_priced_only() -> TestResult {
    let report = evaluate(&[
        dms_input("a", dms_evidence(0, 50, 10)),
        dms_input("b", dms_evidence(0, 50, 5)),
        dms_input("c", dms_evidence(0, 50, 1)),
    ])?;
    assert_eq!(report.unpriced_count(), 2);
    assert_eq!(report.savings_total()?, 10 * DMS_RATE);
    Ok(())
}

#[test]
fn p038_pipeline_savings_total_ignores_unpriced() -> TestResult {
    let report = evaluate(&[
        AssessmentInput {
            rate: missing_rate(CheckId::StaleCodepipeline),
            ..pipeline_input("a", pipeline_evidence(0, 120))
        },
        dms_input("b", dms_evidence(0, 50, 10)),
    ])?;
    assert_eq!(report.unpriced_count(), 1);
    assert_eq!(report.savings_total()?, 10 * DMS_RATE);
    Ok(())
}

#[test]
fn p039_rate_values_are_positive() -> TestResult {
    assert!(DMS_RATE > 0);
    Ok(())
}

#[test]
fn p040_dms_one_unit_over_threshold_flags() -> TestResult {
    assert!(
        one(dms_input(
            "dms-pos-40",
            dms_evidence(0, 50, THRESHOLD / DMS_RATE + 1)
        ))?
        .is_priced()
    );
    Ok(())
}

#[test]
fn p041_pipeline_at_threshold_is_unknown_without_published_unit() -> TestResult {
    assert_eq!(
        one(AssessmentInput {
            rate: missing_rate(CheckId::StaleCodepipeline),
            ..pipeline_input("cp-pos-41", pipeline_evidence(0, 120))
        })?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p042_dms_evidence_scope_zero_and_days_stale() -> TestResult {
    let evidence = dms_evidence(0, 90, 24);
    assert_eq!(scope_value(CheckId::UnusedDmsInstance, evidence), Some(0));
    assert!(
        evidence
            .last_activity_days_ago
            .ok_or("DMS activity interval missing")?
            > definition(CheckId::UnusedDmsInstance).lookback_days
    );
    Ok(())
}

#[test]
fn p043_pipeline_evidence_scope_zero_and_days_stale() -> TestResult {
    let evidence = pipeline_evidence(0, 400);
    assert_eq!(scope_value(CheckId::StaleCodepipeline, evidence), Some(0));
    assert!(
        evidence
            .last_activity_days_ago
            .ok_or("pipeline activity interval missing")?
            > definition(CheckId::StaleCodepipeline).lookback_days
    );
    Ok(())
}

#[test]
fn p044_dms_missing_scope_reason_is_dependency() -> TestResult {
    assert_eq!(
        scope_reason(CheckId::UnusedDmsInstance),
        NotAssessedReason::MissingDependencyScope
    );
    Ok(())
}

#[test]
fn p045_pipeline_missing_scope_reason_is_observation() -> TestResult {
    assert_eq!(
        scope_reason(CheckId::StaleCodepipeline),
        NotAssessedReason::MissingObservation
    );
    Ok(())
}

#[test]
fn p046_dms_idle_just_under_double_lookback() -> TestResult {
    let lookback = definition(CheckId::UnusedDmsInstance).lookback_days;
    assert!(
        one(dms_input(
            "dms-pos-46",
            dms_evidence(0, lookback * 2 - 1, 24)
        ))?
        .is_priced()
    );
    Ok(())
}

#[test]
fn p047_pipeline_idle_just_under_double_lookback_remains_unpriced() -> TestResult {
    let lookback = definition(CheckId::StaleCodepipeline).lookback_days;
    assert_eq!(
        one(pipeline_input(
            "cp-pos-47",
            pipeline_evidence(0, lookback * 2 - 1)
        ))?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p048_dms_protection_none_not_blocked() -> TestResult {
    assert!(!Protection::None.blocks());
    assert!(!one(dms_input("dms-pos-48", dms_evidence(0, 50, 24)))?.is_blocked());
    Ok(())
}

#[test]
fn p049_pipeline_protection_none_not_blocked() -> TestResult {
    assert!(!one(pipeline_input("cp-pos-49", pipeline_evidence(0, 120)))?.is_blocked());
    Ok(())
}

#[test]
fn p050_dms_item_preserves_evidence() -> TestResult {
    let report = evaluate(&[dms_input("dms-pos-50", dms_evidence(0, 50, 24))])?;
    let item = report
        .item_for(CheckId::UnusedDmsInstance, "dms-pos-50")
        .ok_or("missing")?;
    assert_eq!(item.evidence().dependents, Some(0));
    assert_eq!(item.evidence().billed_quantity, 24);
    Ok(())
}

#[test]
fn p051_pipeline_item_preserves_unpriced_reason() -> TestResult {
    let input = AssessmentInput {
        rate: missing_rate(CheckId::StaleCodepipeline),
        ..pipeline_input("cp-pos-51", pipeline_evidence(0, 120))
    };
    let report = evaluate(&[input])?;
    let item = report
        .item_for(CheckId::StaleCodepipeline, "cp-pos-51")
        .ok_or("missing")?;
    assert_eq!(item.rate().check, CheckId::StaleCodepipeline);
    assert_eq!(item.rate().per_unit, None);
    assert_eq!(
        item.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p052_dms_below_threshold_cost_still_reported() -> TestResult {
    assert_class(
        dms_input("dms-pos-52", dms_evidence(0, 40, THRESHOLD / DMS_RATE - 1)),
        Classification::BelowThreshold {
            monthly_cost: (THRESHOLD / DMS_RATE - 1) * DMS_RATE,
        },
    )
}

#[test]
fn p053_two_items_counted() -> TestResult {
    let report = evaluate(&[
        dms_input("a", dms_evidence(0, 50, 24)),
        pipeline_input("b", pipeline_evidence(0, 120)),
    ])?;
    assert_eq!(report.items().len(), 2);
    Ok(())
}

#[test]
fn p054_dms_missing_rate_is_not_assessed_not_zero() -> TestResult {
    assert_eq!(
        classify(
            CheckId::UnusedDmsInstance,
            dms_evidence(0, 50, 24),
            missing_rate(CheckId::UnusedDmsInstance)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p055_pipeline_wrong_rate_id_not_joined() -> TestResult {
    assert_eq!(
        classify(
            CheckId::StaleCodepipeline,
            pipeline_evidence(0, 120),
            rate_for(CheckId::UnusedDmsInstance)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p056_dms_negative_rate_invalid() -> TestResult {
    assert_eq!(
        classify(
            CheckId::UnusedDmsInstance,
            dms_evidence(0, 50, 24),
            UnitRate::test_rate(CheckId::UnusedDmsInstance, Some(-1))
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    Ok(())
}

#[test]
fn p057_either_side_holds_concrete_priced() -> TestResult {
    // Priced implies savings == cost, cost > 0 and cost >= threshold.
    let outcome = one(dms_input("dms-pos-57", dms_evidence(0, 50, 24)))?;
    match outcome {
        Classification::Priced { monthly_savings } => {
            assert_eq!(monthly_savings, 24 * DMS_RATE);
            assert!(monthly_savings >= THRESHOLD && monthly_savings > 0);
            Ok(())
        }
        _ => Err("expected priced".into()),
    }
}

#[test]
fn p058_either_side_holds_concrete_below() -> TestResult {
    let outcome = one(dms_input("dms-pos-58", dms_evidence(0, 40, 8)))?;
    match outcome {
        Classification::BelowThreshold { monthly_cost } => {
            assert_eq!(monthly_cost, 8 * DMS_RATE);
            assert!(monthly_cost < THRESHOLD);
            Ok(())
        }
        _ => Err("expected below threshold".into()),
    }
}

#[test]
fn p059_dms_zero_billed_quantity_is_zero_not_savings() -> TestResult {
    assert_class(
        dms_input("dms-pos-59", dms_evidence(0, 90, 0)),
        Classification::BelowThreshold { monthly_cost: 0 },
    )
}

#[test]
fn p060_pipeline_stale_first_day_past_lookback_still_unpriced() -> TestResult {
    assert_eq!(
        one(pipeline_input("cp-pos-60", pipeline_evidence(0, 91)))?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p061_dms_priced_never_negative() -> TestResult {
    assert!(one(dms_input("dms-pos-61", dms_evidence(0, 50, 24)))?.monthly_savings() >= 0);
    Ok(())
}

#[test]
fn p062_dms_large_billed_quantity_no_overflow() -> TestResult {
    assert!(one(dms_input("dms-pos-62", dms_evidence(0, 50, 1_000_000_000)))?.is_priced());
    Ok(())
}

#[test]
fn p063_pipeline_large_quantity_never_implies_price() -> TestResult {
    assert_eq!(
        one(pipeline_input("cp-pos-63", pipeline_evidence(0, 400)))?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p064_dms_overflow_fails_closed() -> TestResult {
    let evidence = OtherEvidence {
        billed_quantity: i128::MAX,
        ..dms_evidence(0, 90, 0)
    };
    assert_class(
        dms_input("dms-pos-64", evidence),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    )
}

#[test]
fn p065_dms_remediation_names_confirmation_step() -> TestResult {
    assert!(
        definition(CheckId::UnusedDmsInstance)
            .remediation
            .contains("confirming")
    );
    Ok(())
}

#[test]
fn p066_pipeline_remediation_names_stages() -> TestResult {
    assert!(
        definition(CheckId::StaleCodepipeline)
            .remediation
            .contains("stages")
    );
    Ok(())
}

#[test]
fn p067_dms_exclusions_name_dependents() -> TestResult {
    assert!(
        definition(CheckId::UnusedDmsInstance)
            .exclusions
            .contains("dependent")
    );
    Ok(())
}

#[test]
fn p068_pipeline_exclusions_name_executions() -> TestResult {
    assert!(
        definition(CheckId::StaleCodepipeline)
            .exclusions
            .contains("execution")
    );
    Ok(())
}

#[test]
fn p069_dms_signal_is_table_truth() -> TestResult {
    assert!(
        definition(CheckId::UnusedDmsInstance)
            .signal
            .contains("lookback")
    );
    Ok(())
}

#[test]
fn p070_pipeline_signal_is_table_truth() -> TestResult {
    assert!(
        definition(CheckId::StaleCodepipeline)
            .signal
            .contains("lookback")
    );
    Ok(())
}

#[test]
fn p071_dms_priced_savings_equal_monthly_cost() -> TestResult {
    assert_class(
        dms_input("dms-pos-71", dms_evidence(0, 50, 100)),
        Classification::Priced {
            monthly_savings: 100 * DMS_RATE,
        },
    )
}

#[test]
fn p072_pipeline_without_price_has_no_savings() -> TestResult {
    assert_class(
        AssessmentInput {
            rate: missing_rate(CheckId::StaleCodepipeline),
            ..pipeline_input("cp-pos-72", pipeline_evidence(0, 120))
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn p073_two_ids_never_share_one_row() -> TestResult {
    let report = evaluate(&[
        dms_input("s", dms_evidence(0, 50, 24)),
        pipeline_input("s", pipeline_evidence(0, 120)),
        dms_input("s", dms_evidence(0, 50, 24)),
    ])?;
    assert_eq!(report.items().len(), 2);
    assert_eq!(report.savings_total()?, 24 * DMS_RATE);
    assert_eq!(
        report
            .item_for(CheckId::StaleCodepipeline, "s")
            .ok_or("pipeline assessment missing")?
            .classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p074_exact_duplicate_collapses_to_one_item_per_check_id() -> TestResult {
    let dms = dms_input("dup", dms_evidence(0, 50, 24));
    let pipeline = pipeline_input("dup", pipeline_evidence(0, 120));
    let report = evaluate(&[dms.clone(), dms, pipeline.clone(), pipeline])?;
    assert_eq!(report.items().len(), 2);
    assert_eq!(report.savings_total()?, 24 * DMS_RATE);
    let dms_item = report
        .item_for(CheckId::UnusedDmsInstance, "dup")
        .ok_or("DMS duplicate missing")?;
    let pipeline_item = report
        .item_for(CheckId::StaleCodepipeline, "dup")
        .ok_or("pipeline duplicate missing")?;
    assert_eq!(dms_item.check(), CheckId::UnusedDmsInstance);
    assert_eq!(pipeline_item.check(), CheckId::StaleCodepipeline);
    assert_eq!(
        pipeline_item.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn p075_conflicting_duplicate_rejected() -> TestResult {
    let first = dms_input("dup", dms_evidence(0, 50, 24));
    let second = dms_input("dup", dms_evidence(0, 50, 48));
    assert_eq!(
        evaluate(&[first, second]),
        Err(OtherError::ConflictingDuplicate)
    );
    Ok(())
}

#[test]
fn p076_conflicting_rate_duplicate_rejected() -> TestResult {
    let first = dms_input("dup", dms_evidence(0, 50, 24));
    let second = AssessmentInput {
        rate: missing_rate(CheckId::UnusedDmsInstance),
        ..first
    };
    assert_eq!(
        evaluate(&[first, second]),
        Err(OtherError::ConflictingDuplicate)
    );
    Ok(())
}

#[test]
fn p077_empty_subject_rejected() -> TestResult {
    assert_eq!(
        evaluate(&[dms_input("", dms_evidence(0, 50, 24))]),
        Err(OtherError::EmptySubject)
    );
    Ok(())
}

#[test]
fn p078_too_long_subject_rejected() -> TestResult {
    let subject = "s".repeat(MAX_SUBJECT_BYTES + 1);
    assert!(matches!(
        evaluate(&[dms_input(&subject, dms_evidence(0, 50, 24))]),
        Err(OtherError::SubjectTooLong { .. })
    ));
    Ok(())
}

#[test]
fn p079_max_subject_accepted() -> TestResult {
    let subject = "s".repeat(MAX_SUBJECT_BYTES);
    assert!(one(dms_input(&subject, dms_evidence(0, 50, 24)))?.is_priced());
    Ok(())
}

#[test]
fn p080_savings_total_overflow_fails_closed() -> TestResult {
    let rate = UnitRate::test_rate(CheckId::UnusedDmsInstance, Some(1));
    let report = evaluate(&[
        AssessmentInput {
            rate: rate.clone(),
            ..dms_input("a", dms_evidence(0, 90, i128::MAX))
        },
        AssessmentInput {
            rate,
            ..dms_input("b", dms_evidence(0, 90, i128::MAX))
        },
    ])?;
    assert_eq!(report.savings_total(), Err(OtherError::SavingsOverflow));
    Ok(())
}
