use super::{
    AssessmentInput, CheckId, Classification, DMS_RATE, NotAssessedReason, OtherEvidence,
    PIPELINE_RATE, Protection, ResourceKind, TestResult, UnitRate, assert_class, dms_evidence,
    dms_input, evaluate, missing_rate, one, pipeline_evidence, pipeline_input, scope_value,
};

// ---- 121..=160: insufficient-evidence controls ---------------------------

#[test]
fn i001_dms_dependents_missing_is_unknown_not_zero() -> TestResult {
    assert_class(
        dms_input(
            "dms-i-01",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
    )
}

#[test]
fn i002_dms_dependents_missing_no_savings_claim() -> TestResult {
    let outcome = one(dms_input(
        "dms-i-02",
        OtherEvidence {
            dependents: None,
            ..dms_evidence(0, 90, 24)
        },
    ))?;
    assert!(!outcome.is_priced() && outcome.monthly_savings() == 0);
    Ok(())
}

#[test]
fn i003_dms_idle_missing_no_savings_claim() -> TestResult {
    assert_class(
        dms_input(
            "dms-i-03",
            OtherEvidence {
                last_activity_days_ago: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )
}

#[test]
fn i004_pipeline_executions_missing_no_savings_claim() -> TestResult {
    assert_class(
        pipeline_input(
            "cp-i-04",
            OtherEvidence {
                executions_in_lookback: None,
                ..pipeline_evidence(0, 400)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )
}

#[test]
fn i005_dms_rate_missing_no_savings_claim() -> TestResult {
    assert_class(
        AssessmentInput {
            subject: "dms-i-05",
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 50, 24),
            rate: missing_rate(CheckId::UnusedDmsInstance),
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn i006_pipeline_rate_missing_no_savings_claim() -> TestResult {
    assert_class(
        AssessmentInput {
            subject: "cp-i-06",
            check: CheckId::StaleCodepipeline,
            evidence: pipeline_evidence(0, 400),
            rate: missing_rate(CheckId::StaleCodepipeline),
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn i007_dms_all_fields_missing_no_savings_claim() -> TestResult {
    let evidence = OtherEvidence {
        resource_kind: ResourceKind::DmsReplicationInstance,
        dependents: None,
        executions_in_lookback: None,
        last_activity_days_ago: None,
        billed_quantity: 0,
        protection: Protection::None,
    };
    assert_class(
        dms_input("dms-i-07", evidence),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
    )
}

#[test]
fn i008_pipeline_all_fields_missing_no_savings_claim() -> TestResult {
    let evidence = OtherEvidence {
        resource_kind: ResourceKind::CodepipelinePipeline,
        dependents: None,
        executions_in_lookback: None,
        last_activity_days_ago: None,
        billed_quantity: 0,
        protection: Protection::None,
    };
    assert_class(
        pipeline_input("cp-i-08", evidence),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )
}

#[test]
fn i009_unknown_is_not_invalid_quantity() -> TestResult {
    assert_ne!(
        one(dms_input(
            "dms-i-09",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 24)
            }
        ))?,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    Ok(())
}

#[test]
fn i010_pipeline_unknown_is_not_proof_of_completion() -> TestResult {
    assert!(
        !one(pipeline_input(
            "cp-i-10",
            OtherEvidence {
                executions_in_lookback: None,
                ..pipeline_evidence(0, 400)
            }
        ))?
        .is_priced()
    );
    Ok(())
}

#[test]
fn i011_partial_evidence_one_field_missing_is_unpriced() -> TestResult {
    assert!(
        !one(dms_input(
            "dms-i-11",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 24)
            }
        ))?
        .is_priced()
    );
    Ok(())
}

#[test]
fn i012_partial_evidence_pipeline_unpriced() -> TestResult {
    assert!(
        !one(pipeline_input(
            "cp-i-12",
            OtherEvidence {
                executions_in_lookback: None,
                ..pipeline_evidence(0, 400)
            }
        ))?
        .is_priced()
    );
    Ok(())
}

#[test]
fn i013_missing_never_defaults_to_zero_scope() -> TestResult {
    let evidence = OtherEvidence {
        dependents: None,
        ..dms_evidence(0, 90, 24)
    };
    assert_eq!(scope_value(CheckId::UnusedDmsInstance, evidence), None);
    Ok(())
}

#[test]
fn i014_missing_pipeline_scope_never_defaults_to_zero() -> TestResult {
    let evidence = OtherEvidence {
        executions_in_lookback: None,
        ..pipeline_evidence(0, 400)
    };
    assert_eq!(scope_value(CheckId::StaleCodepipeline, evidence), None);
    Ok(())
}

#[test]
fn i015_unpriced_items_counted() -> TestResult {
    let report = evaluate(&[
        dms_input(
            "a",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        dms_input(
            "b",
            OtherEvidence {
                last_activity_days_ago: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        dms_input("c", dms_evidence(0, 50, 24)),
    ])?;
    assert_eq!(report.unpriced_count(), 2);
    Ok(())
}

#[test]
fn i016_missing_idle_is_near_miss_not_zero() -> TestResult {
    assert_ne!(
        one(dms_input(
            "dms-i-16",
            OtherEvidence {
                last_activity_days_ago: None,
                ..dms_evidence(0, 90, 24)
            }
        ))?,
        Classification::NotEligible
    );
    Ok(())
}

#[test]
fn i017_missing_pipeline_idle_is_near_miss_not_zero() -> TestResult {
    assert_ne!(
        one(pipeline_input(
            "cp-i-17",
            OtherEvidence {
                last_activity_days_ago: None,
                ..pipeline_evidence(0, 400)
            }
        ))?,
        Classification::NotEligible
    );
    Ok(())
}

#[test]
fn i018_unpriced_total_contributes_nothing() -> TestResult {
    let report = evaluate(&[
        dms_input(
            "a",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 0)
            },
        ),
        dms_input(
            "b",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 0)
            },
        ),
    ])?;
    assert_eq!(report.savings_total()?, 0);
    assert_eq!(report.unpriced_count(), 2);
    Ok(())
}

#[test]
fn i019_wrong_kind_with_missing_scope_is_kind_gate_first() -> TestResult {
    assert_class(
        dms_input(
            "dms-i-19",
            OtherEvidence {
                dependents: None,
                ..pipeline_evidence(0, 400)
            },
        ),
        Classification::NotEligible,
    )
}

#[test]
fn i020_pipeline_wrong_kind_kind_gate_first() -> TestResult {
    assert_class(
        pipeline_input(
            "cp-i-20",
            OtherEvidence {
                executions_in_lookback: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        Classification::NotEligible,
    )
}

#[test]
fn i021_missing_rate_after_all_evidence_present() -> TestResult {
    assert_class(
        AssessmentInput {
            subject: "dms-i-21",
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 90, 24),
            rate: missing_rate(CheckId::UnusedDmsInstance),
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn i022_pipeline_missing_rate_not_zero_rate() -> TestResult {
    // None is not Some(0): a zero rate would silently price 0.
    assert_class(
        AssessmentInput {
            subject: "cp-i-22",
            check: CheckId::StaleCodepipeline,
            evidence: pipeline_evidence(0, 400),
            rate: missing_rate(CheckId::StaleCodepipeline),
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn i023_dms_missing_scope_with_missing_rate_reports_scope() -> TestResult {
    // The scope gate fires before the rate gate.
    assert_class(
        AssessmentInput {
            subject: "dms-i-23",
            check: CheckId::UnusedDmsInstance,
            evidence: OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 24)
            },
            rate: missing_rate(CheckId::UnusedDmsInstance),
        },
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
    )
}

#[test]
fn i024_pipeline_missing_scope_with_missing_rate_reports_observation() -> TestResult {
    assert_class(
        AssessmentInput {
            subject: "cp-i-24",
            check: CheckId::StaleCodepipeline,
            evidence: OtherEvidence {
                executions_in_lookback: None,
                ..pipeline_evidence(0, 400)
            },
            rate: missing_rate(CheckId::StaleCodepipeline),
        },
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )
}

#[test]
fn i025_dms_zero_quantity_with_missing_rate_not_priced() -> TestResult {
    assert_class(
        AssessmentInput {
            subject: "dms-i-25",
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 90, 0),
            rate: missing_rate(CheckId::UnusedDmsInstance),
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn i026_pipeline_never_fabricates_pipeline_month_rate() -> TestResult {
    // The pipeline check joins only its own resolved rate; DMS's is never reused.
    assert_class(
        AssessmentInput {
            subject: "cp-i-26",
            check: CheckId::StaleCodepipeline,
            evidence: pipeline_evidence(0, 400),
            rate: UnitRate::test_rate(CheckId::UnusedDmsInstance, Some(DMS_RATE)),
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn i027_dms_never_fabricates_instance_hour_rate() -> TestResult {
    assert_class(
        AssessmentInput {
            subject: "dms-i-27",
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 90, 24),
            rate: UnitRate::test_rate(CheckId::StaleCodepipeline, Some(PIPELINE_RATE)),
        },
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    )
}

#[test]
fn i028_unpriced_never_emits_negative_savings() -> TestResult {
    let report = evaluate(&[
        dms_input(
            "a",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        pipeline_input(
            "b",
            OtherEvidence {
                executions_in_lookback: None,
                ..pipeline_evidence(0, 400)
            },
        ),
    ])?;
    assert_eq!(report.savings_total()?, 0);
    for item in report.items() {
        assert!(!item.classification().is_priced());
        assert!(item.classification().monthly_savings() >= 0);
    }
    Ok(())
}

#[test]
fn i029_dms_missing_idle_reports_observation_reason() -> TestResult {
    assert_class(
        dms_input(
            "dms-i-29",
            OtherEvidence {
                last_activity_days_ago: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )
}

#[test]
fn i030_pipeline_missing_executions_reports_observation_reason() -> TestResult {
    assert_class(
        pipeline_input(
            "cp-i-30",
            OtherEvidence {
                executions_in_lookback: None,
                ..pipeline_evidence(0, 400)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )
}

#[test]
fn i031_dms_missing_scope_reports_dependency_reason() -> TestResult {
    assert_class(
        dms_input(
            "dms-i-31",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
    )
}

#[test]
fn i032_all_insufficient_items_fail_closed() -> TestResult {
    let report = evaluate(&[
        dms_input(
            "a",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        dms_input(
            "b",
            OtherEvidence {
                last_activity_days_ago: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        AssessmentInput {
            rate: missing_rate(CheckId::UnusedDmsInstance),
            ..dms_input("c", dms_evidence(0, 90, 24))
        },
        pipeline_input(
            "d",
            OtherEvidence {
                executions_in_lookback: None,
                ..pipeline_evidence(0, 400)
            },
        ),
        pipeline_input(
            "e",
            OtherEvidence {
                last_activity_days_ago: None,
                ..pipeline_evidence(0, 400)
            },
        ),
    ])?;
    assert_eq!(report.savings_total()?, 0);
    assert_eq!(report.unpriced_count(), 5);
    Ok(())
}

#[test]
fn i033_dms_unknown_scope_with_unknown_idle_no_claim() -> TestResult {
    assert_class(
        dms_input(
            "dms-i-33",
            OtherEvidence {
                dependents: None,
                last_activity_days_ago: None,
                ..dms_evidence(0, 90, 24)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
    )
}

#[test]
fn i034_pipeline_unknown_scope_with_unknown_idle_no_claim() -> TestResult {
    assert_class(
        pipeline_input(
            "cp-i-34",
            OtherEvidence {
                executions_in_lookback: None,
                last_activity_days_ago: None,
                ..pipeline_evidence(0, 400)
            },
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    )
}

#[test]
fn i035_missing_scope_is_not_blocked_or_eligible() -> TestResult {
    let outcome = one(dms_input(
        "dms-i-35",
        OtherEvidence {
            dependents: None,
            ..dms_evidence(0, 90, 24)
        },
    ))?;
    assert!(!outcome.is_blocked());
    assert_ne!(outcome, Classification::NotEligible);
    Ok(())
}

#[test]
fn i036_pipeline_missing_scope_is_not_blocked_or_eligible() -> TestResult {
    let outcome = one(pipeline_input(
        "cp-i-36",
        OtherEvidence {
            executions_in_lookback: None,
            ..pipeline_evidence(0, 400)
        },
    ))?;
    assert!(!outcome.is_blocked());
    assert_ne!(outcome, Classification::NotEligible);
    Ok(())
}

#[test]
fn i037_dms_missing_scope_never_defaults_to_zero_claim() -> TestResult {
    assert_ne!(
        one(dms_input(
            "dms-i-37",
            OtherEvidence {
                dependents: None,
                ..dms_evidence(0, 90, 24)
            }
        ))?,
        Classification::Priced { monthly_savings: 0 }
    );
    Ok(())
}

#[test]
fn i038_dms_missing_rate_never_defaults_to_zero_claim() -> TestResult {
    assert_ne!(
        one(AssessmentInput {
            subject: "dms-i-38",
            check: CheckId::UnusedDmsInstance,
            evidence: dms_evidence(0, 90, 24),
            rate: missing_rate(CheckId::UnusedDmsInstance),
        })?,
        Classification::Priced { monthly_savings: 0 }
    );
    Ok(())
}

#[test]
fn i039_insufficient_pipeline_rate_never_prices_quantity() -> TestResult {
    assert!(
        !one(AssessmentInput {
            subject: "cp-i-39",
            check: CheckId::StaleCodepipeline,
            evidence: pipeline_evidence(0, 400),
            rate: missing_rate(CheckId::StaleCodepipeline),
        })?
        .is_priced()
    );
    Ok(())
}

#[test]
fn i040_all_unpriced_reasons_are_distinct_and_explicit() -> TestResult {
    assert_ne!(
        NotAssessedReason::MissingDependencyScope,
        NotAssessedReason::MissingObservation
    );
    assert_ne!(
        NotAssessedReason::MissingRate,
        NotAssessedReason::InvalidRate
    );
    assert_ne!(
        NotAssessedReason::InvalidQuantity,
        NotAssessedReason::ArithmeticOverflow
    );
    Ok(())
}
