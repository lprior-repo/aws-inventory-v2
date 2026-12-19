//! webs01 — EBS waste checks: `unattached volume` and `detached stale provisioned
//! IOPS`.
//!
//! Pure, deterministic, table-driven; no I/O. Two independent check IDs share one
//! evidenced signal (the EC2 volume state and the observed unattached duration) but
//! never share a priced component:
//!
//! | ID | Eligible kind | AWS source / units | Evidenced signal | Threshold / lookback | Priced component |
//! |---|---|---|---|---|---|
//! | `webs01.unattached_volume` | any EBS volume in evidenced `available` state | `ec2:DescribeVolumes` state + `CreateTime`; GiB-month | `state = available` plus `unattached_days` observation | `unattached_days >= 7` | `provisioned_gib * storage_rate_per_gib_month` |
//! | `webs01.detached_stale_iops` | evidenced `available` volume with provisioned IOPS above its type's free baseline | `ec2:DescribeVolumes` state; IOPS-month | `state = available` plus `unattached_days` plus proven `provisioned_iops` | `unattached_days >= 14` | `(provisioned_iops - free_baseline) * iops_rate_per_unit_month` |
//!
//! Exclusions: a volume whose evidenced state is `in-use` is not eligible; an
//! unknown state or a missing observation interval is not assessed. A
//! retention-locked volume still prices its waste but emits no cleanup guidance.
//! A hygiene flag alone never produces a billing claim: the priced component is
//! the computed monthly cost of the proven quantity. Pricing is joined only on
//! proven quantities; missing required evidence yields [`Classification::NotAssessed`],
//! never a zero, a negative, or a savings claim.
//!
//! Each check ID is isolated: a volume matches each check independently on its own
//! evidence, and only its own priced component is emitted per ID.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnattachedVolume,
    DetachedStaleIops,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    Gp2,
    Gp3,
    Io1,
    Io2,
    Standard,
    Sc1,
    St1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeState {
    Available,
    InUse,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    DeleteVolume,
    ReduceIopsToBaseline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub volume_type: VolumeType,
    pub state: VolumeState,
    pub provisioned_gib: i128,
    pub provisioned_iops: Option<i128>,
    pub unattached_days: Option<i128>,
    pub retention_locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRates {
    pub storage_per_gib_month: Option<i128>,
    pub iops_per_unit_month: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    StateUnknown,
    MissingObservationInterval,
    InvalidQuantity,
    MissingStorageRate,
    MissingIopsRate,
    MissingProvisionedIops,
    InvalidRate,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: int, remediation: Option<Remediation> },
    BelowThreshold { unattached_days: int },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub open spec fn fully_proven_rates() -> ResolvedRates {
    ResolvedRates {
        storage_per_gib_month: Some(8),
        iops_per_unit_month: Some(1),
    }
}

pub open spec fn free_iops_baseline(volume_type: VolumeType) -> int {
    match volume_type {
        VolumeType::Gp3 => 3000,
        _ => 0,
    }
}

pub open spec fn stale_threshold(check: CheckId) -> int {
    match check {
        CheckId::UnattachedVolume => 7,
        CheckId::DetachedStaleIops => 14,
    }
}

pub open spec fn threshold_met(days: int, threshold: int) -> bool {
    days >= threshold
}

pub open spec fn neg_iops(vol: VolumeEvidence) -> bool {
    match vol.provisioned_iops {
        Some(i) if i < 0 => true,
        _ => false,
    }
}

pub open spec fn quantities_valid(vol: VolumeEvidence) -> bool {
    vol.provisioned_gib >= 0 && !neg_iops(vol)
}

pub open spec fn remediation_for(check: CheckId) -> Remediation {
    match check {
        CheckId::UnattachedVolume => Remediation::DeleteVolume,
        CheckId::DetachedStaleIops => Remediation::ReduceIopsToBaseline,
    }
}

pub open spec fn classify_unattached(
    vol: VolumeEvidence,
    rates: ResolvedRates,
    days: int,
) -> Classification {
    match rates.storage_per_gib_month {
        None => Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
        Some(r) => {
            if r < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRate)
            } else if !threshold_met(days, stale_threshold(CheckId::UnattachedVolume)) {
                Classification::BelowThreshold { unattached_days: days }
            } else {
                let savings = vol.provisioned_gib * r;
                if savings <= 0 {
                    Classification::BelowThreshold { unattached_days: days }
                } else {
                    Classification::Priced {
                        monthly_savings: savings,
                        remediation: if vol.retention_locked {
                            None
                        } else {
                            Some(remediation_for(CheckId::UnattachedVolume))
                        },
                    }
                }
            }
        }
    }
}

pub open spec fn classify_stale_iops(
    vol: VolumeEvidence,
    rates: ResolvedRates,
    days: int,
) -> Classification {
    match vol.provisioned_iops {
        None => Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops),
        Some(iops) => {
            let excess = iops - free_iops_baseline(vol.volume_type);
            if excess <= 0 {
                Classification::BelowThreshold { unattached_days: days }
            } else {
                match rates.iops_per_unit_month {
                    None => Classification::NotAssessed(NotAssessedReason::MissingIopsRate),
                    Some(r) => {
                        if r < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidRate)
                        } else if !threshold_met(days, stale_threshold(CheckId::DetachedStaleIops))
                        {
                            Classification::BelowThreshold { unattached_days: days }
                        } else {
                            let savings = excess * r;
                            if savings <= 0 {
                                Classification::BelowThreshold { unattached_days: days }
                            } else {
                                Classification::Priced {
                                    monthly_savings: savings,
                                    remediation: if vol.retention_locked {
                                        None
                                    } else {
                                        Some(remediation_for(CheckId::DetachedStaleIops))
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub open spec fn classify(
    check: CheckId,
    vol: VolumeEvidence,
    rates: ResolvedRates,
) -> Classification {
    if vol.state == VolumeState::Unknown {
        Classification::NotAssessed(NotAssessedReason::StateUnknown)
    } else if vol.state == VolumeState::InUse {
        Classification::NotEligible
    } else {
        match vol.unattached_days {
            None => Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
            Some(days) => {
                if days < 0 || !quantities_valid(vol) {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else if check == CheckId::UnattachedVolume {
                    classify_unattached(vol, rates, days)
                } else {
                    classify_stale_iops(vol, rates, days)
                }
            }
        }
    }
}

pub open spec fn priced_implies_stale(
    check: CheckId,
    vol: VolumeEvidence,
    rates: ResolvedRates,
) -> bool {
    match classify(check, vol, rates) {
        Classification::Priced { .. } => match vol.unattached_days {
            Some(days) => threshold_met(days, stale_threshold(check)),
            None => false,
        },
        _ => true,
    }
}

pub open spec fn priced_savings_positive(
    check: CheckId,
    vol: VolumeEvidence,
    rates: ResolvedRates,
) -> bool {
    match classify(check, vol, rates) {
        Classification::Priced { monthly_savings, .. } => monthly_savings > 0,
        _ => true,
    }
}

pub open spec fn retention_blocks_guidance(
    check: CheckId,
    vol: VolumeEvidence,
    rates: ResolvedRates,
) -> bool {
    match classify(check, vol, rates) {
        Classification::Priced { remediation, .. } => !vol.retention_locked || remediation.is_none(),
        _ => true,
    }
}

}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Any evidenced `available` volume unattached for at least the stale window.
    UnattachedVolume,
    /// An evidenced `available` volume whose provisioned IOPS exceed the type's
    /// free baseline while stale-detached.
    DetachedStaleIops,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnattachedVolume => "webs01.unattached_volume",
            CheckId::DetachedStaleIops => "webs01.detached_stale_iops",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    Gp2,
    Gp3,
    Io1,
    Io2,
    Standard,
    Sc1,
    St1,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeState {
    /// Evidenced unattached (`available`) in `ec2:DescribeVolumes`.
    Available,
    /// Evidenced attached to an instance.
    InUse,
    /// The state was not observed; unknown is never treated as unattached.
    Unknown,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    DeleteVolume,
    ReduceIopsToBaseline,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub volume_type: VolumeType,
    pub state: VolumeState,
    /// Provisioned GiB (whole units, scaled 1:1).
    pub provisioned_gib: i128,
    /// Provisioned IOPS when separately proven; `None` when not observed.
    pub provisioned_iops: Option<i128>,
    /// Observed unattached duration in days; `None` means the observation
    /// interval is unknown, never zero.
    pub unattached_days: Option<i128>,
    /// Retention/protection lock; blocks cleanup guidance but not pricing.
    pub retention_locked: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRates {
    /// Monthly storage rate per GiB resolved from the price list; `None` when
    /// not resolved.
    pub storage_per_gib_month: Option<i128>,
    /// Monthly rate per provisioned IOPS unit resolved from the price list;
    /// `None` when not resolved.
    pub iops_per_unit_month: Option<i128>,
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl ResolvedRates {
    /// Synthetic fixture: both rates resolved with placeholder values. Test and
    /// proof builds only; production callers must supply resolved rates.
    pub const fn fully_proven() -> Self {
        Self {
            storage_per_gib_month: Some(8),
            iops_per_unit_month: Some(1),
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// The evidenced volume state was not observed.
    StateUnknown,
    /// The unattached-duration observation interval is missing.
    MissingObservationInterval,
    /// A quantity (GiB, days, IOPS) is negative.
    InvalidQuantity,
    /// The storage rate was not resolved for the affected ID.
    MissingStorageRate,
    /// The IOPS rate was not resolved for the affected ID.
    MissingIopsRate,
    /// Provisioned IOPS were required but not proven for the affected ID.
    MissingProvisionedIops,
    /// A resolved per-unit rate is negative.
    InvalidRate,
    /// A required multiply would overflow i128.
    ArithmeticOverflow,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings from the proven quantity; remediation guidance is
    /// suppressed when the volume is retention-locked.
    Priced {
        monthly_savings: i128,
        remediation: Option<Remediation>,
    },
    /// Evidence complete but the stale window or a priced quantity was not met.
    BelowThreshold { unattached_days: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Evidenced state excludes the volume from the waste boundary.
    NotEligible,
}

/// One row of the policy table: the stale-day threshold, whether the ID requires
/// proven IOPS, and the cleanup guidance emitted when unlocked.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub stale_days_threshold: i128,
    pub requires_proven_iops: bool,
    pub remediation: Remediation,
}

#[cfg(not(inventory_verus))]
const UNATTACHED_SPEC: CheckSpec = CheckSpec {
    id: CheckId::UnattachedVolume,
    stale_days_threshold: 7,
    requires_proven_iops: false,
    remediation: Remediation::DeleteVolume,
};

#[cfg(not(inventory_verus))]
const STALE_IOPS_SPEC: CheckSpec = CheckSpec {
    id: CheckId::DetachedStaleIops,
    stale_days_threshold: 14,
    requires_proven_iops: true,
    remediation: Remediation::ReduceIopsToBaseline,
};

/// The policy table; one row per stable ID.
#[cfg(not(inventory_verus))]
pub const CHECK_TABLE: [CheckSpec; 2] = [UNATTACHED_SPEC, STALE_IOPS_SPEC];

#[cfg(not(inventory_verus))]
pub const fn spec_for(check: CheckId) -> CheckSpec {
    match check {
        CheckId::UnattachedVolume => UNATTACHED_SPEC,
        CheckId::DetachedStaleIops => STALE_IOPS_SPEC,
    }
}

/// Free provisioned-IOPS inclusion per volume type (gp3: 3000; everything else:
/// provisioned IOPS are billed from the first unit).
#[cfg(not(inventory_verus))]
pub const fn free_iops_baseline(volume_type: VolumeType) -> i128 {
    match volume_type {
        VolumeType::Gp3 => 3000,
        _ => 0,
    }
}

#[cfg(not(inventory_verus))]
const fn threshold_met(days: i128, threshold: i128) -> bool {
    days >= threshold
}

#[cfg(not(inventory_verus))]
fn neg_iops(vol: VolumeEvidence) -> bool {
    vol.provisioned_iops.is_some_and(|iops| iops < 0)
}

#[cfg(not(inventory_verus))]
fn quantities_valid(vol: VolumeEvidence) -> bool {
    vol.provisioned_gib >= 0 && !neg_iops(vol)
}

#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, vol: VolumeEvidence, rates: ResolvedRates) -> Classification {
    match vol.state {
        VolumeState::Unknown => Classification::NotAssessed(NotAssessedReason::StateUnknown),
        VolumeState::InUse => Classification::NotEligible,
        VolumeState::Available => {
            let days = match vol.unattached_days {
                Some(d) => d,
                None => {
                    return Classification::NotAssessed(
                        NotAssessedReason::MissingObservationInterval,
                    );
                }
            };
            if days < 0 || !quantities_valid(vol) {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            match check {
                CheckId::UnattachedVolume => classify_unattached(vol, rates, days),
                CheckId::DetachedStaleIops => classify_stale_iops(vol, rates, days),
            }
        }
    }
}

#[cfg(not(inventory_verus))]
pub fn classify_unattached(
    vol: VolumeEvidence,
    rates: ResolvedRates,
    days: i128,
) -> Classification {
    let spec = spec_for(CheckId::UnattachedVolume);
    let storage_rate = match rates.storage_per_gib_month {
        Some(r) => r,
        None => return Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
    };
    if storage_rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if !threshold_met(days, spec.stale_days_threshold) {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    let savings = match vol.provisioned_gib.checked_mul(storage_rate) {
        Some(s) => s,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if savings <= 0 {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    Classification::Priced {
        monthly_savings: savings,
        remediation: if vol.retention_locked {
            None
        } else {
            Some(spec.remediation)
        },
    }
}

#[cfg(not(inventory_verus))]
pub fn classify_stale_iops(
    vol: VolumeEvidence,
    rates: ResolvedRates,
    days: i128,
) -> Classification {
    let spec = spec_for(CheckId::DetachedStaleIops);
    let iops = match vol.provisioned_iops {
        Some(i) => i,
        None => return Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops),
    };
    let baseline = free_iops_baseline(vol.volume_type);
    let excess = match iops.checked_sub(baseline) {
        Some(e) => e,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if excess <= 0 {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    let rate = match rates.iops_per_unit_month {
        Some(r) => r,
        None => return Classification::NotAssessed(NotAssessedReason::MissingIopsRate),
    };
    if rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if !threshold_met(days, spec.stale_days_threshold) {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    let savings = match excess.checked_mul(rate) {
        Some(s) => s,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if savings <= 0 {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    Classification::Priced {
        monthly_savings: savings,
        remediation: if vol.retention_locked {
            None
        } else {
            Some(spec.remediation)
        },
    }
}

#[cfg(test)]
mod tests;

#[cfg(kani)]
mod kani_proofs;
