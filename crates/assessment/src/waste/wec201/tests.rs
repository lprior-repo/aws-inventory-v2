use super::*;

const T: Thresholds = Thresholds {
    savings_threshold: 100,
    peak_cpu_max_percent: 10,
    memory_headroom_max_percent: 60,
};

fn stopped(gib: Option<i128>, rate: Option<i128>, eip: Option<i128>) -> Ec2Evidence {
    Ec2Evidence {
        state: InstanceState::Stopped,
        protection: Protection::Unprotected,
        attached_ebs_gib: gib,
        attached_ebs_rate_per_gib_month: rate,
        attached_eip_monthly: eip,
        stopped_duration_hours: Some(48),
        attachment_inventory_complete: true,
        peak_cpu_percent: None,
        peak_memory_percent: None,
        observation_window_hours: None,
        current_instance_monthly: None,
        target_instance_monthly: None,
    }
}

fn running(
    cpu: Option<i128>,
    mem: Option<i128>,
    window: Option<i128>,
    cur: Option<i128>,
    tgt: Option<i128>,
) -> Ec2Evidence {
    Ec2Evidence {
        state: InstanceState::Running,
        protection: Protection::Unprotected,
        attached_ebs_gib: None,
        attached_ebs_rate_per_gib_month: None,
        attached_eip_monthly: None,
        stopped_duration_hours: None,
        attachment_inventory_complete: false,
        peak_cpu_percent: cpu,
        peak_memory_percent: mem,
        observation_window_hours: window,
        current_instance_monthly: cur,
        target_instance_monthly: tgt,
    }
}

#[test]
fn stopped_priced_ebs_only() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(100), Some(10), None),
        &T,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
}

#[test]
fn stopped_priced_ebs_plus_eip() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(100), Some(10), Some(5)),
        &T,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 1005
        }
    );
}

#[test]
fn stopped_priced_eip_only() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(None, None, Some(150)),
        &T,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 150
        }
    );
}

#[test]
fn stopped_below_threshold() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(5), Some(10), None),
        &T,
    );
    assert_eq!(c, Classification::BelowThreshold { delta: 50 });
}

#[test]
fn stopped_complete_inventory_without_charges_is_not_matched() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(None, None, None),
        &T,
    );
    assert_eq!(c, Classification::NotMatched);
}

#[test]
fn stopped_incomplete_attachment_inventory_is_not_priced() {
    let ev = Ec2Evidence {
        attached_ebs_gib: Some(100),
        attached_ebs_rate_per_gib_month: Some(10),
        attachment_inventory_complete: false,
        ..stopped(None, None, None)
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &T),
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
}

#[test]
fn stopped_without_duration_is_not_assessed() {
    let ev = Ec2Evidence {
        stopped_duration_hours: None,
        ..stopped(Some(100), Some(10), None)
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &T),
        Classification::NotAssessed(NotAssessedReason::MissingStoppedDuration)
    );
}

#[test]
fn stopped_for_a_day_or_less_is_not_eligible() {
    let ev = Ec2Evidence {
        stopped_duration_hours: Some(24),
        ..stopped(Some(100), Some(10), None)
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &T),
        Classification::NotEligible
    );
}

#[test]
fn stopped_ebs_without_rate_is_not_assessed() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(100), None, None),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
}

#[test]
fn stopped_wrong_state_is_not_eligible() {
    let ev = Ec2Evidence {
        state: InstanceState::Running,
        ..stopped(Some(100), Some(10), None)
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &ev, &T),
        Classification::NotEligible
    );
}

#[test]
fn stopped_negative_gib_is_invalid_quantity() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(-5), Some(10), None),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn stopped_negative_rate_is_invalid_rate() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(100), Some(-10), None),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn stopped_negative_eip_is_invalid_rate() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(None, None, Some(-7)),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn stopped_overflow_is_not_assessed_not_panicked() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(i128::MAX), Some(i128::MAX), None),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn stopped_threshold_exact_equality_flags() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(10), Some(10), None),
        &T,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 100
        }
    );
    let below = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(10), Some(10), None),
        &Thresholds {
            savings_threshold: 101,
            ..T
        },
    );
    assert_eq!(below, Classification::BelowThreshold { delta: 100 });
}

#[test]
fn low_peak_priced() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(1000), Some(600)),
        &T,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 400
        }
    );
}

#[test]
fn low_peak_not_matched_high_cpu() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(80), Some(40), Some(720), Some(1000), Some(600)),
        &T,
    );
    assert_eq!(c, Classification::NotMatched);
}

#[test]
fn low_peak_not_matched_low_headroom() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(70), Some(720), Some(1000), Some(600)),
        &T,
    );
    assert_eq!(c, Classification::NotMatched);
}

#[test]
fn low_peak_wrong_state_is_not_eligible() {
    let ev = Ec2Evidence {
        state: InstanceState::Stopped,
        ..running(Some(5), Some(40), Some(720), Some(1000), Some(600))
    };
    assert_eq!(
        classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &T),
        Classification::NotEligible
    );
}

#[test]
fn low_peak_missing_window_is_not_assessed() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), None, Some(1000), Some(600)),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    );
}

#[test]
fn low_peak_missing_peak_cpu_is_not_assessed() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(None, Some(40), Some(720), Some(1000), Some(600)),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingPeakCpu)
    );
}

#[test]
fn low_peak_missing_target_cost_is_not_assessed() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(1000), None),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingTargetCost)
    );
}

#[test]
fn low_peak_out_of_range_percent_is_invalid_quantity() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(150), Some(40), Some(720), Some(1000), Some(600)),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(0), Some(1000), Some(600)),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn low_peak_window_below_720_hours_is_invalid_quantity() {
    for window in [-1, 0, 719] {
        let c = classify(
            CheckId::LowPeakCpuMemoryHeadroom,
            &running(Some(5), Some(40), Some(window), Some(1000), Some(600)),
            &T,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(1000), Some(600)),
        &T,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 400
        }
    );
}

#[test]
fn low_peak_negative_cost_is_invalid_rate() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(-1), Some(600)),
        &T,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn low_peak_invalid_threshold_bounds_are_not_assessed() {
    let t = Thresholds {
        peak_cpu_max_percent: 150,
        ..T
    };
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(1000), Some(600)),
        &t,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn low_peak_threshold_exact_equality_flags() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(700), Some(600)),
        &T,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 100
        }
    );
    let below = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(699), Some(600)),
        &Thresholds {
            savings_threshold: 100,
            ..T
        },
    );
    assert_eq!(below, Classification::BelowThreshold { delta: 99 });
}

#[test]
fn low_peak_zero_delta_below_positive_threshold() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(600), Some(600)),
        &T,
    );
    assert_eq!(c, Classification::BelowThreshold { delta: 0 });
}

#[test]
fn non_positive_threshold_never_prices_zero_or_loss() {
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-5, -10),
        Classification::BelowThreshold { delta: -5 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced { monthly_savings: 1 }
    );
}

#[test]
fn each_check_is_independent_and_single() {
    let ev = stopped(Some(100), Some(10), None);
    let a = classify(CheckId::StoppedWithAttachedCharges, &ev, &T);
    let b = classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &T);
    assert_eq!(
        a,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
    assert_eq!(b, Classification::NotEligible);
}

#[test]
fn run_slice_emits_one_item_per_subject_and_check() {
    let subjects = [
        SubjectEvidence {
            subject_key: 7,
            evidence: stopped(Some(100), Some(10), None),
        },
        SubjectEvidence {
            subject_key: 7,
            evidence: stopped(Some(100), Some(10), None),
        },
        SubjectEvidence {
            subject_key: 9,
            evidence: running(Some(5), Some(40), Some(720), Some(1000), Some(600)),
        },
    ];
    let items = run_slice(&subjects, &T);
    assert_eq!(items.len(), 4);
    let dup: Vec<&WasteItem> = items
        .iter()
        .filter(|i| i.subject_key == 7 && i.check == CheckId::StoppedWithAttachedCharges)
        .collect();
    assert_eq!(dup.len(), 1);
    let [first, second, ..] = items.as_slice() else {
        return assert_eq!(items.len(), 4);
    };
    assert_eq!(
        first.classification,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
    assert_eq!(first.guidance, Some(STOPPED_GUIDANCE));
    assert_eq!(second.classification, Classification::NotEligible);
    assert_eq!(second.guidance, None);
}

#[test]
fn conflicting_duplicate_evidence_does_not_depend_on_order() {
    let missing = SubjectEvidence {
        subject_key: 1,
        evidence: stopped(None, None, None),
    };
    let priced = SubjectEvidence {
        subject_key: 1,
        evidence: stopped(Some(100), Some(10), None),
    };
    let stopped_item = |items: &[WasteItem]| {
        items
            .iter()
            .find(|i| i.check == CheckId::StoppedWithAttachedCharges)
            .map(|i| i.classification)
    };
    let expected = Some(Classification::NotAssessed(
        NotAssessedReason::DuplicateEvidence,
    ));
    let forward = run_slice(&[missing, priced], &T);
    let reverse = run_slice(&[priced, missing], &T);
    assert_eq!(stopped_item(&forward), expected);
    assert_eq!(stopped_item(&reverse), expected);
    assert_eq!(forward.len(), 2);
    assert_eq!(reverse.len(), 2);
}

#[test]
fn protection_blocks_cleanup_guidance() {
    let base = stopped(Some(100), Some(10), None);
    for prot in [Protection::Retained, Protection::Protected] {
        let ev = Ec2Evidence {
            protection: prot,
            ..base
        };
        assert_eq!(
            classify(CheckId::StoppedWithAttachedCharges, &ev, &T),
            Classification::Priced {
                monthly_savings: 1000
            }
        );
        assert_eq!(
            cleanup_guidance(CheckId::StoppedWithAttachedCharges, &ev),
            None
        );
    }
    assert_eq!(
        cleanup_guidance(CheckId::StoppedWithAttachedCharges, &base),
        Some(STOPPED_GUIDANCE)
    );
    let run = running(Some(5), Some(40), Some(720), Some(1000), Some(600));
    assert_eq!(
        cleanup_guidance(CheckId::LowPeakCpuMemoryHeadroom, &run),
        Some(LOW_PEAK_GUIDANCE)
    );
}

#[test]
fn guidance_only_on_priced_items() {
    let subjects = [SubjectEvidence {
        subject_key: 1,
        evidence: stopped(Some(5), Some(10), None),
    }];
    let items = run_slice(&subjects, &T);
    let [only, ..] = items.as_slice() else {
        return assert_eq!(items.len(), 2);
    };
    assert_eq!(
        only.classification,
        Classification::BelowThreshold { delta: 50 }
    );
    assert_eq!(only.guidance, None);
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::StoppedWithAttachedCharges.as_str(),
        "wec201.stopped_with_attached_charges"
    );
    assert_eq!(
        CheckId::LowPeakCpuMemoryHeadroom.as_str(),
        "wec201.low_peak_cpu_memory_headroom"
    );
}
