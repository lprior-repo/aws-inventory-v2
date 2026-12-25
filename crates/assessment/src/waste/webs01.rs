//! webs01 — EBS waste checks: `unattached volume` and `detached stale provisioned
//! IOPS`.
//!
//! Pure, deterministic, table-driven; no I/O. Two independent stable IDs share the
//! EC2 volume observation (`ec2:DescribeVolumes`) but never share a priced
//! component:
//!
//! | ID | Eligible kind | AWS source / units | Evidenced signal | Threshold / lookback | Priced component |
//! |---|---|---|---|---|---|
//! | `ebs.unattached_volume` | any evidenced `available` EBS volume | `ec2:DescribeVolumes` state, `Size` (GiB), and `VolumeType`; GiB-month | `state = available` continuously across the observed interval; a single `CreateTime` does not prove detach duration | `unattached_days >= 31` (exactly 30 days is NoFinding; 31 days meets threshold), 30-day pricing period | `provisioned_gib * storage_rate_per_gib_month` |
//! | `ebs.detached_stale_provisioned_iops` | evidenced `available` io1/io2 volume with proven provisioned IOPS > 0 | `ec2:DescribeVolumes` state, `VolumeType`, `Iops`; IOPS-month | `state = available` across the observed interval plus proven `provisioned_iops` | `unattached_days >= 31` (exactly 30 days is NoFinding; 31 days meets threshold), 30-day pricing period | `provisioned_iops * iops_rate_per_unit_month` |
//!
//! Exactly 30 days is below threshold for both checks; exactly 31 days meets it.
//!
//! Unattached duration requires a bounded history/observation interval that
//! confirms the volume remained `available`; volume creation time alone is not
//! evidence of how long it has been detached. The caller supplies that proven
//! duration in `unattached_days`; absent history is not assessed.
//!
//! Provisioned-IOPS eligibility is limited to `io1` and `io2`. `gp3` is not
//! included in this check, and `gp2` derives IOPS from size. Other known volume
//! types are not eligible; unknown volume type or IOPS is not assessed.
//!
//! Exclusions: a volume whose evidenced state is `in-use` is not eligible; an
//! unknown state, a missing observation interval, or an unknown dependency scope
//! is not assessed. A retention-locked volume that would otherwise be priced is
//! [`Classification::Protected`]: an exclusion with no savings amount and no
//! cleanup guidance. A hygiene flag alone never produces a billing claim: the
//! priced component is the computed monthly cost of the proven quantity. Pricing
//! is joined only on proven quantities; missing required evidence yields
//! [`Classification::NotAssessed`], never a zero, a negative, or a savings claim.
//!
//! The consumer boundary [`assess_ebs`] deduplicates repeated evidence per
//! `(subject, ID)`, fails closed on conflicting evidence for a subject, and emits
//! one item per subject and stable ID. Each check ID is isolated: only its own
//! evidence and priced component are emitted.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
use std::collections::HashMap;

#[cfg(inventory_verus)]
macro_rules! webs01_exec {
    ($($item:item)*) => { verus! { $($item)* } };
}

#[cfg(not(inventory_verus))]
macro_rules! webs01_exec {
    ($($item:item)*) => { $($item)* };
}

// The production types and classifier are shared by Cargo and Verus. Verified
// contracts below describe the public entry; there is no alternate classifier.

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Any evidenced `available` volume unattached for at least the stale window.
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    UnattachedVolume,
    /// An evidenced `available` io1/io2 volume with provisioned IOPS > 0.
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    DetachedStaleIops,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnattachedVolume => "ebs.unattached_volume",
            CheckId::DetachedStaleIops => "ebs.detached_stale_provisioned_iops",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    #[cfg_attr(flux, flux::variant(VolumeType[0]))]
    Gp2,
    #[cfg_attr(flux, flux::variant(VolumeType[1]))]
    Gp3,
    #[cfg_attr(flux, flux::variant(VolumeType[2]))]
    Io1,
    #[cfg_attr(flux, flux::variant(VolumeType[3]))]
    Io2,
    #[cfg_attr(flux, flux::variant(VolumeType[4]))]
    Standard,
    #[cfg_attr(flux, flux::variant(VolumeType[5]))]
    Sc1,
    #[cfg_attr(flux, flux::variant(VolumeType[6]))]
    St1,
    #[cfg_attr(flux, flux::variant(VolumeType[7]))]
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeState {
    /// Evidenced unattached (`available`) in `ec2:DescribeVolumes`.
    Available,
    /// Evidenced attached to an instance.
    InUse,
    /// The state was not observed; unknown is never treated as unattached.
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    /// Evidence was read from the `ec2:DescribeVolumes` dependency scope.
    Ec2DescribeVolumes,
    /// The dependency scope was not established; affected IDs are not assessed.
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    #[cfg_attr(flux, flux::variant(Remediation[0]))]
    DeleteVolume,
    #[cfg_attr(flux, flux::variant(Remediation[1]))]
    ReduceIopsToBaseline,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(gib: int, iops_present: bool, days_present: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub volume_type: VolumeType,
    pub state: VolumeState,
    /// Provisioned GiB (whole units, scaled 1:1).
    #[cfg_attr(flux, flux::field(i128[gib]))]
    pub provisioned_gib: i128,
    /// Provisioned IOPS when separately proven; `None` when not observed.
    #[cfg_attr(flux, flux::field(Option<i128>[iops_present]))]
    pub provisioned_iops: Option<i128>,
    /// Observed unattached duration in days; `None` means the observation
    /// interval is unknown, never zero.
    #[cfg_attr(flux, flux::field(Option<i128>[days_present]))]
    pub unattached_days: Option<i128>,
    /// Retention/protection lock. A volume that would otherwise be priced is
    /// [`Classification::Protected`]: no savings amount and no cleanup guidance.
    pub retention_locked: bool,
    /// Dependency scope that produced the evidence; unknown fails closed.
    pub scope: DependencyScope,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(storage_present: bool, iops_present: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRates {
    /// Monthly USD micros per GiB-month, resolved from an authoritative price;
    /// `None` means no supported price is available.
    #[cfg_attr(flux, flux::field(Option<i128>[storage_present]))]
    pub(crate) storage_usd_micros_per_gib_month: Option<i128>,
    /// Monthly USD micros per provisioned IOPS-month; `None` means no supported
    /// price is available. Values use the USD-micros scale, not whole dollars.
    #[cfg_attr(flux, flux::field(Option<i128>[iops_present]))]
    pub(crate) iops_usd_micros_per_unit_month: Option<i128>,
}

/// A resolved EBS price cannot be represented as a USD-micros rate.
#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RateResolutionError {
    #[error("EBS price has the wrong currency")]
    Currency,
    #[error("EBS price has the wrong billing unit")]
    Unit,
    #[error("EBS price is not exact at USD-micros precision")]
    InexactMicros,
}

#[cfg(flux)]
impl ResolvedRates {
    pub(crate) fn from_usd_micros(
        storage_usd_micros_per_gib_month: Option<i128>,
        iops_usd_micros_per_unit_month: Option<i128>,
    ) -> Self {
        Self {
            storage_usd_micros_per_gib_month,
            iops_usd_micros_per_unit_month,
        }
    }

    #[cfg_attr(flux, flux::sig(fn(self: ResolvedRates[@rates]) -> Option<i128>[rates.storage_present]))]
    pub(crate) fn storage_usd_micros_per_gib_month(self) -> Option<i128> {
        self.storage_usd_micros_per_gib_month
    }

    #[cfg_attr(flux, flux::sig(fn(self: ResolvedRates[@rates]) -> Option<i128>[rates.iops_present]))]
    pub(crate) fn iops_usd_micros_per_unit_month(self) -> Option<i128> {
        self.iops_usd_micros_per_unit_month
    }
}
#[cfg(all(inventory_verus, not(flux)))]
#[cfg_attr(inventory_verus, verus_verify)]
impl ResolvedRates {
    #[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures storage_rate(self) == result))]
    pub(crate) fn storage_usd_micros_per_gib_month(self) -> Option<i128> {
        self.storage_usd_micros_per_gib_month
    }

    #[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures iops_rate(self) == result))]
    pub(crate) fn iops_usd_micros_per_unit_month(self) -> Option<i128> {
        self.iops_usd_micros_per_unit_month
    }

    #[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
        storage_rate(result) == storage_usd_micros_per_gib_month,
        iops_rate(result) == iops_usd_micros_per_unit_month,
    ))]
    pub(crate) fn from_usd_micros(
        storage_usd_micros_per_gib_month: Option<i128>,
        iops_usd_micros_per_unit_month: Option<i128>,
    ) -> Self {
        Self {
            storage_usd_micros_per_gib_month,
            iops_usd_micros_per_unit_month,
        }
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
impl ResolvedRates {
    /// Constructs rates already resolved to USD micros per billing unit.
    /// Prefer [`Self::from_price_rates`] whenever authoritative price data exists.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
        result.storage_usd_micros_per_gib_month == storage_usd_micros_per_gib_month,
        result.iops_usd_micros_per_unit_month == iops_usd_micros_per_unit_month,
    ))]
    #[cfg(test)]
    pub(crate) fn from_usd_micros(
        storage_usd_micros_per_gib_month: Option<i128>,
        iops_usd_micros_per_unit_month: Option<i128>,
    ) -> Self {
        Self {
            storage_usd_micros_per_gib_month,
            iops_usd_micros_per_unit_month,
        }
    }

    /// Monthly USD micros per GiB-month, if an authoritative rate was resolved.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
        storage_rate(self) == result
    ))]
    pub const fn storage_usd_micros_per_gib_month(self) -> Option<i128> {
        self.storage_usd_micros_per_gib_month
    }

    /// Monthly USD micros per provisioned IOPS-month, if resolved.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
        iops_rate(self) == result
    ))]
    pub const fn iops_usd_micros_per_unit_month(self) -> Option<i128> {
        self.iops_usd_micros_per_unit_month
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
impl ResolvedRates {
    /// USD-micros-per-unit scale, validating currency, unit, and exactness.
    pub fn from_price_rates(
        storage: Option<crate::prices::p01::Rate>,
        iops: Option<crate::prices::p01::Rate>,
    ) -> Result<Self, RateResolutionError> {
        use crate::prices::p01::{Currency, Unit};

        fn usd_micros(
            rate: crate::prices::p01::Rate,
            unit: Unit,
        ) -> Result<i128, RateResolutionError> {
            if rate.unit() != unit {
                return Err(RateResolutionError::Unit);
            }
            let amount = rate.amount();
            if amount.currency() != Currency::USD {
                return Err(RateResolutionError::Currency);
            }
            let scaled = amount.scaled_units();
            flux_core::exact_usd_micros(scaled).ok_or(RateResolutionError::InexactMicros)
        }

        Ok(Self {
            storage_usd_micros_per_gib_month: storage
                .map(|rate| usd_micros(rate, Unit::GBMonth))
                .transpose()?,
            iops_usd_micros_per_unit_month: iops
                .map(|rate| usd_micros(rate, Unit::MonthlyIOPS))
                .transpose()?,
        })
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl ResolvedRates {
    /// Synthetic fixture: both rates resolved with placeholder values. Test and
    /// proof builds only; production callers must supply resolved rates.
    pub const fn fully_proven() -> Self {
        Self {
            storage_usd_micros_per_gib_month: Some(8_000_000),
            iops_usd_micros_per_unit_month: Some(1_000_000),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// The evidenced volume state was not observed.
    StateUnknown,
    /// The unattached-duration observation interval is missing.
    MissingObservationInterval,
    /// The dependency scope that produced the evidence is unknown.
    MissingDependencyScope,
    /// Repeated evidence for one subject disagrees; no claim is made.
    ConflictingEvidence,
    /// A quantity (GiB, days, IOPS) is negative.
    InvalidQuantity,
    /// The volume type required for the IOPS check was not observed.
    MissingVolumeType,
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings from the proven quantity and its cleanup guidance.
    Priced {
        monthly_savings: i128,
        remediation: Remediation,
    },
    /// Retention-locked volume whose waste would otherwise be priced: a
    /// protected-resource exclusion with no savings claim and no guidance.
    Protected,
    /// Evidence complete but the stale window or a priced quantity was not met.
    BelowThreshold { unattached_days: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Evidenced state excludes the volume from the waste boundary.
    NotEligible,
}

pub const UNATTACHED_STALE_DAYS: i128 = flux_core::UNATTACHED_STALE_DAYS;
pub const STALE_IOPS_STALE_DAYS: i128 = flux_core::STALE_IOPS_STALE_DAYS;
webs01_exec! {
pub const LOOKBACK_DAYS: i128 = 30;
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn invalid_quantity(vol: VolumeEvidence) -> bool {
        vol.provisioned_gib < 0 || match vol.provisioned_iops {
            Some(iops) => iops < 0,
            None => false,
        }
    }
    pub open spec fn quantities_valid_spec(vol: VolumeEvidence) -> bool {
        vol.provisioned_gib >= 0
    }


    pub closed spec fn storage_rate(rates: ResolvedRates) -> Option<i128> {
        rates.storage_usd_micros_per_gib_month
    }

    pub closed spec fn iops_rate(rates: ResolvedRates) -> Option<i128> {
        rates.iops_usd_micros_per_unit_month
    }

    pub open spec fn bills_iops(volume_type: VolumeType) -> bool {
        match volume_type {
            VolumeType::Io1 | VolumeType::Io2 => true,
            _ => false,
        }
    }

    pub open spec fn iops_baseline(_volume_type: VolumeType) -> int {
        0
    }

    pub open spec fn product_fits(left: int, right: int) -> bool {
        i128::MIN as int <= left * right <= i128::MAX as int
    }

    pub open spec fn difference_fits(left: int, right: int) -> bool {
        i128::MIN as int <= left - right <= i128::MAX as int
    }

    pub open spec fn priced_matches(
        result: Classification,
        amount: int,
        expected_remediation: Remediation,
    ) -> bool {
        match result {
            Classification::Priced { monthly_savings, remediation } => {
                monthly_savings as int == amount && remediation == expected_remediation
            }
            _ => false,
        }
    }
}

/// One row of the policy table: the stable ID, its AWS source and units, the
/// evidenced signal, threshold and lookback, exclusions, and remediation.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub quantity_unit: &'static str,
    pub evidenced_signal: &'static str,
    pub stale_days_threshold: i128,
    pub lookback_days: i128,
    pub requires_proven_iops: bool,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}

#[cfg(not(inventory_verus))]
const UNATTACHED_SPEC: CheckSpec = CheckSpec {
    id: CheckId::UnattachedVolume,
    eligible_kind: "evidenced available EBS volume unattached for at least 31 days",
    aws_source: "ec2:DescribeVolumes state, Size, and VolumeType plus continuous available-state observation history",
    quantity_unit: "GiB-month",
    evidenced_signal: "state=available throughout a bounded successive-observation interval; CreateTime alone does not prove detach duration",
    stale_days_threshold: UNATTACHED_STALE_DAYS,
    lookback_days: LOOKBACK_DAYS,
    requires_proven_iops: false,
    exclusions: "state=in-use, unknown state or volume type, missing observation interval or dependency scope",
    remediation: Remediation::DeleteVolume,
};

#[cfg(not(inventory_verus))]
const STALE_IOPS_SPEC: CheckSpec = CheckSpec {
    id: CheckId::DetachedStaleIops,
    eligible_kind: "evidenced available io1/io2 volume with provisioned IOPS > 0, unattached for at least 31 days",
    aws_source: "ec2:DescribeVolumes state, VolumeType and Iops plus continuous available-state observation history",
    quantity_unit: "IOPS-month",
    evidenced_signal: "state=available throughout a bounded successive-observation interval and proven provisioned_iops",
    stale_days_threshold: STALE_IOPS_STALE_DAYS,
    lookback_days: LOOKBACK_DAYS,
    requires_proven_iops: true,
    exclusions: "state=in-use, unknown state or volume type, missing observation interval, provisioned IOPS or dependency scope",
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

webs01_exec! {
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == 0int))]
#[cfg_attr(flux, flux::sig(fn(_volume_type: VolumeType) -> i128[0]))]
pub const fn free_iops_baseline(_volume_type: VolumeType) -> i128 {
    0
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == bills_iops(volume_type)))]
#[cfg_attr(flux, flux::sig(fn(volume_type: VolumeType[@kind]) -> bool{v: v == (kind == 2 || kind == 3)}))]
pub const fn bills_provisioned_iops(volume_type: VolumeType) -> bool {
    match volume_type {
        VolumeType::Io1 | VolumeType::Io2 => true,
        VolumeType::Gp2
        | VolumeType::Gp3
        | VolumeType::Standard
        | VolumeType::Sc1
        | VolumeType::St1
        | VolumeType::Unknown => false,
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result as int == 31int))]
#[cfg_attr(flux, flux::sig(fn(_check: CheckId) -> i128[31]))]
pub const fn stale_threshold(_check: CheckId) -> i128 {
    31
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == 30int))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@code]) -> i128[30]))]
pub const fn lookback_days(_check: CheckId) -> i128 {
    LOOKBACK_DAYS
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (days >= threshold)))]
#[cfg_attr(flux, flux::sig(fn(days: i128, threshold: i128) -> bool[days >= threshold]))]
pub(crate) const fn threshold_met(days: i128, threshold: i128) -> bool {
    days >= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == if check == CheckId::UnattachedVolume { Remediation::DeleteVolume } else { Remediation::ReduceIopsToBaseline }))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@code]) -> Remediation[if code == 0 { 0 } else { 1 }]))]
pub const fn remediation_for(check: CheckId) -> Remediation {
    match check {
        CheckId::UnattachedVolume => Remediation::DeleteVolume,
        CheckId::DetachedStaleIops => Remediation::ReduceIopsToBaseline,
    }
}
}

#[path = "webs01/flux_core.rs"]
pub(crate) mod flux_core;
/// Shared evidence-to-savings adapter for this slice; see [`intake`] docs.
#[cfg(all(not(inventory_verus), not(flux)))]
#[path = "webs01/intake.rs"]
pub mod intake;

webs01_exec! {
#[cfg(any(flux, inventory_verus))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == quantities_valid_spec(vol)))]
#[cfg_attr(flux, flux::sig(fn(vol: VolumeEvidence[@gib, @iops_present, @days_present]) -> bool{v: v == (gib >= 0)}))]
    pub(crate) fn quantities_valid(vol: VolumeEvidence) -> bool {
        vol.provisioned_gib >= 0
    }

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
    result.is_some() == product_fits(left as int, right as int),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128{v: v == left * right}>[
    i128::MIN <= left * right && left * right <= i128::MAX
]))]
pub(crate) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
    if matches!(vol.scope, DependencyScope::Unknown) {
        result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    } else if matches!(vol.state, VolumeState::Unknown) {
        result == Classification::NotAssessed(NotAssessedReason::StateUnknown)
    } else if matches!(vol.state, VolumeState::InUse) {
        result == Classification::NotEligible
    } else if vol.unattached_days != Some(days) {
        result == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    } else if matches!(vol.volume_type, VolumeType::Unknown) {
        result == Classification::NotAssessed(NotAssessedReason::MissingVolumeType)
    } else if days < 0 || vol.provisioned_gib < 0 || match vol.provisioned_iops { Some(iops) => iops < 0, None => false } {
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else { match storage_rate(rates) {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
            Some(rate) if rate < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(rate) if days < 31 => result == Classification::BelowThreshold { unattached_days: days },
            Some(rate) if !product_fits(vol.provisioned_gib as int, rate as int) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(rate) if vol.provisioned_gib as int * rate as int <= 0 => result == Classification::BelowThreshold { unattached_days: days },
            Some(rate) if vol.retention_locked => result == Classification::Protected,
            Some(rate) => priced_matches(
                result,
                vol.provisioned_gib as int * rate as int,
                Remediation::DeleteVolume,
            ),
        }
    },
))]
pub(super) fn classify_unattached(
    vol: VolumeEvidence,
    rates: ResolvedRates,
    days: i128,
) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(invalid_quantity);
        reveal(product_fits);
    }
    if matches!(vol.scope, DependencyScope::Unknown) {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if matches!(vol.state, VolumeState::Unknown) {
        return Classification::NotAssessed(NotAssessedReason::StateUnknown);
    }
    if matches!(vol.state, VolumeState::InUse) {
        return Classification::NotEligible;
    }
    if vol.unattached_days != Some(days) {
        return Classification::NotAssessed(NotAssessedReason::MissingObservationInterval);
    }
    if matches!(vol.volume_type, VolumeType::Unknown) {
        return Classification::NotAssessed(NotAssessedReason::MissingVolumeType);
    }
    if days < 0
        || vol.provisioned_gib < 0
        || match vol.provisioned_iops {
            Some(iops) => iops < 0,
            None => false,
        }
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let storage_rate = match rates.storage_usd_micros_per_gib_month() {
        Some(rate) => rate,
        None => return Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
    };
    if storage_rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if !threshold_met(days, stale_threshold(CheckId::UnattachedVolume)) {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    let savings = match checked_product(vol.provisioned_gib, storage_rate) {
        Some(savings) => savings,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if savings <= 0 {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    if vol.retention_locked {
        return Classification::Protected;
    }
    Classification::Priced {
        monthly_savings: savings,
        remediation: remediation_for(CheckId::UnattachedVolume),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
    if matches!(vol.scope, DependencyScope::Unknown) {
        result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    } else if matches!(vol.state, VolumeState::Unknown) {
        result == Classification::NotAssessed(NotAssessedReason::StateUnknown)
    } else if matches!(vol.state, VolumeState::InUse) {
        result == Classification::NotEligible
    } else if vol.unattached_days != Some(days) {
        result == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    } else if matches!(vol.volume_type, VolumeType::Unknown) {
        result == Classification::NotAssessed(NotAssessedReason::MissingVolumeType)
    } else if days < 0 || vol.provisioned_gib < 0 || match vol.provisioned_iops { Some(iops) => iops < 0, None => false } {
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match vol.provisioned_iops {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops),
            Some(_) if !bills_iops(vol.volume_type) => result == Classification::NotEligible,
            Some(iops) if days < 0 || invalid_quantity(vol) => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(iops) if !difference_fits(iops as int, iops_baseline(vol.volume_type)) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(iops) if iops as int <= 0 => result == Classification::NotEligible,
            Some(iops) => match iops_rate(rates) {
                None => result == Classification::NotAssessed(NotAssessedReason::MissingIopsRate),
                Some(rate) if rate < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
                Some(rate) if days < 31 => result == Classification::BelowThreshold { unattached_days: days },
                Some(rate) if !product_fits(iops as int, rate as int) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(rate) if iops as int * rate as int <= 0 => result == Classification::BelowThreshold { unattached_days: days },
                Some(rate) if vol.retention_locked => result == Classification::Protected,
                Some(rate) => priced_matches(
                    result,
                    iops as int * rate as int,
                    Remediation::ReduceIopsToBaseline,
                ),
            },
        }
    },
))]
pub(super) fn classify_stale_iops(
    vol: VolumeEvidence,
    rates: ResolvedRates,
    days: i128,
) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(invalid_quantity);
        reveal(product_fits);
        reveal(difference_fits);
        reveal(iops_baseline);
        reveal(bills_iops);
    }
    if matches!(vol.scope, DependencyScope::Unknown) {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if matches!(vol.state, VolumeState::Unknown) {
        return Classification::NotAssessed(NotAssessedReason::StateUnknown);
    }
    if matches!(vol.state, VolumeState::InUse) {
        return Classification::NotEligible;
    }
    if vol.unattached_days != Some(days) {
        return Classification::NotAssessed(NotAssessedReason::MissingObservationInterval);
    }
    if matches!(vol.volume_type, VolumeType::Unknown) {
        return Classification::NotAssessed(NotAssessedReason::MissingVolumeType);
    }
    if days < 0
        || vol.provisioned_gib < 0
        || match vol.provisioned_iops {
            Some(iops) => iops < 0,
            None => false,
        }
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let iops = match vol.provisioned_iops {
        Some(iops) => iops,
        None => return Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops),
    };
    if !bills_provisioned_iops(vol.volume_type) {
        return Classification::NotEligible;
    }
    let excess =
        match iops.checked_sub(free_iops_baseline(vol.volume_type)) {
            Some(excess) => excess,
            None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        };
    if excess <= 0 {
        return Classification::NotEligible;
    }
    let rate = match rates.iops_usd_micros_per_unit_month() {
        Some(rate) => rate,
        None => return Classification::NotAssessed(NotAssessedReason::MissingIopsRate),
    };
    if rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if !threshold_met(days, stale_threshold(CheckId::DetachedStaleIops)) {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    let savings = match checked_product(excess, rate) {
        Some(savings) => savings,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if savings <= 0 {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    if vol.retention_locked {
        return Classification::Protected;
    }
    Classification::Priced {
        monthly_savings: savings,
        remediation: remediation_for(CheckId::DetachedStaleIops),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures
    match vol.scope {
        DependencyScope::Unknown => result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        DependencyScope::Ec2DescribeVolumes => match vol.state {
            VolumeState::Unknown => result == Classification::NotAssessed(NotAssessedReason::StateUnknown),
            VolumeState::InUse => result == Classification::NotEligible,
            VolumeState::Available => match vol.unattached_days {
                None => result == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
                Some(days) if days < 0 || invalid_quantity(vol) => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                Some(days) => match check {
                    CheckId::UnattachedVolume => if matches!(vol.volume_type, VolumeType::Unknown) {
                        result == Classification::NotAssessed(NotAssessedReason::MissingVolumeType)
                    } else { match storage_rate(rates) {
                        None => result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
                        Some(rate) if rate < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
                        Some(rate) if days < 31 => result == Classification::BelowThreshold { unattached_days: days },
                        Some(rate) if !product_fits(vol.provisioned_gib as int, rate as int) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(rate) if vol.provisioned_gib as int * rate as int <= 0 => result == Classification::BelowThreshold { unattached_days: days },
                        Some(rate) if vol.retention_locked => result == Classification::Protected,
                        Some(rate) => priced_matches(result, vol.provisioned_gib as int * rate as int, Remediation::DeleteVolume),
                    } },
                    CheckId::DetachedStaleIops => if matches!(vol.volume_type, VolumeType::Unknown) {
                        result == Classification::NotAssessed(NotAssessedReason::MissingVolumeType)
                    } else {
                        match vol.provisioned_iops {
                            None => result == Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops),
                            Some(_) if !bills_iops(vol.volume_type) => result == Classification::NotEligible,
                            Some(iops) if iops < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                            Some(iops) if iops as int <= 0 => result == Classification::NotEligible,
                            Some(iops) if iops as int <= iops_baseline(vol.volume_type) => result == Classification::NotEligible,
                            Some(iops) => match iops_rate(rates) {
                                None => result == Classification::NotAssessed(NotAssessedReason::MissingIopsRate),
                                Some(rate) if rate < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
                               Some(rate) if days < 31 => result == Classification::BelowThreshold { unattached_days: days },
                                Some(rate) if !product_fits(iops as int, rate as int) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                Some(rate) if (iops as int - iops_baseline(vol.volume_type)) * rate as int <= 0 => result == Classification::BelowThreshold { unattached_days: days },
                                Some(rate) if vol.retention_locked => result == Classification::Protected,
                                Some(rate) => priced_matches(result, (iops as int - iops_baseline(vol.volume_type)) * rate as int, Remediation::ReduceIopsToBaseline),
                            },
                        }
                    },
                },
            },
        },
    },
))]
pub fn classify(check: CheckId, vol: VolumeEvidence, rates: ResolvedRates) -> Classification {
    match vol.scope {
        DependencyScope::Unknown => {
            return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
        }
        DependencyScope::Ec2DescribeVolumes => {}
    }
    match vol.state {
        VolumeState::Unknown => Classification::NotAssessed(NotAssessedReason::StateUnknown),
        VolumeState::InUse => Classification::NotEligible,
        VolumeState::Available => {
            let days = match vol.unattached_days {
                Some(days) => days,
                None => {
                    return Classification::NotAssessed(
                        NotAssessedReason::MissingObservationInterval,
                    );
                }
            };
            if days < 0
                || vol.provisioned_gib < 0
                || match vol.provisioned_iops {
                    Some(iops) => iops < 0,
                    None => false,
                }
            {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            match check {
                CheckId::UnattachedVolume => classify_unattached(vol, rates, days),
                CheckId::DetachedStaleIops => classify_stale_iops(vol, rates, days),
            }
        }
    }
}
}

/// Maximum evidence rows accepted by the consumer boundary.
#[cfg(not(inventory_verus))]
pub const MAX_EVIDENCE_ROWS: usize = 1024;

/// One emitted assessment for a subject and stable check ID.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub subject: &'a str,
    pub check: CheckId,
    pub classification: Classification,
}

/// Consumer intake failure; no partial publication is produced.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsumerError {
    TooManyRows,
    AllocationFailed,
}

#[cfg(not(inventory_verus))]
fn push_assessment<'a>(
    out: &mut Vec<Assessment<'a>>,
    subject: &'a str,
    check: CheckId,
    classification: Classification,
) -> Result<(), ConsumerError> {
    out.try_reserve(1)
        .map_err(|_| ConsumerError::AllocationFailed)?;
    out.push(Assessment {
        subject,
        check,
        classification,
    });
    Ok(())
}

/// Consumer boundary: turns observed EBS evidence into assessments, one item per
/// `(subject, stable ID)`. Repeated identical evidence is deduplicated; repeated
/// evidence that disagrees for one subject fails closed as `ConflictingEvidence`
/// for both IDs of that subject. Input beyond [`MAX_EVIDENCE_ROWS`] is rejected
/// before any assessment is produced.
#[cfg(not(inventory_verus))]
pub fn assess_ebs<'a>(
    rows: &[(&'a str, VolumeEvidence)],
    rates: ResolvedRates,
) -> Result<Vec<Assessment<'a>>, ConsumerError> {
    if rows.len() > MAX_EVIDENCE_ROWS {
        return Err(ConsumerError::TooManyRows);
    }
    let mut subjects = HashMap::new();
    subjects
        .try_reserve(rows.len())
        .map_err(|_| ConsumerError::AllocationFailed)?;
    for &(subject, evidence) in rows {
        let (first, conflicting) = subjects.entry(subject).or_insert((evidence, false));
        *conflicting |= *first != evidence;
    }
    let mut out = Vec::new();
    for &(subject, _) in rows {
        // Removing the subject emits it once, at its first row.
        let Some((evidence, conflicting)) = subjects.remove(subject) else {
            continue;
        };
        for spec in CHECK_TABLE {
            let classification = if conflicting {
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            } else {
                classify(spec.id, evidence, rates)
            };
            push_assessment(&mut out, subject, spec.id, classification)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
