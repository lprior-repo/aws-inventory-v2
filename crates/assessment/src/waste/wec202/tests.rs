use super::{
    CheckId, Classification, Exclusion, InstanceEvidence, InstanceKind, NotAssessedReason,
    ObservationEvidence, Wec202Config, classify, threshold_classification,
};

fn cfg() -> Wec202Config {
    Wec202Config::default()
}

pub(super) fn obs(lookback: Option<i128>) -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: lookback,
        required_min_days: 14,
    }
}

pub(super) fn mem_inst(
    gib: i128,
    peak: Option<i128>,
    cost: i128,
    target: i128,
) -> InstanceEvidence {
    InstanceEvidence {
        kind: InstanceKind::MemoryOptimized,
        provisioned_memory_gib: gib,
        observed_peak_memory_gib: peak,
        accelerator_count: 0,
        observed_peak_accelerator_pct: None,
        observation: obs(Some(30)),
        monthly_cost_cents: Some(cost),
        target_monthly_cost_cents: Some(target),
        #[cfg(not(inventory_verus))]
        resource_identity_digest: None,
        instance_type_digest: None,
        exclusion: None,
    }
}

fn accel_inst(count: i128, pct: Option<i128>, cost: i128, target: i128) -> InstanceEvidence {
    InstanceEvidence {
        kind: InstanceKind::AcceleratedComputing,
        provisioned_memory_gib: 96,
        observed_peak_memory_gib: None,
        accelerator_count: count,
        observed_peak_accelerator_pct: pct,
        observation: obs(Some(30)),
        monthly_cost_cents: Some(cost),
        target_monthly_cost_cents: Some(target),
        #[cfg(not(inventory_verus))]
        resource_identity_digest: None,
        instance_type_digest: None,
        exclusion: None,
    }
}

#[test]
fn oversized_memory_priced_when_delta_meets_threshold() {
    let c = classify(
        CheckId::OversizedMemory,
        mem_inst(256, Some(32), 50000, 25000),
        cfg(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 25000
        }
    );
}

#[test]
fn oversized_memory_exact_threshold_flags() {
    let c = classify(
        CheckId::OversizedMemory,
        mem_inst(50, Some(12), 11000, 10000),
        cfg(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
}

#[test]
fn oversized_memory_one_below_threshold_does_not_flag() {
    let c = classify(
        CheckId::OversizedMemory,
        mem_inst(50, Some(12), 10999, 10000),
        cfg(),
    );
    assert_eq!(c, Classification::BelowThreshold { delta: 999 });
}

#[test]
fn oversized_memory_signal_gate_failure_is_below_threshold() {
    let c = classify(
        CheckId::OversizedMemory,
        mem_inst(256, Some(200), 50000, 25000),
        cfg(),
    );
    assert_eq!(c, Classification::BelowThreshold { delta: 25000 });
}

#[test]
fn oversized_memory_peak_at_ceiling_boundary_flags() {
    let c = classify(
        CheckId::OversizedMemory,
        mem_inst(256, Some(64), 50000, 25000),
        cfg(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 25000
        }
    );
}

#[test]
fn oversized_memory_zero_delta_below_positive_threshold() {
    let c = classify(
        CheckId::OversizedMemory,
        mem_inst(256, Some(32), 30000, 30000),
        cfg(),
    );
    assert_eq!(c, Classification::BelowThreshold { delta: 0 });
}

#[test]
fn underused_accelerator_priced_when_signal_and_delta_ok() {
    let c = classify(
        CheckId::UnderusedAccelerator,
        accel_inst(4, Some(5), 60000, 40000),
        cfg(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 20000
        }
    );
}

#[test]
fn underused_accelerator_peak_above_ceiling_is_below_threshold() {
    let c = classify(
        CheckId::UnderusedAccelerator,
        accel_inst(4, Some(11), 60000, 40000),
        cfg(),
    );
    assert_eq!(c, Classification::BelowThreshold { delta: 20000 });
}

#[test]
fn underused_accelerator_zero_count_not_eligible() {
    let c = classify(
        CheckId::UnderusedAccelerator,
        accel_inst(0, Some(5), 60000, 40000),
        cfg(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn underused_accelerator_exact_threshold_flags() {
    let c = classify(
        CheckId::UnderusedAccelerator,
        accel_inst(2, Some(10), 41000, 40000),
        cfg(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
}

#[test]
fn memory_instance_is_not_eligible_for_accelerator_check() {
    let c = classify(
        CheckId::UnderusedAccelerator,
        mem_inst(256, Some(32), 50000, 25000),
        cfg(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn accelerator_instance_is_not_eligible_for_memory_check() {
    let c = classify(
        CheckId::OversizedMemory,
        accel_inst(4, Some(5), 60000, 40000),
        cfg(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn compute_optimized_is_not_eligible_for_memory_check() {
    let inst = InstanceEvidence {
        kind: InstanceKind::ComputeOptimized,
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotEligible
    );
}

#[test]
fn general_purpose_is_eligible_for_memory_check() {
    let inst = InstanceEvidence {
        kind: InstanceKind::GeneralPurpose,
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::Priced {
            monthly_savings: 25000
        }
    );
}

#[test]
fn missing_observation_is_not_assessed() {
    let inst = InstanceEvidence {
        observed_peak_memory_gib: None,
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn missing_accelerator_signal_is_not_assessed() {
    let inst = InstanceEvidence {
        observed_peak_accelerator_pct: None,
        ..accel_inst(4, Some(5), 60000, 40000)
    };
    assert_eq!(
        classify(CheckId::UnderusedAccelerator, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn missing_lookback_window_is_not_assessed() {
    let inst = InstanceEvidence {
        observation: obs(None),
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn short_lookback_is_not_assessed() {
    let inst = InstanceEvidence {
        observation: obs(Some(3)),
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
    );
}

#[test]
fn caller_cannot_lower_the_trusted_minimum_observation_window() {
    let too_short = InstanceEvidence {
        observation: ObservationEvidence {
            lookback_days: Some(13),
            required_min_days: 0,
        },
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, too_short, cfg()),
        Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
    );

    let minimum_sufficient = InstanceEvidence {
        observation: ObservationEvidence {
            lookback_days: Some(14),
            required_min_days: 0,
        },
        ..too_short
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, minimum_sufficient, cfg()),
        Classification::Priced {
            monthly_savings: 25000,
        }
    );
}

#[test]
fn missing_source_cost_is_not_assessed() {
    let inst = InstanceEvidence {
        monthly_cost_cents: None,
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::MissingSourceCost)
    );
}

#[test]
fn missing_target_cost_is_not_assessed() {
    let inst = InstanceEvidence {
        target_monthly_cost_cents: None,
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::MissingTargetCost)
    );
}

#[test]
fn negative_quantity_is_not_assessed() {
    let inst = InstanceEvidence {
        provisioned_memory_gib: -5,
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn peak_above_provisioned_is_invalid_quantity() {
    let inst = mem_inst(100, Some(150), 50000, 25000);
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn accelerator_pct_out_of_range_is_invalid_quantity() {
    let inst = accel_inst(4, Some(101), 60000, 40000);
    assert_eq!(
        classify(CheckId::UnderusedAccelerator, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_cost_is_invalid_cost_not_savings() {
    let inst = mem_inst(256, Some(32), -50000, 25000);
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::InvalidCost)
    );
    let next_inst = mem_inst(256, Some(32), 50000, -25000);
    assert_eq!(
        classify(CheckId::OversizedMemory, next_inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::InvalidCost)
    );
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    let inst = mem_inst(i128::MAX / 100 + 1, Some(0), 50000, 25000);
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    let next_inst = mem_inst(100, Some(i128::MAX), 50000, 25000);
    assert_eq!(
        classify(CheckId::OversizedMemory, next_inst, cfg()),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn invalid_config_pct_is_not_assessed() {
    let bad = Wec202Config {
        memory_max_peak_pct: 150,
        ..cfg()
    };
    assert_eq!(
        classify(
            CheckId::OversizedMemory,
            mem_inst(256, Some(32), 50000, 25000),
            bad
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidConfig)
    );
}

#[test]
fn protection_exclusion_blocks_savings() {
    let inst = InstanceEvidence {
        exclusion: Some(Exclusion::Protection),
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::Excluded(Exclusion::Protection)
    );
}

#[test]
fn retention_exclusion_blocks_savings_for_accelerator_check() {
    let inst = InstanceEvidence {
        exclusion: Some(Exclusion::Retention),
        ..accel_inst(4, Some(5), 60000, 40000)
    };
    assert_eq!(
        classify(CheckId::UnderusedAccelerator, inst, cfg()),
        Classification::Excluded(Exclusion::Retention)
    );
}

#[test]
fn exclusion_beats_not_assessed_evidence() {
    let inst = InstanceEvidence {
        exclusion: Some(Exclusion::Protection),
        observed_peak_memory_gib: None,
        ..mem_inst(256, Some(32), 50000, 25000)
    };
    assert_eq!(
        classify(CheckId::OversizedMemory, inst, cfg()),
        Classification::Excluded(Exclusion::Protection)
    );
}

#[test]
fn each_check_is_independent_and_single() {
    let inst = mem_inst(256, Some(32), 50000, 25000);
    let mem = classify(CheckId::OversizedMemory, inst, cfg());
    let accel = classify(CheckId::UnderusedAccelerator, inst, cfg());
    assert_eq!(
        mem,
        Classification::Priced {
            monthly_savings: 25000
        }
    );
    assert_eq!(accel, Classification::NotEligible);

    let next_inst = accel_inst(4, Some(5), 60000, 40000);
    let next_accel = classify(CheckId::UnderusedAccelerator, next_inst, cfg());
    let next_mem = classify(CheckId::OversizedMemory, next_inst, cfg());
    assert_eq!(
        next_accel,
        Classification::Priced {
            monthly_savings: 20000
        }
    );
    assert_eq!(next_mem, Classification::NotEligible);
}

#[test]
fn non_positive_threshold_never_prices_zero_or_loss() {
    let same = Wec202Config {
        savings_threshold_cents: 0,
        ..cfg()
    };
    assert_eq!(
        classify(
            CheckId::OversizedMemory,
            mem_inst(256, Some(32), 30000, 30000),
            same
        ),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced { monthly_savings: 1 }
    );
    assert_eq!(
        threshold_classification(-5, -10),
        Classification::BelowThreshold { delta: -5 }
    );
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(CheckId::OversizedMemory.as_str(), "wec202.oversized_memory");
    assert_eq!(
        CheckId::UnderusedAccelerator.as_str(),
        "wec202.underused_accelerator"
    );
}
