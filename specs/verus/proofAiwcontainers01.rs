#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers01.rs"]
mod wcontainers01;

use vstd::prelude::*;
use wcontainers01::*;

verus! {

// Executable fixtures call the same production classifier used by Cargo;
// this harness contains no spec-side copy of the decision tree.
fn node_group_ev(
    nodes: i128,
    utilization_pct: i128,
    blocked: bool,
    lookback_hours: Option<i128>,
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
        lookback_hours: lookback_hours,
        cleanup_blocked: blocked,
    }
}

fn service_ev(
    requested_cpu_units: i128,
    observed_avg_cpu_utilization_bp: i128,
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
        cpu_rate_per_cpu_unit_month: Some(1),
        lookback_hours: Some(24),
        cleanup_blocked: blocked,
    }
}

fn witness_idle_priced() {
    let result = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, Some(24)), 300);
    assert(result == (Classification::Priced { monthly_savings: 300 }));
}

fn witness_low_cpu_priced() {
    let result = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, false), 3000);
    assert(result == (Classification::Priced { monthly_savings: 3000 }));
}

// The core classifies measured savings from scalar inputs, but no Verus
// witness may authorize those scalars as catalog quotes. Consumers must leave
// these otherwise-priced classifications unpublishable until an exact
// service offer and dated USD rate are available.
fn witness_scalar_rates_are_not_quote_authority() {
    let idle = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, Some(24)), 300);
    assert(idle == (Classification::Priced { monthly_savings: 300 }));
    assert(!has_supported_monthly_offer(CheckId::IdleEksNodeGroup));
    assert(classification_requires_monthly_offer(idle));
    let idle_low_threshold = classify(CheckId::IdleEksNodeGroup, node_group_ev(1, 2, false, Some(24)), 101);
    assert(idle_low_threshold == (Classification::BelowThreshold { monthly_savings: 100 }));
    assert(classification_requires_monthly_offer(idle_low_threshold));
    let idle_protected = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, true, Some(24)), 100);
    assert(idle_protected == Classification::Protected);
    assert(classification_requires_monthly_offer(idle_protected));
    let idle_active = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 6, false, Some(24)), 100);
    assert(idle_active == Classification::NoWaste);
    assert(!classification_requires_monthly_offer(idle_active));
    let cpu = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, false), 3000);
    assert(cpu == (Classification::Priced { monthly_savings: 3000 }));
    assert(classification_requires_monthly_offer(cpu));
    let cpu_low_threshold = classify(CheckId::LowRequestedCpu, service_ev(1000, 0, false), 1001);
    assert(cpu_low_threshold == (Classification::BelowThreshold { monthly_savings: 1000 }));
    assert(classification_requires_monthly_offer(cpu_low_threshold));
    let cpu_protected = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, true), 3000);
    assert(cpu_protected == Classification::Protected);
    assert(classification_requires_monthly_offer(cpu_protected));
    let cpu_active = classify(CheckId::LowRequestedCpu, service_ev(1000, 10000, false), 100);
    assert(cpu_active == Classification::NoWaste);
    assert(!classification_requires_monthly_offer(cpu_active));
    assert(!has_supported_monthly_offer(CheckId::LowRequestedCpu));
}

fn witness_unpriced_recovery_is_not_a_savings_claim() {
    let mut missing_evidence = service_ev(4_000, 2_500, false);
    missing_evidence.lookback_hours = None;
    let missing = classify(CheckId::LowRequestedCpu, missing_evidence, 3_000);
    assert(missing == Classification::NotAssessed(NotAssessedReason::MissingLookback));
    assert(!requires_unavailable_monthly_offer(CheckId::LowRequestedCpu, missing));

    // Restored telemetry reaches the production classifier, but the current
    // price registry has no exact ECS service offer; recovery must remain
    // unavailable for savings rather than reviving the injected scalar rate.
    let recovered = classify(
        CheckId::LowRequestedCpu,
        service_ev(4_000, 2_500, false),
        3_000,
    );
    assert(recovered == (Classification::Priced { monthly_savings: 3_000 }));
    assert(!has_supported_monthly_offer(CheckId::LowRequestedCpu));
    assert(requires_unavailable_monthly_offer(CheckId::LowRequestedCpu, recovered));
}
fn witness_catalog_has_no_container_quote_binding() {
    // The scalar evidence classifies as savings in the arithmetic core, while
    // the production support predicate independently says no monthly offer
    // exists for either check. The intake consumer is not compiled in this
    // Verus root, so publication behavior remains covered by Rust consumer tests.
    let idle = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, Some(24)), 100);
    let cpu = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, false), 100);
    assert(idle == (Classification::Priced { monthly_savings: 300 }));
    assert(cpu == (Classification::Priced { monthly_savings: 3000 }));
    assert(!has_supported_monthly_offer(CheckId::IdleEksNodeGroup));
    assert(!has_supported_monthly_offer(CheckId::LowRequestedCpu));
}
fn witness_exact_quote_is_unavailable_for_container_rates() {
    let idle = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, Some(24)), 1);
    let ecs = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, false), 1);
    assert(classification_requires_monthly_offer(idle));
    assert(classification_requires_monthly_offer(ecs));
    assert(requires_unavailable_monthly_offer(CheckId::IdleEksNodeGroup, idle));
    assert(requires_unavailable_monthly_offer(CheckId::LowRequestedCpu, ecs));
    assert(!has_supported_monthly_offer(CheckId::IdleEksNodeGroup));
    assert(!has_supported_monthly_offer(CheckId::LowRequestedCpu));

    let mut missing_idle_rate = node_group_ev(3, 2, false, Some(24));
    missing_idle_rate.node_monthly_cost = None;
    assert(classify(CheckId::IdleEksNodeGroup, missing_idle_rate, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingNodeCost));
    let mut missing_ecs_rate = service_ev(4000, 2500, false);
    missing_ecs_rate.cpu_rate_per_cpu_unit_month = None;
    assert(classify(CheckId::LowRequestedCpu, missing_ecs_rate, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingCpuRate));

    let active_idle = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 6, false, Some(24)), 1);
    let active_ecs = classify(CheckId::LowRequestedCpu, service_ev(1000, 10000, false), 1);
    assert(active_idle == Classification::NoWaste);
    assert(active_ecs == Classification::NoWaste);
    assert(!classification_requires_monthly_offer(active_idle));
    assert(!classification_requires_monthly_offer(active_ecs));
}

fn witness_unavailable_offer_blocks_both_check_ids() {
    assert(!has_supported_monthly_offer(CheckId::IdleEksNodeGroup));
    assert(!has_supported_monthly_offer(CheckId::LowRequestedCpu));

    // Fully measured inputs and caller fixture rates can classify the pure
    // arithmetic, but the intake must not publish those scalar estimates.
    let idle = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, Some(24)), 100);
    assert(idle == (Classification::Priced { monthly_savings: 300 }));
    let cpu = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, false), 100);
    assert(cpu == (Classification::Priced { monthly_savings: 3000 }));
}

fn witness_subject_isolation() {
    let idle = classify(CheckId::LowRequestedCpu, node_group_ev(3, 2, false, Some(24)), 300);
    assert(idle == Classification::NotEligible);
    let low_cpu = classify(CheckId::IdleEksNodeGroup, service_ev(4000, 2500, false), 3000);
    assert(low_cpu == Classification::NotEligible);
}

fn witness_active_counterexamples() {
    let idle = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 6, false, Some(24)), 300);
    assert(idle == Classification::NoWaste);
    let low_cpu = classify(CheckId::LowRequestedCpu, service_ev(1000, 10000, false), 100);
    assert(low_cpu == Classification::NoWaste);
    let above_full = classify(CheckId::LowRequestedCpu, service_ev(500, 10001, false), 100);
    assert(above_full == Classification::NoWaste);
    let zero_requested = classify(CheckId::LowRequestedCpu, service_ev(0, 0, false), 100);
    assert(zero_requested == Classification::NoWaste);
}

fn witness_missing_lookback() {
    let result = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, None), 300);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookback));
    let mut service_evidence = service_ev(4000, 2500, false);
    service_evidence.lookback_hours = None;
    let low_cpu = classify(CheckId::LowRequestedCpu, service_evidence, 3000);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::MissingLookback));
}

fn witness_missing_dependency_scope() {
    let mut idle_ev = node_group_ev(3, 2, false, Some(24));
    idle_ev.subject_kind = None;
    let idle = classify(CheckId::IdleEksNodeGroup, idle_ev, 300);
    assert(idle == Classification::NotAssessed(NotAssessedReason::MissingSubjectKind));

    let mut service_evidence = service_ev(4000, 2500, false);
    service_evidence.subject_kind = None;
    let low_cpu = classify(CheckId::LowRequestedCpu, service_evidence, 3000);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::MissingSubjectKind));
}

fn witness_missing_required_measurement() {
    let mut idle_ev = node_group_ev(3, 2, false, Some(24));
    idle_ev.observed_utilization_pct = None;
    let idle = classify(CheckId::IdleEksNodeGroup, idle_ev, 300);
    assert(idle == Classification::NotAssessed(NotAssessedReason::MissingUtilization));

    let mut service_evidence = service_ev(4000, 2500, false);
    service_evidence.requested_cpu_units = None;
    let low_cpu = classify(CheckId::LowRequestedCpu, service_evidence, 3000);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu));

    let mut service_evidence = service_ev(4000, 2500, false);
    service_evidence.observed_avg_cpu_utilization_bp = None;
    let low_cpu = classify(CheckId::LowRequestedCpu, service_evidence, 3000);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::MissingObservedCpu));
}

// Missing the measured service CPU series is unavailable, not a utilization
// guess or a zero-savings inference.
fn witness_missing_ecs_cpu_measurement() {
    let mut evidence = service_ev(4000, 2500, false);
    evidence.observed_avg_cpu_utilization_bp = None;
    assert(classify(CheckId::LowRequestedCpu, evidence, 3000)
        == Classification::NotAssessed(NotAssessedReason::MissingObservedCpu));
}

fn witness_missing_ecs_price_scalar_is_not_assessed() {
    let mut evidence = service_ev(4000, 2500, false);
    evidence.cpu_rate_per_cpu_unit_month = None;
    assert(classify(CheckId::LowRequestedCpu, evidence, 3000)
        == Classification::NotAssessed(NotAssessedReason::MissingCpuRate));
}

fn witness_missing_price_provenance() {
    let mut idle_ev = node_group_ev(3, 2, false, Some(24));
    idle_ev.price_provenance = None;
    let idle = classify(CheckId::IdleEksNodeGroup, idle_ev, 300);
    assert(idle == Classification::NotAssessed(NotAssessedReason::MissingPriceProvenance));

    let mut service_evidence = service_ev(4000, 2500, false);
    service_evidence.price_provenance = Some(PriceProvenance::NodeMonthlyCost);
    let low_cpu = classify(CheckId::LowRequestedCpu, service_evidence, 3000);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::InvalidPriceProvenance));
}

fn witness_protection_blocks_price() {
    let result = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, true, Some(24)), 300);
    assert(result == Classification::Protected);
    let low_cpu = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, true), 3000);
    assert(low_cpu == Classification::Protected);
}

fn witness_threshold_boundaries() {
    let idle_at = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, Some(24)), 300);
    assert(idle_at == (Classification::Priced { monthly_savings: 300 }));
    let idle_above = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, Some(24)), 301);
    assert(idle_above == (Classification::BelowThreshold { monthly_savings: 300 }));

    let cpu_at = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, false), 3000);
    assert(cpu_at == (Classification::Priced { monthly_savings: 3000 }));
    let cpu_above = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, false), 3001);
    assert(cpu_above == (Classification::BelowThreshold { monthly_savings: 3000 }));
}

fn witness_threshold_either_side_symbolic(savings: i128, threshold: i128) {
    let result = threshold_classification(savings, threshold);
    match result {
        Classification::Priced { monthly_savings } => {
            assert(monthly_savings == savings);
            assert(savings > 0 && savings >= threshold);
        },
        Classification::BelowThreshold { monthly_savings } => {
            assert(monthly_savings == savings);
            assert(savings <= 0 || savings < threshold);
        },
        _ => assert(false),
    }
}

fn witness_invalid_adjacent_values() {
    let low_lookback = classify(
        CheckId::IdleEksNodeGroup,
        node_group_ev(3, 2, false, Some(0)),
        300,
    );
    assert(low_lookback == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let high_lookback = classify(
        CheckId::IdleEksNodeGroup,
        node_group_ev(3, 2, false, Some(745)),
        300,
    );
    assert(high_lookback == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let negative_utilization = classify(
        CheckId::IdleEksNodeGroup,
        node_group_ev(3, -1, false, Some(24)),
        300,
    );
    assert(negative_utilization == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let excessive_utilization = classify(
        CheckId::IdleEksNodeGroup,
        node_group_ev(3, 101, false, Some(24)),
        300,
    );
    assert(excessive_utilization == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
    let negative_cpu_utilization = classify(CheckId::LowRequestedCpu, service_ev(2, -1, false), 1);
    assert(negative_cpu_utilization == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
}

fn witness_fractional_micros_round_down() {
    let result = classify(CheckId::LowRequestedCpu, service_ev(1, 1, false), 100);
    assert(result == (Classification::BelowThreshold { monthly_savings: 0 }));

    let mut rated = service_ev(3, 2500, false);
    rated.cpu_rate_per_cpu_unit_month = Some(7);
    let at = classify(CheckId::LowRequestedCpu, rated, 15);
    assert(at == (Classification::Priced { monthly_savings: 15 }));
    let above = classify(CheckId::LowRequestedCpu, rated, 16);
    assert(above == (Classification::BelowThreshold { monthly_savings: 15 }));
}

fn witness_checked_arithmetic_overflow() {
    let idle = classify(
        CheckId::IdleEksNodeGroup,
        node_group_ev(i128::MAX, 2, false, Some(24)),
        300,
    );
    assert(idle == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));

    let mut service_evidence = service_ev(i128::MAX, 0, false);
    service_evidence.cpu_rate_per_cpu_unit_month = Some(100);
    let low_cpu = classify(CheckId::LowRequestedCpu, service_evidence, 300);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));

    let mut service_evidence = service_ev(i128::MAX / 10000, 0, false);
    service_evidence.cpu_rate_per_cpu_unit_month = Some(100);
    let low_cpu = classify(CheckId::LowRequestedCpu, service_evidence, 300);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

} // verus!
fn main() {
    witness_idle_priced();
    witness_low_cpu_priced();
    witness_scalar_rates_are_not_quote_authority();
    witness_unpriced_recovery_is_not_a_savings_claim();
    witness_catalog_has_no_container_quote_binding();
    witness_missing_ecs_cpu_measurement();
    witness_missing_ecs_price_scalar_is_not_assessed();
    witness_exact_quote_is_unavailable_for_container_rates();
    witness_unavailable_offer_blocks_both_check_ids();
    witness_subject_isolation();
    witness_active_counterexamples();
    witness_missing_lookback();
    witness_missing_dependency_scope();
    witness_missing_required_measurement();
    witness_missing_price_provenance();
    witness_protection_blocks_price();
    witness_threshold_boundaries();
    witness_invalid_adjacent_values();
    witness_fractional_micros_round_down();
    witness_checked_arithmetic_overflow();
    println!("all containers01 Verus witnesses verified");
}
