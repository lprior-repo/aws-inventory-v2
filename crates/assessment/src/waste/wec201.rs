#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StoppedWithAttachedCharges,
    LowPeakCpuMemoryHeadroom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceState {
    Running,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Unprotected,
    Retained,
    Protected,
}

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
    pub stopped_duration_hours: Option<i128>,
    pub attachment_inventory_complete: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Thresholds {
    pub savings_threshold: int,
    pub peak_cpu_max_percent: int,
    pub memory_headroom_max_percent: int,
}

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
    ArithmeticOverflow,
    MissingStoppedDuration,
    DuplicateEvidence,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: int },
    BelowThreshold { delta: int },
    NotAssessed(NotAssessedReason),
    NotEligible,
    NotMatched,
}

pub open spec fn stopped_delta(ev: Ec2Evidence) -> int {
    let ebs = match ev.attached_ebs_gib {
        Some(gib) => {
            let rate = match ev.attached_ebs_rate_per_gib_month {
                Some(r) => r as int,
                None => 0,
            };
            gib as int * rate
        }
        None => 0,
    };
    let eip = match ev.attached_eip_monthly {
        Some(p) => p as int,
        None => 0,
    };
    ebs + eip
}

pub open spec fn threshold_classification(delta: int, threshold: int) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

pub open spec fn guidance_allowed(p: Protection) -> bool {
    p == Protection::Unprotected
}

pub open spec fn classify(check: CheckId, ev: Ec2Evidence, t: Thresholds) -> Classification {
    match check {
        CheckId::StoppedWithAttachedCharges => {
            if ev.state != InstanceState::Stopped {
                Classification::NotEligible
            } else {
                match ev.stopped_duration_hours {
                    None => Classification::NotAssessed(NotAssessedReason::MissingStoppedDuration),
                    Some(hours) if hours < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    }
                    Some(hours) if hours <= 24 => Classification::NotEligible,
                    Some(_) if !ev.attachment_inventory_complete => {
                        Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
                    }
                    Some(_) => match (ev.attached_ebs_gib, ev.attached_eip_monthly) {
                        (None, None) => Classification::NotMatched,
                        (Some(gib), _) if gib < 0 => {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        }
                        (Some(_), _) => match ev.attached_ebs_rate_per_gib_month {
                            None => {
                                Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge)
                            }
                            Some(rate) if rate < 0 => {
                                Classification::NotAssessed(NotAssessedReason::InvalidRate)
                            }
                            Some(_) => match ev.attached_eip_monthly {
                                Some(eip) if eip < 0 => {
                                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                }
                                _ => threshold_classification(
                                    stopped_delta(ev),
                                    t.savings_threshold,
                                ),
                            },
                        },
                        (None, Some(eip)) => {
                            if eip < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidRate)
                            } else {
                                threshold_classification(stopped_delta(ev), t.savings_threshold)
                            }
                        }
                    },
                }
            }
        }
        CheckId::LowPeakCpuMemoryHeadroom => {
            if ev.state != InstanceState::Running {
                Classification::NotEligible
            } else {
                match (
                    ev.peak_cpu_percent,
                    ev.peak_memory_percent,
                    ev.observation_window_hours,
                    ev.current_instance_monthly,
                    ev.target_instance_monthly,
                ) {
                    (None, _, _, _, _) => {
                        Classification::NotAssessed(NotAssessedReason::MissingPeakCpu)
                    }
                    (_, None, _, _, _) => {
                        Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent)
                    }
                    (_, _, None, _, _) => {
                        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
                    }
                    (_, _, _, None, _) => {
                        Classification::NotAssessed(NotAssessedReason::MissingCurrentCost)
                    }
                    (_, _, _, _, None) => {
                        Classification::NotAssessed(NotAssessedReason::MissingTargetCost)
                    }
                    (Some(cpu), Some(mem), Some(window), Some(cur), Some(tgt)) => {
                        if cpu < 0 || cpu > 100 || mem < 0 || mem > 100 || window < 720 {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if cur < 0 || tgt < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidRate)
                        } else if t.peak_cpu_max_percent < 0
                            || t.peak_cpu_max_percent > 100
                            || t.memory_headroom_max_percent < 0
                            || t.memory_headroom_max_percent > 100
                        {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if cpu as int > t.peak_cpu_max_percent
                            || mem as int > t.memory_headroom_max_percent
                        {
                            Classification::NotMatched
                        } else {
                            threshold_classification(
                                cur as int - tgt as int,
                                t.savings_threshold,
                            )
                        }
                    }
                }
            }
        }
    }
}

pub open spec fn either_side(delta: int, threshold: int) -> bool {
    if delta > 0 && delta >= threshold {
        threshold_classification(delta, threshold) == Classification::Priced { monthly_savings: delta }
    } else {
        threshold_classification(delta, threshold) == Classification::BelowThreshold { delta }
    }
}

}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
pub enum InstanceState {
    Running,
    Stopped,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Unprotected,
    Retained,
    Protected,
}

#[cfg(not(inventory_verus))]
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
    pub stopped_duration_hours: Option<i128>,
    pub attachment_inventory_complete: bool,
}

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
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
    ArithmeticOverflow,
    MissingStoppedDuration,
    DuplicateEvidence,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
    NotMatched,
}

#[cfg(not(inventory_verus))]
pub fn stopped_charge_delta(ev: &Ec2Evidence) -> Result<i128, NotAssessedReason> {
    if ev.attached_ebs_gib.is_none() && ev.attached_eip_monthly.is_none() {
        return Err(NotAssessedReason::MissingAttachedCharge);
    }
    let mut total: i128 = 0;
    if let Some(gib) = ev.attached_ebs_gib {
        if gib < 0 {
            return Err(NotAssessedReason::InvalidQuantity);
        }
        let rate = ev
            .attached_ebs_rate_per_gib_month
            .ok_or(NotAssessedReason::MissingAttachedCharge)?;
        if rate < 0 {
            return Err(NotAssessedReason::InvalidRate);
        }
        let cost = gib
            .checked_mul(rate)
            .ok_or(NotAssessedReason::ArithmeticOverflow)?;
        total = total
            .checked_add(cost)
            .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    }
    if let Some(eip) = ev.attached_eip_monthly {
        if eip < 0 {
            return Err(NotAssessedReason::InvalidRate);
        }
        total = total
            .checked_add(eip)
            .ok_or(NotAssessedReason::ArithmeticOverflow)?;
    }
    Ok(total)
}

#[cfg(not(inventory_verus))]
pub fn low_peak_cpu_delta(ev: &Ec2Evidence) -> Result<i128, NotAssessedReason> {
    let current = ev
        .current_instance_monthly
        .ok_or(NotAssessedReason::MissingCurrentCost)?;
    let target = ev
        .target_instance_monthly
        .ok_or(NotAssessedReason::MissingTargetCost)?;
    if current < 0 || target < 0 {
        return Err(NotAssessedReason::InvalidRate);
    }
    current
        .checked_sub(target)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, ev: &Ec2Evidence, t: &Thresholds) -> Classification {
    match check {
        CheckId::StoppedWithAttachedCharges => classify_stopped(ev, t),
        CheckId::LowPeakCpuMemoryHeadroom => classify_low_peak_cpu(ev, t),
    }
}

#[cfg(not(inventory_verus))]
fn classify_stopped(ev: &Ec2Evidence, t: &Thresholds) -> Classification {
    if ev.state != InstanceState::Stopped {
        return Classification::NotEligible;
    }
    let hours = match ev.stopped_duration_hours {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingStoppedDuration),
    };
    if hours < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if hours <= 24 {
        return Classification::NotEligible;
    }
    if !ev.attachment_inventory_complete {
        return Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge);
    }
    if ev.attached_ebs_gib.is_none() && ev.attached_eip_monthly.is_none() {
        return Classification::NotMatched;
    }
    if let Some(gib) = ev.attached_ebs_gib {
        if gib < 0 {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        match ev.attached_ebs_rate_per_gib_month {
            None => return Classification::NotAssessed(NotAssessedReason::MissingAttachedCharge),
            Some(rate) if rate < 0 => {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            Some(_) => {}
        }
    }
    if ev.attached_eip_monthly.is_some_and(|eip| eip < 0) {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    match stopped_charge_delta(ev) {
        Ok(delta) => threshold_classification(delta, t.savings_threshold),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg(not(inventory_verus))]
fn classify_low_peak_cpu(ev: &Ec2Evidence, t: &Thresholds) -> Classification {
    if ev.state != InstanceState::Running {
        return Classification::NotEligible;
    }
    let peak_cpu = match ev.peak_cpu_percent {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingPeakCpu),
    };
    let peak_mem = match ev.peak_memory_percent {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingMemoryPercent),
    };
    let window = match ev.observation_window_hours {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
    };
    let current = match ev.current_instance_monthly {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingCurrentCost),
    };
    let target = match ev.target_instance_monthly {
        Some(v) => v,
        None => return Classification::NotAssessed(NotAssessedReason::MissingTargetCost),
    };
    if !(0..=100).contains(&peak_cpu) || !(0..=100).contains(&peak_mem) || window < 720 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if current < 0 || target < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if t.peak_cpu_max_percent < 0
        || t.peak_cpu_max_percent > 100
        || t.memory_headroom_max_percent < 0
        || t.memory_headroom_max_percent > 100
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if peak_cpu > t.peak_cpu_max_percent || peak_mem > t.memory_headroom_max_percent {
        return Classification::NotMatched;
    }
    match low_peak_cpu_delta(ev) {
        Ok(delta) => threshold_classification(delta, t.savings_threshold),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg(not(inventory_verus))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

#[cfg(not(inventory_verus))]
pub const STOPPED_GUIDANCE: &str =
    "terminate the stopped instance and detach or delete every attached billed resource";
#[cfg(not(inventory_verus))]
pub const LOW_PEAK_GUIDANCE: &str =
    "downsize to the cheaper instance type proven within the observed window";

#[cfg(not(inventory_verus))]
pub const fn cleanup_guidance(check: CheckId, ev: &Ec2Evidence) -> Option<&'static str> {
    if matches!(ev.protection, Protection::Retained | Protection::Protected) {
        return None;
    }
    Some(match check {
        CheckId::StoppedWithAttachedCharges => STOPPED_GUIDANCE,
        CheckId::LowPeakCpuMemoryHeadroom => LOW_PEAK_GUIDANCE,
    })
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectEvidence {
    pub subject_key: u64,
    pub evidence: Ec2Evidence,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WasteItem {
    pub check: CheckId,
    pub subject_key: u64,
    pub classification: Classification,
    pub guidance: Option<&'static str>,
}

#[cfg(not(inventory_verus))]
pub fn run_slice(subjects: &[SubjectEvidence], t: &Thresholds) -> Vec<WasteItem> {
    // None marks a subject whose rows disagree: it is reported, never priced.
    let mut resolved: std::collections::HashMap<u64, Option<Ec2Evidence>> =
        std::collections::HashMap::with_capacity(subjects.len());
    for subject in subjects {
        match resolved.entry(subject.subject_key) {
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(Some(subject.evidence));
            }
            std::collections::hash_map::Entry::Occupied(mut slot) => {
                if matches!(*slot.get(), Some(prev) if prev != subject.evidence) {
                    *slot.get_mut() = None;
                }
            }
        }
    }
    let mut emitted: std::collections::HashSet<u64> =
        std::collections::HashSet::with_capacity(resolved.len());
    let mut items: Vec<WasteItem> = Vec::with_capacity(resolved.len().saturating_mul(2));
    for subject in subjects {
        if !emitted.insert(subject.subject_key) {
            continue;
        }
        let evidence = resolved.get(&subject.subject_key).copied().flatten();
        for check in [
            CheckId::StoppedWithAttachedCharges,
            CheckId::LowPeakCpuMemoryHeadroom,
        ] {
            let (classification, guidance) = match evidence {
                Some(ev) => {
                    let classification = classify(check, &ev, t);
                    let guidance = match classification {
                        Classification::Priced { .. } => cleanup_guidance(check, &ev),
                        _ => None,
                    };
                    (classification, guidance)
                }
                None => (
                    Classification::NotAssessed(NotAssessedReason::DuplicateEvidence),
                    None,
                ),
            };
            items.push(WasteItem {
                check,
                subject_key: subject.subject_key,
                classification,
                guidance,
            });
        }
    }
    items
}
#[cfg(test)]
mod tests;

#[cfg(kani)]
#[path = "wec201/kani_proofs.rs"]
mod kani_proofs;
