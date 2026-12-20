use super::*;
#[test]
fn positive_ml_subjects_isolate_their_ids() {
    let policy = MlPolicy::default_policy();
    let rates = MlRates::resolved(1);
    let vol = notebook_ev(true, 10, 45);
    assert_eq!(
        classify(CheckId::UnattachedNotebookStorage, vol, policy, rates),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(CheckId::ExpiredTrainingArtifact, vol, policy, rates),
        Classification::NotEligible
    );
    let cl = artifact_ev(true, 90, 24, 45);
    assert_eq!(
        classify(CheckId::ExpiredTrainingArtifact, cl, policy, rates),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    assert_eq!(
        classify(CheckId::UnattachedNotebookStorage, cl, policy, rates),
        Classification::NotEligible
    );
    assert_eq!(
        CheckId::UnattachedNotebookStorage.as_str(),
        "wml03.unattached_notebook_storage"
    );
    assert_eq!(
        CheckId::ExpiredTrainingArtifact.as_str(),
        "wml03.expired_training_artifact"
    );
    assert_eq!(
        CheckId::UnattachedNotebookStorage.source_unit(),
        ("sagemaker:DescribeNotebookInstance+CloudWatch", "GiB-month")
    );
    assert_eq!(
        CheckId::ExpiredTrainingArtifact.source_unit(),
        ("sagemaker:DescribeTrainingJob", "byte-month")
    );
}

#[test]
fn threshold_exact_and_either_side() {
    let policy = MlPolicy::default_policy();
    let rates = MlRates::resolved(1);
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 10, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 9, 45),
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 9 }
    );
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 11, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 11
        }
    );
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 90, 24, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 90, 23, 45),
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 23 }
    );
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 90, 25, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 25
        }
    );
    assert_eq!(
        threshold_classification(10, 10),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        threshold_classification(9, 10),
        Classification::BelowThreshold { monthly_cost: 9 }
    );
    assert_eq!(
        threshold_classification(-1, 10),
        Classification::BelowThreshold { monthly_cost: -1 }
    );
}

#[test]
fn duplicate_evidence_yields_one_item_per_subject_and_id() {
    let inputs = vec![
        notebook_input("ml-notebook-1", 10),
        notebook_input("ml-notebook-1", 99),
        artifact_input("ml-artifact-1", 24),
        artifact_input("ml-artifact-1", 50),
        notebook_input("ml-notebook-2", 10),
    ];
    let authoritative = vec![
        notebook_input("ml-notebook-1", 10),
        artifact_input("ml-artifact-1", 24),
        notebook_input("ml-notebook-2", 10),
    ];
    let assessment = assess_against(&request(inputs, MlRates::resolved(1)), &authoritative);
    let results = assessment.items();
    assert_eq!(results.len(), 3);
    let v1 = results.iter().find(|r| {
        r.binding.resource.id.as_str() == "ml-notebook-1"
            && r.check == CheckId::UnattachedNotebookStorage
    });
    assert!(matches!(
        v1.map(|r| r.classification),
        Some(Classification::Priced {
            monthly_savings: 10
        })
    ));
    let c1 = results.iter().find(|r| {
        r.binding.resource.id.as_str() == "ml-artifact-1"
            && r.check == CheckId::ExpiredTrainingArtifact
    });
    assert!(matches!(
        c1.map(|r| r.classification),
        Some(Classification::Priced {
            monthly_savings: 24
        })
    ));
}

#[test]
fn missing_rate_is_not_assessed_with_no_savings() {
    let rates = MlRates {
        rate_per_unit: None,
    };
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 10, 45),
            MlPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 90, 24, 45),
            MlPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn missing_observation_is_not_assessed() {
    for age_days in [29, 45] {
        for artifact_age_days in [0, 1, 90] {
            assert_eq!(
                classify(
                    CheckId::ExpiredTrainingArtifact,
                    artifact_ev(false, artifact_age_days, 24, age_days),
                    MlPolicy::default_policy(),
                    MlRates::resolved(1)
                ),
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );
        }
    }
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 10, 29),
            MlPolicy::default_policy(),
            MlRates {
                rate_per_unit: None
            }
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, -1, 24, 29),
            MlPolicy::default_policy(),
            MlRates::resolved(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
}

#[test]
fn active_counterexamples_are_not_eligible() {
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(false, 10, 45),
            MlPolicy::default_policy(),
            MlRates::resolved(1)
        ),
        Classification::NotEligible
    );
    let mut active_artifact = artifact_ev(true, 120, 24, 45);
    active_artifact.artifact_active = true;
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            active_artifact,
            MlPolicy::default_policy(),
            MlRates::resolved(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            notebook_ev(true, 10, 45),
            MlPolicy::default_policy(),
            MlRates::resolved(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            artifact_ev(true, 90, 24, 45),
            MlPolicy::default_policy(),
            MlRates::resolved(1)
        ),
        Classification::NotEligible
    );
}

#[test]
fn artifact_expiration_requires_real_observed_age_at_horizon() {
    let policy = MlPolicy::default_policy();
    let rates = MlRates::resolved(1);
    // Absent observation: unknown, never priced, regardless of age evidence.
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(false, 90, 24, 45),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    // Just under the 90-day horizon: hygiene flag alone does not price.
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 89, 24, 45),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    // On the horizon: expired, priced on the proven quantity.
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 90, 24, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    // Over the horizon: expired, priced on the proven quantity.
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 91, 24, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    // Age-0 evidence with a zero horizon is priced only because the
    // observed age genuinely meets the configured horizon, not by default.
    let zero_horizon = MlPolicy {
        artifact_retention_days: 0,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 0, 24, 45),
            zero_horizon,
            rates
        ),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 0, 24, 45),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    // Negative horizon is invalid policy: unknown, no savings.
    let negative_horizon = MlPolicy {
        artifact_retention_days: -1,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 91, 24, 45),
            negative_horizon,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    // Invalid (negative) observed age stays not-assessed before any gate.
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, -1, 24, 91),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
}

#[test]
fn retention_blocks_guidance_including_adjacent_and_invalid() {
    let policy = MlPolicy::default_policy();
    let rates = MlRates::resolved(1);
    // age 29 < retention 30 => blocked; adjacent age 30 => eligible.
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 10, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 10, 30),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(
            CheckId::ExpiredTrainingArtifact,
            artifact_ev(true, 90, 24, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    // invalid adjacent values: negative age or negative retention.
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 10, -1),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    );
    let bad_policy = MlPolicy {
        retention_days: -1,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 10, 30),
            bad_policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    let zero_policy = MlPolicy {
        retention_days: 0,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 10, 0),
            zero_policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
}

#[test]
fn negative_or_overflowing_quantities_are_invalid() {
    let policy = MlPolicy::default_policy();
    let rates = MlRates::resolved(1);
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, -1, 45),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_rate = MlRates {
        rate_per_unit: Some(-2),
    };
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 10, 45),
            policy,
            negative_rate
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let huge = MlRates {
        rate_per_unit: Some(i128::MAX),
    };
    assert_eq!(
        classify(
            CheckId::UnattachedNotebookStorage,
            notebook_ev(true, 2, 45),
            policy,
            huge
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

