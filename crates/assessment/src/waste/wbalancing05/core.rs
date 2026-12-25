#[cfg(inventory_verus)]
use vstd::std_specs::cmp::PartialEqSpec;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(not(any(inventory_verus, flux)))]
use std::vec::Vec;

#[path = "core/decision.rs"]
pub mod decision;
use self::decision::threshold_met;

#[cfg(not(inventory_verus))]
pub const LOOKBACK_MS: i128 = 30 * 24 * 60 * 60 * 1000;
#[cfg(not(inventory_verus))]
pub const MONEY_SCALE: i128 = 10_000_000_000;

#[cfg(inventory_verus)]
verus! {
    pub const LOOKBACK_MS: i128 = 30 * 24 * 60 * 60 * 1000;
    pub const MONEY_SCALE: i128 = 10_000_000_000;

    pub open spec fn lookback_ms_spec() -> int { 2_592_000_000int }
    pub open spec fn money_scale_spec() -> int { 10_000_000_000int }
}
pub const MAX_OBSERVATIONS: usize = 1024;
pub const MAX_PRICES: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum CheckId {
    UnreferencedSharedListener,
    DuplicateOverlappingLoadBalancer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Kind {
    Elbv2Listener,
    Elbv2LoadBalancer,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum AwsSource {
    DescribeListeners,
    DescribeLoadBalancers,
    DescribeRules,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum SignalUnit {
    ListenerReferences,
    OverlappingLoadBalancers,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum SignalState {
    Shared,
    Unshared,
    Overlapping,
    Disjoint,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum LoadBalancerScheme {
    Internal,
    InternetFacing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct LoadBalancerConfiguration {
    pub scheme: LoadBalancerScheme,
    pub availability_zones_digest: [u8; 32],
    pub listener_rules_digest: [u8; 32],
    pub target_set_digest: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PairOwnership {
    Redundant,
    DistinctFunctions,
    Unverified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct DuplicatePairEvidence<S> {
    pub first_load_balancer: S,
    pub second_load_balancer: S,
    pub first_configuration: Option<LoadBalancerConfiguration>,
    pub second_configuration: Option<LoadBalancerConfiguration>,
    pub configuration_window: Option<Interval>,
    pub ownership: PairOwnership,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct ListenerReferenceEvidence {
    pub rule_count: Option<u32>,
    pub target_count: Option<u32>,
    pub service_count: Option<u32>,
    pub owner_verified: Option<bool>,
    pub shared: bool,
    pub health_check: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum EvidenceScope {
    Complete,
    Partial,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Protection {
    None,
    Protected,
    RetentionLocked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Exclusion {
    Protection,
    RetentionLock,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Remediation {
    ReviewAndRemoveUnreferencedSharedListener,
    ReviewAndConsolidateDuplicateLoadBalancer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PriceUnit {
    ListenerHours,
    LoadBalancerHours,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PriceSource {
    AwsPriceList,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct RateDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl RateDate {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(
        inventory_verus,
        verus_spec(result => ensures result.year == year && result.month == month && result.day == day)
    )]
    pub const fn new(year: u16, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }
    pub const fn year(self) -> u16 {
        self.year
    }
    pub const fn month(self) -> u8 {
        self.month
    }
    pub const fn day(self) -> u8 {
        self.day
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum RateVerification {
    Verified,
    Unverified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct RegionBinding {
    pub(crate) bytes: [u8; 64],
    pub(crate) length: u8,
}

#[cfg(not(inventory_verus))]
impl RegionBinding {
    pub fn from_region(region: &inventory_core::inventory::Region) -> Option<Self> {
        let value = region.as_str();
        let bytes = value.as_bytes();
        if value == "global"
            || bytes.is_empty()
            || bytes.len() > 64
            || !bytes.iter().all(u8::is_ascii)
        {
            return None;
        }
        let mut region = [0; 64];
        region.get_mut(..bytes.len())?.copy_from_slice(bytes);
        Some(Self {
            bytes: region,
            length: u8::try_from(bytes.len()).ok()?,
        })
    }

    pub fn as_str(&self) -> &str {
        self.bytes
            .get(..usize::from(self.length))
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or("")
    }

    pub(crate) fn matches(&self, value: &str) -> bool {
        let value = value.as_bytes();
        let length = usize::from(self.length);
        length == value.len()
            && self
                .bytes
                .get(..length)
                .is_some_and(|region| region == value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct RateProvenance {
    pub source_sha256: [u8; 32],
    pub product: PriceUnit,
    pub verification: RateVerification,
    pub rate_minor_per_scaled_hour: i128,
    pub quantity_scaled: i128,
    pub currency: [u8; 3],
    pub rate_date: RateDate,
    pub interval: Interval,
    pub effective_start: RateDate,
    pub effective_end: Option<RateDate>,
    pub region: RegionBinding,
}

#[cfg(not(inventory_verus))]
impl RateProvenance {
    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.source_sha256
    }
    pub const fn product(&self) -> PriceUnit {
        self.product
    }
    pub const fn verification(&self) -> RateVerification {
        self.verification
    }
    pub const fn currency(&self) -> [u8; 3] {
        self.currency
    }
    pub const fn rate_date(&self) -> RateDate {
        self.rate_date
    }
    pub const fn interval(&self) -> Interval {
        self.interval
    }
    pub const fn region(&self) -> RegionBinding {
        self.region
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Interval {
    pub start_ms: i128,
    pub end_ms: i128,
    pub complete: bool,
    pub date: RateDate,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn rate_date_eq(left: RateDate, right: RateDate) -> bool {
    left.year == right.year && left.month == right.month && left.day == right.day
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == date_gt(left, right)))]
fn rate_date_gt(left: RateDate, right: RateDate) -> bool {
    left.year > right.year
        || (left.year == right.year
            && (left.month > right.month || (left.month == right.month && left.day > right.day)))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == date_le(left, right)))]
fn rate_date_le(left: RateDate, right: RateDate) -> bool {
    left.year < right.year
        || (left.year == right.year
            && (left.month < right.month || (left.month == right.month && left.day <= right.day)))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn byte_array_eq<const N: usize>(left: [u8; N], right: [u8; N]) -> bool {
    let result = left == right;
    #[cfg(inventory_verus)]
    proof! {
        assert(result ==> left =~= right);
        assert(left == right ==> result);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == sha256_zero_spec(sha)))]
fn sha256_all_zero(sha: [u8; 32]) -> bool {
    sha[0] == 0
        && sha[1] == 0
        && sha[2] == 0
        && sha[3] == 0
        && sha[4] == 0
        && sha[5] == 0
        && sha[6] == 0
        && sha[7] == 0
        && sha[8] == 0
        && sha[9] == 0
        && sha[10] == 0
        && sha[11] == 0
        && sha[12] == 0
        && sha[13] == 0
        && sha[14] == 0
        && sha[15] == 0
        && sha[16] == 0
        && sha[17] == 0
        && sha[18] == 0
        && sha[19] == 0
        && sha[20] == 0
        && sha[21] == 0
        && sha[22] == 0
        && sha[23] == 0
        && sha[24] == 0
        && sha[25] == 0
        && sha[26] == 0
        && sha[27] == 0
        && sha[28] == 0
        && sha[29] == 0
        && sha[30] == 0
        && sha[31] == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn price_unit_eq(left: PriceUnit, right: PriceUnit) -> bool {
    matches!(
        (left, right),
        (PriceUnit::ListenerHours, PriceUnit::ListenerHours)
            | (PriceUnit::LoadBalancerHours, PriceUnit::LoadBalancerHours)
            | (PriceUnit::Other, PriceUnit::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn region_binding_eq(left: RegionBinding, right: RegionBinding) -> bool {
    let result = left.length == right.length && byte_array_eq(left.bytes, right.bytes);
    #[cfg(inventory_verus)]
    proof! {
        assert(result ==> left =~= right);
        assert(left == right ==> result);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
pub fn configuration_eq(left: LoadBalancerConfiguration, right: LoadBalancerConfiguration) -> bool {
    let scheme_eq = matches!(
        (left.scheme, right.scheme),
        (LoadBalancerScheme::Internal, LoadBalancerScheme::Internal)
            | (
                LoadBalancerScheme::InternetFacing,
                LoadBalancerScheme::InternetFacing
            )
    );
    let result = scheme_eq
        && byte_array_eq(
            left.availability_zones_digest,
            right.availability_zones_digest,
        )
        && byte_array_eq(left.listener_rules_digest, right.listener_rules_digest)
        && byte_array_eq(left.target_set_digest, right.target_set_digest);
    #[cfg(inventory_verus)]
    proof! {
        assert(result ==> left =~= right);
        assert(left == right ==> result);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn interval_eq(left: Interval, right: Interval) -> bool {
    left.start_ms == right.start_ms
        && left.end_ms == right.end_ms
        && left.complete == right.complete
        && rate_date_eq(left.date, right.date)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn option_interval_eq(left: Option<Interval>, right: Option<Interval>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => interval_eq(left, right),
        _ => false,
    }
}

#[cfg(not(inventory_verus))]
const MILLIS_PER_DAY: i128 = 86_400_000;

#[cfg(inventory_verus)]
verus! {
    pub const MILLIS_PER_DAY: i128 = 86_400_000;
    pub open spec fn millis_per_day_spec() -> int { 86_400_000int }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == utc_date_spec(milliseconds)))]
fn utc_date(milliseconds: i128) -> Option<RateDate> {
    if !(0..2_005_949_145_600_000).contains(&milliseconds) {
        return None;
    }
    let days = milliseconds / MILLIS_PER_DAY;
    #[cfg(inventory_verus)]
    proof! {
        assert(0 <= days as int <= 23_217_004);
    }
    let result = utc_date_from_days(days);
    #[cfg(inventory_verus)]
    proof! {
        reveal(utc_date_spec);
        reveal(millis_per_day_spec);
        assert(days as int == milliseconds as int / 86_400_000int);
        assert(result == utc_date_spec(milliseconds));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::rlimit(200000))]
#[cfg_attr(inventory_verus, verus_spec(result => requires days >= 0, days <= 23_217_004, ensures result == utc_date_days_spec(days)))]
fn utc_date_from_days(days: i128) -> Option<RateDate> {
    let z = days.checked_add(719_468)?;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era = day_of_era
        .checked_sub(day_of_era / 1_460)?
        .checked_add(day_of_era / 36_524)?
        .checked_sub(day_of_era / 146_096)?
        / 365;
    let mut year = year_of_era.checked_add(era.checked_mul(400)?)?;
    let day_of_year = day_of_era.checked_sub(
        365i128
            .checked_mul(year_of_era)?
            .checked_add(year_of_era / 4)?
            .checked_sub(year_of_era / 100)?,
    )?;
    let month_prime = 5i128.checked_mul(day_of_year)?.checked_add(2)? / 153;
    let day = day_of_year
        .checked_sub(153i128.checked_mul(month_prime)?.checked_add(2)? / 5)?
        .checked_add(1)?;
    let month = if month_prime < 10 {
        month_prime.checked_add(3)?
    } else {
        month_prime.checked_sub(9)?
    };
    if month <= 2 {
        year = year.checked_add(1)?;
    }
    if !(0..=65_535).contains(&year) || !(0..=255).contains(&month) || !(0..=255).contains(&day) {
        return None;
    }
    let year_value = u16::try_from(year).ok()?;
    let month_value = u8::try_from(month).ok()?;
    let day_value = u8::try_from(day).ok()?;
    let result = Some(RateDate::new(year_value, month_value, day_value));
    #[cfg(inventory_verus)]
    proof! {
        reveal(utc_date_days_spec);
        assert(z as int == days as int + 719_468int);
        assert(era as int == (days as int + 719_468int) / 146_097int);
        assert(day_of_era as int == (days as int + 719_468int) % 146_097int);
        assert(year_of_era as int == ((days as int + 719_468int) % 146_097int
            - (days as int + 719_468int) % 146_097int / 1_460int
            + (days as int + 719_468int) % 146_097int / 36_524int
            - (days as int + 719_468int) % 146_097int / 146_096int) / 365int);
        assert(year as int == (era as int * 400int + year_of_era as int
            + if month <= 2 { 1int } else { 0int }));
        assert(day_of_year as int == day_of_era as int - (365int * year_of_era as int
            + year_of_era as int / 4int - year_of_era as int / 100int));
        assert(month_prime as int == (5int * day_of_year as int + 2int) / 153int);
        assert(day as int == day_of_year as int - (153int * month_prime as int + 2int) / 5int + 1int);
        assert(month as int == if month_prime < 10 {
            month_prime as int + 3int
        } else {
            month_prime as int - 9int
        });
        assert(result == utc_date_days_spec(days));
    }
    result
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn utc_date_days_spec(days: i128) -> Option<RateDate> {
        let z = (days as int) + 719_468;
        let era = z / 146_097;
        let day_of_era = z % 146_097;
        let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524
            - day_of_era / 146_096) / 365;
        let year_before_adjustment = year_of_era + era * 400;
        let day_of_year = day_of_era
            - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_prime = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
        let month = if month_prime < 10 { month_prime + 3 } else { month_prime - 9 };
        let year = year_before_adjustment + if month <= 2 { 1int } else { 0int };
        if year < 0 || year > 65_535 || month < 0 || month > 255 || day < 0 || day > 255 {
            None
        } else {
            Some(RateDate { year: year as u16, month: month as u8, day: day as u8 })
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_dates_spec(*interval)))]
pub fn interval_dates(interval: &Interval) -> Option<(RateDate, RateDate)> {
    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        return None;
    }
    let start = utc_date(interval.start_ms)?;
    let end_millis = interval.end_ms.checked_sub(1)?;
    let end = utc_date(end_millis)?;
    Some((start, end))
}
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> (i128, i128)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires value >= 0, ensures
    result.0 as int == value as int / 3_600_000,
    result.1 as int == value as int % 3_600_000,
    value as int == result.0 as int * 3_600_000 + result.1 as int,
    0 <= result.1 as int,
    (result.1 as int) < 3_600_000,
))]
fn split_duration_ms(value: i128) -> (i128, i128) {
    (value / 3_600_000, value % 3_600_000)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> (i128, i128)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires value >= 0, ensures
    result.0 as int == value as int / 10_000_000_000int,
    result.1 as int == value as int % 10_000_000_000int,
    value as int == result.0 as int * 10_000_000_000int + result.1 as int,
    0 <= result.1 as int,
    (result.1 as int) < 10_000_000_000int,
))]
fn split_quantity(value: i128) -> (i128, i128) {
    let result = (value / MONEY_SCALE, value % MONEY_SCALE);
    #[cfg(inventory_verus)]
    proof! {
        assert(result.1 as int >= 0) by (nonlinear_arith)
            requires value as int >= 0,
                result.1 as int == value as int % 10_000_000_000int;
        assert((result.1 as int) < 10_000_000_000int) by (nonlinear_arith)
            requires value as int >= 0,
                result.1 as int == value as int % 10_000_000_000int;
    }
    result
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(remainder_ms: i128) -> i128))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires remainder_ms >= 0, remainder_ms < 3_600_000, ensures
    result as int == remainder_ms as int * money_scale_spec() / 3_600_000,
    result >= 0,
    result < MONEY_SCALE,
))]
fn partial_quantity_ceiling(remainder_ms: i128) -> i128 {
    match remainder_ms.checked_mul(MONEY_SCALE) {
        Some(product) => product / 3_600_000,
        None => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quantity_within_interval_spec(interval, quantity_scaled)))]
pub(super) fn quantity_within_interval(interval: Interval, quantity_scaled: i128) -> bool {
    if quantity_scaled < 0 || interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        return false;
    }
    let Some(duration_ms) = interval.end_ms.checked_sub(interval.start_ms) else {
        return false;
    };
    let (whole_hours, remainder_ms) = split_duration_ms(duration_ms);
    let (quantity_hours, quantity_remainder) = split_quantity(quantity_scaled);
    let max_remainder = partial_quantity_ceiling(remainder_ms);
    let result = quantity_hours < whole_hours
        || (quantity_hours == whole_hours && quantity_remainder <= max_remainder);
    #[cfg(inventory_verus)]
    proof! {
        assert(result == (quantity_hours < whole_hours
            || (quantity_hours == whole_hours && quantity_remainder <= max_remainder)));
        reveal(quantity_within_interval_spec);
        let duration = duration_ms as int;
        let quantity = quantity_scaled as int;
        let scale = 10_000_000_000int;
        assert(money_scale_spec() == scale);
        reveal(money_scale_spec);
        assert(MONEY_SCALE as int == scale);
        assert(scale > 0);
        assert(duration_ms >= 0);
        assert(quantity_scaled >= 0);
        assert(quantity >= 0);
        assert(duration_ms as int == interval.end_ms as int - interval.start_ms as int);
        assert(interval.start_ms as int >= 0);
        assert(interval.end_ms as int > interval.start_ms as int);
        assert(whole_hours as int == duration / 3_600_000);
        assert(remainder_ms as int == duration % 3_600_000);
        assert(quantity_hours as int == quantity / 10_000_000_000int);
        assert(quantity_remainder as int == quantity % 10_000_000_000int);
        assert(duration == whole_hours as int * 3_600_000 + remainder_ms as int);
        assert(quantity == quantity_hours as int * scale + quantity_remainder as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(duration, 3_600_000);
        vstd::arithmetic::div_mod::lemma_mod_bound(duration, 3_600_000);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(quantity, scale);
        vstd::arithmetic::div_mod::lemma_mod_bound(quantity, scale);
        assert(remainder_ms as int >= 0) by (nonlinear_arith)
            requires remainder_ms as int == duration % 3_600_000;
        assert((remainder_ms as int) < 3_600_000) by (nonlinear_arith)
            requires remainder_ms as int == duration % 3_600_000;
        assert(quantity_remainder as int >= 0) by (nonlinear_arith)
            requires quantity_remainder as int == quantity % 10_000_000_000int,
                quantity >= 0;
        assert((quantity_remainder as int) < scale) by (nonlinear_arith)
            requires quantity_remainder as int == quantity % 10_000_000_000int,
                quantity >= 0,
                scale == 10_000_000_000int;
        assert((max_remainder as int) < scale) by (nonlinear_arith)
            requires remainder_ms as int >= 0,
                (remainder_ms as int) < 3_600_000,
                scale > 0,
                max_remainder as int == remainder_ms as int * scale / 3_600_000;
        reveal(money_scale_spec);
        assert(result == quantity_within_interval_spec(interval, quantity_scaled)) by {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(duration, 3_600_000);
            vstd::arithmetic::div_mod::lemma_mod_bound(duration, 3_600_000);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(quantity, scale);
            vstd::arithmetic::div_mod::lemma_mod_bound(quantity, scale);
            assert(duration == interval.end_ms as int - interval.start_ms as int);
            assert(whole_hours as int == duration / 3_600_000);
            assert(remainder_ms as int == duration % 3_600_000);
            assert(quantity_hours as int == quantity / scale);
            assert(quantity_remainder as int == quantity % scale);
            assert(max_remainder as int == remainder_ms as int * scale / 3_600_000);
            assert(quantity_hours as int * scale + quantity_remainder as int == quantity);
            assert(whole_hours as int * 3_600_000 + remainder_ms as int == duration);
            assert(result == (quantity_hours < whole_hours
                || (quantity_hours == whole_hours && quantity_remainder <= max_remainder)));
        }
    }
    result
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Provenance {
    pub evidence_id: u64,
    pub scope_digest: u64,
    pub observation_digest: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Signal<S> {
    pub unit: SignalUnit,
    pub state: SignalState,
    pub count: i128,
    pub billable_quantity_scaled: Option<i128>,
    pub active_counterexample: bool,
    pub listener_references: Option<ListenerReferenceEvidence>,
    pub duplicate_pair: Option<DuplicatePairEvidence<S>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Observation<S> {
    pub id: CheckId,
    pub subject: S,
    pub region: RegionBinding,
    pub kind: Kind,
    pub source: Option<AwsSource>,
    pub dependency_source: Option<AwsSource>,
    pub provenance: Option<Provenance>,
    pub interval: Option<Interval>,
    pub scope: EvidenceScope,
    pub signal: Option<Signal<S>>,
    pub protection: Protection,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Price<S> {
    pub id: CheckId,
    pub subject: S,
    pub interval: Interval,
    pub unit: PriceUnit,
    pub source: PriceSource,
    pub rate_provenance: Option<RateProvenance>,
    pub quantity_scaled: i128,
    pub rate_minor_per_scaled_hour: i128,
    pub amount_minor: i128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct SubjectFacts {
    pub pair_ids_equal: bool,
    pub subject_in_pair: bool,
    pub configurations_equal: bool,
    pub price_subject_matches: bool,
}

// Unverified consumer code: the verified kernel never compares subjects or
// configurations itself, it decides over these precomputed bools. The kernel
// takes these four bools plus the integer and Option fields of the observation
// as its inputs; the proof harness in specs/verus/proofAiwbalancing05.rs mirrors
// this function as subject_facts_h and proves it equal to subject_facts_spec.
#[cfg(not(inventory_verus))]
pub fn subject_facts<S: Copy + Ord + PartialEq>(
    observation: &Observation<S>,
    price_subject: Option<S>,
) -> SubjectFacts {
    let pair = observation.signal.and_then(|signal| signal.duplicate_pair);
    SubjectFacts {
        pair_ids_equal: pair
            .is_some_and(|pair| pair.first_load_balancer == pair.second_load_balancer),
        subject_in_pair: pair.is_some_and(|pair| {
            observation.subject == pair.first_load_balancer
                || observation.subject == pair.second_load_balancer
        }),
        configurations_equal: match pair {
            Some(DuplicatePairEvidence {
                first_configuration: Some(first),
                second_configuration: Some(second),
                ..
            }) => first == second,
            _ => false,
        },
        price_subject_matches: price_subject.is_none_or(|subject| subject == observation.subject),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PolicyCore {
    pub kind: Kind,
    pub source: AwsSource,
    pub dependency_source: AwsSource,
    pub unit: SignalUnit,
    pub state: SignalState,
    pub threshold: i128,
    pub at_least: bool,
    pub lookback_ms: i128,
    pub price_unit: PriceUnit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
    pub core: PolicyCore,
    pub eligible_kind: &'static str,
    pub aws_service: &'static str,
    pub sources: [AwsSource; 2],
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold_rule: &'static str,
    pub lookback: &'static str,
    pub exclusions: [Exclusion; 2],
    pub remediation: Remediation,
    pub remediation_guidance: &'static str,
}

pub const POLICIES: [Policy; 2] = [
    Policy {
        core: CheckId::UnreferencedSharedListener.core(),
        eligible_kind: "AWS::ElasticLoadBalancingV2::Listener",
        aws_service: "Elastic Load Balancing v2",
        sources: [AwsSource::DescribeListeners, AwsSource::DescribeRules],
        units: "listener references",
        evidenced_signal: "separately complete rule, target, and service reference closure, with owner verification and shared-listener/health-check exclusions",
        threshold_rule: "reference count == 0",
        lookback: "complete 30-day observation interval",
        exclusions: [Exclusion::Protection, Exclusion::RetentionLock],
        remediation: Remediation::ReviewAndRemoveUnreferencedSharedListener,
        remediation_guidance: "Review listener ownership, rule, target, and service dependencies before any cleanup.",
    },
    Policy {
        core: CheckId::DuplicateOverlappingLoadBalancer.core(),
        eligible_kind: "AWS::ElasticLoadBalancingV2::LoadBalancer",
        aws_service: "Elastic Load Balancing v2",
        sources: [
            AwsSource::DescribeLoadBalancers,
            AwsSource::DescribeListeners,
        ],
        units: "overlapping load balancers",
        evidenced_signal: "pair-identified load balancers with equal scheme, availability-zone, listener-rule, and target-set configuration plus owner-confirmed redundancy",
        threshold_rule: "complete 30-day pair evidence and identical configurations",
        lookback: "complete 30-day observation interval",
        exclusions: [Exclusion::Protection, Exclusion::RetentionLock],
        remediation: Remediation::ReviewAndConsolidateDuplicateLoadBalancer,
        remediation_guidance: "Review pair ownership and traffic dependencies before any consolidation.",
    },
];

impl CheckId {
    pub const ALL: [Self; 2] = [
        Self::UnreferencedSharedListener,
        Self::DuplicateOverlappingLoadBalancer,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnreferencedSharedListener => "balancing.unreferenced_shared_listener",
            Self::DuplicateOverlappingLoadBalancer => {
                "balancing.duplicate_overlapping_lb_footprint"
            }
        }
    }

    pub const fn policy(self) -> Policy {
        let [listener, duplicate] = POLICIES;
        match self {
            Self::UnreferencedSharedListener => listener,
            Self::DuplicateOverlappingLoadBalancer => duplicate,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.kind == policy_core_spec(self).kind,
        result.source == policy_core_spec(self).source,
        result.dependency_source == policy_core_spec(self).dependency_source,
        result.unit == policy_core_spec(self).unit,
        result.state == policy_core_spec(self).state,
        result.threshold == policy_core_spec(self).threshold,
        result.at_least == policy_core_spec(self).at_least,
        result.lookback_ms as int == policy_core_spec(self).lookback_ms as int,
        result.price_unit == policy_core_spec(self).price_unit,
    ))]
    pub const fn core(self) -> PolicyCore {
        match self {
            Self::UnreferencedSharedListener => PolicyCore {
                kind: Kind::Elbv2Listener,
                source: AwsSource::DescribeListeners,
                dependency_source: AwsSource::DescribeRules,
                unit: SignalUnit::ListenerReferences,
                state: SignalState::Shared,
                threshold: 0,
                at_least: false,
                lookback_ms: 2_592_000_000,
                price_unit: PriceUnit::ListenerHours,
            },
            Self::DuplicateOverlappingLoadBalancer => PolicyCore {
                kind: Kind::Elbv2LoadBalancer,
                source: AwsSource::DescribeLoadBalancers,
                dependency_source: AwsSource::DescribeListeners,
                unit: SignalUnit::OverlappingLoadBalancers,
                state: SignalState::Overlapping,
                threshold: 1,
                at_least: true,
                lookback_ms: 2_592_000_000,
                price_unit: PriceUnit::LoadBalancerHours,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NotAssessedReason {
    MissingSource,
    MissingDependencySource,
    MissingProvenance,
    MissingInterval,
    InvalidInterval,
    IncompleteInterval,
    InsufficientLookback,
    IncompleteScope,
    MissingSignal,
    MissingQuantity,
    InvalidSignal,
    IncompleteReferenceClosure,
    MissingOwnerVerification,
    MissingPairConfiguration,
    MissingPairOwnership,
    ConflictingEvidence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum UnpricedReason {
    MissingPrice,
    ConflictingPrice,
    NoAvoidableCharge,
    MissingQuantityEvidence,
    SubjectMismatch,
    CheckMismatch,
    IntervalMismatch,
    UnitMismatch,
    UnknownSource,
    MissingProvenance,
    UnverifiedRate,
    StaleRate,
    RateMismatch,
    ProductMismatch,
    CurrencyMismatch,
    InvalidQuantity,
    InvalidAmount,
    AmountOverflow,
    InexactAmount,
    AmountQuantityMismatch,
    QuantityMismatch,
    RegionMismatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Decision {
    NotAssessed,
    NoSavings,
    RemediationRecommended,
    Protected,
    RetentionBlocked,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(any(inventory_verus, flux), derive(Copy))]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Pricing<S> {
    #[cfg(any(inventory_verus, flux))]
    Priced(Price<S>),
    #[cfg(not(any(inventory_verus, flux)))]
    Priced(Box<Price<S>>),
    Unpriced(UnpricedReason),
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(any(inventory_verus, flux), derive(Copy))]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Assessment<S> {
    pub id: CheckId,
    pub subject: S,
    pub evidence: Observation<S>,
    pub pricing: Pricing<S>,
    pub decision: Decision,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Publication<S> {
    pub id: CheckId,
    pub subject: S,
    pub amount_minor: i128,
    pub rate_provenance: RateProvenance,
}

#[cfg(not(inventory_verus))]
impl<S> Assessment<S> {
    pub fn remediation(&self) -> Option<Remediation> {
        if self.decision == Decision::RemediationRecommended {
            Some(self.id.policy().remediation)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(any(inventory_verus, flux), derive(Copy))]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Classification<S> {
    #[cfg(any(inventory_verus, flux))]
    Match(Assessment<S>),
    #[cfg(not(any(inventory_verus, flux)))]
    Match(Box<Assessment<S>>),
    NoMatch,
    Unknown(NotAssessedReason),
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(any(inventory_verus, flux), derive(Copy))]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PriceSelection<S> {
    Missing,
    #[cfg(any(inventory_verus, flux))]
    One(Price<S>),
    #[cfg(not(any(inventory_verus, flux)))]
    One(Box<Price<S>>),
    Conflict,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observation_fault_spec(*observation, facts)))]
fn observation_fault<S: Copy + Ord + PartialEq>(
    observation: &Observation<S>,
    facts: SubjectFacts,
) -> Option<NotAssessedReason> {
    let policy = observation.id.core();
    if observation.source.is_none() {
        #[cfg(inventory_verus)]
        proof! {
            reveal(observation_fault_spec);
            assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::MissingSource));
        }
        return Some(NotAssessedReason::MissingSource);
    }
    if observation.dependency_source.is_none() {
        #[cfg(inventory_verus)]
        proof! {
            reveal(observation_fault_spec);
            assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::MissingDependencySource));
        }
        return Some(NotAssessedReason::MissingDependencySource);
    }
    if observation.provenance.is_none() {
        #[cfg(inventory_verus)]
        proof! {
            reveal(observation_fault_spec);
            assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::MissingProvenance));
        }
        return Some(NotAssessedReason::MissingProvenance);
    }
    let interval = match observation.interval {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(observation_fault_spec);
                assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::MissingInterval));
            }
            return Some(NotAssessedReason::MissingInterval);
        }
        Some(interval) => interval,
    };
    if !interval.complete {
        #[cfg(inventory_verus)]
        proof! {
            reveal(observation_fault_spec);
            assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::IncompleteInterval));
        }
        return Some(NotAssessedReason::IncompleteInterval);
    }
    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        #[cfg(inventory_verus)]
        proof! {
            reveal(observation_fault_spec);
            assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::InvalidInterval));
        }
        return Some(NotAssessedReason::InvalidInterval);
    }
    if interval
        .end_ms
        .checked_sub(interval.start_ms)
        .unwrap_or(i128::MAX)
        < policy.lookback_ms
    {
        #[cfg(inventory_verus)]
        proof! {
            reveal(observation_fault_spec);
            reveal(policy_core_spec);
            reveal(lookback_ms_spec);
            assert(policy == policy_core_spec(observation.id));
            assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::InsufficientLookback));
        }
        return Some(NotAssessedReason::InsufficientLookback);
    }
    match observation.scope {
        EvidenceScope::Complete => {
            #[cfg(inventory_verus)]
            proof! {
                assert(observation.scope == EvidenceScope::Complete);
            }
        }
        EvidenceScope::Partial => {
            #[cfg(inventory_verus)]
            proof! {
                assert(observation.scope == EvidenceScope::Partial);
                assert(observation.scope != EvidenceScope::Complete);
            }
            #[cfg(inventory_verus)]
            proof! {
                reveal(observation_fault_spec);
                reveal(policy_core_spec);
                assert(observation.source.is_some());
                assert(observation.dependency_source.is_some());
                assert(observation.provenance.is_some());
                assert(interval.complete);
                assert(interval.start_ms >= 0);
                assert(interval.end_ms > interval.start_ms);
                assert(policy == policy_core_spec(observation.id));
                assert(interval.end_ms - interval.start_ms >= policy.lookback_ms);
                assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::IncompleteScope));
            }
            return Some(NotAssessedReason::IncompleteScope);
        }
        EvidenceScope::Unknown => {
            #[cfg(inventory_verus)]
            proof! {
                assert(observation.scope == EvidenceScope::Unknown);
                assert(observation.scope != EvidenceScope::Complete);
            }
            #[cfg(inventory_verus)]
            proof! {
                reveal(observation_fault_spec);
                reveal(policy_core_spec);
                assert(observation.source.is_some());
                assert(observation.dependency_source.is_some());
                assert(observation.provenance.is_some());
                assert(interval.complete);
                assert(interval.start_ms >= 0);
                assert(interval.end_ms > interval.start_ms);
                assert(policy == policy_core_spec(observation.id));
                assert(interval.end_ms - interval.start_ms >= policy.lookback_ms);
                assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::IncompleteScope));
            }
            return Some(NotAssessedReason::IncompleteScope);
        }
    }
    let signal = match observation.signal {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(observation_fault_spec);
                reveal(policy_core_spec);
                assert(observation.source.is_some());
                assert(observation.dependency_source.is_some());
                assert(observation.provenance.is_some());
                assert(interval.complete);
                assert(interval.start_ms >= 0);
                assert(interval.end_ms > interval.start_ms);
                assert(policy == policy_core_spec(observation.id));
                assert(interval.end_ms - interval.start_ms >= policy.lookback_ms);
                assert(observation.scope == EvidenceScope::Complete);
                assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::MissingSignal));
            }
            return Some(NotAssessedReason::MissingSignal);
        }
        Some(signal) => signal,
    };
    if signal.count < 0 {
        #[cfg(inventory_verus)]
        proof! {
            reveal(observation_fault_spec);
            assert(observation.source.is_some());
            assert(observation.dependency_source.is_some());
            assert(observation.provenance.is_some());
            assert(interval.complete);
            assert(interval.start_ms >= 0);
            assert(interval.end_ms > interval.start_ms);
            assert(interval.end_ms - interval.start_ms >= policy.lookback_ms);
            assert(observation.scope == EvidenceScope::Complete);
            assert(signal.count < 0);
            assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::InvalidSignal));
        }
        return Some(NotAssessedReason::InvalidSignal);
    }
    let quantity_scaled = match signal.billable_quantity_scaled {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(observation_fault_spec);
                assert(observation.source.is_some());
                assert(observation.dependency_source.is_some());
                assert(observation.provenance.is_some());
                assert(interval.complete);
                assert(interval.start_ms >= 0);
                assert(interval.end_ms > interval.start_ms);
                assert(interval.end_ms - interval.start_ms >= policy.lookback_ms);
                assert(observation.scope == EvidenceScope::Complete);
                assert(signal.count >= 0);
                assert(signal.billable_quantity_scaled.is_none());
                assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::MissingQuantity));
            }
            return Some(NotAssessedReason::MissingQuantity);
        }
        Some(quantity_scaled) => quantity_scaled,
    };
    if quantity_scaled < 0 {
        #[cfg(inventory_verus)]
        proof! {
            reveal(observation_fault_spec);
            reveal(policy_core_spec);
            assert(observation.source.is_some());
            assert(observation.dependency_source.is_some());
            assert(observation.provenance.is_some());
            assert(interval.complete);
            assert(interval.start_ms >= 0);
            assert(interval.end_ms > interval.start_ms);
            assert(interval.end_ms - interval.start_ms >= policy.lookback_ms);
            assert(observation.scope == EvidenceScope::Complete);
            assert(signal.count >= 0);
            assert(signal.billable_quantity_scaled == Some(quantity_scaled));
            assert(quantity_scaled < 0);
            assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::InvalidSignal));
        }
        return Some(NotAssessedReason::InvalidSignal);
    }
    let quantity_valid = quantity_within_interval(interval, quantity_scaled);
    #[cfg(inventory_verus)]
    proof! {
        reveal(observation_fault_spec);
        reveal(quantity_within_interval_spec);
        assert(quantity_valid == quantity_within_interval_spec(interval, quantity_scaled));
    }
    if !quantity_valid {
        #[cfg(inventory_verus)]
        proof! {
            reveal(observation_fault_spec);
            reveal(quantity_within_interval_spec);
            assert(quantity_valid == quantity_within_interval_spec(interval, quantity_scaled));
            assert(observation_fault_spec(*observation, facts) == Some(NotAssessedReason::InvalidSignal));
        }
        return Some(NotAssessedReason::InvalidSignal);
    }
    match observation.id {
        CheckId::UnreferencedSharedListener => {
            let Some(references) = signal.listener_references else {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(observation_fault_spec);
                    assert(observation_fault_spec(*observation, facts)
                        == Some(NotAssessedReason::IncompleteReferenceClosure));
                }
                return Some(NotAssessedReason::IncompleteReferenceClosure);
            };
            if references.rule_count.is_none()
                || references.target_count.is_none()
                || references.service_count.is_none()
            {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(observation_fault_spec);
                    assert(references.rule_count.is_none()
                        || references.target_count.is_none()
                        || references.service_count.is_none());
                    assert(observation_fault_spec(*observation, facts)
                        == Some(NotAssessedReason::IncompleteReferenceClosure));
                }
                return Some(NotAssessedReason::IncompleteReferenceClosure);
            }
            if references.owner_verified.is_none() {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(observation_fault_spec);
                    assert(references.rule_count.is_some());
                    assert(references.target_count.is_some());
                    assert(references.service_count.is_some());
                    assert(references.owner_verified.is_none());
                    assert(observation_fault_spec(*observation, facts)
                        == Some(NotAssessedReason::MissingOwnerVerification));
                }
                return Some(NotAssessedReason::MissingOwnerVerification);
            }
        }
        CheckId::DuplicateOverlappingLoadBalancer => {
            let Some(pair) = signal.duplicate_pair else {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(observation_fault_spec);
                    assert(signal.billable_quantity_scaled == Some(quantity_scaled));
                    assert(signal.count >= 0);
                    assert(quantity_valid);
                    assert(observation.id == CheckId::DuplicateOverlappingLoadBalancer);
                    assert(observation_fault_spec(*observation, facts)
                        == Some(NotAssessedReason::MissingPairConfiguration));
                }
                return Some(NotAssessedReason::MissingPairConfiguration);
            };
            let pair_configuration_invalid = facts.pair_ids_equal
                || !facts.subject_in_pair
                || pair.first_configuration.is_none()
                || pair.second_configuration.is_none()
                || !option_interval_eq(pair.configuration_window, observation.interval);
            if pair_configuration_invalid {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(observation_fault_spec);
                    reveal(quantity_within_interval_spec);
                    assert(signal.billable_quantity_scaled == Some(quantity_scaled));
                    assert(signal.count >= 0);
                    assert(quantity_valid);
                    assert(observation.id == CheckId::DuplicateOverlappingLoadBalancer);
                    assert(pair_configuration_invalid);
                    assert(observation_fault_spec(*observation, facts)
                        == Some(NotAssessedReason::MissingPairConfiguration));
                }
                return Some(NotAssessedReason::MissingPairConfiguration);
            }
            if matches!(pair.ownership, PairOwnership::Unverified) {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(observation_fault_spec);
                    reveal(quantity_within_interval_spec);
                    assert(signal.billable_quantity_scaled == Some(quantity_scaled));
                    assert(signal.count >= 0);
                    assert(quantity_valid);
                    assert(!pair_configuration_invalid);
                    assert(pair.ownership == PairOwnership::Unverified);
                    assert(observation.id == CheckId::DuplicateOverlappingLoadBalancer);
                    assert(pair.first_configuration.is_some());
                    assert(pair.second_configuration.is_some());
                    assert(pair.configuration_window == observation.interval);
                    assert(observation_fault_spec(*observation, facts)
                        == Some(NotAssessedReason::MissingPairOwnership));
                }
                return Some(NotAssessedReason::MissingPairOwnership);
            }
        }
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(observation_fault_spec);
        assert(observation_fault_spec(*observation, facts) == None);
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (
    match (observation.kind, policy.kind) {
        (Kind::Elbv2Listener, Kind::Elbv2Listener) => true,
        (Kind::Elbv2LoadBalancer, Kind::Elbv2LoadBalancer) => true,
        (Kind::Other, Kind::Other) => true,
        _ => false,
    }
    && match observation.source {
        None => false,
        Some(source) => match (source, policy.source) {
            (AwsSource::DescribeListeners, AwsSource::DescribeListeners) => true,
            (AwsSource::DescribeLoadBalancers, AwsSource::DescribeLoadBalancers) => true,
            (AwsSource::DescribeRules, AwsSource::DescribeRules) => true,
            (AwsSource::Other, AwsSource::Other) => true,
            _ => false,
        },
    }
    && match observation.dependency_source {
        None => false,
        Some(source) => match (source, policy.dependency_source) {
            (AwsSource::DescribeListeners, AwsSource::DescribeListeners) => true,
            (AwsSource::DescribeLoadBalancers, AwsSource::DescribeLoadBalancers) => true,
            (AwsSource::DescribeRules, AwsSource::DescribeRules) => true,
            (AwsSource::Other, AwsSource::Other) => true,
            _ => false,
        },
    }
)))]
fn eligible_core_matches<S: Copy + Ord + PartialEq>(
    observation: &Observation<S>,
    policy: PolicyCore,
) -> bool {
    matches!(
        (observation.kind, policy.kind),
        (Kind::Elbv2Listener, Kind::Elbv2Listener)
            | (Kind::Elbv2LoadBalancer, Kind::Elbv2LoadBalancer)
            | (Kind::Other, Kind::Other)
    ) && matches!(
        (observation.source, policy.source),
        (
            Some(AwsSource::DescribeListeners),
            AwsSource::DescribeListeners
        ) | (
            Some(AwsSource::DescribeLoadBalancers),
            AwsSource::DescribeLoadBalancers
        ) | (Some(AwsSource::DescribeRules), AwsSource::DescribeRules)
            | (Some(AwsSource::Other), AwsSource::Other)
    ) && matches!(
        (observation.dependency_source, policy.dependency_source),
        (
            Some(AwsSource::DescribeListeners),
            AwsSource::DescribeListeners
        ) | (
            Some(AwsSource::DescribeLoadBalancers),
            AwsSource::DescribeLoadBalancers
        ) | (Some(AwsSource::DescribeRules), AwsSource::DescribeRules)
            | (Some(AwsSource::Other), AwsSource::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligible_signal_spec(signal, policy, interval, facts)))]
fn eligible_signal_matches<S: Copy + Ord + PartialEq>(
    signal: Option<Signal<S>>,
    policy: PolicyCore,
    interval: Option<Interval>,
    facts: SubjectFacts,
) -> bool {
    let result = match signal {
        Some(signal) => {
            let unit_matches = matches!(
                (signal.unit, policy.unit),
                (
                    SignalUnit::ListenerReferences,
                    SignalUnit::ListenerReferences
                ) | (
                    SignalUnit::OverlappingLoadBalancers,
                    SignalUnit::OverlappingLoadBalancers
                )
            );
            let state_matches = matches!(
                (signal.state, policy.state),
                (SignalState::Shared, SignalState::Shared)
                    | (SignalState::Unshared, SignalState::Unshared)
                    | (SignalState::Overlapping, SignalState::Overlapping)
                    | (SignalState::Disjoint, SignalState::Disjoint)
            );
            let evidence_matches = match (
                policy.unit,
                signal.listener_references,
                signal.duplicate_pair,
            ) {
                (SignalUnit::ListenerReferences, Some(references), None) => {
                    references.rule_count == Some(0)
                        && references.target_count == Some(0)
                        && references.service_count == Some(0)
                        && references.owner_verified == Some(true)
                        && !references.shared
                        && !references.health_check
                }
                (SignalUnit::OverlappingLoadBalancers, None, Some(pair)) => {
                    match (pair.first_configuration, pair.second_configuration) {
                        (Some(_), Some(_)) => {
                            !facts.pair_ids_equal
                                && facts.subject_in_pair
                                && facts.configurations_equal
                                && option_interval_eq(pair.configuration_window, interval)
                                && matches!(pair.ownership, PairOwnership::Redundant)
                        }
                        _ => false,
                    }
                }
                _ => false,
            };
            let threshold_result = threshold_met(signal.count, policy.threshold, policy.at_least);
            #[cfg(inventory_verus)]
            proof! {
                reveal(decision::threshold_met_spec);
                assert(threshold_result == decision::threshold_met_spec(
                    signal.count as int,
                    policy.threshold as int,
                    policy.at_least,
                ));
            }
            unit_matches
                && state_matches
                && evidence_matches
                && !signal.active_counterexample
                && threshold_result
        }
        None => false,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(decision::threshold_met_spec);
        reveal(eligible_signal_spec);
        assert(result == eligible_signal_spec(signal, policy, interval, facts));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligible_spec(*observation, facts)))]
fn eligible<S: Copy + Ord + PartialEq>(observation: &Observation<S>, facts: SubjectFacts) -> bool {
    let policy = observation.id.core();
    let core_matches = eligible_core_matches(observation, policy);
    let signal_matches =
        eligible_signal_matches(observation.signal, policy, observation.interval, facts);
    let result = core_matches && signal_matches;
    #[cfg(inventory_verus)]
    proof! {
        reveal(eligible_spec);
        reveal(policy_core_spec);
        reveal(decision::threshold_met_spec);
        let expected_policy = policy_core_spec(observation.id);
        assert(policy.kind == expected_policy.kind);
        assert(policy.source == expected_policy.source);
        assert(policy.dependency_source == expected_policy.dependency_source);
        assert(policy.unit == expected_policy.unit);
        assert(policy.state == expected_policy.state);
        assert(policy.threshold as int == expected_policy.threshold as int);
        assert(policy.at_least == expected_policy.at_least);
        assert(policy.price_unit == expected_policy.price_unit);
        assert(result == eligible_spec(*observation, facts)) by {
            reveal(eligible_spec);
            reveal(policy_core_spec);
            reveal(decision::threshold_met_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == amount_fault_spec(*price)))]
fn amount_fault<S: Copy>(price: &Price<S>) -> Option<UnpricedReason> {
    let result = match price
        .quantity_scaled
        .checked_mul(price.rate_minor_per_scaled_hour)
    {
        None => Some(UnpricedReason::AmountOverflow),
        Some(product) if product % 10_000_000_000 != 0 => Some(UnpricedReason::InexactAmount),
        Some(product) if product / 10_000_000_000 != price.amount_minor => {
            Some(UnpricedReason::AmountQuantityMismatch)
        }
        Some(_) => None,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == amount_fault_spec(*price));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quantity_matches_spec(*observation, *price)))]
fn quantity_matches<S: Copy>(observation: &Observation<S>, price: &Price<S>) -> Option<bool> {
    #[cfg(inventory_verus)]
    let result = match observation.signal {
        None => None,
        Some(signal) => match signal.billable_quantity_scaled {
            None => None,
            Some(quantity_scaled) => Some(quantity_scaled == price.quantity_scaled),
        },
    };
    #[cfg(not(inventory_verus))]
    let result = observation
        .signal
        .and_then(|signal| signal.billable_quantity_scaled)
        .map(|quantity_scaled| quantity_scaled == price.quantity_scaled);
    #[cfg(inventory_verus)]
    proof! {
        reveal(quantity_matches_spec);
        assert(result == quantity_matches_spec(*observation, *price));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == post_amount_fault_spec(*observation, *price)))]
fn post_amount_fault<S: Copy + PartialEq>(
    observation: &Observation<S>,
    price: &Price<S>,
) -> Option<UnpricedReason> {
    let quantity_matches = quantity_matches(observation, price);
    let amount_fault_result = amount_fault(price);
    let result = match (amount_fault_result, quantity_matches, observation.id) {
        (Some(reason), _, _) => Some(reason),
        (None, None, CheckId::DuplicateOverlappingLoadBalancer) => {
            Some(UnpricedReason::MissingQuantityEvidence)
        }
        (None, None, _) => Some(UnpricedReason::QuantityMismatch),
        (None, Some(false), _) => Some(UnpricedReason::QuantityMismatch),
        (None, Some(true), CheckId::DuplicateOverlappingLoadBalancer) => {
            Some(UnpricedReason::MissingQuantityEvidence)
        }
        (None, Some(true), _) => Some(UnpricedReason::NoAvoidableCharge),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(amount_fault_result == amount_fault_spec(*price));
        reveal(post_amount_fault_spec);
        reveal(quantity_matches_spec);
        reveal(amount_fault_spec);
        reveal(date_agrees_spec);
        assert(quantity_matches == quantity_matches_spec(*observation, *price));
        assert(result == post_amount_fault_spec(*observation, *price)) by {
            reveal(post_amount_fault_spec);
            if amount_fault_result.is_some() {
                assert(amount_fault_spec(*price).is_some());
            } else {
                assert(amount_fault_spec(*price).is_none());
            }
            if quantity_matches.is_none() {
                assert(quantity_matches_spec(*observation, *price).is_none());
            } else if quantity_matches == Some(false) {
                assert(quantity_matches_spec(*observation, *price) == Some(false));
            } else {
                assert(quantity_matches_spec(*observation, *price) == Some(true));
            }
        }
    }
    result
}

#[cfg(inventory_verus)]
verus! {
proof fn price_fault_head_mismatch<S: Copy>(
    observation: Observation<S>,
    price: Price<S>,
    interval: Interval,
    facts: SubjectFacts,
)
    requires
        facts.price_subject_matches,
        price.id == observation.id,
        observation.interval == Some(interval),
        !interval_head_agrees_spec(price.interval, interval),
    ensures
        price_fault_spec(observation, price, facts) == Some(UnpricedReason::IntervalMismatch),
{
    reveal(price_fault_spec);
    assert(!interval_head_agrees_spec(price.interval, interval));
}

#[cfg(inventory_verus)]
proof fn price_fault_date_mismatch<S: Copy>(
    observation: Observation<S>,
    price: Price<S>,
    interval: Interval,
    facts: SubjectFacts,
)
    requires
        facts.price_subject_matches,
        price.id == observation.id,
        observation.interval == Some(interval),
        price.interval.start_ms == interval.start_ms,
        price.interval.end_ms == interval.end_ms,
        price.interval.complete == interval.complete,
        price.interval.date != interval.date,
    ensures
        price_fault_spec(observation, price, facts) == Some(UnpricedReason::IntervalMismatch),
{
    reveal(price_fault_spec);
    assert(!date_agrees_spec(price.interval.date, interval.date)) by {
        reveal(date_agrees_spec);
    }
}
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_fault_spec(*observation, *price, facts)))]
fn price_fault<S: Copy + PartialEq>(
    observation: &Observation<S>,
    price: &Price<S>,
    facts: SubjectFacts,
) -> Option<UnpricedReason> {
    let result = if !facts.price_subject_matches {
        Some(UnpricedReason::SubjectMismatch)
    } else if !matches!(
        (price.id, observation.id),
        (
            CheckId::UnreferencedSharedListener,
            CheckId::UnreferencedSharedListener
        ) | (
            CheckId::DuplicateOverlappingLoadBalancer,
            CheckId::DuplicateOverlappingLoadBalancer
        )
    ) {
        Some(UnpricedReason::CheckMismatch)
    } else {
        match observation.interval {
            None => Some(UnpricedReason::IntervalMismatch),
            Some(interval) => {
                #[cfg(inventory_verus)]
                proof! {
                    assert(observation.interval == Some(interval));
                }
                if price.interval.start_ms != interval.start_ms {
                    #[cfg(inventory_verus)]
                    proof! {
                        price_fault_head_mismatch(*observation, *price, interval, facts);
                    }
                    return Some(UnpricedReason::IntervalMismatch);
                }
                if price.interval.end_ms != interval.end_ms {
                    #[cfg(inventory_verus)]
                    proof! {
                        price_fault_head_mismatch(*observation, *price, interval, facts);
                    }
                    return Some(UnpricedReason::IntervalMismatch);
                }
                if price.interval.complete != interval.complete {
                    #[cfg(inventory_verus)]
                    proof! {
                        price_fault_head_mismatch(*observation, *price, interval, facts);
                    }
                    return Some(UnpricedReason::IntervalMismatch);
                }
                if !rate_date_eq(price.interval.date, interval.date) {
                    #[cfg(inventory_verus)]
                    proof! {
                        price_fault_date_mismatch(*observation, *price, interval, facts);
                    }
                    return Some(UnpricedReason::IntervalMismatch);
                }
                let dates = interval_dates(&interval);
                let Some((start_date, end_date)) = dates else {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(price_fault_spec);
                        assert(price.interval.start_ms == interval.start_ms);
                        assert(price.interval.end_ms == interval.end_ms);
                        assert(price.interval.complete == interval.complete);
                        assert(price.interval.date == interval.date);
                        assert(dates.is_none());
                        assert(price_fault_spec(*observation, *price, facts) == Some(UnpricedReason::IntervalMismatch));
                    }
                    return Some(UnpricedReason::IntervalMismatch);
                };
                if !rate_date_eq(interval.date, start_date) {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(price_fault_spec);
                        reveal(interval_dates_spec);
                        assert(price.interval.start_ms == interval.start_ms);
                        assert(price.interval.end_ms == interval.end_ms);
                        assert(price.interval.complete == interval.complete);
                        assert(price.interval.date == interval.date);
                        assert(dates == interval_dates_spec(interval));
                        assert(interval_dates_spec(price.interval) == interval_dates_spec(interval)) by { }
                        assert(dates == Some((start_date, end_date)));
                        reveal(date_agrees_spec);
                        assert(interval.date != start_date);
                        assert(!date_agrees_spec(interval.date, start_date));
                        assert(price_fault_spec(*observation, *price, facts) == Some(UnpricedReason::IntervalMismatch));
                    }
                    return Some(UnpricedReason::IntervalMismatch);
                }
                if !price_unit_eq(price.unit, observation.id.core().price_unit) {
                    return Some(UnpricedReason::UnitMismatch);
                }
                if !matches!(price.source, PriceSource::AwsPriceList) {
                    return Some(UnpricedReason::UnknownSource);
                }
                if price.quantity_scaled < 0 || price.rate_minor_per_scaled_hour < 0 {
                    return Some(UnpricedReason::InvalidQuantity);
                }
                if price.amount_minor < 0 {
                    return Some(UnpricedReason::InvalidAmount);
                }
                let Some(provenance) = price.rate_provenance else {
                    return Some(UnpricedReason::MissingProvenance);
                };
                if !matches!(provenance.verification, RateVerification::Verified) {
                    return Some(UnpricedReason::UnverifiedRate);
                }
                if sha256_all_zero(provenance.source_sha256) {
                    return Some(UnpricedReason::MissingProvenance);
                }
                if !price_unit_eq(provenance.product, price.unit)
                    || !price_unit_eq(provenance.product, observation.id.core().price_unit)
                {
                    return Some(UnpricedReason::ProductMismatch);
                }
                if !region_binding_eq(provenance.region, observation.region) {
                    return Some(UnpricedReason::RegionMismatch);
                }
                if !byte_array_eq(provenance.currency, *b"USD") {
                    return Some(UnpricedReason::CurrencyMismatch);
                }
                if !interval_eq(provenance.interval, price.interval) {
                    return Some(UnpricedReason::IntervalMismatch);
                }
                if !rate_date_eq(provenance.rate_date, start_date)
                    || rate_date_gt(provenance.effective_start, start_date)
                    || match provenance.effective_end {
                        Some(end) => rate_date_le(end, end_date),
                        None => false,
                    }
                {
                    return Some(UnpricedReason::StaleRate);
                }
                if provenance.rate_minor_per_scaled_hour != price.rate_minor_per_scaled_hour {
                    return Some(UnpricedReason::RateMismatch);
                }
                if provenance.quantity_scaled != price.quantity_scaled {
                    return Some(UnpricedReason::QuantityMismatch);
                }
                post_amount_fault(observation, price)
            }
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(price_fault_spec);
        assert(result == price_fault_spec(*observation, *price, facts)) by { };
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_spec(*observation, amount_minor)))]
fn decision<S: Copy>(observation: &Observation<S>, amount_minor: i128) -> Decision {
    #[cfg(inventory_verus)]
    proof! { reveal(decision_spec); }
    if amount_minor == 0 {
        return Decision::NoSavings;
    }
    match observation.protection {
        Protection::None => Decision::RemediationRecommended,
        Protection::Protected => Decision::Protected,
        Protection::RetentionLocked => Decision::RetentionBlocked,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matched_selection_spec(observation, selection, facts)))]
fn matched<S: Copy + PartialEq>(
    observation: Observation<S>,
    selection: PriceSelection<S>,
    facts: SubjectFacts,
) -> Classification<S> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(matched_selection_spec);
        reveal(decision_spec);
    }
    let pricing = match selection {
        PriceSelection::Missing => Pricing::Unpriced(match observation.id {
            CheckId::UnreferencedSharedListener => UnpricedReason::NoAvoidableCharge,
            CheckId::DuplicateOverlappingLoadBalancer => UnpricedReason::MissingQuantityEvidence,
        }),
        PriceSelection::Conflict => Pricing::Unpriced(UnpricedReason::ConflictingPrice),
        PriceSelection::One(price) => {
            #[cfg(not(any(inventory_verus, flux)))]
            let price = *price;
            match price_fault(&observation, &price, facts) {
                Some(reason) => Pricing::Unpriced(reason),
                None => {
                    #[cfg(any(inventory_verus, flux))]
                    {
                        Pricing::Priced(price)
                    }
                    #[cfg(not(any(inventory_verus, flux)))]
                    {
                        Pricing::Priced(Box::new(price))
                    }
                }
            }
        }
    };
    let decision = match &pricing {
        Pricing::Priced(price) => decision(&observation, price.amount_minor),
        Pricing::Unpriced(_) => Decision::NotAssessed,
    };
    #[cfg(any(inventory_verus, flux))]
    let result = Classification::Match(Assessment {
        id: observation.id,
        subject: observation.subject,
        evidence: observation,
        pricing,
        decision,
    });
    #[cfg(not(any(inventory_verus, flux)))]
    let result = Classification::Match(Box::new(Assessment {
        id: observation.id,
        subject: observation.subject,
        evidence: observation,
        pricing,
        decision,
    }));
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_selection_spec(observation, selection, facts)))]
pub fn classify_selection<S: Copy + Ord + PartialEq>(
    observation: Observation<S>,
    selection: PriceSelection<S>,
    facts: SubjectFacts,
) -> Classification<S> {
    let result = if let Some(reason) = observation_fault(&observation, facts) {
        Classification::Unknown(reason)
    } else if !eligible(&observation, facts) {
        Classification::NoMatch
    } else {
        matched(observation, selection, facts)
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_selection_spec);
        reveal(observation_fault_spec);
        reveal(eligible_spec);
        reveal(matched_selection_spec);
        assert(result == classify_selection_spec(observation, selection, facts));
    }
    result
}

#[cfg(not(inventory_verus))]
pub fn classify<S: Copy + Ord + PartialEq>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Classification<S> {
    let price_subject = price.map(|price| price.subject);
    let facts = subject_facts(&observation, price_subject);
    let selection = match price {
        #[cfg(any(inventory_verus, flux))]
        Some(price) => PriceSelection::One(price),
        #[cfg(not(any(inventory_verus, flux)))]
        Some(price) => PriceSelection::One(Box::new(price)),
        None => PriceSelection::Missing,
    };
    classify_selection(observation, selection, facts)
}

#[cfg(not(inventory_verus))]
pub fn publication<S: Copy + Ord + PartialEq>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Option<Publication<S>> {
    publication_of(classify(observation, price))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == publication_of_spec(classification)))]
pub fn publication_of<S: Copy + Ord + PartialEq>(
    classification: Classification<S>,
) -> Option<Publication<S>> {
    let Classification::Match(assessment) = classification else {
        return None;
    };
    if !matches!(assessment.decision, Decision::RemediationRecommended) {
        return None;
    }
    let Pricing::Priced(price) = &assessment.pricing else {
        return None;
    };
    Some(Publication {
        id: assessment.id,
        subject: assessment.subject,
        amount_minor: price.amount_minor,
        rate_provenance: price.rate_provenance?,
    })
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Item<S> {
    Assessed(Box<Assessment<S>>),
    Unknown {
        id: CheckId,
        subject: S,
        region: RegionBinding,
        reason: NotAssessedReason,
    },
}

#[cfg(not(any(inventory_verus, flux)))]
impl<S> Item<S> {
    pub fn id(&self) -> CheckId {
        match self {
            Self::Assessed(assessment) => assessment.id,
            Self::Unknown { id, .. } => *id,
        }
    }

    pub fn subject(&self) -> &S {
        match self {
            Self::Assessed(assessment) => &assessment.subject,
            Self::Unknown { subject, .. } => subject,
        }
    }

    pub fn region(&self) -> RegionBinding {
        match self {
            Self::Assessed(assessment) => assessment.evidence.region,
            Self::Unknown { region, .. } => *region,
        }
    }

    pub fn amount_minor(&self) -> Option<i128> {
        match self {
            Self::Assessed(assessment) => match &assessment.pricing {
                Pricing::Priced(price) => Some(price.amount_minor),
                Pricing::Unpriced(_) => None,
            },
            _ => None,
        }
    }

    pub fn publication(&self) -> Option<Publication<S>>
    where
        S: Copy + Ord + PartialEq,
    {
        match self {
            Self::Assessed(assessment) => {
                let price = match &assessment.pricing {
                    Pricing::Priced(price) => Some(**price),
                    Pricing::Unpriced(_) => None,
                };
                publication(assessment.evidence, price)
            }
            Self::Unknown { .. } => None,
        }
    }
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Batch<S> {
    pub items: Vec<Item<S>>,
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BalancingReport<S> {
    pub items: Vec<Item<S>>,
    pub recommended_savings_minor: i128,
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BatchError {
    TooManyObservations,
    TooManyPrices,
    AllocationFailed,
    SavingsOverflow,
}

#[cfg(not(any(inventory_verus, flux)))]
fn same_pair_evidence<S: Copy + Ord + PartialEq>(
    left: &Observation<S>,
    right: &Observation<S>,
) -> bool {
    if left.id == CheckId::DuplicateOverlappingLoadBalancer {
        return match (
            left.signal
                .as_ref()
                .and_then(|signal| signal.duplicate_pair),
            right
                .signal
                .as_ref()
                .and_then(|signal| signal.duplicate_pair),
        ) {
            (Some(left_pair), Some(right_pair)) => {
                let mut normalized_left = *left;
                let normalized_right = *right;
                let Some(mut left_signal) = normalized_left.signal else {
                    return false;
                };
                let mut left_pair = left_pair;
                left_pair.first_load_balancer = right_pair.first_load_balancer;
                left_pair.second_load_balancer = right_pair.second_load_balancer;
                left_signal.duplicate_pair = Some(left_pair);
                normalized_left.subject = normalized_right.subject;
                normalized_left.signal = Some(left_signal);
                normalized_left == normalized_right
            }
            _ => left.subject == right.subject && left == right,
        };
    }
    let mut normalized = *left;
    normalized.subject = right.subject;
    normalized == *right
}

#[cfg(not(any(inventory_verus, flux)))]
fn same_key<S: Copy + Ord + PartialEq>(left: &Observation<S>, right: &Observation<S>) -> bool {
    if left.id != right.id || left.region != right.region {
        return false;
    }
    if left.id == CheckId::DuplicateOverlappingLoadBalancer {
        return match (
            left.signal
                .as_ref()
                .and_then(|signal| signal.duplicate_pair),
            right
                .signal
                .as_ref()
                .and_then(|signal| signal.duplicate_pair),
        ) {
            (Some(left), Some(right)) => {
                left.first_load_balancer == right.first_load_balancer
                    && left.second_load_balancer == right.second_load_balancer
            }
            _ => left.subject == right.subject,
        };
    }
    left.subject == right.subject
}

#[cfg(not(any(inventory_verus, flux)))]
fn price_key<S: PartialEq>(observation: &Observation<S>, price: &Price<S>) -> bool {
    observation.id == price.id
        && observation.subject == price.subject
        && price
            .rate_provenance
            .is_none_or(|provenance| provenance.region == observation.region)
}

#[cfg(not(any(inventory_verus, flux)))]
fn push<S>(items: &mut Vec<Item<S>>, item: Item<S>) -> Result<(), BatchError> {
    items
        .try_reserve(1)
        .map_err(|_| BatchError::AllocationFailed)?;
    items.push(item);
    Ok(())
}

#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_batch<S: Copy + Ord + PartialEq>(
    observations: &[Observation<S>],
    prices: &[Price<S>],
) -> Result<Batch<S>, BatchError> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(BatchError::TooManyObservations);
    }
    if prices.len() > MAX_PRICES {
        return Err(BatchError::TooManyPrices);
    }
    let mut items = Vec::new();
    for (index, observation) in observations.iter().enumerate() {
        if observations
            .iter()
            .take(index)
            .any(|prior| same_key(prior, observation))
        {
            continue;
        }
        if observations
            .iter()
            .any(|other| same_key(observation, other) && !same_pair_evidence(observation, other))
        {
            push(
                &mut items,
                Item::Unknown {
                    id: observation.id,
                    subject: observation.subject,
                    region: observation.region,
                    reason: NotAssessedReason::ConflictingEvidence,
                },
            )?;
            continue;
        }
        let mut selected = None;
        let mut foreign_region = None;
        let mut conflict = false;
        for price in prices {
            if price.id != observation.id || price.subject != observation.subject {
                continue;
            }
            if !price_key(observation, price) {
                if foreign_region.is_none() {
                    foreign_region = Some(*price);
                }
                continue;
            }
            match selected {
                None => selected = Some(*price),
                Some(previous) if previous != *price => conflict = true,
                Some(_) => {}
            }
        }
        if selected.is_none() {
            selected = foreign_region;
        }
        let selection = if conflict {
            PriceSelection::Conflict
        } else {
            match selected {
                Some(price) => PriceSelection::One(Box::new(price)),
                None => PriceSelection::Missing,
            }
        };
        let facts = subject_facts(observation, selected.map(|price| price.subject));
        match classify_selection(*observation, selection, facts) {
            Classification::Match(assessment) => push(&mut items, Item::Assessed(assessment))?,
            Classification::Unknown(reason) => push(
                &mut items,
                Item::Unknown {
                    id: observation.id,
                    subject: observation.subject,
                    region: observation.region,
                    reason,
                },
            )?,
            Classification::NoMatch => {}
        }
    }
    items.sort_unstable_by(|left, right| {
        left.subject()
            .cmp(right.subject())
            .then_with(|| left.id().cmp(&right.id()))
            .then_with(|| left.region().as_str().cmp(right.region().as_str()))
    });
    Ok(Batch { items })
}

#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_report<S: Copy + Ord + PartialEq>(
    observations: &[Observation<S>],
    prices: &[Price<S>],
) -> Result<BalancingReport<S>, BatchError> {
    let batch = assess_batch(observations, prices)?;
    let recommended_savings_minor = batch.items.iter().try_fold(0i128, |total, item| {
        let amount = match item {
            Item::Assessed(assessment)
                if assessment.decision == Decision::RemediationRecommended =>
            {
                match &assessment.pricing {
                    Pricing::Priced(price) => price.amount_minor,
                    Pricing::Unpriced(_) => 0,
                }
            }
            Item::Assessed(_) | Item::Unknown { .. } => 0,
        };
        total.checked_add(amount).ok_or(BatchError::SavingsOverflow)
    })?;
    Ok(BalancingReport {
        items: batch.items,
        recommended_savings_minor,
    })
}

#[cfg(inventory_verus)]
pub mod spec {
    include!("core/spec.rs");
}
#[cfg(inventory_verus)]
use spec::*;
#[cfg(inventory_verus)]
pub use spec::{classify_spec, publication_of_spec, publication_spec};
