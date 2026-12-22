#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    ExcessThroughput,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    ExcessIops,
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int, threshold: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    #[cfg_attr(flux, flux::field(CheckId[code]))]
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

#[cfg(inventory_verus)]
verus! {
    pub open spec fn throughput_rule_spec() -> Rule {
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

    pub open spec fn iops_rule_spec() -> Rule {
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

    pub open spec fn rule_for_spec(check: CheckId) -> Rule {
        match check {
            CheckId::ExcessThroughput => throughput_rule_spec(),
            CheckId::ExcessIops => iops_rule_spec(),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn() -> Rule[0, 125]))]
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
#[cfg_attr(flux, flux::sig(fn() -> Rule[1, 3000]))]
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
    flux::sig(fn(check: CheckId[@code]) -> Rule[code, if code == 0 { 125 } else { 3000 }])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == rule_for_spec(check),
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(provisioned: int, present: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    #[cfg_attr(flux, flux::field(i128[provisioned]))]
    pub provisioned: i128,
    #[cfg_attr(flux, flux::field(Option<i128>[present]))]
    pub max_observed: Option<i128>,
    pub lookback_days: Option<u16>,
}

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
}

#[cfg(not(inventory_verus))]
pub(crate) const STORAGE_SCALE: i128 = 10_000_000_000;
#[cfg(not(inventory_verus))]
pub(crate) const STORAGE_MICROS_SCALE: i128 = 10_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (provisioned >= 0 && observed >= 0),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(observed: i128, provisioned: i128) -> bool[provisioned >= 0 && observed >= 0])
)]
pub(crate) fn quantities_valid_values(observed: i128, provisioned: i128) -> bool {
    provisioned >= 0 && observed >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (provisioned > threshold && observed <= threshold),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(observed: i128, provisioned: i128, threshold: i128) -> bool[provisioned > threshold && observed <= threshold])
)]
pub(crate) fn qualifies_values(observed: i128, provisioned: i128, threshold: i128) -> bool {
    provisioned > threshold && observed <= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() <==> i128::MIN as int <= provisioned as int - threshold as int
        && provisioned as int - threshold as int <= i128::MAX as int,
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
    flux::sig(fn(scaled_quantity: i128, scaled_amount: i128) -> Result<ExcessPrice{v: v.priced_quantity == scaled_quantity / 10000000000 && v.monthly_micros == scaled_amount / 10000}, StoragePriceError>)
)]
pub(crate) fn storage_excess_price_from_scaled(
    scaled_quantity: i128,
    scaled_amount: i128,
) -> Result<ExcessPrice, StoragePriceError> {
    if scaled_quantity < 0 || scaled_amount < 0 {
        return Err(StoragePriceError::Negative);
    }
    if scaled_quantity % STORAGE_SCALE != 0 {
        return Err(StoragePriceError::FractionalQuantity);
    }
    if scaled_amount % STORAGE_MICROS_SCALE != 0 {
        return Err(StoragePriceError::FractionalMicros);
    }
    let priced_quantity = scaled_quantity / 10_000_000_000;
    let monthly_micros = scaled_amount / 10_000;
    Ok(ExcessPrice {
        priced_quantity,
        monthly_micros,
    })
}

#[cfg(not(inventory_verus))]
pub(crate) fn quantities_valid(vol: VolumeEvidence) -> bool {
    vol.provisioned >= 0
        && match vol.max_observed {
            Some(observed) => quantities_valid_values(observed, vol.provisioned),
            None => true,
        }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(vol: VolumeEvidence[@provisioned, @present], threshold: i128) -> bool{result: !present => !result}))]
pub fn qualifies(vol: VolumeEvidence, threshold: i128) -> bool {
    match vol.max_observed {
        Some(observed) => qualifies_values(observed, vol.provisioned, threshold),
        None => false,
    }
}

#[cfg(not(inventory_verus))]
pub fn excess_of(vol: VolumeEvidence, threshold: i128) -> i128 {
    checked_excess(vol.provisioned, threshold).unwrap_or_default()
}
