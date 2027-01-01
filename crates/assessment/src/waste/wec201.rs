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
        0 <= value && value <= 1000
    }

    pub open spec fn status_classification_spec(status: i32) -> Classification {
        match status {
            0 => Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge),
            1 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            2 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            3 | 10 => Classification::FindingUnpriced,
            4 => Classification::NotAssessed(NotAssessedReason::MissingPeakCpu),
            5 => Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent),
            6 => Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
            7 | 8 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            9 | 16 | 17 => Classification::NotMatched,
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
        flux_core::stopped_charge_status_spec(flux_core::StoppedChargeInputs {
            stopped: ev.state == InstanceState::Stopped,
            duration_present: ev.stopped_duration_hours.is_some(),
            duration: match ev.stopped_duration_hours { Some(value) => value, None => 0 },
            inventory_complete: ev.attachment_inventory_complete,
            ebs_present: match ev.attached_ebs_gib { Some(_) => true, None => false },
            gib: match ev.attached_ebs_gib { Some(value) => value, None => 0 },
            rate_present: match ev.attached_ebs_rate_per_gib_month { Some(_) => true, None => false },
            rate: match ev.attached_ebs_rate_per_gib_month { Some(value) => value, None => 0 },
            eip_present: match ev.attached_eip_monthly { Some(_) => true, None => false },
            eip: match ev.attached_eip_monthly { Some(value) => value, None => 0 },
        })
    }

    pub open spec fn low_peak_cpu_status_for_evidence_spec(
        ev: &Ec2Evidence,
        t: &Thresholds,
    ) -> i32 {
        flux_core::low_peak_cpu_status_spec(flux_core::LowPeakCpuInputs {
            running: ev.state == InstanceState::Running,
            cpu_present: ev.cpu_p95_tenths_percent.is_some(),
            cpu: match ev.cpu_p95_tenths_percent { Some(value) => value, None => 0 },
            memory_present: ev.memory_p95_tenths_percent.is_some(),
            memory: match ev.memory_p95_tenths_percent { Some(value) => value, None => 0 },
            window_present: ev.observation_window_hours.is_some(),
            window: match ev.observation_window_hours { Some(value) => value, None => 0 },
            current_present: ev.current_instance_monthly.is_some(),
            current: match ev.current_instance_monthly { Some(value) => value, None => 0 },
            target_present: ev.target_instance_monthly.is_some(),
            target: match ev.target_instance_monthly { Some(value) => value, None => 0 },
            target_type_present: proven_target_type_spec(ev).is_some(),
            cpu_limit: t.cpu_p95_max_tenths_percent,
            memory_limit: t.memory_p95_max_tenths_percent,
        })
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

}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(Hash))]
pub enum CheckId {
    StoppedWithAttachedCharges,

    LowPeakCpuMemoryHeadroom,
}

#[cfg(not(inventory_verus))]
labels! { CheckId(&self)
    StoppedWithAttachedCharges => "ec2.stopped_attached_charges",
    LowPeakCpuMemoryHeadroom => "ec2.low_peak_cpu_memory_headroom",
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
        aws_source: "EC2 instance and volume inventory; CUR or dated Price List evidence is required to establish billed price but is not carried by this input",
        evidence_and_units: "attached EBS GiB, scalar monthly EBS rate, and optional scalar monthly EIP amount; currency, quote provenance, and CUR line are not carried",
        threshold: "stopped more than 24 hours with attached charge evidence; scalar arithmetic remains unpriced without resource-bound billing or quote evidence",
        lookback: "current attachment inventory and stopped duration greater than 24 hours",
        exclusions: "running instances; instance compute charges; EBS amounts claimed separately; missing or unbound billing evidence; protected or retained data blocks cleanup guidance",
        priced_component: "none; scalar EBS/EIP amounts do not establish billed charges or savings",
        remediation: "owner reviews attached-resource retention; cleanup guidance does not assert a savings amount",
    },
    PolicySpec {
        id: CheckId::LowPeakCpuMemoryHeadroom,
        eligible_kind: "AWS::EC2::Instance",
        required_state: InstanceState::Running,
        aws_source: "CloudWatch CPU plus guest memory telemetry",
        evidence_and_units: "CPU and guest-memory p95 in tenths of a percent over a complete 30-day observation period",
        threshold: "CPU p95 <= 10% and memory p95 <= 25%",
        lookback: "complete 30 days",
        exclusions: "missing guest memory, incomplete metrics, SLO headroom and incompatible resize; no cost claim without verified quote",
        priced_component: "none; utilization is a hygiene signal and does not establish savings",
        remediation: "owner load-tests a compatible resize before changing instance type",
    },
];

#[cfg(not(inventory_verus))]
#[must_use]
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
    pub stopped_duration_hours: Option<i128>,
    pub attachment_inventory_complete: bool,
    pub protection: Protection,
    pub attached_ebs_gib: Option<i128>,
    pub attached_ebs_rate_per_gib_month: Option<i128>,
    pub attached_eip_monthly: Option<i128>,
    pub cpu_p95_tenths_percent: Option<i128>,
    pub memory_p95_tenths_percent: Option<i128>,
    pub observation_window_hours: Option<i128>,
    pub current_instance_monthly: Option<i128>,
    pub target_instance_monthly: Option<i128>,
    pub target_instance_type: Option<&'static str>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    pub cpu_p95_max_tenths_percent: i128,
    pub memory_p95_max_tenths_percent: i128,
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl Thresholds {
    #[must_use]
    pub const fn default_fixture() -> Self {
        Self {
            cpu_p95_max_tenths_percent: 100,
            memory_p95_max_tenths_percent: 250,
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

    DuplicateEvidence,

    MissingDependencyScope,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },

    FindingUnpriced,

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
            Some(present_total) => present_total,
            None => return Err(NotAssessedReason::ArithmeticOverflow),
        };
    }
    if let Some(eip) = ev.attached_eip_monthly {
        if eip < 0 {
            return Err(NotAssessedReason::InvalidRate);
        }
        total = match total.checked_add(eip) {
            Some(present_total) => present_total,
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
#[must_use]
pub fn classify(check: CheckId, ev: &Ec2Evidence, t: &Thresholds) -> Classification {
    let status = match check {
        CheckId::StoppedWithAttachedCharges => {
            let stopped = match ev.state {
                InstanceState::Stopped => true,
                InstanceState::Running => false,
            };
            let duration_present = ev.stopped_duration_hours.is_some();
            let duration = ev.stopped_duration_hours.unwrap_or_default();
            let inventory_complete = ev.attachment_inventory_complete;
            let ebs_present = ev.attached_ebs_gib.is_some();
            let gib = ev.attached_ebs_gib.unwrap_or_default();
            let rate_present = ev.attached_ebs_rate_per_gib_month.is_some();
            let rate = ev.attached_ebs_rate_per_gib_month.unwrap_or_default();
            let eip_present = ev.attached_eip_monthly.is_some();
            let eip = ev.attached_eip_monthly.unwrap_or_default();
            let inputs = flux_core::StoppedChargeInputs {
                stopped,
                duration_present,
                duration,
                inventory_complete,
                ebs_present,
                gib,
                rate_present,
                rate,
                eip_present,
                eip,
            };
            let result = flux_core::stopped_charge_status(inputs);
            #[cfg(inventory_verus)]
            proof! {
                assert(stopped == (ev.state == InstanceState::Stopped));
                assert(duration_present == ev.stopped_duration_hours.is_some());
                assert(duration == match ev.stopped_duration_hours { Some(value) => value, None => 0 });
                assert(inventory_complete == ev.attachment_inventory_complete);
                assert(ebs_present == match ev.attached_ebs_gib { Some(_) => true, None => false });
                assert(gib == match ev.attached_ebs_gib { Some(value) => value, None => 0 });
                assert(rate_present == match ev.attached_ebs_rate_per_gib_month { Some(_) => true, None => false });
                assert(rate == match ev.attached_ebs_rate_per_gib_month { Some(value) => value, None => 0 });
                assert(eip_present == match ev.attached_eip_monthly { Some(_) => true, None => false });
                assert(eip == match ev.attached_eip_monthly { Some(value) => value, None => 0 });
                assert(result == flux_core::stopped_charge_status_spec(
                    inputs,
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
            let target_type_present = proven_target_type(ev).is_some();
            let cpu_present = ev.cpu_p95_tenths_percent.is_some();
            let cpu = ev.cpu_p95_tenths_percent.unwrap_or_default();
            let memory_present = ev.memory_p95_tenths_percent.is_some();
            let memory = ev.memory_p95_tenths_percent.unwrap_or_default();
            let window_present = ev.observation_window_hours.is_some();
            let window = ev.observation_window_hours.unwrap_or_default();
            let current_present = ev.current_instance_monthly.is_some();
            let current = ev.current_instance_monthly.unwrap_or_default();
            let target_present = ev.target_instance_monthly.is_some();
            let target = ev.target_instance_monthly.unwrap_or_default();
            let cpu_limit = t.cpu_p95_max_tenths_percent;
            let memory_limit = t.memory_p95_max_tenths_percent;
            let inputs = flux_core::LowPeakCpuInputs {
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
            };
            let result = flux_core::low_peak_cpu_status(inputs);
            #[cfg(inventory_verus)]
            proof! {
                assert(running == (ev.state == InstanceState::Running));
                assert(cpu_present == match ev.cpu_p95_tenths_percent { Some(_) => true, None => false });
                assert(cpu == match ev.cpu_p95_tenths_percent { Some(value) => value, None => 0 });
                assert(memory_present == match ev.memory_p95_tenths_percent { Some(_) => true, None => false });
                assert(memory == match ev.memory_p95_tenths_percent { Some(value) => value, None => 0 });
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
                assert(cpu_limit == t.cpu_p95_max_tenths_percent);
                assert(memory_limit == t.memory_p95_max_tenths_percent);
                assert(result == flux_core::low_peak_cpu_status_spec(inputs)) by {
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
        3 | 10 => Classification::FindingUnpriced,
        4 => Classification::NotAssessed(NotAssessedReason::MissingPeakCpu),
        5 => Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent),
        6 => Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
        7 | 8 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        9 | 16 | 17 => Classification::NotMatched,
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
#[must_use]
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
#[must_use]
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
#[must_use]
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
fn partial_identities<'a>(
    complete: Ec2ResourceIdentity<'a>,
) -> impl Iterator<Item = Ec2ResourceIdentity<'a>> {
    [
        (false, false, true),
        (false, true, false),
        (false, true, true),
        (true, false, false),
        (true, false, true),
        (true, true, false),
        (true, true, true),
    ]
    .into_iter()
    .map(move |(account, region, resource_id)| Ec2ResourceIdentity {
        account: if account { "" } else { complete.account },
        region: if region { "" } else { complete.region },
        kind: complete.kind,
        resource_id: if resource_id {
            ""
        } else {
            complete.resource_id
        },
    })
}

#[cfg(not(inventory_verus))]
struct PartialScopes<'a> {
    observed: std::collections::HashSet<Ec2ResourceIdentity<'a>>,
    resolved: std::collections::HashSet<Ec2ResourceIdentity<'a>>,
}

#[cfg(not(inventory_verus))]
impl<'a> PartialScopes<'a> {
    fn try_new(subjects: &[SubjectEvidence<'a>]) -> Result<Self, super::batch::BatchError> {
        let mut observed = std::collections::HashSet::new();
        observed
            .try_reserve(subjects.len())
            .map_err(|_| super::batch::BatchError::Allocation)?;
        observed.extend(
            subjects
                .iter()
                .map(|subject| subject.identity)
                .filter(has_partial_identity),
        );
        let mut resolved = std::collections::HashSet::new();
        if !observed.is_empty() {
            resolved
                .try_reserve(observed.len())
                .map_err(|_| super::batch::BatchError::Allocation)?;
            for partial in subjects
                .iter()
                .filter(|subject| has_dependency_scope(subject))
                .flat_map(|subject| partial_identities(subject.identity))
                .filter(|partial| observed.contains(partial))
            {
                resolved.insert(partial);
            }
        }
        Ok(Self { observed, resolved })
    }

    fn make_ambiguous(&self, complete: Ec2ResourceIdentity<'a>) -> bool {
        !self.observed.is_empty()
            && partial_identities(complete).any(|partial| self.observed.contains(&partial))
    }
}

#[cfg(not(inventory_verus))]
fn invalidate(item: &mut WasteItem<'_>, reason: NotAssessedReason) {
    item.classification = Classification::NotAssessed(reason);
    item.reason = Some(reason);
    item.priced_component = None;
    item.guidance = None;
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn run_slice<'a>(subjects: &[SubjectEvidence<'a>], t: &Thresholds) -> Vec<WasteItem<'a>> {
    try_run_slice(subjects, t).unwrap_or_default()
}

#[cfg(not(inventory_verus))]
fn check_for_state(state: InstanceState) -> CheckId {
    match state {
        InstanceState::Stopped => CheckId::StoppedWithAttachedCharges,
        InstanceState::Running => CheckId::LowPeakCpuMemoryHeadroom,
    }
}

#[cfg(not(inventory_verus))]
fn handle_duplicate<'a>(
    entry: &mut (SubjectEvidence<'a>, bool, Option<usize>),
    subject: &SubjectEvidence<'a>,
    scope_missing: bool,
    scope_ambiguous: bool,
    items: &mut Vec<WasteItem<'a>>,
) {
    let (first, conflicted, item_index) = entry;
    if (scope_missing
        || scope_ambiguous
        || first.evidence != subject.evidence
        || first.evidence_id != subject.evidence_id
        || first.billing_period != subject.billing_period)
        && (!*conflicted || scope_missing || scope_ambiguous)
    {
        *conflicted = true;
        let reason = if scope_missing || scope_ambiguous || !has_dependency_scope(first) {
            NotAssessedReason::MissingDependencyScope
        } else {
            NotAssessedReason::DuplicateEvidence
        };
        match item_index.and_then(|index| items.get_mut(index)) {
            Some(item) => invalidate(item, reason),
            None => {
                *item_index = Some(items.len());
                items.push(WasteItem {
                    check: check_for_state(first.evidence.state),
                    identity: first.identity,
                    evidence_id: first.evidence_id,
                    billing_period: first.billing_period,
                    evidence: first.evidence,
                    classification: Classification::NotAssessed(reason),
                    reason: Some(reason),
                    priced_component: None,
                    guidance: None,
                });
            }
        }
    }
}

#[cfg(not(inventory_verus))]
fn classified_item<'a>(
    subject: &SubjectEvidence<'a>,
    check: CheckId,
    classification: Classification,
) -> WasteItem<'a> {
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
    WasteItem {
        check,
        identity: subject.identity,
        evidence_id: subject.evidence_id,
        billing_period: subject.billing_period,
        evidence: subject.evidence,
        classification,
        reason: match classification {
            Classification::NotAssessed(reason) => Some(reason),
            Classification::Priced { .. }
            | Classification::FindingUnpriced
            | Classification::NotEligible
            | Classification::NotMatched => None,
        },
        priced_component: component,
        guidance,
    }
}

#[cfg(not(inventory_verus))]
pub fn try_run_slice<'a>(
    subjects: &[SubjectEvidence<'a>],
    t: &Thresholds,
) -> Result<Vec<WasteItem<'a>>, super::batch::BatchError> {
    let mut seen: std::collections::HashMap<
        Ec2ResourceIdentity<'a>,
        (SubjectEvidence<'a>, bool, Option<usize>),
    > = std::collections::HashMap::new();
    let mut items: Vec<WasteItem<'a>> = super::batch::output(subjects.len(), 1)?;
    seen.try_reserve(subjects.len())
        .map_err(|_| super::batch::BatchError::Allocation)?;
    let partial_scopes = PartialScopes::try_new(subjects)?;
    for subject in subjects {
        if subject.identity.kind != "AWS::EC2::Instance" {
            continue;
        }
        let scope_missing = !has_dependency_scope(subject);

        if partial_scopes.resolved.contains(&subject.identity) {
            continue;
        }
        let scope_ambiguous = !scope_missing && partial_scopes.make_ambiguous(subject.identity);
        if let Some(entry) = seen.get_mut(&subject.identity) {
            handle_duplicate(entry, subject, scope_missing, scope_ambiguous, &mut items);
            continue;
        }
        let check = check_for_state(subject.evidence.state);
        let classification = if !scope_missing && !scope_ambiguous {
            classify(check, &subject.evidence, t)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        };
        let emits_item = !matches!(
            classification,
            Classification::NotEligible | Classification::NotMatched
        );
        seen.insert(
            subject.identity,
            (*subject, false, emits_item.then_some(items.len())),
        );
        if !emits_item {
            continue;
        }
        items.push(classified_item(subject, check, classification));
    }
    Ok(items)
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
    #[must_use]
    pub fn new() -> Self {
        Self {
            current: Vec::new(),
        }
    }

    #[must_use]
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
#[cfg(test)]
mod tests;
