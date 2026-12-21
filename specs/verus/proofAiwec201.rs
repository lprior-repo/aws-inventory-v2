#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec201.rs"]
mod wec201;

use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;
use wec201::*;

verus! {

macro_rules! assert_classification {
    ($check:expr, $ev:expr, $t:expr, $expected:expr $(,)?) => {{
        let ev = $ev;
        let t = $t;
        let result = classify($check, &ev, &t);
        proof! { assert(result == $expected); }
    }};
}

pub exec fn stopped_ev(gib: Option<i128>, rate: Option<i128>, eip: Option<i128>) -> (result:
    Ec2Evidence)
    ensures
        result.state == InstanceState::Stopped,
        result.attached_ebs_gib == gib,
        result.attached_ebs_rate_per_gib_month == rate,
        result.attached_eip_monthly == eip,
{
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
        target_instance_type: None,
    }
}

pub exec fn running_ev(
    cpu: Option<i128>,
    mem: Option<i128>,
    window: Option<i128>,
    cur: Option<i128>,
    tgt: Option<i128>,
) -> (result: Ec2Evidence)
    ensures
        result.state == InstanceState::Running,
        result.peak_cpu_percent == cpu,
        result.peak_memory_percent == mem,
        result.observation_window_hours == window,
        result.current_instance_monthly == cur,
        result.target_instance_monthly == tgt,
        result.target_instance_type == Some("m6i.large"),
{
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
        target_instance_type: Some("m6i.large"),
    }
}

pub exec fn fixture() -> (result: Thresholds)
    ensures
        result.savings_threshold == 100,
        result.peak_cpu_max_percent == 10,
        result.memory_headroom_max_percent == 60,
{
    Thresholds {
        savings_threshold: 100i128,
        peak_cpu_max_percent: 10i128,
        memory_headroom_max_percent: 60i128,
    }
}

pub exec fn fixture_with_threshold(threshold: i128) -> (result: Thresholds)
    ensures
        result.savings_threshold == threshold,
        result.peak_cpu_max_percent == 10,
        result.memory_headroom_max_percent == 60,
{
    Thresholds {
        savings_threshold: threshold,
        peak_cpu_max_percent: 10i128,
        memory_headroom_max_percent: 60i128,
    }
}

exec fn witness_stopped_priced() {
    let ev = stopped_ev(Some(100i128), Some(10i128), None);
    let t = fixture();
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        ev,
        t,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
    );
    assert_classification!(CheckId::LowPeakCpuMemoryHeadroom, ev, t, Classification::NotEligible);
}

exec fn witness_stopped_boundary() {
    let ev = stopped_ev(Some(10i128), Some(10i128), None);
    let threshold_100 = fixture_with_threshold(100i128);
    let threshold_101 = fixture_with_threshold(101i128);
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        ev,
        threshold_100,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
    );
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        ev,
        threshold_101,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
    );

    let stopped_case = stopped_ev(Some(10i128), Some(10i128), None);
    let default_threshold = fixture();
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        stopped_case,
        default_threshold,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
    );
}

exec fn witness_low_peak_priced() {
    proof {
        reveal_strlit("m6i.large");
        vstd::string::is_ascii_spec_bytes("m6i.large");
        assert("m6i.large"@ =~= seq!['m', '6', 'i', '.', 'l', 'a', 'r', 'g', 'e']);
        reveal_with_fuel(vstd::utf8::encode_utf8, 3);
        assert("m6i.large".spec_bytes() =~= seq![
            109u8,
            54u8,
            105u8,
            46u8,
            108u8,
            97u8,
            114u8,
            103u8,
            101u8,
        ]);
        reveal_with_fuel(wec201_blank_suffix, 3);
    }
    let ev = running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128));
    let t = fixture();
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        ev,
        t,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
    );
    assert_classification!(CheckId::StoppedWithAttachedCharges, ev, t, Classification::NotEligible);
}

exec fn witness_low_peak_gates() {
    proof {
        reveal_strlit("m6i.large");
        vstd::string::is_ascii_spec_bytes("m6i.large");
        assert("m6i.large"@ =~= seq!['m', '6', 'i', '.', 'l', 'a', 'r', 'g', 'e']);
        reveal_with_fuel(vstd::utf8::encode_utf8, 3);
        assert("m6i.large".spec_bytes() =~= seq![
            109u8,
            54u8,
            105u8,
            46u8,
            108u8,
            97u8,
            114u8,
            103u8,
            101u8,
        ]);
        reveal_with_fuel(wec201_blank_suffix, 3);
    }
    let t = fixture();
    let high_cpu = running_ev(
        Some(80i128),
        Some(40i128),
        Some(720i128),
        Some(1000i128),
        Some(600i128),
    );
    let low_headroom = running_ev(
        Some(5i128),
        Some(70i128),
        Some(720i128),
        Some(1000i128),
        Some(600i128),
    );
    let target_not_cheaper = running_ev(
        Some(5i128),
        Some(40i128),
        Some(720i128),
        Some(600i128),
        Some(600i128),
    );
    let target_more_expensive = running_ev(
        Some(5i128),
        Some(40i128),
        Some(720i128),
        Some(600i128),
        Some(601i128),
    );
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        high_cpu,
        t,
        Classification::NotMatched,
    );
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        low_headroom,
        t,
        Classification::NotMatched,
    );
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        target_not_cheaper,
        t,
        Classification::NotMatched,
    );
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        target_more_expensive,
        t,
        Classification::NotMatched,
    );
}

exec fn witness_missing_field_not_assessed() {
    proof {
        reveal_strlit("m6i.large");
        reveal_strlit("");
        reveal_strlit(" \t\n");
        reveal_strlit("\u{a0}");
        reveal_strlit("\u{2003}");
        vstd::string::is_ascii_spec_bytes("m6i.large");
        vstd::string::is_ascii_spec_bytes("");
        vstd::string::is_ascii_spec_bytes(" \t\n");
        assert("".spec_bytes() =~= seq![]);
        assert("m6i.large"@ =~= seq!['m', '6', 'i', '.', 'l', 'a', 'r', 'g', 'e']);
        assert(" \t\n"@ =~= seq![' ', '\t', '\n']);
        assert("\u{a0}"@ =~= seq!['\u{a0}']);
        assert("\u{2003}"@ =~= seq!['\u{2003}']);
        assert('\u{a0}' as u32 == 0xa0);
        assert('\u{2003}' as u32 == 0x2003);
        assert(vstd::utf8::encode_scalar(0xa0) =~= seq![0xc2u8, 0xa0u8]) by (compute);
        assert(vstd::utf8::encode_scalar(0x2003) =~= seq![0xe2u8, 0x80u8, 0x83u8]) by (compute);
        reveal_with_fuel(vstd::utf8::encode_utf8, 3);
        assert("m6i.large".spec_bytes() =~= seq![
            109u8,
            54u8,
            105u8,
            46u8,
            108u8,
            97u8,
            114u8,
            103u8,
            101u8,
        ]);
        assert(" \t\n".spec_bytes() =~= seq![32u8, 9u8, 10u8]);
        assert("\u{a0}".spec_bytes() =~= seq![0xc2u8, 0xa0u8]);
        assert("\u{2003}".spec_bytes() =~= seq![0xe2u8, 0x80u8, 0x83u8]);
        reveal_with_fuel(wec201_blank_suffix, 10);

    }
    let t = fixture();
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        stopped_ev(None, None, None),
        t,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge),
    );
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        stopped_ev(Some(100i128), None, None),
        t,
        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge),
    );
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        stopped_ev(None, Some(10i128), Some(150i128)),
        t,
        Classification::NotAssessed(NotAssessedReason::InvalidRate),
    );
    let missing_target = Ec2Evidence {
        target_instance_type: None,
        ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
    };
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        missing_target,
        t,
        Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType),
    );
    let empty_blank_target = Ec2Evidence {
        target_instance_type: Some(""),
        ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
    };
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        empty_blank_target,
        t,
        Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType),
    );
    let blank_target = Ec2Evidence {
        target_instance_type: Some(" \t\n"),
        ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
    };
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        blank_target,
        t,
        Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType),
    );
    let unicode_blank_target = Ec2Evidence {
        target_instance_type: Some("\u{a0}"),
        ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
    };
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        unicode_blank_target,
        t,
        Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType),
    );
    let unicode_blank_target_2003 = Ec2Evidence {
        target_instance_type: Some("\u{2003}"),
        ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
    };
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        unicode_blank_target_2003,
        t,
        Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType),
    );
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        running_ev(Some(5i128), Some(40i128), None, Some(1000i128), Some(600i128)),
        t,
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
    );
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        running_ev(Some(5i128), Some(40i128), Some(720i128), None, Some(600i128)),
        t,
        Classification::NotAssessed(NotAssessedReason::MissingCurrentCost),
    );
}

exec fn witness_wrong_state_not_eligible() {
    let t = fixture();
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128)),
        t,
        Classification::NotEligible,
    );
    assert_classification!(
        CheckId::LowPeakCpuMemoryHeadroom,
        stopped_ev(Some(100i128), Some(10i128), None),
        t,
        Classification::NotEligible,
    );
}

exec fn witness_protection_does_not_rewrite_evidence() {
    let t = fixture();
    let unprotected = stopped_ev(Some(100i128), Some(10i128), None);
    let retained = Ec2Evidence { protection: Protection::Retained, ..unprotected };
    let protected = Ec2Evidence { protection: Protection::Protected, ..unprotected };
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        unprotected,
        t,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
    );
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        retained,
        t,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
    );
    assert_classification!(
        CheckId::StoppedWithAttachedCharges,
        protected,
        t,
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
    );
}

fn main() {
}

}
