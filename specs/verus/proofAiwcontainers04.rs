#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wcontainers04.rs"]
mod wcontainers04;

use vstd::prelude::*;
use wcontainers04::*;

verus! {

exec fn cluster_evidence(
    ended_days_ago: Option<i128>,
    hours: Option<i128>,
    protected: bool,
    retention: i128,
) -> (result: ContainerEvidence)
    ensures
        result.resource_kind == ResourceKind::EksCluster
            && result.standard_support_ended_days_ago == match ended_days_ago {
                Some(value) => ObservedI128::Present(value),
                None => ObservedI128::Missing,
            }
            && result.extended_support_hours == match hours {
                Some(value) => ObservedI128::Present(value),
                None => ObservedI128::Missing,
            }
            && result.observation_interval == ObservedInterval::Present(
                ObservationInterval { start_days_ago: 365, end_days_ago: 0, complete: true },
            ) && result.last_task_days_ago == ObservedI128::Missing
            && result.running_tasks == ObservedI128::Missing
            && result.dependency_scope_complete && result.deletion_protected == protected
            && result.retention_days == retention,
{
    ContainerEvidence {
        observation_interval: ObservedInterval::Present(
            ObservationInterval { start_days_ago: 365, end_days_ago: 0, complete: true },
        ),
        resource_kind: ResourceKind::EksCluster,
        account_id: *b"123456789012",
        subject_id: 1,
        standard_support_ended_days_ago: match ended_days_ago {
            Some(value) => ObservedI128::Present(value),
            None => ObservedI128::Missing,
        },
        extended_support_hours: match hours {
            Some(value) => ObservedI128::Present(value),
            None => ObservedI128::Missing,
        },
        last_task_days_ago: ObservedI128::Missing,
        running_tasks: ObservedI128::Missing,
        declared_standby_role: ObservedBool::Missing,
        dependency_scope_complete: true,
        deletion_protected: protected,
        retention_days: retention,
    }
}

exec fn profile_evidence(
    last_task_days_ago: Option<i128>,
    running_tasks: Option<i128>,
    dependency_scope_complete: bool,
    protected: bool,
    retention: i128,
) -> (result: ContainerEvidence)
    ensures
        result.resource_kind == ResourceKind::FargateProfile && result.observation_interval == ObservedInterval::Present(
            ObservationInterval { start_days_ago: 365, end_days_ago: 0, complete: true },
        ) && result.standard_support_ended_days_ago == ObservedI128::Missing
            && result.extended_support_hours == ObservedI128::Missing
            && result.last_task_days_ago == match last_task_days_ago {
                Some(value) => ObservedI128::Present(value),
                None => ObservedI128::Missing,
            }
            && result.running_tasks == match running_tasks {
                Some(value) => ObservedI128::Present(value),
                None => ObservedI128::Missing,
            }
            && result.declared_standby_role == ObservedBool::Present(false)
            && result.dependency_scope_complete == dependency_scope_complete
            && result.deletion_protected == protected && result.retention_days == retention,
{
    ContainerEvidence {
        observation_interval: ObservedInterval::Present(
            ObservationInterval { start_days_ago: 365, end_days_ago: 0, complete: true },
        ),
        resource_kind: ResourceKind::FargateProfile,
        account_id: *b"123456789012",
        subject_id: 2,
        standard_support_ended_days_ago: ObservedI128::Missing,
        extended_support_hours: ObservedI128::Missing,
        last_task_days_ago: match last_task_days_ago {
            Some(value) => ObservedI128::Present(value),
            None => ObservedI128::Missing,
        },
        running_tasks: match running_tasks {
            Some(value) => ObservedI128::Present(value),
            None => ObservedI128::Missing,
        },
        declared_standby_role: ObservedBool::Present(false),
        dependency_scope_complete,
        deletion_protected: protected,
        retention_days: retention,
    }
}

exec fn witness_cluster_priced() {
    proof {
        reveal(classify_spec);
        reveal(protection_spec);
        reveal(priced_spec);
    }
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(200), false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000) },
    );
    assert(result == Classification::Priced { monthly_savings_usd_scaled: 1_000_000_000_000 });
}

exec fn witness_missing_profile_interval_blocks_cleanup_then_recovers() {
    proof {
        reveal(observation_interval_valid_spec);
        reveal(classify_spec);
        reveal(idle_spec);
    }
    let mut evidence = profile_evidence(Some(200), Some(0), false, false, 0);
    evidence.observation_interval = ObservedInterval::Missing;
    let policy = ContainerPolicy {
        extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
        idle_lookback_days: 30,
    };
    let rates = ContainerRates { extended_support_premium_usd_scaled_per_hour: None };
    let missing_interval = classify(CheckId::IdleFargateProfile, evidence, policy, rates);
    assert(missing_interval == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let valid = profile_evidence(Some(200), Some(0), true, false, 0);
    let recovered = classify(CheckId::IdleFargateProfile, valid, policy, rates);
    assert(recovered == Classification::HygieneOnly);
}

exec fn witness_profile_hygiene_only() {
    proof {
        reveal(idle_spec);
        reveal(profile_final_spec);
        reveal(protection_spec);
        reveal(idle_kernel_spec);
        reveal(idle_standby_spec);
    }
    let result = classify(
        CheckId::IdleFargateProfile,
        profile_evidence(Some(200), Some(0), true, false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: None },
    );
    assert(result == Classification::HygieneOnly);
}

exec fn witness_fractional_hourly_quote_priced() {
    proof {
        reveal(classify_spec);
        reveal(protection_spec);
        reveal(priced_spec);
    }
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(200), false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(USD_SCALE_VERUS / 2) },
    );
    assert(result == Classification::Priced { monthly_savings_usd_scaled: 1_000_000_000_000 });
}

exec fn witness_missing_rate_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(protection_spec);
        reveal(priced_spec);
    }
    let rates = ContainerRates { extended_support_premium_usd_scaled_per_hour: None };
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(200), false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        rates,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn witness_missing_interval_not_assessed_then_recovers() {
    proof {
        reveal(observation_interval_valid_spec);
        reveal(classify_spec);
        reveal(priced_spec);
    }
    let mut evidence = cluster_evidence(Some(45), Some(200), false, 0);
    evidence.observation_interval = ObservedInterval::Missing;
    let policy = ContainerPolicy {
        extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
        idle_lookback_days: 30,
    };
    let rates = ContainerRates {
        extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000),
    };
    let missing_interval = classify(CheckId::ExtendedSupportPremium, evidence, policy, rates);
    assert(missing_interval == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let valid = cluster_evidence(Some(45), Some(200), false, 0);
    let recovered = classify(CheckId::ExtendedSupportPremium, valid, policy, rates);
    assert(recovered == Classification::Priced { monthly_savings_usd_scaled: 1_000_000_000_000 });
}

exec fn witness_missing_quantity_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(protection_spec);
        reveal(priced_spec);
    }
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), None, false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000) },
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
}

exec fn witness_wrong_kind_not_eligible() {
    proof {
        reveal(classify_spec);
    }
    let result = classify(
        CheckId::ExtendedSupportPremium,
        profile_evidence(Some(200), Some(0), false, false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000) },
    );
    assert(result == Classification::NotEligible);
}

exec fn witness_profile_scope_missing_then_recovered() {
    proof {
        reveal(idle_spec);
        reveal(profile_final_spec);
        reveal(protection_spec);
    }
    let missing = profile_evidence(Some(200), Some(0), false, false, 0);
    let recovered = profile_evidence(Some(200), Some(0), true, false, 0);
    let policy = ContainerPolicy {
        extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
        idle_lookback_days: 30,
    };
    let rates = ContainerRates { extended_support_premium_usd_scaled_per_hour: None };
    let missing_result = classify(CheckId::IdleFargateProfile, missing, policy, rates);
    let recovered_result = classify(CheckId::IdleFargateProfile, recovered, policy, rates);
    assert(missing_result == Classification::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
    assert(recovered_result == Classification::HygieneOnly);
}

exec fn witness_active_profile_not_eligible() {
    proof {
        reveal(idle_spec);
    }
    let result = classify(
        CheckId::IdleFargateProfile,
        profile_evidence(Some(200), Some(1), false, false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: None },
    );
    assert(result == Classification::NotEligible);
}

exec fn witness_profile_hygiene_needs_no_billing_inputs() {
    proof {
        reveal(idle_spec);
        reveal(profile_final_spec);
        reveal(protection_spec);
    }
    let result = classify(
        CheckId::IdleFargateProfile,
        profile_evidence(Some(200), Some(0), true, false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: None },
    );
    assert(result == Classification::HygieneOnly);
}

exec fn witness_threshold_boundary() {
    let at_threshold = threshold_classification(1_000_000_000_000i128, 1_000_000_000_000i128);
    let below_threshold = threshold_classification(995_000_000_000i128, 1_000_000_000_000i128);
    let above_threshold = threshold_classification(1_005_000_000_000i128, 1_000_000_000_000i128);
    assert(at_threshold == Classification::Priced {
        monthly_savings_usd_scaled: 1_000_000_000_000,
    });
    assert(below_threshold == Classification::BelowThreshold {
        monthly_cost_usd_scaled: 995_000_000_000,
    });
    assert(above_threshold == Classification::Priced {
        monthly_savings_usd_scaled: 1_005_000_000_000,
    });
}

exec fn witness_low_cost_uses_below_threshold_outcome() {
    proof {
        reveal(classify_spec);
        reveal(protection_spec);
        reveal(priced_spec);
    }
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(198), false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000) },
    );
    assert(result == Classification::BelowThreshold { monthly_cost_usd_scaled: 990_000_000_000 });
}

exec fn witness_threshold_either_side_symbolic(cost: i128, threshold: i128) {
    let result = threshold_classification(cost, threshold);
    assert(match result {
        Classification::Priced { monthly_savings_usd_scaled } => monthly_savings_usd_scaled == cost
            && cost > 0 && cost >= threshold,
        Classification::BelowThreshold { monthly_cost_usd_scaled: c } => c == cost && (cost <= 0
            || cost < threshold),
        _ => false,
    });
}

exec fn witness_protection_blocks_pricing() {
    proof {
        reveal(classify_spec);
        reveal(idle_spec);
        reveal(profile_final_spec);
        reveal(protection_spec);
    }
    let cluster = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(200), true, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000) },
    );
    let profile = classify(
        CheckId::IdleFargateProfile,
        profile_evidence(Some(200), Some(0), true, false, 7),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000) },
    );
    assert(cluster == Classification::NotAssessed(NotAssessedReason::CleanupBlocked));
    assert(profile == Classification::NotAssessed(NotAssessedReason::CleanupBlocked));
}

exec fn witness_inside_standard_support_not_eligible() {
    proof {
        reveal(classify_spec);
    }
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(0), Some(100), false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000) },
    );
    assert(result == Classification::NotEligible);
}

exec fn witness_future_support_not_eligible_before_quantity_validation() {
    proof {
        reveal(classify_spec);
        reveal(protection_spec);
        reveal(priced_spec);
    }
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(-3i128), Some(200i128), false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000) },
    );
    assert(result == Classification::NotEligible);
    let expired_with_invalid_quantity = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(-1i128), false, 0),
        ContainerPolicy {
            extended_support_flag_threshold_usd_scaled: 1_000_000_000_000,
            idle_lookback_days: 30,
        },
        ContainerRates { extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000) },
    );
    assert(expired_with_invalid_quantity == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
}

exec fn witness_non_positive_threshold_no_claim() {
    let result = threshold_classification(0i128, -10i128);
    assert(result == Classification::BelowThreshold { monthly_cost_usd_scaled: 0 });
    let negative_cost = threshold_classification(-5i128, -10i128);
    assert(negative_cost == Classification::BelowThreshold { monthly_cost_usd_scaled: -5i128 });
}

exec fn main() {
}

}
