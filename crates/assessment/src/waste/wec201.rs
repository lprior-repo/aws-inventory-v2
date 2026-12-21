//! wec201 — EC2 waste checks: stopped instances with attached charges, and
//! low peak CPU with memory headroom.
//!
//! Pure, deterministic, table-driven; no I/O. Utilization and attachment
//! quantities are evaluated here, but scalar costs are not bound to an
//! authoritative dated price quote. The public consumer therefore returns
//! `UnboundPriceEvidence` instead of publishing scalar-derived savings. A
//! hygiene flag alone never produces a billing claim; protection or retention
//! also blocks cleanup guidance.
//!
//! Each check ID is isolated: an instance only ever matches the check whose
//! required state it actually holds, and only its own evidence and priced
//! component are emitted.

#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

mod flux_core;

// The executable policy core below is also the Verus model. These specifications
// describe its checked arithmetic and string eligibility; they are not a parallel
// witness model.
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

    spec fn wec201_byte_at_spec(bytes: Seq<u8>, index: int) -> u8 {
        if 0 <= index < bytes.len() { bytes[index] } else { 0 }
    }

    spec fn wec201_whitespace_width_spec(bytes: Seq<u8>, index: int) -> int {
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
            return Err(NotAssessedReason::InvalidRate);
        }
        if ev.attached_ebs_gib.is_none() && ev.attached_eip_monthly.is_none() {
            return Err(NotAssessedReason::MissingAttachedCharge);
        }
        let ebs = match ev.attached_ebs_gib {
            Some(gib) => {
                if gib < 0 {
                    return Err(NotAssessedReason::InvalidQuantity);
                }
                match ev.attached_ebs_rate_per_gib_month {
                    None => return Err(NotAssessedReason::MissingAttachedCharge),
                    Some(rate) if rate < 0 => return Err(NotAssessedReason::InvalidRate),
                    Some(rate) => match checked_mul_spec(gib, rate) {
                        None => return Err(NotAssessedReason::ArithmeticOverflow),
                        Some(cost) => match checked_add_spec(0, cost) {
                            None => return Err(NotAssessedReason::ArithmeticOverflow),
                            Some(total) => total,
                        },
                    },
                }
            }
            None => 0,
        };
        let eip = match ev.attached_eip_monthly {
            Some(eip) => {
                if eip < 0 {
                    return Err(NotAssessedReason::InvalidRate);
                }
                eip
            }
            None => 0,
        };
        match checked_add_spec(ebs, eip) {
            Some(total) => Ok(total),
            None => Err(NotAssessedReason::ArithmeticOverflow),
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

    pub open spec fn classify_stopped_spec(
        ev: &Ec2Evidence,
        _t: &Thresholds,
    ) -> Classification {
        if ev.state != InstanceState::Stopped {
            return Classification::NotEligible;
        }
        if ev.attached_ebs_gib.is_none() && ev.attached_ebs_rate_per_gib_month.is_some() {
            return Classification::NotAssessed(NotAssessedReason::InvalidRate);
        }
        if ev.attached_ebs_gib.is_none() && ev.attached_eip_monthly.is_none() {
            return Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge);
        }
        if let Some(gib) = ev.attached_ebs_gib {
            if gib < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            match ev.attached_ebs_rate_per_gib_month {
                None => return Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge),
                Some(rate) if rate < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidRate),
                _ => (),
            }
        }
        if matches!(ev.attached_eip_monthly, Some(eip) if eip < 0) {
            return Classification::NotAssessed(NotAssessedReason::InvalidRate);
        }
        Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
    }

    pub open spec fn classify_low_peak_cpu_spec(
        ev: &Ec2Evidence,
        t: &Thresholds,
    ) -> Classification {
        if ev.state != InstanceState::Running {
            return Classification::NotEligible;
        }
        let peak_cpu = match ev.peak_cpu_percent {
            Some(value) => value,
            None => return Classification::NotAssessed(NotAssessedReason::MissingPeakCpu),
        };
        let peak_mem = match ev.peak_memory_percent {
            Some(value) => value,
            None => return Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent),
        };
        let window = match ev.observation_window_hours {
            Some(value) => value,
            None => return Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
        };
        let current = match ev.current_instance_monthly {
            Some(value) => value,
            None => return Classification::NotAssessed(NotAssessedReason::MissingCurrentCost),
        };
        let target = match ev.target_instance_monthly {
            Some(value) => value,
            None => return Classification::NotAssessed(NotAssessedReason::MissingTargetCost),
        };
        if proven_target_type_spec(ev).is_none() {
            return Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType);
        }
        if peak_cpu < 0 || peak_cpu > 100 || peak_mem < 0 || peak_mem > 100 || window <= 0 {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        if current < 0 || target < 0 {
            return Classification::NotAssessed(NotAssessedReason::InvalidRate);
        }
        if t.peak_cpu_max_percent < 0 || t.peak_cpu_max_percent > 100
            || t.memory_headroom_max_percent < 0 || t.memory_headroom_max_percent > 100
        {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        if peak_cpu > t.peak_cpu_max_percent || peak_mem > t.memory_headroom_max_percent {
            Classification::NotMatched
        } else {
            Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        ev: &Ec2Evidence,
        t: &Thresholds,
    ) -> Classification {
        let classification = match check {
            CheckId::StoppedWithAttachedCharges => classify_stopped_spec(ev, t),
            CheckId::LowPeakCpuMemoryHeadroom => classify_low_peak_cpu_spec(ev, t),
        };
        match classification {
            Classification::Priced { .. } | Classification::BelowThreshold { .. } =>
                Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence),
            other => other,
        }
    }
}

// =====================================================================
// Shared policy types and executable core. Verus verifies these same functions.
// =====================================================================

/// Stable check IDs — one per EC2 waste signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(Hash))]
pub enum CheckId {
    /// Stopped instance whose attached resources still bill monthly.
    StoppedWithAttachedCharges,
    /// Running instance whose peak CPU stays low with memory headroom.
    LowPeakCpuMemoryHeadroom,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::StoppedWithAttachedCharges => "wec201.stopped_with_attached_charges",
            CheckId::LowPeakCpuMemoryHeadroom => "wec201.low_peak_cpu_memory_headroom",
        }
    }
}

/// Evidence and decision contract for one stable EC2 policy ID.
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

/// Reviewed table of supported EC2 policy slices. The classifier uses the
/// same stable IDs; metadata never manufactures missing evidence or a charge.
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

/// EC2 lifecycle states this slice distinguishes.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceState {
    Running,
    Stopped,
}

/// Retention posture of the subject; retained or protected subjects never get
/// cleanup guidance.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Unprotected,
    Retained,
    Protected,
}

/// Proven per-instance evidence. All quantities are proven; absent means
/// unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ec2Evidence {
    pub state: InstanceState,
    pub protection: Protection,
    /// Attached EBS volume GiB when proven; `None` when not observed.
    pub attached_ebs_gib: Option<i128>,
    /// Scalar monthly per-GiB input; required whenever `attached_ebs_gib` is
    /// proven. It has no currency, source, date, volume type or zone binding,
    /// so it is not sufficient for a public cost or savings claim.
    pub attached_ebs_rate_per_gib_month: Option<i128>,
    /// Scalar monthly EIP input when an EIP is proven attached. It has no
    /// currency or dated quote binding and is not publishable as a charge.
    pub attached_eip_monthly: Option<i128>,
    /// Peak CPU utilization percent over the observation window, normalized by
    /// the meter; `None` when the window never delivered a sample.
    pub peak_cpu_percent: Option<i128>,
    /// Peak memory utilization percent over the same window.
    pub peak_memory_percent: Option<i128>,
    /// Observation window length in hours; must be strictly positive.
    pub observation_window_hours: Option<i128>,
    /// Scalar monthly cost of the current instance type; no quote binding.
    pub current_instance_monthly: Option<i128>,
    /// Scalar monthly cost of the target instance type; no quote binding.
    pub target_instance_monthly: Option<i128>,
    /// The proven target instance type used by downsize remediation guidance.
    /// Empty and whitespace-only names are not proven types.
    pub target_instance_type: Option<&'static str>,
}

/// Thresholds for the slice: the minimum monthly delta that flags, the peak
/// CPU ceiling (percent, 0..=100), and the peak memory headroom ceiling
/// (percent, 0..=100).
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    pub savings_threshold: i128,
    pub peak_cpu_max_percent: i128,
    pub memory_headroom_max_percent: i128,
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl Thresholds {
    /// Synthetic fixture: savings threshold 100/month, peak CPU ceiling 10%,
    /// peak memory ceiling 60%. Test and proof builds only; production callers
    /// supply resolved thresholds.
    pub const fn default_fixture() -> Self {
        Self {
            savings_threshold: 100,
            peak_cpu_max_percent: 10,
            memory_headroom_max_percent: 60,
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity (GiB, percent, window hours) or a threshold bound is
    /// out of range.
    InvalidQuantity,
    /// A resolved monthly rate or cost is negative.
    InvalidRate,
    /// A stopped instance has no proven attached charge source, or proven EBS
    /// GiB without a resolved per-GiB rate.
    MissingAttachedCharge,
    /// Peak CPU utilization was never observed.
    MissingPeakCpu,
    /// Peak memory utilization was never observed.
    MissingMemoryPercent,
    /// The observation window was not proven.
    MissingObservationWindow,
    /// The current instance monthly cost was not resolved.
    MissingCurrentCost,
    /// The target instance monthly cost was not resolved.
    MissingTargetCost,
    /// The target instance type was missing, empty, or whitespace-only.
    MissingTargetInstanceType,
    /// A required multiply/add/subtract would overflow i128.
    ArithmeticOverflow,
    /// Scalar price amounts have no binding to an authoritative dated quote.
    UnboundPriceEvidence,
    /// Repeated observations for a subject conflict, so neither can be trusted.
    DuplicateEvidence,
    /// The account, region, resource, evidence, or billing scope is not proven.
    MissingDependencyScope,
}

/// The outcome for one (check, instance) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly charge from the attached resources or downsize delta.
    Priced { monthly_savings: i128 },
    /// Delta computed but strictly below the flag threshold.
    BelowThreshold { delta: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Instance state does not match this check's required state.
    NotEligible,
    /// Utilization gates reject the instance: peak CPU or memory is above the
    /// configured ceiling, so there is no headroom to claim.
    NotMatched,
}

/// Raw monthly arithmetic for fixtures and proofs only; scalar input values
/// do not establish an authoritative AWS price quote.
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

/// Raw monthly arithmetic for fixtures and proofs only; scalar input values
/// do not establish same-currency, authoritative AWS price quotes.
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

/// Classify one instance against one check. Returns `NotEligible` when the
/// instance state does not match the check's required state, `NotMatched` when
/// the utilization gates reject it, and `NotAssessed` when required evidence
/// is missing or scalar costs lack a dated, currency-bound price quote. Raw
/// arithmetic thresholds alone never produce a public savings classification.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, t)))]
pub fn classify(check: CheckId, ev: &Ec2Evidence, t: &Thresholds) -> Classification {
    let classification = match check {
        CheckId::StoppedWithAttachedCharges => classify_stopped(ev, t),
        CheckId::LowPeakCpuMemoryHeadroom => classify_low_peak_cpu(ev, t),
    };
    match classification {
        Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
            Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
        }
        other => other,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_stopped_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_stopped_spec(ev, t)))]
fn classify_stopped(ev: &Ec2Evidence, t: &Thresholds) -> Classification {
    let _ = t;
    match flux_core::stopped_charge_status(
        ev.state == InstanceState::Stopped,
        ev.attached_ebs_gib.is_some(),
        ev.attached_ebs_gib.unwrap_or(0),
        ev.attached_ebs_rate_per_gib_month.is_some(),
        ev.attached_ebs_rate_per_gib_month.unwrap_or(0),
        ev.attached_eip_monthly.is_some(),
        ev.attached_eip_monthly.unwrap_or(0),
    ) {
        flux_core::MISSING_CHARGE => {
            return Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge);
        }
        flux_core::INVALID_RATE => {
            return Classification::NotAssessed(NotAssessedReason::InvalidRate);
        }
        flux_core::INVALID_QUANTITY => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        flux_core::VALID_CHARGES => (),
        flux_core::NOT_ELIGIBLE => return Classification::NotEligible,
        _ => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    }
    Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
}

#[cfg_attr(inventory_verus, verus_spec(byte => ensures
    byte == wec201_byte_at_spec(bytes@, index as int),
))]
fn wec201_byte_at(bytes: &[u8], index: usize) -> u8 {
    match bytes.get(index) {
        Some(&byte) => byte,
        None => 0,
    }
}

#[cfg_attr(inventory_verus, verus_spec(width => requires
    index < bytes.len(),
    ensures
        width == wec201_whitespace_width_spec(bytes@, index as int),
        index + width <= bytes.len(),
))]
fn wec201_whitespace_width(bytes: &[u8], index: usize) -> usize {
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

#[cfg_attr(inventory_verus, verus_spec(blank => ensures
    blank == wec201_blank_suffix(value.spec_bytes(), 0),
    value.spec_bytes().len() == 0 ==> blank,
))]
fn wec201_target_is_blank(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            wec201_blank_suffix(bytes@, 0) == wec201_blank_suffix(bytes@, index as int),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let width = wec201_whitespace_width(bytes, index);
        #[cfg(inventory_verus)]
        proof! {
            reveal_with_fuel(wec201_blank_suffix, 2);
            assert(wec201_blank_suffix(bytes@, index as int)
                == (width > 0 && wec201_blank_suffix(bytes@, index as int + width as int)));
        }
        if width == 0 {
            return false;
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_low_peak_cpu_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_low_peak_cpu_spec(ev, t)))]
fn classify_low_peak_cpu(ev: &Ec2Evidence, t: &Thresholds) -> Classification {
    let peak_cpu = ev.peak_cpu_percent.unwrap_or(0);
    let peak_mem = ev.peak_memory_percent.unwrap_or(0);
    let window = ev.observation_window_hours.unwrap_or(0);
    let current = ev.current_instance_monthly.unwrap_or(0);
    let target = ev.target_instance_monthly.unwrap_or(0);
    match flux_core::low_peak_cpu_status(
        ev.state == InstanceState::Running,
        ev.peak_cpu_percent.is_some(),
        peak_cpu,
        ev.peak_memory_percent.is_some(),
        peak_mem,
        ev.observation_window_hours.is_some(),
        window,
        ev.current_instance_monthly.is_some(),
        current,
        ev.target_instance_monthly.is_some(),
        target,
        proven_target_type(ev).is_some(),
        t.peak_cpu_max_percent,
        t.memory_headroom_max_percent,
    ) {
        flux_core::NOT_ELIGIBLE => return Classification::NotEligible,
        flux_core::MISSING_CPU => {
            return Classification::NotAssessed(NotAssessedReason::MissingPeakCpu);
        }
        flux_core::MISSING_MEMORY => {
            return Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent);
        }
        flux_core::MISSING_WINDOW => {
            return Classification::NotAssessed(NotAssessedReason::MissingObservationWindow);
        }
        flux_core::MISSING_CURRENT_COST => {
            return Classification::NotAssessed(NotAssessedReason::MissingCurrentCost);
        }
        flux_core::MISSING_TARGET_COST => {
            return Classification::NotAssessed(NotAssessedReason::MissingTargetCost);
        }
        flux_core::MISSING_TARGET_TYPE => {
            return Classification::NotAssessed(NotAssessedReason::MissingTargetInstanceType);
        }
        flux_core::INVALID_PERCENT_OR_WINDOW => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        flux_core::INVALID_COST => {
            return Classification::NotAssessed(NotAssessedReason::InvalidRate);
        }
        flux_core::INVALID_LIMIT => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        flux_core::OVER_LIMIT => return Classification::NotMatched,
        flux_core::WITHIN_LIMIT => (),
        _ => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    }
    Classification::NotAssessed(NotAssessedReason::UnboundPriceEvidence)
}

/// Fixture-only threshold arithmetic; not an authoritative price decision.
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

/// Stable cleanup guidance per check, blocked entirely when the subject is
/// retained or protected.
#[cfg(not(inventory_verus))]
const STOPPED_GUIDANCE: &str =
    "terminate the stopped instance and detach or delete every attached billed resource";
/// Cleanup guidance is blocked entirely when the subject is retained or
/// protected. Downsize guidance names the exact proven target instance type.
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

/// One observed subject fed to the slice.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ec2ResourceIdentity<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub resource_id: &'a str,
}

/// One observed subject, including the evidence provenance needed to bind a
/// result to the deployed resource and billing period that produced it.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectEvidence<'a> {
    pub identity: Ec2ResourceIdentity<'a>,
    pub evidence_id: &'a str,
    pub billing_period: &'a str,
    pub evidence: Ec2Evidence,
}

/// Component-level cost evidence for a successful classification.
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

/// One emitted assessment for the eligible check of one deployed resource.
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

/// Empty fields are unknown and therefore conservative wildcards. Matching
/// withholds possible subjects; it never rewrites or merges their identities.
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

/// Classify eligible check IDs only. Identical duplicate records collapse by
/// full account/region/kind/resource identity; conflicting evidence or
/// provenance invalidates that identity. A scope-incomplete partial identity
/// withholds every complete identity it can alias, without merging accounts.
/// Each result carries the original evidence, source reference, period and
/// exact priced component.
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
        // If a partial record aliases any complete record, the complete
        // record(s) below carry the not-assessed result; do not publish a
        // second, apparently independent item for the same possible subject.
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

/// Consumer-facing projection of one current EC2 policy result. This boundary
/// carries source identity and provenance separately from the policy result;
/// no currencyless scalar amount is promoted into savings.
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

/// Stateful snapshot consumer for live EC2 observations. Each call replaces the
/// previously visible assessment so rejected or absent evidence cannot leave
/// stale results available to report callers.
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

    /// Consume one complete observation snapshot, replacing the visible result
    /// set and retaining only independently materialized consumer fields.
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
                // This evidence shape has no dated, currency-bound quote;
                // scalar values cannot form a public component or savings.
                priced_component: None,
                // SubjectEvidence has no dated, currency-bound quote; its
                // scalar inputs cannot support any public savings amount.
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
