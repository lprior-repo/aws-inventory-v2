//! webs01 — EBS waste checks: `unattached volume` and `detached stale provisioned
//! IOPS`.
//!
//! Pure, deterministic, table-driven; no I/O. Two independent stable IDs share the
//! EC2 volume observation (`ec2:DescribeVolumes`) but never share a priced
//! component:
//!
//! | ID | Eligible kind | AWS source / units | Evidenced signal | Threshold / lookback | Priced component |
//! |---|---|---|---|---|---|
//! | `webs01.unattached_volume` | any evidenced `available` EBS volume | `ec2:DescribeVolumes` state, `Size` (GiB), and `VolumeType`; GiB-month | `state = available` continuously across the observed interval; a single `CreateTime` does not prove detach duration | `unattached_days >= 7`, 30-day pricing period | `provisioned_gib * storage_rate_per_gib_month` |
//! | `webs01.detached_stale_iops` | evidenced `available` volume of a type that bills provisioned IOPS (`io1`, `io2`, or `gp3` above its 3000 free baseline) | `ec2:DescribeVolumes` state, `Iops`; IOPS-month | `state = available` across the observed interval plus proven `provisioned_iops` | `unattached_days >= 14`, 30-day pricing period | `(provisioned_iops - free_baseline) * iops_rate_per_unit_month` |
//!
//! Unattached duration requires a bounded history/observation interval that
//! confirms the volume remained `available`; volume creation time alone is not
//! evidence of how long it has been detached. The caller supplies that proven
//! duration in `unattached_days`; absent history is not assessed.
//!
//! Provisioned-IOPS eligibility: only `io1`, `io2`, and `gp3` (above its 3000
//! free baseline) bill provisioned IOPS. `gp2` derives its IOPS from size,
//! `standard`, `sc1`, and `st1` bill neither provisioned IOPS nor a free
//! baseline, so a stale-detached volume of one of those types is
//! [`Classification::NotEligible`] for the stale-IOPS ID, never priced.
//!
//! Exclusions: a volume whose evidenced state is `in-use` is not eligible; an
//! unknown state, a missing observation interval, or an unknown dependency scope
//! is not assessed. A retention-locked volume still prices its waste but emits no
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

// The production types and classifier are shared by Cargo and Verus. Verified
// contracts below describe the public entry; there is no alternate classifier.

#[cfg_attr(inventory_verus, verus_verify)]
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
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnattachedVolume => "webs01.unattached_volume",
            CheckId::DetachedStaleIops => "webs01.detached_stale_iops",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    DeleteVolume,
    ReduceIopsToBaseline,
}

#[cfg_attr(inventory_verus, verus_verify)]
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
    /// Dependency scope that produced the evidence; unknown fails closed.
    pub scope: DependencyScope,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRates {
    /// Monthly USD micros per GiB-month, resolved from an authoritative price;
    /// `None` means no supported price is available.
    storage_usd_micros_per_gib_month: Option<i128>,
    /// Monthly USD micros per provisioned IOPS-month; `None` means no supported
    /// price is available. Values use the USD-micros scale, not whole dollars.
    iops_usd_micros_per_unit_month: Option<i128>,
}

/// A resolved EBS price cannot be represented as a USD-micros rate.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RateResolutionError {
    #[error("EBS price has the wrong currency")]
    Currency,
    #[error("EBS price has the wrong billing unit")]
    Unit,
    #[error("EBS price is not exact at USD-micros precision")]
    InexactMicros,
}

impl ResolvedRates {
    /// Constructs rates already resolved to USD micros per billing unit.
    /// Prefer [`Self::from_price_rates`] whenever authoritative price data exists.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.storage_usd_micros_per_gib_month == storage_usd_micros_per_gib_month,
        result.iops_usd_micros_per_unit_month == iops_usd_micros_per_unit_month,
    ))]
    pub const fn from_usd_micros(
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
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.storage_usd_micros_per_gib_month
    ))]
    pub const fn storage_usd_micros_per_gib_month(self) -> Option<i128> {
        self.storage_usd_micros_per_gib_month
    }

    /// Monthly USD micros per provisioned IOPS-month, if resolved.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == self.iops_usd_micros_per_unit_month
    ))]
    pub const fn iops_usd_micros_per_unit_month(self) -> Option<i128> {
        self.iops_usd_micros_per_unit_month
    }
}

#[cfg(not(inventory_verus))]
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
            if scaled % 10_000 != 0 {
                return Err(RateResolutionError::InexactMicros);
            }
            Ok(scaled / 10_000)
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

pub const UNATTACHED_STALE_DAYS: i128 = 7;
pub const STALE_IOPS_STALE_DAYS: i128 = 14;
pub const LOOKBACK_DAYS: i128 = 30;
pub const GP3_FREE_IOPS: i128 = 3000;

/// Specification predicates only: arithmetic bounds, eligibility and result
/// shape. The executable decision remains the single native function below.
#[cfg(inventory_verus)]
verus! {
    pub open spec fn invalid_quantity(vol: VolumeEvidence) -> bool {
        vol.provisioned_gib < 0 || match vol.provisioned_iops {
            Some(iops) => iops < 0,
            None => false,
        }
    }

    pub open spec fn bills_iops(volume_type: VolumeType) -> bool {
        match volume_type {
            VolumeType::Io1 | VolumeType::Io2 | VolumeType::Gp3 => true,
            _ => false,
        }
    }

    pub open spec fn iops_baseline(volume_type: VolumeType) -> int {
        if volume_type == VolumeType::Gp3 { GP3_FREE_IOPS as int } else { 0 }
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
        expected_remediation: Option<Remediation>,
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
    eligible_kind: "any evidenced available EBS volume",
    aws_source: "ec2:DescribeVolumes state, Size, and VolumeType plus continuous available-state observation history",
    quantity_unit: "GiB-month",
    evidenced_signal: "state=available throughout a bounded successive-observation interval; CreateTime alone does not prove detach duration",
    stale_days_threshold: UNATTACHED_STALE_DAYS,
    lookback_days: LOOKBACK_DAYS,
    requires_proven_iops: false,
    exclusions: "state=in-use, unknown state, missing observation interval or dependency scope",
    remediation: Remediation::DeleteVolume,
};

#[cfg(not(inventory_verus))]
const STALE_IOPS_SPEC: CheckSpec = CheckSpec {
    id: CheckId::DetachedStaleIops,
    eligible_kind: "evidenced available volume of a type that bills provisioned IOPS (io1, io2, gp3 above 3000) with proven IOPS above its free baseline",
    aws_source: "ec2:DescribeVolumes state and Iops plus continuous available-state observation history",
    quantity_unit: "IOPS-month",
    evidenced_signal: "state=available throughout a bounded successive-observation interval and proven provisioned_iops",
    stale_days_threshold: STALE_IOPS_STALE_DAYS,
    lookback_days: LOOKBACK_DAYS,
    requires_proven_iops: true,
    exclusions: "state=in-use, unknown state, missing observation interval, provisioned IOPS or dependency scope",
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == iops_baseline(volume_type),
))]
pub const fn free_iops_baseline(volume_type: VolumeType) -> i128 {
    match volume_type {
        VolumeType::Gp3 => GP3_FREE_IOPS,
        VolumeType::Io1
        | VolumeType::Io2
        | VolumeType::Gp2
        | VolumeType::Standard
        | VolumeType::Sc1
        | VolumeType::St1 => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == bills_iops(volume_type),
))]
pub const fn bills_provisioned_iops(volume_type: VolumeType) -> bool {
    match volume_type {
        VolumeType::Io1 | VolumeType::Io2 | VolumeType::Gp3 => true,
        VolumeType::Gp2 | VolumeType::Standard | VolumeType::Sc1 | VolumeType::St1 => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if check == CheckId::UnattachedVolume {
        UNATTACHED_STALE_DAYS
    } else {
        STALE_IOPS_STALE_DAYS
    },
))]
pub const fn stale_threshold(check: CheckId) -> i128 {
    match check {
        CheckId::UnattachedVolume => UNATTACHED_STALE_DAYS,
        CheckId::DetachedStaleIops => STALE_IOPS_STALE_DAYS,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == LOOKBACK_DAYS))]
pub const fn lookback_days(_check: CheckId) -> i128 {
    LOOKBACK_DAYS
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if check == CheckId::UnattachedVolume {
        Remediation::DeleteVolume
    } else {
        Remediation::ReduceIopsToBaseline
    },
))]
pub const fn remediation_for(check: CheckId) -> Remediation {
    match check {
        CheckId::UnattachedVolume => Remediation::DeleteVolume,
        CheckId::DetachedStaleIops => Remediation::ReduceIopsToBaseline,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (days >= threshold)))]
const fn threshold_met(days: i128, threshold: i128) -> bool {
    days >= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match vol.provisioned_iops {
        Some(iops) => iops < 0,
        None => false,
    },
))]
fn neg_iops(vol: VolumeEvidence) -> bool {
    match vol.provisioned_iops {
        Some(iops) => iops < 0,
        None => false,
    }
}

/// Shared evidence-to-savings adapter for this slice; see [`intake`] docs.
#[cfg(not(inventory_verus))]
pub mod intake;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == !invalid_quantity(vol)))]
fn quantities_valid(vol: VolumeEvidence) -> bool {
    vol.provisioned_gib >= 0 && !neg_iops(vol)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == product_fits(left as int, right as int),
    result is Some ==> result->Some_0 as int == left as int * right as int,
))]
fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == difference_fits(left as int, right as int),
    result is Some ==> result->Some_0 as int == left as int - right as int,
))]
fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    if days < 0 || invalid_quantity(vol) {
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match rates.storage_usd_micros_per_gib_month {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
            Some(rate) if rate < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(rate) if days < UNATTACHED_STALE_DAYS => result == Classification::BelowThreshold { unattached_days: days },
            Some(rate) if !product_fits(vol.provisioned_gib as int, rate as int) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(rate) if vol.provisioned_gib as int * rate as int <= 0 => result == Classification::BelowThreshold { unattached_days: days },
            Some(rate) => priced_matches(
                result,
                vol.provisioned_gib as int * rate as int,
                if vol.retention_locked { None } else { Some(Remediation::DeleteVolume) },
            ),
        }
    },
))]
pub fn classify_unattached(
    vol: VolumeEvidence,
    rates: ResolvedRates,
    days: i128,
) -> Classification {
    if days < 0 || !quantities_valid(vol) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let storage_rate = match rates.storage_usd_micros_per_gib_month {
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
    Classification::Priced {
        monthly_savings: savings,
        remediation: if vol.retention_locked {
            None
        } else {
            Some(remediation_for(CheckId::UnattachedVolume))
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    if !bills_iops(vol.volume_type) {
        result == Classification::NotEligible
    } else {
        match vol.provisioned_iops {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops),
            Some(iops) if days < 0 || invalid_quantity(vol) => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(iops) if !difference_fits(iops as int, iops_baseline(vol.volume_type)) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(iops) if iops as int - iops_baseline(vol.volume_type) <= 0 => result == Classification::BelowThreshold { unattached_days: days },
            Some(iops) => match rates.iops_usd_micros_per_unit_month {
                None => result == Classification::NotAssessed(NotAssessedReason::MissingIopsRate),
                Some(rate) if rate < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
                Some(rate) if days < STALE_IOPS_STALE_DAYS => result == Classification::BelowThreshold { unattached_days: days },
                Some(rate) if !product_fits(iops as int - iops_baseline(vol.volume_type), rate as int) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(rate) if (iops as int - iops_baseline(vol.volume_type)) * rate as int <= 0 => result == Classification::BelowThreshold { unattached_days: days },
                Some(rate) => priced_matches(
                    result,
                    (iops as int - iops_baseline(vol.volume_type)) * rate as int,
                    if vol.retention_locked { None } else { Some(Remediation::ReduceIopsToBaseline) },
                ),
            },
        }
    },
))]
pub fn classify_stale_iops(
    vol: VolumeEvidence,
    rates: ResolvedRates,
    days: i128,
) -> Classification {
    if !bills_provisioned_iops(vol.volume_type) {
        return Classification::NotEligible;
    }
    let iops = match vol.provisioned_iops {
        Some(iops) => iops,
        None => return Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops),
    };
    if days < 0 || !quantities_valid(vol) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let baseline = free_iops_baseline(vol.volume_type);
    let excess = match checked_difference(iops, baseline) {
        Some(excess) => excess,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if excess <= 0 {
        return Classification::BelowThreshold {
            unattached_days: days,
        };
    }
    let rate = match rates.iops_usd_micros_per_unit_month {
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
    Classification::Priced {
        monthly_savings: savings,
        remediation: if vol.retention_locked {
            None
        } else {
            Some(remediation_for(CheckId::DetachedStaleIops))
        },
    }
}

/// Public evidence-to-savings entry. Concrete quantities and rates are bound
/// here and classified by the same production body verified above.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match vol.scope {
        DependencyScope::Unknown => result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        DependencyScope::Ec2DescribeVolumes => match vol.state {
            VolumeState::Unknown => result == Classification::NotAssessed(NotAssessedReason::StateUnknown),
            VolumeState::InUse => result == Classification::NotEligible,
            VolumeState::Available => match vol.unattached_days {
                None => result == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
                Some(days) if days < 0 || invalid_quantity(vol) => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                Some(days) => match check {
                    CheckId::UnattachedVolume => match rates.storage_usd_micros_per_gib_month {
                        None => result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
                        Some(rate) if rate < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
                        Some(rate) if days < UNATTACHED_STALE_DAYS => result == Classification::BelowThreshold { unattached_days: days },
                        Some(rate) if !product_fits(vol.provisioned_gib as int, rate as int) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(rate) if vol.provisioned_gib as int * rate as int <= 0 => result == Classification::BelowThreshold { unattached_days: days },
                        Some(rate) => priced_matches(result, vol.provisioned_gib as int * rate as int, if vol.retention_locked { None } else { Some(Remediation::DeleteVolume) }),
                    },
                    CheckId::DetachedStaleIops => if !bills_iops(vol.volume_type) {
                        result == Classification::NotEligible
                    } else {
                        match vol.provisioned_iops {
                            None => result == Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops),
                            Some(iops) if !difference_fits(iops as int, iops_baseline(vol.volume_type)) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                            Some(iops) if iops as int - iops_baseline(vol.volume_type) <= 0 => result == Classification::BelowThreshold { unattached_days: days },
                            Some(iops) => match rates.iops_usd_micros_per_unit_month {
                                None => result == Classification::NotAssessed(NotAssessedReason::MissingIopsRate),
                                Some(rate) if rate < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
                                Some(rate) if days < STALE_IOPS_STALE_DAYS => result == Classification::BelowThreshold { unattached_days: days },
                                Some(rate) if !product_fits(iops as int - iops_baseline(vol.volume_type), rate as int) => result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                                Some(rate) if (iops as int - iops_baseline(vol.volume_type)) * rate as int <= 0 => result == Classification::BelowThreshold { unattached_days: days },
                                Some(rate) => priced_matches(result, (iops as int - iops_baseline(vol.volume_type)) * rate as int, if vol.retention_locked { None } else { Some(Remediation::ReduceIopsToBaseline) }),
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
    let mut out = Vec::new();
    for (index, &(subject, evidence)) in rows.iter().enumerate() {
        if rows
            .get(..index)
            .is_some_and(|earlier| earlier.iter().any(|&(seen, _)| seen == subject))
        {
            continue;
        }
        let conflicting = rows
            .iter()
            .any(|&(seen, other)| seen == subject && other != evidence);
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

#[cfg(kani)]
mod kani_proofs;
