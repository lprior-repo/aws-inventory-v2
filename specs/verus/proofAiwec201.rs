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
            stopped_duration_hours: Some(48),
            attachment_inventory_complete: true,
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
            stopped_duration_hours: None,
            attachment_inventory_complete: false,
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

    pub open spec fn fixture_with_threshold(threshold: int) -> Thresholds {
        Thresholds {
            savings_threshold: threshold,
            peak_cpu_max_percent: 10,
            memory_headroom_max_percent: 60,
        }
    }

    pub open spec fn threshold_spec(delta: int, threshold: int) -> Classification {
        if delta > 0 && delta >= threshold {
            Classification::Priced { monthly_savings: delta }
        } else {
            Classification::BelowThreshold { delta }
        }
    }

    pub open spec fn either_side_spec(delta: int, threshold: int) -> bool {
        if delta > 0 && delta >= threshold {
            threshold_spec(delta, threshold) == Classification::Priced { monthly_savings: delta }
        } else {
            threshold_spec(delta, threshold) == Classification::BelowThreshold { delta }
        }
    }

    proof fn witness_stopped_priced() {
        let ev = stopped_ev(Some(100), Some(10), None);
        let t = fixture();
        assert(classify(CheckId::StoppedWithAttachedCharges, ev, t)
            == Classification::Priced { monthly_savings: 1000 });
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, ev, t) == Classification::NotEligible);
        assert(guidance_allowed(ev.protection));
    }

    proof fn witness_stopped_boundary() {
        let ev = stopped_ev(Some(10), Some(10), None);
        assert(classify(CheckId::StoppedWithAttachedCharges, ev, fixture_with_threshold(100))
            == Classification::Priced { monthly_savings: 100 });
        assert(classify(CheckId::StoppedWithAttachedCharges, ev, fixture_with_threshold(101))
            == Classification::BelowThreshold { delta: 100 });
        assert(threshold_classification(100, 100) == Classification::Priced { monthly_savings: 100 });
        assert(threshold_classification(99, 100) == Classification::BelowThreshold { delta: 99 });
        assert(threshold_classification(101, 100) == Classification::Priced { monthly_savings: 101 });
        assert(threshold_classification(0, 0) == Classification::BelowThreshold { delta: 0 });
        assert(threshold_classification(-5, -10) == Classification::BelowThreshold { delta: -5 });
    }

    proof fn witness_low_peak_priced() {
        let ev = running_ev(Some(5), Some(40), Some(720), Some(1000), Some(600));
        let t = fixture();
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, ev, t)
            == Classification::Priced { monthly_savings: 400 });
        assert(classify(CheckId::StoppedWithAttachedCharges, ev, t) == Classification::NotEligible);
        assert(guidance_allowed(ev.protection));
    }

    proof fn witness_low_peak_gates() {
        let t = fixture();
        let high_cpu = running_ev(Some(80), Some(40), Some(720), Some(1000), Some(600));
        let low_headroom = running_ev(Some(5), Some(70), Some(720), Some(1000), Some(600));
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, high_cpu, t) == Classification::NotMatched);
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, low_headroom, t) == Classification::NotMatched);
    }

    proof fn witness_low_peak_boundary_units() {
        let t = fixture();
        let at_cpu = running_ev(Some(10), Some(60), Some(720), Some(1000), Some(600));
        let at_mem = running_ev(Some(10), Some(60), Some(720), Some(1000), Some(600));
        let over_cpu = running_ev(Some(11), Some(60), Some(720), Some(1000), Some(600));
        let over_mem = running_ev(Some(10), Some(61), Some(720), Some(1000), Some(600));
        let not_cheaper = running_ev(Some(10), Some(60), Some(720), Some(600), Some(700));
        let short_window = running_ev(Some(5), Some(40), Some(719), Some(1000), Some(600));
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, at_cpu, t)
            == Classification::Priced { monthly_savings: 400 });
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, at_mem, t)
            == Classification::Priced { monthly_savings: 400 });
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, over_cpu, t)
            == Classification::NotMatched);
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, over_mem, t)
            == Classification::NotMatched);
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, not_cheaper, t)
            == Classification::BelowThreshold { delta: -100 });
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, short_window, t)
            == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }

    proof fn witness_stopped_completeness_and_duration() {
        let t = fixture();
        let complete_empty = stopped_ev(None, None, None);
        let incomplete = Ec2Evidence {
            attachment_inventory_complete: false,
            ..stopped_ev(Some(100), Some(10), None)
        };
        let missing_duration = Ec2Evidence {
            stopped_duration_hours: None,
            ..stopped_ev(Some(100), Some(10), None)
        };
        let invalid_duration = Ec2Evidence {
            stopped_duration_hours: Some(-1 as i128),
            ..stopped_ev(Some(100), Some(10), None)
        };
        let day_duration = Ec2Evidence {
            stopped_duration_hours: Some(24),
            ..stopped_ev(Some(100), Some(10), None)
        };
        let above_day = Ec2Evidence {
            stopped_duration_hours: Some(25),
            ..stopped_ev(Some(10), Some(10), None)
        };
        assert(classify(CheckId::StoppedWithAttachedCharges, complete_empty, t)
            == Classification::NotMatched);
        assert(classify(CheckId::StoppedWithAttachedCharges, incomplete, t)
            == Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge));
        assert(classify(CheckId::StoppedWithAttachedCharges, missing_duration, t)
            == Classification::NotAssessed(NotAssessedReason::MissingStoppedDuration));
        assert(classify(CheckId::StoppedWithAttachedCharges, invalid_duration, t)
            == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
        assert(classify(CheckId::StoppedWithAttachedCharges, day_duration, t)
            == Classification::NotEligible);
        assert(classify(CheckId::StoppedWithAttachedCharges, above_day, t)
            == Classification::Priced { monthly_savings: 100 });
    }

    proof fn witness_missing_field_not_assessed() {
        let t = fixture();
        assert(classify(CheckId::StoppedWithAttachedCharges, stopped_ev(None, None, None), t)
            == Classification::NotMatched);
        assert(classify(CheckId::StoppedWithAttachedCharges, stopped_ev(Some(100), None, None), t)
            == Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge));
        assert(classify(
            CheckId::LowPeakCpuMemoryHeadroom,
            running_ev(Some(5), Some(40), None, Some(1000), Some(600)),
            t,
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow));
    }

    proof fn witness_wrong_state_not_eligible() {
        let t = fixture();
        assert(classify(
            CheckId::StoppedWithAttachedCharges,
            running_ev(Some(5), Some(40), Some(720), Some(1000), Some(600)),
            t,
        ) == Classification::NotEligible);
        assert(classify(
            CheckId::LowPeakCpuMemoryHeadroom,
            stopped_ev(Some(100), Some(10), None),
            t,
        ) == Classification::NotEligible);
    }

    proof fn witness_threshold_either_side_symbolic() {
        assert(forall|delta: int, threshold: int| either_side_spec(delta, threshold));
    }

    proof fn witness_spec_matches_production() {
        assert(threshold_spec(100, 100) == threshold_classification(100, 100));
        assert(threshold_spec(99, 100) == threshold_classification(99, 100));
        assert(threshold_spec(101, 100) == threshold_classification(101, 100));
        assert(threshold_spec(0, 0) == threshold_classification(0, 0));
        assert(threshold_spec(-5, -10) == threshold_classification(-5, -10));
    }

    proof fn witness_protection_blocks_guidance() {
        let t = fixture();
        let unprotected = stopped_ev(Some(100), Some(10), None);
        let retained = Ec2Evidence {
            protection: Protection::Retained,
            ..unprotected
        };
        let protected = Ec2Evidence {
            protection: Protection::Protected,
            ..unprotected
        };
        assert(guidance_allowed(unprotected.protection));
        assert(!guidance_allowed(retained.protection));
        assert(!guidance_allowed(protected.protection));
        assert(classify(CheckId::StoppedWithAttachedCharges, retained, t)
            == Classification::Priced { monthly_savings: 1000 });
        assert(classify(CheckId::StoppedWithAttachedCharges, protected, t)
            == Classification::Priced { monthly_savings: 1000 });
    }

    fn main() {}
}
