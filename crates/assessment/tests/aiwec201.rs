use inventory_assessment::waste::wec201::{
    CheckId, Classification, Ec2AssessmentConsumer, Ec2Evidence, Ec2ResourceIdentity,
    InstanceState, NotAssessedReason, Protection, SubjectEvidence, Thresholds, run_slice,
};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};

const THRESHOLDS: Thresholds = Thresholds {
    savings_threshold: 100,
    peak_cpu_max_percent: 10,
    memory_headroom_max_percent: 60,
};

fn identity(resource_id: &'static str) -> Ec2ResourceIdentity<'static> {
    Ec2ResourceIdentity {
        account: "123456789012",
        region: "us-east-1",
        kind: "AWS::EC2::Instance",
        resource_id,
    }
}

fn subject(
    identity: Ec2ResourceIdentity<'static>,
    evidence_id: &'static str,
    evidence: Ec2Evidence,
) -> SubjectEvidence<'static> {
    SubjectEvidence {
        identity,
        evidence_id,
        billing_period: "2026-12",
        evidence,
    }
}

fn stopped() -> Ec2Evidence {
    Ec2Evidence {
        state: InstanceState::Stopped,
        protection: Protection::Unprotected,
        attached_ebs_gib: Some(100),
        attached_ebs_rate_per_gib_month: Some(10),
        attached_eip_monthly: None,
        peak_cpu_percent: None,
        peak_memory_percent: None,
        observation_window_hours: None,
        current_instance_monthly: None,
        target_instance_monthly: None,
        target_instance_type: None,
    }
}

fn running() -> Ec2Evidence {
    Ec2Evidence {
        state: InstanceState::Running,
        protection: Protection::Unprotected,
        attached_ebs_gib: None,
        attached_ebs_rate_per_gib_month: None,
        attached_eip_monthly: None,
        peak_cpu_percent: Some(5),
        peak_memory_percent: Some(40),
        observation_window_hours: Some(720),
        current_instance_monthly: Some(1000),
        target_instance_monthly: Some(600),
        target_instance_type: Some("m6i.large"),
    }
}

fn first<T>(items: &[T]) -> Result<&T, std::io::Error> {
    items
        .first()
        .ok_or_else(|| std::io::Error::other("expected one public assessment item"))
}

macro_rules! try_assert_eq {
    ($left:expr, $right:expr $(,)?) => {{
        match (&$left, &$right) {
            (left, right) if left == right => {}
            (left, right) => {
                return Err(std::io::Error::other(format!(
                    "assertion failed: left = {:?}, right = {:?}",
                    left, right
                )));
            }
        }
    }};
}

macro_rules! try_assert {
    ($condition:expr $(,)?) => {{
        let actual = $condition;
        if !actual {
            return Err(std::io::Error::other(format!(
                "assertion failed: left = {:?}, right = true (condition: {})",
                actual,
                stringify!($condition)
            )));
        }
    }};
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: RngSeed::Fixed(0x0EC2_0201),
        ..ProptestConfig::default()
    })]

    #[test]
    fn consumer_keeps_bounded_unpriced_results_bound_to_each_policy_id(
        stopped_gib in 1i128..=1000,
        stopped_rate in 0i128..=100,
        stopped_eip in 0i128..=100,
        peak_cpu in 0i128..=10,
        peak_memory in 0i128..=60,
        observation_window in 1i128..=1000,
        current_cost in 1i128..=10_000,
        target_cost in 0i128..=10_000,
    ) {
        let stopped_evidence = Ec2Evidence {
            attached_ebs_gib: Some(stopped_gib),
            attached_ebs_rate_per_gib_month: Some(stopped_rate),
            attached_eip_monthly: Some(stopped_eip),
            ..stopped()
        };
        let running_evidence = Ec2Evidence {
            peak_cpu_percent: Some(peak_cpu),
            peak_memory_percent: Some(peak_memory),
            observation_window_hours: Some(observation_window),
            current_instance_monthly: Some(current_cost),
            target_instance_monthly: Some(target_cost.min(current_cost.saturating_sub(1))),
            target_instance_type: Some("m6i.large"),
            ..running()
        };
        let stopped_subject = subject(identity("i-stopped"), "stop-property", stopped_evidence);
        let running_subject = subject(identity("i-running"), "run-property", running_evidence);
        let mut consumer = Ec2AssessmentConsumer::new();

        for snapshot in [
            [stopped_subject, running_subject],
            [running_subject, stopped_subject],
        ] {
            let items = consumer.consume(&snapshot, &THRESHOLDS).to_vec();
            prop_assert_eq!(items.len(), 2);
            prop_assert_eq!(consumer.current(), items.as_slice());

            let stopped_result = items.iter()
                .find(|item| item.identity.resource_id == "i-stopped");
            let Some(stopped_result) = stopped_result else {
                prop_assert!(false, "bounded stopped observation remains eligible");
                continue;
            };
            prop_assert_eq!(stopped_result.check_id, "wec201.stopped_with_attached_charges");
            prop_assert_eq!(stopped_result.identity, identity("i-stopped"));
            prop_assert_eq!(stopped_result.evidence_id, "stop-property");
            prop_assert_eq!(stopped_result.billing_period, "2026-12");
            prop_assert_eq!(stopped_result.evidence, stopped_evidence);
            prop_assert_eq!(stopped_result.classification,
                Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
            prop_assert_eq!(stopped_result.reason,
                Some(NotAssessedReason::UnboundPriceEvidence));
            prop_assert_eq!(stopped_result.priced_component, None);
            prop_assert_eq!(stopped_result.savings, None);
            prop_assert_eq!(stopped_result.guidance, None);

            let running_result = items.iter()
                .find(|item| item.identity.resource_id == "i-running");
            let Some(running_result) = running_result else {
                prop_assert!(false, "bounded running observation remains eligible");
                continue;
            };
            prop_assert_eq!(running_result.check_id, "wec201.low_peak_cpu_memory_headroom");
            prop_assert_eq!(running_result.identity, identity("i-running"));
            prop_assert_eq!(running_result.evidence_id, "run-property");
            prop_assert_eq!(running_result.billing_period, "2026-12");
            prop_assert_eq!(running_result.evidence, running_evidence);
            prop_assert_eq!(running_result.classification,
                Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
            prop_assert_eq!(running_result.reason,
                Some(NotAssessedReason::UnboundPriceEvidence));
            prop_assert_eq!(running_result.priced_component, None);
            prop_assert_eq!(running_result.savings, None);
            prop_assert_eq!(running_result.guidance, None);
        }
    }
}

#[test]
fn stateful_consumer_rejects_new_observations_and_recovers_without_stale_results()
-> std::io::Result<()> {
    let valid = subject(identity("i-running"), "run-valid", running());
    let mut consumer = Ec2AssessmentConsumer::new();

    let success = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(consumer.current(), [success].as_slice());
    try_assert_eq!(success.check_id, "wec201.low_peak_cpu_memory_headroom");
    try_assert_eq!(success.identity, identity("i-running"));
    try_assert_eq!(success.evidence_id, "run-valid");
    try_assert_eq!(success.billing_period, "2026-12");
    try_assert_eq!(success.savings, None);
    try_assert_eq!(success.priced_component, None);
    try_assert_eq!(
        success.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(success.priced_component, None);
    try_assert_eq!(success.guidance, None);

    let missing_memory = subject(
        identity("i-running"),
        "run-missing-memory",
        Ec2Evidence {
            peak_memory_percent: None,
            ..running()
        },
    );
    let memory_rejected_items = consumer.consume(&[missing_memory], &THRESHOLDS).to_vec();
    try_assert_eq!(memory_rejected_items.len(), 1);
    try_assert_eq!(consumer.current(), memory_rejected_items.as_slice());
    let memory_rejected = first(&memory_rejected_items)?;
    try_assert_eq!(
        memory_rejected.check_id,
        "wec201.low_peak_cpu_memory_headroom"
    );
    try_assert_eq!(memory_rejected.identity, identity("i-running"));
    try_assert_eq!(memory_rejected.evidence_id, "run-missing-memory");
    try_assert_eq!(memory_rejected.billing_period, "2026-12");
    try_assert_eq!(
        memory_rejected.evidence,
        Ec2Evidence {
            peak_memory_percent: None,
            ..running()
        }
    );
    try_assert_eq!(
        memory_rejected.classification,
        Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent)
    );
    try_assert_eq!(
        memory_rejected.reason,
        Some(NotAssessedReason::MissingMemoryPercent)
    );
    try_assert_eq!(memory_rejected.savings, None);
    try_assert_eq!(memory_rejected.priced_component, None);
    try_assert_eq!(memory_rejected.guidance, None);

    let recovered_after_memory = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(consumer.current(), [recovered_after_memory].as_slice());
    try_assert_eq!(recovered_after_memory.identity, identity("i-running"));
    try_assert_eq!(recovered_after_memory.evidence_id, "run-valid");
    try_assert_eq!(
        recovered_after_memory.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(recovered_after_memory.savings, None);
    try_assert_eq!(recovered_after_memory.priced_component, None);
    try_assert_eq!(recovered_after_memory.guidance, None);

    let missing_target = subject(
        identity("i-running"),
        "run-missing-target-type",
        Ec2Evidence {
            target_instance_type: None,
            ..running()
        },
    );
    let rejected = first(consumer.consume(&[missing_target], &THRESHOLDS))?;
    try_assert_eq!(rejected.check_id, "wec201.low_peak_cpu_memory_headroom");
    try_assert_eq!(rejected.identity, identity("i-running"));
    try_assert_eq!(rejected.evidence_id, "run-missing-target-type");
    try_assert_eq!(rejected.billing_period, "2026-12");
    try_assert_eq!(
        rejected.evidence,
        Ec2Evidence {
            target_instance_type: None,
            ..running()
        }
    );
    try_assert_eq!(
        rejected.classification,
        Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType)
    );
    try_assert_eq!(rejected.savings, None);
    try_assert_eq!(rejected.priced_component, None);
    try_assert_eq!(
        rejected.reason,
        Some(NotAssessedReason::MissingTargetInstanceType)
    );
    try_assert_eq!(rejected.priced_component, None);
    try_assert_eq!(rejected.guidance, None);

    try_assert!(consumer.consume(&[], &THRESHOLDS).is_empty());
    try_assert!(consumer.current().is_empty());
    let recovered = first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(recovered.evidence_id, "run-valid");
    try_assert_eq!(
        recovered.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(recovered.priced_component, None);
    try_assert_eq!(recovered.guidance, None);

    let ambiguous = SubjectEvidence {
        billing_period: "",
        ..valid
    };
    let rejected = *first(consumer.consume(&[valid, ambiguous], &THRESHOLDS))?;
    try_assert_eq!(rejected.identity, identity("i-running"));
    try_assert_eq!(rejected.check_id, "wec201.low_peak_cpu_memory_headroom");
    try_assert_eq!(rejected.evidence_id, "run-valid");
    try_assert_eq!(rejected.billing_period, "2026-12");
    try_assert_eq!(
        rejected.classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    try_assert_eq!(rejected.savings, None);
    try_assert_eq!(rejected.priced_component, None);
    try_assert_eq!(
        rejected.reason,
        Some(NotAssessedReason::MissingDependencyScope)
    );
    try_assert_eq!(rejected.priced_component, None);
    try_assert_eq!(rejected.guidance, None);

    let recovered = first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(recovered.check_id, "wec201.low_peak_cpu_memory_headroom");
    try_assert_eq!(recovered.identity, identity("i-running"));
    try_assert_eq!(recovered.evidence_id, "run-valid");
    try_assert_eq!(
        recovered.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(recovered.priced_component, None);
    try_assert_eq!(recovered.guidance, None);

    let stopped_subject = subject(identity("i-stopped"), "stop-consumer", stopped());
    let stopped_result = *first(consumer.consume(&[stopped_subject], &THRESHOLDS))?;
    try_assert_eq!(consumer.current(), [stopped_result].as_slice());
    try_assert_eq!(
        stopped_result.check_id,
        "wec201.stopped_with_attached_charges"
    );
    try_assert_eq!(stopped_result.identity, identity("i-stopped"));
    try_assert_eq!(stopped_result.evidence_id, "stop-consumer");
    try_assert_eq!(stopped_result.billing_period, "2026-12");
    try_assert_eq!(stopped_result.evidence, stopped());
    try_assert_eq!(
        stopped_result.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(
        stopped_result.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(stopped_result.priced_component, None);
    try_assert_eq!(stopped_result.savings, None);
    try_assert_eq!(stopped_result.guidance, None);

    let stopped_missing_rate = subject(
        identity("i-stopped"),
        "stop-missing-rate",
        Ec2Evidence {
            attached_ebs_rate_per_gib_month: None,
            ..stopped()
        },
    );
    let rejected = *first(consumer.consume(&[stopped_missing_rate], &THRESHOLDS))?;
    try_assert_eq!(consumer.current(), [rejected].as_slice());
    try_assert_eq!(rejected.check_id, "wec201.stopped_with_attached_charges");
    try_assert_eq!(rejected.identity, identity("i-stopped"));
    try_assert_eq!(rejected.evidence_id, "stop-missing-rate");
    try_assert_eq!(rejected.billing_period, "2026-12");
    try_assert_eq!(
        rejected.evidence,
        Ec2Evidence {
            attached_ebs_rate_per_gib_month: None,
            ..stopped()
        }
    );
    try_assert_eq!(
        rejected.classification,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
    try_assert_eq!(
        rejected.reason,
        Some(NotAssessedReason::MissingAttachedCharge)
    );
    try_assert_eq!(rejected.priced_component, None);
    try_assert_eq!(rejected.savings, None);
    try_assert_eq!(rejected.guidance, None);

    let recovered = *first(consumer.consume(&[stopped_subject], &THRESHOLDS))?;
    try_assert_eq!(recovered.check_id, "wec201.stopped_with_attached_charges");
    try_assert_eq!(recovered.identity, identity("i-stopped"));
    try_assert_eq!(recovered.evidence_id, "stop-consumer");
    try_assert_eq!(recovered.billing_period, "2026-12");
    try_assert_eq!(recovered.evidence, stopped());
    try_assert_eq!(
        recovered.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(
        recovered.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(recovered.priced_component, None);
    try_assert_eq!(recovered.savings, None);
    try_assert_eq!(recovered.guidance, None);

    let duplicate = subject(identity("i-stopped"), "stop-other-evidence", stopped());
    let rejected = *first(consumer.consume(&[stopped_subject, duplicate], &THRESHOLDS))?;
    try_assert_eq!(consumer.current().first(), Some(&rejected));
    try_assert_eq!(rejected.check_id, "wec201.stopped_with_attached_charges");
    try_assert_eq!(rejected.identity, identity("i-stopped"));
    try_assert_eq!(rejected.evidence_id, "stop-consumer");
    try_assert_eq!(
        rejected.classification,
        Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)
    );
    try_assert_eq!(rejected.reason, Some(NotAssessedReason::DuplicateEvidence));
    try_assert_eq!(rejected.priced_component, None);
    try_assert_eq!(rejected.savings, None);
    try_assert_eq!(rejected.guidance, None);

    let recovered = *first(consumer.consume(&[stopped_subject], &THRESHOLDS))?;
    try_assert_eq!(recovered.check_id, "wec201.stopped_with_attached_charges");
    try_assert_eq!(recovered.identity, identity("i-stopped"));
    try_assert_eq!(recovered.evidence_id, "stop-consumer");
    try_assert_eq!(
        recovered.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(recovered.priced_component, None);
    try_assert_eq!(recovered.savings, None);
    try_assert_eq!(recovered.guidance, None);
    Ok(())
}

#[test]
fn public_consumer_isolates_each_ec2_policy_and_its_own_price() -> std::io::Result<()> {
    let stopped_evidence = Ec2Evidence {
        peak_cpu_percent: Some(5),
        peak_memory_percent: Some(40),
        observation_window_hours: Some(720),
        current_instance_monthly: Some(1000),
        target_instance_monthly: Some(600),
        target_instance_type: Some("m6i.large"),
        ..stopped()
    };
    let running_evidence = Ec2Evidence {
        attached_ebs_gib: Some(100),
        attached_ebs_rate_per_gib_month: Some(10),
        attached_eip_monthly: Some(5),
        ..running()
    };
    let stopped_subject = subject(identity("i-stopped"), "stop-evidence", stopped_evidence);
    let running_subject = subject(identity("i-running"), "run-evidence", running_evidence);
    let mut consumer = Ec2AssessmentConsumer::new();
    let items = consumer
        .consume(&[stopped_subject, running_subject], &THRESHOLDS)
        .to_vec();
    try_assert_eq!(items.len(), 2);
    try_assert_eq!(consumer.current(), items.as_slice());

    let stopped_item = items
        .iter()
        .find(|item| item.identity.resource_id == "i-stopped")
        .ok_or_else(|| std::io::Error::other("stopped assessment exists"))?;
    try_assert_eq!(
        stopped_item.check_id,
        "wec201.stopped_with_attached_charges"
    );
    try_assert_eq!(stopped_item.identity, identity("i-stopped"));
    try_assert_eq!(
        stopped_item.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(stopped_item.identity.account, "123456789012");
    try_assert_eq!(stopped_item.identity.region, "us-east-1");
    try_assert_eq!(stopped_item.identity.kind, "AWS::EC2::Instance");
    try_assert_eq!(stopped_item.identity.resource_id, "i-stopped");
    try_assert_eq!(stopped_item.evidence_id, "stop-evidence");
    try_assert_eq!(stopped_item.billing_period, "2026-12");
    try_assert_eq!(stopped_item.evidence, stopped_evidence);
    try_assert_eq!(
        stopped_item.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(stopped_item.priced_component, None);
    try_assert_eq!(stopped_item.guidance, None);

    let running_item = items
        .iter()
        .find(|item| item.identity.resource_id == "i-running")
        .ok_or_else(|| std::io::Error::other("running assessment exists"))?;
    try_assert_eq!(running_item.check_id, "wec201.low_peak_cpu_memory_headroom");
    try_assert_eq!(running_item.identity, identity("i-running"));
    try_assert_eq!(
        running_item.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(running_item.identity.account, "123456789012");
    try_assert_eq!(running_item.identity.region, "us-east-1");
    try_assert_eq!(running_item.identity.kind, "AWS::EC2::Instance");
    try_assert_eq!(running_item.identity.resource_id, "i-running");
    try_assert_eq!(running_item.evidence_id, "run-evidence");
    try_assert_eq!(running_item.billing_period, "2026-12");
    try_assert_eq!(running_item.evidence, running_evidence);
    try_assert_eq!(
        running_item.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(
        running_item.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(running_item.priced_component, None);
    try_assert_eq!(running_item.savings, None);
    try_assert_eq!(running_item.guidance, None);
    Ok(())
}

#[test]
fn public_scalar_price_inputs_never_publish_savings_or_components() -> std::io::Result<()> {
    let stopped_items = run_slice(
        &[subject(
            identity("i-unbound-stopped"),
            "stop-scalars",
            stopped(),
        )],
        &THRESHOLDS,
    );
    let stopped_item = first(&stopped_items)?;
    try_assert_eq!(stopped_item.check, CheckId::StoppedWithAttachedCharges);
    try_assert_eq!(
        stopped_item.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(stopped_item.priced_component, None);
    try_assert_eq!(stopped_item.guidance, None);

    let running_items = run_slice(
        &[subject(
            identity("i-unbound-running"),
            "run-scalars",
            running(),
        )],
        &THRESHOLDS,
    );
    let running_item = first(&running_items)?;
    try_assert_eq!(running_item.check, CheckId::LowPeakCpuMemoryHeadroom);
    try_assert_eq!(
        running_item.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(running_item.priced_component, None);
    try_assert_eq!(
        running_item.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(running_item.guidance, None);
    Ok(())
}

#[test]
fn public_cost_delta_without_currency_binding_is_not_savings() -> std::io::Result<()> {
    let evidence = Ec2Evidence {
        current_instance_monthly: Some(1000),
        target_instance_monthly: Some(600),
        ..running()
    };
    let items = run_slice(
        &[subject(
            identity("i-unbound-currency"),
            "run-unbound-currency",
            evidence,
        )],
        &THRESHOLDS,
    );
    let item = first(&items)?;
    try_assert_eq!(item.check, CheckId::LowPeakCpuMemoryHeadroom);
    try_assert_eq!(item.evidence, evidence);
    try_assert_eq!(
        item.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(item.priced_component, None);
    try_assert_eq!(item.guidance, None);
    Ok(())
}

#[test]
fn stopped_public_call_rejects_then_recovers_without_stale_publication() -> std::io::Result<()> {
    let valid = subject(identity("i-stopped"), "stop-valid", stopped());
    let valid_items = run_slice(&[valid], &THRESHOLDS);
    try_assert_eq!(
        first(&valid_items)?.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(first(&valid_items)?.priced_component, None);
    try_assert_eq!(first(&valid_items)?.guidance, None);

    let missing_rate = subject(
        identity("i-stopped"),
        "stop-missing-rate",
        Ec2Evidence {
            attached_ebs_rate_per_gib_month: None,
            ..stopped()
        },
    );
    let rejected = run_slice(&[missing_rate], &THRESHOLDS);
    let rejected_item = first(&rejected)?;
    try_assert_eq!(
        rejected_item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
    try_assert_eq!(rejected_item.identity, identity("i-stopped"));
    try_assert_eq!(rejected_item.evidence_id, "stop-missing-rate");
    try_assert_eq!(rejected_item.billing_period, "2026-12");
    try_assert_eq!(
        rejected_item.reason,
        Some(NotAssessedReason::MissingAttachedCharge)
    );
    try_assert_eq!(rejected_item.priced_component, None);
    try_assert_eq!(rejected_item.guidance, None);

    let missing_scope = SubjectEvidence {
        evidence_id: "",
        ..valid
    };
    let rejected = run_slice(&[valid, missing_scope], &THRESHOLDS);
    try_assert_eq!(rejected.len(), 1);
    let rejected_item = first(&rejected)?;
    try_assert_eq!(
        rejected_item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    try_assert_eq!(rejected_item.identity, identity("i-stopped"));
    try_assert_eq!(rejected_item.evidence_id, "stop-valid");
    try_assert_eq!(rejected_item.billing_period, "2026-12");
    try_assert_eq!(
        rejected_item.reason,
        Some(NotAssessedReason::MissingDependencyScope)
    );
    try_assert_eq!(rejected_item.priced_component, None);
    try_assert_eq!(rejected_item.guidance, None);

    let recovered = run_slice(&[valid], &THRESHOLDS);
    try_assert_eq!(
        first(&recovered)?.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(
        first(&recovered)?.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(first(&recovered)?.priced_component, None);
    try_assert_eq!(first(&recovered)?.guidance, None);
    Ok(())
}

#[test]
fn low_peak_public_call_rejects_active_and_missing_window_then_recovers() -> std::io::Result<()> {
    let high_cpu = subject(
        identity("i-high-cpu"),
        "run-high-cpu",
        Ec2Evidence {
            peak_cpu_percent: Some(80),
            ..running()
        },
    );
    let high_memory = subject(
        identity("i-high-memory"),
        "run-high-memory",
        Ec2Evidence {
            peak_memory_percent: Some(80),
            ..running()
        },
    );
    try_assert!(run_slice(&[high_cpu, high_memory], &THRESHOLDS).is_empty());
    let valid = subject(identity("i-running"), "run-valid", running());
    let valid_items = run_slice(&[valid], &THRESHOLDS);
    try_assert_eq!(
        first(&valid_items)?.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(first(&valid_items)?.priced_component, None);
    try_assert_eq!(first(&valid_items)?.guidance, None);

    let missing_memory = subject(
        identity("i-running"),
        "run-missing-memory",
        Ec2Evidence {
            peak_memory_percent: None,
            ..running()
        },
    );
    let rejected = run_slice(&[missing_memory], &THRESHOLDS);
    let rejected_item = first(&rejected)?;
    try_assert_eq!(rejected.len(), 1);
    try_assert_eq!(
        rejected_item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent)
    );
    try_assert_eq!(rejected_item.identity, identity("i-running"));
    try_assert_eq!(rejected_item.evidence_id, "run-missing-memory");
    try_assert_eq!(rejected_item.billing_period, "2026-12");
    try_assert_eq!(
        rejected_item.reason,
        Some(NotAssessedReason::MissingMemoryPercent)
    );
    try_assert_eq!(rejected_item.priced_component, None);
    try_assert_eq!(rejected_item.guidance, None);

    let recovered_memory = run_slice(&[valid], &THRESHOLDS);
    try_assert_eq!(recovered_memory.len(), 1);
    try_assert_eq!(first(&recovered_memory)?.identity, identity("i-running"));
    try_assert_eq!(first(&recovered_memory)?.evidence_id, "run-valid");
    try_assert_eq!(
        first(&recovered_memory)?.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(first(&recovered_memory)?.priced_component, None);
    try_assert_eq!(first(&recovered_memory)?.guidance, None);

    let missing_window = subject(
        identity("i-running"),
        "run-missing-window",
        Ec2Evidence {
            observation_window_hours: None,
            ..running()
        },
    );
    let rejected = run_slice(&[missing_window], &THRESHOLDS);
    let rejected_item = first(&rejected)?;
    try_assert_eq!(
        rejected_item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    );
    try_assert_eq!(rejected_item.identity, identity("i-running"));
    try_assert_eq!(rejected_item.evidence_id, "run-missing-window");
    try_assert_eq!(rejected_item.billing_period, "2026-12");
    try_assert_eq!(
        rejected_item.reason,
        Some(NotAssessedReason::MissingObservationWindow)
    );
    try_assert_eq!(rejected_item.priced_component, None);
    try_assert_eq!(rejected_item.guidance, None);

    let active = subject(
        identity("i-running"),
        "run-active",
        Ec2Evidence {
            peak_cpu_percent: Some(80),
            ..running()
        },
    );
    try_assert!(run_slice(&[active], &THRESHOLDS).is_empty());

    let missing_scope = SubjectEvidence {
        billing_period: "",
        ..valid
    };
    let rejected = run_slice(&[valid, missing_scope], &THRESHOLDS);
    try_assert_eq!(rejected.len(), 1);
    let rejected_item = first(&rejected)?;
    try_assert_eq!(
        rejected_item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    try_assert_eq!(
        rejected_item.reason,
        Some(NotAssessedReason::MissingDependencyScope)
    );
    try_assert_eq!(rejected_item.identity, identity("i-running"));
    try_assert_eq!(rejected_item.evidence_id, "run-valid");
    try_assert_eq!(rejected_item.billing_period, "2026-12");
    try_assert_eq!(rejected_item.priced_component, None);

    let recovered = run_slice(&[valid], &THRESHOLDS);
    try_assert_eq!(
        first(&recovered)?.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(
        first(&recovered)?.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(first(&recovered)?.priced_component, None);
    try_assert_eq!(first(&recovered)?.guidance, None);
    Ok(())
}

#[test]
fn public_partial_account_scope_rejects_mixed_batches_without_account_collapse()
-> std::io::Result<()> {
    for (check, evidence) in [
        (CheckId::StoppedWithAttachedCharges, stopped()),
        (CheckId::LowPeakCpuMemoryHeadroom, running()),
    ] {
        let identity_a = Ec2ResourceIdentity {
            account: "111111111111",
            ..identity("i-shared")
        };
        let identity_b = Ec2ResourceIdentity {
            account: "222222222222",
            ..identity("i-shared")
        };
        let valid_a = subject(identity_a, "valid-a", evidence);
        let valid_b = subject(identity_b, "valid-b", evidence);

        let clean = run_slice(&[valid_a, valid_b], &THRESHOLDS);
        try_assert_eq!(clean.len(), 2);
        try_assert!(clean.iter().all(|item| {
            item.check == check
                && item.classification
                    == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
                && item.priced_component.is_none()
                && item.guidance.is_none()
        }));
        try_assert!(
            clean
                .iter()
                .any(|item| item.identity.account == "111111111111")
        );
        try_assert!(
            clean
                .iter()
                .any(|item| item.identity.account == "222222222222")
        );

        let missing_account = SubjectEvidence {
            identity: Ec2ResourceIdentity {
                account: "",
                ..identity_a
            },
            evidence_id: "missing-account",
            ..valid_a
        };
        for batch in [[valid_a, missing_account], [missing_account, valid_a]] {
            let rejected = run_slice(&batch, &THRESHOLDS);
            try_assert_eq!(rejected.len(), 1);
            let item = first(&rejected)?;
            try_assert_eq!(item.check, check);
            try_assert_eq!(item.identity, identity_a);
            try_assert_eq!(
                item.classification,
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
            );
            try_assert_eq!(item.priced_component, None);
            try_assert_eq!(item.guidance, None);
        }

        let ambiguous = run_slice(&[valid_a, valid_b, missing_account], &THRESHOLDS);
        try_assert_eq!(ambiguous.len(), 2);
        try_assert!(ambiguous.iter().all(|item| {
            item.classification
                == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
                && item.priced_component.is_none()
                && item.guidance.is_none()
        }));
        try_assert!(
            ambiguous
                .iter()
                .any(|item| item.identity.account == "111111111111")
        );
        try_assert!(
            ambiguous
                .iter()
                .any(|item| item.identity.account == "222222222222")
        );

        let recovered = run_slice(&[valid_a, valid_b], &THRESHOLDS);
        try_assert_eq!(recovered.len(), 2);
        try_assert!(recovered.iter().all(|item| {
            item.classification
                == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
                && item.priced_component.is_none()
                && item.guidance.is_none()
        }));
    }
    Ok(())
}

#[test]
fn public_thresholds_duplicates_and_protection_are_enforced() -> std::io::Result<()> {
    for gib in [9, 10, 11] {
        let evidence = Ec2Evidence {
            attached_ebs_gib: Some(gib),
            ..stopped()
        };
        let items = run_slice(
            &[subject(
                identity("i-threshold-stop"),
                "stop-threshold",
                evidence,
            )],
            &THRESHOLDS,
        );
        try_assert_eq!(
            first(&items)?.classification,
            Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
        );
    }

    for target in [901, 900, 899] {
        let evidence = Ec2Evidence {
            target_instance_monthly: Some(target),
            ..running()
        };
        let items = run_slice(
            &[subject(
                identity("i-threshold-run"),
                "run-threshold",
                evidence,
            )],
            &THRESHOLDS,
        );
        try_assert_eq!(
            first(&items)?.classification,
            Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
        );
    }

    for gib in [99, 100, 101] {
        let evidence = Ec2Evidence {
            attached_ebs_gib: Some(gib),
            attached_ebs_rate_per_gib_month: Some(1),
            attached_eip_monthly: None,
            ..stopped()
        };
        let items = run_slice(
            &[subject(
                identity("i-stopped-savings-boundary"),
                "stop-savings-boundary",
                evidence,
            )],
            &THRESHOLDS,
        );
        let item = first(&items)?;
        try_assert_eq!(item.evidence.attached_ebs_gib, Some(gib));
        try_assert_eq!(
            item.classification,
            Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
        );
        try_assert_eq!(item.reason, Some(NotAssessedReason::UnboundPriceEvidence));
        try_assert_eq!(item.priced_component, None);
        try_assert_eq!(item.guidance, None);
    }

    for peak_cpu in [9, 10, 11] {
        let evidence = Ec2Evidence {
            peak_cpu_percent: Some(peak_cpu),
            ..running()
        };
        let items = run_slice(
            &[subject(
                identity("i-cpu-threshold"),
                "run-cpu-threshold",
                evidence,
            )],
            &THRESHOLDS,
        );
        if peak_cpu <= THRESHOLDS.peak_cpu_max_percent {
            let item = first(&items)?;
            try_assert_eq!(item.check, CheckId::LowPeakCpuMemoryHeadroom);
            try_assert_eq!(item.evidence.peak_cpu_percent, Some(peak_cpu));
            try_assert_eq!(
                item.classification,
                Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
            );
            try_assert_eq!(item.priced_component, None);
            try_assert_eq!(item.guidance, None);
        } else {
            try_assert!(items.is_empty());
        }
    }

    let valid = subject(identity("i-duplicate"), "duplicate-evidence", running());
    let mut consumer = Ec2AssessmentConsumer::new();
    let duplicates = consumer.consume(&[valid, valid], &THRESHOLDS).to_vec();
    try_assert_eq!(consumer.current(), duplicates.as_slice());
    try_assert_eq!(duplicates.len(), 1);
    try_assert_eq!(
        first(&duplicates)?.check_id,
        "wec201.low_peak_cpu_memory_headroom"
    );
    try_assert_eq!(first(&duplicates)?.identity, identity("i-duplicate"));
    try_assert_eq!(first(&duplicates)?.evidence_id, "duplicate-evidence");
    try_assert_eq!(first(&duplicates)?.billing_period, "2026-12");
    try_assert_eq!(first(&duplicates)?.evidence, running());
    try_assert_eq!(
        first(&duplicates)?.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(
        first(&duplicates)?.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(first(&duplicates)?.priced_component, None);
    try_assert_eq!(first(&duplicates)?.savings, None);
    try_assert_eq!(first(&duplicates)?.guidance, None);

    for protection in [Protection::Protected, Protection::Retained] {
        let stopped_protected = subject(
            identity("i-protected-stop"),
            "protected-stop",
            Ec2Evidence {
                protection,
                ..stopped()
            },
        );
        let stopped_items = run_slice(&[stopped_protected], &THRESHOLDS);
        try_assert_eq!(
            first(&stopped_items)?.classification,
            Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
        );
        try_assert_eq!(first(&stopped_items)?.priced_component, None);
        try_assert_eq!(first(&stopped_items)?.guidance, None);

        let running_protected = subject(
            identity("i-protected-run"),
            "protected-run",
            Ec2Evidence {
                protection,
                ..running()
            },
        );
        let running_items = run_slice(&[running_protected], &THRESHOLDS);
        try_assert_eq!(
            first(&running_items)?.classification,
            Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
        );
        try_assert_eq!(first(&running_items)?.priced_component, None);
        try_assert_eq!(first(&running_items)?.guidance, None);
    }
    Ok(())
}

#[test]
fn public_consumer_repeats_exact_stopped_charge_witness_then_rejects_and_recovers()
-> std::io::Result<()> {
    let evidence = Ec2Evidence {
        attached_ebs_gib: Some(10),
        attached_ebs_rate_per_gib_month: Some(2),
        attached_eip_monthly: Some(1),
        ..stopped()
    };
    let valid = subject(
        identity("i-stopped-exact-witness"),
        "stop-exact-witness",
        evidence,
    );
    let mut consumer = Ec2AssessmentConsumer::new();

    let accepted = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(accepted.check_id, "wec201.stopped_with_attached_charges");
    try_assert_eq!(accepted.identity, identity("i-stopped-exact-witness"));
    try_assert_eq!(accepted.evidence_id, "stop-exact-witness");
    try_assert_eq!(accepted.billing_period, "2026-12");
    try_assert_eq!(accepted.evidence, evidence);
    try_assert_eq!(
        accepted.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(
        accepted.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(accepted.priced_component, None);
    try_assert_eq!(accepted.savings, None);
    try_assert_eq!(accepted.guidance, None);

    let repeated = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(repeated, accepted);
    try_assert_eq!(consumer.current(), &[accepted]);

    let missing_rate = subject(
        identity("i-stopped-exact-witness"),
        "stop-exact-witness-missing-rate",
        Ec2Evidence {
            attached_ebs_rate_per_gib_month: None,
            ..evidence
        },
    );
    let rejected = *first(consumer.consume(&[missing_rate], &THRESHOLDS))?;
    try_assert_eq!(rejected.identity, accepted.identity);
    try_assert_eq!(rejected.evidence_id, "stop-exact-witness-missing-rate");
    try_assert_eq!(
        rejected.evidence,
        Ec2Evidence {
            attached_ebs_rate_per_gib_month: None,
            ..evidence
        }
    );
    try_assert_eq!(
        rejected.classification,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
    );
    try_assert_eq!(
        rejected.reason,
        Some(NotAssessedReason::MissingAttachedCharge)
    );
    try_assert_eq!(rejected.priced_component, None);
    try_assert_eq!(rejected.savings, None);
    try_assert_eq!(rejected.guidance, None);
    try_assert_eq!(consumer.current(), &[rejected]);

    try_assert!(consumer.consume(&[], &THRESHOLDS).is_empty());
    try_assert!(consumer.current().is_empty());
    let recovered = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(recovered, accepted);
    try_assert_eq!(consumer.current(), &[accepted]);

    let duplicate = subject(
        identity("i-stopped-exact-witness"),
        "stop-exact-witness-other-evidence",
        evidence,
    );
    let duplicates = consumer.consume(&[valid, duplicate], &THRESHOLDS).to_vec();
    try_assert_eq!(duplicates.len(), 1);
    let duplicate_item = *first(&duplicates)?;
    try_assert_eq!(duplicate_item.identity, accepted.identity);
    try_assert_eq!(duplicate_item.evidence_id, "stop-exact-witness");
    try_assert_eq!(duplicate_item.evidence, evidence);
    try_assert_eq!(
        duplicate_item.classification,
        Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)
    );
    try_assert_eq!(duplicate_item.priced_component, None);
    try_assert_eq!(duplicate_item.savings, None);
    try_assert_eq!(duplicate_item.guidance, None);
    try_assert_eq!(consumer.current(), duplicates.as_slice());

    let recovered = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(recovered, accepted);
    Ok(())
}

#[test]
fn public_consumer_repeats_exact_low_cpu_witness_then_rejects_active_and_recovers()
-> std::io::Result<()> {
    let evidence = Ec2Evidence {
        peak_cpu_percent: Some(10),
        peak_memory_percent: Some(60),
        observation_window_hours: Some(1),
        current_instance_monthly: Some(200),
        target_instance_monthly: Some(100),
        target_instance_type: Some("m6i.large"),
        ..running()
    };
    let valid = subject(
        identity("i-running-exact-witness"),
        "run-exact-witness",
        evidence,
    );
    let mut consumer = Ec2AssessmentConsumer::new();

    let accepted = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(accepted.check_id, "wec201.low_peak_cpu_memory_headroom");
    try_assert_eq!(accepted.identity, identity("i-running-exact-witness"));
    try_assert_eq!(accepted.evidence_id, "run-exact-witness");
    try_assert_eq!(accepted.billing_period, "2026-12");
    try_assert_eq!(accepted.evidence, evidence);
    try_assert_eq!(
        accepted.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(
        accepted.reason,
        Some(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(accepted.priced_component, None);
    try_assert_eq!(accepted.savings, None);
    try_assert_eq!(accepted.guidance, None);

    let repeated = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(repeated, accepted);
    try_assert_eq!(consumer.current(), &[accepted]);

    let missing_window = subject(
        identity("i-running-exact-witness"),
        "run-exact-witness-missing-window",
        Ec2Evidence {
            observation_window_hours: None,
            ..evidence
        },
    );
    let rejected = *first(consumer.consume(&[missing_window], &THRESHOLDS))?;
    try_assert_eq!(rejected.identity, accepted.identity);
    try_assert_eq!(rejected.evidence_id, "run-exact-witness-missing-window");
    try_assert_eq!(
        rejected.evidence,
        Ec2Evidence {
            observation_window_hours: None,
            ..evidence
        }
    );
    try_assert_eq!(
        rejected.classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    );
    try_assert_eq!(rejected.priced_component, None);
    try_assert_eq!(rejected.savings, None);
    try_assert_eq!(rejected.guidance, None);
    try_assert_eq!(consumer.current(), &[rejected]);

    let not_cheaper = subject(
        identity("i-running-exact-witness"),
        "run-exact-witness-not-cheaper",
        Ec2Evidence {
            current_instance_monthly: Some(100),
            target_instance_monthly: Some(100),
            ..evidence
        },
    );
    try_assert!(consumer.consume(&[not_cheaper], &THRESHOLDS).is_empty());
    try_assert!(consumer.current().is_empty());
    let recovered = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(recovered, accepted);
    let more_expensive = subject(
        identity("i-running-exact-witness"),
        "run-exact-witness-more-expensive",
        Ec2Evidence {
            current_instance_monthly: Some(100),
            target_instance_monthly: Some(101),
            ..evidence
        },
    );
    try_assert!(consumer.consume(&[more_expensive], &THRESHOLDS).is_empty());
    try_assert!(consumer.current().is_empty());
    let recovered = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(recovered, accepted);

    let below_threshold = subject(
        identity("i-running-exact-witness"),
        "run-exact-witness-below-threshold",
        Ec2Evidence {
            peak_cpu_percent: Some(9),
            peak_memory_percent: Some(59),
            target_instance_monthly: Some(101),
            ..evidence
        },
    );
    let below = *first(consumer.consume(&[below_threshold], &THRESHOLDS))?;
    try_assert_eq!(below.check_id, "wec201.low_peak_cpu_memory_headroom");
    try_assert_eq!(below.evidence.peak_cpu_percent, Some(9));
    try_assert_eq!(below.evidence.peak_memory_percent, Some(59));
    try_assert_eq!(below.evidence.target_instance_monthly, Some(101));
    try_assert_eq!(
        below.classification,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    );
    try_assert_eq!(below.priced_component, None);
    try_assert_eq!(below.savings, None);
    try_assert_eq!(below.guidance, None);
    let recovered = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(recovered, accepted);

    for active_evidence in [
        Ec2Evidence {
            peak_cpu_percent: Some(11),
            ..evidence
        },
        Ec2Evidence {
            peak_memory_percent: Some(61),
            ..evidence
        },
    ] {
        let active = subject(
            identity("i-running-exact-witness"),
            "run-exact-witness-active-counterexample",
            active_evidence,
        );
        try_assert!(consumer.consume(&[active], &THRESHOLDS).is_empty());
        try_assert!(consumer.current().is_empty());
        let recovered = *first(consumer.consume(&[valid], &THRESHOLDS))?;
        try_assert_eq!(recovered, accepted);
    }

    let duplicate = subject(
        identity("i-running-exact-witness"),
        "run-exact-witness-other-evidence",
        evidence,
    );
    let duplicates = consumer.consume(&[valid, duplicate], &THRESHOLDS).to_vec();
    try_assert_eq!(duplicates.len(), 1);
    let duplicate_item = *first(&duplicates)?;
    try_assert_eq!(duplicate_item.identity, accepted.identity);
    try_assert_eq!(duplicate_item.evidence_id, "run-exact-witness");
    try_assert_eq!(duplicate_item.evidence, evidence);
    try_assert_eq!(
        duplicate_item.classification,
        Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)
    );
    try_assert_eq!(duplicate_item.priced_component, None);
    try_assert_eq!(duplicate_item.savings, None);
    try_assert_eq!(duplicate_item.guidance, None);
    try_assert_eq!(consumer.current(), duplicates.as_slice());

    let recovered = *first(consumer.consume(&[valid], &THRESHOLDS))?;
    try_assert_eq!(recovered, accepted);
    Ok(())
}
