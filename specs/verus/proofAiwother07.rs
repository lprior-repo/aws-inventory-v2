#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wother07.rs"]
mod wother07;

use vstd::prelude::verus_spec;
use vstd::prelude::*;
use wother07::*;

verus! {

fn idle_memorydb(subject: i128, days: Option<i128>, cost: Option<i128>) -> (result: OtherEvidence)
    ensures
        result.subject_id == subject,
        result.region_id == 1i128,
        result.kind == ResourceKind::MemoryDbCluster,
        result.observed_signal == Some(0i128),
        result.lookback_days == days,
        result.dependency_scope == Some(DependencyStatus::Complete),
        result.monthly_cost_cents == cost,
        result.exclusion == None,
{
    OtherEvidence {
        subject_id: subject,
        region_id: 1i128,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: Some(0i128),
        lookback_days: days,
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: cost,
        exclusion: None,
    }
}

fn unused_route53(subject: i128, days: Option<i128>, cost: Option<i128>) -> (result: OtherEvidence)
    ensures
        result.subject_id == subject,
        result.region_id == 1i128,
        result.kind == ResourceKind::Route53HealthCheck,
        result.observed_signal == Some(0i128),
        result.lookback_days == days,
        result.dependency_scope == Some(DependencyStatus::Complete),
        result.monthly_cost_cents == cost,
        result.exclusion == None,
{
    OtherEvidence {
        subject_id: subject,
        region_id: 1i128,
        kind: ResourceKind::Route53HealthCheck,
        observed_signal: Some(0i128),
        lookback_days: days,
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: cost,
        exclusion: None,
    }
}

fn witness_memorydb_missing_price_evidence() {
    let expected_check = CheckId::IdleMemoryDbCluster;
    let expected_evidence = idle_memorydb(7001i128, Some(14i128), Some(4000i128));
    let result = consume(expected_check, expected_evidence);
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.subject_id == 7001i128);
    assert(result.region_id == 1i128);
    assert(result.check_id@ == "wother07.idle_memorydb_cluster"@);
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingPriceEvidence,
    ));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(check_id_spec);
        assert(result.check_id@ == check_id_spec(CheckId::IdleMemoryDbCluster)@);
        assert(result.subject_id == 7001i128);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

fn witness_memorydb_priced() {
    let expected_check = CheckId::IdleMemoryDbCluster;
    let expected_evidence = idle_memorydb(7001i128, Some(14i128), Some(4000i128));
    let result = consume(expected_check, expected_evidence);
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.subject_id == 7001i128);
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingPriceEvidence,
    ));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        reveal(check_id_spec);
        assert(result.check_id@ == check_id_spec(CheckId::IdleMemoryDbCluster)@);
        assert(result.subject_id == 7001i128);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

fn witness_route53_missing_price_evidence() {
    let expected_check = CheckId::UnusedRoute53HealthCheck;
    let expected_evidence = unused_route53(9002i128, Some(7i128), Some(50i128));
    let result = consume(expected_check, expected_evidence);
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.subject_id == 9002i128);
    assert(result.region_id == 1i128);
    assert(result.check_id@ == "wother07.unused_route53_health_check"@);
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingPriceEvidence,
    ));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(route53_policy);
        reveal(check_id_spec);
        assert(result.check_id@ == check_id_spec(CheckId::UnusedRoute53HealthCheck)@);
        assert(result.subject_id == 9002i128);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

fn witness_route53_priced() {
    let result = consume(
        CheckId::UnusedRoute53HealthCheck,
        unused_route53(9002i128, Some(7i128), Some(50i128)),
    );
    assert(result.subject_id == 9002i128);
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.region_id == 1i128);
    assert(result.check_id@ == "wother07.unused_route53_health_check"@);
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingPriceEvidence,
    ));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        reveal(check_id_spec);
        assert(result.check_id@ == check_id_spec(CheckId::UnusedRoute53HealthCheck)@);
        assert(result.subject_id == 9002i128);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

fn witness_missing_dependency_scope() {
    let ev = OtherEvidence {
        subject_id: 7001i128,
        region_id: 1i128,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: Some(0i128),
        lookback_days: Some(14i128),
        dependency_scope: None,
        monthly_cost_cents: Some(4000i128),
        exclusion: None,
    };
    let result = consume(CheckId::IdleMemoryDbCluster, ev);
    assert(result.subject_id == 7001i128);
    assert(result.region_id == 1i128);
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::MissingDependencyScope,
        ));
    }
}

fn witness_partial_dependency_scope() {
    let ev = OtherEvidence {
        subject_id: 9002i128,
        region_id: 1i128,
        kind: ResourceKind::Route53HealthCheck,
        observed_signal: Some(0i128),
        lookback_days: Some(7i128),
        dependency_scope: Some(DependencyStatus::Partial),
        monthly_cost_cents: Some(50i128),
        exclusion: None,
    };
    let result = consume(CheckId::UnusedRoute53HealthCheck, ev);
    assert(result.subject_id == 9002i128);
    assert(result.region_id == 1i128);
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::PartialDependencyScope,
    ));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::PartialDependencyScope,
        ));
    }
}

fn witness_missing_cost_not_assessed() {
    let result = consume(CheckId::IdleMemoryDbCluster, idle_memorydb(7001i128, Some(14i128), None));
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.subject_id == 7001i128);
    assert(result.region_id == 1i128);
    assert(result.check_id@ == "wother07.idle_memorydb_cluster"@);
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingPriceEvidence,
    ));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

fn witness_known_cost_below_threshold() {
    let result = consume(
        CheckId::IdleMemoryDbCluster,
        idle_memorydb(7001i128, Some(14i128), Some(99i128)),
    );
    assert(result.subject_id == 7001i128);
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingPriceEvidence,
    ));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

fn witness_missing_signal_not_assessed() {
    let ev = OtherEvidence {
        subject_id: 7001i128,
        region_id: 1i128,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: None,
        lookback_days: Some(14i128),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: Some(4000i128),
        exclusion: None,
    };
    let result = consume(CheckId::IdleMemoryDbCluster, ev);
    assert(result.subject_id == 7001i128);
    assert(result.region_id == 1i128);
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.classification == Classification::NotAssessed(NotAssessedReason::MissingSignal));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::MissingSignal,
        ));
    }
}

fn witness_short_lookback_not_assessed() {
    let short = consume(
        CheckId::IdleMemoryDbCluster,
        idle_memorydb(7001i128, Some(13i128), Some(4000i128)),
    );
    assert(short.subject_id == 7001i128);
    assert(short.classification == Classification::NotAssessed(
        NotAssessedReason::ShortObservationWindow,
    ));
    assert(short.monthly_savings_cents_spec() == 0);
    let negative = consume(
        CheckId::IdleMemoryDbCluster,
        idle_memorydb(7001i128, Some(i128::MIN), Some(4000i128)),
    );
    assert(negative.subject_id == 7001i128);
    assert(negative.classification == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
    assert(negative.monthly_savings_cents_spec() == 0);
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(short.classification == Classification::NotAssessed(
            NotAssessedReason::ShortObservationWindow,
        ));
        assert(negative.classification == Classification::NotAssessed(
            NotAssessedReason::InvalidQuantity,
        ));
    }
}

fn witness_active_subject_not_idle() {
    let ev = OtherEvidence {
        subject_id: 7001i128,
        region_id: 1i128,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: Some(3i128),
        lookback_days: Some(14i128),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: Some(4000i128),
        exclusion: None,
    };
    let result = consume(CheckId::IdleMemoryDbCluster, ev);
    assert(result.subject_id == 7001i128);
    assert(result.classification == Classification::NotIdle { observed_signal: 3i128 });
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::NotIdle { observed_signal: 3i128 });
    }
}

fn witness_wrong_kind_not_eligible() {
    let result = consume(
        CheckId::UnusedRoute53HealthCheck,
        idle_memorydb(7001i128, Some(14i128), Some(4000i128)),
    );
    assert(result.subject_id == 7001i128);
    assert(result.classification == Classification::NotEligible);
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::NotEligible);
    }
}

fn witness_protection_excluded() {
    let ev = OtherEvidence {
        subject_id: 9002i128,
        region_id: 1i128,
        kind: ResourceKind::Route53HealthCheck,
        observed_signal: Some(0i128),
        lookback_days: Some(7i128),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: Some(50i128),
        exclusion: Some(Exclusion::Protection),
    };
    let result = consume(CheckId::UnusedRoute53HealthCheck, ev);
    assert(result.subject_id == 9002i128);
    assert(result.classification == Classification::Excluded(Exclusion::Protection));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::Excluded(Exclusion::Protection));
    }
}

fn witness_retention_excluded() {
    let ev = OtherEvidence {
        subject_id: 7001i128,
        region_id: 1i128,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: Some(0i128),
        lookback_days: Some(14i128),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: Some(4000i128),
        exclusion: Some(Exclusion::Retention),
    };
    let result = consume(CheckId::IdleMemoryDbCluster, ev);
    assert(result.subject_id == 7001i128);
    assert(result.classification == Classification::Excluded(Exclusion::Retention));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::Excluded(Exclusion::Retention));
    }
}

fn witness_negative_cost_invalid() {
    let expected_check = CheckId::UnusedRoute53HealthCheck;
    let expected_evidence = unused_route53(9002i128, Some(7i128), Some(i128::MIN));
    let result = consume(expected_check, expected_evidence);
    assert(result.subject_id == 9002i128);
    assert(result.monthly_savings_cents_spec() == 0);
    assert(result.classification == Classification::NotAssessed(
        NotAssessedReason::MissingPriceEvidence,
    ));
    proof {
        reveal(classify_spec);
        reveal(kind_of);
        reveal(threshold_classification_spec);
        reveal(policy_for);
        reveal(memorydb_policy);
        reveal(route53_policy);
        assert(result.classification == Classification::NotAssessed(
            NotAssessedReason::MissingPriceEvidence,
        ));
    }
}

fn witness_threshold_either_side_symbolic() {
    proof {
        reveal(threshold_classification_spec);
        assert(forall|cost: i128, threshold: i128| either_side(cost, threshold));
    }
}

fn witness_threshold_boundary() {
    let memorydb_exact = threshold_classification(100i128, 100i128);
    let memorydb_below = threshold_classification(99i128, 100i128);
    let route53_exact = threshold_classification(50i128, 50i128);
    let route53_below = threshold_classification(49i128, 50i128);
    let nonpositive = threshold_classification(0i128, 0i128);
    let negative = threshold_classification(-5i128, -10i128);
    proof {
        reveal(threshold_classification_spec);
        assert(memorydb_exact == Classification::Priced { monthly_savings: 100i128 });
        assert(memorydb_below == Classification::BelowThreshold { monthly_cost_cents: 99i128 });
        assert(route53_exact == Classification::Priced { monthly_savings: 50i128 });
        assert(route53_below == Classification::BelowThreshold { monthly_cost_cents: 49i128 });
        assert(nonpositive == Classification::BelowThreshold { monthly_cost_cents: 0i128 });
        assert(negative == Classification::BelowThreshold { monthly_cost_cents: -5i128 });
    }
}

fn main() {
}

}
