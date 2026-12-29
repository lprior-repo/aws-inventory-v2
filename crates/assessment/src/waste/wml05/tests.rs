use super::*;
use crate::evidence::view::AssessmentView;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

type TestError = Box<dyn std::error::Error>;
type TestResult<T> = Result<T, TestError>;

fn wml_resource(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let kind = Kind::parse(kind)?;
    let id = ResourceId::parse(id)?;
    Ok(ResourceKey {
        account,
        region,
        kind,
        id,
    })
}

fn default_captured_evidence(check: CheckId) -> WmlEvidence {
    match check {
        CheckId::UnusedInferenceComponent => component_ev(true, 0, 10, 14, 45),
        CheckId::OverprovisionedVectorCapacity => vector_ev(true, 5, 24, 14, 45),
    }
}
fn wml_binding(
    check: CheckId,
    kind: &str,
    subject: &str,
    source: &str,
    evidence_byte: u8,
    period: u64,
) -> TestResult<WmlBinding> {
    let evidence = default_captured_evidence(check);
    let binding = WmlBinding {
        resource: wml_resource(kind, subject)?,
        source: source.to_string(),
        stable_id: consumer::wml_finding_version(
            check.as_str().as_bytes(),
            b"1",
            subject,
            source.as_bytes(),
            crate::evidence::fact::AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
            evidence_byte,
            period,
        )?
        .stable_id(),
        evidence_reference: EvidenceReference::from_bytes([0; 32]),
        period,
    };
    let input = WmlInput::from_captured(binding, check, evidence);
    let stable_id = consumer::wml_finding_with_reference(
        check.as_str().as_bytes(),
        b"1",
        subject,
        source.as_bytes(),
        crate::evidence::fact::AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        input.binding.evidence_reference,
        period,
    )?
    .stable_id();
    Ok(WmlBinding {
        stable_id,
        ..input.binding
    })
}

fn component_ev(
    invocations_observed: bool,
    invocation_count: i128,
    quantity: i128,
    lookback_days: i128,
    age_days: i128,
) -> WmlEvidence {
    WmlEvidence {
        resource_kind: ResourceKind::InferenceComponent,
        invocations_observed,
        invocation_count,
        utilization_observed: false,
        utilization_pct: 0,
        quantity,
        lookback_days,
        age_days,
    }
}

fn vector_ev(
    utilization_observed: bool,
    utilization_pct: i128,
    quantity: i128,
    lookback_days: i128,
    age_days: i128,
) -> WmlEvidence {
    WmlEvidence {
        resource_kind: ResourceKind::VectorIndex,
        invocations_observed: false,
        invocation_count: 0,
        utilization_observed,
        utilization_pct,
        quantity,
        lookback_days,
        age_days,
    }
}

fn captured_input(
    check: CheckId,
    kind: &str,
    subject: &str,
    source: &str,
    evidence_byte: u8,
    period: u64,
    evidence: WmlEvidence,
) -> TestResult<WmlInput> {
    let binding = wml_binding(check, kind, subject, source, evidence_byte, period)?;
    let mut input = WmlInput::from_captured(binding, check, evidence);
    input.binding.stable_id = consumer::wml_finding_for_input(&input)?.stable_id();
    Ok(input)
}
fn component_input(subject: &str, quantity: i128) -> TestResult<WmlInput> {
    captured_input(
        CheckId::UnusedInferenceComponent,
        "AWS::SageMaker::InferenceComponent",
        subject,
        "cw://sagemaker",
        31,
        17,
        component_ev(true, 0, quantity, 14, 45),
    )
}

fn vector_input(subject: &str, quantity: i128) -> TestResult<WmlInput> {
    captured_input(
        CheckId::OverprovisionedVectorCapacity,
        "AWS::OpenSearch::Index",
        subject,
        "cw://vectors",
        32,
        18,
        vector_ev(true, 5, quantity, 14, 45),
    )
}

fn request(inputs: Vec<WmlInput>, rates: WmlRates) -> WmlRequest {
    WmlRequest {
        inputs,
        rates,
        policy: WmlPolicy::default_policy(),
    }
}

fn assess_against(request: &WmlRequest, authoritative: &[WmlInput]) -> TestResult<WmlAssessment> {
    let findings = authoritative
        .iter()
        .map(consumer::wml_finding_for_input)
        .collect::<Result<Vec<_>, _>>()?;
    let keys = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view = consumer::view_for(&finding_refs, &keys)?;
    Ok(assess_wml(&view, request))
}

fn assess_authoritative(request: &WmlRequest) -> TestResult<WmlAssessment> {
    assess_against(request, &request.inputs)
}
#[test]
fn captured_quantity_and_signals_are_bound_to_current_evidence_reference() -> TestResult<()> {
    for (check, captured) in [
        (
            CheckId::UnusedInferenceComponent,
            component_input("ic-0abc1234", 10)?,
        ),
        (
            CheckId::OverprovisionedVectorCapacity,
            vector_input("vi-0abc1234", 24)?,
        ),
    ] {
        let expected = match check {
            CheckId::UnusedInferenceComponent => 10,
            CheckId::OverprovisionedVectorCapacity => 24,
        };
        let mut altered_quantity = captured.clone();
        altered_quantity.evidence.quantity += 1;
        let mut altered_signal = captured.clone();
        match check {
            CheckId::UnusedInferenceComponent => altered_signal.evidence.invocation_count = 1,
            CheckId::OverprovisionedVectorCapacity => altered_signal.evidence.utilization_pct = 21,
        }

        for altered in [altered_quantity, altered_signal] {
            let self_bound =
                WmlInput::from_captured(altered.binding.clone(), check, altered.evidence);
            let mut self_referenced = self_bound;
            self_referenced.binding.stable_id =
                consumer::wml_finding_for_input(&self_referenced)?.stable_id();
            for replay in [altered, self_referenced] {
                let tampered = assess_against(
                    &request(vec![replay], WmlRates::test_rate(1)),
                    std::slice::from_ref(&captured),
                )?;
                assert!(tampered.publication().is_empty());
                assert_eq!(
                    tampered
                        .items()
                        .first()
                        .ok_or("tampered assessment item missing")?
                        .classification,
                    Classification::NotAssessed(NotAssessedReason::InvalidBinding)
                );
            }
        }

        let recovered = assess_against(
            &request(vec![captured.clone()], WmlRates::test_rate(1)),
            std::slice::from_ref(&captured),
        )?;
        assert_eq!(recovered.publication().len(), 1);
        assert_eq!(recovered.priced_total_monthly_savings(), expected);
    }
    Ok(())
}

#[test]
fn positive_component_and_vector_isolate_their_ids() {
    let policy = WmlPolicy::default_policy();
    let rates = WmlRates::test_rate(1);
    let comp = component_ev(true, 0, 10, 14, 45);
    assert_eq!(
        classify(CheckId::UnusedInferenceComponent, comp, policy, rates),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(CheckId::OverprovisionedVectorCapacity, comp, policy, rates),
        Classification::NotEligible
    );
    let vec_ev = vector_ev(true, 5, 24, 14, 45);
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vec_ev,
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    assert_eq!(
        classify(CheckId::UnusedInferenceComponent, vec_ev, policy, rates),
        Classification::NotEligible
    );
    assert_eq!(
        CheckId::UnusedInferenceComponent.as_str(),
        "wml05.unused_inference_component"
    );
    assert_eq!(
        CheckId::OverprovisionedVectorCapacity.as_str(),
        "wml05.overprovisioned_vector_capacity"
    );
    assert_eq!(
        CheckId::UnusedInferenceComponent.source_unit(),
        (
            "sagemaker:DescribeInferenceComponent+CloudWatch",
            "instance-hour"
        )
    );
    assert_eq!(
        CheckId::OverprovisionedVectorCapacity.source_unit(),
        (
            "cloudwatch:ContainerInsights+DescribeIndex",
            "capacity-unit-month"
        )
    );
}

#[test]
fn threshold_exact_and_either_side() {
    let policy = WmlPolicy::default_policy();
    let rates = WmlRates::test_rate(1);
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 9, 14, 45),
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 9 }
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 11, 14, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 11
        }
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 23, 14, 45),
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 23 }
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 25, 14, 45),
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
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
}

#[test]
fn duplicate_evidence_yields_one_item_per_subject_and_id() -> TestResult<()> {
    let inputs = vec![
        component_input("ic-1", 10)?,
        component_input("ic-1", 10)?,
        vector_input("vi-1", 24)?,
        vector_input("vi-1", 24)?,
        component_input("ic-2", 10)?,
    ];
    let authoritative = vec![
        component_input("ic-1", 10)?,
        vector_input("vi-1", 24)?,
        component_input("ic-2", 10)?,
    ];
    let findings = authoritative
        .iter()
        .map(consumer::wml_finding_for_input)
        .collect::<Result<Vec<_>, _>>()?;
    let keys = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view: AssessmentView<'_> = consumer::view_for(&finding_refs, &keys)?;
    let assessment = assess_wml(&view, &request(inputs, WmlRates::test_rate(1)));
    let results = assessment.items();
    assert_eq!(results.len(), 3);
    assert_eq!(assessment.publication().len(), 3);
    assert_eq!(assessment.priced_total_monthly_savings(), 44);
    for (index, result) in assessment.publication().iter().enumerate() {
        assert!(!assessment.publication()[index + 1..].iter().any(|other| {
            result.check == other.check && result.binding.resource == other.binding.resource
        }));
    }
    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 3);
    let projected_total = projected
        .iter()
        .filter_map(|recommendation| recommendation.priced_monthly_savings_micros())
        .sum::<i128>();
    assert_eq!(projected_total, 44);
    for (index, recommendation) in projected.iter().enumerate() {
        assert!(!projected[index + 1..].iter().any(|other| {
            recommendation.check == other.check
                && recommendation.finding.resource() == other.finding.resource()
        }));
    }
    let c1 = results.iter().find(|r| {
        r.binding.resource.id.as_str() == "ic-1" && r.check == CheckId::UnusedInferenceComponent
    });
    assert!(matches!(
        c1.map(|r| r.classification),
        Some(Classification::Priced {
            monthly_savings: 10
        })
    ));
    let v1 = results.iter().find(|r| {
        r.binding.resource.id.as_str() == "vi-1"
            && r.check == CheckId::OverprovisionedVectorCapacity
    });
    assert!(matches!(
        v1.map(|r| r.classification),
        Some(Classification::Priced {
            monthly_savings: 24
        })
    ));
    Ok(())
}

#[test]
fn missing_rate_is_not_assessed_with_no_savings() {
    let rates = WmlRates::unsupported();
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 45),
            WmlPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 29),
            WmlPolicy::default_policy(),
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 30),
            WmlPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 45),
            WmlPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 29),
            WmlPolicy::default_policy(),
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 30),
            WmlPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    for (check, evidence, rate, expected) in [
        (
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 29),
            -1,
            Classification::NotEligible,
        ),
        (
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 29),
            i128::MAX,
            Classification::NotEligible,
        ),
        (
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 30),
            -1,
            Classification::NotAssessed(NotAssessedReason::InvalidRate),
        ),
        (
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 30),
            i128::MAX,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        ),
        (
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 29),
            -1,
            Classification::NotEligible,
        ),
        (
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 29),
            i128::MAX,
            Classification::NotEligible,
        ),
        (
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 30),
            -1,
            Classification::NotAssessed(NotAssessedReason::InvalidRate),
        ),
        (
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 30),
            i128::MAX,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        ),
    ] {
        assert_eq!(
            classify(
                check,
                evidence,
                WmlPolicy::default_policy(),
                WmlRates::test_rate(rate)
            ),
            expected
        );
    }
}

#[test]
fn missing_observation_is_not_assessed() {
    for age_days in [29, 45] {
        for quantity in [10, 0] {
            assert_eq!(
                classify(
                    CheckId::UnusedInferenceComponent,
                    component_ev(false, 0, quantity, 14, age_days),
                    WmlPolicy::default_policy(),
                    WmlRates::test_rate(1)
                ),
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );
            assert_eq!(
                classify(
                    CheckId::OverprovisionedVectorCapacity,
                    vector_ev(false, 0, quantity, 14, age_days),
                    WmlPolicy::default_policy(),
                    WmlRates::test_rate(1)
                ),
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );
        }
    }
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, -1, 10, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 101, 10, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, -1, 10, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
}

#[test]
fn short_lookback_is_not_assessed_and_does_not_suppress_other_reasons() {
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 13, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(false, 0, 10, 13, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(false, 5, 24, 13, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 0, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 0, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 0, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 0, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 13, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::Priced {
            monthly_savings: 24
        }
    );
}

#[test]
fn active_counterexamples_are_not_eligible() {
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 1, 10, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 20, 10, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 100, 10, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            component_ev(true, 0, 10, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            vector_ev(true, 5, 24, 14, 45),
            WmlPolicy::default_policy(),
            WmlRates::test_rate(1)
        ),
        Classification::NotEligible
    );
}

#[test]
fn retention_blocks_guidance_including_adjacent_and_invalid() -> TestResult<()> {
    let policy = WmlPolicy::default_policy();
    let rates = WmlRates::test_rate(1);
    for (check, kind, subject, source, evidence, recovered, expected_savings) in [
        (
            CheckId::UnusedInferenceComponent,
            "AWS::SageMaker::InferenceComponent",
            "ic-retention",
            "cw://sagemaker",
            component_ev(true, 0, 10, 14, 29),
            component_ev(true, 0, 10, 14, 30),
            10,
        ),
        (
            CheckId::OverprovisionedVectorCapacity,
            "AWS::OpenSearch::Index",
            "vi-retention",
            "cw://vectors",
            vector_ev(true, 5, 24, 14, 29),
            vector_ev(true, 5, 24, 14, 30),
            24,
        ),
    ] {
        let input = captured_input(check, kind, subject, source, 70, 17, evidence)?;
        let finding = consumer::wml_finding_for_input(&input)?;
        let keys = [input.binding.resource.clone()];
        let findings = [&finding];
        let view = consumer::view_for(&findings, &keys)?;
        let request = WmlRequest {
            inputs: vec![input],
            rates,
            policy,
        };
        let retained = assess_wml(&view, &request);
        assert_eq!(
            retained.items()[0].classification,
            Classification::NotEligible
        );
        assert!(recommendations(&view, &retained).is_empty());
        assert!(current_recommendations(&view, &retained).is_empty());
        assert!(retained.publication().is_empty());
        assert_eq!(retained.priced_total_monthly_savings(), 0);
        let recovered_input = captured_input(check, kind, subject, source, 71, 18, recovered)?;
        let recovered_finding = consumer::wml_finding_for_input(&recovered_input)?;
        let recovered_keys = [recovered_input.binding.resource.clone()];
        let recovered_findings = [&recovered_finding];
        let recovered_view = consumer::view_for(&recovered_findings, &recovered_keys)?;
        let recovered_request = WmlRequest {
            inputs: vec![recovered_input],
            rates,
            policy,
        };
        let recovered_assessment = assess_wml(&recovered_view, &recovered_request);
        assert_eq!(
            recovered_assessment.items()[0].classification,
            Classification::Priced {
                monthly_savings: expected_savings,
            }
        );
        assert_eq!(recovered_assessment.publication().len(), 1);
        assert_eq!(
            recovered_assessment.priced_total_monthly_savings(),
            expected_savings
        );
        let recovered_recommendations = recommendations(&recovered_view, &recovered_assessment);
        assert_eq!(recovered_recommendations.len(), 1);
        let recommendation = &recovered_recommendations[0];
        assert_eq!(recommendation.check, check);
        assert_eq!(recommendation.subject_id(), subject);
        assert_eq!(
            recommendation.outcome,
            SavingsOutcome::Priced {
                monthly_savings_micros: expected_savings,
            }
        );
        let amount = priced_amount_text(recommendation);
        let expected_amount = if expected_savings == 10 {
            "0.000010"
        } else {
            "0.000024"
        };
        assert_eq!(amount.as_deref(), Some(expected_amount));
        assert!(
            savings_input(
                &recovered_view,
                &recovered_assessment,
                recommendation,
                amount.as_deref(),
                "USD",
                crate::report::csv::savings::BillingPeriod::Monthly,
            )?
            .is_some()
        );
    }
    Ok(())
}

#[test]
fn age_retention_classification_boundaries() {
    let policy = WmlPolicy::default_policy();
    let rates = WmlRates::test_rate(1);
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 30),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, -1),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    );
    let bad_policy = WmlPolicy {
        retention_days: -1,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 29),
            bad_policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    assert_eq!(
        classify(
            CheckId::OverprovisionedVectorCapacity,
            vector_ev(true, 5, 24, 14, 29),
            bad_policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    let zero_policy = WmlPolicy {
        retention_days: 0,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 0),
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
    let policy = WmlPolicy::default_policy();
    let rates = WmlRates::test_rate(1);
    for age_days in [29, 45] {
        assert_eq!(
            classify(
                CheckId::UnusedInferenceComponent,
                component_ev(true, 0, -1, 14, age_days),
                policy,
                rates
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::OverprovisionedVectorCapacity,
                vector_ev(true, 5, -1, 14, age_days),
                policy,
                rates
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }
    let negative_rate = WmlRates {
        rate_per_unit: Some(-2),
    };
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 10, 14, 45),
            policy,
            negative_rate
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let huge = WmlRates {
        rate_per_unit: Some(i128::MAX),
    };
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 2, 14, 45),
            policy,
            huge
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn invalid_policy_fields_are_not_assessed() {
    let policy = WmlPolicy::default_policy();
    let rates = WmlRates::test_rate(1);
    for policy_change in [0, 1, 2] {
        let bad_policy = match policy_change {
            0 => WmlPolicy {
                min_lookback_days: -1,
                ..policy
            },
            1 => WmlPolicy {
                overprovision_ceiling_pct: -1,
                ..policy
            },
            2 => WmlPolicy {
                overprovision_ceiling_pct: 101,
                ..policy
            },
            _ => unreachable!(),
        };
        assert_eq!(
            classify(
                CheckId::UnusedInferenceComponent,
                component_ev(true, 0, 10, 14, 45),
                bad_policy,
                rates
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        );
        if policy_change == 1 || policy_change == 2 {
            assert_eq!(
                classify(
                    CheckId::OverprovisionedVectorCapacity,
                    vector_ev(true, 5, 24, 14, 45),
                    bad_policy,
                    rates
                ),
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            );
        } else {
            assert_eq!(
                classify(
                    CheckId::OverprovisionedVectorCapacity,
                    vector_ev(true, 5, 24, 14, 45),
                    bad_policy,
                    rates
                ),
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            );
        }
    }
    let zero_threshold = WmlPolicy {
        component_threshold: 0,
        vector_threshold: 0,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnusedInferenceComponent,
            component_ev(true, 0, 0, 14, 45),
            zero_threshold,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
}

#[test]
fn aggregate_overflow_rejects_all_priced_items_then_recovers() -> TestResult<()> {
    let first = component_input("ic-max-1", i128::MAX)?;
    let second = component_input("ic-max-2", i128::MAX)?;
    for input in [&first, &second] {
        let authentic =
            assess_authoritative(&request(vec![input.clone()], WmlRates::test_rate(1)))?;
        assert_eq!(authentic.publication().len(), 1);
        assert_eq!(authentic.priced_total_monthly_savings(), i128::MAX);
    }

    let overflow = assess_authoritative(&request(vec![first, second], WmlRates::test_rate(1)))?;
    assert_eq!(overflow.items().len(), 2);
    assert!(overflow.items().iter().all(|item| {
        item.classification == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    }));
    assert!(overflow.publication().is_empty());
    assert_eq!(overflow.priced_total_monthly_savings(), 0);

    let recovered = assess_authoritative(&request(
        vec![component_input("ic-1", 10)?, component_input("ic-2", 11)?],
        WmlRates::test_rate(1),
    ))?;
    assert_eq!(recovered.publication().len(), 2);
    assert_eq!(recovered.priced_total_monthly_savings(), 21);
    Ok(())
}

#[test]
fn consumer_publishes_only_priced_and_never_republishes_after_rejection() -> TestResult<()> {
    let valid = assess_authoritative(&request(
        vec![component_input("ic-1", 10)?, vector_input("vi-1", 24)?],
        WmlRates::test_rate(1),
    ))?;
    assert_eq!(valid.items().len(), 2);
    assert_eq!(valid.publication().len(), 2);
    assert_eq!(valid.priced_total_monthly_savings(), 34);
    assert!(
        valid
            .publication()
            .iter()
            .all(|r| matches!(r.classification, Classification::Priced { .. }))
    );

    let short_component = captured_input(
        CheckId::UnusedInferenceComponent,
        "AWS::SageMaker::InferenceComponent",
        "ic-1",
        "cw://sagemaker",
        31,
        17,
        component_ev(true, 0, 10, 13, 45),
    )?;
    let short_vector = captured_input(
        CheckId::OverprovisionedVectorCapacity,
        "AWS::OpenSearch::Index",
        "vi-1",
        "cw://vectors",
        32,
        18,
        vector_ev(true, 5, 24, 13, 45),
    )?;
    let short_interval = assess_authoritative(&request(
        vec![short_component, short_vector],
        WmlRates::test_rate(1),
    ))?;
    assert_eq!(short_interval.priced_total_monthly_savings(), 0);
    assert!(short_interval.publication().is_empty());
    assert_eq!(short_interval.items().len(), 2);
    assert!(short_interval.items().iter().all(|item| matches!(
        item.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    )));

    let recovered = assess_authoritative(&request(
        vec![component_input("ic-1", 10)?, vector_input("vi-1", 24)?],
        WmlRates::test_rate(1),
    ))?;
    assert_eq!(recovered.priced_total_monthly_savings(), 34);
    assert_eq!(recovered.publication().len(), 2);

    let rejected = assess_authoritative(&request(
        vec![component_input("ic-1", 10)?, vector_input("vi-1", 24)?],
        WmlRates {
            rate_per_unit: None,
        },
    ))?;
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert!(rejected.publication().is_empty());
    assert!(
        rejected.items().iter().all(
            |r| r.classification == Classification::NotAssessed(NotAssessedReason::MissingRate)
        )
    );

    let mixed = assess_authoritative(&request(
        vec![
            component_input("ic-1", 10)?,
            captured_input(
                CheckId::UnusedInferenceComponent,
                "AWS::SageMaker::InferenceComponent",
                "ic-2",
                "cw://sagemaker",
                31,
                17,
                component_ev(true, 3, 10, 14, 45),
            )?,
            vector_input("vi-1", 5)?,
        ],
        WmlRates::test_rate(1),
    ))?;
    assert_eq!(mixed.publication().len(), 1);
    assert_eq!(
        mixed
            .publication()
            .first()
            .ok_or("mixed publication item missing")?
            .binding
            .resource
            .id
            .as_str(),
        "ic-1"
    );
    assert_eq!(mixed.priced_total_monthly_savings(), 10);
    Ok(())
}

#[cfg(test)]
mod consumer {
    use super::*;
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        FactError, Finding, ReasonCode,
    };
    use crate::evidence::view::{
        AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus,
        ViewBuilder,
    };
    use crate::report::csv::savings::{
        BillingPeriod, SAVINGS_CSV_HEADER, SavingsInputError, UNKNOWN_SAVINGS_COVERAGE,
        encode_savings_csv,
    };
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use inventory_core::inventory::{
        AccountId, OperationId, ResourceId, ScopeKey, ScopeOutcome, ServiceId,
    };
    use proptest::prelude::*;
    use proptest::test_runner::RngSeed;

    fn wml_finding(
        rule_id: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_byte: u8,
        period: u64,
    ) -> Result<Finding, FactError> {
        wml_finding_version(rule_id, b"1", subject, source, basis, evidence_byte, period)
    }

    pub(super) fn wml_finding_version(
        rule_id: &[u8],
        rule_version: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_byte: u8,
        period: u64,
    ) -> Result<Finding, FactError> {
        wml_finding_with_reference(
            rule_id,
            rule_version,
            subject,
            source,
            basis,
            EvidenceReference::from_bytes([evidence_byte; 32]),
            period,
        )
    }

    pub(super) fn wml_finding_for_input(input: &WmlInput) -> Result<Finding, FactError> {
        wml_finding_with_reference(
            input.check.as_str().as_bytes(),
            b"1",
            input.binding.resource.id.as_str(),
            input.binding.source.as_bytes(),
            AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
            input.binding.evidence_reference,
            input.binding.period,
        )
    }

    pub(super) fn wml_finding_with_reference(
        rule_id: &[u8],
        rule_version: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_reference: EvidenceReference,
        period: u64,
    ) -> Result<Finding, FactError> {
        let scope = b"aws/123456789012";
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, scope)?,
            if basis == AmountBasis::Absent {
                CoverageClass::NoCoverage
            } else {
                CoverageClass::Fresh
            },
            if basis == AmountBasis::Absent {
                ReasonCode::FieldAbsent
            } else {
                ReasonCode::None
            },
            1_735_689_600_000,
            1000,
            basis,
        )?;
        Finding::new(
            rule_id,
            rule_version,
            subject.as_bytes(),
            source,
            evidence_reference,
            period,
            envelope,
        )
    }

    fn put_section<'a>(
        builder: &mut ViewBuilder<'a>,
        id: &'a str,
        findings: &[&'a Finding],
        keys: &'a [ResourceKey],
        replace: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        put_section_with_scope(builder, id, findings, keys, replace, None)
    }

    fn put_section_with_scope<'a>(
        builder: &mut ViewBuilder<'a>,
        id: &'a str,
        findings: &[&'a Finding],
        keys: &'a [ResourceKey],
        replace: bool,
        dependency_scope: Option<(&'a ScopeKey, ScopeOutcome)>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let coverage: Vec<ResourceCoverageEvidence> = findings
            .iter()
            .zip(keys.iter())
            .map(|(finding, key)| {
                ResourceCoverageEvidence::new(
                    key,
                    Eligibility::Eligible,
                    true,
                    finding.evidence_source(),
                )
            })
            .collect();
        let source_links: Vec<_> = findings
            .iter()
            .zip(keys.iter())
            .map(|(finding, key)| (key, finding.evidence_source()))
            .collect();
        let finding_resources: Vec<_> = findings
            .iter()
            .copied()
            .zip(keys.iter())
            .map(|(finding, key)| FindingResourceBinding::new(finding, key))
            .collect();
        let (status, expected_scopes, scope_outcomes, scope_explanations) =
            if let Some((scope, outcome)) = dependency_scope {
                let first_source = findings
                    .first()
                    .ok_or(FactError::AllocationFailed)?
                    .evidence_source();
                let outcomes = [ScopeOutcomeEvidence::new(scope, outcome, first_source)];
                let explanations = if outcome == ScopeOutcome::Complete {
                    Vec::new()
                } else {
                    vec![ScopeExplanation::new(
                        outcome,
                        scope,
                        first_source,
                        b"dependency scope incomplete",
                    )]
                };
                (
                    if outcome == ScopeOutcome::Complete {
                        SectionStatus::Complete
                    } else {
                        SectionStatus::Partial
                    },
                    ScopeDenominator::Known { expected: 1 },
                    outcomes.to_vec(),
                    explanations,
                )
            } else {
                (
                    SectionStatus::Complete,
                    ScopeDenominator::Known { expected: 0 },
                    Vec::new(),
                    Vec::new(),
                )
            };
        let input = SectionInput {
            id,
            status,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
                observed: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes,
            scope_outcomes: &scope_outcomes,
            source_links: &source_links,
            scope_explanations: &scope_explanations,
            observed_at_ms: 1_735_689_600_000,
        };
        if replace {
            builder.replace_section_with_finding_resources(input, &finding_resources)?;
        } else {
            builder.add_section_with_finding_resources(input, &finding_resources)?;
        }
        Ok(())
    }

    pub(super) fn view_for<'a>(
        findings: &'a [&'a Finding],
        keys: &'a [ResourceKey],
    ) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
        let mut builder = ViewBuilder::new();
        put_section(&mut builder, "wml-waste", findings, keys, false)?;
        Ok(builder.finish())
    }

    fn safe_report_with_consent<'view, 'data>(
        view: &'view AssessmentView<'data>,
        cost_consent: bool,
    ) -> Result<ShareSafeReport<'data>, Box<dyn std::error::Error>> {
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
        if cost_consent {
            policy = policy.with_cost_consent();
        }
        Ok(share_view(view, &policy)?)
    }

    fn project_savings(
        check: CheckId,
        kind: &str,
        subject: &str,
        quantity: i128,
        rate: Option<i128>,
        cost_consent: bool,
    ) -> TestResult<String> {
        let resource_key = wml_resource(kind, subject)?;
        let (source, evidence_byte): (&str, u8) = match check {
            CheckId::UnusedInferenceComponent => ("cw://sagemaker", 31),
            CheckId::OverprovisionedVectorCapacity => ("cw://vectors", 32),
        };
        let mut input = match check {
            CheckId::UnusedInferenceComponent => component_input(subject, quantity)?,
            CheckId::OverprovisionedVectorCapacity => vector_input(subject, quantity)?,
        };
        input.binding = wml_binding(check, kind, subject, source, evidence_byte, 17)?;
        input = WmlInput::from_captured(input.binding, check, input.evidence);
        input.binding.stable_id = consumer::wml_finding_with_reference(
            check.as_str().as_bytes(),
            b"1",
            subject,
            source.as_bytes(),
            AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
            input.binding.evidence_reference,
            17,
        )?
        .stable_id();
        let resource_finding = consumer::wml_finding_for_input(&input)?;
        let keys = [resource_key];
        let findings = [&resource_finding];
        let view = view_for(&findings, &keys)?;
        let assessment = assess_wml(
            &view,
            &request(
                vec![input],
                WmlRates {
                    rate_per_unit: rate,
                },
            ),
        );
        let mut recommendations = recommendations(&view, &assessment);
        let current = current_recommendations(&view, &assessment);
        assert_eq!(recommendations.len(), current.len());
        let Some(recommendation) = recommendations.pop() else {
            return Err(std::io::Error::other("no recommendation produced").into());
        };
        let amount_text = priced_amount_text(&recommendation);
        let input = savings_input(
            &view,
            &assessment,
            &recommendation,
            amount_text.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .ok_or("no priced savings row produced")?;
        let safe = safe_report_with_consent(&view, cost_consent)?;
        Ok(encode_savings_csv(&view, &safe, &[input])?)
    }

    #[test]
    fn priced_component_projects_a_known_savings_row() -> TestResult<()> {
        let csv = project_savings(
            CheckId::UnusedInferenceComponent,
            "AWS::SageMaker::InferenceComponent",
            "ic-0abc1234",
            10,
            Some(1),
            true,
        )?;
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,0.000010,USD,monthly,known\r\n")
        );
        Ok(())
    }

    #[test]
    fn overprovisioned_vector_projects_its_own_known_savings_row() -> TestResult<()> {
        let csv = project_savings(
            CheckId::OverprovisionedVectorCapacity,
            "AWS::OpenSearch::Index",
            "vi-0abc1234",
            24,
            Some(1),
            true,
        )?;
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,0.000024,USD,monthly,known\r\n")
        );
        Ok(())
    }

    #[test]
    fn amount_is_withheld_and_coverage_unknown_without_cost_consent() -> TestResult<()> {
        let csv = project_savings(
            CheckId::UnusedInferenceComponent,
            "AWS::SageMaker::InferenceComponent",
            "ic-0abc1234",
            10,
            Some(1),
            false,
        )?;
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        assert!(!csv.contains(",0,"));
        Ok(())
    }

    #[test]
    fn rejected_subject_projects_nothing_and_recovery_projects_again() -> TestResult<()> {
        let rejected = project_savings(
            CheckId::UnusedInferenceComponent,
            "AWS::SageMaker::InferenceComponent",
            "ic-0abc1234",
            10,
            None,
            true,
        );
        assert!(rejected.is_err());
        let recovered = project_savings(
            CheckId::UnusedInferenceComponent,
            "AWS::SageMaker::InferenceComponent",
            "ic-0abc1234",
            10,
            Some(1),
            true,
        )?;
        assert!(recovered.contains("0.000010"));
        assert!(!recovered.contains(",0,"));
        Ok(())
    }

    fn dependency_scope_loss_blocks_publication_until_recovery_for_both_checks_case(
        quantity: i128,
    ) -> TestResult<()> {
        let cases = [
            (
                CheckId::UnusedInferenceComponent,
                "AWS::SageMaker::InferenceComponent",
                "ic-scope-recovery",
                "cw://sagemaker",
                31,
                component_ev(true, 0, quantity, 14, 45),
            ),
            (
                CheckId::OverprovisionedVectorCapacity,
                "AWS::OpenSearch::Index",
                "vi-scope-recovery",
                "cw://vectors",
                32,
                vector_ev(true, 5, quantity, 14, 45),
            ),
        ];
        for (check, kind, subject, source, evidence_byte, evidence) in cases {
            let key = wml_resource(kind, subject)?;
            let scope = ScopeKey::new(
                key.account.clone(),
                key.region.clone(),
                ServiceId::parse("ml")?,
                OperationId::parse("DescribeResource")?,
                Some(key.clone()),
            )?;
            let input = captured_input(check, kind, subject, source, evidence_byte, 41, evidence)?;
            let finding = consumer::wml_finding_for_input(&input)?;
            let keys = [key];
            let findings = [&finding];

            let mut initial_builder = ViewBuilder::new();
            put_section_with_scope(
                &mut initial_builder,
                "wml-waste",
                &findings,
                &keys,
                false,
                Some((&scope, ScopeOutcome::Complete)),
            )?;
            let initial_view = initial_builder.finish();
            let initial_assessment = assess_wml(
                &initial_view,
                &request(vec![input.clone()], WmlRates::test_rate(1)),
            );
            let initial_recommendations =
                current_recommendations(&initial_view, &initial_assessment);
            assert_eq!(initial_assessment.publication().len(), 1);
            assert_eq!(
                initial_assessment
                    .publication()
                    .first()
                    .ok_or("initial publication missing")?
                    .classification,
                Classification::Priced {
                    monthly_savings: quantity,
                }
            );
            assert_eq!(initial_assessment.priced_total_monthly_savings(), quantity);
            assert_eq!(initial_recommendations.len(), 1);
            let initial_recommendation = initial_recommendations
                .first()
                .ok_or("initial recommendation missing")?;
            let initial_amount = priced_amount_text(initial_recommendation);
            assert!(
                savings_input(
                    &initial_view,
                    &initial_assessment,
                    initial_recommendation,
                    initial_amount.as_deref(),
                    "USD",
                    BillingPeriod::Monthly,
                )?
                .is_some()
            );

            let mut partial_builder = ViewBuilder::new();
            put_section_with_scope(
                &mut partial_builder,
                "wml-waste",
                &findings,
                &keys,
                false,
                Some((&scope, ScopeOutcome::Unobserved)),
            )?;
            let partial_view = partial_builder.finish();
            let priced_request = request(vec![input.clone()], WmlRates::test_rate(1));
            let prior_assessment = assess_wml(&partial_view, &priced_request);
            assert_eq!(prior_assessment.items().len(), 1);
            assert_eq!(
                prior_assessment
                    .items()
                    .first()
                    .ok_or("partial result missing")?
                    .classification,
                Classification::NotAssessed(NotAssessedReason::InvalidBinding)
            );
            assert!(prior_assessment.publication().is_empty());
            assert_eq!(prior_assessment.priced_total_monthly_savings(), 0);
            assert!(current_recommendations(&partial_view, &prior_assessment).is_empty());
            assert!(
                savings_input(
                    &partial_view,
                    &prior_assessment,
                    initial_recommendation,
                    initial_amount.as_deref(),
                    "USD",
                    BillingPeriod::Monthly,
                )
                .is_err()
            );

            let mut recovered_builder = ViewBuilder::new();
            put_section_with_scope(
                &mut recovered_builder,
                "wml-waste",
                &findings,
                &keys,
                false,
                Some((&scope, ScopeOutcome::Complete)),
            )?;
            let recovered_view = recovered_builder.finish();
            let recovered_assessment = assess_wml(&recovered_view, &priced_request);
            assert_eq!(recovered_assessment.publication().len(), 1);
            assert_eq!(
                recovered_assessment
                    .publication()
                    .first()
                    .ok_or("recovered publication missing")?
                    .classification,
                Classification::Priced {
                    monthly_savings: quantity,
                }
            );
            assert_eq!(
                recovered_assessment.priced_total_monthly_savings(),
                quantity
            );
            let recommendations = current_recommendations(&recovered_view, &recovered_assessment);
            assert_eq!(recommendations.len(), 1);
            let recommendation = recommendations
                .first()
                .ok_or("recovered recommendation missing")?;
            let amount = priced_amount_text(recommendation);
            let projected = savings_input(
                &recovered_view,
                &recovered_assessment,
                recommendation,
                amount.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            )?;
            assert!(projected.is_some());
        }
        Ok(())
    }

    #[test]
    fn dependency_scope_loss_blocks_publication_until_recovery_for_both_checks() -> TestResult<()> {
        let mut runner = proptest::test_runner::TestRunner::new(ProptestConfig {
            cases: 8,
            rng_seed: RngSeed::Fixed(0x00A1_0505),
            ..ProptestConfig::default()
        });
        runner
            .run(&(24i128..=100), |quantity| {
                dependency_scope_loss_blocks_publication_until_recovery_for_both_checks_case(
                    quantity,
                )
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))
            })
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        Ok(())
    }

    #[test]
    fn vector_active_transition_cannot_reuse_a_prior_savings_recommendation() -> TestResult<()> {
        let valid_input = captured_input(
            CheckId::OverprovisionedVectorCapacity,
            "AWS::OpenSearch::Index",
            "vi-0abc1234",
            "cw://vectors",
            32,
            18,
            vector_ev(true, 5, 24, 14, 45),
        )?;
        let valid_finding = consumer::wml_finding_for_input(&valid_input)?;
        let valid_keys = [valid_input.binding.resource.clone()];
        let valid_findings = [&valid_finding];
        let valid_view = view_for(&valid_findings, &valid_keys)?;
        let valid_assessment = assess_wml(
            &valid_view,
            &request(vec![valid_input], WmlRates::test_rate(1)),
        );
        assert_eq!(valid_assessment.publication().len(), 1);
        let prior_recommendations = current_recommendations(&valid_view, &valid_assessment);
        assert_eq!(prior_recommendations.len(), 1);
        let prior_recommendation = prior_recommendations
            .first()
            .ok_or("prior recommendation missing")?;
        let prior_amount = priced_amount_text(prior_recommendation);
        let prior_savings_input = savings_input(
            &valid_view,
            &valid_assessment,
            prior_recommendation,
            prior_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .ok_or("priced vector savings row missing")?;
        let safe = safe_report_with_consent(&valid_view, true)?;
        let prior_csv = encode_savings_csv(&valid_view, &safe, &[prior_savings_input])?;
        assert!(prior_csv.contains("0.000024"));

        let active_input = captured_input(
            CheckId::OverprovisionedVectorCapacity,
            "AWS::OpenSearch::Index",
            "vi-0abc1234",
            "cw://vectors",
            32,
            19,
            vector_ev(true, 20, 24, 14, 45),
        )?;
        let active_finding = consumer::wml_finding_for_input(&active_input)?;
        let active_keys = [active_input.binding.resource.clone()];
        let active_findings = [&active_finding];
        let active_view = view_for(&active_findings, &active_keys)?;
        let active_assessment = assess_wml(
            &active_view,
            &request(vec![active_input], WmlRates::test_rate(1)),
        );
        assert_eq!(
            active_assessment
                .items()
                .first()
                .ok_or("active assessment item missing")?
                .classification,
            Classification::NotEligible
        );
        assert!(active_assessment.publication().is_empty());
        assert!(recommendations(&active_view, &active_assessment).is_empty());
        assert!(current_recommendations(&active_view, &active_assessment).is_empty());
        assert_eq!(
            savings_input(
                &active_view,
                &active_assessment,
                prior_recommendation,
                prior_amount.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            )?,
            None
        );
        Ok(())
    }

    #[test]
    fn unpriced_consumer_results_keep_id_evidence_and_explicit_reasons() -> TestResult<()> {
        let component_key = wml_resource("AWS::SageMaker::InferenceComponent", "ic-0abc1234")?;
        let component_input = captured_input(
            CheckId::UnusedInferenceComponent,
            "AWS::SageMaker::InferenceComponent",
            "ic-0abc1234",
            "cw://sagemaker",
            31,
            17,
            component_ev(true, 0, 10, 14, 45),
        )?;
        let component_finding = consumer::wml_finding_for_input(&component_input)?;
        let component_keys = [component_key];
        let component_findings = [&component_finding];
        let component_view = view_for(&component_findings, &component_keys)?;
        let component_assessment = assess_wml(
            &component_view,
            &request(
                vec![component_input],
                WmlRates {
                    rate_per_unit: None,
                },
            ),
        );
        let component_recommendations =
            current_recommendations(&component_view, &component_assessment);
        assert_eq!(component_recommendations.len(), 1);
        let component = component_recommendations
            .first()
            .ok_or("component recommendation missing")?;
        assert_eq!(component.subject_id(), "ic-0abc1234");
        assert_eq!(component.check, CheckId::UnusedInferenceComponent);
        assert_eq!(
            component.evidence_reference(),
            component_finding.selected_provenance().evidence_reference()
        );
        assert_eq!(component.evidence_period(), 17);
        assert_eq!(
            component.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingRate,
            }
        );
        assert_eq!(component.priced_monthly_savings_micros(), None);
        assert!(
            savings_input(
                &component_view,
                &component_assessment,
                component,
                None,
                "USD",
                BillingPeriod::Monthly,
            )?
            .is_none()
        );

        let vector_key = wml_resource("AWS::OpenSearch::Index", "vi-0abc1234")?;
        let vector_input = captured_input(
            CheckId::OverprovisionedVectorCapacity,
            "AWS::OpenSearch::Index",
            "vi-0abc1234",
            "cw://vectors",
            32,
            18,
            vector_ev(false, 0, 24, 14, 45),
        )?;
        let vector_finding = consumer::wml_finding_for_input(&vector_input)?;
        let vector_keys = [vector_key];
        let vector_findings = [&vector_finding];
        let vector_view = view_for(&vector_findings, &vector_keys)?;
        let vector_assessment = assess_wml(
            &vector_view,
            &request(vec![vector_input], WmlRates::test_rate(1)),
        );
        let vector_recommendations = current_recommendations(&vector_view, &vector_assessment);
        assert_eq!(vector_recommendations.len(), 1);
        let vector = vector_recommendations
            .first()
            .ok_or("vector recommendation missing")?;
        assert_eq!(vector.subject_id(), "vi-0abc1234");
        assert_eq!(vector.check, CheckId::OverprovisionedVectorCapacity);
        assert_eq!(
            vector.evidence_reference(),
            vector_finding.selected_provenance().evidence_reference()
        );
        assert_eq!(vector.evidence_period(), 18);
        assert_eq!(
            vector.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservation,
            }
        );
        assert!(
            savings_input(
                &vector_view,
                &vector_assessment,
                vector,
                None,
                "USD",
                BillingPeriod::Monthly,
            )?
            .is_none()
        );

        let active = assess_wml(
            &component_view,
            &request(
                vec![captured_input(
                    CheckId::UnusedInferenceComponent,
                    "AWS::SageMaker::InferenceComponent",
                    "ic-0abc1234",
                    "cw://sagemaker",
                    31,
                    17,
                    component_ev(true, 5, 10, 14, 45),
                )?],
                WmlRates::test_rate(1),
            ),
        );
        assert!(current_recommendations(&component_view, &active).is_empty());
        Ok(())
    }

    include!("consumer_security.rs");
}
