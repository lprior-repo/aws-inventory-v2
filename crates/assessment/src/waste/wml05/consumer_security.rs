fn assert_same_id_transfer_denied<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &WmlAssessment,
) -> TestResult<()> {
    assert!(current_recommendations(view, assessment).is_empty());
    let finding = view
        .sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .next()
        .copied()
        .ok_or("bound victim finding")?;
    let forged = SavingsRecommendation {
        check: CheckId::UnusedInferenceComponent,
        finding,
        outcome: SavingsOutcome::Priced {
            monthly_savings_micros: 10,
        },
    };
    assert_eq!(
        savings_input(
            view,
            assessment,
            &forged,
            Some("0.000010"),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    Ok(())
}

#[test]
fn unsupported_catalog_rate_never_authorizes_usd_consumer_projection() -> TestResult<()> {
    let input = component_input("ic-unsupported", 10)?;
    let key = input.binding.resource.clone();
    let expected_evidence_reference = input.binding.evidence_reference;
    let expected_period = input.binding.period;
    let finding = wml_finding_for_input(&input)?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let assessment = assess_wml(&view, &request(vec![input], WmlRates::unsupported()));

    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment
            .items()
            .first()
            .ok_or("assessment item missing")?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    let current = current_recommendations(&view, &assessment);
    assert_eq!(current.len(), 1);
    let recommendation = current
        .first()
        .ok_or("MissingRate recommendation missing")?;
    assert_eq!(recommendation.check, CheckId::UnusedInferenceComponent);
    assert_eq!(recommendation.subject_id(), "ic-unsupported");
    assert_eq!(
        recommendation.evidence_reference(),
        expected_evidence_reference
    );
    assert_eq!(recommendation.evidence_period(), expected_period);
    assert_eq!(
        recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    assert_eq!(recommendation.priced_monthly_savings_micros(), None);
    assert_eq!(priced_amount_text(recommendation), None);
    assert!(
        savings_input(
            &view,
            &assessment,
            recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            recommendation,
            Some("0.000010"),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    Ok(())
}

#[test]
fn retained_resources_never_project_savings_without_valid_pricing() -> TestResult<()> {
    for (check, kind, subject, source, evidence) in [
        (
            CheckId::UnusedInferenceComponent,
            "AWS::SageMaker::InferenceComponent",
            "ic-retained-unpriced",
            "cw://sagemaker",
            component_ev(true, 0, 10, 14, 29),
        ),
        (
            CheckId::OverprovisionedVectorCapacity,
            "AWS::OpenSearch::Index",
            "vi-retained-unpriced",
            "cw://vectors",
            vector_ev(true, 5, 24, 14, 29),
        ),
    ] {
        let unsupported_input = captured_input(check, kind, subject, source, 32, 18, evidence)?;
        let unsupported_finding = wml_finding_for_input(&unsupported_input)?;
        let unsupported_keys = [unsupported_input.binding.resource.clone()];
        let unsupported_findings = [&unsupported_finding];
        let unsupported_view = view_for(&unsupported_findings, &unsupported_keys)?;
        let unsupported_assessment = assess_wml(
            &unsupported_view,
            &request(vec![unsupported_input], WmlRates::unsupported()),
        );
        assert_eq!(unsupported_assessment.items().len(), 1);
        assert_eq!(
            unsupported_assessment.items()[0].classification,
            Classification::NotEligible
        );
        assert!(unsupported_assessment.publication().is_empty());
        assert_eq!(unsupported_assessment.priced_total_monthly_savings(), 0);
        assert!(recommendations(&unsupported_view, &unsupported_assessment).is_empty());
        assert!(current_recommendations(&unsupported_view, &unsupported_assessment).is_empty());

        let boundary_input = captured_input(
            check,
            kind,
            subject,
            source,
            34,
            20,
            WmlEvidence {
                age_days: 30,
                ..evidence
            },
        )?;
        let boundary_finding = wml_finding_for_input(&boundary_input)?;
        let boundary_keys = [boundary_input.binding.resource.clone()];
        let boundary_findings = [&boundary_finding];
        let boundary_view = view_for(&boundary_findings, &boundary_keys)?;
        for rate in [-1, i128::MAX] {
            let input = captured_input(
                check,
                kind,
                subject,
                source,
                35,
                21,
                WmlEvidence {
                    age_days: 30,
                    ..evidence
                },
            )?;
            let finding = wml_finding_for_input(&input)?;
            let keys = [input.binding.resource.clone()];
            let findings = [&finding];
            let view = view_for(&findings, &keys)?;
            let prior_assessment = assess_wml(
                &view,
                &WmlRequest {
                    inputs: vec![input.clone()],
                    rates: WmlRates::test_rate(1),
                    policy: WmlPolicy {
                        retention_days: 0,
                        ..WmlPolicy::default_policy()
                    },
                },
            );
            let prior_recommendation = current_recommendations(&view, &prior_assessment)
                .into_iter()
                .next()
                .ok_or("prior boundary recommendation missing")?;
            let rejected = assess_wml(&view, &request(vec![input], WmlRates::test_rate(rate)));
            assert_eq!(
                rejected.items()[0].classification,
                if rate < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                } else {
                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                }
            );
            assert!(rejected.publication().is_empty());
            assert_eq!(rejected.priced_total_monthly_savings(), 0);
            assert_eq!(current_recommendations(&view, &rejected).len(), 1);
            assert_eq!(
                savings_input(
                    &view,
                    &rejected,
                    &prior_recommendation,
                    Some(if check == CheckId::UnusedInferenceComponent {
                        "0.000010"
                    } else {
                        "0.000024"
                    }),
                    "USD",
                    BillingPeriod::Monthly,
                ),
                Err(SavingsInputError::InvalidAmount)
            );
        }
        let recovered = assess_wml(
            &boundary_view,
            &request(vec![boundary_input], WmlRates::test_rate(1)),
        );
        assert_eq!(recovered.publication().len(), 1);
        assert_eq!(current_recommendations(&boundary_view, &recovered).len(), 1);

        for rate in [-1, i128::MAX] {
            let input = captured_input(check, kind, subject, source, 33, 19, evidence)?;
            let finding = wml_finding_for_input(&input)?;
            let keys = [input.binding.resource.clone()];
            let findings = [&finding];
            let view = view_for(&findings, &keys)?;
            let prior_assessment = assess_wml(
                &view,
                &WmlRequest {
                    inputs: vec![input.clone()],
                    rates: WmlRates::test_rate(1),
                    policy: WmlPolicy {
                        retention_days: 0,
                        ..WmlPolicy::default_policy()
                    },
                },
            );
            let prior_recommendation = current_recommendations(&view, &prior_assessment)
                .into_iter()
                .next()
                .ok_or("prior priced recommendation missing")?;
            let rejected = assess_wml(
                &view,
                &WmlRequest {
                    inputs: vec![input],
                    rates: WmlRates::test_rate(rate),
                    policy: WmlPolicy::default_policy(),
                },
            );
            assert_eq!(rejected.items().len(), 1);
            assert_eq!(
                rejected.items()[0].classification,
                Classification::NotEligible
            );
            assert!(rejected.publication().is_empty());
            assert_eq!(rejected.priced_total_monthly_savings(), 0);
            assert!(recommendations(&view, &rejected).is_empty());
            assert!(current_recommendations(&view, &rejected).is_empty());
            assert_eq!(
                savings_input(
                    &view,
                    &rejected,
                    &prior_recommendation,
                    Some(if check == CheckId::UnusedInferenceComponent {
                        "0.000010"
                    } else {
                        "0.000024"
                    }),
                    "USD",
                    BillingPeriod::Monthly,
                ),
                Err(SavingsInputError::InvalidAmount)
            );
        }
    }
    Ok(())
}
#[test]
fn historical_finding_never_prices_even_when_still_current() -> TestResult<()> {
    let old_input = captured_input(
        CheckId::UnusedInferenceComponent,
        "AWS::SageMaker::InferenceComponent",
        "ic-0abc1234",
        "cw://sagemaker",
        31,
        17,
        component_ev(true, 0, 10, 14, 45),
    )?;
    let new_input = captured_input(
        CheckId::UnusedInferenceComponent,
        "AWS::SageMaker::InferenceComponent",
        "ic-0abc1234",
        "cw://sagemaker",
        33,
        18,
        component_ev(true, 0, 10, 14, 45),
    )?;
    let key = old_input.binding.resource.clone();
    let old = wml_finding_for_input(&old_input)?;
    let new = wml_finding_for_input(&new_input)?;
    let other_key = resource_key("AWS::SageMaker::InferenceComponent", "ic-0abc0000")?;
    let other = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc0000",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        34,
        19,
    )?;
    let keys = [key.clone()];
    let duplicate_keys = [key, other_key];
    let old_findings = [&old];
    let duplicate_findings = [&old, &other];
    let new_findings = [&new];
    let mut builder = ViewBuilder::new();
    put_section(&mut builder, "wml-a", &old_findings, &keys, false)?;
    put_section(
        &mut builder,
        "wml-b",
        &duplicate_findings,
        &duplicate_keys,
        false,
    )?;
    put_section(&mut builder, "wml-a", &new_findings, &keys, true)?;
    let view = builder.finish();
    let assessment = assess_wml(&view, &request(vec![new_input], WmlRates::test_rate(1)));

    let current = current_recommendations(&view, &assessment);
    assert_eq!(current.len(), 1);
    let current_recommendation = current.first().ok_or("current recommendation missing")?;
    assert_eq!(current_recommendation.evidence_period(), 18);
    assert_eq!(
        current_recommendation.finding,
        *view
            .section("wml-a")
            .ok_or("replacement section missing")?
            .findings()
            .first()
            .ok_or("replacement finding missing")?
    );
    assert_eq!(recommendations(&view, &assessment), current);

    let stale_finding = view
        .section("wml-b")
        .ok_or("old current section missing")?
        .findings()
        .iter()
        .copied()
        .find(|finding| finding.finding().period() == 17)
        .ok_or("old finding remains current")?;
    let historical_finding = view
        .historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .find(|finding| finding.finding().period() == 17)
        .ok_or("old finding is historical")?;
    assert_ne!(stale_finding.rank(), historical_finding.rank());
    assert!(crate::waste::live_consumer::is_historical(
        &view,
        &stale_finding
    ));
    let stale = SavingsRecommendation {
        check: CheckId::UnusedInferenceComponent,
        finding: stale_finding,
        outcome: SavingsOutcome::Priced {
            monthly_savings_micros: 10,
        },
    };
    let stale_amount = priced_amount_text(&stale);
    assert!(
        savings_input(
            &view,
            &assessment,
            &stale,
            stale_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    let new_amount = priced_amount_text(current_recommendation);
    assert!(
        savings_input(
            &view,
            &assessment,
            current_recommendation,
            new_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    assert!(
        savings_input(
            &view,
            &assessment,
            current_recommendation,
            Some("999.00"),
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn forged_priced_outcomes_are_rejected_at_the_consumer_boundary() -> TestResult<()> {
    let input = component_input("ic-0abc1234", 10)?;
    let key = input.binding.resource.clone();
    let finding = wml_finding_for_input(&input)?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let assessment = assess_wml(&view, &request(vec![input], WmlRates::test_rate(1)));
    let current = current_recommendations(&view, &assessment);
    assert_eq!(current.len(), 1);
    let current_recommendation = current.first().ok_or("current recommendation missing")?;
    let authentic_amount = priced_amount_text(current_recommendation);
    assert_eq!(authentic_amount.as_deref(), Some("0.000010"));
    assert!(
        savings_input(
            &view,
            &assessment,
            current_recommendation,
            authentic_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );

    for (micros, amount) in [(0, "0.00"), (-1, "-0.000001"), (999, "999.00")] {
        let forged = SavingsRecommendation {
            check: current_recommendation.check,
            finding: current_recommendation.finding,
            outcome: SavingsOutcome::Priced {
                monthly_savings_micros: micros,
            },
        };
        if micros <= 0 {
            assert_eq!(priced_amount_text(&forged), None);
        }
        assert_eq!(
            savings_input(
                &view,
                &assessment,
                &forged,
                Some(amount),
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(SavingsInputError::InvalidAmount)
        );
    }
    Ok(())
}

#[test]
fn stale_amounts_are_rejected_after_authentic_repricing() -> TestResult<()> {
    let input = component_input("ic-0abc1234", 10)?;
    let key = input.binding.resource.clone();
    let finding = wml_finding_for_input(&input)?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let previous_assessment =
        assess_wml(&view, &request(vec![input.clone()], WmlRates::test_rate(1)));
    let current_assessment = assess_wml(&view, &request(vec![input], WmlRates::test_rate(2)));
    let previous = current_recommendations(&view, &previous_assessment);
    let current = current_recommendations(&view, &current_assessment);
    assert_eq!(previous.len(), 1);
    assert_eq!(current.len(), 1);
    let previous_recommendation = previous.first().ok_or("previous recommendation missing")?;
    let current_recommendation = current.first().ok_or("current recommendation missing")?;
    let stale_amount = priced_amount_text(previous_recommendation);
    let current_amount = priced_amount_text(current_recommendation);
    assert_eq!(stale_amount.as_deref(), Some("0.000010"));
    assert_eq!(current_amount.as_deref(), Some("0.000020"));

    assert_eq!(
        savings_input(
            &view,
            &current_assessment,
            current_recommendation,
            stale_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        savings_input(
            &view,
            &current_assessment,
            previous_recommendation,
            stale_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    assert!(
        savings_input(
            &view,
            &current_assessment,
            current_recommendation,
            current_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    Ok(())
}

#[test]
fn same_id_cross_account_and_source_cannot_transfer_finding() -> TestResult<()> {
    let key = resource_key("AWS::SageMaker::InferenceComponent", "ic-0abc1234")?;
    let finding = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;

    let mut cross_account_input = component_input("ic-0abc1234", 10)?;
    cross_account_input.binding.resource.account = AccountId::parse("210987654321")?;
    let cross_account = assess_wml(
        &view,
        &request(vec![cross_account_input], WmlRates::test_rate(1)),
    );

    let mut cross_source_input = component_input("ic-0abc1234", 10)?;
    cross_source_input.binding.source = "cw://other".to_string();
    cross_source_input.binding.stable_id = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://other",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )?
    .stable_id();
    let cross_source = assess_wml(
        &view,
        &request(vec![cross_source_input], WmlRates::test_rate(1)),
    );

    assert_same_id_transfer_denied(&view, &cross_account)?;
    assert_same_id_transfer_denied(&view, &cross_source)?;
    Ok(())
}

#[test]
fn foreign_policy_rule_id_cannot_be_attributed_to_wml05() -> TestResult<()> {
    let key = resource_key("AWS::SageMaker::InferenceComponent", "ic-foreign")?;
    let foreign_finding = wml_finding(
        b"wml04.unused_inference_component",
        "ic-foreign",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )?;
    let keys = [key];
    let findings = [&foreign_finding];
    let view = view_for(&findings, &keys)?;
    let input = component_input("ic-foreign", 10)?;
    let assessment = assess_wml(&view, &request(vec![input], WmlRates::test_rate(1)));

    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment
            .items()
            .first()
            .ok_or("assessment item missing")?
            .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert!(recommendations(&view, &assessment).is_empty());
    assert!(current_recommendations(&view, &assessment).is_empty());
    Ok(())
}

#[test]
fn check_cannot_bind_to_a_different_aws_resource_kind() -> TestResult<()> {
    let key = resource_key("AWS::EC2::Instance", "ic-foreign-kind")?;
    let input = captured_input(
        CheckId::UnusedInferenceComponent,
        "AWS::EC2::Instance",
        "ic-foreign-kind",
        "cw://sagemaker",
        31,
        17,
        component_ev(true, 0, 10, 14, 45),
    )?;
    let finding = wml_finding_for_input(&input)?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let assessment = assess_wml(&view, &request(vec![input], WmlRates::test_rate(1)));

    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment
            .items()
            .first()
            .ok_or("assessment item missing")?
            .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert!(assessment.publication().is_empty());
    assert!(current_recommendations(&view, &assessment).is_empty());
    Ok(())
}

#[test]
fn same_id_cross_region_and_kind_cannot_transfer_finding() -> TestResult<()> {
    let key = resource_key("AWS::SageMaker::InferenceComponent", "ic-0abc1234")?;
    let finding = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;

    let mut cross_region_input = component_input("ic-0abc1234", 10)?;
    cross_region_input.binding.resource.region = Region::parse("us-west-2")?;
    let cross_region = assess_wml(
        &view,
        &request(vec![cross_region_input], WmlRates::test_rate(1)),
    );

    let mut cross_kind_input = component_input("ic-0abc1234", 10)?;
    cross_kind_input.binding.resource.kind = Kind::parse("AWS::OpenSearch::Index")?;
    let cross_kind = assess_wml(
        &view,
        &request(vec![cross_kind_input], WmlRates::test_rate(1)),
    );

    assert_same_id_transfer_denied(&view, &cross_region)?;
    assert_same_id_transfer_denied(&view, &cross_kind)?;
    Ok(())
}

#[test]
fn same_id_different_stable_evidence_cannot_transfer_finding() -> TestResult<()> {
    let key = resource_key("AWS::SageMaker::InferenceComponent", "ic-0abc1234")?;
    let finding = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;

    let mut other_reference_input = component_input("ic-0abc1234", 10)?;
    other_reference_input.binding.evidence_reference = EvidenceReference::from_bytes([99; 32]);
    other_reference_input.binding.stable_id = wml_finding_with_reference(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        b"1",
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        other_reference_input.binding.evidence_reference,
        17,
    )?
    .stable_id();
    let other_reference = assess_wml(
        &view,
        &request(vec![other_reference_input], WmlRates::test_rate(1)),
    );

    let mut other_period_input = component_input("ic-0abc1234", 10)?;
    other_period_input.binding.period = 18;
    other_period_input.binding.stable_id = wml_finding_with_reference(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        b"1",
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        other_period_input.binding.evidence_reference,
        18,
    )?
    .stable_id();
    let other_period = assess_wml(
        &view,
        &request(vec![other_period_input], WmlRates::test_rate(1)),
    );

    let mut other_stable_input = component_input("ic-0abc1234", 10)?;
    other_stable_input.binding.stable_id = wml_finding_version(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        b"2",
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )?
    .stable_id();
    let other_stable = assess_wml(
        &view,
        &request(vec![other_stable_input], WmlRates::test_rate(1)),
    );

    for assessment in [other_reference, other_period, other_stable] {
        assert_same_id_transfer_denied(&view, &assessment)?;
    }
    Ok(())
}

#[test]
fn invalid_duplicate_cannot_suppress_authentic_publication() -> TestResult<()> {
    for check in [
        CheckId::UnusedInferenceComponent,
        CheckId::OverprovisionedVectorCapacity,
    ] {
        let (authentic_input, expected_total) = match check {
            CheckId::UnusedInferenceComponent => (component_input("ic-0abc1234", 10)?, 10),
            CheckId::OverprovisionedVectorCapacity => (vector_input("vi-0abc1234", 24)?, 24),
        };
        let authoritative = [authentic_input.clone()];
        for change in 0..2 {
            let mut forged = authentic_input.clone();
            match change {
                0 => forged.binding.period += 1,
                1 => {
                    forged.binding.evidence_reference = EvidenceReference::from_bytes([99; 32]);
                }
                _ => unreachable!(),
            }
            assert_eq!(forged.binding.stable_id, authentic_input.binding.stable_id);
            let forged_first = assess_against(
                &request(
                    vec![forged.clone(), authentic_input.clone()],
                    WmlRates::test_rate(1),
                ),
                &authoritative,
            )?;
            let authentic_first = assess_against(
                &request(
                    vec![authentic_input.clone(), forged],
                    WmlRates::test_rate(1),
                ),
                &authoritative,
            )?;
            assert_eq!(forged_first, authentic_first);
            let expected = WmlResult {
                binding: authentic_input.binding.clone(),
                check,
                evidence: authentic_input.evidence,
                classification: Classification::Priced {
                    monthly_savings: expected_total,
                },
            };
            assert_eq!(forged_first.items(), std::slice::from_ref(&expected));
            assert_eq!(forged_first.publication(), std::slice::from_ref(&expected));
            assert_eq!(forged_first.priced_total_monthly_savings(), expected_total);
        }
    }
    Ok(())
}

#[test]
fn changed_stable_period_and_evidence_never_reach_publication() -> TestResult<()> {
    for check in [
        CheckId::UnusedInferenceComponent,
        CheckId::OverprovisionedVectorCapacity,
    ] {
        let (subject, source, evidence_byte, period, quantity, expected_total) = match check {
            CheckId::UnusedInferenceComponent => ("ic-0abc1234", "cw://sagemaker", 31, 17, 10, 10),
            CheckId::OverprovisionedVectorCapacity => {
                ("vi-0abc1234", "cw://vectors", 32, 18, 24, 24)
            }
        };
        let authentic_input = match check {
            CheckId::UnusedInferenceComponent => component_input(subject, quantity)?,
            CheckId::OverprovisionedVectorCapacity => vector_input(subject, quantity)?,
        };
        let key = authentic_input.binding.resource.clone();
        let finding = wml_finding_for_input(&authentic_input)?;
        let keys = [key];
        let findings = [&finding];
        let view = view_for(&findings, &keys)?;
        let authentic = assess_wml(
            &view,
            &request(vec![authentic_input.clone()], WmlRates::test_rate(1)),
        );
        assert_eq!(authentic.publication().len(), 1);
        assert_eq!(authentic.priced_total_monthly_savings(), expected_total);

        for change in 0..3 {
            let mut input = authentic_input.clone();
            match change {
                0 => {
                    input.binding.stable_id = wml_finding_version(
                        check.as_str().as_bytes(),
                        b"2",
                        subject,
                        source.as_bytes(),
                        AmountBasis::Gross {
                            usd_micros: 10_000_000,
                        },
                        evidence_byte,
                        period,
                    )?
                    .stable_id();
                }
                1 => input.binding.period = period + 1,
                2 => {
                    input.binding.evidence_reference =
                        EvidenceReference::from_bytes([evidence_byte + 1; 32]);
                }
                _ => unreachable!(),
            }
            let assessment = assess_wml(&view, &request(vec![input], WmlRates::test_rate(1)));
            assert_eq!(assessment.items().len(), 1);
            assert_eq!(
                assessment
                    .items()
                    .first()
                    .ok_or("assessment item missing")?
                    .classification,
                Classification::NotAssessed(NotAssessedReason::InvalidBinding)
            );
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert!(current_recommendations(&view, &assessment).is_empty());
        }
    }
    Ok(())
}

#[test]
fn priced_savings_require_usd_monthly_metadata() -> TestResult<()> {
    let input = component_input("ic-metadata", 10)?;
    let finding = wml_finding_for_input(&input)?;
    let keys = [input.binding.resource.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let assessment = assess_wml(&view, &request(vec![input.clone()], WmlRates::test_rate(1)));
    let current = current_recommendations(&view, &assessment);
    assert_eq!(current.len(), 1);
    let amount = priced_amount_text(&current[0]);
    assert_eq!(amount.as_deref(), Some("0.000010"));
    assert!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            amount.as_deref(),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidCurrency)
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            amount.as_deref(),
            "USD",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            Some("999.00"),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    let unpriced_assessment = assess_wml(&view, &request(vec![input], WmlRates::unsupported()));
    let unpriced = current_recommendations(&view, &unpriced_assessment);
    assert_eq!(unpriced.len(), 1);
    assert!(
        savings_input(
            &view,
            &unpriced_assessment,
            &unpriced[0],
            None,
            "EUR",
            BillingPeriod::Annual,
        )?
        .is_none()
    );
    Ok(())
}
