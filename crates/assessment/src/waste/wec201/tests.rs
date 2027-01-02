use super::*;

const T: Thresholds = Thresholds {
    cpu_p95_max_tenths_percent: 100,
    memory_p95_max_tenths_percent: 250,
};

fn stopped(gib: Option<i128>, rate: Option<i128>, eip: Option<i128>) -> Ec2Evidence {
    Ec2Evidence {
        state: InstanceState::Stopped,
        stopped_duration_hours: Some(25),
        attachment_inventory_complete: true,
        protection: Protection::Unprotected,
        attached_ebs_gib: gib,
        attached_ebs_rate_per_gib_month: rate,
        attached_eip_monthly: eip,
        cpu_p95_tenths_percent: None,
        memory_p95_tenths_percent: None,
        observation_window_hours: None,
        current_instance_monthly: None,
        target_instance_monthly: None,
        target_instance_type: None,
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
        stopped_duration_hours: None,
        attachment_inventory_complete: false,
        protection: Protection::Unprotected,
        attached_ebs_gib: None,
        attached_ebs_rate_per_gib_month: None,
        attached_eip_monthly: None,
        cpu_p95_tenths_percent: cpu,
        memory_p95_tenths_percent: mem,
        observation_window_hours: window,
        current_instance_monthly: cur,
        target_instance_monthly: tgt,
        target_instance_type: Some("m6i.large"),
    }
}

fn subject<'a>(identity: &Ec2ResourceIdentity<'a>, evidence: &Ec2Evidence) -> SubjectEvidence<'a> {
    SubjectEvidence {
        identity: *identity,
        evidence_id: "cloudwatch://ec2/i-0abc1234/2026-12",
        billing_period: "2026-12",
        evidence: *evidence,
    }
}

fn ec2_identity(
    account: &'static str,
    region: &'static str,
    resource_id: &'static str,
) -> Ec2ResourceIdentity<'static> {
    Ec2ResourceIdentity {
        account,
        region,
        kind: "AWS::EC2::Instance",
        resource_id,
    }
}

#[test]
fn charge_deltas_preserve_exact_values_overflow_and_missing_evidence() {
    assert_eq!(
        stopped_charge_delta(&stopped(Some(100), Some(10), Some(5))),
        Ok(1005)
    );
    assert_eq!(
        stopped_charge_delta(&stopped(Some(i128::MAX), Some(1), Some(1))),
        Err(NotAssessedReason::ArithmeticOverflow)
    );
    assert_eq!(
        low_peak_cpu_delta(&running(None, None, None, Some(100), Some(40))),
        Ok(60)
    );
    assert_eq!(
        low_peak_cpu_delta(&running(None, None, None, Some(100), None)),
        Err(NotAssessedReason::MissingTargetCost)
    );
}

#[test]
fn stopped_priced_ebs_only() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(100), Some(10), None),
        &T,
    );
    assert_eq!(c, Classification::FindingUnpriced);
}

#[test]
fn stopped_priced_ebs_plus_eip() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(100), Some(10), Some(5)),
        &T,
    );
    assert_eq!(c, Classification::FindingUnpriced);
}

#[test]
fn stopped_priced_eip_only() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(None, None, Some(150)),
        &T,
    );
    assert_eq!(c, Classification::FindingUnpriced);
}

#[test]
fn stopped_below_threshold() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(5), Some(10), None),
        &T,
    );
    assert_eq!(c, Classification::FindingUnpriced);
}

#[test]
fn stopped_missing_attached_charge_evidence() {
    let mut evidence = stopped(None, None, None);
    evidence.attachment_inventory_complete = false;
    let c = classify(CheckId::StoppedWithAttachedCharges, &evidence, &T);
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
}

#[test]
fn stopped_charged_evidence_with_incomplete_inventory_is_not_assessed() {
    let mut evidence = stopped(Some(100), Some(10), None);
    evidence.attachment_inventory_complete = false;
    let c = classify(CheckId::StoppedWithAttachedCharges, &evidence, &T);
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
    let mut next_evidence = stopped(None, None, Some(10));
    next_evidence.attachment_inventory_complete = false;
    let next_c = classify(CheckId::StoppedWithAttachedCharges, &next_evidence, &T);
    assert_eq!(
        next_c,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
}

#[test]
fn stopped_complete_empty_attachment_inventory_is_not_matched() {
    assert_eq!(
        classify(
            CheckId::StoppedWithAttachedCharges,
            &stopped(None, None, None),
            &T,
        ),
        Classification::NotMatched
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
fn stopped_extreme_scalar_inputs_remain_unpriced_without_quote_binding() {
    let c = classify(
        CheckId::StoppedWithAttachedCharges,
        &stopped(Some(i128::MAX), Some(i128::MAX), None),
        &T,
    );
    assert_eq!(c, Classification::FindingUnpriced);
}

#[test]
fn stopped_requires_duration_strictly_over_24_hours() {
    for hours in [0, 23, 24] {
        let evidence = Ec2Evidence {
            stopped_duration_hours: Some(hours),
            ..stopped(Some(100), Some(10), None)
        };
        assert_eq!(
            classify(CheckId::StoppedWithAttachedCharges, &evidence, &T),
            Classification::NotEligible
        );
    }
    let evidence = Ec2Evidence {
        stopped_duration_hours: None,
        ..stopped(Some(100), Some(10), None)
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &evidence, &T),
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    );
    let next_evidence = Ec2Evidence {
        stopped_duration_hours: Some(25),
        ..stopped(Some(100), Some(10), None)
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &next_evidence, &T),
        Classification::FindingUnpriced
    );
    let halt_evidence = Ec2Evidence {
        stopped_duration_hours: Some(-1),
        ..stopped(Some(100), Some(10), None)
    };
    assert_eq!(
        classify(CheckId::StoppedWithAttachedCharges, &halt_evidence, &T),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(
            CheckId::StoppedWithAttachedCharges,
            &stopped(Some(100), Some(10), None),
            &T,
        ),
        Classification::FindingUnpriced
    );
}

#[test]
fn low_peak_meeting_utilization_and_scalar_delta_is_still_unpriced() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(1000), Some(600)),
        &T,
    );
    assert_eq!(c, Classification::FindingUnpriced);
}

#[test]
fn low_peak_not_matched_high_cpu() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(101), Some(40), Some(720), Some(1000), Some(600)),
        &T,
    );
    assert_eq!(c, Classification::NotMatched);
}

#[test]
fn low_peak_not_matched_low_headroom() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(251), Some(720), Some(1000), Some(600)),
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
    for ev in [
        running(Some(-1), Some(40), Some(720), Some(1000), Some(600)),
        running(Some(1001), Some(40), Some(720), Some(1000), Some(600)),
        running(Some(5), Some(-1), Some(720), Some(1000), Some(600)),
        running(Some(5), Some(1001), Some(720), Some(1000), Some(600)),
        running(Some(5), Some(40), Some(-1), Some(1000), Some(600)),
        running(Some(5), Some(40), Some(0), Some(1000), Some(600)),
    ] {
        assert_eq!(
            classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &T),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }
}

#[test]
fn low_peak_negative_cost_is_invalid_rate() {
    for ev in [
        running(Some(5), Some(40), Some(720), Some(-1), Some(600)),
        running(Some(5), Some(40), Some(720), Some(1000), Some(-1)),
    ] {
        assert_eq!(
            classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &T),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }
}

#[test]
fn low_peak_invalid_threshold_bounds_are_not_assessed() {
    for t in [
        Thresholds {
            cpu_p95_max_tenths_percent: -1,
            ..T
        },
        Thresholds {
            cpu_p95_max_tenths_percent: 1001,
            ..T
        },
        Thresholds {
            memory_p95_max_tenths_percent: -1,
            ..T
        },
        Thresholds {
            memory_p95_max_tenths_percent: 1001,
            ..T
        },
    ] {
        assert_eq!(
            classify(
                CheckId::LowPeakCpuMemoryHeadroom,
                &running(Some(5), Some(40), Some(720), Some(1000), Some(600)),
                &t,
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }
}

#[test]
fn low_peak_threshold_exact_equality_flags() {
    let c = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(100), Some(250), Some(720), Some(700), Some(600)),
        &T,
    );
    assert_eq!(c, Classification::FindingUnpriced);
    let below = classify(
        CheckId::LowPeakCpuMemoryHeadroom,
        &running(Some(5), Some(40), Some(720), Some(699), Some(600)),
        &T,
    );
    assert_eq!(below, Classification::FindingUnpriced);
}

#[test]
fn low_peak_target_cost_must_be_strictly_cheaper() {
    for target_cost in [600, 700, 701] {
        let c = classify(
            CheckId::LowPeakCpuMemoryHeadroom,
            &running(Some(5), Some(40), Some(720), Some(600), Some(target_cost)),
            &T,
        );
        assert_eq!(c, Classification::NotMatched);
    }
}

#[test]
fn each_check_is_independent_and_single() {
    let ev = stopped(Some(100), Some(10), None);
    let a = classify(CheckId::StoppedWithAttachedCharges, &ev, &T);
    let b = classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &T);
    assert_eq!(a, Classification::FindingUnpriced);
    assert_eq!(b, Classification::NotEligible);
}

#[test]
fn conflicting_duplicate_invalidates_prior_priced_output() {
    let accepted = stopped(Some(100), Some(10), None);
    let rejected = Ec2Evidence {
        state: InstanceState::Running,
        ..accepted
    };
    let identity = ec2_identity("123456789012", "us-east-1", "i-0abc1234");
    let subjects = [subject(&identity, &accepted), subject(&identity, &rejected)];

    let items = run_slice(&subjects, &T);
    assert_eq!(items.len(), 1);
    assert!(items.iter().all(|item| {
        item.identity == identity
            && item.classification
                == Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)
            && item.priced_component.is_none()
            && item.guidance.is_none()
    }));
}

#[test]
fn conflicting_duplicate_is_reported_in_either_order_when_first_record_is_not_matched() {
    let empty = stopped(None, None, None);
    let attached = stopped(Some(100), Some(10), None);
    let identity = ec2_identity("123456789012", "us-east-1", "i-0abc1234");
    let orders = [
        [subject(&identity, &empty), subject(&identity, &attached)],
        [subject(&identity, &attached), subject(&identity, &empty)],
    ];
    for subjects in orders {
        let items = run_slice(&subjects, &T);
        assert_eq!(items.len(), 1);
        assert!(items.iter().all(|item| {
            item.check == CheckId::StoppedWithAttachedCharges
                && item.identity == identity
                && item.classification
                    == Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)
                && item.priced_component.is_none()
                && item.guidance.is_none()
        }));
    }
}

#[test]
fn identical_duplicate_evidence_emits_once_and_keeps_unpriced_result() {
    let evidence = stopped(Some(100), Some(10), None);
    let identity = ec2_identity("123456789012", "us-east-1", "i-0abc1234");
    let subjects = [subject(&identity, &evidence), subject(&identity, &evidence)];
    let items = run_slice(&subjects, &T);
    assert_eq!(items.len(), 1);
    let Some(item) = items.first() else { return };
    assert_eq!(item.check, CheckId::StoppedWithAttachedCharges);
    assert_eq!(item.classification, Classification::FindingUnpriced);
    assert_eq!(item.priced_component, None);
    assert_eq!(item.guidance, None);
}

#[test]
fn adverse_call_after_valid_call_has_no_stale_publication() {
    let accepted = stopped(Some(100), Some(10), None);
    let incomplete = stopped(Some(100), None, None);
    let identity = ec2_identity("123456789012", "us-east-1", "i-0abc1234");
    let good = run_slice(&[subject(&identity, &accepted)], &T);
    let adverse = run_slice(&[subject(&identity, &incomplete)], &T);
    assert_eq!(good.len(), 1);
    assert_eq!(adverse.len(), 1);
    let (Some(good_item), Some(adverse_item)) = (good.first(), adverse.first()) else {
        return;
    };
    assert_eq!(good_item.classification, Classification::FindingUnpriced);
    assert_eq!(
        adverse_item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
    assert_eq!(adverse_item.guidance, None);
    assert_eq!(adverse_item.priced_component, None);
    assert_eq!(adverse_item.identity, identity);
}

fn registered_policy_specs() -> (&'static PolicySpec, &'static PolicySpec) {
    let specs = policy_specs();
    assert_eq!(specs.len(), 2);
    let Some(stopped_spec) = specs
        .iter()
        .find(|spec| spec.id == CheckId::StoppedWithAttachedCharges)
    else {
        panic!("stopped attached charges policy is registered");
    };
    let Some(running_spec) = specs
        .iter()
        .find(|spec| spec.id == CheckId::LowPeakCpuMemoryHeadroom)
    else {
        panic!("low peak CPU policy is registered");
    };
    (stopped_spec, running_spec)
}

#[test]
fn stopped_policy_table_preserves_ec2_scope_and_remediation() {
    let (stopped_spec, _) = registered_policy_specs();
    assert_eq!(stopped_spec.eligible_kind, "AWS::EC2::Instance");
    assert_eq!(stopped_spec.required_state, InstanceState::Stopped);
    assert_eq!(
        stopped_spec.aws_source,
        "EC2 instance and volume inventory; CUR or dated Price List evidence is required to establish billed price but is not carried by this input"
    );
    assert_eq!(
        stopped_spec.evidence_and_units,
        "attached EBS GiB, scalar monthly EBS rate, and optional scalar monthly EIP amount; currency, quote provenance, and CUR line are not carried"
    );
    assert_eq!(
        stopped_spec.threshold,
        "stopped more than 24 hours with attached charge evidence; scalar arithmetic remains unpriced without resource-bound billing or quote evidence"
    );
    assert_eq!(
        stopped_spec.lookback,
        "current attachment inventory and stopped duration greater than 24 hours"
    );
    assert_eq!(
        stopped_spec.exclusions,
        "running instances; instance compute charges; EBS amounts claimed separately; missing or unbound billing evidence; protected or retained data blocks cleanup guidance"
    );
    assert_eq!(
        stopped_spec.priced_component,
        "none; scalar EBS/EIP amounts do not establish billed charges or savings"
    );
    assert_eq!(
        stopped_spec.remediation,
        "owner reviews attached-resource retention; cleanup guidance does not assert a savings amount"
    );
}

#[test]
fn running_policy_table_preserves_telemetry_and_resize_requirements() {
    let (_, running_spec) = registered_policy_specs();
    assert_eq!(running_spec.eligible_kind, "AWS::EC2::Instance");
    assert_eq!(running_spec.required_state, InstanceState::Running);
    assert_eq!(
        running_spec.aws_source,
        "CloudWatch CPU plus guest memory telemetry"
    );
    assert_eq!(
        running_spec.evidence_and_units,
        "CPU and guest-memory p95 in tenths of a percent over a complete 30-day observation period"
    );
    assert_eq!(
        running_spec.threshold,
        "CPU p95 <= 10% and memory p95 <= 25%"
    );
    assert_eq!(running_spec.lookback, "complete 30 days");
    assert_eq!(
        running_spec.exclusions,
        "missing guest memory, incomplete metrics, SLO headroom and incompatible resize; no cost claim without verified quote"
    );
    assert_eq!(
        running_spec.priced_component,
        "none; utilization is a hygiene signal and does not establish savings"
    );
    assert_eq!(
        running_spec.remediation,
        "owner load-tests a compatible resize before changing instance type"
    );
}

#[test]
fn run_slice_with_scalar_costs_reports_unbound_prices() {
    let stopped_identity = ec2_identity("123456789012", "us-east-1", "i-stopped");
    let running_identity = ec2_identity("123456789012", "us-east-1", "i-running");
    let stopped_evidence = stopped(Some(100), Some(10), None);
    let running_evidence = running(Some(5), Some(40), Some(720), Some(1000), Some(600));
    let subjects = [
        subject(&stopped_identity, &stopped_evidence),
        subject(&stopped_identity, &stopped_evidence),
        subject(&running_identity, &running_evidence),
    ];
    let items = run_slice(&subjects, &T);
    assert_eq!(items.len(), 2);
    let (Some(stopped_item), Some(running_item)) = (items.first(), items.get(1)) else {
        return;
    };
    assert!(items.iter().all(|item| {
        item.classification == Classification::FindingUnpriced
            && item.priced_component.is_none()
            && item.guidance.is_none()
    }));
    let dup: Vec<&WasteItem<'_>> = items
        .iter()
        .filter(|item| {
            item.identity == stopped_identity && item.check == CheckId::StoppedWithAttachedCharges
        })
        .collect();
    assert_eq!(dup.len(), 1);
    assert_eq!(stopped_item.identity, stopped_identity);
    assert_eq!(
        stopped_item.evidence_id,
        "cloudwatch://ec2/i-0abc1234/2026-12"
    );
    assert_eq!(stopped_item.billing_period, "2026-12");
    assert_eq!(stopped_item.priced_component, None);
    assert_eq!(stopped_item.classification, Classification::FindingUnpriced);
    assert_eq!(stopped_item.guidance, None);
    assert_eq!(running_item.check, CheckId::LowPeakCpuMemoryHeadroom);
    assert_eq!(running_item.identity, running_identity);
    assert_eq!(running_item.classification, Classification::FindingUnpriced);
    assert_eq!(running_item.priced_component, None);
    assert_eq!(running_item.guidance, None);
}

#[test]
fn orphaned_ebs_rate_is_rejected_before_eip_can_price() {
    let identity = ec2_identity("123456789012", "us-east-1", "i-orphan-rate");
    for ev in [
        stopped(None, Some(10), None),
        stopped(None, Some(10), Some(150)),
    ] {
        assert_eq!(
            classify(CheckId::StoppedWithAttachedCharges, &ev, &T),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        let items = run_slice(&[subject(&identity, &ev)], &T);
        assert_eq!(items.len(), 1);
        let Some(item) = items.first() else { return };
        assert_eq!(
            item.classification,
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        assert_eq!(item.priced_component, None);
        assert_eq!(item.guidance, None);
    }
}

#[test]
fn downsize_requires_and_names_the_proven_target_type() {
    let identity = ec2_identity("123456789012", "us-east-1", "i-downsize");
    let proven = running(Some(5), Some(40), Some(720), Some(1000), Some(600));
    let items = run_slice(&[subject(&identity, &proven)], &T);
    assert_eq!(items.len(), 1);
    let Some(item) = items.first() else { return };
    assert_eq!(item.classification, Classification::FindingUnpriced);
    assert_eq!(item.priced_component, None);
    assert_eq!(item.guidance, None);

    for target_instance_type in [
        None,
        Some(""),
        Some(" \t\n"),
        Some("\u{a0}"),
        Some("\u{2003}"),
    ] {
        let invalid = Ec2Evidence {
            target_instance_type,
            ..proven
        };
        let next_items = run_slice(&[subject(&identity, &invalid)], &T);
        assert_eq!(next_items.len(), 1);
        let Some(present_item) = next_items.first() else {
            return;
        };
        assert_eq!(
            present_item.classification,
            Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType)
        );
        assert_eq!(present_item.priced_component, None);
        assert_eq!(present_item.guidance, None);
        assert_eq!(
            cleanup_guidance(CheckId::LowPeakCpuMemoryHeadroom, &invalid),
            None
        );
    }
}

#[test]
fn protection_blocks_cleanup_guidance_without_claiming_unbound_savings() {
    let base = stopped(Some(100), Some(10), None);
    for prot in [Protection::Retained, Protection::Protected] {
        let ev = Ec2Evidence {
            protection: prot,
            ..base
        };
        assert_eq!(
            classify(CheckId::StoppedWithAttachedCharges, &ev, &T),
            Classification::FindingUnpriced
        );
        assert_eq!(
            cleanup_guidance(CheckId::StoppedWithAttachedCharges, &ev),
            None
        );
    }
    assert_eq!(
        cleanup_guidance(CheckId::StoppedWithAttachedCharges, &base).as_deref(),
        Some(STOPPED_GUIDANCE)
    );
    let run = running(Some(5), Some(40), Some(720), Some(1000), Some(600));
    assert_eq!(
        cleanup_guidance(CheckId::LowPeakCpuMemoryHeadroom, &run).as_deref(),
        Some(
            "downsize to m6i.large because it is the cheaper instance type proven within the observed window"
        )
    );
}

#[test]
fn scalar_costs_never_create_public_priced_guidance() {
    let identity = ec2_identity("123456789012", "us-east-1", "i-0small");
    let evidence = stopped(Some(5), Some(10), None);
    let subjects = [subject(&identity, &evidence)];
    let items = run_slice(&subjects, &T);
    assert_eq!(items.len(), 1);
    let Some(item) = items.first() else { return };
    assert_eq!(item.classification, Classification::FindingUnpriced);
    assert_eq!(item.priced_component, None);
    assert_eq!(item.guidance, None);
}

#[test]
fn run_slice_ignores_ineligible_resource_kinds() {
    let wrong_kind = Ec2ResourceIdentity {
        account: "123456789012",
        region: "us-east-1",
        kind: "AWS::RDS::DBInstance",
        resource_id: "db-0abc1234",
    };
    let evidence = stopped(Some(100), Some(10), None);
    let items = run_slice(&[subject(&wrong_kind, &evidence)], &T);
    assert!(items.is_empty());
}

#[test]
fn distinct_account_region_and_resource_are_never_collapsed_or_cross_invalidated() {
    let first = ec2_identity("123456789012", "us-east-1", "i-0abc1234");
    let second = ec2_identity("210987654321", "us-west-2", "i-0abc1234");
    let attached = stopped(Some(100), Some(10), None);
    let below_threshold = stopped(Some(5), Some(10), None);
    let items = run_slice(
        &[
            subject(&first, &attached),
            subject(&second, &attached),
            subject(&first, &below_threshold),
        ],
        &T,
    );
    assert_eq!(items.len(), 2);
    let invalidated = items.iter().find(|item| item.identity == first);
    let preserved = items.iter().find(|item| item.identity == second);
    assert_eq!(
        invalidated.map(|item| item.classification),
        Some(Classification::NotAssessed(
            NotAssessedReason::DuplicateEvidence
        ))
    );
    assert_eq!(invalidated.map(|item| item.priced_component), Some(None));
    assert_eq!(
        preserved.map(|item| item.classification),
        Some(Classification::FindingUnpriced)
    );
    assert_eq!(preserved.map(|item| item.priced_component), Some(None));
}
#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::StoppedWithAttachedCharges.as_str(),
        "ec2.stopped_attached_charges"
    );
    assert_eq!(
        CheckId::LowPeakCpuMemoryHeadroom.as_str(),
        "ec2.low_peak_cpu_memory_headroom"
    );
}

#[test]
fn over_limit_subject_batch_is_rejected_before_partial_scope_indexing() {
    let identity = ec2_identity("111111111111", "us-east-1", "i-example");
    let evidence = stopped(None, None, None);
    let row = subject(&identity, &evidence);
    let rows = vec![row; crate::waste::batch::MAX_BATCH_ROWS + 1];
    assert!(try_run_slice(&rows, &T).is_err());
    assert!(run_slice(&rows, &T).is_empty());
}
