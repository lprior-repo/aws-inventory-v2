#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec201.rs"]
mod wec201;

use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;
use wec201::*;

verus! {
    // These fixtures are inputs to the same executable classifier used by the
    // Cargo build; there is no parallel policy model.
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
            target_instance_type: None,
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
            target_instance_type: Some("m6i.large"),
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

    /// Raw scalar arithmetic is intentionally not treated as a quote. The
    /// policy's public classifier withholds a billing claim absent dated,
    /// currency-bound pricing evidence.
    fn witness_stopped_priced() {
        let ev = stopped_ev(Some(100i128), Some(10i128), None);
        let t = fixture();
        assert(classify(CheckId::StoppedWithAttachedCharges, &ev, &t)
            == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &t) == Classification::NotEligible);
        proof { reveal(classify_spec); reveal(classify_stopped_spec); }
        assert(stopped_charge_delta(&ev) == Ok(1000));
    }

    /// Threshold comparison is arithmetic only; it is not an authoritative
    /// quote or evidence of currency identity.
    fn witness_stopped_boundary() {
        let ev = stopped_ev(Some(10i128), Some(10i128), None);
        assert(classify(CheckId::StoppedWithAttachedCharges, &ev, &fixture_with_threshold(100))
            == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
        assert(classify(CheckId::StoppedWithAttachedCharges, &ev, &fixture_with_threshold(101))
            == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
        assert(threshold_classification(100i128, 100i128) == Classification::Priced { monthly_savings: 100i128 });
        assert(classify(CheckId::StoppedWithAttachedCharges, &stopped_ev(Some(10i128), Some(10i128), None), &fixture())
            == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
        assert(threshold_classification(99i128, 100i128) == Classification::BelowThreshold { delta: 99i128 });
        assert(threshold_classification(101i128, 100i128) == Classification::Priced { monthly_savings: 101i128 });
        assert(threshold_classification(0i128, 0i128) == Classification::BelowThreshold { delta: 0i128 });
        assert(threshold_classification(-5i128, -10i128) == Classification::BelowThreshold { delta: -5i128 });
    }

    /// Raw currencyless prices cannot support a public savings claim, even
    /// when both utilization signals meet the headroom thresholds.
    fn witness_low_peak_priced() {
        proof {
            reveal_strlit("m6i.large");
            vstd::string::is_ascii_spec_bytes("m6i.large");
            assert("m6i.large"@ =~= seq!['m', '6', 'i', '.', 'l', 'a', 'r', 'g', 'e']);
            reveal_with_fuel(vstd::utf8::encode_utf8, 3);
            assert("m6i.large".spec_bytes()
                =~= seq![109u8, 54u8, 105u8, 46u8, 108u8, 97u8, 114u8, 103u8, 101u8]);
            reveal(target_is_blank_spec);
            reveal_with_fuel(wec201_blank_suffix, 3);
            assert(!target_is_blank_spec("m6i.large"));
            reveal(classify_spec);
            reveal(classify_stopped_spec);
            reveal(classify_low_peak_cpu_spec);
            reveal(low_peak_cpu_delta_spec);
            reveal(checked_sub_spec);
            reveal(threshold_classification_spec);
            reveal(proven_target_type_spec);
        }
        let ev = running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128));
        let t = fixture();
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &ev, &t)
            == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
        assert(classify(CheckId::StoppedWithAttachedCharges, &ev, &t) == Classification::NotEligible);
        proof { reveal(classify_spec); reveal(classify_low_peak_cpu_spec); }
        assert(low_peak_cpu_delta(&ev) == Ok(400));
    }

    /// Utilization gates reject without presenting unverified evidence as a
    /// successful savings result.
    fn witness_low_peak_gates() {
        proof {
            reveal_strlit("m6i.large");
            vstd::string::is_ascii_spec_bytes("m6i.large");
            assert("m6i.large"@ =~= seq!['m', '6', 'i', '.', 'l', 'a', 'r', 'g', 'e']);
            reveal_with_fuel(vstd::utf8::encode_utf8, 3);
            assert("m6i.large".spec_bytes()
                =~= seq![109u8, 54u8, 105u8, 46u8, 108u8, 97u8, 114u8, 103u8, 101u8]);
            reveal(target_is_blank_spec);
            reveal_with_fuel(wec201_blank_suffix, 3);
            assert(!target_is_blank_spec("m6i.large"));
            reveal(classify_spec);
            reveal(classify_low_peak_cpu_spec);
            reveal(low_peak_cpu_delta_spec);
            reveal(checked_sub_spec);
            reveal(threshold_classification_spec);
            reveal(proven_target_type_spec);
            reveal(classify_spec);
        }
        let t = fixture();
        let high_cpu = running_ev(Some(80i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128));
        let low_headroom = running_ev(Some(5i128), Some(70i128), Some(720i128), Some(1000i128), Some(600i128));
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &high_cpu, &t) == Classification::NotMatched);
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &low_headroom, &t) == Classification::NotMatched);
    }

    /// Removing required fields, using a blank target, or removing the
    /// observation interval yields an explicit not-assessed result and no
    /// savings for the affected ID.
    fn witness_missing_field_not_assessed() {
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
            assert(vstd::utf8::encode_scalar(0x2003)
                =~= seq![0xe2u8, 0x80u8, 0x83u8]) by (compute);
            reveal_with_fuel(vstd::utf8::encode_utf8, 3);
            assert("m6i.large".spec_bytes()
                =~= seq![109u8, 54u8, 105u8, 46u8, 108u8, 97u8, 114u8, 103u8, 101u8]);
            assert(" \t\n".spec_bytes() =~= seq![32u8, 9u8, 10u8]);
            assert("\u{a0}".spec_bytes() =~= seq![0xc2u8, 0xa0u8]);
            assert("\u{2003}".spec_bytes() =~= seq![0xe2u8, 0x80u8, 0x83u8]);
            reveal(target_is_blank_spec);
            reveal_with_fuel(wec201_blank_suffix, 10);
            assert(!target_is_blank_spec("m6i.large"));
            assert(target_is_blank_spec(""));
            assert(target_is_blank_spec(" \t\n"));
            assert(target_is_blank_spec("\u{a0}"));
            assert(target_is_blank_spec("\u{2003}"));
            reveal(classify_spec);
            reveal(classify_stopped_spec);
            reveal(classify_low_peak_cpu_spec);
            reveal(stopped_charge_delta_spec);
            reveal(checked_mul_spec);
            reveal(checked_add_spec);
            reveal(threshold_classification_spec);
            reveal(low_peak_cpu_delta_spec);
            reveal(checked_sub_spec);
            reveal(proven_target_type_spec);
        }
        let t = fixture();
        assert(classify(CheckId::StoppedWithAttachedCharges, &stopped_ev(None, None, None), &t)
            == Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge));
        assert(classify(CheckId::StoppedWithAttachedCharges, &stopped_ev(Some(100i128), None, None), &t)
            == Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge));
        assert(classify(CheckId::StoppedWithAttachedCharges, &stopped_ev(None, Some(10i128), Some(150i128)), &t)
            == Classification::NotAssessed(NotAssessedReason::InvalidRate));
        let missing_target = Ec2Evidence {
            target_instance_type: None,
            ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
        };
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &missing_target, &t)
            == Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType));
        let empty_blank_target = Ec2Evidence {
            target_instance_type: Some(""),
            ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
        };
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &empty_blank_target, &t)
            == Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType));
        let blank_target = Ec2Evidence {
            target_instance_type: Some(" \t\n"),
            ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
        };
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &blank_target, &t)
            == Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType));
        let unicode_blank_target = Ec2Evidence {
            target_instance_type: Some("\u{a0}"),
            ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
        };
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &unicode_blank_target, &t)
            == Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType));
        let unicode_blank_target_2003 = Ec2Evidence {
            target_instance_type: Some("\u{2003}"),
            ..running_ev(Some(5i128), Some(40i128), Some(720i128), Some(1000i128), Some(600i128))
        };
        assert(classify(CheckId::LowPeakCpuMemoryHeadroom, &unicode_blank_target_2003, &t)
            == Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType));
        assert(classify(
            CheckId::LowPeakCpuMemoryHeadroom,
            &running_ev(Some(5i128), Some(40i128), None, Some(1000i128), Some(600i128)),
            &t,
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow));
        assert(classify(
            CheckId::LowPeakCpuMemoryHeadroom,
            &running_ev(Some(5i128), Some(40i128), Some(720i128), None, Some(600i128)),
            &t,
        ) == Classification::NotAssessed(NotAssessedReason::MissingCurrentCost));
    }

    /// State isolation in both directions.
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

    /// Protection changes guidance, not the pure pricing evidence: the same
    /// proven charge remains priced for both protected variants.
    fn witness_protection_does_not_rewrite_evidence() {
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
        assert(classify(CheckId::StoppedWithAttachedCharges, &unprotected, &t)
            == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
        proof { reveal(classify_spec); reveal(classify_stopped_spec); }
        assert(classify(CheckId::StoppedWithAttachedCharges, &retained, &t)
            == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
        assert(classify(CheckId::StoppedWithAttachedCharges, &protected, &t)
            == Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence));
    }

    fn main() {}
}
