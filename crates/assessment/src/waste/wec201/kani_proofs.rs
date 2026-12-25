use super::{
    CheckId, Classification, Ec2Evidence, InstanceState, NotAssessedReason, Protection,
    SubjectEvidence, Thresholds, classify, cleanup_guidance, run_slice, stopped_charge_delta,
    threshold_classification,
};

#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let delta: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(delta >= i128::MIN / 2 && delta <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(delta, threshold);
    match c {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings == delta);
            assert!(delta > 0);
            assert!(delta >= threshold);
        }
        Classification::BelowThreshold { delta: d } => {
            assert!(d == delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => unreachable!(),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn stopped_boundary_flags_at_and_just_below_threshold() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 1000);
    let rates = Thresholds {
        savings_threshold: 10,
        peak_cpu_max_percent: 10,
        memory_headroom_max_percent: 60,
    };
    let ev = Ec2Evidence {
        state: InstanceState::Stopped,
        protection: Protection::Unprotected,
        attached_ebs_gib: Some(gib),
        attached_ebs_rate_per_gib_month: Some(1),
        attached_eip_monthly: None,
        stopped_duration_hours: Some(48),
        attachment_inventory_complete: true,
        peak_cpu_percent: None,
        peak_memory_percent: None,
        observation_window_hours: None,
        current_instance_monthly: None,
        target_instance_monthly: None,
    };
    let delta = stopped_charge_delta(&ev).unwrap_or(0);
    assert_eq!(delta, gib);
    let at = classify(
        CheckId::StoppedWithAttachedCharges,
        &ev,
        &Thresholds {
            savings_threshold: gib,
            ..rates
        },
    );
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: gib
        }
    );
    let below = classify(
        CheckId::StoppedWithAttachedCharges,
        &ev,
        &Thresholds {
            savings_threshold: gib + 1,
            ..rates
        },
    );
    assert_eq!(below, Classification::BelowThreshold { delta: gib });
}

#[kani::proof]
#[kani::unwind(8)]
fn low_peak_gate_is_exact_either_side() {
    let cpu: i128 = kani::any();
    kani::assume(cpu >= 0 && cpu <= 100);
    let mem: i128 = kani::any();
    kani::assume(mem >= 0 && mem <= 100);
    let ceiling: i128 = kani::any();
    kani::assume(ceiling >= 0 && ceiling <= 100);
    let t = Thresholds {
        savings_threshold: 0,
        peak_cpu_max_percent: ceiling,
        memory_headroom_max_percent: 100,
    };
    let ev = Ec2Evidence {
        state: InstanceState::Running,
        protection: Protection::Unprotected,
        attached_ebs_gib: None,
        attached_ebs_rate_per_gib_month: None,
        attached_eip_monthly: None,
        stopped_duration_hours: None,
        attachment_inventory_complete: false,
        peak_cpu_percent: Some(cpu),
        peak_memory_percent: Some(mem),
        observation_window_hours: Some(720),
        current_instance_monthly: Some(500),
        target_instance_monthly: Some(100),
    };
    let c = classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &t);
    if cpu > ceiling {
        assert_eq!(c, Classification::NotMatched);
    } else {
        assert_ne!(c, Classification::NotMatched);
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_yields_one_item_per_subject_and_id() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 10000);
    let subject = SubjectEvidence {
        subject_key: 42,
        evidence: Ec2Evidence {
            state: InstanceState::Stopped,
            protection: Protection::Unprotected,
            attached_ebs_gib: Some(gib),
            attached_ebs_rate_per_gib_month: Some(2),
            attached_eip_monthly: None,
            stopped_duration_hours: Some(48),
            attachment_inventory_complete: true,
            peak_cpu_percent: None,
            peak_memory_percent: None,
            observation_window_hours: None,
            current_instance_monthly: None,
            target_instance_monthly: None,
        },
    };
    let t = Thresholds::default_fixture();
    let once = run_slice(&[subject], &t);
    let twice = run_slice(&[subject, subject], &t);
    assert_eq!(twice.len(), once.len());
    assert_eq!(twice, once);
    let stopped_items = twice
        .iter()
        .filter(|i| i.check == CheckId::StoppedWithAttachedCharges)
        .count();
    let cpu_items = twice
        .iter()
        .filter(|i| i.check == CheckId::LowPeakCpuMemoryHeadroom)
        .count();
    assert_eq!(stopped_items, 1);
    assert_eq!(cpu_items, 1);
    assert_eq!(twice.len(), 2);
}

#[kani::proof]
#[kani::unwind(8)]
fn missing_required_field_is_not_assessed() {
    let t = Thresholds::default_fixture();
    let stopped = Ec2Evidence {
        state: InstanceState::Stopped,
        protection: Protection::Unprotected,
        attached_ebs_gib: None,
        attached_ebs_rate_per_gib_month: None,
        attached_eip_monthly: None,
        peak_cpu_percent: None,
        peak_memory_percent: None,
        observation_window_hours: None,
        current_instance_monthly: None,
        target_instance_monthly: None,
        stopped_duration_hours: Some(48),
        attachment_inventory_complete: true,
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &stopped, &t),
        Classification::NotMatched
    );
    let running = Ec2Evidence {
        state: InstanceState::Running,
        protection: Protection::Unprotected,
        attached_ebs_gib: None,
        attached_ebs_rate_per_gib_month: None,
        attached_eip_monthly: None,
        stopped_duration_hours: None,
        attachment_inventory_complete: false,
        peak_cpu_percent: Some(5),
        peak_memory_percent: Some(40),
        observation_window_hours: None,
        current_instance_monthly: Some(1000),
        target_instance_monthly: Some(600),
    };
    assert_eq!(
        classify(CheckId::LowPeakCpuMemoryHeadroom, &running, &t),
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn protection_blocks_guidance_all_variants() {
    for prot in [
        Protection::Unprotected,
        Protection::Retained,
        Protection::Protected,
    ] {
        let ev = Ec2Evidence {
            state: InstanceState::Stopped,
            protection: prot,
            attached_ebs_gib: Some(100),
            attached_ebs_rate_per_gib_month: Some(10),
            attached_eip_monthly: None,
            stopped_duration_hours: Some(48),
            attachment_inventory_complete: true,
            peak_cpu_percent: None,
            peak_memory_percent: None,
            observation_window_hours: None,
            current_instance_monthly: None,
            target_instance_monthly: None,
        };
        let c = classify(
            CheckId::StoppedWithAttachedCharges,
            &ev,
            &Thresholds::default_fixture(),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 1000
            }
        );
        match prot {
            Protection::Unprotected => {
                assert!(cleanup_guidance(CheckId::StoppedWithAttachedCharges, &ev).is_some())
            }
            _ => assert!(cleanup_guidance(CheckId::StoppedWithAttachedCharges, &ev).is_none()),
        }
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn priced_savings_equals_stopped_delta() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 100000);
    let rate: i128 = kani::any();
    kani::assume(rate >= 0 && rate <= 1000);
    let eip: i128 = kani::any();
    kani::assume(eip >= 0 && eip <= 1000);
    let ev = Ec2Evidence {
        state: InstanceState::Stopped,
        protection: Protection::Unprotected,
        attached_ebs_gib: Some(gib),
        attached_ebs_rate_per_gib_month: Some(rate),
        attached_eip_monthly: Some(eip),
        stopped_duration_hours: Some(48),
        attachment_inventory_complete: true,
        peak_cpu_percent: None,
        peak_memory_percent: None,
        observation_window_hours: None,
        current_instance_monthly: None,
        target_instance_monthly: None,
    };
    let delta = stopped_charge_delta(&ev).unwrap_or(0);
    assert_eq!(delta, gib * rate + eip);
    let t = Thresholds {
        savings_threshold: 1,
        peak_cpu_max_percent: 10,
        memory_headroom_max_percent: 60,
    };
    let c = classify(CheckId::StoppedWithAttachedCharges, &ev, &t);
    if delta >= 1 {
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: delta
            }
        );
    } else {
        assert_eq!(c, Classification::BelowThreshold { delta });
    }
}
