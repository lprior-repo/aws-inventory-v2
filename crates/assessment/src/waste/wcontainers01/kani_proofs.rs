//! Kani harnesses for the real containers01 pure core and consuming intake.
//! No harness duplicates the classification algorithm.

use super::intake::{
    ContainerCheck, ContainersIntake, ContainersIntakeOutcome, ContainersObservation,
    record_containers_observation, resource_key,
};
use super::{
    CheckId, Classification, ContainersEvidence, EvidenceProvenance, NotAssessedReason,
    PriceProvenance, SubjectKind, classify, threshold_classification,
};
use crate::evidence::fact::EvidenceReference;

fn node_group(
    nodes: i128,
    utilization_pct: i128,
    lookback_hours: i128,
    blocked: bool,
) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EksNodeGroup),
        provenance: Some(EvidenceProvenance::CloudWatch),
        price_provenance: Some(PriceProvenance::NodeMonthlyCost),
        provisioned_nodes: Some(nodes),
        node_monthly_cost: Some(100),
        observed_utilization_pct: Some(utilization_pct),
        requested_cpu_units: None,
        observed_avg_cpu_utilization_bp: None,
        cpu_rate_per_cpu_unit_month: None,
        lookback_hours: Some(lookback_hours),
        cleanup_blocked: blocked,
    }
}

fn service(
    requested_cpu_units: i128,
    observed_avg_cpu_utilization_bp: i128,
    rate_per_cpu_unit_month: i128,
    blocked: bool,
) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EcsService),
        provenance: Some(EvidenceProvenance::TaskDefinitionAndCloudWatch),
        price_provenance: Some(PriceProvenance::CpuUnitMonth),
        provisioned_nodes: None,
        node_monthly_cost: None,
        observed_utilization_pct: None,
        requested_cpu_units: Some(requested_cpu_units),
        observed_avg_cpu_utilization_bp: Some(observed_avg_cpu_utilization_bp),
        cpu_rate_per_cpu_unit_month: Some(rate_per_cpu_unit_month),
        lookback_hours: Some(24),
        cleanup_blocked: blocked,
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let savings: i128 = kani::any();
    let threshold: i128 = kani::any();
    match threshold_classification(savings, threshold) {
        Classification::Priced { monthly_savings } => {
            assert_eq!(monthly_savings, savings);
            assert!(savings > 0 && savings >= threshold);
        }
        Classification::BelowThreshold { monthly_savings } => {
            assert_eq!(monthly_savings, savings);
            assert!(savings <= 0 || savings < threshold);
        }
        _ => unreachable!(),
    }
    kani::cover!(savings > 0 && savings == threshold);
    kani::cover!(savings > 0 && savings < threshold);
    kani::cover!(savings > threshold);
    kani::cover!(savings == 0);
    kani::cover!(savings == i128::MIN);
    kani::cover!(savings == i128::MAX && threshold == i128::MAX);
}

#[kani::proof]
#[kani::unwind(12)]
fn idle_threshold_and_protection_boundaries() {
    let nodes: i128 = kani::any();
    kani::assume(nodes >= 1 && nodes <= 1000);
    let savings = nodes * 100;
    let at = classify(
        CheckId::IdleEksNodeGroup,
        node_group(nodes, 5, 24, false),
        savings,
    );
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: savings
        }
    );
    let below = classify(
        CheckId::IdleEksNodeGroup,
        node_group(nodes, 5, 24, false),
        savings + 1,
    );
    assert_eq!(
        below,
        Classification::BelowThreshold {
            monthly_savings: savings
        }
    );
    let protected = classify(
        CheckId::IdleEksNodeGroup,
        node_group(nodes, 5, 24, true),
        savings,
    );
    assert_eq!(protected, Classification::Protected);
    let protected_below = classify(
        CheckId::IdleEksNodeGroup,
        node_group(nodes, 5, 24, true),
        savings + 1,
    );
    assert_eq!(
        protected_below,
        Classification::BelowThreshold {
            monthly_savings: savings
        }
    );
    kani::cover!(nodes == 1);
    kani::cover!(nodes == 1000);
    kani::cover!(savings == 100);
    kani::cover!(savings == 100_000);
}

#[kani::proof]
#[kani::unwind(12)]
fn low_cpu_threshold_and_protection_boundaries() {
    let requested: i128 = kani::any();
    let remaining_bp: i128 = kani::any();
    kani::assume(requested >= 1 && requested <= 100_000);
    kani::assume(remaining_bp >= 1 && remaining_bp <= 10_000);
    let observed_bp = 10_000 - remaining_bp;
    // A rate of 10,000 micros/unit-month cancels the basis-point denominator,
    // giving an exact symbolic threshold without a second classifier.
    let savings = requested * remaining_bp;
    let at = classify(
        CheckId::LowRequestedCpu,
        service(requested, observed_bp, 10_000, false),
        savings,
    );
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: savings
        }
    );
    let below = classify(
        CheckId::LowRequestedCpu,
        service(requested, observed_bp, 10_000, false),
        savings + 1,
    );
    assert_eq!(
        below,
        Classification::BelowThreshold {
            monthly_savings: savings
        }
    );
    let protected = classify(
        CheckId::LowRequestedCpu,
        service(requested, observed_bp, 10_000, true),
        savings,
    );
    assert_eq!(protected, Classification::Protected);
    let protected_below = classify(
        CheckId::LowRequestedCpu,
        service(requested, observed_bp, 10_000, true),
        savings + 1,
    );
    assert_eq!(
        protected_below,
        Classification::BelowThreshold {
            monthly_savings: savings
        }
    );
    kani::cover!(savings == 1);
    kani::cover!(savings == 1_000_000_000);
    kani::cover!(requested == 1 && remaining_bp == 1);
    kani::cover!(observed_bp == 0);
    kani::cover!(observed_bp == 9_999);
}

#[kani::proof]
#[kani::unwind(16)]
fn adjacent_and_invalid_values_fail_closed() {
    let utilization: i128 = kani::any();
    let lookback: i128 = kani::any();
    kani::assume(utilization >= -1 && utilization <= 101);
    kani::assume(lookback >= 0 && lookback <= 745);
    let result = classify(
        CheckId::IdleEksNodeGroup,
        node_group(2, utilization, lookback, false),
        200,
    );
    if !(1..=744).contains(&lookback) || !(0..=100).contains(&utilization) {
        assert_eq!(
            result,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    } else if utilization > 5 {
        assert_eq!(result, Classification::NoWaste);
    } else {
        assert_eq!(
            result,
            Classification::Priced {
                monthly_savings: 200
            }
        );
    }

    let cpu_utilization_bp: i128 = kani::any();
    kani::assume(cpu_utilization_bp >= -1 && cpu_utilization_bp <= 10_001);
    let cpu_result = classify(
        CheckId::LowRequestedCpu,
        service(2, cpu_utilization_bp, 10_000, false),
        1,
    );
    if cpu_utilization_bp < 0 {
        assert_eq!(
            cpu_result,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    } else if cpu_utilization_bp >= 10_000 {
        assert_eq!(cpu_result, Classification::NoWaste);
    } else {
        assert_eq!(
            cpu_result,
            Classification::Priced {
                monthly_savings: 2 * (10_000 - cpu_utilization_bp),
            }
        );
    }

    let negative_rate = classify(CheckId::LowRequestedCpu, service(2, 1, -1, false), 1);
    assert_eq!(
        negative_rate,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    kani::cover!(utilization == -1);
    kani::cover!(utilization == 0);
    kani::cover!(utilization == 5);
    kani::cover!(utilization == 6);
    kani::cover!(utilization == 100);
    kani::cover!(utilization == 101);
    kani::cover!(lookback == 0);
    kani::cover!(lookback == 1);
    kani::cover!(lookback == 744);
    kani::cover!(lookback == 745);
    kani::cover!(cpu_utilization_bp == -1);
    kani::cover!(cpu_utilization_bp == 0);
    kani::cover!(cpu_utilization_bp == 9_999);
    kani::cover!(cpu_utilization_bp == 10_000);
    kani::cover!(cpu_utilization_bp == 10_001);
}

#[kani::proof]
#[kani::unwind(12)]
fn checked_arithmetic_overflow_is_not_a_price() {
    let idle = classify(
        CheckId::IdleEksNodeGroup,
        node_group(i128::MAX, 2, 24, false),
        100,
    );
    assert_eq!(
        idle,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    let low_cpu = classify(
        CheckId::LowRequestedCpu,
        service(i128::MAX, 0, 100, false),
        100,
    );
    assert_eq!(
        low_cpu,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    let second_product_overflow = classify(
        CheckId::LowRequestedCpu,
        service(i128::MAX / 10_000, 0, 100, false),
        100,
    );
    assert_eq!(
        second_product_overflow,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[kani::proof]
#[kani::unwind(65)]
fn caller_fixture_rate_is_rejected_without_catalog_offer() {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::ECS::Service",
        "service-workload-1",
    )
    .expect("valid cataloged ECS service");
    let evidence = service(4000, 2500, 1, false);
    let classification = classify(CheckId::LowRequestedCpu, evidence, 3000);
    assert_eq!(
        classification,
        Classification::Priced {
            monthly_savings: 3000
        }
    );
    let observation = ContainersObservation {
        check: ContainerCheck::LowRequestedCpu,
        resource: &resource,
        evidence_source: b"catalog:ECSServiceTaskDefinition+cloudwatch:ECSServiceCpuUtilizationBp+price:CpuUnitMonth",
        evidence_reference: EvidenceReference::from_bytes([7; 32]),
        period: 9,
        observed_at_ms: 9_000,
        threshold: 3000,
        classification,
        evidence,
    };
    let mut log = ContainersIntake::new();
    let result = record_containers_observation(&mut log, observation, "containers");
    assert!(matches!(result, Err(ContainersIntakeError::EvidenceSourceMismatch)));
    assert!(log.entries().is_empty());
    assert!(log.view().expect("empty view").section("containers").is_none());
    kani::cover!(matches!(result, Err(ContainersIntakeError::EvidenceSourceMismatch)));

    let valid_observation = ContainersObservation {
        evidence_source: b"ecs:TaskDefinition+cloudwatch:ECSServiceCpuUtilizationAverage",
        ..observation
    };
    let mut valid_log = ContainersIntake::new();
    let valid_result = record_containers_observation(&mut valid_log, valid_observation, "containers");
    assert!(matches!(valid_result, Err(ContainersIntakeError::UnsupportedCatalogPrice)));
    let builder = valid_log.view().expect("unpriced evidence view");
    let section = builder.section("containers").expect("unavailable section retained");
    assert_eq!(section.findings().len(), 1);
    assert_eq!(section.findings()[0].finding().envelope().amount_basis(), AmountBasis::Absent);
    kani::cover!(matches!(valid_result, Err(ContainersIntakeError::UnsupportedCatalogPrice)));
}
