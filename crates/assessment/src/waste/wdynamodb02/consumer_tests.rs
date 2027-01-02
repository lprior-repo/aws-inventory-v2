#[test]
fn missing_deployed_digest_blocks_pricing_then_same_subject_recovers_through_consumer() {
    for (check, subject, valid_evidence) in [
        (
            CheckId::ExcessReadUnits,
            "tbl-digest-recovery-read",
            read_ev(10, 0, 1, 1),
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-digest-recovery-write",
            write_ev(10, 0, 1, 1),
        ),
    ] {
        let valid_input = input(check, subject, valid_evidence);
        let view_inputs = [valid_input.clone()];
        let findings = view_findings(&view_inputs);
        let keys = view_keys(&view_inputs);
        let refs: Vec<_> = findings.iter().collect();
        let view = view_for(&refs, &keys).expect("deployed fixture");
        let rates = DynamoDbRates::resolved(1);
        let valid = assess_dynamodb(&view, &request(vec![valid_input.clone()], rates));
        assert_eq!(valid.publication().len(), 1);
        assert_eq!(valid.priced_total_monthly_savings(), 7_300);
        let valid_recs = current_recommendations(&view, &valid);
        assert_eq!(valid_recs.len(), 1);

        let mut missing_digest = input(check, subject, valid_evidence);
        missing_digest.evidence.deployed_resource_digest = None;
        let rejected = assess_dynamodb(&view, &request(vec![missing_digest], rates));
        assert_eq!(
            rejected.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
        );
        assert!(rejected.publication().is_empty());
        assert_eq!(rejected.priced_total_monthly_savings(), 0);
        let rejected_recs = current_recommendations(&view, &rejected);
        assert_eq!(rejected_recs.len(), 1);
        assert_eq!(
            rejected_recs[0].outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingDeployedIdentity
            }
        );
        assert!(
            savings_input(
                &view,
                &rejected,
                &rejected_recs[0],
                &SavingsTerms {
                    amount: None,
                    currency: "USD",
                    billing_period: BillingPeriod::Monthly,
                },
            )
            .expect("missing identity cannot create savings input")
            .is_none()
        );

        let recovered = assess_dynamodb(&view, &request(vec![valid_input], rates));
        assert_eq!(recovered, valid);
        assert_eq!(current_recommendations(&view, &recovered), valid_recs);
    }
}

#[test]
fn mismatched_deployed_digest_is_rejected_then_same_subject_recovers() {
    let rates = DynamoDbRates::resolved(1);
    for (check, subject, evidence) in [
        (
            CheckId::ExcessReadUnits,
            "tbl-digest-mismatch-read",
            read_ev(10, 0, 1, 1),
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-digest-mismatch-write",
            write_ev(10, 0, 1, 1),
        ),
    ] {
        let accepted_input = input(check, subject, evidence);
        let view_inputs = [accepted_input.clone()];
        let findings = view_findings(&view_inputs);
        let keys = view_keys(&view_inputs);
        let refs: Vec<_> = findings.iter().collect();
        let view = view_for(&refs, &keys).expect("deployed fixture");
        let accepted = assess_dynamodb(&view, &request(vec![accepted_input.clone()], rates));
        assert_eq!(accepted.publication().len(), 1);
        assert_eq!(accepted.priced_total_monthly_savings(), 7_300);
        let accepted_recs = current_recommendations(&view, &accepted);
        assert_eq!(accepted_recs.len(), 1);

        let mut mismatched_input = accepted_input.clone();
        mismatched_input.evidence.deployed_resource_digest = Some([0xA5; 32]);
        let rejected = assess_dynamodb(&view, &request(vec![mismatched_input], rates));
        assert_eq!(
            rejected.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(rejected.publication().is_empty());
        assert_eq!(rejected.priced_total_monthly_savings(), 0);
        let rejected_recs = current_recommendations(&view, &rejected);
        assert_eq!(rejected_recs.len(), 1);
        assert_eq!(
            rejected_recs[0].outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::InvalidBinding,
            }
        );
        assert!(
            savings_input(
                &view,
                &rejected,
                &rejected_recs[0],
                &SavingsTerms {
                    amount: None,
                    currency: "USD",
                    billing_period: BillingPeriod::Monthly,
                },
            )
            .expect("mismatched identity cannot create savings input")
            .is_none()
        );

        let recovered = assess_dynamodb(&view, &request(vec![accepted_input], rates));
        assert_eq!(recovered, accepted);
        assert_eq!(current_recommendations(&view, &recovered), accepted_recs);
    }
}

#[test]
fn valid_then_rejected_then_recovered_publishes_no_stale_result() {
    let rates = DynamoDbRates::resolved(1);
    let missing_rates = DynamoDbRates {
        usd_micros_per_rcu_hour: None,
        usd_micros_per_wcu_hour: None,
    };
    for (check, subject, evidence, wrong_dimension) in [
        (
            CheckId::ExcessReadUnits,
            "tbl-read-recovery",
            read_ev(10, 0, 1, 1),
            write_ev(10, 0, 1, 1),
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-write-recovery",
            write_ev(10, 0, 1, 1),
            read_ev(10, 0, 1, 1),
        ),
    ] {
        let valid_input = input(check, subject, evidence);
        let view_inputs = [valid_input.clone()];
        let findings = view_findings(&view_inputs);
        let keys = view_keys(&view_inputs);
        let refs: Vec<_> = findings.iter().collect();
        let view = view_for(&refs, &keys).expect("view");
        let missing_field = input(
            check,
            subject,
            DynamoDbEvidence {
                provisioned_units: None,
                ..evidence
            },
        );
        let missing_interval = input(
            check,
            subject,
            DynamoDbEvidence {
                observation_hours: None,
                ..evidence
            },
        );
        let missing_lookback = input(
            check,
            subject,
            DynamoDbEvidence {
                lookback_hours: None,
                ..evidence
            },
        );
        let active = input(
            check,
            subject,
            DynamoDbEvidence {
                on_demand_billing: true,
                ..evidence
            },
        );
        let inner_wrong_dimension = input(check, subject, wrong_dimension);
        let adverse = [
            (
                missing_field,
                rates,
                Some(NotAssessedReason::MissingProvisionedUnits),
            ),
            (
                missing_interval,
                rates,
                Some(NotAssessedReason::MissingObservationHours),
            ),
            (
                missing_lookback,
                rates,
                Some(NotAssessedReason::MissingLookbackHours),
            ),
            (
                valid_input.clone(),
                missing_rates,
                Some(NotAssessedReason::MissingRate),
            ),
            (active, rates, None),
            (inner_wrong_dimension, rates, None),
        ];
        let valid = assess_dynamodb(&view, &request(vec![valid_input.clone()], rates));
        assert_eq!(valid.publication().len(), 1);
        assert_eq!(valid.priced_total_monthly_savings(), 7_300);
        let valid_recs = current_recommendations(&view, &valid);
        assert_eq!(valid_recs.len(), 1);

        for (rejected_input, rejected_rates, reason) in adverse {
            let rejected = assess_dynamodb(&view, &request(vec![rejected_input], rejected_rates));
            assert!(rejected.publication().is_empty());
            assert_eq!(rejected.priced_total_monthly_savings(), 0);
            let rejected_recs = current_recommendations(&view, &rejected);
            let Some(present_reason) = reason else {
                assert_eq!(
                    rejected.items()[0].classification,
                    Classification::NotEligible
                );
                assert!(rejected_recs.is_empty());
                let recovered = assess_dynamodb(&view, &request(vec![valid_input.clone()], rates));
                assert_eq!(recovered, valid);
                assert_eq!(current_recommendations(&view, &recovered), valid_recs);
                continue;
            };
            assert_eq!(
                rejected.items()[0].classification,
                Classification::NotAssessed(present_reason)
            );
            assert_eq!(rejected_recs.len(), 1);
            assert_eq!(
                rejected_recs[0].outcome,
                SavingsOutcome::NotPriced {
                    reason: present_reason
                }
            );
            assert!(
                savings_input(
                    &view,
                    &rejected,
                    &rejected_recs[0],
                    &SavingsTerms {
                        amount: None,
                        currency: "USD",
                        billing_period: BillingPeriod::Monthly,
                    },
                )
                .expect("explicit unpriced reason is not a CSV savings row")
                .is_none()
            );

            let recovered = assess_dynamodb(&view, &request(vec![valid_input.clone()], rates));
            assert_eq!(recovered, valid);
            assert_eq!(current_recommendations(&view, &recovered), valid_recs);
        }
    }
}

#[test]
fn unknown_selected_scope_blocks_dynamodb_pricing_and_recovers_for_both_policy_ids() {
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, Finding, ReasonCode,
    };

    for (check, subject, evidence) in [
        (
            CheckId::ExcessReadUnits,
            "tbl-unknown-scope-read",
            read_ev(10, 0, 1, 1),
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-unknown-scope-write",
            write_ev(10, 0, 1, 1),
        ),
    ] {
        let valid_input = input(check, subject, evidence);
        let inputs = [valid_input.clone()];
        let valid_findings = view_findings(&inputs);
        let keys = view_keys(&inputs);
        let valid_refs: Vec<_> = valid_findings.iter().collect();
        let valid_view = view_for(&valid_refs, &keys).expect("known-scope view");

        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context: EvidenceContext::unknown_scope(Eligibility::Eligible),
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        })
        .expect("valid unknown-scope evidence envelope");
        let unknown_finding = Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: check.finding_rule_id(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: SOURCE,
            evidence_reference: valid_input.binding.evidence_reference,
            period: valid_input.binding.period,
            envelope,
        })
        .expect("unknown-scope finding");
        let unknown_findings = [unknown_finding];
        let unknown_refs: Vec<_> = unknown_findings.iter().collect();
        let unknown_view = view_for(&unknown_refs, &keys).expect("unknown-scope view");
        let rates = DynamoDbRates::resolved(1);

        let accepted = assess_dynamodb(&valid_view, &request(vec![valid_input.clone()], rates));
        assert_eq!(accepted.publication().len(), 1);
        assert_eq!(accepted.priced_total_monthly_savings(), 7_300);
        let accepted_recommendations = current_recommendations(&valid_view, &accepted);
        assert_eq!(accepted_recommendations.len(), 1);
        assert_eq!(
            accepted_recommendations[0].outcome,
            SavingsOutcome::Priced {
                monthly_savings_micros: 7_300,
            }
        );
        assert_eq!(
            savings_input(
                &unknown_view,
                &accepted,
                &accepted_recommendations[0],
                &SavingsTerms {
                    amount: Some("0.007300"),
                    currency: "USD",
                    billing_period: BillingPeriod::Monthly,
                },
            ),
            Err(SavingsInputError::InvalidAmount)
        );

        let direct_batch = classify_batch(Some(&unknown_view), &[valid_input.clone()], rates, 10);
        assert_eq!(direct_batch.len(), 1);
        assert_eq!(
            direct_batch[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );

        let rejected = assess_dynamodb(&unknown_view, &request(vec![valid_input.clone()], rates));
        assert_eq!(
            rejected.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(rejected.publication().is_empty());
        assert_eq!(rejected.priced_total_monthly_savings(), 0);
        let rejected_recommendations = current_recommendations(&unknown_view, &rejected);
        assert_eq!(rejected_recommendations.len(), 1);
        assert_eq!(
            rejected_recommendations[0].outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::InvalidBinding,
            }
        );
        assert_eq!(
            savings_input(
                &unknown_view,
                &rejected,
                &rejected_recommendations[0],
                &SavingsTerms {
                    amount: None,
                    currency: "USD",
                    billing_period: BillingPeriod::Monthly,
                },
            ),
            Err(SavingsInputError::InvalidAmount)
        );

        let recovered = assess_dynamodb(&valid_view, &request(vec![valid_input], rates));
        assert_eq!(recovered, accepted);
        assert_eq!(
            current_recommendations(&valid_view, &recovered),
            accepted_recommendations
        );
    }
}
#[test]
fn default_resource_scope_cannot_publish_dynamodb_savings_for_either_policy() {
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, Finding, ReasonCode,
    };

    for (check, subject, evidence) in [
        (
            CheckId::ExcessReadUnits,
            "tbl-default-scope-read",
            read_ev(10, 0, 1, 1),
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-default-scope-write",
            write_ev(10, 0, 1, 1),
        ),
    ] {
        let valid_input = input(check, subject, evidence);
        let inputs = [valid_input.clone()];
        let valid_findings = view_findings(&inputs);
        let keys = view_keys(&inputs);
        let valid_refs: Vec<_> = valid_findings.iter().collect();
        let valid_view = view_for(&valid_refs, &keys).expect("eligible known-scope view");
        let rates = DynamoDbRates::resolved(1);

        let accepted = assess_dynamodb(&valid_view, &request(vec![valid_input.clone()], rates));
        assert_eq!(accepted.publication().len(), 1);
        assert_eq!(accepted.priced_total_monthly_savings(), 7_300);
        let accepted_recommendations = current_recommendations(&valid_view, &accepted);
        assert_eq!(accepted_recommendations.len(), 1);
        assert_eq!(
            accepted_recommendations[0].outcome,
            SavingsOutcome::Priced {
                monthly_savings_micros: 7_300,
            }
        );

        let default_envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::DefaultResource, b"aws/123456789012")
                .expect("valid default-resource context"),
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        })
        .expect("valid default-resource envelope");
        let default_finding = Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: check.finding_rule_id(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: SOURCE,
            evidence_reference: valid_input.binding.evidence_reference,
            period: valid_input.binding.period,
            envelope: default_envelope,
        })
        .expect("default-resource finding");
        let default_findings = [default_finding];
        let default_refs: Vec<_> = default_findings.iter().collect();
        let default_view = view_for_eligibility(&default_refs, &keys, Eligibility::DefaultResource)
            .expect("default-resource view");

        let rejected = assess_dynamodb(&default_view, &request(vec![valid_input.clone()], rates));
        assert_eq!(
            rejected.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(rejected.publication().is_empty());
        assert_eq!(rejected.priced_total_monthly_savings(), 0);
        let rejected_recommendations = current_recommendations(&default_view, &rejected);
        assert_eq!(rejected_recommendations.len(), 1);
        assert_eq!(
            rejected_recommendations[0].outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::InvalidBinding,
            }
        );
        assert_eq!(
            savings_input(
                &default_view,
                &rejected,
                &rejected_recommendations[0],
                &SavingsTerms {
                    amount: None,
                    currency: "USD",
                    billing_period: BillingPeriod::Monthly,
                },
            ),
            Err(SavingsInputError::InvalidAmount)
        );
        assert_eq!(
            savings_input(
                &default_view,
                &accepted,
                &accepted_recommendations[0],
                &SavingsTerms {
                    amount: Some("0.007300"),
                    currency: "USD",
                    billing_period: BillingPeriod::Monthly,
                },
            ),
            Err(SavingsInputError::InvalidAmount)
        );

        let recovered = assess_dynamodb(&valid_view, &request(vec![valid_input], rates));
        assert_eq!(recovered, accepted);
        assert_eq!(
            current_recommendations(&valid_view, &recovered),
            accepted_recommendations
        );
    }
}

#[test]
fn protection_and_retention_block_consumer_guidance_for_both_ids() {
    for (check, subject, evidence) in [
        (
            CheckId::ExcessReadUnits,
            "tbl-protected-read",
            read_ev(10, 0, 1, 1),
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-protected-write",
            write_ev(10, 0, 1, 1),
        ),
    ] {
        for (deletion_protected, point_in_time_recovery_enabled) in [(true, false), (false, true)] {
            let mut protected = input(check, subject, evidence);
            protected.deletion_protected = deletion_protected;
            protected.point_in_time_recovery_enabled = point_in_time_recovery_enabled;
            let inputs = [protected];
            let findings = view_findings(&inputs);
            let keys = view_keys(&inputs);
            let refs: Vec<_> = findings.iter().collect();
            let view = view_for(&refs, &keys).expect("view");
            let assessment =
                assess_dynamodb(&view, &request(inputs.to_vec(), DynamoDbRates::resolved(1)));
            assert_eq!(
                assessment.items()[0].classification,
                Classification::NotEligible
            );
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert!(current_recommendations(&view, &assessment).is_empty());
        }

        let unprotected = input(check, subject, evidence);
        let mut protected = unprotected.clone();
        protected.deletion_protected = true;
        for duplicate_inputs in [
            vec![unprotected.clone(), protected.clone()],
            vec![protected, unprotected.clone()],
        ] {
            let assessment =
                assess_authoritative(&request(duplicate_inputs, DynamoDbRates::resolved(1)));
            assert_eq!(assessment.items().len(), 1);
            assert_eq!(
                assessment.items()[0].classification,
                Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate)
            );
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
        }
    }
}

#[test]
fn conflicting_duplicate_write_evidence_is_rejected_through_consumer_and_recovers() {
    let check = CheckId::ExcessWriteUnits;
    let accepted_input = input(
        check,
        "tbl-conflicting-write-consumer",
        write_ev(10, 0, 1, 1),
    );
    let view_inputs = [accepted_input.clone()];
    let findings = view_findings(&view_inputs);
    let keys = view_keys(&view_inputs);
    let refs: Vec<_> = findings.iter().collect();
    let view = view_for(&refs, &keys).expect("deployed write finding");
    let rates = DynamoDbRates::resolved(1);

    let accepted = assess_dynamodb(&view, &request(vec![accepted_input.clone()], rates));
    assert_eq!(accepted.items().len(), 1);
    assert_eq!(accepted.items()[0].check, CheckId::ExcessWriteUnits);
    assert_eq!(
        accepted.items()[0].classification,
        Classification::Priced {
            monthly_savings: 7_300,
        }
    );
    assert_eq!(accepted.publication().len(), 1);
    let accepted_recommendations = current_recommendations(&view, &accepted);
    assert_eq!(accepted_recommendations.len(), 1);
    assert_eq!(accepted_recommendations[0].check, CheckId::ExcessWriteUnits);
    assert_eq!(
        accepted_recommendations[0].outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 7_300,
        }
    );

    let mut conflicting_input = accepted_input.clone();
    conflicting_input.evidence.consumed_units = Some(1);
    let conflicted = assess_dynamodb(
        &view,
        &request(vec![accepted_input.clone(), conflicting_input], rates),
    );
    assert_eq!(conflicted.items().len(), 1);
    assert_eq!(conflicted.items()[0].check, CheckId::ExcessWriteUnits);
    assert_eq!(
        conflicted.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate)
    );
    assert!(conflicted.publication().is_empty());
    assert_eq!(conflicted.priced_total_monthly_savings(), 0);
    let conflicted_recommendations = current_recommendations(&view, &conflicted);
    assert_eq!(conflicted_recommendations.len(), 1);
    assert_eq!(
        conflicted_recommendations[0].check,
        CheckId::ExcessWriteUnits
    );
    assert_eq!(
        conflicted_recommendations[0].outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::ConflictingDuplicate,
        }
    );
    assert!(
        savings_input(
            &view,
            &conflicted,
            &conflicted_recommendations[0],
            &SavingsTerms {
                amount: None,
                currency: "USD",
                billing_period: BillingPeriod::Monthly,
            },
        )
        .expect("conflicting evidence cannot reach savings publication")
        .is_none()
    );

    let recovered = assess_dynamodb(&view, &request(vec![accepted_input], rates));
    assert_eq!(recovered, accepted);
    assert_eq!(
        current_recommendations(&view, &recovered),
        accepted_recommendations
    );
}

#[test]
fn consumer_publishes_only_priced_and_reports_explicit_unpriced_reasons() {
    let inputs = vec![
        input(CheckId::ExcessReadUnits, "tbl-1", read_ev(10, 0, 1, 1)),
        input(CheckId::ExcessWriteUnits, "tbl-1", write_ev(10, 0, 1, 1)),
        input(
            CheckId::ExcessWriteUnits,
            "tbl-2",
            DynamoDbEvidence {
                on_demand_billing: true,
                ..write_ev(10, 0, 1, 1)
            },
        ),
    ];
    let assessment = assess_authoritative(&request(inputs, DynamoDbRates::resolved(1)));
    assert_eq!(assessment.items().len(), 3);
    assert_eq!(assessment.publication().len(), 2);
    assert_eq!(assessment.priced_total_monthly_savings(), 14_600);
    assert!(
        assessment
            .publication()
            .iter()
            .all(|r| matches!(r.classification, Classification::Priced { .. }))
    );
    let mixed_inputs = vec![
        input(CheckId::ExcessReadUnits, "tbl-1", read_ev(10, 0, 1, 1)),
        input(CheckId::ExcessWriteUnits, "tbl-1", write_ev(5, 0, 1, 1)),
        input(CheckId::ExcessReadUnits, "tbl-2", write_ev(10, 0, 1, 1)),
    ];
    let mixed_findings = view_findings(&mixed_inputs);
    let mixed_keys = view_keys(&mixed_inputs);
    let mixed_refs: Vec<_> = mixed_findings.iter().collect();
    let mixed_view = view_for(&mixed_refs, &mixed_keys).expect("mixed view");
    let mixed = assess_dynamodb(
        &mixed_view,
        &request(
            mixed_inputs,
            DynamoDbRates {
                usd_micros_per_rcu_hour: None,
                usd_micros_per_wcu_hour: None,
            },
        ),
    );
    assert_eq!(mixed.publication().len(), 0);
    assert_eq!(mixed.priced_total_monthly_savings(), 0);
    assert!(matches!(
        mixed.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    ));
    assert_eq!(
        mixed.items()[1].classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(mixed.items()[2].classification, Classification::NotEligible);
    let unpriced = current_recommendations(&mixed_view, &mixed);
    assert_eq!(unpriced.len(), 2);
    for recommendation in &unpriced {
        assert_eq!(
            recommendation.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingRate
            }
        );
        assert!(
            savings_input(
                &mixed_view,
                &mixed,
                recommendation,
                &SavingsTerms {
                    amount: None,
                    currency: "USD",
                    billing_period: BillingPeriod::Monthly,
                },
            )
            .expect("unpriced recommendation has an explicit reason, not savings")
            .is_none()
        );
    }
}
