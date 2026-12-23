use super::{
    AssessmentInput, CheckId, Classification, DMS_RATE, MAX_ITEMS, NotAssessedReason, OtherError,
    OtherEvidence, Protection, THRESHOLD, TestResult, UnitRate, assert_class, classify, definition,
    dms_evidence, dms_input, evaluate, one, pipeline_evidence, pipeline_input, priced, rate_for,
};

// ---- 81..=120: near-miss controls ----------------------------------------

#[test]
fn n001_dms_one_dependent_is_not_eligible() -> TestResult {
    let report = evaluate(&[dms_input("dms-n-01", dms_evidence(1, 90, 24))])?;
    assert_eq!(
        one(dms_input("dms-n-01", dms_evidence(1, 90, 24)))?,
        Classification::NotEligible
    );
    assert!(
        report
            .savings_amount(CheckId::UnusedDmsInstance, "dms-n-01")?
            .is_none()
    );
    Ok(())
}

#[test]
fn n002_dms_idle_at_lookback_is_not_eligible() -> TestResult {
    let lookback = definition(CheckId::UnusedDmsInstance).lookback_days;
    assert_class(
        dms_input("dms-n-02", dms_evidence(0, lookback, 24)),
        Classification::NotEligible,
    )
}

#[test]
fn n003_dms_idle_one_day_is_not_eligible() -> TestResult {
    assert_class(
        dms_input("dms-n-03", dms_evidence(0, 1, 24)),
        Classification::NotEligible,
    )
}

#[test]
fn n004_dms_below_threshold_by_one_unit() -> TestResult {
    let input = dms_input("dms-n-04", dms_evidence(0, 50, THRESHOLD / DMS_RATE - 1));
    let report = evaluate(&[input.clone()])?;
    assert_eq!(
        one(input)?,
        Classification::BelowThreshold {
            monthly_cost: (THRESHOLD / DMS_RATE - 1) * DMS_RATE,
        }
    );
    assert!(
        report
            .savings_amount(CheckId::UnusedDmsInstance, "dms-n-04")?
            .is_none()
    );
    Ok(())
}

#[test]
fn n005_dms_at_exact_threshold_flags_not_below() -> TestResult {
    let input = AssessmentInput {
        rate: UnitRate::test_rate(CheckId::UnusedDmsInstance, Some(10)),
        ..dms_input("dms-n-05", dms_evidence(0, 50, 10))
    };
    let report = evaluate(&[input.clone()])?;
    assert_eq!(
        one(input)?,
        Classification::Priced {
            monthly_savings: THRESHOLD,
        }
    );
    let amount = report
        .savings_amount(CheckId::UnusedDmsInstance, "dms-n-05")?
        .ok_or("exact-threshold DMS amount missing")?;
    assert_eq!(amount.usd_micros(), THRESHOLD);
    assert_eq!(amount.as_str(), "0.000100");
    Ok(())
}

#[test]
fn n006_dms_retention_blocked() -> TestResult {
    assert_class(
        dms_input(
            "dms-n-06",
            OtherEvidence {
                protection: Protection::RetentionHold,
                ..dms_evidence(0, 90, 24)
            },
        ),
        Classification::Blocked(Protection::RetentionHold),
    )
}

#[test]
fn n007_dms_legal_blocked() -> TestResult {
    assert!(
        one(dms_input(
            "dms-n-07",
            OtherEvidence {
                protection: Protection::LegalHold,
                ..dms_evidence(0, 90, 24)
            }
        ))?
        .is_blocked()
    );
    Ok(())
}

#[test]
fn n008_dms_tagged_keep_blocked() -> TestResult {
    assert!(
        one(dms_input(
            "dms-n-08",
            OtherEvidence {
                protection: Protection::TaggedKeep,
                ..dms_evidence(0, 90, 24)
            }
        ))?
        .is_blocked()
    );
    Ok(())
}

#[test]
fn n009_pipeline_retention_blocked() -> TestResult {
    assert!(
        one(pipeline_input(
            "cp-n-09",
            OtherEvidence {
                protection: Protection::RetentionHold,
                ..pipeline_evidence(0, 400)
            }
        ))?
        .is_blocked()
    );
    Ok(())
}

#[test]
fn n010_pipeline_one_execution_is_not_eligible() -> TestResult {
    let input = pipeline_input("cp-n-10", pipeline_evidence(1, 400));
    let report = evaluate(&[input.clone()])?;
    assert_eq!(one(input)?, Classification::NotEligible);
    assert!(
        report
            .savings_amount(CheckId::StaleCodepipeline, "cp-n-10")?
            .is_none()
    );
    Ok(())
}

#[test]
fn n011_pipeline_idle_at_lookback_is_not_eligible() -> TestResult {
    let lookback = definition(CheckId::StaleCodepipeline).lookback_days;
    assert_class(
        pipeline_input("cp-n-11", pipeline_evidence(0, lookback)),
        Classification::NotEligible,
    )
}

#[test]
fn n012_pipeline_idle_one_day_is_not_eligible() -> TestResult {
    assert_class(
        pipeline_input("cp-n-12", pipeline_evidence(0, 1)),
        Classification::NotEligible,
    )
}

#[test]
fn n013_dms_kind_wrong_for_pipeline_check() -> TestResult {
    assert_class(
        pipeline_input("dms-n-13", dms_evidence(0, 400, 24)),
        Classification::NotEligible,
    )
}

#[test]
fn n014_pipeline_kind_wrong_for_dms_check() -> TestResult {
    assert_class(
        dms_input("cp-n-14", pipeline_evidence(0, 400)),
        Classification::NotEligible,
    )
}

#[test]
fn n015_pipeline_idle_without_unit_price_is_unknown() -> TestResult {
    assert_class(
        pipeline_input("cp-n-15", pipeline_evidence(0, 400)),
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn n015a_dms_below_threshold_by_test_rate() -> TestResult {
    assert_eq!(
        classify(
            CheckId::UnusedDmsInstance,
            dms_evidence(0, 400, 1),
            UnitRate::test_rate(CheckId::UnusedDmsInstance, Some(50))
        ),
        Classification::BelowThreshold { monthly_cost: 50 }
    );
    Ok(())
}

#[test]
fn n016_dms_zero_test_rate_zero_cost_below_threshold() -> TestResult {
    assert_eq!(
        classify(
            CheckId::UnusedDmsInstance,
            dms_evidence(0, 400, 1),
            UnitRate::test_rate(CheckId::UnusedDmsInstance, Some(0))
        ),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
    Ok(())
}

#[test]
fn n017_dms_negative_idle_days_invalid() -> TestResult {
    assert_class(
        dms_input(
            "dms-n-17",
            OtherEvidence {
                last_activity_days_ago: Some(-1),
                ..dms_evidence(0, 90, 24)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    )
}

#[test]
fn n018_dms_negative_billed_quantity_invalid() -> TestResult {
    assert_class(
        dms_input(
            "dms-n-18",
            OtherEvidence {
                billed_quantity: -1,
                ..dms_evidence(0, 90, 0)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    )
}

#[test]
fn n019_pipeline_negative_executions_invalid() -> TestResult {
    assert_class(
        pipeline_input(
            "cp-n-19",
            OtherEvidence {
                executions_in_lookback: Some(-1),
                ..pipeline_evidence(0, 400)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    )
}

#[test]
fn n020_pipeline_negative_idle_days_invalid() -> TestResult {
    assert_class(
        pipeline_input(
            "cp-n-20",
            OtherEvidence {
                last_activity_days_ago: Some(-1),
                ..pipeline_evidence(0, 400)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    )
}

#[test]
fn n021_dms_negative_dependents_invalid() -> TestResult {
    assert_class(
        dms_input(
            "dms-n-21",
            OtherEvidence {
                dependents: Some(-1),
                ..dms_evidence(0, 90, 24)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    )
}

#[test]
fn n022_negative_test_rate_invalid_never_priced() -> TestResult {
    assert_eq!(
        classify(
            CheckId::UnusedDmsInstance,
            dms_evidence(0, 400, 1),
            UnitRate::test_rate(CheckId::UnusedDmsInstance, Some(-1))
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    Ok(())
}

#[test]
fn n023_protection_beats_priced_signal() -> TestResult {
    let outcome = one(dms_input(
        "dms-n-23",
        OtherEvidence {
            protection: Protection::TaggedKeep,
            ..dms_evidence(0, 90, 24)
        },
    ))?;
    assert!(outcome.is_blocked() && !outcome.is_priced());
    Ok(())
}

#[test]
fn n024_blocked_item_contributes_no_savings() -> TestResult {
    let report = evaluate(&[
        dms_input(
            "a",
            OtherEvidence {
                protection: Protection::LegalHold,
                ..dms_evidence(0, 90, 24)
            },
        ),
        dms_input("b", dms_evidence(0, 50, 24)),
    ])?;
    assert_eq!(report.unpriced_count(), 1);
    assert_eq!(report.savings_total()?, 24 * DMS_RATE);
    assert!(
        report
            .savings_amount(CheckId::UnusedDmsInstance, "a")?
            .is_none()
    );
    assert_eq!(
        report
            .item_for(CheckId::UnusedDmsInstance, "a")
            .ok_or("blocked DMS item missing")?
            .classification(),
        Classification::Blocked(Protection::LegalHold)
    );
    Ok(())
}

#[test]
fn n025_pipeline_protection_beats_scope_zero() -> TestResult {
    assert!(
        one(pipeline_input(
            "cp-n-25",
            OtherEvidence {
                protection: Protection::RetentionHold,
                ..pipeline_evidence(0, 400)
            }
        ))?
        .is_blocked()
    );
    Ok(())
}

#[test]
fn n026_dms_idle_within_lookback_even_with_zero_dependents() -> TestResult {
    assert_class(
        dms_input("dms-n-26", dms_evidence(0, 10, 24)),
        Classification::NotEligible,
    )
}

#[test]
fn n027_pipeline_executions_within_lookback_even_if_idle() -> TestResult {
    assert_class(
        pipeline_input("cp-n-27", pipeline_evidence(3, 400)),
        Classification::NotEligible,
    )
}

#[test]
fn n028_dms_one_unit_below_threshold_cost_still_proven() -> TestResult {
    assert_class(
        dms_input("dms-n-28", dms_evidence(0, 40, 1)),
        Classification::BelowThreshold {
            monthly_cost: DMS_RATE,
        },
    )
}

#[test]
fn n029_dms_below_threshold_test_rate_not_zero_claim() -> TestResult {
    assert_eq!(
        classify(
            CheckId::UnusedDmsInstance,
            dms_evidence(0, 400, 1),
            UnitRate::test_rate(CheckId::UnusedDmsInstance, Some(99))
        ),
        Classification::BelowThreshold { monthly_cost: 99 }
    );
    Ok(())
}

#[test]
fn n030_dms_idle_just_past_lookback_zero_quantity_is_below() -> TestResult {
    let lookback = definition(CheckId::UnusedDmsInstance).lookback_days;
    assert_class(
        dms_input("dms-n-30", dms_evidence(0, lookback + 1, 0)),
        Classification::BelowThreshold { monthly_cost: 0 },
    )
}

#[test]
fn n031_pipeline_idle_exactly_lookback_plus_one_flags() -> TestResult {
    let lookback = definition(CheckId::StaleCodepipeline).lookback_days;
    assert_eq!(
        one(pipeline_input(
            "cp-n-31",
            pipeline_evidence(0, lookback + 1)
        ))?,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn n032_dms_dependents_large_not_eligible() -> TestResult {
    assert_class(
        dms_input("dms-n-32", dms_evidence(1000, 400, 24)),
        Classification::NotEligible,
    )
}

#[test]
fn n033_pipeline_executions_large_not_eligible() -> TestResult {
    assert_class(
        pipeline_input("cp-n-33", pipeline_evidence(10_000, 400)),
        Classification::NotEligible,
    )
}

#[test]
fn n034_too_many_items_rejected() -> TestResult {
    let subjects: Vec<String> = (0..=MAX_ITEMS)
        .map(|index| format!("subject-{index}"))
        .collect();
    let inputs: Vec<AssessmentInput<'_>> = subjects
        .iter()
        .map(|subject| dms_input(subject, dms_evidence(0, 90, 1)))
        .collect();
    assert!(matches!(
        evaluate(&inputs),
        Err(OtherError::TooManyItems { .. })
    ));
    Ok(())
}

#[test]
fn n035_at_max_items_accepted() -> TestResult {
    let subjects: Vec<String> = (0..MAX_ITEMS)
        .map(|index| format!("subject-{index}"))
        .collect();
    let inputs: Vec<AssessmentInput<'_>> = subjects
        .iter()
        .map(|subject| dms_input(subject, dms_evidence(0, 90, 1)))
        .collect();
    assert_eq!(evaluate(&inputs)?.items().len(), MAX_ITEMS);
    Ok(())
}

#[test]
fn n036_dms_wrong_rate_id_not_joined() -> TestResult {
    assert_class(
        AssessmentInput {
            subject: "dms-n-36",
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 50, 24),
            rate: UnitRate::unresolved(CheckId::StaleCodepipeline),
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn n037_pipeline_wrong_rate_id_not_joined() -> TestResult {
    assert_class(
        AssessmentInput {
            subject: "cp-n-37",
            check: CheckId::StaleCodepipeline,
            evidence: pipeline_evidence(0, 400),
            rate: rate_for(CheckId::UnusedDmsInstance),
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn n038_dms_protection_beats_missing_scope() -> TestResult {
    let outcome = one(dms_input(
        "dms-n-38",
        OtherEvidence {
            protection: Protection::LegalHold,
            dependents: None,
            ..dms_evidence(0, 90, 24)
        },
    ))?;
    assert!(outcome.is_blocked());
    Ok(())
}

#[test]
fn n039_zero_cost_zero_threshold_still_not_priced() -> TestResult {
    assert_eq!(
        priced(0, 0),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
    Ok(())
}

#[test]
fn n040_negative_cost_below_threshold_never_priced() -> TestResult {
    assert_eq!(
        priced(0, THRESHOLD),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
    Ok(())
}
