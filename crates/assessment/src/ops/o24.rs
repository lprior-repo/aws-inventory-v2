use super::calendar::{CalendarDate, MAX_SOURCE_ID_BYTES, MilestoneKind};
use super::rds_exposure::RdsDeployment;
use super::rds_lifecycle::RdsMilestone;
use crate::prices::p01::{Currency, Money, PriceDate, Unit, UsageQuantity};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p05::CUR_USAGE_TYPE_ATTRIBUTE;
use crate::prices::quote::{
    ItemPricingError, ItemRateError, ItemRateQuery, RateCandidate, UnpricedReason,
    price_item_quantity,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use thiserror::Error;
use time::{Date, Duration, Month};

#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;

#[cfg(inventory_verus)]
#[path = "../../../../proof-aio24.rs"]
mod proofs;

pub const MAX_SUPPORT_SEGMENTS: usize = 64;
pub const MAX_SUPPORT_TIERS: usize = 2;
pub const MAX_SUPPORT_EVIDENCE_ID_BYTES: usize = MAX_SOURCE_ID_BYTES;

pub use decision::EnrollmentState;

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SupportEnrollment<'a> {
        deployment: &'a RdsDeployment<'a>,
        state: EnrollmentState => const_take,
        source_id: &'a str => const_take,
    }
}

impl<'a> SupportEnrollment<'a> {
    pub fn new(
        deployment: &'a RdsDeployment<'a>,
        state: EnrollmentState,
        source_id: &'a str,
    ) -> Result<Self, AssessmentInputError> {
        validate_provenance(source_id)?;
        Ok(Self {
            deployment,
            state,
            source_id,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExtendedSupportTier {
    YearsOneAndTwo,
    YearThree,
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SupportTierWindow<'a> {
        tier: ExtendedSupportTier => const_value,
        start: PriceInstant => const_value,
        end: PriceInstant => const_value,
        usage_type: &'a str => const_value &str,
        source_id: &'a str => const_value &str,
        item: SupportRateItem<'a> => const_value SupportRateItem<'_>,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SupportTierEvidence<'a> {
    pub usage_type: &'a str,
    pub source_id: &'a str,
    pub item: SupportRateItem<'a>,
}

impl<'a> SupportTierWindow<'a> {
    pub fn new(
        tier: ExtendedSupportTier,
        start: PriceInstant,
        end: PriceInstant,
        evidence: SupportTierEvidence<'a>,
    ) -> Result<Self, AssessmentInputError> {
        if start >= end {
            return Err(AssessmentInputError::InvalidInterval);
        }
        validate_provenance(evidence.source_id)?;
        if !matches!(evidence.item.dimensions.len(), 8 | 11) {
            return Err(AssessmentInputError::ItemMismatch);
        }
        let parsed = UsageType::parse(evidence.usage_type)?;
        if parsed.tier != tier {
            return Err(AssessmentInputError::UsageTierMismatch);
        }
        Ok(Self {
            tier,
            start,
            end,
            usage_type: evidence.usage_type,
            source_id: evidence.source_id,
            item: evidence.item,
        })
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SupportUsageWindow {
        start: PriceInstant => const_take,
        end: PriceInstant => const_take,
    }
}

impl SupportUsageWindow {
    pub fn new(start: PriceInstant, end: PriceInstant) -> Result<Self, AssessmentInputError> {
        if start >= end {
            return Err(AssessmentInputError::InvalidInterval);
        }
        Ok(Self { start, end })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportUsageSegment<'a> {
    deployment: &'a RdsDeployment<'a>,
    start: PriceInstant,
    end: PriceInstant,
    vcpu_hours: UsageQuantity,
    tier_window: &'a SupportTierWindow<'a>,
    source_id: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct SupportUsageEvidence<'a> {
    pub vcpu_hours: UsageQuantity,
    pub tier_window: &'a SupportTierWindow<'a>,
    pub source_id: &'a str,
}

impl<'a> SupportUsageSegment<'a> {
    pub fn new(
        deployment: &'a RdsDeployment<'a>,
        start: PriceInstant,
        end: PriceInstant,
        evidence: SupportUsageEvidence<'a>,
    ) -> Result<Self, AssessmentInputError> {
        if start >= end {
            return Err(AssessmentInputError::InvalidInterval);
        }
        if evidence.vcpu_hours.unit() != Unit::VcpuHours {
            return Err(AssessmentInputError::UnitMismatch);
        }
        validate_provenance(evidence.source_id)?;
        Ok(Self {
            deployment,
            start,
            end,
            vcpu_hours: evidence.vcpu_hours,
            tier_window: evidence.tier_window,
            source_id: evidence.source_id,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportRateItem<'a> {
    pub partition: Partition,
    pub region: &'a Region,
    pub dimensions: &'a [(&'a str, &'a str)],
    pub currency: Currency,
}

impl<'a> SupportRateItem<'a> {
    fn matches_supported_offer(
        self,
        deployment: &RdsDeployment<'_>,
        year: ExtendedSupportTier,
    ) -> bool {
        let is_mysql57 =
            deployment.engine().as_str() == "mysql"
                && deployment.version().as_str().split_once('.').is_some_and(
                    |(major, remainder)| {
                        major == "5"
                            && remainder
                                .split_once('.')
                                .is_some_and(|(minor, suffix)| minor == "7" && !suffix.is_empty())
                    },
                );
        let expected = [
            ("regionCode", self.region.as_str()),
            ("servicecode", "AmazonRDS"),
            ("engineCode", "2"),
            ("databaseEngine", "MySQL"),
            ("engineMajorVersion", "5.7"),
            ("extendedSupportPricingYear", year.dimension_value()),
            (CUR_USAGE_TYPE_ATTRIBUTE, year.usage_type()),
            ("operation", "CreateDBInstance:0002"),
        ];
        let official_us_east = [
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonRDS"),
            ("location", "US East (N. Virginia)"),
            ("locationType", "AWS Region"),
            ("engineCode", "2"),
            ("databaseEngine", "MySQL"),
            (CUR_USAGE_TYPE_ATTRIBUTE, year.usage_type()),
            ("operation", "CreateDBInstance:0002"),
            ("engineMajorVersion", "5.7"),
            ("extendedSupportPricingYear", year.dimension_value()),
            ("servicename", "Amazon Relational Database Service"),
        ];
        let exact_dimensions = |expected_pairs: &[(&str, &str)]| {
            self.dimensions.len() == expected_pairs.len()
                && expected_pairs.iter().all(|pair| {
                    self.dimensions
                        .iter()
                        .filter(|actual| *actual == pair)
                        .count()
                        == 1
                })
        };
        is_mysql57
            && self.partition == Partition::Aws
            && self.region == &deployment.resource().region
            && (exact_dimensions(&expected)
                || self.region.as_str() == "us-east-1" && exact_dimensions(&official_us_east))
    }
}

const YEAR_ONE_TWO_CANDIDATES: [RateCandidate<'static>; 1] = [RateCandidate {
    sku: "UMFCFZSDUDYBGTKN",
    dimension_code: "UMFCFZSDUDYBGTKN.JRTCKXETXF.6YS6EN2CT7",
}];
const YEAR_THREE_CANDIDATES: [RateCandidate<'static>; 1] = [RateCandidate {
    sku: "R7MU59ZFHN93NJAJ",
    dimension_code: "R7MU59ZFHN93NJAJ.JRTCKXETXF.6YS6EN2CT7",
}];

impl ExtendedSupportTier {
    const fn dimension_value(self) -> &'static str {
        match self {
            Self::YearsOneAndTwo => "Year 1, Year 2",
            Self::YearThree => "Year 3",
        }
    }

    const fn usage_type(self) -> &'static str {
        match self {
            Self::YearsOneAndTwo => "ExtendedSupport:Yr1-Yr2:MySQL5.7",
            Self::YearThree => "ExtendedSupport:Yr3:MySQL5.7",
        }
    }

    const fn candidates(self) -> &'static [RateCandidate<'static>] {
        match self {
            Self::YearsOneAndTwo => &YEAR_ONE_TWO_CANDIDATES,
            Self::YearThree => &YEAR_THREE_CANDIDATES,
        }
    }
}

impl<'a> SupportRateItem<'a> {
    fn query(self, at: PriceInstant, tier: ExtendedSupportTier) -> ItemRateQuery<'a> {
        ItemRateQuery {
            partition: self.partition,
            region: self.region,
            service_code: "AmazonRDS",
            dimensions: self.dimensions,
            candidates: tier.candidates(),
            term_attributes: &[],
            applicable_to: &[],
            term_type: "OnDemand",
            currency: self.currency,
            at,
            tier: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ExtendedSupportRequest<'a> {
    pub deployment: &'a RdsDeployment<'a>,
    pub lifecycle: &'a [RdsMilestone],
    pub enrollment: SupportEnrollment<'a>,
    pub tier_windows: &'a [SupportTierWindow<'a>],
    pub usage_window: SupportUsageWindow,
    pub segments: &'a [SupportUsageSegment<'a>],
    pub index: &'a PriceIndex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AssessmentInputError {
    #[error("evidence provenance is required")]
    MissingProvenance,
    #[error("evidence provenance exceeds the byte limit")]
    ProvenanceTooLong,
    #[error("support evidence has an invalid or empty interval")]
    InvalidInterval,
    #[error("covered quantity must use vCPU-hours")]
    UnitMismatch,
    #[error("unsupported RDS Extended Support usage type")]
    UnsupportedUsageType,
    #[error("support tier does not match its vendor usage type")]
    UsageTierMismatch,
    #[error("support pricing tiers must use one currency")]
    CurrencyMismatch,
    #[error("support evidence exceeds its configured bound")]
    TooManyItems,
    #[error("support enrollment is scoped to a different deployment")]
    DeploymentMismatch,
    #[error("usage segments do not exactly cover the requested support windows in order")]
    IncompleteCoverage,
    #[error("priced item is not a regional Extended Support offer for this engine/version")]
    ItemMismatch,
    #[error("price aggregation overflowed or allocation failed")]
    AllocationOrOverflow,
    #[error("price selection failed: {0}")]
    Pricing(#[from] ItemPricingError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConditionalReason {
    EnrollmentUnknown,
    LifecycleUnavailable,
    TierUnproven,
    UsageUndercovered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportCharge<'a> {
    pub start: PriceInstant,
    pub end: PriceInstant,
    pub vcpu_hours: UsageQuantity,
    pub total: Money,
    pub sku: &'a str,
    pub rate_code: &'a str,
    pub usage_type: &'a str,
    pub rate_source_date: PriceDate,
    pub rate_source_sha256: [u8; 32],
    pub rate_effective_start: PriceInstant,
    pub rate_effective_end: Option<PriceInstant>,
    pub enrollment_source_id: &'a str,
    pub lifecycle_source_ids: [&'a str; 2],
    pub usage_source_id: &'a str,
    pub tier_source_id: &'a str,
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ExtendedSupportCost<'a> {
        total: Money => const_value,
        charges: Vec<SupportCharge<'a>> => borrow &[SupportCharge<'_>],
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtendedSupportAssessment<'a> {
    Charged(ExtendedSupportCost<'a>),
    NotEligible {
        source_id: &'a str,
    },
    Conditional {
        reason: ConditionalReason,
        source_id: &'a str,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UsageType<'a> {
    tier: ExtendedSupportTier,
    engine_version: &'a str,
}

impl<'a> UsageType<'a> {
    fn parse(value: &'a str) -> Result<Self, AssessmentInputError> {
        let mut fields = value.split(':');
        if value.is_empty() || value.len() > MAX_SOURCE_ID_BYTES {
            return Err(AssessmentInputError::UnsupportedUsageType);
        }
        let prefix = fields
            .next()
            .ok_or(AssessmentInputError::UnsupportedUsageType)?;
        let tier_name = fields
            .next()
            .ok_or(AssessmentInputError::UnsupportedUsageType)?;
        let engine_version = fields
            .next()
            .ok_or(AssessmentInputError::UnsupportedUsageType)?;
        if prefix != "ExtendedSupport"
            && !prefix
                .strip_suffix("-ExtendedSupport")
                .is_some_and(|region_prefix| {
                    !region_prefix.is_empty()
                        && region_prefix.bytes().all(|byte| {
                            byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-'
                        })
                })
            || engine_version.is_empty()
            || !engine_version
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
            || fields.next().is_some()
        {
            return Err(AssessmentInputError::UnsupportedUsageType);
        }
        let tier = match tier_name {
            "Yr1-Yr2" => ExtendedSupportTier::YearsOneAndTwo,
            "Yr3" => ExtendedSupportTier::YearThree,
            _ => return Err(AssessmentInputError::UnsupportedUsageType),
        };
        Ok(Self {
            tier,
            engine_version,
        })
    }
}

fn validate_provenance(source_id: &str) -> Result<(), AssessmentInputError> {
    if source_id.is_empty() {
        return Err(AssessmentInputError::MissingProvenance);
    }
    if source_id.len() > MAX_SUPPORT_EVIDENCE_ID_BYTES {
        return Err(AssessmentInputError::ProvenanceTooLong);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (standard_end, result) {
        (Some(end), Some(start)) => start > end,
        (_, None) => true,
        (None, Some(_)) => false,
    },
))]
#[must_use]
pub fn extended_start(standard_end: Option<CalendarDate>) -> Option<CalendarDate> {
    standard_end.and_then(|date| date.checked_add(Duration::DAY))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (extended_end, result) {
        (Some(end), Some(boundary)) => boundary > end,
        (_, None) => true,
        (None, Some(_)) => false,
    },
))]
#[must_use]
pub fn extended_exclusive_end(extended_end: Option<CalendarDate>) -> Option<CalendarDate> {
    extended_end.and_then(|date| date.checked_add(Duration::DAY))
}

#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64, outer_start: i64, outer_end: i64) -> bool[(outer_start <= start && start < end && end <= outer_end)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (outer_start <= start && start < end && end <= outer_end),
))]
#[must_use]
pub fn interval_covers(start: i64, end: i64, outer_start: i64, outer_end: i64) -> bool {
    decision::interval_covers(start, end, outer_start, outer_end)
}

pub fn assess_extended_support<'a>(
    request: ExtendedSupportRequest<'a>,
) -> Result<ExtendedSupportAssessment<'a>, AssessmentInputError> {
    if !same_deployment(request.deployment, request.enrollment.deployment) {
        return Err(AssessmentInputError::DeploymentMismatch);
    }
    if request.lifecycle.len() > crate::ops::maintenance_calendar::MAX_CALENDAR_ENTRIES
        || request.tier_windows.len() > MAX_SUPPORT_TIERS
        || request.segments.len() > MAX_SUPPORT_SEGMENTS
    {
        return Err(AssessmentInputError::TooManyItems);
    }
    match decision::enrollment_disposition(request.enrollment.state) {
        decision::EnrollmentDisposition::Eligible => {}
        decision::EnrollmentDisposition::NotEligible => {
            return Ok(ExtendedSupportAssessment::NotEligible {
                source_id: request.enrollment.source_id,
            });
        }
        decision::EnrollmentDisposition::ConditionalOnly => {
            return Ok(ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::EnrollmentUnknown,
                source_id: request.enrollment.source_id,
            });
        }
    }
    let lifecycle_ids = match validate_support_coverage(&request)? {
        Ok(ids) => ids,
        Err(reason) => {
            return Ok(ExtendedSupportAssessment::Conditional {
                reason,
                source_id: request.enrollment.source_id,
            });
        }
    };
    let mut charges = crate::try_vec_exact(
        request.segments.len(),
        AssessmentInputError::AllocationOrOverflow,
    )?;
    let mut total: Option<Money> = None;
    for segment in request.segments {
        let Some(charge) = price_segment(&request, segment, &lifecycle_ids)? else {
            return Ok(ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::TierUnproven,
                source_id: request.enrollment.source_id,
            });
        };
        total = Some(match total {
            Some(amount) => amount
                .checked_add(charge.total)
                .map_err(|_| AssessmentInputError::AllocationOrOverflow)?,
            None => charge.total,
        });
        charges.push(charge);
    }
    let resolved_total = total.ok_or(AssessmentInputError::IncompleteCoverage)?;
    Ok(ExtendedSupportAssessment::Charged(ExtendedSupportCost {
        total: resolved_total,
        charges,
    }))
}

fn validate_support_coverage<'a>(
    request: &ExtendedSupportRequest<'a>,
) -> Result<Result<[&'a str; 2], ConditionalReason>, AssessmentInputError> {
    let Some((start, end, lifecycle_ids)) = lifecycle_window(request.deployment, request.lifecycle)
    else {
        return Ok(Err(ConditionalReason::LifecycleUnavailable));
    };
    if !tier_windows_cover(CoverageContext {
        windows: request.tier_windows,
        segments: request.segments,
        start,
        end,
        deployment: request.deployment,
    })? {
        return Ok(Err(ConditionalReason::TierUnproven));
    }
    if request.usage_window.start < start || request.usage_window.end > end {
        return Ok(Err(ConditionalReason::UsageUndercovered));
    }
    if !tiers_cover_usage(
        request.tier_windows,
        request.usage_window.start,
        request.usage_window.end,
    ) {
        return Ok(Err(ConditionalReason::TierUnproven));
    }
    if !coverage_is_complete(CoverageContext {
        windows: request.tier_windows,
        segments: request.segments,
        start: request.usage_window.start,
        end: request.usage_window.end,
        deployment: request.deployment,
    }) {
        return Ok(Err(ConditionalReason::UsageUndercovered));
    }
    Ok(Ok(lifecycle_ids))
}

fn same_deployment(left: &RdsDeployment<'_>, right: &RdsDeployment<'_>) -> bool {
    left.resource() == right.resource()
        && left.engine().as_str() == right.engine().as_str()
        && left.version().as_str() == right.version().as_str()
}

fn lifecycle_window<'a>(
    deployment: &RdsDeployment<'_>,
    rows: &'a [RdsMilestone],
) -> Option<(PriceInstant, PriceInstant, [&'a str; 2])> {
    let version = deployment.version().as_str();
    let major_version = if deployment.engine().as_str() == "mysql"
        && (version == "5.7" || version.starts_with("5.7."))
    {
        "5.7"
    } else {
        version
    };
    let mut standard = None;
    let mut extended = None;
    for row in rows.iter().filter(|row| {
        row.engine().as_str() == deployment.engine().as_str()
            && row.version().as_str() == major_version
            && matches!(
                row.kind(),
                MilestoneKind::StandardSupportEnd | MilestoneKind::ExtendedSupportEnd
            )
    }) {
        let target = match row.kind() {
            MilestoneKind::StandardSupportEnd => &mut standard,
            MilestoneKind::ExtendedSupportEnd => &mut extended,
            MilestoneKind::Deprecation | MilestoneKind::Block => continue,
        };
        if target.replace(row).is_some() {
            return None;
        }
    }
    let (resolved_standard, resolved_extended) = (standard?, extended?);
    if resolved_extended.date() <= resolved_standard.date() {
        return None;
    }
    let start_date = extended_start(Some(resolved_standard.date()))?;
    let end_date = extended_exclusive_end(Some(resolved_extended.date()))?;
    if start_date > resolved_extended.date() || end_date <= start_date {
        return None;
    }
    let start = midnight(start_date)?;
    let end = midnight(end_date)?;
    Some((
        start,
        end,
        [resolved_standard.source_id(), resolved_extended.source_id()],
    ))
}

fn interval_keys(start: PriceInstant, end: PriceInstant) -> Option<(i64, i64)> {
    let key = |instant: PriceInstant| {
        let price_date = instant.date();
        let month = Month::try_from(price_date.month()).ok()?;
        let date =
            Date::from_calendar_date(i32::from(price_date.year()), month, price_date.day()).ok()?;
        let julian_day = date.to_julian_day();
        let second_of_day = instant.second_of_day();
        if !(1_721_426..=5_373_484).contains(&julian_day) || second_of_day > 86_399 {
            return None;
        }
        decision::instant_key(i64::from(julian_day), i64::from(second_of_day))
    };
    Some((key(start)?, key(end)?))
}

fn midnight(date: CalendarDate) -> Option<PriceInstant> {
    let (year, month, day) = date.to_calendar_date();
    let converted_year = u16::try_from(year).ok()?;
    let converted_month = u8::from(month);
    let price_date = PriceDate::new(converted_year, converted_month, day).ok()?;
    Some(PriceInstant::midnight(price_date))
}

struct CoverageContext<'a> {
    windows: &'a [SupportTierWindow<'a>],
    segments: &'a [SupportUsageSegment<'a>],
    start: PriceInstant,
    end: PriceInstant,
    deployment: &'a RdsDeployment<'a>,
}

fn tier_windows_cover(
    CoverageContext {
        windows,
        start,
        end,
        deployment,
        ..
    }: CoverageContext<'_>,
) -> Result<bool, AssessmentInputError> {
    if windows.is_empty() || windows.len() > MAX_SUPPORT_TIERS {
        return if windows.is_empty() {
            Ok(false)
        } else {
            Err(AssessmentInputError::TooManyItems)
        };
    }
    if windows.first().is_none_or(|window| window.start != start)
        || windows.last().is_none_or(|window| window.end != end)
    {
        return Ok(false);
    }
    let Some((outer_start, outer_end)) = interval_keys(start, end) else {
        return Ok(false);
    };
    let currency = windows
        .first()
        .ok_or(AssessmentInputError::IncompleteCoverage)?
        .item
        .currency;
    let mut prior_end = outer_start;
    for (position, window) in windows.iter().enumerate() {
        if position == 0 && window.tier != ExtendedSupportTier::YearsOneAndTwo {
            return Ok(false);
        }
        if window.item.currency != currency {
            return Err(AssessmentInputError::CurrencyMismatch);
        }
        let year = window.tier;
        if !window.item.matches_supported_offer(deployment, year) {
            return Ok(false);
        }
        let Some((window_start, window_end)) = interval_keys(window.start, window.end) else {
            return Ok(false);
        };
        if !interval_covers(window_start, window_end, outer_start, outer_end)
            || window_start != prior_end
        {
            return Ok(false);
        }
        if position
            .checked_sub(1)
            .and_then(|index| windows.get(index))
            .is_some_and(|previous| window.tier <= previous.tier)
        {
            return Ok(false);
        }
        let parsed = UsageType::parse(window.usage_type)?;
        if parsed.tier != window.tier || !usage_type_matches(&parsed, deployment) {
            return Ok(false);
        }
        prior_end = window_end;
    }
    Ok(prior_end == outer_end && supported_tier_calendar(windows, start, end))
}

fn supported_tier_calendar(
    windows: &[SupportTierWindow<'_>],
    start: PriceInstant,
    end: PriceInstant,
) -> bool {
    if windows.len() != MAX_SUPPORT_TIERS {
        return false;
    }
    let Some(eligibility_start) = price_date_calendar(start.date()) else {
        return false;
    };
    let Some(support_exclusive_end) = price_date_calendar(end.date()) else {
        return false;
    };
    let (start_year, start_month, start_day) = eligibility_start.to_calendar_date();
    let (end_year, end_month, end_day) = support_exclusive_end.to_calendar_date();
    if (start_year, start_month, start_day) != (2024, Month::March, 1)
        || (end_year, end_month, end_day) != (2029, Month::July, 1)
    {
        return false;
    }
    let Some(year_three_start) = two_year_anniversary(eligibility_start) else {
        return false;
    };
    let Some(expected_start) = midnight(eligibility_start) else {
        return false;
    };
    let Some(expected_transition) = midnight(year_three_start) else {
        return false;
    };
    let Some(expected_end) = midnight(support_exclusive_end) else {
        return false;
    };
    start == expected_start
        && end == expected_end
        && windows.first().is_some_and(|window| {
            window.tier == ExtendedSupportTier::YearsOneAndTwo
                && window.start == start
                && window.end == expected_transition
        })
        && windows.get(1).is_some_and(|window| {
            window.tier == ExtendedSupportTier::YearThree
                && window.start == expected_transition
                && window.end == end
        })
}

fn price_date_calendar(date: PriceDate) -> Option<CalendarDate> {
    let month = Month::try_from(date.month()).ok()?;
    Date::from_calendar_date(i32::from(date.year()), month, date.day()).ok()
}

fn two_year_anniversary(date: CalendarDate) -> Option<CalendarDate> {
    let year = date.year().checked_add(2)?;
    let month = date.month();
    let day = date.day().min(month.length(year));
    Date::from_calendar_date(year, month, day).ok()
}

fn tiers_cover_usage(
    windows: &[SupportTierWindow<'_>],
    usage_start: PriceInstant,
    usage_end: PriceInstant,
) -> bool {
    let Some((start, end)) = interval_keys(usage_start, usage_end) else {
        return false;
    };
    let mut next = start;
    for window in windows {
        let Some((window_start, window_end)) = interval_keys(window.start, window.end) else {
            return false;
        };
        if window_end <= next {
            continue;
        }
        if window_start > next || window_end <= next {
            return false;
        }
        next = window_end;
        if next >= end {
            return true;
        }
    }
    false
}

fn usage_type_matches(value: &UsageType<'_>, deployment: &RdsDeployment<'_>) -> bool {
    let engine_name = match deployment.engine().as_str() {
        "postgres" => "PostgreSQL",
        "mysql" => "MySQL",
        "mariadb" => "MariaDB",
        "aurora-postgresql" => "AuroraPostgreSQL",
        "aurora-mysql" => "AuroraMySQL",
        _ => return false,
    };
    let Some(usage_version) = value.engine_version.strip_prefix(engine_name) else {
        return false;
    };
    let version = deployment.version().as_str();
    match (engine_name, version.split_once('.')) {
        ("MySQL" | "AuroraMySQL" | "MariaDB", Some((major, tail))) => {
            let Some((minor, _)) = tail.split_once('.') else {
                return false;
            };
            let Some((usage_major, usage_minor)) = usage_version.split_once('.') else {
                return false;
            };
            let minor_matches = usage_minor == minor
                || minor
                    .strip_suffix('-')
                    .is_some_and(|release| release == usage_minor);
            major == usage_major
                && minor_matches
                && usage_minor.bytes().all(|byte| byte.is_ascii_digit())
        }
        (_, version_parts) => {
            let Some((major, _)) = version_parts else {
                return false;
            };
            major.bytes().all(|byte| byte.is_ascii_digit()) && usage_version == major
        }
    }
}

fn coverage_is_complete(
    CoverageContext {
        segments,
        start,
        end,
        windows,
        ..
    }: CoverageContext<'_>,
) -> bool {
    if segments.is_empty() {
        return false;
    }
    let Some((outer_start, outer_end)) = interval_keys(start, end) else {
        return false;
    };
    let mut next = outer_start;
    for segment in segments {
        let Some((segment_start, segment_end)) = interval_keys(segment.start, segment.end) else {
            return false;
        };
        if segment_start != next
            || !interval_covers(segment_start, segment_end, outer_start, outer_end)
            || !windows.iter().any(|window| {
                window.start <= segment.start
                    && segment.end <= window.end
                    && std::ptr::eq(segment.tier_window, window)
            })
        {
            return false;
        }
        next = segment_end;
    }
    next == outer_end
}

fn price_segment_offer<'a>(
    request: &ExtendedSupportRequest<'a>,
    segment: &SupportUsageSegment<'a>,
    item_spec: &SupportRateItem<'a>,
) -> Result<Option<crate::prices::quote::PricedItemRate<'a, 'a>>, AssessmentInputError> {
    let query = item_spec.query(segment.start, segment.tier_window.tier);
    let price = match price_item_quantity(request.index, query, segment.vcpu_hours) {
        Ok(price) => price,
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::SkuAbsent | UnpricedReason::EffectiveDateAbsent,
        ))) => return Ok(None),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(_))) => return Ok(None),
        Err(error) => return Err(AssessmentInputError::Pricing(error)),
    };
    let interval = price.selected().rate().effective_interval();
    if interval.starts_at() > segment.start
        || interval
            .ends_at()
            .is_some_and(|rate_end| rate_end <= segment.start || rate_end < segment.end)
    {
        return Ok(None);
    }
    Ok(Some(price))
}

fn price_segment<'a>(
    request: &ExtendedSupportRequest<'a>,
    segment: &SupportUsageSegment<'a>,
    lifecycle_ids: &[&'a str; 2],
) -> Result<Option<SupportCharge<'a>>, AssessmentInputError> {
    if !same_deployment(request.deployment, segment.deployment) {
        return Err(AssessmentInputError::DeploymentMismatch);
    }
    if segment.tier_window.item.region != &request.deployment.resource().region {
        return Err(AssessmentInputError::ItemMismatch);
    }
    let usage_type = UsageType::parse(segment.tier_window.usage_type)?;
    if !usage_type_matches(&usage_type, request.deployment) {
        return Err(AssessmentInputError::ItemMismatch);
    }
    let item_spec = segment.tier_window.item;
    if item_spec.region != request.index.region()
        || item_spec.region != &request.deployment.resource().region
    {
        return Err(AssessmentInputError::ItemMismatch);
    }
    let Some(price) = price_segment_offer(request, segment, &item_spec)? else {
        return Ok(None);
    };
    let total = price.priced().amount();
    if total.currency() != item_spec.currency {
        return Err(AssessmentInputError::ItemMismatch);
    }
    let rate_dates = decision::rate_evidence_dates(
        price.source().source_date(),
        price.selected().rate().effective_interval().starts_at(),
    );
    Ok(Some(SupportCharge {
        start: segment.start,
        end: segment.end,
        vcpu_hours: segment.vcpu_hours,
        total,
        sku: price.selected().candidate().sku,
        rate_code: price.selected().rate().dimension_code(),
        usage_type: segment.tier_window.usage_type,
        rate_source_date: rate_dates.0,
        rate_source_sha256: *price.source().source_sha256(),
        rate_effective_start: rate_dates.1,
        rate_effective_end: price.selected().rate().effective_interval().ends_at(),
        enrollment_source_id: request.enrollment.source_id,
        lifecycle_source_ids: *lifecycle_ids,
        usage_source_id: segment.source_id,
        tier_source_id: segment.tier_window.source_id,
    }))
}
