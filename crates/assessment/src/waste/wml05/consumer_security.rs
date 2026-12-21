fn assert_same_id_transfer_denied<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &WmlAssessment,
) {
    assert!(current_recommendations(view, assessment).is_empty());
    let finding = view
        .sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .next()
        .copied()
        .expect("bound victim finding");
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
}

#[test]
fn unsupported_catalog_rate_never_authorizes_usd_consumer_projection() {
    let key =
        wml_resource("AWS::SageMaker::InferenceComponent", "ic-unsupported").expect("resource key");
    let finding = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-unsupported",
        b"cw://sagemaker",
        AmountBasis::Gross { usd_micros: 10_000_000 },
        31,
        17,
    )
    .expect("finding");
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("view");
    let input = component_input("ic-unsupported", 10);
    let assessment = assess_wml(&view, &request(vec![input], WmlRates::unsupported()));

    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert!(current_recommendations(&view, &assessment).is_empty());
}

#[test]
fn historical_finding_never_prices_even_when_still_current() {
    let key =
        wml_resource("AWS::SageMaker::InferenceComponent", "ic-0abc1234").expect("resource key");
    let old = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )
    .expect("old finding");
    let new = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        33,
        18,
    )
    .expect("new finding");
    let other_key = wml_resource("AWS::SageMaker::InferenceComponent", "ic-0abc0000")
        .expect("other resource key");
    let other = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc0000",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        34,
        19,
    )
    .expect("other finding");
    let keys = [key.clone()];
    let duplicate_keys = [key, other_key];
    let old_findings = [&old];
    // The old observation sorts after this other subject in section b, so
    // its current rank differs from its historical rank.
    let duplicate_findings = [&old, &other];
    let new_findings = [&new];
    let mut builder = ViewBuilder::new();
    put_section(&mut builder, "wml-a", &old_findings, &keys, false).expect("old current section");
    put_section(
        &mut builder,
        "wml-b",
        &duplicate_findings,
        &duplicate_keys,
        false,
    )
    .expect("duplicate current section");
    put_section(&mut builder, "wml-a", &new_findings, &keys, true).expect("replace old section");
    let view = builder.finish();
    let input = captured_input(
        CheckId::UnusedInferenceComponent,
        "AWS::SageMaker::InferenceComponent",
        "ic-0abc1234",
        "cw://sagemaker",
        33,
        18,
        component_ev(true, 0, 10, 14, 45),
    );
    let assessment = assess_wml(&view, &request(vec![input], WmlRates::test_rate(1)));

    let current = current_recommendations(&view, &assessment);
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].evidence_period(), 18);
    assert_eq!(
        current[0].finding,
        view.section("wml-a")
            .expect("replacement section")
            .findings()[0]
    );
    assert_eq!(recommendations(&view, &assessment), current);

    // This exact old FindingView is both historical (from section a) and
    // still current (section b). It must not price in either role.
    let stale_finding = view
        .section("wml-b")
        .expect("old current section")
        .findings()
        .iter()
        .copied()
        .find(|finding| finding.finding().period() == 17)
        .expect("old finding remains current");
    let historical_finding = view
        .historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .find(|finding| finding.finding().period() == 17)
        .expect("old finding is historical");
    assert_ne!(stale_finding.rank(), historical_finding.rank());
    assert!(is_historical(&view, &stale_finding));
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
        )
        .expect("stale projection is rejected without error")
        .is_none()
    );

    let new_amount = priced_amount_text(&current[0]);
    assert!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            new_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("new observation remains priceable")
        .is_some()
    );
    assert!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            Some("999.00"),
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
}

#[test]
fn forged_priced_outcomes_are_rejected_at_the_consumer_boundary() {
    let key =
        wml_resource("AWS::SageMaker::InferenceComponent", "ic-0abc1234").expect("resource key");
    let finding = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )
    .expect("finding");
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("view");
    let assessment = assess_wml(
        &view,
        &request(
            vec![component_input("ic-0abc1234", 10)],
            WmlRates::test_rate(1),
        ),
    );
    let current = current_recommendations(&view, &assessment);
    assert_eq!(current.len(), 1);
    let authentic_amount = priced_amount_text(&current[0]);
    assert_eq!(authentic_amount.as_deref(), Some("0.000010"));
    assert!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            authentic_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("authentic projection remains valid")
        .is_some()
    );

    for (micros, amount) in [(0, "0.00"), (-1, "-0.000001"), (999, "999.00")] {
        let forged = SavingsRecommendation {
            check: current[0].check,
            finding: current[0].finding,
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
}

#[test]
fn stale_amounts_are_rejected_after_authentic_repricing() {
    let key =
        wml_resource("AWS::SageMaker::InferenceComponent", "ic-0abc1234").expect("resource key");
    let finding = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )
    .expect("finding");
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("view");
    let input = component_input("ic-0abc1234", 10);
    let previous_assessment = assess_wml(
        &view,
        &request(vec![input.clone()], WmlRates::test_rate(1)),
    );
    let current_assessment = assess_wml(
        &view,
        &request(vec![input], WmlRates::test_rate(2)),
    );
    let previous = current_recommendations(&view, &previous_assessment);
    let current = current_recommendations(&view, &current_assessment);
    assert_eq!(previous.len(), 1);
    assert_eq!(current.len(), 1);
    let stale_amount = priced_amount_text(&previous[0]);
    let current_amount = priced_amount_text(&current[0]);
    assert_eq!(stale_amount.as_deref(), Some("0.000010"));
    assert_eq!(current_amount.as_deref(), Some("0.000020"));

    assert_eq!(
        savings_input(
            &view,
            &current_assessment,
            &current[0],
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
            &previous[0],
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
            &current[0],
            current_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("current authentic amount remains valid")
        .is_some()
    );
}

#[test]
fn same_id_cross_account_and_source_cannot_transfer_finding() {
    let key =
        wml_resource("AWS::SageMaker::InferenceComponent", "ic-0abc1234").expect("resource key");
    let finding = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )
    .expect("finding");
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("view");

    let mut cross_account_input = component_input("ic-0abc1234", 10);
    cross_account_input.binding.resource.account =
        AccountId::parse("210987654321").expect("other account");
    let cross_account = assess_wml(
        &view,
        &request(vec![cross_account_input], WmlRates::test_rate(1)),
    );

    let mut cross_source_input = component_input("ic-0abc1234", 10);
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
    )
    .expect("other source stable identity")
    .stable_id();
    let cross_source = assess_wml(
        &view,
        &request(vec![cross_source_input], WmlRates::test_rate(1)),
    );

    assert_same_id_transfer_denied(&view, &cross_account);
    assert_same_id_transfer_denied(&view, &cross_source);
}

#[test]
fn foreign_policy_rule_id_cannot_be_attributed_to_wml05() {
    let key =
        wml_resource("AWS::SageMaker::InferenceComponent", "ic-foreign").expect("resource key");
    let foreign_finding = wml_finding(
        b"wml04.unused_inference_component",
        "ic-foreign",
        b"cw://sagemaker",
        AmountBasis::Gross { usd_micros: 10_000_000 },
        31,
        17,
    )
    .expect("foreign-policy finding");
    let keys = [key];
    let findings = [&foreign_finding];
    let view = view_for(&findings, &keys).expect("foreign-policy view");
    let input = component_input("ic-foreign", 10);
    let assessment = assess_wml(&view, &request(vec![input], WmlRates::test_rate(1)));

    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert!(recommendations(&view, &assessment).is_empty());
    assert!(current_recommendations(&view, &assessment).is_empty());
}

#[test]
fn check_cannot_bind_to_a_different_aws_resource_kind() {
    let key = wml_resource("AWS::EC2::Instance", "ic-foreign-kind").expect("EC2 key");
    let input = captured_input(
        CheckId::UnusedInferenceComponent,
        "AWS::EC2::Instance",
        "ic-foreign-kind",
        "cw://sagemaker",
        31,
        17,
        component_ev(true, 0, 10, 14, 45),
    );
    let finding = wml_finding_for_input(&input).expect("wrong-kind finding");
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("wrong-kind view");
    let assessment = assess_wml(&view, &request(vec![input], WmlRates::test_rate(1)));

    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert!(assessment.publication().is_empty());
    assert!(current_recommendations(&view, &assessment).is_empty());
}

#[test]
fn same_id_cross_region_and_kind_cannot_transfer_finding() {
    let key =
        wml_resource("AWS::SageMaker::InferenceComponent", "ic-0abc1234").expect("resource key");
    let finding = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )
    .expect("finding");
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("view");

    let mut cross_region_input = component_input("ic-0abc1234", 10);
    cross_region_input.binding.resource.region = Region::parse("us-west-2").expect("other region");
    let cross_region = assess_wml(
        &view,
        &request(vec![cross_region_input], WmlRates::test_rate(1)),
    );

    let mut cross_kind_input = component_input("ic-0abc1234", 10);
    cross_kind_input.binding.resource.kind =
        Kind::parse("AWS::OpenSearch::Index").expect("other resource kind");
    let cross_kind = assess_wml(
        &view,
        &request(vec![cross_kind_input], WmlRates::test_rate(1)),
    );

    assert_same_id_transfer_denied(&view, &cross_region);
    assert_same_id_transfer_denied(&view, &cross_kind);
}

#[test]
fn same_id_different_stable_evidence_cannot_transfer_finding() {
    let key =
        wml_resource("AWS::SageMaker::InferenceComponent", "ic-0abc1234").expect("resource key");
    let finding = wml_finding(
        CheckId::UnusedInferenceComponent.as_str().as_bytes(),
        "ic-0abc1234",
        b"cw://sagemaker",
        AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        31,
        17,
    )
    .expect("finding");
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("view");

    let mut other_reference_input = component_input("ic-0abc1234", 10);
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
    )
    .expect("different reference stable identity")
    .stable_id();
    let other_reference = assess_wml(
        &view,
        &request(vec![other_reference_input], WmlRates::test_rate(1)),
    );

    let mut other_period_input = component_input("ic-0abc1234", 10);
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
    )
    .expect("different period stable identity")
    .stable_id();
    let other_period = assess_wml(
        &view,
        &request(vec![other_period_input], WmlRates::test_rate(1)),
    );

    let mut other_stable_input = component_input("ic-0abc1234", 10);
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
    )
    .expect("other rule version stable identity")
    .stable_id();
    let other_stable = assess_wml(
        &view,
        &request(vec![other_stable_input], WmlRates::test_rate(1)),
    );

    for assessment in [other_reference, other_period, other_stable] {
        assert_same_id_transfer_denied(&view, &assessment);
    }
}

#[test]
fn invalid_duplicate_cannot_suppress_authentic_publication() {
    for check in [
        CheckId::UnusedInferenceComponent,
        CheckId::OverprovisionedVectorCapacity,
    ] {
        let (authentic_input, expected_total) = match check {
            CheckId::UnusedInferenceComponent => (component_input("ic-0abc1234", 10), 10),
            CheckId::OverprovisionedVectorCapacity => (vector_input("vi-0abc1234", 24), 24),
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
            );
            let authentic_first = assess_against(
                &request(
                    vec![authentic_input.clone(), forged],
                    WmlRates::test_rate(1),
                ),
                &authoritative,
            );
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
}

#[test]
fn changed_stable_period_and_evidence_never_reach_publication() {
    for check in [
        CheckId::UnusedInferenceComponent,
        CheckId::OverprovisionedVectorCapacity,
    ] {
        let (kind, subject, source, evidence_byte, period, quantity, expected_total) = match check {
            CheckId::UnusedInferenceComponent => (
                "AWS::SageMaker::InferenceComponent",
                "ic-0abc1234",
                "cw://sagemaker",
                31,
                17,
                10,
                10,
            ),
            CheckId::OverprovisionedVectorCapacity => (
                "AWS::OpenSearch::Index",
                "vi-0abc1234",
                "cw://vectors",
                32,
                18,
                24,
                24,
            ),
        };
        let key = wml_resource(kind, subject).expect("resource key");
        let finding = wml_finding(
            check.as_str().as_bytes(),
            subject,
            source.as_bytes(),
            AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
            evidence_byte,
            period,
        )
        .expect("authoritative finding");
        let keys = [key];
        let findings = [&finding];
        let view = view_for(&findings, &keys).expect("view");
        let authentic_input = match check {
            CheckId::UnusedInferenceComponent => component_input(subject, quantity),
            CheckId::OverprovisionedVectorCapacity => vector_input(subject, quantity),
        };
        let authentic = assess_wml(
            &view,
            &request(
                vec![authentic_input.clone()],
                WmlRates::test_rate(1),
            ),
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
                    )
                    .expect("changed stable identity")
                    .stable_id();
                }
                1 => input.binding.period = period + 1,
                2 => {
                    input.binding.evidence_reference =
                        EvidenceReference::from_bytes([evidence_byte + 1; 32]);
                }
                _ => unreachable!(),
            }
            let assessment = assess_wml(
                &view,
                &request(vec![input], WmlRates::test_rate(1)),
            );
            assert_eq!(assessment.items().len(), 1);
            assert_eq!(
                assessment.items()[0].classification,
                Classification::NotAssessed(NotAssessedReason::InvalidBinding)
            );
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert!(current_recommendations(&view, &assessment).is_empty());
        }
    }
}
