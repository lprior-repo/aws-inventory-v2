#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(not(inventory_verus))]
pub mod intake;
#[cfg(not(inventory_verus))]
#[path = "wcloudwatch03/pack.rs"]
pub mod pack;

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

#[path = "wcloudwatch03/flux_core.rs"]
mod flux_core;
pub use flux_core::{
    Classification, CloudWatchPriceFailure, ExclusionReason, NotAssessedReason,
    threshold_classification,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnusedCustomMetrics,
    OrphanedPaidAlarms,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnusedCustomMetrics => "wcloudwatch03.unused_custom_metrics",
            CheckId::OrphanedPaidAlarms => "wcloudwatch03.orphaned_paid_alarms",
        }
    }

    pub const fn lookback_days(&self, policy: &CloudWatchPolicy) -> i128 {
        match self {
            CheckId::UnusedCustomMetrics => policy.metrics_lookback_days,
            CheckId::OrphanedPaidAlarms => policy.alarms_lookback_days,
        }
    }

    pub const fn flag_threshold(&self, policy: &CloudWatchPolicy) -> i128 {
        match self {
            CheckId::UnusedCustomMetrics => policy.metrics_flag_threshold,
            CheckId::OrphanedPaidAlarms => policy.alarms_flag_threshold,
        }
    }

    pub const fn remediation(&self) -> &'static str {
        match self {
            CheckId::UnusedCustomMetrics => {
                "stop emitting the unused custom metric or add the missing dimension"
            }
            CheckId::OrphanedPaidAlarms => {
                "delete the orphaned alarm after confirming its backing metric is retired"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum ResourceKind {
    CustomMetric,
    Alarm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NamespaceClass {
    CustomNamespace,
    AwsNamespace,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlarmKind {
    StandardResolution,
    HighResolution,
    Composite,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == alarm_kinds_equal_spec(left, right)))]
fn alarm_kinds_equal(left: Option<AlarmKind>, right: Option<AlarmKind>) -> bool {
    matches!(
        (left, right),
        (None, None)
            | (
                Some(AlarmKind::StandardResolution),
                Some(AlarmKind::StandardResolution)
            )
            | (
                Some(AlarmKind::HighResolution),
                Some(AlarmKind::HighResolution)
            )
            | (Some(AlarmKind::Composite), Some(AlarmKind::Composite))
    )
}

#[cfg(not(inventory_verus))]
fn map_item_rate_error(error: crate::prices::quote::ItemRateError) -> CloudWatchPriceFailure {
    use crate::prices::quote::{ItemRateError, UnpricedReason};

    if error == ItemRateError::RegionAbsent {
        CloudWatchPriceFailure::RegionAbsent
    } else if error == ItemRateError::PartitionMismatch {
        CloudWatchPriceFailure::ServiceMismatch
    } else if error == ItemRateError::TooManyCandidates {
        CloudWatchPriceFailure::Ambiguous
    } else if error == ItemRateError::UnitMismatch {
        CloudWatchPriceFailure::UnsupportedRate
    } else if let ItemRateError::Unpriced(reason) = error {
        if reason == UnpricedReason::SkuAbsent || reason == UnpricedReason::NoMatchingRate {
            CloudWatchPriceFailure::NoCandidate
        } else if reason == UnpricedReason::UnknownDimension
            || reason == UnpricedReason::UnmatchedDimensions
        {
            CloudWatchPriceFailure::UnknownDimension
        } else if reason == UnpricedReason::TermAbsent {
            CloudWatchPriceFailure::TermAbsent
        } else if reason == UnpricedReason::CurrencyAbsent {
            CloudWatchPriceFailure::CurrencyAbsent
        } else if reason == UnpricedReason::EffectiveDateAbsent {
            CloudWatchPriceFailure::EffectiveDateAbsent
        } else if reason == UnpricedReason::TierAbsent {
            CloudWatchPriceFailure::TierAbsent
        } else if reason == UnpricedReason::AmbiguousSku
            || reason == UnpricedReason::AmbiguousDimension
            || reason == UnpricedReason::AmbiguousRate
        {
            CloudWatchPriceFailure::Ambiguous
        } else {
            CloudWatchPriceFailure::UnsupportedRate
        }
    } else {
        CloudWatchPriceFailure::UnsupportedRate
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchRateQuote {
    check: CheckId,
    alarm_kind: Option<AlarmKind>,
    region: [u8; 32],
    region_len: u8,
    usd_micros_per_unit_month: i128,
    effective_date: (u16, u8, u8),
    catalog_date: (u16, u8, u8),
    resolved_on: (u16, u8, u8),
    source_sha256: [u8; 32],
    sku: [u8; 256],
    sku_len: u16,
    dimension_code: [u8; 256],
    dimension_len: u16,
    service_code: [u8; 32],
    service_len: u8,
    unit: [u8; 32],
    unit_len: u8,
    currency: [u8; 3],
}

#[cfg(not(inventory_verus))]
impl CloudWatchRateQuote {
    pub fn resolve(
        check: CheckId,
        alarm_kind: Option<AlarmKind>,
        index: &crate::prices::p02::PriceIndex,
        query: crate::prices::quote::ItemRateQuery<'_>,
    ) -> Result<Self, CloudWatchPriceFailure> {
        Self::resolve_at(check, alarm_kind, index, query, query.at.date())
    }

    pub fn resolve_at(
        check: CheckId,
        alarm_kind: Option<AlarmKind>,
        index: &crate::prices::p02::PriceIndex,
        query: crate::prices::quote::ItemRateQuery<'_>,
        evaluated_on: crate::prices::p01::PriceDate,
    ) -> Result<Self, CloudWatchPriceFailure> {
        if !matches!(
            (check, alarm_kind),
            (CheckId::UnusedCustomMetrics, None)
                | (
                    CheckId::OrphanedPaidAlarms,
                    Some(AlarmKind::StandardResolution)
                )
                | (CheckId::OrphanedPaidAlarms, Some(AlarmKind::HighResolution))
        ) {
            return Err(CloudWatchPriceFailure::UnknownDimension);
        }
        if let Some(kind) = alarm_kind {
            let expected = match kind {
                AlarmKind::StandardResolution => "Standard Resolution",
                AlarmKind::HighResolution => "High Resolution",
                AlarmKind::Composite => return Err(CloudWatchPriceFailure::UnknownDimension),
            };
            if !query.dimensions.contains(&("alarmType", expected)) {
                return Err(CloudWatchPriceFailure::UnknownDimension);
            }
        }
        if query.currency != crate::prices::p01::Currency::USD {
            return Err(CloudWatchPriceFailure::UnsupportedCurrency);
        }
        if query.service_code != "AmazonCloudWatch" || query.term_type != "OnDemand" {
            return Err(CloudWatchPriceFailure::ServiceMismatch);
        }
        if query.at.date() != evaluated_on {
            return Err(CloudWatchPriceFailure::EffectiveDateAbsent);
        }
        let resolved =
            crate::prices::quote::resolve_item_rate(index, query).map_err(map_item_rate_error)?;
        Self::from_resolved(
            check,
            alarm_kind,
            resolved,
            query.dimensions,
            query.service_code,
            evaluated_on,
        )
        .ok_or(CloudWatchPriceFailure::UnsupportedRate)
    }

    fn from_resolved(
        check: CheckId,
        alarm_kind: Option<AlarmKind>,
        resolved: crate::prices::quote::ResolvedItemRate<'_, '_>,
        dimensions: &[(&str, &str)],
        service_code: &str,
        evaluated_on: crate::prices::p01::PriceDate,
    ) -> Option<Self> {
        let selected = resolved.candidate();
        let source = resolved.source();
        let offer = resolved.offer();
        let rate = resolved.rate();
        let expected_unit = match check {
            CheckId::UnusedCustomMetrics => "Metrics",
            CheckId::OrphanedPaidAlarms => "Alarms",
        };
        if !matches!(
            (check, alarm_kind),
            (CheckId::UnusedCustomMetrics, None)
                | (
                    CheckId::OrphanedPaidAlarms,
                    Some(AlarmKind::StandardResolution)
                )
                | (CheckId::OrphanedPaidAlarms, Some(AlarmKind::HighResolution))
        ) {
            return None;
        }
        if let Some(kind) = alarm_kind {
            let expected = match kind {
                AlarmKind::StandardResolution => "Standard Resolution",
                AlarmKind::HighResolution => "High Resolution",
                AlarmKind::Composite => return None,
            };
            if !dimensions
                .iter()
                .any(|(name, value)| *name == "alarmType" && *value == expected)
            {
                return None;
            }
        }
        let amount = rate.amount();
        let scaled = amount.scaled_units();
        let sku_bytes = selected.sku.as_bytes();
        let dimension_bytes = selected.dimension_code.as_bytes();
        let service_bytes = service_code.as_bytes();
        let unit_bytes = rate.unit().as_bytes();
        let micros = scaled.checked_div(10_000)?;
        if rate.unit() != expected_unit
            || rate.term_type() != "OnDemand"
            || amount.currency() != crate::prices::p01::Currency::USD
            || scaled % 10_000 != 0
            || rate.dimension_code() != selected.dimension_code
            || offer.sku() != selected.sku
            || !rate.begin_range().bytes().all(|byte| byte == b'0')
            || rate.end_range() != "Inf"
            || sku_bytes.len() > 256
            || dimension_bytes.len() > 256
            || service_bytes.len() > 32
            || unit_bytes.len() > 32
        {
            return None;
        }
        let region_bytes = source.region().as_str().as_bytes();
        let region_len = u8::try_from(region_bytes.len()).ok()?;
        let mut region = [0; 32];
        region
            .get_mut(..region_bytes.len())?
            .copy_from_slice(region_bytes);
        let date = rate.effective_interval().starts_on();
        let catalog_date = source.source_date();
        let resolved_on = evaluated_on;
        if !rate.effective_interval().contains(evaluated_on)
            || (
                catalog_date.year(),
                catalog_date.month(),
                catalog_date.day(),
            ) > (
                evaluated_on.year(),
                evaluated_on.month(),
                evaluated_on.day(),
            )
        {
            return None;
        }
        let mut sku = [0; 256];
        sku.get_mut(..sku_bytes.len())?.copy_from_slice(sku_bytes);
        let mut dimension_code = [0; 256];
        dimension_code
            .get_mut(..dimension_bytes.len())?
            .copy_from_slice(dimension_bytes);
        let mut service_code = [0; 32];
        service_code
            .get_mut(..service_bytes.len())?
            .copy_from_slice(service_bytes);
        let mut unit = [0; 32];
        unit.get_mut(..unit_bytes.len())?
            .copy_from_slice(unit_bytes);
        Some(Self {
            check,
            alarm_kind,
            region,
            region_len,
            usd_micros_per_unit_month: micros,
            effective_date: (date.year(), date.month(), date.day()),
            catalog_date: (
                catalog_date.year(),
                catalog_date.month(),
                catalog_date.day(),
            ),
            resolved_on: (resolved_on.year(), resolved_on.month(), resolved_on.day()),
            source_sha256: *source.source_sha256(),
            sku,
            sku_len: u16::try_from(sku_bytes.len()).ok()?,
            dimension_code,
            dimension_len: u16::try_from(dimension_bytes.len()).ok()?,
            service_code,
            service_len: u8::try_from(service_bytes.len()).ok()?,
            unit,
            unit_len: u8::try_from(unit_bytes.len()).ok()?,
            currency: amount.currency().code(),
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == valid_price_date(date)))]
fn valid_price_date_exec(date: (u16, u8, u8)) -> bool {
    let (year, month, day) = date;
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        _ => return false,
    };
    year >= 1970 && day >= 1 && day <= max_day
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_date_at_or_before(left, right)))]
fn price_date_at_or_before_exec(left: (u16, u8, u8), right: (u16, u8, u8)) -> bool {
    left.0 < right.0
        || (left.0 == right.0 && (left.1 < right.1 || (left.1 == right.1 && left.2 <= right.2)))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ =~= right@)))]
fn byte_slices_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        #[cfg(inventory_verus)]
        proof! {
            assert(left@.len() != right@.len());
            assert(left@ != right@);
        }
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= left.len(),
            left.len() == right.len(),
            forall|i: int| 0 <= i < index as int ==> left@[i] == right@[i],
        decreases left.len() - index,
    ))]
    while index < left.len() {
        if left.get(index) != right.get(index) {
            #[cfg(inventory_verus)]
            proof! {
                assert(left@[index as int] != right@[index as int]);
                assert(left@ != right@);
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(left@ =~= right@);
    }
    true
}

impl CloudWatchRateQuote {
    #[cfg(test)]
    pub(crate) fn test_fixture(
        check: CheckId,
        alarm_kind: Option<AlarmKind>,
        region: &str,
        rate: i128,
    ) -> Self {
        let mut region_bytes = [0; 32];
        let bytes = region.as_bytes();
        let length = bytes.len().min(region_bytes.len());
        for (destination, source) in region_bytes.iter_mut().zip(bytes).take(length) {
            *destination = *source;
        }
        let region_len_result = u8::try_from(length);
        assert!(region_len_result.is_ok(), "fixed buffer length fits u8");
        let region_len = match region_len_result {
            Ok(value) => value,
            Err(_) => std::process::abort(),
        };
        Self {
            check,
            alarm_kind,
            region: region_bytes,
            region_len,
            usd_micros_per_unit_month: rate,
            effective_date: (2025, 1, 1),
            catalog_date: (2025, 1, 1),
            resolved_on: (2025, 1, 1),
            source_sha256: [b's'; 32],
            sku: [b's'; 256],
            sku_len: 1,
            dimension_code: [b'd'; 256],
            dimension_len: 1,
            service_code: [
                b'A', b'm', b'a', b'z', b'o', b'n', b'C', b'l', b'o', b'u', b'd', b'W', b'a', b't',
                b'c', b'h', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            service_len: 16,
            unit: if check == CheckId::UnusedCustomMetrics {
                [
                    b'M', b'e', b't', b'r', b'i', b'c', b's', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                ]
            } else {
                [
                    b'A', b'l', b'a', b'r', b'm', b's', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                ]
            },
            unit_len: if check == CheckId::UnusedCustomMetrics {
                7
            } else {
                6
            },
            currency: *b"USD",
        }
    }

    pub const fn check(self) -> CheckId {
        self.check
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == quote_alarm_kind_spec(self)))]
    pub const fn alarm_kind(self) -> Option<AlarmKind> {
        self.alarm_kind
    }
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == quote_rate_spec(self)))]
    pub const fn usd_micros_per_unit_month(self) -> i128 {
        self.usd_micros_per_unit_month
    }
    pub const fn effective_date(self) -> (u16, u8, u8) {
        self.effective_date
    }
    pub const fn catalog_date(self) -> (u16, u8, u8) {
        self.catalog_date
    }
    pub const fn resolved_on(self) -> (u16, u8, u8) {
        self.resolved_on
    }
    pub const fn source_sha256(self) -> [u8; 32] {
        self.source_sha256
    }
    pub fn sku_bytes(&self) -> &[u8] {
        match self.sku.get(..usize::from(self.sku_len)) {
            Some(bytes) => bytes,
            None => &[],
        }
    }
    pub fn dimension_code_bytes(&self) -> &[u8] {
        match self.dimension_code.get(..usize::from(self.dimension_len)) {
            Some(bytes) => bytes,
            None => &[],
        }
    }
    pub fn service_code_bytes(&self) -> &[u8] {
        match self.service_code.get(..usize::from(self.service_len)) {
            Some(bytes) => bytes,
            None => &[],
        }
    }
    pub fn unit_bytes(&self) -> &[u8] {
        match self.unit.get(..usize::from(self.unit_len)) {
            Some(bytes) => bytes,
            None => &[],
        }
    }
    pub const fn currency_code(self) -> [u8; 3] {
        self.currency
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == quote_valid_for(check, self)))]
    pub(crate) fn valid_for(self, check: CheckId) -> bool {
        if self.region_len > 32u8
            || self.sku_len > 256u16
            || self.dimension_len > 256u16
            || self.service_len > 32u8
            || self.unit_len > 32u8
        {
            #[cfg(inventory_verus)]
            proof! {
                reveal(quote_valid_for);
                reveal(quote_alarm_kind_spec);
                assert(quote_valid_for(check, self) == false);
            }
            return false;
        }
        let expected_unit: &[u8] = match check {
            CheckId::UnusedCustomMetrics => b"Metrics",
            CheckId::OrphanedPaidAlarms => b"Alarms",
        };
        let effective = self.effective_date;
        let catalog = self.catalog_date;
        let resolved = self.resolved_on;
        let effective_date_valid = valid_price_date_exec(effective);
        let catalog_date_valid = valid_price_date_exec(catalog);
        let resolved_date_valid = valid_price_date_exec(resolved);
        let effective_before_resolved = price_date_at_or_before_exec(effective, resolved);
        let catalog_before_resolved = price_date_at_or_before_exec(catalog, resolved);
        let Some(service_bytes) = self.service_code.get(..usize::from(self.service_len)) else {
            return false;
        };
        let Some(unit_bytes) = self.unit.get(..usize::from(self.unit_len)) else {
            return false;
        };
        let check_matches = matches!(
            (check, self.check),
            (CheckId::UnusedCustomMetrics, CheckId::UnusedCustomMetrics)
                | (CheckId::OrphanedPaidAlarms, CheckId::OrphanedPaidAlarms)
        );
        let unit_matches = byte_slices_equal(unit_bytes, expected_unit);
        let service_matches = byte_slices_equal(service_bytes, b"AmazonCloudWatch");
        let currency_matches = byte_slices_equal(&self.currency, b"USD");
        #[cfg(inventory_verus)]
        proof! {
            assert(effective_date_valid == valid_price_date(effective));
            assert(catalog_date_valid == valid_price_date(catalog));
            assert(resolved_date_valid == valid_price_date(resolved));
            assert(effective_before_resolved == price_date_at_or_before(effective, resolved));
            assert(catalog_before_resolved == price_date_at_or_before(catalog, resolved));
            assert(self.region_len <= 32u8);
            assert(self.sku_len <= 256u16);
            assert(self.dimension_len <= 256u16);
            assert(self.service_len <= 32u8);
            assert(self.unit_len <= 32u8);
            assert(service_bytes@ == self.service_code@.subrange(0, self.service_len as int));
            assert(unit_bytes@ == self.unit@.subrange(0, self.unit_len as int));
            assert(service_matches == (self.service_code@.subrange(0, self.service_len as int) =~= b"AmazonCloudWatch"@));
            assert(expected_unit.len() as int == match check {
                CheckId::UnusedCustomMetrics => 7int,
                CheckId::OrphanedPaidAlarms => 6int,
            });
            assert(unit_matches == (self.unit@.subrange(0, self.unit_len as int) =~= match check {
                CheckId::UnusedCustomMetrics => b"Metrics"@,
                CheckId::OrphanedPaidAlarms => b"Alarms"@,
            }));
            assert(currency_matches == (self.currency@ =~= b"USD"@));
            assert(check_matches == match (check, self.check) {
                (CheckId::UnusedCustomMetrics, CheckId::UnusedCustomMetrics)
                | (CheckId::OrphanedPaidAlarms, CheckId::OrphanedPaidAlarms) => true,
                _ => false,
            });
            if service_matches {
                assert(self.service_len == 16u8);
            }
            if unit_matches {
                assert(self.unit_len as int == match check {
                    CheckId::UnusedCustomMetrics => 7int,
                    CheckId::OrphanedPaidAlarms => 6int,
                });
            }
        }
        let result = check_matches
            && (self.source_sha256[0] != 0
                || self.source_sha256[1] != 0
                || self.source_sha256[2] != 0
                || self.source_sha256[3] != 0
                || self.source_sha256[4] != 0
                || self.source_sha256[5] != 0
                || self.source_sha256[6] != 0
                || self.source_sha256[7] != 0
                || self.source_sha256[8] != 0
                || self.source_sha256[9] != 0
                || self.source_sha256[10] != 0
                || self.source_sha256[11] != 0
                || self.source_sha256[12] != 0
                || self.source_sha256[13] != 0
                || self.source_sha256[14] != 0
                || self.source_sha256[15] != 0
                || self.source_sha256[16] != 0
                || self.source_sha256[17] != 0
                || self.source_sha256[18] != 0
                || self.source_sha256[19] != 0
                || self.source_sha256[20] != 0
                || self.source_sha256[21] != 0
                || self.source_sha256[22] != 0
                || self.source_sha256[23] != 0
                || self.source_sha256[24] != 0
                || self.source_sha256[25] != 0
                || self.source_sha256[26] != 0
                || self.source_sha256[27] != 0
                || self.source_sha256[28] != 0
                || self.source_sha256[29] != 0
                || self.source_sha256[30] != 0
                || self.source_sha256[31] != 0)
            && currency_matches
            && self.service_len == 16
            && service_matches
            && self.unit_len
                == match check {
                    CheckId::UnusedCustomMetrics => 7,
                    CheckId::OrphanedPaidAlarms => 6,
                }
            && unit_matches
            && self.region_len > 0
            && self.sku_len > 0
            && self.dimension_len > 0
            && matches!(
                (check, self.alarm_kind),
                (CheckId::UnusedCustomMetrics, None)
                    | (
                        CheckId::OrphanedPaidAlarms,
                        Some(AlarmKind::StandardResolution)
                    )
                    | (CheckId::OrphanedPaidAlarms, Some(AlarmKind::HighResolution))
            )
            && effective_date_valid
            && catalog_date_valid
            && resolved_date_valid
            && effective_before_resolved
            && catalog_before_resolved;
        #[cfg(inventory_verus)]
        proof! {
            reveal(quote_valid_for);
            reveal(quote_alarm_kind_spec);
            reveal(valid_price_date);
            reveal(price_date_at_or_before);
            if quote_valid_for(check, self) {
                assert(self.check == check);
                assert(self.source_sha256[0] != 0u8
                    || self.source_sha256[1] != 0u8
                    || self.source_sha256[2] != 0u8
                    || self.source_sha256[3] != 0u8
                    || self.source_sha256[4] != 0u8
                    || self.source_sha256[5] != 0u8
                    || self.source_sha256[6] != 0u8
                    || self.source_sha256[7] != 0u8
                    || self.source_sha256[8] != 0u8
                    || self.source_sha256[9] != 0u8
                    || self.source_sha256[10] != 0u8
                    || self.source_sha256[11] != 0u8
                    || self.source_sha256[12] != 0u8
                    || self.source_sha256[13] != 0u8
                    || self.source_sha256[14] != 0u8
                    || self.source_sha256[15] != 0u8
                    || self.source_sha256[16] != 0u8
                    || self.source_sha256[17] != 0u8
                    || self.source_sha256[18] != 0u8
                    || self.source_sha256[19] != 0u8
                    || self.source_sha256[20] != 0u8
                    || self.source_sha256[21] != 0u8
                    || self.source_sha256[22] != 0u8
                    || self.source_sha256[23] != 0u8
                    || self.source_sha256[24] != 0u8
                    || self.source_sha256[25] != 0u8
                    || self.source_sha256[26] != 0u8
                    || self.source_sha256[27] != 0u8
                    || self.source_sha256[28] != 0u8
                    || self.source_sha256[29] != 0u8
                    || self.source_sha256[30] != 0u8
                    || self.source_sha256[31] != 0u8);
                assert(self.region_len > 0u8);
                assert(self.sku_len > 0u16);
                assert(self.dimension_len > 0u16);
                assert(self.service_len == 16u8);
                assert(self.unit_len as int == match check {
                    CheckId::UnusedCustomMetrics => 7int,
                    CheckId::OrphanedPaidAlarms => 6int,
                });
                assert(currency_matches);
                assert(service_matches);
                assert(unit_matches);
                assert(effective_date_valid);
                assert(catalog_date_valid);
                assert(resolved_date_valid);
                assert(effective_before_resolved);
                assert(catalog_before_resolved);
                assert(match (check, self.alarm_kind) {
                    (CheckId::UnusedCustomMetrics, None)
                    | (CheckId::OrphanedPaidAlarms, Some(AlarmKind::StandardResolution))
                    | (CheckId::OrphanedPaidAlarms, Some(AlarmKind::HighResolution)) => true,
                    _ => false,
                });
                assert(self.check == check);
                assert(result);
            }
            assert(result ==> self.check == check);
            if result {
                assert(self.check == check);
                assert(self.region_len > 0u8);
                assert(self.sku_len > 0u16);
                assert(self.dimension_len > 0u16);
                assert(self.service_len == 16u8);
                assert(currency_matches);
                assert(service_matches);
                assert(unit_matches);
                assert(match (check, self.alarm_kind) {
                    (CheckId::UnusedCustomMetrics, None)
                    | (CheckId::OrphanedPaidAlarms, Some(AlarmKind::StandardResolution))
                    | (CheckId::OrphanedPaidAlarms, Some(AlarmKind::HighResolution)) => true,
                    _ => false,
                });
                assert(self.source_sha256[0] != 0u8
                    || self.source_sha256[1] != 0u8
                    || self.source_sha256[2] != 0u8
                    || self.source_sha256[3] != 0u8
                    || self.source_sha256[4] != 0u8
                    || self.source_sha256[5] != 0u8
                    || self.source_sha256[6] != 0u8
                    || self.source_sha256[7] != 0u8
                    || self.source_sha256[8] != 0u8
                    || self.source_sha256[9] != 0u8
                    || self.source_sha256[10] != 0u8
                    || self.source_sha256[11] != 0u8
                    || self.source_sha256[12] != 0u8
                    || self.source_sha256[13] != 0u8
                    || self.source_sha256[14] != 0u8
                    || self.source_sha256[15] != 0u8
                    || self.source_sha256[16] != 0u8
                    || self.source_sha256[17] != 0u8
                    || self.source_sha256[18] != 0u8
                    || self.source_sha256[19] != 0u8
                    || self.source_sha256[20] != 0u8
                    || self.source_sha256[21] != 0u8
                    || self.source_sha256[22] != 0u8
                    || self.source_sha256[23] != 0u8
                    || self.source_sha256[24] != 0u8
                    || self.source_sha256[25] != 0u8
                    || self.source_sha256[26] != 0u8
                    || self.source_sha256[27] != 0u8
                    || self.source_sha256[28] != 0u8
                    || self.source_sha256[29] != 0u8
                    || self.source_sha256[30] != 0u8
                    || self.source_sha256[31] != 0u8);
                assert(effective_date_valid);
                assert(catalog_date_valid);
                assert(resolved_date_valid);
                assert(effective_before_resolved);
                assert(catalog_before_resolved);
                assert(quote_valid_for(check, self));
            }
            assert(result ==> check_matches);
            assert(check_matches == match (check, self.check) {
                (CheckId::UnusedCustomMetrics, CheckId::UnusedCustomMetrics)
                | (CheckId::OrphanedPaidAlarms, CheckId::OrphanedPaidAlarms) => true,
                _ => false,
            });
            assert(result == quote_valid_for(check, self));
        }
        result
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == quote_matches_context_spec(check, self, region, Some(observed_on))))]
    pub(crate) fn matches_context(
        self,
        check: CheckId,
        region: &str,
        observed_on: (u16, u8, u8),
    ) -> bool {
        self.valid_for(check) && self.region_matches(region) && observed_on == self.resolved_on
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == quote_region_matches_spec(self, region)))]
    pub(crate) fn region_matches(self, region: &str) -> bool {
        let bytes = region.as_bytes();
        let region_len = usize::from(self.region_len);
        if region_len > self.region.len() {
            #[cfg(inventory_verus)]
            proof! {
                reveal(quote_region_matches_spec);
                assert(self.region_len > 32u8);
                assert(!quote_region_matches_spec(self, region));
            }
            return false;
        }
        if region_len != bytes.len() {
            #[cfg(inventory_verus)]
            proof! {
                reveal(quote_region_matches_spec);
                vstd::utf8::encode_utf8_valid_utf8(region@);
                assert(bytes@ =~= region.spec_bytes());
                assert(self.region_len as int != region.spec_bytes().len());
                assert(!quote_region_matches_spec(self, region));
            }
            return false;
        }
        #[cfg(inventory_verus)]
        proof! {
            vstd::utf8::encode_utf8_valid_utf8(region@);
            assert(bytes@ =~= region.spec_bytes());
        }
        let mut index = 0;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant index <= region_len,
            region_len == bytes.len(),
            region_len <= self.region.len(),
            bytes@ =~= region.spec_bytes(),
            self.region@.subrange(0, index as int) =~= bytes@.subrange(0, index as int),
            decreases region_len - index,
        ))]
        while index < region_len {
            let (Some(&stored_byte), Some(&region_byte)) =
                (self.region.get(index), bytes.get(index))
            else {
                return false;
            };
            if stored_byte != region_byte {
                #[cfg(inventory_verus)]
                proof! {
                    assert(0 <= index as int);
                    assert((index as int) < (region_len as int));
                    assert(self.region@[index as int] != bytes@[index as int]);
                    assert(bytes@ =~= region.spec_bytes());
                    assert(self.region@[index as int] != region.spec_bytes()[index as int]);
                    reveal(quote_region_matches_spec);
                    assert(!quote_region_matches_spec(self, region));
                }
                return false;
            }
            let Some(next_index) = index.checked_add(1) else {
                return false;
            };
            index = next_index;
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(quote_region_matches_spec);
            vstd::utf8::encode_utf8_valid_utf8(region@);
            assert(bytes@ =~= region.spec_bytes());
            assert(self.region@.subrange(0, region_len as int) =~= bytes@.subrange(0, region_len as int));
            assert(self.region@.subrange(0, region_len as int) =~= region.spec_bytes());
        }
        true
    }
}

pub(crate) fn observed_at_price_date(observed_at_ms: u64) -> Option<(u16, u8, u8)> {
    let days = observed_at_ms / 86_400_000;
    let shifted = days.checked_add(719_468)?;
    let era = shifted / 146_097;
    let day_of_era = shifted.checked_sub(era.checked_mul(146_097)?)?;
    let year_of_era = day_of_era
        .checked_sub(day_of_era / 1_460)?
        .checked_add(day_of_era / 36_524)?
        .checked_sub(day_of_era / 146_096)?
        / 365;
    let year = year_of_era.checked_add(era.checked_mul(400)?)?;
    let year_days = 365u64
        .checked_mul(year_of_era)?
        .checked_add(year_of_era / 4)?
        .checked_sub(year_of_era / 100)?;
    let day_of_year = day_of_era.checked_sub(year_days)?;
    let month_prime = day_of_year.checked_mul(5)?.checked_add(2)? / 153;
    let month_days = 153u64.checked_mul(month_prime)?.checked_add(2)? / 5;
    let day = day_of_year.checked_sub(month_days)?.checked_add(1)?;
    let month = if month_prime < 10 {
        month_prime.checked_add(3)?
    } else {
        month_prime.checked_sub(9)?
    };
    let year = year.checked_add(u64::from(month <= 2))?;
    Some((
        u16::try_from(year).ok()?,
        u8::try_from(month).ok()?,
        u8::try_from(day).ok()?,
    ))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchEvidence {
    pub resource_kind: ResourceKind,
    pub namespace_class: NamespaceClass,
    pub unused_metric_count: i128,
    pub datapoints: Option<i128>,
    pub dependency_references: Option<i128>,
    pub alarm_kind: Option<AlarmKind>,
    pub alarm_metric_present: Option<bool>,
    pub orphaned_alarm_count: Option<i128>,
    pub lookback_days: Option<i128>,
    pub rate_quote: Option<CloudWatchRateQuote>,
    pub rate_failure: Option<CloudWatchPriceFailure>,
    pub protection: Option<bool>,
    pub retention_days: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchPolicy {
    pub metrics_lookback_days: i128,
    pub alarms_lookback_days: i128,
    pub min_retention_days: i128,
    pub max_billable_units: i128,
    pub metrics_flag_threshold: i128,
    pub alarms_flag_threshold: i128,
}

#[cfg(not(inventory_verus))]
impl CloudWatchPolicy {
    pub const fn default_policy() -> Self {
        Self {
            metrics_lookback_days: 30,
            alarms_lookback_days: 14,
            min_retention_days: 15,
            max_billable_units: 100000,
            metrics_flag_threshold: 10_000,
            alarms_flag_threshold: 10_000,
        }
    }
}

#[cfg(inventory_verus)]
verus! {

pub closed spec fn quote_rate_spec(quote: CloudWatchRateQuote) -> i128 {
    quote.usd_micros_per_unit_month
}

pub closed spec fn quote_resolved_on_spec(quote: CloudWatchRateQuote) -> (u16, u8, u8) {
    quote.resolved_on
}

pub closed spec fn quote_alarm_kind_spec(quote: CloudWatchRateQuote) -> Option<AlarmKind> {
    quote.alarm_kind
}

pub open spec fn alarm_kinds_equal_spec(
    left: Option<AlarmKind>,
    right: Option<AlarmKind>,
) -> bool {
    match (left, right) {
        (None, None)
        | (Some(AlarmKind::StandardResolution), Some(AlarmKind::StandardResolution))
        | (Some(AlarmKind::HighResolution), Some(AlarmKind::HighResolution))
        | (Some(AlarmKind::Composite), Some(AlarmKind::Composite)) => true,
        _ => false,
    }
}

pub open spec fn policy_default() -> CloudWatchPolicy {
    CloudWatchPolicy {
        metrics_lookback_days: 30,
        alarms_lookback_days: 14,
        min_retention_days: 15,
        max_billable_units: 100000,
        metrics_flag_threshold: 10_000,
        alarms_flag_threshold: 10_000,
    }
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced { monthly_savings: cost }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

pub open spec fn count_valid_spec(count: i128, max: i128) -> bool {
    count >= 0 && count <= max
}

pub open spec fn lookback_valid_spec(observed: Option<i128>, required: i128) -> bool {
    match observed {
        Some(days) => days >= 0 && required > 0 && days >= required,
        None => false,
    }
}

pub open spec fn checked_mul_fits(left: i128, right: i128) -> bool {
    i128::MIN as int <= left as int * right as int
        && left as int * right as int <= i128::MAX as int
}

pub open spec fn checked_mul_spec(left: i128, right: i128) -> Option<i128> {
    if i128::MIN as int <= left as int * right as int <= i128::MAX as int {
        Some((left as int * right as int) as i128)
    } else {
        None
    }
}

pub open spec fn metric_cost_spec(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    match ev.lookback_days {
        None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(days) => {
            if days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if policy.metrics_lookback_days <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if days < policy.metrics_lookback_days {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else {
                match ev.rate_quote {
                    None => match ev.rate_failure {
                        Some(reason) => Classification::NotAssessed(NotAssessedReason::PriceUnavailable(reason)),
                        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                    },
                    Some(quote) if !quote_valid_for(CheckId::UnusedCustomMetrics, quote) => {
                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                    }
                    Some(quote) if !alarm_kinds_equal_spec(quote_alarm_kind_spec(quote), ev.alarm_kind) => {
                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                    }
                    Some(quote) if quote_rate_spec(quote) < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    }
                    Some(quote) => match checked_mul_spec(
                        ev.unused_metric_count,
                        quote_rate_spec(quote),
                    ) {
                        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(cost) => {
                            threshold_classification_spec(cost, policy.metrics_flag_threshold)
                        }
                    },
                }
            }
        }
    }
}

pub open spec fn metric_signal_spec(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    if !count_valid_spec(ev.unused_metric_count, policy.max_billable_units) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if ev.unused_metric_count == 0 {
        Classification::NotEligible
    } else {
        match ev.datapoints {
            None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(points) if points < 0 => {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            }
            Some(points) if points > 0 => Classification::NotEligible,
            Some(_) => match ev.dependency_references {
                None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                Some(refs) if refs < 0 => {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                }
                Some(refs) if refs > 0 => Classification::NotEligible,
                Some(_) => metric_cost_spec(ev, policy),
            },
        }
    }
}

pub open spec fn classify_metric_spec(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    if ev.resource_kind != ResourceKind::CustomMetric
        || ev.namespace_class != NamespaceClass::CustomNamespace
    {
        Classification::NotEligible
    } else {
        match ev.protection {
            None => Classification::NotAssessed(NotAssessedReason::MissingExclusion),
            Some(true) => Classification::Excluded(ExclusionReason::Protection),
            Some(false) => match ev.retention_days {
                None => Classification::NotAssessed(NotAssessedReason::MissingExclusion),
                Some(days) if days < 0 => {
                    Classification::NotAssessed(NotAssessedReason::InvalidExclusion)
                }
                Some(days) if days >= policy.min_retention_days => {
                    Classification::Excluded(ExclusionReason::Retention)
                }
                Some(_) => metric_signal_spec(ev, policy),
            },
        }
    }
}

pub open spec fn alarm_cost_spec(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    match ev.lookback_days {
        None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(days) => {
            if days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if policy.alarms_lookback_days <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if days < policy.alarms_lookback_days {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else {
                match (ev.orphaned_alarm_count, ev.rate_quote) {
                    (Some(_), None) => match ev.rate_failure {
                        Some(reason) => Classification::NotAssessed(NotAssessedReason::PriceUnavailable(reason)),
                        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                    },
                    (Some(_), Some(quote)) if !quote_valid_for(CheckId::OrphanedPaidAlarms, quote) => {
                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                    }
                    (Some(_), Some(quote)) if !alarm_kinds_equal_spec(quote_alarm_kind_spec(quote), ev.alarm_kind) => {
                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                    }
                    (Some(_), Some(quote)) if quote_rate_spec(quote) < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    }
                    (Some(count), Some(quote)) => match checked_mul_spec(
                        count,
                        quote_rate_spec(quote),
                    ) {
                        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(cost) => {
                            threshold_classification_spec(cost, policy.alarms_flag_threshold)
                        }
                    },
                    (None, _) => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
                }
            }
        }
    }
}

pub open spec fn alarm_signal_spec(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    match ev.alarm_kind {
        None => Classification::NotAssessed(NotAssessedReason::MissingAlarmKind),
        Some(AlarmKind::Composite) => Classification::NotEligible,
        Some(_) => match ev.alarm_metric_present {
            None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(true) => Classification::NotEligible,
            Some(false) => match ev.dependency_references {
                None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                Some(refs) if refs < 0 => {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                }
                Some(refs) if refs > 0 => Classification::NotEligible,
                Some(_) => match ev.orphaned_alarm_count {
                    None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
                    Some(count) if !count_valid_spec(count, policy.max_billable_units) => {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    }
                    Some(0) => Classification::NotEligible,
                    Some(_) => alarm_cost_spec(ev, policy),
                },
            },
        },
    }
}

pub open spec fn classify_alarm_spec(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    if ev.resource_kind != ResourceKind::Alarm {
        Classification::NotEligible
    } else {
        match ev.protection {
            None => Classification::NotAssessed(NotAssessedReason::MissingExclusion),
            Some(true) => Classification::Excluded(ExclusionReason::Protection),
            Some(false) => alarm_signal_spec(ev, policy),
        }
    }
}

pub open spec fn classify_core_spec(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
) -> Classification {
    match check {
        CheckId::UnusedCustomMetrics => classify_metric_spec(ev, policy),
        CheckId::OrphanedPaidAlarms => classify_alarm_spec(ev, policy),
    }
}

pub closed spec fn quote_region_matches_spec(quote: CloudWatchRateQuote, region: &str) -> bool {
    quote.region_len <= 32u8
        && quote.region_len as int == region.spec_bytes().len()
        && forall |i: int| 0 <= i < quote.region_len as int
            ==> quote.region@[i] == region.spec_bytes()[i]
}

pub closed spec fn quote_matches_context_spec(
    check: CheckId,
    quote: CloudWatchRateQuote,
    region: &str,
    observed_on: Option<(u16, u8, u8)>,
) -> bool {
    quote_valid_for(check, quote)
        && quote_region_matches_spec(quote, region)
        && observed_on == Some(quote.resolved_on)
}

pub proof fn quote_region_mismatch(check: CheckId, quote: CloudWatchRateQuote)
    requires quote_matches_context_spec(check, quote, "us-east-1", Some((2025, 1, 1)))
    ensures !quote_matches_context_spec(check, quote, "x", Some((2025, 1, 1)))
{
    reveal(quote_matches_context_spec);
    reveal(quote_region_matches_spec);
    reveal(quote_valid_for);
    reveal_strlit("us-east-1");
    reveal_strlit("x");
    vstd::string::is_ascii_spec_bytes("us-east-1");
    vstd::string::is_ascii_spec_bytes("x");
    assert(quote.region@[0] == "us-east-1".spec_bytes()[0]);
    assert("us-east-1".spec_bytes()[0] == b'u');
    assert("x".spec_bytes()[0] == b'x');
    assert(quote.region@[0] != "x".spec_bytes()[0]);
}

pub proof fn quote_date_mismatch(check: CheckId, quote: CloudWatchRateQuote)
    requires quote_matches_context_spec(check, quote, "us-east-1", Some((2025, 1, 1)))
    ensures !quote_matches_context_spec(check, quote, "us-east-1", Some((2025, 1, 2)))
{
    reveal(quote_matches_context_spec);
    assert(quote.resolved_on == (2025, 1, 1));
    assert(Some((2025, 1, 2)) != Some(quote.resolved_on));
}

pub proof fn quote_missing_date(check: CheckId, quote: CloudWatchRateQuote)
    requires quote_matches_context_spec(check, quote, "us-east-1", Some((2025u16, 1u8, 1u8)))
    ensures !quote_matches_context_spec(check, quote, "us-east-1", None)
{
    reveal(quote_matches_context_spec);
    assert(Some((2025u16, 1u8, 1u8)) != None);
}

pub open spec fn classify_spec(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
    region: &str,
    observed_on: Option<(u16, u8, u8)>,
) -> Classification {
    match classify_core_spec(check, ev, policy) {
        Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
            match ev.rate_quote {
                Some(quote) if quote_matches_context_spec(check, quote, region, observed_on) => {
                    classify_core_spec(check, ev, policy)
                }
                _ => Classification::NotAssessed(NotAssessedReason::MissingRate),
            }
        }
        result => result,
    }
}

pub open spec fn either_side(cost: i128, threshold: i128) -> bool {
    match threshold_classification_spec(cost, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == cost && cost > 0 && cost >= threshold
        }
        Classification::BelowThreshold { monthly_cost: c } => {
            c == cost && (cost <= 0 || cost < threshold)
        }
        _ => false,
    }
}

pub open spec fn price_date_at_or_before(left: (u16, u8, u8), right: (u16, u8, u8)) -> bool {
    left.0 < right.0
        || (left.0 == right.0
            && (left.1 < right.1 || (left.1 == right.1 && left.2 <= right.2)))
}

pub open spec fn valid_price_date(date: (u16, u8, u8)) -> bool {
    let max_day = match date.1 {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31int,
        4 | 6 | 9 | 11 => 30int,
        2 => if date.0 % 4u16 == 0u16
            && (date.0 % 100u16 != 0u16 || date.0 % 400u16 == 0u16)
        { 29int } else { 28int },
        _ => 0int,
    };
    date.0 >= 1970u16 && date.2 >= 1u8 && (date.2 as int) <= max_day
}

pub closed spec fn quote_valid_for(check: CheckId, quote: CloudWatchRateQuote) -> bool {
    (match (check, quote.check) {
        (CheckId::UnusedCustomMetrics, CheckId::UnusedCustomMetrics)
        | (CheckId::OrphanedPaidAlarms, CheckId::OrphanedPaidAlarms) => true,
        _ => false,
    })
        && quote.region_len <= 32u8
        && quote.sku_len <= 256u16
        && quote.dimension_len <= 256u16
        && quote.service_len <= 32u8
        && quote.unit_len <= 32u8
        && (quote.source_sha256[0] != 0u8
            || quote.source_sha256[1] != 0u8
            || quote.source_sha256[2] != 0u8
            || quote.source_sha256[3] != 0u8
            || quote.source_sha256[4] != 0u8
            || quote.source_sha256[5] != 0u8
            || quote.source_sha256[6] != 0u8
            || quote.source_sha256[7] != 0u8
            || quote.source_sha256[8] != 0u8
            || quote.source_sha256[9] != 0u8
            || quote.source_sha256[10] != 0u8
            || quote.source_sha256[11] != 0u8
            || quote.source_sha256[12] != 0u8
            || quote.source_sha256[13] != 0u8
            || quote.source_sha256[14] != 0u8
            || quote.source_sha256[15] != 0u8
            || quote.source_sha256[16] != 0u8
            || quote.source_sha256[17] != 0u8
            || quote.source_sha256[18] != 0u8
            || quote.source_sha256[19] != 0u8
            || quote.source_sha256[20] != 0u8
            || quote.source_sha256[21] != 0u8
            || quote.source_sha256[22] != 0u8
            || quote.source_sha256[23] != 0u8
            || quote.source_sha256[24] != 0u8
            || quote.source_sha256[25] != 0u8
            || quote.source_sha256[26] != 0u8
            || quote.source_sha256[27] != 0u8
            || quote.source_sha256[28] != 0u8
            || quote.source_sha256[29] != 0u8
            || quote.source_sha256[30] != 0u8
            || quote.source_sha256[31] != 0u8)
        && quote.region_len > 0u8
        && quote.region_len <= 32u8
        && quote.sku_len > 0u16
        && quote.sku_len <= 256u16
        && quote.dimension_len > 0u16
        && quote.dimension_len <= 256u16
        && quote.service_len == 16u8
        && quote.service_code@.subrange(0, quote.service_len as int) =~= b"AmazonCloudWatch"@
        && quote.unit_len as int == match check {
            CheckId::UnusedCustomMetrics => 7int,
            CheckId::OrphanedPaidAlarms => 6int,
        }
        && quote.unit@.subrange(0, quote.unit_len as int) =~= match check {
            CheckId::UnusedCustomMetrics => b"Metrics"@,
            CheckId::OrphanedPaidAlarms => b"Alarms"@,
        }
        && match (check, quote_alarm_kind_spec(quote)) {
            (CheckId::UnusedCustomMetrics, None)
            | (CheckId::OrphanedPaidAlarms, Some(AlarmKind::StandardResolution))
            | (CheckId::OrphanedPaidAlarms, Some(AlarmKind::HighResolution)) => true,
            _ => false,
        }
        && quote.currency@ =~= b"USD"@
        && valid_price_date(quote.effective_date)
        && valid_price_date(quote.catalog_date)
        && valid_price_date(quote.resolved_on)
        && price_date_at_or_before(quote.effective_date, quote.resolved_on)
        && price_date_at_or_before(quote.catalog_date, quote.resolved_on)
}

pub open spec fn priced_requires_proof(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
    region: &str,
    observed_on: Option<(u16, u8, u8)>,
) -> bool {
    match classify_spec(check, ev, policy, region, observed_on) {
        Classification::Priced { .. } => {
            opt_nonneg(ev.lookback_days)
                && opt_nonneg(ev.dependency_references)
                && ev.protection == Some(false)
                && match ev.rate_quote {
                    Some(quote) => quote_alarm_kind_spec(quote) == ev.alarm_kind
                        && quote_matches_context_spec(check, quote, region, observed_on),
                    None => false,
                }
        }
        _ => true,
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, policy, region, observed_on)))]
pub fn classify(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
    region: &str,
    observed_on: Option<(u16, u8, u8)>,
) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_spec);
        reveal(classify_core_spec);
        reveal(quote_matches_context_spec);
    }
    let classification = match check {
        CheckId::UnusedCustomMetrics => classify_metric(ev, policy),
        CheckId::OrphanedPaidAlarms => classify_alarm(ev, policy),
    };
    match classification {
        Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
            match (ev.rate_quote, observed_on) {
                (Some(quote), Some(date)) if quote.matches_context(check, region, date) => {
                    classification
                }
                _ => Classification::NotAssessed(NotAssessedReason::MissingRate),
            }
        }
        result => result,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_metric_spec(ev, policy)))]
fn classify_metric(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    if !matches!(ev.resource_kind, ResourceKind::CustomMetric)
        || !matches!(ev.namespace_class, NamespaceClass::CustomNamespace)
    {
        return Classification::NotEligible;
    }
    match ev.protection {
        None => Classification::NotAssessed(NotAssessedReason::MissingExclusion),
        Some(true) => Classification::Excluded(ExclusionReason::Protection),
        Some(false) => match ev.retention_days {
            None => Classification::NotAssessed(NotAssessedReason::MissingExclusion),
            Some(days) if days < 0 => {
                Classification::NotAssessed(NotAssessedReason::InvalidExclusion)
            }
            Some(days) if days >= policy.min_retention_days => {
                Classification::Excluded(ExclusionReason::Retention)
            }
            Some(_) => metric_signal(ev, policy),
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == metric_signal_spec(ev, policy)))]
fn metric_signal(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    if !flux_core::count_valid(ev.unused_metric_count, policy.max_billable_units) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if ev.unused_metric_count == 0 {
        return Classification::NotEligible;
    }
    match ev.datapoints {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(points) if points < 0 => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        Some(points) if points > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    match ev.dependency_references {
        None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        Some(refs) if refs < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(refs) if refs > 0 => Classification::NotEligible,
        Some(_) => metric_cost(ev, policy),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == metric_cost_spec(ev, policy)))]
fn metric_cost(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(metric_cost_spec);
        reveal(quote_valid_for);
        reveal(quote_alarm_kind_spec);
        reveal(quote_rate_spec);
        reveal(valid_price_date);
        reveal(price_date_at_or_before);
        reveal(checked_mul_spec);
    }
    match ev.lookback_days {
        None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(days) => {
            if days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if policy.metrics_lookback_days <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if days < policy.metrics_lookback_days {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else {
                match ev.rate_quote {
                    None => match ev.rate_failure {
                        Some(reason) => {
                            Classification::NotAssessed(NotAssessedReason::PriceUnavailable(reason))
                        }
                        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                    },
                    Some(quote) => {
                        let valid = quote.valid_for(CheckId::UnusedCustomMetrics);
                        #[cfg(inventory_verus)]
                        proof! {
                            reveal(metric_cost_spec);
                            assert(valid == quote_valid_for(CheckId::UnusedCustomMetrics, quote));
                        }
                        if !valid {
                            Classification::NotAssessed(NotAssessedReason::MissingRate)
                        } else {
                            let alarm_kind = quote.alarm_kind();
                            #[cfg(inventory_verus)]
                            proof! {
                                reveal(metric_cost_spec);
                                reveal(quote_alarm_kind_spec);
                                assert(alarm_kind == quote_alarm_kind_spec(quote));
                            }
                            let kind_matches = alarm_kinds_equal(alarm_kind, ev.alarm_kind);
                            if !kind_matches {
                                Classification::NotAssessed(NotAssessedReason::MissingRate)
                            } else {
                                let rate = quote.usd_micros_per_unit_month();
                                #[cfg(inventory_verus)]
                                proof! {
                                    reveal(metric_cost_spec);
                                    reveal(quote_rate_spec);
                                    assert(rate == quote_rate_spec(quote));
                                }
                                if rate < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                } else {
                                    let cost =
                                        flux_core::checked_mul_i128(ev.unused_metric_count, rate);
                                    #[cfg(inventory_verus)]
                                    proof! {
                                        reveal(metric_cost_spec);
                                        reveal(quote_valid_for);
                                        reveal(quote_alarm_kind_spec);
                                        reveal(quote_rate_spec);
                                        reveal(checked_mul_spec);
                                        reveal(checked_mul_fits);
                                        reveal(threshold_classification_spec);
                                    }
                                    match cost {
                                        None => {
                                            #[cfg(inventory_verus)]
                                            proof! {
                                                assert(!checked_mul_fits(ev.unused_metric_count, rate));
                                                assert(checked_mul_spec(ev.unused_metric_count, rate) == None);
                                            }
                                            Classification::NotAssessed(
                                                NotAssessedReason::ArithmeticOverflow,
                                            )
                                        }
                                        Some(cost) => {
                                            #[cfg(inventory_verus)]
                                            proof! {
                                                assert(checked_mul_fits(ev.unused_metric_count, rate));
                                                assert(checked_mul_spec(ev.unused_metric_count, rate) == Some(cost));
                                            }
                                            threshold_classification(
                                                cost,
                                                policy.metrics_flag_threshold,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_alarm_spec(ev, policy)))]
fn classify_alarm(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(alarm_cost_spec);
    }
    if !matches!(ev.resource_kind, ResourceKind::Alarm) {
        return Classification::NotEligible;
    }
    match ev.protection {
        None => Classification::NotAssessed(NotAssessedReason::MissingExclusion),
        Some(true) => Classification::Excluded(ExclusionReason::Protection),
        Some(false) => alarm_signal(ev, policy),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == alarm_signal_spec(ev, policy)))]
fn alarm_signal(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    match ev.alarm_kind {
        None => return Classification::NotAssessed(NotAssessedReason::MissingAlarmKind),
        Some(AlarmKind::Composite) => return Classification::NotEligible,
        Some(_) => {}
    }
    match ev.alarm_metric_present {
        None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(true) => Classification::NotEligible,
        Some(false) => match ev.dependency_references {
            None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
            Some(refs) if refs < 0 => {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            }
            Some(refs) if refs > 0 => Classification::NotEligible,
            Some(_) => match ev.orphaned_alarm_count {
                None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
                Some(count) if !flux_core::count_valid(count, policy.max_billable_units) => {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                }
                Some(0) => Classification::NotEligible,
                Some(_) => alarm_cost(ev, policy),
            },
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == alarm_cost_spec(ev, policy)))]
fn alarm_cost(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(alarm_cost_spec);
        reveal(quote_valid_for);
        reveal(quote_alarm_kind_spec);
        reveal(quote_rate_spec);
        reveal(valid_price_date);
        reveal(price_date_at_or_before);
        reveal(checked_mul_spec);
    }
    match ev.lookback_days {
        None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(days) => {
            if days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if policy.alarms_lookback_days <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if days < policy.alarms_lookback_days {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else {
                match (ev.orphaned_alarm_count, ev.rate_quote) {
                    (Some(_), None) => match ev.rate_failure {
                        Some(reason) => {
                            Classification::NotAssessed(NotAssessedReason::PriceUnavailable(reason))
                        }
                        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                    },
                    (Some(count), Some(quote)) => {
                        let valid = quote.valid_for(CheckId::OrphanedPaidAlarms);
                        #[cfg(inventory_verus)]
                        proof! {
                            reveal(alarm_cost_spec);
                            assert(valid == quote_valid_for(CheckId::OrphanedPaidAlarms, quote));
                        }
                        if !valid {
                            Classification::NotAssessed(NotAssessedReason::MissingRate)
                        } else {
                            let alarm_kind = quote.alarm_kind();
                            #[cfg(inventory_verus)]
                            proof! {
                                reveal(alarm_cost_spec);
                                reveal(quote_alarm_kind_spec);
                                assert(alarm_kind == quote_alarm_kind_spec(quote));
                            }
                            let kind_matches = alarm_kinds_equal(alarm_kind, ev.alarm_kind);
                            if !kind_matches {
                                Classification::NotAssessed(NotAssessedReason::MissingRate)
                            } else {
                                let rate = quote.usd_micros_per_unit_month();
                                #[cfg(inventory_verus)]
                                proof! {
                                    reveal(alarm_cost_spec);
                                    reveal(quote_rate_spec);
                                    assert(rate == quote_rate_spec(quote));
                                }
                                if rate < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                } else {
                                    let cost = flux_core::checked_mul_i128(count, rate);
                                    #[cfg(inventory_verus)]
                                    proof! {
                                        reveal(alarm_cost_spec);
                                        reveal(quote_valid_for);
                                        reveal(quote_alarm_kind_spec);
                                        reveal(quote_rate_spec);
                                        reveal(checked_mul_spec);
                                        reveal(checked_mul_fits);
                                        reveal(threshold_classification_spec);
                                    }
                                    match cost {
                                        None => {
                                            #[cfg(inventory_verus)]
                                            proof! {
                                                assert(!checked_mul_fits(count, rate));
                                                assert(checked_mul_spec(count, rate) == None);
                                            }
                                            Classification::NotAssessed(
                                                NotAssessedReason::ArithmeticOverflow,
                                            )
                                        }
                                        Some(cost) => {
                                            #[cfg(inventory_verus)]
                                            proof! {
                                                assert(checked_mul_fits(count, rate));
                                                assert(checked_mul_spec(count, rate) == Some(cost));
                                            }
                                            threshold_classification(
                                                cost,
                                                policy.alarms_flag_threshold,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                    (None, _) => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
                }
            }
        }
    }
}

#[cfg(all(not(inventory_verus), test))]
#[path = "wcloudwatch03/classify_tests.rs"]
mod classify_tests;
