#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers01/flux_core.rs"]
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
    let cpu = classify(CheckId::LowRequestedCpu, service_ev(4000, 2500, false), 3000);
    assert(cpu == (Classification::Priced { monthly_savings: 3000 }));
    assert(!has_supported_monthly_offer(CheckId::LowRequestedCpu));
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
