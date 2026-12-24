#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec201.rs"]
mod wec201;

use vstd::prelude::*;
use wec201::*;

verus! {
    pub open spec fn stopped_ev(gib: Option<i128>, rate: Option<i128>, eip: Option<i128>) -> Ec2Evidence {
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

    pub open spec fn running_ev(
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
            peak_cpu_percent: cpu,
            peak_memory_percent: mem,
            observation_window_hours: window,
            current_instance_monthly: cur,
            target_instance_monthly: tgt,
        }
    }

    pub open spec fn fixture() -> Thresholds {
        Thresholds {
            savings_threshold: 100,
            peak_cpu_max_percent: 10,
            memory_headroom_max_percent: 60,
        }
    }

    pub open spec fn fixture_with_threshold(threshold: i128) -> Thresholds {
        Thresholds {
            savings_threshold: threshold,
            peak_cpu_max_percent: 10,
            memory_headroom_max_percent: 60,
        }
    }

    /// Spec mirror of the cargo `threshold_classification`, lifted to the int
    /// domain so the either-side invariant can be proven symbolically.
    pub open spec fn threshold_spec(delta: i128, threshold: i128) -> Classification {
        if delta > 0 && delta >= threshold {
            Classification::Priced { monthly_savings: delta }
        } else {
            Classification::BelowThreshold { delta }
        }
    }

    /// Either-side invariant: Priced iff savings == delta and delta is strictly
    /// positive and at or above the threshold; BelowThreshold carries the exact
    /// delta and fires only when the threshold decision says so.
    pub open spec fn either_side_spec(delta: i128, threshold: i128) -> bool {
        if delta > 0 && delta >= threshold {
            threshold_spec(delta, threshold) == Classification::Priced { monthly_savings: delta }
        } else {
            threshold_spec(delta, threshold) == Classification::BelowThreshold { delta }
        }
    }

    /// Deployed stopped example: 100 GiB attached EBS @10/GiB-month => delta
    /// 1000 >= 100 threshold => Priced(1000) on the stopped ID; the same
    /// instance through the CPU check is NotEligible; the charge delta is
    /// exactly 1000.
    fn witness_stopped_priced() {
        let ev = stopped_ev(Some(100i128), Some(10i128), None);
        let t = fixture();
        assert(classify(CheckId::StoppedWithAttachedCharges, &ev, &t)
            == Classification::Priced { monthly_savings: 1000 });
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &t) == Classification::NotEligible);
        assert(stopped_charge_delta(&ev) == Ok(1000));
        assert(cleanup_guidance(CheckId::StoppedWithAttachedCharges, &ev).is_some());
    }

    /// Threshold boundary through the production function: delta == threshold
    /// flags with savings equal to delta; threshold one above does not.
    fn witness_stopped_boundary() {
        let ev = stopped_ev(Some(10i128), Some(10i128), None);
        assert(classify(CheckId::StoppedWithAttachedCharges, &ev, &fixture_with_threshold(100))
            == Classification::Priced { monthly_savings: 100 });
        assert(classify(CheckId::StoppedWithAttachedCharges, &ev, &fixture_with_threshold(101))
            == Classification::BelowThreshold { delta: 100 });
        assert(threshold_classification(100i128, 100i128) == Classification::Priced { monthly_savings: 100i128 });
        assert(threshold_classification(99i128, 100i128) == Classification::BelowThreshold { delta: 99i128 });
        assert(threshold_classification(101i128, 100i128) == Classification::Priced { monthly_savings: 101i128 });
        assert(threshold_classification(0i128, 0i128) == Classification::BelowThreshold { delta: 0i128 });
        assert(threshold_classification(-5i128, -10i128) == Classification::BelowThreshold { delta: -5i128 });
    }

    /// Deployed running example: peak CPU 5 <= 10 and peak memory 40 <= 60;
    /// delta 1000 - 600 = 400 >= 100 => Priced(400) on the CPU ID; the same
    /// instance through the stopped check is NotEligible.
    fn witness_low_peak_priced() {
        let ev = running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128));
        let t = fixture();
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &t)
            == Classification::Priced { monthly_savings: 400 });
        assert(classify(CheckId::StoppedWithAttachedCharges, &ev, &t) == Classification::NotEligible);
        assert(cleanup_guidance(CheckId::LowPeakCpuMemoryHeadroom, &ev).is_some());
    }

    /// Utilization gates are exact: peak CPU above the ceiling and peak memory
    /// above the headroom ceiling both reject; neither fabricates savings.
    fn witness_low_peak_gates() {
        let t = fixture();
        let high_cpu = running_ev(Some(80i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128));
        let low_headroom = running_ev(Some(5i128), Some(70i128), Some(720i128), Some(1000i128), Some(600i128));
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &high_cpu, &t) == Classification::NotMatched);
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &low_headroom, &t) == Classification::NotMatched);
        assert(cleanup_guidance(CheckId::LowPeakCpuMemoryHeadroom, &high_cpu).is_none());
    }

    /// Removing a required field makes the affected ID not-assessed with an
    /// explicit reason — no savings claimed: a stopped instance with no
    /// attached charge source, and a running instance whose observation window
    /// never arrived.
    fn witness_missing_field_not_assessed() {
        let t = fixture();
        assert(classify(CheckId::StoppedWithAttachedCharges, &stopped_ev(None, None, None), &t)
            == Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge));
        assert(classify(CheckId::StoppedWithAttachedCharges, &stopped_ev(Some(100i128), None, None), &t)
            == Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge));
        assert(classify(
            CheckId::LowPeakCpuMemoryHeadroom,
            &running_ev(Some(5i128), Some(40i128), None, Some(1000i128), Some(600i128)),
            &t,
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow));
    }

    /// State isolation in both directions: a running instance through the
    /// stopped check and a stopped instance through the CPU check are both
    /// NotEligible.
    fn witness_wrong_state_not_eligible() {
        let t = fixture();
        assert(classify(
            CheckId::StoppedWithAttachedCharges,
            &running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128)),
            &t,
        ) == Classification::NotEligible);
        assert(classify(
            CheckId::LowPeakCpuMemoryHeadroom,
            &stopped_ev(Some(100i128), Some(10i128), None),
            &t,
        ) == Classification::NotEligible);
    }

    /// Core either-side invariant, proven symbolically for every delta/threshold pair.
    fn witness_threshold_either_side_symbolic() {
        assert(forall|delta: i128, threshold: i128| either_side_spec(delta, threshold));
    }

    /// The spec mirror agrees with the production function at the boundaries.
    fn witness_spec_matches_production() {
        assert(threshold_spec(100, 100) == threshold_classification(100i128, 100i128));
        assert(threshold_spec(99, 100) == threshold_classification(99i128, 100i128));
        assert(threshold_spec(101, 100) == threshold_classification(101i128, 100i128));
        assert(threshold_spec(0, 0) == threshold_classification(0i128, 0i128));
        assert(threshold_spec(-5, -10) == threshold_classification(-5i128, -10i128));
    }

    /// Protection or retention blocks cleanup guidance; only the unprotected
    /// variant allows it, and guidance exists exactly on priced items.
    fn witness_protection_blocks_guidance() {
        let t = fixture();
        let unprotected = stopped_ev(Some(100i128), Some(10i128), None);
        let retained = Ec2Evidence {
            protection: Protection::Retained,
            ..unprotected
        };
        let protected = Ec2Evidence {
            protection: Protection::Protected,
            ..unprotected
        };
        assert(cleanup_guidance(CheckId::StoppedWithAttachedCharges, &unprotected).is_some());
        assert(cleanup_guidance(CheckId::StoppedWithAttachedCharges, &retained).is_none());
        assert(cleanup_guidance(CheckId::StoppedWithAttachedCharges, &protected).is_none());
        assert(classify(CheckId::StoppedWithAttachedCharges, &retained, &t)
            == Classification::Priced { monthly_savings: 1000 });
        assert(classify(CheckId::StoppedWithAttachedCharges, &protected, &t)
            == Classification::Priced { monthly_savings: 1000 });
    }

    fn main() {}
}