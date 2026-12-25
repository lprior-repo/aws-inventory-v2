use inventory_assessment::waste::wec201::{
    CheckId, Classification, Ec2Evidence, InstanceState, LOW_PEAK_GUIDANCE, NotAssessedReason,
    Protection, STOPPED_GUIDANCE, SubjectEvidence, Thresholds, classify, cleanup_guidance,
    run_slice,
};

const THRESHOLDS: Thresholds = Thresholds {
    savings_threshold: 100,
    peak_cpu_max_percent: 10,
    memory_headroom_max_percent: 60,
};

const fn empty(state: InstanceState) -> Ec2Evidence {
    Ec2Evidence {
        state,
        protection: Protection::Unprotected,
        attached_ebs_gib: None,
        attached_ebs_rate_per_gib_month: None,
        attached_eip_monthly: None,
        peak_cpu_percent: None,
        peak_memory_percent: None,
        observation_window_hours: None,
        current_instance_monthly: None,
        target_instance_monthly: None,
        stopped_duration_hours: None,
        attachment_inventory_complete: false,
    }
}

fn stopped_with_charges(gib: i128, rate: i128, eip: Option<i128>) -> Ec2Evidence {
    Ec2Evidence {
        attached_ebs_gib: Some(gib),
        attached_ebs_rate_per_gib_month: Some(rate),
        attached_eip_monthly: eip,
        stopped_duration_hours: Some(48),
        attachment_inventory_complete: true,
        ..empty(InstanceState::Stopped)
    }
}

fn low_peak(cpu: i128, mem: i128, current: i128, target: i128) -> Ec2Evidence {
    Ec2Evidence {
        peak_cpu_percent: Some(cpu),
        peak_memory_percent: Some(mem),
        observation_window_hours: Some(720),
        current_instance_monthly: Some(current),
        target_instance_monthly: Some(target),
        ..empty(InstanceState::Running)
    }
}

#[test]
fn stopped_instance_with_attached_charges_is_priced_with_guidance() {
    let ev = stopped_with_charges(100, 10, Some(5));
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &THRESHOLDS),
        Classification::Priced {
            monthly_savings: 1005
        }
    );
    assert_eq!(
        cleanup_guidance(CheckId::StoppedWithAttachedCharges, &ev),
        Some(STOPPED_GUIDANCE)
    );
}

#[test]
fn stopped_charge_exactly_at_threshold_is_priced() {
    let ev = stopped_with_charges(10, 10, None);
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &THRESHOLDS),
        Classification::Priced {
            monthly_savings: 100
        }
    );
}

#[test]
fn stopped_charge_below_threshold_is_not_guided() {
    let ev = stopped_with_charges(5, 10, None);
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &THRESHOLDS),
        Classification::BelowThreshold { delta: 50 }
    );
    assert_eq!(
        cleanup_guidance(CheckId::StoppedWithAttachedCharges, &ev),
        Some(STOPPED_GUIDANCE)
    );
    let items = run_slice(
        &[SubjectEvidence {
            subject_key: 1,
            evidence: ev,
        }],
        &THRESHOLDS,
    );
    assert!(items.iter().all(|i| i.guidance.is_none()));
}

#[test]
fn running_instance_is_not_eligible_for_the_stopped_check() {
    let ev = stopped_with_charges(100, 10, None);
    let running = Ec2Evidence {
        state: InstanceState::Running,
        ..ev
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &running, &THRESHOLDS),
        Classification::NotEligible
    );
}

#[test]
fn stopped_instance_missing_rate_is_not_assessed_not_zero() {
    let ev = Ec2Evidence {
        attached_ebs_gib: Some(100),
        stopped_duration_hours: Some(48),
        attachment_inventory_complete: true,
        ..empty(InstanceState::Stopped)
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &THRESHOLDS),
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
}

#[test]
fn stopped_complete_inventory_without_charges_is_not_matched() {
    let ev = Ec2Evidence {
        stopped_duration_hours: Some(48),
        attachment_inventory_complete: true,
        ..empty(InstanceState::Stopped)
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &THRESHOLDS),
        Classification::NotMatched
    );
}

#[test]
fn stopped_without_duration_is_not_assessed() {
    let ev = empty(InstanceState::Stopped);
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &THRESHOLDS),
        Classification::NotAssessed(NotAssessedReason::MissingStoppedDuration)
    );
}

#[test]
fn stopped_charge_overflow_is_not_assessed() {
    let ev = stopped_with_charges(i128::MAX, 2, None);
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &THRESHOLDS),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn low_peak_cpu_with_memory_headroom_is_priced_with_guidance() {
    let ev = low_peak(5, 40, 200, 100);
    assert_eq!(
        classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &THRESHOLDS),
        Classification::Priced {
            monthly_savings: 100
        }
    );
    assert_eq!(
        cleanup_guidance(CheckId::LowPeakCpuMemoryHeadroom, &ev),
        Some(LOW_PEAK_GUIDANCE)
    );
}

#[test]
fn low_peak_cpu_above_maximum_is_not_matched() {
    let ev = low_peak(11, 40, 200, 100);
    assert_eq!(
        classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &THRESHOLDS),
        Classification::NotMatched
    );
}

#[test]
fn low_peak_cpu_without_memory_headroom_is_not_matched() {
    let ev = low_peak(5, 61, 200, 100);
    assert_eq!(
        classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &THRESHOLDS),
        Classification::NotMatched
    );
}

#[test]
fn low_peak_cpu_window_boundary_is_exactly_720_hours() {
    let short = Ec2Evidence {
        observation_window_hours: Some(719),
        ..low_peak(5, 40, 200, 100)
    };
    assert_eq!(
        classify(CheckId::LowPeakCpuMemoryHeadroom, &short, &THRESHOLDS),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let short_items = run_slice(
        &[SubjectEvidence {
            subject_key: 11,
            evidence: short,
        }],
        &THRESHOLDS,
    );
    assert!(short_items
        .iter()
        .filter(|i| i.check == CheckId::LowPeakCpuMemoryHeadroom)
        .all(|i| i.guidance.is_none()));
    let exact = low_peak(5, 40, 200, 100);
    assert_eq!(
        classify(CheckId::LowPeakCpuMemoryHeadroom, &exact, &THRESHOLDS),
        Classification::Priced {
            monthly_savings: 100
        }
    );
    assert_eq!(
        cleanup_guidance(CheckId::LowPeakCpuMemoryHeadroom, &exact),
        Some(LOW_PEAK_GUIDANCE)
    );
}

#[test]
fn low_peak_cpu_missing_window_is_not_assessed() {
    let ev = Ec2Evidence {
        observation_window_hours: None,
        ..low_peak(5, 40, 200, 100)
    };
    assert_eq!(
        classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &THRESHOLDS),
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    );
}

#[test]
fn low_peak_cpu_missing_target_cost_is_not_assessed() {
    let ev = Ec2Evidence {
        target_instance_monthly: None,
        ..low_peak(5, 40, 200, 100)
    };
    assert_eq!(
        classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &THRESHOLDS),
        Classification::NotAssessed(NotAssessedReason::MissingTargetCost)
    );
}

#[test]
fn protected_instance_keeps_its_priced_result_but_blocks_guidance() {
    let ev = Ec2Evidence {
        protection: Protection::Protected,
        ..stopped_with_charges(100, 10, None)
    };
    let items = run_slice(
        &[SubjectEvidence {
            subject_key: 7,
            evidence: ev,
        }],
        &THRESHOLDS,
    );
    let stopped = items
        .iter()
        .find(|i| i.check == CheckId::StoppedWithAttachedCharges);
    assert!(matches!(
        stopped.map(|i| i.classification),
        Some(Classification::Priced { .. })
    ));
    assert!(stopped.is_some_and(|i| i.guidance.is_none()));
}

#[test]
fn slice_emits_one_item_per_subject_and_check_and_keeps_adverse_cases_separate() {
    let valid = SubjectEvidence {
        subject_key: 1,
        evidence: stopped_with_charges(100, 10, None),
    };
    let incomplete = SubjectEvidence {
        subject_key: 2,
        evidence: Ec2Evidence {
            attachment_inventory_complete: false,
            ..stopped_with_charges(100, 10, None)
        },
    };
    let duplicate = SubjectEvidence {
        subject_key: 1,
        evidence: stopped_with_charges(1, 1, None),
    };
    let items = run_slice(&[valid, incomplete, duplicate], &THRESHOLDS);
    assert_eq!(items.len(), 4);

    let first = items.iter().find(|i| i.subject_key == 1);
    assert_eq!(
        first.map(|i| (i.check, i.classification)),
        Some((
            CheckId::StoppedWithAttachedCharges,
            Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)
        ))
    );
    let not_assessed = items.iter().find(|i| i.subject_key == 2);
    assert!(not_assessed.is_some_and(|i| {
        i.check == CheckId::StoppedWithAttachedCharges
            && i.classification
                == Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
            && i.guidance.is_none()
    }));
}

#[test]
fn conflicting_duplicate_evidence_is_order_independent_in_public_slice() {
    let complete_empty = Ec2Evidence {
        stopped_duration_hours: Some(48),
        attachment_inventory_complete: true,
        ..empty(InstanceState::Stopped)
    };
    let attached = stopped_with_charges(100, 10, None);
    for pair in [[complete_empty, attached], [attached, complete_empty]] {
        let items = run_slice(
            &[
                SubjectEvidence {
                    subject_key: 3,
                    evidence: pair[0],
                },
                SubjectEvidence {
                    subject_key: 3,
                    evidence: pair[1],
                },
            ],
            &THRESHOLDS,
        );
        let stopped: Vec<_> = items
            .iter()
            .filter(|i| {
                i.subject_key == 3 && i.check == CheckId::StoppedWithAttachedCharges
            })
            .collect();
        assert_eq!(stopped.len(), 1);
        assert_eq!(
            stopped[0].classification,
            Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)
        );
        assert!(stopped[0].guidance.is_none());
    }
}

#[test]
fn check_ids_are_stable_strings() {
    assert_eq!(
        CheckId::StoppedWithAttachedCharges.as_str(),
        "wec201.stopped_with_attached_charges"
    );
    assert_eq!(
        CheckId::LowPeakCpuMemoryHeadroom.as_str(),
        "wec201.low_peak_cpu_memory_headroom"
    );
}
