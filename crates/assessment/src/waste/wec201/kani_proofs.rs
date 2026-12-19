//! Bounded proofs over the EC2 policy core and subject deduplication.

use super::{
    CheckId, Classification, Ec2Evidence, Ec2ResourceIdentity, InstanceState, NotAssessedReason,
    PricedComponent, Protection, SubjectEvidence, Thresholds, WasteItem, classify, run_slice,
    threshold_classification,
};

const T: Thresholds = Thresholds {
    savings_threshold: 100,
    peak_cpu_max_percent: 10,
    memory_headroom_max_percent: 60,
};

fn subject(evidence: Ec2Evidence) -> SubjectEvidence<'static> {
    SubjectEvidence {
        identity: Ec2ResourceIdentity {
            account: "123456789012",
            region: "us-east-1",
            kind: "AWS::EC2::Instance",
            resource_id: "i-0abc1234",
        },
        evidence_id: "kani-fixture",
        billing_period: "2026-12",
        evidence,
    }
}

fn stopped(gib: Option<i128>, rate: Option<i128>, eip: Option<i128>) -> Ec2Evidence {
    Ec2Evidence {
        state: InstanceState::Stopped,
        protection: Protection::Unprotected,
        attached_ebs_gib: gib,
        attached_ebs_rate_per_gib_month: rate,
        attached_eip_monthly: eip,
        peak_cpu_percent: None,
        peak_memory_percent: None,
        observation_window_hours: None,
        current_instance_monthly: None,
        target_instance_monthly: None,
    }
}

/// The production threshold function never prices a zero, loss, or value below
/// threshold; priced results carry exactly the input delta.
#[kani::proof]
#[kani::unwind(4)]
fn threshold_is_exact_on_either_side() {
    let delta: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(delta >= i128::MIN / 2 && delta <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    match threshold_classification(delta, threshold) {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings == delta);
            assert!(delta > 0 && delta >= threshold);
        }
        Classification::BelowThreshold { delta: actual } => {
            assert!(actual == delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => unreachable!(),
    }
}

/// Identical repeats collapse to one finding for a full deployed-resource
/// identity, retaining the concrete evidence and exact priced component.
#[kani::proof]
#[kani::unwind(8)]
fn identical_duplicate_evidence_emits_one_subject_finding() {
    let ev = stopped(Some(100), Some(10), None);
    let input = subject(ev);
    let subjects = [input, input];
    let items: Vec<WasteItem<'_>> = run_slice(&subjects, &T);
    assert!(items.len() == 1);
    assert!(items[0].check == CheckId::StoppedWithAttachedCharges);
    assert!(items[0].identity == input.identity);
    assert!(items[0].evidence_id == input.evidence_id);
    assert!(items[0].billing_period == input.billing_period);
    assert!(items[0].evidence == ev);
    assert!(items[0].classification == Classification::Priced { monthly_savings: 1000 });
    assert!(items[0].priced_component == Some(PricedComponent::StoppedAttachments {
        ebs_monthly: Some(1000), eip_monthly: None
    }));
    kani::cover!(items.len() == 1);
}

/// The running check emits one priced downsize finding only when its utilization
/// and cost evidence satisfies that check; a high-CPU nonmatch is filtered.
#[kani::proof]
#[kani::unwind(4)]
fn run_slice_filters_nonmatching_check_results() {
    let priced_subject = subject(running(Some(5), Some(40), Some(1000), Some(600)));
    let nonmatching_subject = subject(running(Some(80), Some(40), Some(1000), Some(600)));
    let priced = run_slice(&[priced_subject], &T);
    assert!(priced.len() == 1);
    assert!(priced[0].check == CheckId::LowPeakCpuMemoryHeadroom);
    assert!(priced[0].identity.kind == "AWS::EC2::Instance");
    assert!(priced[0].classification == Classification::Priced { monthly_savings: 400 });
    assert!(priced[0].priced_component == Some(PricedComponent::InstanceDownsize {
        current_monthly: 1000,
        target_monthly: 600,
    }));
    let nonmatching = run_slice(&[nonmatching_subject], &T);
    assert!(nonmatching.is_empty());
}

/// Conflicting repeated records cannot let a favorable first observation
/// survive: both findings become not-assessed and lose cleanup guidance.
#[kani::proof]
#[kani::unwind(8)]
fn conflicting_duplicate_evidence_invalidates_subject() {
    let priced = stopped(Some(100), Some(10), None);
    let active = Ec2Evidence {
        state: InstanceState::Running,
        ..priced
    };
    let input = subject(priced);
    let subjects = [input, SubjectEvidence { evidence: active, ..input }];
    let items = run_slice(&subjects, &T);
    assert!(items.len() == 1);
    for item in &items {
        assert!(item.identity == input.identity);
        assert!(item.priced_component.is_none());
        assert!(item.classification
            == Classification::NotAssessed(NotAssessedReason::DuplicateEvidence));
        assert!(item.guidance.is_none());
    }
    kani::cover!(items[0].classification
        == Classification::NotAssessed(NotAssessedReason::DuplicateEvidence));
}

/// Protection/retention only suppress guidance, while active counterexamples
/// and missing or malformed required evidence cannot retain priced output.
#[kani::proof]
#[kani::unwind(8)]
fn protection_retention_and_required_evidence_are_fail_closed() {
    let base = stopped(Some(100), Some(10), None);
    for protection in [Protection::Retained, Protection::Protected] {
        let ev = Ec2Evidence { protection, ..base };
        assert!(classify(CheckId::StoppedWithAttachedCharges, &ev, &T)
            == Classification::Priced { monthly_savings: 1000 });
        let items = run_slice(&[subject(ev)], &T);
        assert!(items[0].guidance.is_none());
    }

    let missing_rate = stopped(Some(100), None, None);
    let missing = classify(CheckId::StoppedWithAttachedCharges, &missing_rate, &T);
    assert!(missing
        == Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge));
    let active = Ec2Evidence { state: InstanceState::Running, ..base };
    assert!(classify(CheckId::StoppedWithAttachedCharges, &active, &T)
        == Classification::NotEligible);

    for window in [0, -1] {
        let invalid_window = Ec2Evidence {
            state: InstanceState::Running,
            protection: Protection::Unprotected,
            attached_ebs_gib: None,
            attached_ebs_rate_per_gib_month: None,
            attached_eip_monthly: None,
            peak_cpu_percent: Some(5),
            peak_memory_percent: Some(40),
            observation_window_hours: Some(window),
            current_instance_monthly: Some(1000),
            target_instance_monthly: Some(600),
        };
        assert!(classify(CheckId::LowPeakCpuMemoryHeadroom, &invalid_window, &T)
            == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }
    kani::cover!(missing == Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge));
}
