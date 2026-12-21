//! Pure EBS gp3 policy, threshold, excess, and storage-scaling kernel.
//!
//! The production adapter in `webs03.rs` and the native deployment adapter use
//! these functions directly; the Flux proof binds this same file.

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per gp3 performance dimension.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExcessThroughput,
    ExcessIops,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match check {
        CheckId::ExcessThroughput => "webs03.excess_gp3_throughput",
        CheckId::ExcessIops => "webs03.excess_gp3_iops",
    },
))]
pub const fn check_id_str(check: CheckId) -> &'static str {
    match check {
        CheckId::ExcessThroughput => "webs03.excess_gp3_throughput",
        CheckId::ExcessIops => "webs03.excess_gp3_iops",
    }
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        check_id_str(*self)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeKind {
    Gp3,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwsSource {
    Config,
    CloudWatch,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceUnit {
    ThroughputMibs,
    Iops,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    Known,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionStatus {
    Unprotected,
    Protected,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetentionStatus {
    None,
    Retained,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReduceThroughput,
    ReduceIops,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gp3Baseline {
    pub included_throughput_mibs: i128,
    pub included_iops: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.included_throughput_mibs == 125 && result.included_iops == 3000,
))]
pub const fn baseline_default() -> Gp3Baseline {
    Gp3Baseline {
        included_throughput_mibs: 125,
        included_iops: 3000,
    }
}

#[cfg(not(inventory_verus))]
impl Gp3Baseline {
    pub const fn aws_default() -> Self {
        baseline_default()
    }
}

/// Complete policy metadata for one stable ID. Both exclusion flags are
/// explicit table entries rather than implicit caller behavior.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(threshold: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub check: CheckId,
    #[cfg_attr(flux, flux::field(i128[threshold]))]
    pub threshold: i128,
    pub lookback_days: u16,
    pub eligible_kind: VolumeKind,
    pub config_source: AwsSource,
    pub metric_source: AwsSource,
    pub unit: EvidenceUnit,
    pub honor_protection: bool,
    pub honor_retention: bool,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn() -> Rule[125]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check == CheckId::ExcessThroughput
        && result.eligible_kind == VolumeKind::Gp3
        && result.config_source == AwsSource::Config
        && result.metric_source == AwsSource::CloudWatch
        && result.unit == EvidenceUnit::ThroughputMibs
        && result.threshold == 125
        && result.lookback_days == 30
        && result.remediation == Remediation::ReduceThroughput
        && result.honor_protection
        && result.honor_retention,
))]
pub const fn throughput_rule() -> Rule {
    Rule {
        check: CheckId::ExcessThroughput,
        threshold: 125,
        lookback_days: 30,
        eligible_kind: VolumeKind::Gp3,
        config_source: AwsSource::Config,
        metric_source: AwsSource::CloudWatch,
        unit: EvidenceUnit::ThroughputMibs,
        honor_protection: true,
        honor_retention: true,
        remediation: Remediation::ReduceThroughput,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn() -> Rule[3000]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check == CheckId::ExcessIops
        && result.eligible_kind == VolumeKind::Gp3
        && result.config_source == AwsSource::Config
        && result.metric_source == AwsSource::CloudWatch
        && result.unit == EvidenceUnit::Iops
        && result.threshold == 3000
        && result.lookback_days == 30
        && result.remediation == Remediation::ReduceIops
        && result.honor_protection
        && result.honor_retention,
))]
pub const fn iops_rule() -> Rule {
    Rule {
        check: CheckId::ExcessIops,
        threshold: 3000,
        lookback_days: 30,
        eligible_kind: VolumeKind::Gp3,
        config_source: AwsSource::Config,
        metric_source: AwsSource::CloudWatch,
        unit: EvidenceUnit::Iops,
        honor_protection: true,
        honor_retention: true,
        remediation: Remediation::ReduceIops,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(check: CheckId) -> Rule[if check == CheckId::ExcessThroughput { 125 } else { 3000 }])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match check {
        CheckId::ExcessThroughput => throughput_rule(),
        CheckId::ExcessIops => iops_rule(),
    },
))]
pub const fn rule_for(check: CheckId) -> Rule {
    match check {
        CheckId::ExcessThroughput => throughput_rule(),
        CheckId::ExcessIops => iops_rule(),
    }
}

#[cfg(not(inventory_verus))]
impl Rule {
    pub const THROUGHPUT: Rule = throughput_rule();
    pub const IOPS: Rule = iops_rule();

    pub const fn id(&self) -> &'static str {
        self.check.as_str()
    }

    pub const fn remediation_guidance(&self) -> &'static str {
        match self.remediation {
            Remediation::ReduceThroughput => {
                "reduce gp3 provisioned throughput toward measured need after protection and retention review"
            }
            Remediation::ReduceIops => {
                "reduce gp3 provisioned IOPS toward measured need after protection and retention review"
            }
        }
    }
}

#[cfg(not(inventory_verus))]
pub const RULES: [Rule; 2] = [Rule::THROUGHPUT, Rule::IOPS];

/// Dimension quantities. Absent observations and intervals mean unknown.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub provisioned: i128,
    pub max_observed: Option<i128>,
    pub lookback_days: Option<u16>,
}

/// Deployment evidence required at the production waste boundary.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeploymentEvidence {
    pub volume: VolumeEvidence,
    pub kind: Option<VolumeKind>,
    pub config_source: Option<AwsSource>,
    pub metric_source: Option<AwsSource>,
    pub unit: Option<EvidenceUnit>,
    pub scope: DependencyScope,
    pub protection: ProtectionStatus,
    pub retention: RetentionStatus,
}

/// Legacy per-unit rate used only by the original dimension-level controls.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExcessRate {
    pub micros_per_unit_month: i128,
    pub priced_quantity: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingRequiredField,
    IneligibleKind,
    MissingAwsSource,
    UnitMismatch,
    UnknownDependencyScope,
    UnknownProtection,
    UnknownRetention,
    MissingObservation,
    InsufficientLookback,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpriced {
    NoProvenRate,
    QuantityMismatch,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protection,
    Retention,
}

/// A proven total for the exact excess. This is the production pricing join
/// and supports tiered components without inventing a per-unit rate.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(priced_quantity: int, monthly_micros: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExcessPrice {
    #[cfg_attr(flux, flux::field(i128[priced_quantity]))]
    pub priced_quantity: i128,
    #[cfg_attr(flux, flux::field(i128[monthly_micros]))]
    pub monthly_micros: i128,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoragePriceError {
    Negative,
    FractionalQuantity,
    FractionalMicros,
    QuantityOverflow,
    AmountOverflow,
}

#[cfg(not(inventory_verus))]
pub(crate) const STORAGE_SCALE: i128 = 10_000_000_000;
#[cfg(not(inventory_verus))]
pub(crate) const STORAGE_MICROS_SCALE: i128 = 10_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (provisioned >= 0 && match max_observed {
        Some(observed) => observed >= 0,
        None => true,
    }),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(provisioned: i128, max_observed: Option<i128[@observed]>[@present]) -> bool[
        v == (0 <= provisioned && (present ==> 0 <= observed))
    ])
)]
pub(crate) fn quantities_valid_values(provisioned: i128, max_observed: Option<i128>) -> bool {
    provisioned >= 0
        && match max_observed {
            Some(observed) => observed >= 0,
            None => true,
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (provisioned > threshold && match max_observed {
        Some(observed) => observed <= threshold,
        None => false,
    }),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(
        provisioned: i128,
        max_observed: Option<i128[@observed]>[@present],
        threshold: i128
    ) -> bool[v == (provisioned > threshold && present && observed <= threshold)])
)]
pub(crate) fn qualifies_values(
    provisioned: i128,
    max_observed: Option<i128>,
    threshold: i128,
) -> bool {
    provisioned > threshold
        && match max_observed {
            Some(observed) => observed <= threshold,
            None => false,
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= provisioned as int - threshold as int
        && provisioned as int - threshold as int <= i128::MAX as int),
    result.is_some() ==> result.unwrap() as int == provisioned as int - threshold as int,
))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(provisioned: i128, threshold: i128) -> Option<i128[provisioned - threshold]>[
        i128::MIN <= provisioned - threshold && provisioned - threshold <= i128::MAX
    ])
)]
pub(crate) fn checked_excess(provisioned: i128, threshold: i128) -> Option<i128> {
    provisioned.checked_sub(threshold)
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(scaled_quantity: i128, scaled_amount: i128) -> Result<
        ExcessPrice[scaled_quantity / 10000000000, scaled_amount / 10000],
        StoragePriceError
    >[
        0 <= scaled_quantity && 0 <= scaled_amount
        && scaled_quantity % 10000000000 == 0
        && scaled_amount % 10000 == 0
    ])
)]
pub(crate) fn storage_excess_price_from_scaled(
    scaled_quantity: i128,
    scaled_amount: i128,
) -> Result<ExcessPrice, StoragePriceError> {
    if scaled_quantity < 0 || scaled_amount < 0 {
        return Err(StoragePriceError::Negative);
    }
    if scaled_quantity.checked_rem(STORAGE_SCALE) != Some(0) {
        return Err(StoragePriceError::FractionalQuantity);
    }
    if scaled_amount.checked_rem(STORAGE_MICROS_SCALE) != Some(0) {
        return Err(StoragePriceError::FractionalMicros);
    }
    let priced_quantity = scaled_quantity
        .checked_div(STORAGE_SCALE)
        .ok_or(StoragePriceError::QuantityOverflow)?;
    let monthly_micros = scaled_amount
        .checked_div(STORAGE_MICROS_SCALE)
        .ok_or(StoragePriceError::AmountOverflow)?;
    Ok(ExcessPrice {
        priced_quantity,
        monthly_micros,
    })
}

#[cfg(not(inventory_verus))]
pub(crate) fn quantities_valid(vol: VolumeEvidence) -> bool {
    quantities_valid_values(vol.provisioned, vol.max_observed)
}

#[cfg(not(inventory_verus))]
pub fn qualifies(vol: VolumeEvidence, threshold: i128) -> bool {
    qualifies_values(vol.provisioned, vol.max_observed, threshold)
}

#[cfg(not(inventory_verus))]
pub fn excess_of(vol: VolumeEvidence, threshold: i128) -> i128 {
    checked_excess(vol.provisioned, threshold).unwrap_or(0)
}
