//! webs04 — EBS waste checks: `underused io2 IOPS` and `unmounted provisioned
//! capacity`.
//!
//! Pure, deterministic, table-driven; no I/O. `classify_with_price_index` is
//! the priced production path; the scalar `classify` helper exists only for
//! pure logic/proof callers and never reads production pricing inputs. One
//! policy row per stable ID,
//! each with its own eligible kind, AWS source and units, evidenced signal,
//! threshold, lookback, exclusions and remediation:
//!
//! | ID | Eligible kind | AWS source / units | Evidenced signal | Threshold / lookback | Priced component | Remediation |
//! |---|---|---|---|---|---|---|
//! | `webs04.underused_io2_iops` | attached `io2` volume with provisioned IOPS above the type's free baseline | `ec2:DescribeVolumes` `VolumeType`/`Iops`/`Attachments` + CloudWatch `VolumeReadOps`/`VolumeWriteOps` counts normalized by period to operations/second | `state = in-use`, complete 30d window, proven provisioned IOPS and p95 of normalized read+write IOPS | `provisioned_iops > max(free_baseline, ceil(1.25 × p95_iops))` | `(provisioned_iops - target) * iops_rate_per_unit_month` | `ReduceProvisionedIops` |
//! | `webs04.unmounted_provisioned_capacity` | any EBS volume in evidenced `available` state | `ec2:DescribeVolumes` `State`/`Size` + a complete observed interval from attachment-state telemetry; GiB-month | `state = available` plus complete unattached-duration observation | `unattached_days >= 7` | `provisioned_gib * storage_rate_per_gib_month` | `DeleteVolume` |
//!
//! Exclusions: an `available` volume is not eligible for the io2 IOPS ID, an
//! `in-use` volume is not eligible for the unmounted ID, and an unknown state
//! or missing observation interval is not assessed. A retention-locked or
//! protected volume still prices its waste but emits no cleanup guidance. A
//! hygiene flag alone never produces a billing claim: the priced component is
//! the computed monthly cost of the proven quantity. Pricing is joined only on
//! proven quantities; missing required evidence yields [`Disposition::NotAssessed`],
//! never a zero, a negative, or a savings claim.

use crate::prices::p01::{Currency, Unit};
#[cfg(not(inventory_verus))]
use crate::prices::p02::{PriceIndex, PriceInstant};
#[cfg(not(inventory_verus))]
use crate::prices::rate::{RateQuery, resolve_rate};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::{Kind, Region, ResourceId, ResourceKey};
#[cfg(not(inventory_verus))]
use inventory_fleet_core::Partition;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// An attached `io2` volume whose provisioned IOPS exceed the 1.25× p95
    /// target while the 30-day utilization window is complete.
    UnderusedIo2Iops,
    /// Any evidenced `available` volume unmounted for at least the stale window.
    UnmountedProvisionedCapacity,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnderusedIo2Iops => "webs04.underused_io2_iops",
            CheckId::UnmountedProvisionedCapacity => "webs04.unmounted_provisioned_capacity",
        }
    }

    /// Stable wire-level identifier used for finding registration.
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::UnderusedIo2Iops => b"webs04.underused_io2_iops",
            CheckId::UnmountedProvisionedCapacity => b"webs04.unmounted_provisioned_capacity",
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
    /// The state was not observed; unknown is never treated as either state.
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    Protected,
    Retained,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReduceProvisionedIops,
    DeleteVolume,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UtilizationObservation {
    /// Observed p95 utilization (IOPS) over the 30-day lookback window.
    pub p95: i128,
    /// The 30-day observation window is complete; false is never treated as zero.
    pub window_complete_30d: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeId(pub &'static str);

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub volume_id: VolumeId,
    pub volume_type: VolumeType,
    pub state: VolumeState,
    /// Provisioned GiB (whole units, scaled 1:1) when separately proven.
    pub provisioned_gib: Option<i128>,
    /// Provisioned IOPS when separately proven; `None` when not observed.
    pub provisioned_iops: Option<i128>,
    pub observed_iops_p95: Option<UtilizationObservation>,
    /// Observed unattached duration in days; `None` means the observation
    /// interval is unknown, never zero.
    pub unattached_days: Option<i128>,
    /// Protection or retention lock; blocks cleanup guidance but not pricing.
    pub protection: ProtectionState,
    /// Arithmetic-only fixture data, excluded from production builds.
    #[cfg(any(test, inventory_verus))]
    pub iops_rate_per_unit_month: Option<i128>,
    #[cfg(any(test, inventory_verus))]
    pub storage_rate_per_gib_month: Option<i128>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// The evidenced volume state was not observed.
    StateUnknown,
    /// A required field is missing for this ID.
    MissingRequiredField,
    /// The unattached-duration observation interval is missing.
    MissingObservationInterval,
    /// The utilization observation is missing for this ID.
    MissingUtilizationEvidence,
    /// The 30-day utilization window is incomplete.
    ObservationIncomplete,
    /// A quantity (GiB, days, IOPS, p95) is negative.
    InvalidQuantity,
    /// A resolved per-unit rate is negative.
    InvalidRate,
    /// No matching price component was available.
    MissingPriceEvidence,
    /// The price index scope or publication date is inconsistent.
    MissingPricingScope,
    /// The resolved offer has an incompatible source currency or billing unit.
    InvalidPriceUnitOrCurrency,
    /// The resolved rate cannot be represented exactly in USD micros.
    UnrepresentablePrice,
    /// A required multiply/subtract would overflow i128.
    ArithmeticOverflow,
    /// Multiple non-identical observations were supplied for this volume.
    ConflictingObservations,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    /// Provisioned capacity sits at or below the evidenced target.
    NoRemovableCapacity,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicReason {
    /// The per-unit rate could not be resolved from the indexed price source.
    MissingPriceQuote,
    /// The indexed rate cannot be represented exactly in USD micros per unit.
    UnrepresentablePrice,
    /// A resolved rate produces no positive monthly savings claim.
    ZeroMonthlySavings,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    Available,
    BlockedBy(ProtectionState),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    /// Positive removable capacity priced at the resolved per-unit rate.
    Finding {
        removable_quantity: i128,
        monthly_savings: i128,
        guidance: Guidance,
    },
    /// Removable capacity is zero at the exact boundary.
    NoFinding(NoFindingReason),
    /// Positive removable capacity but no resolved rate: no dollar claim.
    NoEconomicClaim(NoEconomicReason),
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Evidence does not match this check's eligible kind.
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Copy))]
pub struct Finding {
    pub volume_id: VolumeId,
    pub check: CheckId,
    pub disposition: Disposition,
    #[cfg(not(inventory_verus))]
    pub resource: ResourceKey,
}

/// The contract policy row for one stable ID: eligible kind, AWS source and
/// units, evidenced signal, threshold, lookback, exclusions and remediation.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const IO2_IOPS_SPEC: CheckSpec = CheckSpec {
    id: CheckId::UnderusedIo2Iops,
    eligible_kind: "attached io2 EBS volume",
    aws_source: "ec2:DescribeVolumes (VolumeType, Iops, Attachments) + CloudWatch VolumeReadOps/VolumeWriteOps counts normalized by period",
    units: "AWS Price List USD per IOPS-month; reported savings in USD micros",
    signal: "in-use state, complete 30-day p95 of period-normalized read+write operations per second, proven provisioned IOPS",
    threshold: "provisioned_iops > max(free_baseline, ceil(1.25 * p95_iops))",
    lookback: "30-day utilization window, p95",
    exclusions: "available, unknown state, non-io2 volume types, incomplete window",
    remediation: Remediation::ReduceProvisionedIops,
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const UNMOUNTED_CAPACITY_SPEC: CheckSpec = CheckSpec {
    id: CheckId::UnmountedProvisionedCapacity,
    eligible_kind: "available EBS volume",
    aws_source: "ec2:DescribeVolumes (State, Size) + complete attachment-state telemetry interval",
    units: "AWS Price List USD per GiB-month; reported savings in USD micros",
    signal: "available state plus observed unattached_days",
    threshold: "unattached_days >= 7",
    lookback: "observed unattached duration since detach",
    exclusions: "in-use, unknown state, missing observation interval",
    remediation: Remediation::DeleteVolume,
};

/// The policy table; one row per stable ID.
#[cfg_attr(inventory_verus, verus_verify)]
pub const CHECK_TABLE: [CheckSpec; 2] = [IO2_IOPS_SPEC, UNMOUNTED_CAPACITY_SPEC];

#[cfg_attr(inventory_verus, verus_verify)]
pub const fn spec_for(check: CheckId) -> CheckSpec {
    match check {
        CheckId::UnderusedIo2Iops => IO2_IOPS_SPEC,
        CheckId::UnmountedProvisionedCapacity => UNMOUNTED_CAPACITY_SPEC,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const fn free_iops_baseline(volume_type: VolumeType) -> i128 {
    match volume_type {
        VolumeType::Gp3 => 3000,
        _ => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
const fn threshold_days(check: CheckId) -> i128 {
    match check {
        CheckId::UnderusedIo2Iops => 30,
        CheckId::UnmountedProvisionedCapacity => 7,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn headroom(p95: i128) -> Option<i128> {
    p95.checked_mul(5)
        .and_then(|scaled| scaled.checked_add(3))
        .map(|numerator| numerator / 4)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn target(p95: i128, floor: i128) -> Option<i128> {
    let head = headroom(p95)?;
    Some(if head > floor { head } else { floor })
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn guidance_for(protection: ProtectionState) -> Guidance {
    match protection {
        ProtectionState::Unprotected => Guidance::Available,
        other => Guidance::BlockedBy(other),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn classify_iops(ev: &VolumeEvidence, rate: Option<i128>) -> Disposition {
    let obs = match ev.observed_iops_p95 {
        Some(obs) => obs,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence),
    };
    if !obs.window_complete_30d {
        return Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete);
    }
    let prov = match ev.provisioned_iops {
        Some(p) => p,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingRequiredField),
    };
    if prov < 0 || obs.p95 < 0 {
        return Disposition::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let target = match target(obs.p95, free_iops_baseline(ev.volume_type)) {
        Some(t) => t,
        None => return Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    if prov <= target {
        return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity);
    }
    let removable = match prov.checked_sub(target) {
        Some(quantity) => quantity,
        None => return Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    let rate = match rate {
        Some(r) if r >= 0 => r,
        Some(_) => return Disposition::NotAssessed(NotAssessedReason::InvalidRate),
        None => return Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence),
    };
    match removable.checked_mul(rate) {
        Some(0) => Disposition::NoEconomicClaim(NoEconomicReason::ZeroMonthlySavings),
        Some(savings) => Disposition::Finding {
            removable_quantity: removable,
            monthly_savings: savings,
            guidance: guidance_for(ev.protection),
        },
        None => Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn classify_unmounted(ev: &VolumeEvidence, rate: Option<i128>) -> Disposition {
    let days = match ev.unattached_days {
        Some(d) => d,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval),
    };
    if days < 0 {
        return Disposition::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    match ev.provisioned_gib {
        Some(gib) if gib < 0 => {
            return Disposition::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        _ => {}
    }
    let gib = match ev.provisioned_gib {
        Some(g) => g,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingRequiredField),
    };
    if days < threshold_days(CheckId::UnmountedProvisionedCapacity) {
        return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity);
    }
    if gib <= 0 {
        return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity);
    }
    let rate = match rate {
        Some(r) if r >= 0 => r,
        Some(_) => return Disposition::NotAssessed(NotAssessedReason::InvalidRate),
        None => return Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence),
    };
    match gib.checked_mul(rate) {
        Some(0) => Disposition::NoEconomicClaim(NoEconomicReason::ZeroMonthlySavings),
        Some(savings) => Disposition::Finding {
            removable_quantity: gib,
            monthly_savings: savings,
            guidance: guidance_for(ev.protection),
        },
        None => Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

/// Classify one volume against one check. Only an attached `io2` volume is
/// eligible for the IOPS ID; only an evidenced `available` volume is eligible
/// for the unmounted-capacity ID. Each ID uses only its own evidence and rate.
#[cfg_attr(inventory_verus, verus_verify)]
pub fn classify(check: CheckId, ev: &VolumeEvidence) -> Disposition {
    #[cfg(any(test, inventory_verus))]
    {
        classify_test(check, ev)
    }
    #[cfg(not(any(test, inventory_verus)))]
    {
        classify_with_rates(check, ev, None)
    }
}

#[cfg(any(test, inventory_verus))]
fn classify_test(check: CheckId, ev: &VolumeEvidence) -> Disposition {
    let rate = match check {
        CheckId::UnderusedIo2Iops => ev.iops_rate_per_unit_month,
        CheckId::UnmountedProvisionedCapacity => ev.storage_rate_per_gib_month,
    };
    classify_with_rates(check, ev, rate)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn classify_with_rates(check: CheckId, ev: &VolumeEvidence, rate: Option<i128>) -> Disposition {
    if ev.state == VolumeState::Unknown {
        return Disposition::NotAssessed(NotAssessedReason::StateUnknown);
    }
    match check {
        CheckId::UnderusedIo2Iops => {
            if ev.state != VolumeState::InUse || ev.volume_type != VolumeType::Io2 {
                Disposition::NotEligible
            } else {
                classify_iops(ev, rate)
            }
        }
        CheckId::UnmountedProvisionedCapacity => {
            if ev.state != VolumeState::Available {
                Disposition::NotEligible
            } else {
                classify_unmounted(ev, rate)
            }
        }
    }
}

/// One EBS observation bound to its complete typed inventory resource identity
/// and AWS partition before pricing or report projection.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EbsVolumeInput {
    pub partition: Partition,
    pub resource: ResourceKey,
    pub evidence: VolumeEvidence,
}

impl EbsVolumeInput {
    fn matches_scope(&self, context: EbsPricingContext<'_>) -> bool {
        self.partition == context.partition
            && self.resource.account.as_str() == context.account
            && self.resource.region == *context.region
            && self.resource.kind.as_str() == "AWS::EC2::Volume"
            && self.resource.id.as_str() == self.evidence.volume_id.0
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EbsRateSource<'a> {
    pub sku: &'a str,
    pub dimension_code: &'a str,
}

/// Inputs selecting the AWS Price List component for one EBS check and the
/// account/region scope to which its result may be attached. Dimensions are
/// derived from the observed EBS volume type, region, and service; callers
/// cannot supply an unqualified scalar rate.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EbsPricingContext<'a> {
    pub partition: Partition,
    pub account: &'a str,
    pub region: &'a Region,
    pub at: PriceInstant,
    pub iops: EbsRateSource<'a>,
    pub capacity: EbsRateSource<'a>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EbsQuoteUnit {
    IopsMonth,
    GibMonth,
}

/// The validated monthly component quote passed from the AWS index resolver
/// into the same verified classifier used by production.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EbsMonthlyQuote {
    amount_micros_per_unit_month: i128,
    unit: EbsQuoteUnit,
    currency_is_usd: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
fn monthly_quote_from_usd_micros(
    amount_micros_per_unit_month: i128,
    unit: Unit,
) -> Result<EbsMonthlyQuote, NotAssessedReason> {
    let quote_unit = match unit {
        Unit::MonthlyIOPS => EbsQuoteUnit::IopsMonth,
        Unit::GBMonth => EbsQuoteUnit::GibMonth,
        _ => return Err(NotAssessedReason::InvalidPriceUnitOrCurrency),
    };
    Ok(EbsMonthlyQuote {
        amount_micros_per_unit_month,
        unit: quote_unit,
        currency_is_usd: true,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
fn monthly_quote_from_indexed_rate(
    scaled_amount: i128,
    actual_unit: Unit,
    currency_is_usd: bool,
    expected_unit: Unit,
) -> Result<EbsMonthlyQuote, NotAssessedReason> {
    if actual_unit != expected_unit || !currency_is_usd {
        return Err(NotAssessedReason::InvalidPriceUnitOrCurrency);
    }
    if scaled_amount < 0 || scaled_amount % 10_000 != 0 {
        return Err(NotAssessedReason::UnrepresentablePrice);
    }
    monthly_quote_from_usd_micros(scaled_amount / 10_000, expected_unit)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn classify_with_monthly_quote(
    check: CheckId,
    ev: &VolumeEvidence,
    quote: Option<EbsMonthlyQuote>,
) -> Disposition {
    let quote = match quote {
        Some(quote) => quote,
        None => return classify_with_rates(check, ev, None),
    };
    let expected_unit = match check {
        CheckId::UnderusedIo2Iops => EbsQuoteUnit::IopsMonth,
        CheckId::UnmountedProvisionedCapacity => EbsQuoteUnit::GibMonth,
    };
    if quote.unit != expected_unit || !quote.currency_is_usd {
        return Disposition::NotAssessed(NotAssessedReason::InvalidPriceUnitOrCurrency);
    }
    classify_with_rates(check, ev, Some(quote.amount_micros_per_unit_month))
}

#[cfg(not(inventory_verus))]
fn resolve_ebs_monthly_unit_price(
    index: &PriceIndex,
    context: EbsPricingContext<'_>,
    volume_type: VolumeType,
    source: EbsRateSource<'_>,
    unit: Unit,
) -> Result<EbsMonthlyQuote, NotAssessedReason> {
    if !inventory_core::inventory::AccountId::is_valid(context.account)
        || index.partition() != context.partition
        || index.region() != context.region
        || index.source_date() > context.at.date()
    {
        return Err(NotAssessedReason::MissingPricingScope);
    }
    let volume_api_name = match volume_type {
        VolumeType::Gp2 => "gp2",
        VolumeType::Gp3 => "gp3",
        VolumeType::Io1 => "io1",
        VolumeType::Io2 => "io2",
        VolumeType::Standard => "standard",
        VolumeType::Sc1 => "sc1",
        VolumeType::St1 => "st1",
    };
    let usage_type = match unit {
        Unit::MonthlyIOPS => "EBS:VolumeP-IOPS.",
        Unit::GBMonth => "EBS:VolumeUsage.",
        _ => return Err(NotAssessedReason::InvalidPriceUnitOrCurrency),
    };
    let usage_type = format!("{usage_type}{volume_api_name}");
    let region = context.region.as_str();
    let dimensions = [
        ("regionCode", region),
        ("servicecode", "AmazonEC2"),
        ("usagetype", usage_type.as_str()),
        ("volumeApiName", volume_api_name),
    ];
    let resolved = resolve_rate(
        index,
        RateQuery {
            region: context.region,
            sku: source.sku,
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code: source.dimension_code,
            currency: Currency::USD,
            at: context.at,
            tier: 0,
        },
    );
    let Ok(resolved) = resolved else {
        return Err(NotAssessedReason::MissingPriceEvidence);
    };
    let Some(rate) = resolved.rate().as_rate() else {
        return Err(NotAssessedReason::MissingPriceEvidence);
    };
    monthly_quote_from_indexed_rate(
        rate.amount().scaled_units(),
        rate.unit(),
        rate.amount().currency() == Currency::USD,
        unit,
    )
}

#[cfg(not(inventory_verus))]
fn should_resolve_price(check: CheckId, ev: &VolumeEvidence) -> bool {
    match check {
        CheckId::UnderusedIo2Iops => matches!(
            (ev.provisioned_iops, ev.observed_iops_p95),
            (Some(provisioned), Some(observation))
                if provisioned >= 0
                    && observation.p95 >= 0
                    && observation.window_complete_30d
                    && target(observation.p95, free_iops_baseline(ev.volume_type))
                        .is_some_and(|target| provisioned > target)
        ),
        CheckId::UnmountedProvisionedCapacity => matches!(
            (ev.provisioned_gib, ev.unattached_days),
            (Some(gib), Some(days))
                if gib > 0 && days >= threshold_days(check)
        ),
    }
}

#[cfg(not(inventory_verus))]
/// Classify an EBS volume with a rate resolved from a regional AWS Price List
/// index. The exact product dimensions, `OnDemand` term, USD currency, rate
/// unit, effective instant, partition and publication date are checked before
/// the computed per-unit price can reach the savings calculation.
#[cfg(not(inventory_verus))]
pub fn classify_with_price_index(
    check: CheckId,
    input: &EbsVolumeInput,
    index: &PriceIndex,
    context: EbsPricingContext<'_>,
) -> Disposition {
    let ev = &input.evidence;
    if !input.matches_scope(context) {
        return Disposition::NotAssessed(NotAssessedReason::MissingPricingScope);
    }
    if ev.state == VolumeState::Unknown {
        return Disposition::NotAssessed(NotAssessedReason::StateUnknown);
    }
    if (check == CheckId::UnderusedIo2Iops
        && (ev.state != VolumeState::InUse || ev.volume_type != VolumeType::Io2))
        || (check == CheckId::UnmountedProvisionedCapacity && ev.state != VolumeState::Available)
    {
        return Disposition::NotEligible;
    }
    let preliminary = classify_with_rates(check, ev, None);
    if !matches!(
        preliminary,
        Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence)
    ) || !should_resolve_price(check, ev)
    {
        return preliminary;
    }
    let (source, unit) = match check {
        CheckId::UnderusedIo2Iops => (context.iops, Unit::MonthlyIOPS),
        CheckId::UnmountedProvisionedCapacity => (context.capacity, Unit::GBMonth),
    };
    let quote = match resolve_ebs_monthly_unit_price(index, context, ev.volume_type, source, unit) {
        Ok(quote) => quote,
        Err(reason) => return Disposition::NotAssessed(reason),
    };
    classify_with_monthly_quote(check, ev, Some(quote))
}

/// Evaluate each volume once against both IDs using the regional, dated price
/// index for every required EBS component. Conflicting duplicate observations
/// are rejected as not assessed instead of allowing one observation to win.
#[cfg(not(inventory_verus))]
pub fn evaluate_webs04(
    volumes: &[EbsVolumeInput],
    index: &PriceIndex,
    context: EbsPricingContext<'_>,
) -> Vec<Finding> {
    use std::collections::HashMap;

    let mut unique = Vec::with_capacity(volumes.len());
    let mut positions = HashMap::with_capacity(volumes.len());
    for input in volumes {
        let evidence = &input.evidence;
        let identity = (input.partition, input.resource.clone());
        let eligible_iops = classify_with_rates(CheckId::UnderusedIo2Iops, evidence, None)
            != Disposition::NotEligible;
        let eligible_capacity =
            classify_with_rates(CheckId::UnmountedProvisionedCapacity, evidence, None)
                != Disposition::NotEligible;
        if let Some(position) = positions.get(&identity).copied() {
            let group = &mut unique[position];
            group.1 |= group.0.evidence != *evidence;
            group.2 |= eligible_iops;
            group.3 |= eligible_capacity;
        } else {
            positions.insert(identity, unique.len());
            unique.push((input.clone(), false, eligible_iops, eligible_capacity));
        }
    }

    let mut items = Vec::with_capacity(unique.len().saturating_mul(2));
    for (input, conflict, eligible_iops, eligible_capacity) in unique {
        let ev = &input.evidence;
        for (check, eligible) in [
            (CheckId::UnderusedIo2Iops, eligible_iops),
            (CheckId::UnmountedProvisionedCapacity, eligible_capacity),
        ] {
            let disposition = if conflict && eligible {
                Disposition::NotAssessed(NotAssessedReason::ConflictingObservations)
            } else if eligible && !input.matches_scope(context) {
                Disposition::NotAssessed(NotAssessedReason::MissingPricingScope)
            } else if eligible {
                classify_with_price_index(check, &input, index, context)
            } else {
                Disposition::NotEligible
            };
            if disposition != Disposition::NotEligible {
                items.push(Finding {
                    volume_id: ev.volume_id,
                    check,
                    disposition,
                    resource: input.resource.clone(),
                });
            }
        }
    }
    items
}

/// Convert a positive monthly savings amount in USD micros to decimal USD text.
/// Six fractional digits preserve the quote's precision exactly.
#[cfg(not(inventory_verus))]
pub fn monthly_savings_usd_text(disposition: &Disposition) -> Option<String> {
    let micros = match disposition {
        Disposition::Finding {
            monthly_savings, ..
        } if *monthly_savings > 0 => *monthly_savings,
        _ => return None,
    };
    Some(format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000))
}

/// A price projection tied to the check, subject and observation period that
/// produced the disposition, not just any finding view supplied by a caller.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavingsProjection {
    check: CheckId,
    subject: VolumeId,
    period: u64,
    disposition: Disposition,
    amount_usd: Option<String>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Webs04SavingsRecommendation {
    projection: SavingsProjection,
}

#[cfg(not(inventory_verus))]
impl Webs04SavingsRecommendation {
    pub fn new(check: CheckId, subject: VolumeId, period: u64, disposition: &Disposition) -> Self {
        Self {
            projection: SavingsProjection::from_disposition(check, subject, period, disposition),
        }
    }

    pub fn to_input<'a>(
        &'a self,
        finding: crate::evidence::view::FindingView<'a>,
    ) -> Result<crate::report::csv::savings::SavingsRecommendationInput<'a>, Webs04ProjectionError>
    {
        self.projection.recommendation(finding)
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Webs04ProjectionError {
    RuleMismatch,
    SubjectMismatch,
    PeriodMismatch,
    AmountMismatch,
    AmountOverflow,
    InvalidAmount,
}

#[cfg(not(inventory_verus))]
impl core::fmt::Display for Webs04ProjectionError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let message = match self {
            Self::RuleMismatch => "savings projection check does not match finding rule",
            Self::SubjectMismatch => "savings projection volume does not match finding subject",
            Self::PeriodMismatch => "savings projection period does not match finding period",
            Self::AmountMismatch => "savings projection amount does not match finding evidence",
            Self::AmountOverflow => "savings projection amount exceeds evidence range",
            Self::InvalidAmount => "savings projection amount is invalid",
        };
        formatter.write_str(message)
    }
}

#[cfg(not(inventory_verus))]
impl std::error::Error for Webs04ProjectionError {}

#[cfg(not(inventory_verus))]
impl SavingsProjection {
    pub fn from_disposition(
        check: CheckId,
        subject: VolumeId,
        period: u64,
        disposition: &Disposition,
    ) -> Self {
        Self {
            check,
            subject,
            period,
            disposition: *disposition,
            amount_usd: monthly_savings_usd_text(disposition),
        }
    }

    pub fn recommendation<'a>(
        &'a self,
        finding: crate::evidence::view::FindingView<'a>,
    ) -> Result<crate::report::csv::savings::SavingsRecommendationInput<'a>, Webs04ProjectionError>
    {
        let expected_rule = self.check.as_str().as_bytes();
        let actual = finding.finding();
        if actual.rule_id() != expected_rule {
            return Err(Webs04ProjectionError::RuleMismatch);
        }
        if actual.subject_key() != finding.resource().id.as_str().as_bytes()
            || actual.subject_key() != self.subject.0.as_bytes()
        {
            return Err(Webs04ProjectionError::SubjectMismatch);
        }
        if actual.period() != self.period {
            return Err(Webs04ProjectionError::PeriodMismatch);
        }
        let expected_micros = match self.disposition {
            Disposition::Finding {
                monthly_savings, ..
            } if monthly_savings > 0 => Some(
                u64::try_from(monthly_savings)
                    .map_err(|_| Webs04ProjectionError::AmountOverflow)?,
            ),
            _ => None,
        };
        let actual_micros = match actual.envelope().amount_basis() {
            crate::evidence::fact::AmountBasis::Gross { usd_micros } => Some(usd_micros),
            crate::evidence::fact::AmountBasis::Absent
            | crate::evidence::fact::AmountBasis::KnownZero => None,
            crate::evidence::fact::AmountBasis::Incremental { .. }
            | crate::evidence::fact::AmountBasis::Uncertain { .. } => {
                return Err(Webs04ProjectionError::AmountMismatch);
            }
        };
        if expected_micros != actual_micros {
            return Err(Webs04ProjectionError::AmountMismatch);
        }
        let input = crate::report::csv::savings::SavingsRecommendationInput::new(
            finding,
            self.amount_usd.as_deref(),
            "USD",
            crate::report::csv::savings::BillingPeriod::Monthly,
        )
        .map_err(|_| Webs04ProjectionError::InvalidAmount)?;
        Ok(input)
    }
}

#[cfg(not(inventory_verus))]
const EBS_VOLUME_EVIDENCE_SOURCE: &[u8] = b"ec2://DescribeVolumes";

#[cfg(not(inventory_verus))]
#[derive(Debug, thiserror::Error)]
pub enum Webs04ReportError {
    #[error("webs04 results exceed the savings recommendation limit")]
    TooManyResults,
    #[error("webs04 result has no exact current report finding")]
    MissingReportFinding,
    #[error("webs04 result matches multiple current report findings")]
    AmbiguousReportFinding,
    #[error("webs04 batch repeats a check and volume")]
    DuplicateResult,
    #[error("unable to allocate webs04 report projection")]
    Allocation,
    #[error(transparent)]
    Projection(#[from] Webs04ProjectionError),
    #[error(transparent)]
    Savings(#[from] crate::report::csv::savings::SavingsProjectionError),
}

/// Bind evaluator results to current findings in the live report and publish
/// only recommendations whose evidence amount agrees with the report. The
/// supplied pricing context scopes account and region, and the share-safe CSV
/// encoder remains the final identity and consent boundary.
#[cfg(not(inventory_verus))]
pub fn encode_webs04_savings_csv(
    results: &[Finding],
    context: EbsPricingContext<'_>,
    period: u64,
    view: &crate::evidence::view::AssessmentView<'_>,
    safe_report: &crate::report::redaction::ShareSafeReport<'_>,
) -> Result<String, Webs04ReportError> {
    use crate::evidence::view::FindingView;
    use crate::report::csv::savings::{
        MAX_SAVINGS_RECOMMENDATIONS, SavingsRecommendationInput, encode_savings_csv,
    };

    if results.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(Webs04ReportError::TooManyResults);
    }
    let mut bindings = Vec::<(FindingView<'_>, SavingsProjection)>::new();
    bindings
        .try_reserve_exact(results.len())
        .map_err(|_| Webs04ReportError::Allocation)?;
    for (position, result) in results.iter().enumerate() {
        if results[..position].iter().any(|previous| {
            previous.check == result.check && previous.volume_id == result.volume_id
        }) {
            return Err(Webs04ReportError::DuplicateResult);
        }
        let mut candidates = view.sections().iter().flat_map(|section| {
            let source_links = section.source_links();
            section.findings().iter().copied().filter(move |finding| {
                finding.finding().rule_id() == result.check.finding_rule_id()
                    && finding.finding().subject_key() == result.volume_id.0.as_bytes()
                    && finding.finding().period() == period
                    && finding.resource() == &result.resource
                    && finding.resource().id.as_str() == result.volume_id.0
                    && finding.resource().kind.as_str() == "AWS::EC2::Volume"
                    && finding.resource().account.as_str() == context.account
                    && finding.resource().region.as_str() == context.region.as_str()
                    && finding.finding().evidence_source() == EBS_VOLUME_EVIDENCE_SOURCE
                    && source_links.iter().any(|link| {
                        link.resource() == finding.resource()
                            && link.evidence_source() == finding.finding().evidence_source()
                    })
            })
        });
        let finding = candidates
            .next()
            .ok_or(Webs04ReportError::MissingReportFinding)?;
        if candidates.next().is_some() {
            return Err(Webs04ReportError::AmbiguousReportFinding);
        }
        bindings.push((
            finding,
            SavingsProjection::from_disposition(
                result.check,
                result.volume_id,
                period,
                &result.disposition,
            ),
        ));
    }
    let mut recommendations = Vec::<SavingsRecommendationInput<'_>>::new();
    recommendations
        .try_reserve_exact(results.len())
        .map_err(|_| Webs04ReportError::Allocation)?;
    for (finding, projection) in &bindings {
        recommendations.push(projection.recommendation(*finding)?);
    }
    encode_savings_csv(view, safe_report, &recommendations).map_err(Into::into)
}

/// Evaluate observed EBS volumes with the dated AWS price index and project
/// both checks into the report only when a finding matches pricing account and
/// region as well as the volume identity.
#[cfg(not(inventory_verus))]
pub fn evaluate_webs04_report_csv(
    volumes: &[EbsVolumeInput],
    index: &PriceIndex,
    context: EbsPricingContext<'_>,
    period: u64,
    view: &crate::evidence::view::AssessmentView<'_>,
    safe_report: &crate::report::redaction::ShareSafeReport<'_>,
) -> Result<String, Webs04ReportError> {
    let results = evaluate_webs04(volumes, index, context);
    encode_webs04_savings_csv(&results, context, period, view, safe_report)
}

#[cfg(test)]
mod tests;

#[cfg(kani)]
mod kani_proofs;
