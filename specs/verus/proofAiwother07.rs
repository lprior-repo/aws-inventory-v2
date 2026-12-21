#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother07.rs"]
mod wother07;

use vstd::prelude::*;
use wother07::*;

verus! {

pub open spec fn idle_memorydb(
    subject: i128,
    days: Option<i128>,
    cost: Option<i128>,
) -> OtherEvidence {
    OtherEvidence {
        subject_id: subject,
        region_id: 1,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: Some(0),
        lookback_days: days,
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: cost,
        exclusion: None,
    }
}

pub open spec fn unused_route53(
    subject: i128,
    days: Option<i128>,
    cost: Option<i128>,
) -> OtherEvidence {
    OtherEvidence {
        subject_id: subject,
        region_id: 1,
        kind: ResourceKind::Route53HealthCheck,
        observed_signal: Some(0),
        lookback_days: days,
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: cost,
        exclusion: None,
    }
}

/// A raw-cent observation has no scoped, dated rate and cannot publish savings.
fn witness_memorydb_missing_price_evidence() {
    let item = consume(CheckId::IdleMemoryDbCluster, idle_memorydb(7001, Some(14), Some(4000)));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(idle_memorydb);
        assert(item.check_id@ == "wother07.idle_memorydb_cluster"@);
        assert(item.subject_id == 7001);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
        assert(item.monthly_savings_cents() == 0);
    }
}

/// The pricing threshold helper is an independent proof, not source evidence.
fn witness_memorydb_priced() {
    let item = consume(CheckId::IdleMemoryDbCluster, idle_memorydb(7001, Some(14), Some(4000)));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        reveal(check_id_spec);
        reveal(idle_memorydb);
        reveal(unused_route53);
        assert(item.check_id@ == "wother07.idle_memorydb_cluster"@);
        assert(item.subject_id == 7001);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

/// A raw-cent observation has no scoped, dated rate and cannot publish savings.
fn witness_route53_missing_price_evidence() {
    let item = consume(CheckId::UnusedRoute53HealthCheck, unused_route53(9002, Some(7), Some(50)));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(route53_policy);
        reveal(unused_route53);
        assert(item.check_id@ == "wother07.unused_route53_health_check"@);
        assert(item.subject_id == 9002);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
        assert(item.monthly_savings_cents() == 0);
    }
}

/// A raw-cent Route53 observation cannot be promoted to a savings claim.
fn witness_route53_priced() {
    let item = consume(CheckId::UnusedRoute53HealthCheck, unused_route53(9002, Some(7), Some(50)));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        reveal(check_id_spec);
        reveal(idle_memorydb);
        reveal(unused_route53);
        assert(item.check_id@ == "wother07.unused_route53_health_check"@);
        assert(item.subject_id == 9002);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

/// Removing dependency scope makes the deployed result unknown, never zero savings.
fn witness_missing_dependency_scope() {
    let ev = OtherEvidence {
        subject_id: 7001,
        region_id: 1,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: Some(0),
        lookback_days: Some(14),
        dependency_scope: None,
        monthly_cost_cents: Some(4000),
        exclusion: None,
    };
    let item = consume(CheckId::IdleMemoryDbCluster, ev);
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::MissingDependencyScope,
        ));
    }
}

fn witness_partial_dependency_scope() {
    let ev = OtherEvidence {
        subject_id: 9002,
        region_id: 1,
        kind: ResourceKind::Route53HealthCheck,
        observed_signal: Some(0),
        lookback_days: Some(7),
        dependency_scope: Some(DependencyStatus::Partial),
        monthly_cost_cents: Some(50),
        exclusion: None,
    };
    let item = consume(CheckId::UnusedRoute53HealthCheck, ev);
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::PartialDependencyScope,
        ));
    }
}

fn witness_missing_cost_not_assessed() {
    let item = consume(CheckId::IdleMemoryDbCluster, idle_memorydb(7001, Some(14), None));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        reveal(idle_memorydb);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

/// A raw $0.99 monthly amount still lacks a validated rate binding.
fn witness_known_cost_below_threshold() {
    let item = consume(CheckId::IdleMemoryDbCluster, idle_memorydb(7001, Some(14), Some(99)));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        reveal(idle_memorydb);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
        assert(item.monthly_savings_cents() == 0);
    }
}

fn witness_missing_signal_not_assessed() {
    let ev = OtherEvidence {
        subject_id: 7001,
        region_id: 1,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: None,
        lookback_days: Some(14),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: Some(4000),
        exclusion: None,
    };
    let item = consume(CheckId::IdleMemoryDbCluster, ev);
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::MissingSignal,
        ));
    }
}

fn witness_short_lookback_not_assessed() {
    let short = consume(CheckId::IdleMemoryDbCluster, idle_memorydb(7001, Some(13), Some(4000)));
    let negative = consume(
        CheckId::IdleMemoryDbCluster,
        idle_memorydb(7001, Some(-1i128), Some(4000)),
    );
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        reveal(idle_memorydb);
        assert(short.classification == Classification::NotAssessed(
            NotAssessedReason::ShortObservationWindow,
        ));
        assert(negative.classification == Classification::NotAssessed(
            NotAssessedReason::InvalidQuantity,
        ));
    }
}

/// An active resource is not idle and cannot be priced by this rule.
fn witness_active_subject_not_idle() {
    let ev = OtherEvidence {
        subject_id: 7001,
        region_id: 1,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: Some(3),
        lookback_days: Some(14),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: Some(4000),
        exclusion: None,
    };
    let item = consume(CheckId::IdleMemoryDbCluster, ev);
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(item.classification == Classification::NotIdle { observed_signal: 3 });
    }
}

/// The same evidence under the other ID is not eligible.
fn witness_wrong_kind_not_eligible() {
    let item = consume(
        CheckId::UnusedRoute53HealthCheck,
        idle_memorydb(7001, Some(14), Some(4000)),
    );
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        reveal(idle_memorydb);
        assert(item.classification == Classification::NotEligible);
    }
}

fn witness_protection_excluded() {
    let ev = OtherEvidence {
        subject_id: 9002,
        region_id: 1,
        kind: ResourceKind::Route53HealthCheck,
        observed_signal: Some(0),
        lookback_days: Some(7),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: Some(50),
        exclusion: Some(Exclusion::Protection),
    };
    let item = consume(CheckId::UnusedRoute53HealthCheck, ev);
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(item.classification == Classification::Excluded(Exclusion::Protection));
    }
}

fn witness_retention_excluded() {
    let ev = OtherEvidence {
        subject_id: 7001,
        region_id: 1,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: Some(0),
        lookback_days: Some(14),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: Some(4000),
        exclusion: Some(Exclusion::Retention),
    };
    let item = consume(CheckId::IdleMemoryDbCluster, ev);
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(item.classification == Classification::Excluded(Exclusion::Retention));
    }
}

fn witness_negative_cost_invalid() {
    let item = consume(
        CheckId::UnusedRoute53HealthCheck,
        unused_route53(9002, Some(7), Some(-1i128)),
    );
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        reveal(unused_route53);
        assert(item.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

/// Symbolic threshold invariant for the shared executable transformation.
fn witness_threshold_either_side_symbolic() {
    proof {
        reveal(threshold_classification_spec);
        assert(forall|cost: i128, threshold: i128| either_side(cost, threshold));
    }
}

fn witness_threshold_boundary() {
    proof {
        reveal(threshold_classification_spec);
        assert(threshold_classification(100, 100) == Classification::Priced {
            monthly_savings: 100,
        });
        assert(threshold_classification(99, 100) == Classification::BelowThreshold {
            monthly_cost_cents: 99,
        });
        assert(threshold_classification(50, 50) == Classification::Priced { monthly_savings: 50 });
        assert(threshold_classification(49, 50) == Classification::BelowThreshold {
            monthly_cost_cents: 49,
        });
        assert(threshold_classification(0, 0) == Classification::BelowThreshold {
            monthly_cost_cents: 0,
        });
        assert(threshold_classification(-5i128, -10i128) == Classification::BelowThreshold {
            monthly_cost_cents: -5i128,
        });
    }
}

fn main() {
}

} // verus!
