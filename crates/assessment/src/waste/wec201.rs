#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(not(inventory_verus))]
#[path = "wec201/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
verus! {
    #[path = "wec201/flux_core.rs"]
    mod flux_core;
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_mul_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
    }

    pub open spec fn checked_mul_spec(left: i128, right: i128) -> Option<i128> {
        if checked_mul_fits(left, right) {
            Some((left as int * right as int) as i128)
        } else {
            None
        }
    }

    pub open spec fn checked_add_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int + right as int
            && left as int + right as int <= i128::MAX as int
    }

    pub open spec fn checked_add_spec(left: i128, right: i128) -> Option<i128> {
        if checked_add_fits(left, right) {
            Some((left as int + right as int) as i128)
        } else {
            None
        }
    }

    pub open spec fn checked_sub_spec(left: i128, right: i128) -> Option<i128> {
        if i128::MIN as int <= left as int - right as int
            && left as int - right as int <= i128::MAX as int
        {
            Some((left as int - right as int) as i128)
        } else {
            None
        }
    }

    pub open spec fn optional_i128_value(value: Option<i128>) -> i128 {
        match value {
            Some(number) => number,
            None => 0,
        }
    }

    pub open spec fn valid_percent_spec(value: i128) -> bool {
        0 <= value && value <= 100
    }



    pub open spec fn status_classification_spec(status: i32) -> Classification {
        match status {
            0 => Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge),
            1 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            2 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            3 | 10 => Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
            4 => Classification::NotAssessed(NotAssessedReason::MissingPeakCpu),
            5 => Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent),
            6 => Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
            7 | 8 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            9 | 16 => Classification::NotMatched,
            11 => Classification::NotEligible,
            12 => Classification::NotAssessed(NotAssessedReason::MissingCurrentCost),
            13 => Classification::NotAssessed(NotAssessedReason::MissingTargetCost),
            14 => Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType),
            15 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            _ => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        ev: &Ec2Evidence,
        t: &Thresholds,
    ) -> Classification {
        let status = match check {
            CheckId::StoppedWithAttachedCharges => stopped_charge_status_for_evidence_spec(ev),
            CheckId::LowPeakCpuMemoryHeadroom => low_peak_cpu_status_for_evidence_spec(ev, t),
        };
        status_classification_spec(status)
    }

    pub open spec fn stopped_charge_status_for_evidence_spec(ev: &Ec2Evidence) -> i32 {
        flux_core::stopped_charge_status_spec(
            ev.state == InstanceState::Stopped,
            match ev.attached_ebs_gib { Some(_) => true, None => false },
            match ev.attached_ebs_gib { Some(value) => value, None => 0 },
            match ev.attached_ebs_rate_per_gib_month { Some(_) => true, None => false },
            match ev.attached_ebs_rate_per_gib_month { Some(value) => value, None => 0 },
            match ev.attached_eip_monthly { Some(_) => true, None => false },
            match ev.attached_eip_monthly { Some(value) => value, None => 0 },
        )
    }

    pub open spec fn low_peak_cpu_status_for_evidence_spec(
        ev: &Ec2Evidence,
        t: &Thresholds,
    ) -> i32 {
        flux_core::low_peak_cpu_status_spec(
            ev.state == InstanceState::Running,
            match ev.peak_cpu_percent { Some(_) => true, None => false },
            match ev.peak_cpu_percent { Some(value) => value, None => 0 },
            match ev.peak_memory_percent { Some(_) => true, None => false },
            match ev.peak_memory_percent { Some(value) => value, None => 0 },
            match ev.observation_window_hours { Some(_) => true, None => false },
            match ev.observation_window_hours { Some(value) => value, None => 0 },
            match ev.current_instance_monthly { Some(_) => true, None => false },
            match ev.current_instance_monthly { Some(value) => value, None => 0 },
            match ev.target_instance_monthly { Some(_) => true, None => false },
            match ev.target_instance_monthly { Some(value) => value, None => 0 },
            match proven_target_type_spec(ev) { Some(_) => true, None => false },
            t.peak_cpu_max_percent,
            t.memory_headroom_max_percent,
        )
    }

    pub open spec fn wec201_byte_at_spec(bytes: Seq<u8>, index: int) -> u8 {
        if 0 <= index < bytes.len() { bytes[index] } else { 0 }
    }

    pub open spec fn wec201_whitespace_width_spec(bytes: Seq<u8>, index: int) -> int {
        let first = wec201_byte_at_spec(bytes, index);
        let second = wec201_byte_at_spec(bytes, index + 1);
        let third = wec201_byte_at_spec(bytes, index + 2);
        if first == 0x20 || 0x09 <= first <= 0x0d {
            1
        } else if index + 1 < bytes.len() && first == 0xc2
            && (second == 0x85 || second == 0xa0) {
            2
        } else if index + 2 < bytes.len() && (
            (first == 0xe1 && second == 0x9a && third == 0x80)
            || (first == 0xe2 && second == 0x80
                && (0x80 <= third <= 0x8a || third == 0xa8 || third == 0xa9 || third == 0xaf))
            || (first == 0xe2 && second == 0x81 && third == 0x9f)
            || (first == 0xe3 && second == 0x80 && third == 0x80)
        ) {
            3
        } else {
            0
        }
    }

    pub open spec fn wec201_blank_suffix(bytes: Seq<u8>, start: int) -> bool
        decreases bytes.len() - start,
    {
        if 0 <= start < bytes.len() {
            let width = wec201_whitespace_width_spec(bytes, start);
            if width > 0 { wec201_blank_suffix(bytes, start + width) } else { false }
        } else {
            start == bytes.len()
        }
    }

    pub open spec fn target_is_blank_spec(value: &str) -> bool {
        wec201_blank_suffix(value.spec_bytes(), 0)
    }

    pub open spec fn proven_target_type_spec(ev: &Ec2Evidence) -> Option<&'static str> {
        match ev.target_instance_type {
            Some(target) if !target_is_blank_spec(target) => Some(target),
            _ => None,
        }
    }

    pub open spec fn stopped_charge_delta_spec(
        ev: &Ec2Evidence,
    ) -> Result<i128, NotAssessedReason> {
        if ev.attached_ebs_gib.is_none() && ev.attached_ebs_rate_per_gib_month.is_some() {
            Err(NotAssessedReason::InvalidRate)
        } else if ev.attached_ebs_gib.is_none() && ev.attached_eip_monthly.is_none() {
            Err(NotAssessedReason::MissingAttachedCharge)
        } else {
            match ev.attached_ebs_gib {
                Some(gib) if gib < 0 => Err(NotAssessedReason::InvalidQuantity),
                Some(gib) => match ev.attached_ebs_rate_per_gib_month {
                    None => Err(NotAssessedReason::MissingAttachedCharge),
                    Some(rate) if rate < 0 => Err(NotAssessedReason::InvalidRate),
                    Some(rate) => match checked_mul_spec(gib, rate) {
                        None => Err(NotAssessedReason::ArithmeticOverflow),
                        Some(cost) => match checked_add_spec(0, cost) {
                            None => Err(NotAssessedReason::ArithmeticOverflow),
                            Some(total) => stopped_charge_total_spec(ev, total),
                        },
                    },
                },
                None => stopped_charge_total_spec(ev, 0),
            }
        }
    }

    pub open spec fn stopped_charge_total_spec(
        ev: &Ec2Evidence,
        ebs: i128,
    ) -> Result<i128, NotAssessedReason> {
        match ev.attached_eip_monthly {
            Some(eip) if eip < 0 => Err(NotAssessedReason::InvalidRate),
            Some(eip) => match checked_add_spec(ebs, eip) {
                Some(total) => Ok(total),
                None => Err(NotAssessedReason::ArithmeticOverflow),
            },
            None => match checked_add_spec(ebs, 0) {
                Some(total) => Ok(total),
                None => Err(NotAssessedReason::ArithmeticOverflow),
            },
        }
    }

    pub open spec fn low_peak_cpu_delta_spec(
        ev: &Ec2Evidence,
    ) -> Result<i128, NotAssessedReason> {
        match (ev.current_instance_monthly, ev.target_instance_monthly) {
            (None, _) => Err(NotAssessedReason::MissingCurrentCost),
            (Some(_), None) => Err(NotAssessedReason::MissingTargetCost),
            (Some(current), Some(target)) => {
                if current < 0 || target < 0 {
                    Err(NotAssessedReason::InvalidRate)
                } else {
                    match checked_sub_spec(current, target) {
                        Some(delta) => Ok(delta),
                        None => Err(NotAssessedReason::ArithmeticOverflow),
                    }
                }
            }
        }
    }

    pub open spec fn threshold_classification_spec(
        delta: i128,
        threshold: i128,
    ) -> Classification {
        if delta > 0 && delta >= threshold {
            Classification::Priced { monthly_savings: delta }
        } else {
            Classification::BelowThreshold { delta }
        }
    }

}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(Hash))]
pub enum CheckId {
    StoppedWithAttachedCharges,

    LowPeakCpuMemoryHeadroom,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::StoppedWithAttachedCharges => "wec201.stopped_with_attached_charges",
            CheckId::LowPeakCpuMemoryHeadroom => "wec201.low_peak_cpu_memory_headroom",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub required_state: InstanceState,
    pub aws_source: &'static str,
    pub evidence_and_units: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub priced_component: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const POLICY_SPECS: [PolicySpec; 2] = [
    PolicySpec {
        id: CheckId::StoppedWithAttachedCharges,
        eligible_kind: "AWS::EC2::Instance",
        required_state: InstanceState::Stopped,
        aws_source: "EC2 DescribeInstances; DescribeVolumes/DescribeAddresses for attachments; dated, currency-matched Price List evidence required but not carried by this input",
        evidence_and_units: "instance state and attachment quantities from EC2 inventory; EBS GiB x scalar monthly rate and/or scalar monthly EIP charge. Currency, quote date/source, volume type and zone are not carried, so these scalars cannot establish AWS-billed cost",
        threshold: "positive monthly attachment charge at or above a configured currency-bound threshold; unavailable until dated quotes and threshold share a currency",
        lookback: "current inventory snapshot; monthly charge units",
        exclusions: "running or other states; absent attachment or rate evidence; negative quantities/rates; unbound price evidence; retention/protection blocks cleanup guidance",
        priced_component: "no priced component is emitted; scalar EBS/EIP arithmetic stays unpriced until bound to an authoritative dated quote for each charge",
        remediation: "review termination and detach/delete only the proven billed attachments",
    },
    PolicySpec {
        id: CheckId::LowPeakCpuMemoryHeadroom,
        eligible_kind: "AWS::EC2::Instance",
        required_state: InstanceState::Running,
        aws_source: "EC2 DescribeInstances; CloudWatch CPUUtilization and CloudWatch Agent memory metric; dated, currency-matched Price List evidence required but not carried by this input",
        evidence_and_units: "CloudWatch CPUUtilization and CloudWatch Agent memory utilization percent over the same positive observation_window_hours; scalar current and target monthly costs carry no quote source/date/currency",
        threshold: "peak CPU and memory utilization <= configured ceilings; positive monthly cost delta >= a same-currency threshold, unavailable until dated quotes and threshold are bound",
        lookback: "explicit positive observation_window_hours; CPU and memory peaks must cover that same interval",
        exclusions: "non-running state; missing or invalid metric/window/cost; either utilization gate exceeded; target cost not proven cheaper; unbound price evidence; retention/protection blocks cleanup guidance",
        priced_component: "no priced component is emitted; current and target scalar monthly costs remain unpriced until exact same-currency, dated authoritative quotes are bound",
        remediation: "review downsize to the specifically priced target instance type",
    },
];

#[cfg(not(inventory_verus))]
pub const fn policy_specs() -> &'static [PolicySpec; 2] {
    &POLICY_SPECS
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceState {
    Running,
    Stopped,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Unprotected,
    Retained,
    Protected,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ec2Evidence {
    pub state: InstanceState,
    pub protection: Protection,
    pub attached_ebs_gib: Option<i128>,
    pub attached_ebs_rate_per_gib_month: Option<i128>,
    pub attached_eip_monthly: Option<i128>,
    pub peak_cpu_percent: Option<i128>,
    pub peak_memory_percent: Option<i128>,
    pub observation_window_hours: Option<i128>,
    pub current_instance_monthly: Option<i128>,
    pub target_instance_monthly: Option<i128>,
    pub target_instance_type: Option<&'static str>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    pub savings_threshold: i128,
    pub peak_cpu_max_percent: i128,
    pub memory_headroom_max_percent: i128,
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl Thresholds {
    pub const fn default_fixture() -> Self {
        Self {
            savings_threshold: 100,
            peak_cpu_max_percent: 10,
            memory_headroom_max_percent: 60,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,

    InvalidRate,

    MissingAttachedCharge,

    MissingPeakCpu,

    MissingMemoryPercent,

    MissingObservationWindow,

    MissingCurrentCost,

    MissingTargetCost,

    MissingTargetInstanceType,

    ArithmeticOverflow,

    UnboundPriceEvidence,

    DuplicateEvidence,

    MissingDependencyScope,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },

    BelowThreshold { delta: i128 },

    NotAssessed(NotAssessedReason),

    NotEligible,

    NotMatched,
}

#[cfg(any(test, inventory_verus))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(stopped_charge_delta_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == stopped_charge_delta_spec(ev)))]
pub(crate) fn stopped_charge_delta(ev: &Ec2Evidence) -> Result<i128, NotAssessedReason> {
    if ev.attached_ebs_gib.is_none() && ev.attached_ebs_rate_per_gib_month.is_some() {
        return Err(NotAssessedReason::InvalidRate);
    }
    if ev.attached_ebs_gib.is_none() && ev.attached_eip_monthly.is_none() {
        return Err(NotAssessedReason::MissingAttachedCharge);
    }
    let mut total: i128 = 0;
    if let Some(gib) = ev.attached_ebs_gib {
        if gib < 0 {
            return Err(NotAssessedReason::InvalidQuantity);
        }
        let rate = match ev.attached_ebs_rate_per_gib_month {
            Some(rate) => rate,
            None => return Err(NotAssessedReason::MissingAttachedCharge),
        };
        if rate < 0 {
            return Err(NotAssessedReason::InvalidRate);
        }
        let cost = match gib.checked_mul(rate) {
            Some(cost) => cost,
            None => return Err(NotAssessedReason::ArithmeticOverflow),
        };
        total = match total.checked_add(cost) {
            Some(total) => total,
            None => return Err(NotAssessedReason::ArithmeticOverflow),
        };
    }
    if let Some(eip) = ev.attached_eip_monthly {
        if eip < 0 {
            return Err(NotAssessedReason::InvalidRate);
        }
        total = match total.checked_add(eip) {
            Some(total) => total,
            None => return Err(NotAssessedReason::ArithmeticOverflow),
        };
    }
    Ok(total)
}

#[cfg(any(test, inventory_verus))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(low_peak_cpu_delta_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == low_peak_cpu_delta_spec(ev)))]
pub(crate) fn low_peak_cpu_delta(ev: &Ec2Evidence) -> Result<i128, NotAssessedReason> {
    let current = match ev.current_instance_monthly {
        Some(value) => value,
        None => return Err(NotAssessedReason::MissingCurrentCost),
    };
    let target = match ev.target_instance_monthly {
        Some(value) => value,
        None => return Err(NotAssessedReason::MissingTargetCost),
    };
    if current < 0 || target < 0 {
        return Err(NotAssessedReason::InvalidRate);
    }
    match current.checked_sub(target) {
        Some(delta) => Ok(delta),
        None => Err(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, t)))]
pub fn classify(check: CheckId, ev: &Ec2Evidence, t: &Thresholds) -> Classification {
    let status = match check {
        CheckId::StoppedWithAttachedCharges => {
            let stopped = match ev.state {
                InstanceState::Stopped => true,
                InstanceState::Running => false,
            };
            let ebs_present = match ev.attached_ebs_gib {
                Some(_) => true,
                None => false,
            };
            let gib = match ev.attached_ebs_gib {
                Some(value) => value,
                None => 0,
            };
            let rate_present = match ev.attached_ebs_rate_per_gib_month {
                Some(_) => true,
                None => false,
            };
            let rate = match ev.attached_ebs_rate_per_gib_month {
                Some(value) => value,
                None => 0,
            };
            let eip_present = match ev.attached_eip_monthly {
                Some(_) => true,
                None => false,
            };
            let eip = match ev.attached_eip_monthly {
                Some(value) => value,
                None => 0,
            };
            let result = flux_core::stopped_charge_status(
                stopped,
                ebs_present,
                gib,
                rate_present,
                rate,
                eip_present,
                eip,
            );
            #[cfg(inventory_verus)]
            proof! {
                assert(stopped == (ev.state == InstanceState::Stopped));
                assert(ebs_present == match ev.attached_ebs_gib { Some(_) => true, None => false });
                assert(gib == match ev.attached_ebs_gib { Some(value) => value, None => 0 });
                assert(rate_present == match ev.attached_ebs_rate_per_gib_month { Some(_) => true, None => false });
                assert(rate == match ev.attached_ebs_rate_per_gib_month { Some(value) => value, None => 0 });
                assert(eip_present == match ev.attached_eip_monthly { Some(_) => true, None => false });
                assert(eip == match ev.attached_eip_monthly { Some(value) => value, None => 0 });
                assert(result == flux_core::stopped_charge_status_spec(
                    stopped,
                    ebs_present,
                    gib,
                    rate_present,
                    rate,
                    eip_present,
                    eip,
                )) by {
                    reveal(flux_core::stopped_charge_status_spec);
                }
                assert(result == stopped_charge_status_for_evidence_spec(ev)) by {
                    reveal(stopped_charge_status_for_evidence_spec);
                    reveal(flux_core::stopped_charge_status_spec);
                }
            }
            result
        }
        CheckId::LowPeakCpuMemoryHeadroom => {
            let running = match ev.state {
                InstanceState::Running => true,
                InstanceState::Stopped => false,
            };
            let target_type_present = match proven_target_type(ev) {
                Some(_) => true,
                None => false,
            };
            let cpu_present = match ev.peak_cpu_percent {
                Some(_) => true,
                None => false,
            };
            let cpu = match ev.peak_cpu_percent {
                Some(value) => value,
                None => 0,
            };
            let memory_present = match ev.peak_memory_percent {
                Some(_) => true,
                None => false,
            };
            let memory = match ev.peak_memory_percent {
                Some(value) => value,
                None => 0,
            };
            let window_present = match ev.observation_window_hours {
                Some(_) => true,
                None => false,
            };
            let window = match ev.observation_window_hours {
                Some(value) => value,
                None => 0,
            };
            let current_present = match ev.current_instance_monthly {
                Some(_) => true,
                None => false,
            };
            let current = match ev.current_instance_monthly {
                Some(value) => value,
                None => 0,
            };
            let target_present = match ev.target_instance_monthly {
                Some(_) => true,
                None => false,
            };
            let target = match ev.target_instance_monthly {
                Some(value) => value,
                None => 0,
            };
            let cpu_limit = t.peak_cpu_max_percent;
            let memory_limit = t.memory_headroom_max_percent;
            let result = flux_core::low_peak_cpu_status(
                running,
                cpu_present,
                cpu,
                memory_present,
                memory,
                window_present,
                window,
                current_present,
                current,
                target_present,
                target,
                target_type_present,
                cpu_limit,
                memory_limit,
            );
            #[cfg(inventory_verus)]
            proof! {
                assert(running == (ev.state == InstanceState::Running));
                assert(cpu_present == match ev.peak_cpu_percent { Some(_) => true, None => false });
                assert(cpu == match ev.peak_cpu_percent { Some(value) => value, None => 0 });
                assert(memory_present == match ev.peak_memory_percent { Some(_) => true, None => false });
                assert(memory == match ev.peak_memory_percent { Some(value) => value, None => 0 });
                assert(window_present == match ev.observation_window_hours { Some(_) => true, None => false });
                assert(window == match ev.observation_window_hours { Some(value) => value, None => 0 });
                assert(current_present == match ev.current_instance_monthly { Some(_) => true, None => false });
                assert(current == match ev.current_instance_monthly { Some(value) => value, None => 0 });
                assert(target_present == match ev.target_instance_monthly { Some(_) => true, None => false });
                assert(target == match ev.target_instance_monthly { Some(value) => value, None => 0 });
                assert(target_type_present == match proven_target_type_spec(ev) {
                    Some(_) => true,
                    None => false,
                }) by {
                    reveal(proven_target_type_spec);
                }
                assert(cpu_limit == t.peak_cpu_max_percent);
                assert(memory_limit == t.memory_headroom_max_percent);
                assert(result == flux_core::low_peak_cpu_status_spec(
                    running,
                    cpu_present,
                    cpu,
                    memory_present,
                    memory,
                    window_present,
                    window,
                    current_present,
                    current,
                    target_present,
                    target,
                    target_type_present,
                    cpu_limit,
                    memory_limit,
                )) by {
                    reveal(flux_core::low_peak_cpu_status_spec);
                }
                assert(result == low_peak_cpu_status_for_evidence_spec(ev, t)) by {
                    reveal(low_peak_cpu_status_for_evidence_spec);
                    reveal(flux_core::low_peak_cpu_status_spec);
                }
            }
            result
        }
    };
    let result = classification_from_status(status);
    #[cfg(inventory_verus)]
    proof! {
        assert(result == status_classification_spec(status));
        assert(status == match check {
            CheckId::StoppedWithAttachedCharges => stopped_charge_status_for_evidence_spec(ev),
            CheckId::LowPeakCpuMemoryHeadroom => low_peak_cpu_status_for_evidence_spec(ev, t),
        });
        assert(result == classify_spec(check, ev, t));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(status_classification_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == status_classification_spec(status)))]
fn classification_from_status(status: i32) -> Classification {
    match status {
        0 => Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge),
        1 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        2 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        3 | 10 => Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
        4 => Classification::NotAssessed(NotAssessedReason::MissingPeakCpu),
        5 => Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent),
        6 => Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
        7 | 8 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        9 | 16 => Classification::NotMatched,
        11 => Classification::NotEligible,
        12 => Classification::NotAssessed(NotAssessedReason::MissingCurrentCost),
        13 => Classification::NotAssessed(NotAssessedReason::MissingTargetCost),
        14 => Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType),
        15 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        _ => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(byte => ensures
    byte == wec201_byte_at_spec(bytes@, index as int),
))]
pub fn wec201_byte_at(bytes: &[u8], index: usize) -> u8 {
    match bytes.get(index) {
        Some(&byte) => byte,
        None => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(width => requires
    index < bytes.len(),
    ensures
        width == wec201_whitespace_width_spec(bytes@, index as int),
        index + width <= bytes.len(),
))]
pub fn wec201_whitespace_width(bytes: &[u8], index: usize) -> usize {
    let first = wec201_byte_at(bytes, index);
    if matches!(first, b'\t'..=b'\r' | b' ') {
        return 1;
    }
    let second_index = index.saturating_add(1);
    if first == 0xc2 && second_index < bytes.len() {
        return if matches!(wec201_byte_at(bytes, second_index), 0x85 | 0xa0) {
            2
        } else {
            0
        };
    }
    let third_index = index.saturating_add(2);
    if !matches!(first, 0xe1..=0xe3) || third_index >= bytes.len() {
        return 0;
    }
    match (
        first,
        wec201_byte_at(bytes, second_index),
        wec201_byte_at(bytes, third_index),
    ) {
        (0xe1, 0x9a, 0x80)
        | (0xe2, 0x80, 0x80..=0x8a | 0xa8 | 0xa9 | 0xaf)
        | (0xe2, 0x81, 0x9f)
        | (0xe3, 0x80, 0x80) => 3,
        _ => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(target_is_blank_spec))]
#[cfg_attr(inventory_verus, verus_spec(blank => ensures
    blank == wec201_blank_suffix(value.spec_bytes(), 0),
    value.spec_bytes().len() == 0 ==> blank,
))]
pub fn wec201_target_is_blank(value: &str) -> bool {
    #[cfg(inventory_verus)]
    proof! {
        vstd::utf8::encode_utf8_valid_utf8(value@);
    }
    let bytes = value.as_bytes();
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            bytes@ =~= value.spec_bytes(),
            wec201_blank_suffix(bytes@, 0) == wec201_blank_suffix(bytes@, index as int),
            decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let width = wec201_whitespace_width(bytes, index);
        #[cfg(inventory_verus)]
        proof! {
            assert(width == wec201_whitespace_width_spec(bytes@, index as int));
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal_with_fuel(wec201_blank_suffix, 2);
            assert(wec201_blank_suffix(bytes@, index as int)
                == (width > 0 && wec201_blank_suffix(bytes@, index as int + width as int)));
        }
        if width == 0 {
            #[cfg(inventory_verus)]
            proof! {
                assert(wec201_whitespace_width_spec(bytes@, index as int) == 0);
                assert(!wec201_blank_suffix(bytes@, index as int)) by {
                    reveal(wec201_blank_suffix);
                    reveal(wec201_whitespace_width_spec);
                }
                assert(wec201_blank_suffix(bytes@, 0) == false) by {
                    assert(wec201_blank_suffix(bytes@, 0)
                        == wec201_blank_suffix(bytes@, index as int));
                }
                assert(value.spec_bytes().len() > 0);
                assert(!wec201_blank_suffix(value.spec_bytes(), 0));
            }
            return false;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(width > 0);
            assert(index + width <= bytes.len());
            assert(index.saturating_add(width) == index + width);
            assert(wec201_blank_suffix(bytes@, index as int)
                == wec201_blank_suffix(bytes@, index as int + width as int));
        }
        index = index.saturating_add(width);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal_with_fuel(wec201_blank_suffix, 2);
        assert(wec201_blank_suffix(bytes@, index as int));
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(proven_target_type_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == proven_target_type_spec(ev)))]
fn proven_target_type(ev: &Ec2Evidence) -> Option<&'static str> {
    match ev.target_instance_type {
        Some(target) if !wec201_target_is_blank(target) => Some(target),
        _ => None,
    }
}

#[cfg(any(test, inventory_verus))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(threshold_classification_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_classification_spec(delta, threshold)))]
pub(crate) fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

#[cfg(not(inventory_verus))]
const STOPPED_GUIDANCE: &str =
    "terminate the stopped instance and detach or delete every attached billed resource";

#[cfg(not(inventory_verus))]
fn cleanup_guidance(check: CheckId, ev: &Ec2Evidence) -> Option<std::borrow::Cow<'static, str>> {
    if matches!(ev.protection, Protection::Retained | Protection::Protected) {
        return None;
    }
    match check {
        CheckId::StoppedWithAttachedCharges => Some(std::borrow::Cow::Borrowed(STOPPED_GUIDANCE)),
        CheckId::LowPeakCpuMemoryHeadroom => Some(std::borrow::Cow::Owned(format!(
            "downsize to {} because it is the cheaper instance type proven within the observed window",
            proven_target_type(ev)?
        ))),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ec2ResourceIdentity<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub resource_id: &'a str,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectEvidence<'a> {
    pub identity: Ec2ResourceIdentity<'a>,
    pub evidence_id: &'a str,
    pub billing_period: &'a str,
    pub evidence: Ec2Evidence,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricedComponent {
    StoppedAttachments {
        ebs_monthly: Option<i128>,
        eip_monthly: Option<i128>,
    },
    InstanceDownsize {
        current_monthly: i128,
        target_monthly: i128,
    },
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WasteItem<'a> {
    pub check: CheckId,
    pub identity: Ec2ResourceIdentity<'a>,
    pub evidence_id: &'a str,
    pub billing_period: &'a str,
    pub evidence: Ec2Evidence,
    pub classification: Classification,
    pub reason: Option<NotAssessedReason>,
    pub priced_component: Option<PricedComponent>,
    pub guidance: Option<std::borrow::Cow<'static, str>>,
}

#[cfg(not(inventory_verus))]
fn priced_component(check: CheckId, evidence: &Ec2Evidence) -> Option<PricedComponent> {
    match (check, evidence) {
        (CheckId::StoppedWithAttachedCharges, _) => {
            let ebs_monthly = match (
                evidence.attached_ebs_gib,
                evidence.attached_ebs_rate_per_gib_month,
            ) {
                (Some(gib), Some(rate)) => gib.checked_mul(rate),
                (None, None) => None,
                _ => return None,
            };
            Some(PricedComponent::StoppedAttachments {
                ebs_monthly,
                eip_monthly: evidence.attached_eip_monthly,
            })
        }
        (CheckId::LowPeakCpuMemoryHeadroom, _) => Some(PricedComponent::InstanceDownsize {
            current_monthly: evidence.current_instance_monthly?,
            target_monthly: evidence.target_instance_monthly?,
        }),
    }
}

#[cfg(not(inventory_verus))]
fn has_dependency_scope(subject: &SubjectEvidence<'_>) -> bool {
    !subject.identity.account.is_empty()
        && !subject.identity.region.is_empty()
        && !subject.identity.resource_id.is_empty()
        && !subject.evidence_id.is_empty()
        && !subject.billing_period.is_empty()
}

#[cfg(not(inventory_verus))]
fn has_partial_identity(identity: &Ec2ResourceIdentity<'_>) -> bool {
    identity.account.is_empty() || identity.region.is_empty() || identity.resource_id.is_empty()
}

#[cfg(not(inventory_verus))]
fn partial_identity_matches(
    partial: &Ec2ResourceIdentity<'_>,
    complete: &Ec2ResourceIdentity<'_>,
) -> bool {
    partial.kind == complete.kind
        && (partial.account.is_empty() || partial.account == complete.account)
        && (partial.region.is_empty() || partial.region == complete.region)
        && (partial.resource_id.is_empty() || partial.resource_id == complete.resource_id)
}

#[cfg(not(inventory_verus))]
fn has_ambiguous_scope(subjects: &[SubjectEvidence<'_>], subject: &SubjectEvidence<'_>) -> bool {
    subjects.iter().any(|other| {
        !has_dependency_scope(other)
            && has_partial_identity(&other.identity)
            && partial_identity_matches(&other.identity, &subject.identity)
    })
}

#[cfg(not(inventory_verus))]
fn has_complete_identity_match(
    subjects: &[SubjectEvidence<'_>],
    subject: &SubjectEvidence<'_>,
) -> bool {
    subjects.iter().any(|other| {
        has_dependency_scope(other) && partial_identity_matches(&subject.identity, &other.identity)
    })
}

#[cfg(not(inventory_verus))]
fn invalidate(item: &mut WasteItem<'_>, reason: NotAssessedReason) {
    item.classification = Classification::NotAssessed(reason);
    item.reason = Some(reason);
    item.priced_component = None;
    item.guidance = None;
}

#[cfg(not(inventory_verus))]
pub fn run_slice<'a>(subjects: &[SubjectEvidence<'a>], t: &Thresholds) -> Vec<WasteItem<'a>> {
    let mut seen: std::collections::HashMap<Ec2ResourceIdentity<'a>, (SubjectEvidence<'a>, bool)> =
        std::collections::HashMap::with_capacity(subjects.len());
    let mut items: Vec<WasteItem<'a>> = Vec::with_capacity(subjects.len());
    let has_ambiguous_scope_records = subjects.iter().any(|subject| {
        subject.identity.kind == "AWS::EC2::Instance"
            && !has_dependency_scope(subject)
            && has_partial_identity(&subject.identity)
    });
    for subject in subjects {
        if subject.identity.kind != "AWS::EC2::Instance" {
            continue;
        }
        let scope_missing = !has_dependency_scope(subject);

        if scope_missing
            && has_partial_identity(&subject.identity)
            && has_complete_identity_match(subjects, subject)
        {
            continue;
        }
        let scope_ambiguous =
            !scope_missing && has_ambiguous_scope_records && has_ambiguous_scope(subjects, subject);
        if let Some((first, conflicted)) = seen.get_mut(&subject.identity) {
            if (scope_missing
                || scope_ambiguous
                || first.evidence != subject.evidence
                || first.evidence_id != subject.evidence_id
                || first.billing_period != subject.billing_period)
                && (!*conflicted || scope_missing || scope_ambiguous)
            {
                *conflicted = true;
                if let Some(item) = items
                    .iter_mut()
                    .find(|item| item.identity == subject.identity)
                {
                    invalidate(
                        item,
                        if scope_missing || scope_ambiguous {
                            NotAssessedReason::MissingDependencyScope
                        } else {
                            NotAssessedReason::DuplicateEvidence
                        },
                    );
                }
            }
            continue;
        }
        seen.insert(subject.identity, (*subject, false));
        let check = match subject.evidence.state {
            InstanceState::Stopped => CheckId::StoppedWithAttachedCharges,
            InstanceState::Running => CheckId::LowPeakCpuMemoryHeadroom,
        };
        let classification = if !scope_missing && !scope_ambiguous {
            classify(check, &subject.evidence, t)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        };
        if matches!(
            classification,
            Classification::NotEligible | Classification::NotMatched
        ) {
            continue;
        }
        let is_priced = matches!(classification, Classification::Priced { .. });
        let component = if is_priced {
            priced_component(check, &subject.evidence)
        } else {
            None
        };
        let guidance = if is_priced {
            cleanup_guidance(check, &subject.evidence)
        } else {
            None
        };
        items.push(WasteItem {
            check,
            identity: subject.identity,
            evidence_id: subject.evidence_id,
            billing_period: subject.billing_period,
            evidence: subject.evidence,
            classification,
            reason: match classification {
                Classification::NotAssessed(reason) => Some(reason),
                _ => None,
            },
            priced_component: component,
            guidance,
        });
    }
    items
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ec2ConsumerItem<'a> {
    pub check_id: &'static str,
    pub identity: Ec2ResourceIdentity<'a>,
    pub evidence_id: &'a str,
    pub billing_period: &'a str,
    pub evidence: Ec2Evidence,
    pub classification: Classification,
    pub reason: Option<NotAssessedReason>,
    pub priced_component: Option<PricedComponent>,
    pub savings: Option<i128>,
    pub guidance: Option<&'static str>,
}

#[cfg(not(inventory_verus))]
pub struct Ec2AssessmentConsumer<'a> {
    current: Vec<Ec2ConsumerItem<'a>>,
}

#[cfg(not(inventory_verus))]
impl<'a> Ec2AssessmentConsumer<'a> {
    pub fn new() -> Self {
        Self {
            current: Vec::new(),
        }
    }

    pub fn current(&self) -> &[Ec2ConsumerItem<'a>] {
        &self.current
    }

    pub fn consume(
        &mut self,
        subjects: &[SubjectEvidence<'a>],
        thresholds: &Thresholds,
    ) -> &[Ec2ConsumerItem<'a>] {
        let policy_items = run_slice(subjects, thresholds);
        self.current = policy_items
            .into_iter()
            .map(|item| Ec2ConsumerItem {
                check_id: item.check.as_str(),
                identity: item.identity,
                evidence_id: item.evidence_id,
                billing_period: item.billing_period,
                evidence: item.evidence,
                classification: item.classification,
                reason: item.reason,

                priced_component: None,

                savings: None,
                guidance: None,
            })
            .collect();
        &self.current
    }
}

#[cfg(not(inventory_verus))]
impl Default for Ec2AssessmentConsumer<'_> {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(all(not(inventory_verus), kani))]
mod kani_proofs;

#[cfg(test)]
mod tests;
