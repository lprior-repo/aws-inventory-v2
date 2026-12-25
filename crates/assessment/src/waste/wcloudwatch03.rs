#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
//! wcloudwatch03 — CloudWatch waste checks: unused custom metrics and orphaned
//! paid alarms.
//!
//! Pure, deterministic, table-driven; no I/O. Each check joins a resolved
//! regional catalog quote in USD micros per unit-month to a proven billable
//! quantity; the priced component is `quantity × quote` and nothing else.
//! Missing required evidence yields [`Classification::NotAssessed`], never a
//! zero, a negative, or a savings claim; a hygiene flag alone never produces a
//! billing claim.
//!
//! Each check ID is isolated: a custom metric only matches the unused-metric
//! check and an alarm only matches the orphaned-alarm check, so only that ID's
//! evidence and priced component are emitted. Protection, retention at or above
//! the policy floor, live dependencies, observed datapoints, a present backing
//! metric and the free composite-alarm tier all block cleanup guidance instead
//! of becoming savings. `pub mod pack` is the consuming boundary; `pub mod
//! intake` is the evidence-to-savings adapter binding these checks to the
//! canonical finding ledger and the savings CSV projection.

/// Consumer intake adapter. Cargo-only: the standalone Verus proof crate
/// compiles this module tree without the `inventory_core`/`crate::` paths the
/// adapter needs, so it is excluded there like the other sibling submodules.
#[cfg(not(inventory_verus))]
pub mod intake;
#[cfg(not(inventory_verus))]
#[path = "wcloudwatch03/pack.rs"]
pub mod pack;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wcloudwatch03/flux_core.rs"]
mod flux_core;
pub use flux_core::{
    Classification, CloudWatchPriceFailure, ExclusionReason, NotAssessedReason,
    threshold_classification,
};

// =====================================================================
// Shared definitions and the verified pure core.
// =====================================================================

/// Stable check IDs — one per CloudWatch hygiene signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Custom-namespace metric with no proven datapoints in the window and no
    /// referencing dashboards, alarms or subscribers.
    UnusedCustomMetrics,
    /// Billable alarm with no backing metric activity and no referencing
    /// dependency in scope.
    OrphanedPaidAlarms,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnusedCustomMetrics => "wcloudwatch03.unused_custom_metrics",
            CheckId::OrphanedPaidAlarms => "wcloudwatch03.orphaned_paid_alarms",
        }
    }

    /// The policy lookback window this check's signal is judged over.
    pub const fn lookback_days(&self, policy: &CloudWatchPolicy) -> i128 {
        match self {
            CheckId::UnusedCustomMetrics => policy.metrics_lookback_days,
            CheckId::OrphanedPaidAlarms => policy.alarms_lookback_days,
        }
    }

    /// The cost gate this check's priced result must meet.
    pub const fn flag_threshold(&self, policy: &CloudWatchPolicy) -> i128 {
        match self {
            CheckId::UnusedCustomMetrics => policy.metrics_flag_threshold,
            CheckId::OrphanedPaidAlarms => policy.alarms_flag_threshold,
        }
    }

    /// Remediation guidance this check emits for a priced result.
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

/// Resource kinds this slice distinguishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum ResourceKind {
    CustomMetric,
    Alarm,
}

/// Whether the metric's namespace is customer-defined or AWS-defined; AWS
/// namespaces are service-managed and never subject to the unused-custom check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NamespaceClass {
    CustomNamespace,
    AwsNamespace,
}

/// Alarm tier; the composite tier is free and never a paid orphan.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlarmKind {
    StandardResolution,
    HighResolution,
    Composite,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchRateQuote {
    pub check: CheckId,
    pub region: [u8; 32],
    pub region_len: u8,
    pub usd_micros_per_unit_month: i128,
    pub effective_date: (u16, u8, u8),
    pub catalog_date: (u16, u8, u8),
    pub resolved_on: (u16, u8, u8),
    pub source_sha256: [u8; 32],
    pub sku: [u8; 256],
    pub sku_len: u16,
    pub dimension_code: [u8; 256],
    pub dimension_len: u16,
    pub service_code: [u8; 32],
    pub service_len: u8,
    pub unit: [u8; 32],
    pub unit_len: u8,
    pub currency: [u8; 3],
}

#[cfg(not(inventory_verus))]
impl CloudWatchRateQuote {
    /// Resolve a USD CloudWatch catalog quote for this check at its requested instant.
    pub fn resolve(
        check: CheckId,
        index: &crate::prices::p02::PriceIndex,
        query: crate::prices::quote::ItemRateQuery<'_>,
    ) -> Result<Self, CloudWatchPriceFailure> {
        Self::resolve_at(check, index, query, query.at.date())
    }

    /// Resolve a catalog quote at an explicit reporting date; historical quotes
    /// remain bound to the report date and source publication date.
    pub fn resolve_at(
        check: CheckId,
        index: &crate::prices::p02::PriceIndex,
        query: crate::prices::quote::ItemRateQuery<'_>,
        evaluated_on: crate::prices::p01::PriceDate,
    ) -> Result<Self, CloudWatchPriceFailure> {
        if query.currency != crate::prices::p01::Currency::USD {
            return Err(CloudWatchPriceFailure::UnsupportedCurrency);
        }
        if query.service_code != "AmazonCloudWatch" || query.term_type != "OnDemand" {
            return Err(CloudWatchPriceFailure::ServiceMismatch);
        }
        if query.at.date() != evaluated_on {
            return Err(CloudWatchPriceFailure::EffectiveDateAbsent);
        }
        let resolved = crate::prices::quote::resolve_item_rate(index, query).map_err(|error| {
            use crate::prices::quote::{ItemRateError, UnpricedReason};
            match error {
                ItemRateError::RegionAbsent => CloudWatchPriceFailure::RegionAbsent,
                ItemRateError::PartitionMismatch => CloudWatchPriceFailure::ServiceMismatch,
                ItemRateError::TooManyCandidates => CloudWatchPriceFailure::Ambiguous,
                ItemRateError::UnitMismatch => CloudWatchPriceFailure::UnsupportedRate,
                ItemRateError::Unpriced(reason) => match reason {
                    UnpricedReason::SkuAbsent => CloudWatchPriceFailure::NoCandidate,
                    UnpricedReason::UnknownDimension | UnpricedReason::UnmatchedDimensions => {
                        CloudWatchPriceFailure::UnknownDimension
                    }
                    UnpricedReason::TermAbsent => CloudWatchPriceFailure::TermAbsent,
                    UnpricedReason::CurrencyAbsent => CloudWatchPriceFailure::CurrencyAbsent,
                    UnpricedReason::EffectiveDateAbsent => {
                        CloudWatchPriceFailure::EffectiveDateAbsent
                    }
                    UnpricedReason::TierAbsent => CloudWatchPriceFailure::TierAbsent,
                    UnpricedReason::AmbiguousSku
                    | UnpricedReason::AmbiguousDimension
                    | UnpricedReason::AmbiguousRate => CloudWatchPriceFailure::Ambiguous,
                    UnpricedReason::NoMatchingRate => CloudWatchPriceFailure::UnsupportedRate,
                },
            }
        })?;
        Self::from_resolved(check, resolved, query.service_code, evaluated_on)
            .ok_or(CloudWatchPriceFailure::UnsupportedRate)
    }

    fn from_resolved(
        check: CheckId,
        resolved: crate::prices::quote::ResolvedItemRate<'_, '_>,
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == date_leq(a, b)))]
fn date_leq_exec(a: (u16, u8, u8), b: (u16, u8, u8)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && (a.1 < b.1 || (a.1 == b.1 && a.2 <= b.2)))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(r => ensures r == (match a {
    CheckId::UnusedCustomMetrics => 0int,
    CheckId::OrphanedPaidAlarms => 1int,
} == match b {
    CheckId::UnusedCustomMetrics => 0int,
    CheckId::OrphanedPaidAlarms => 1int,
})))]
fn same_check(a: CheckId, b: CheckId) -> bool {
    match a {
        CheckId::UnusedCustomMetrics => match b {
            CheckId::UnusedCustomMetrics => true,
            CheckId::OrphanedPaidAlarms => false,
        },
        CheckId::OrphanedPaidAlarms => match b {
            CheckId::UnusedCustomMetrics => false,
            CheckId::OrphanedPaidAlarms => true,
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(r => ensures r == (lit@.len() <= actual@.len() && actual@.subrange(0, lit@.len() as int) == lit@)))]
#[expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "the loop guard and initial length check prove both indices in bounds"
)]
fn bytes_prefix_eq(actual: &[u8], lit: &[u8]) -> bool {
    if lit.len() > actual.len() {
        return false;
    }
    let mut index: usize = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= lit.len(),
            lit.len() <= actual.len(),
            forall|k: int| 0 <= k < index ==> actual@[k] == lit@[k],
        decreases lit.len() - index,
    ))]
    while index < lit.len() {
        if actual[index] != lit[index] {
            return false;
        }
        index += 1;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(actual@.subrange(0, lit@.len() as int) =~= lit@);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(r => ensures r == (forall|k: int| 0 <= k < 32 ==> bytes@[k] == 0u8)))]
#[expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "the loop guard keeps the index below 32 and the increment cannot exceed it"
)]
fn sha256_all_zero(bytes: &[u8; 32]) -> bool {
    let mut all_zero = true;
    let mut index: usize = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= 32,
            all_zero == (forall|k: int| 0 <= k < index as int ==> bytes@[k] == 0u8),
        decreases 32 - index,
    ))]
    while index < 32 {
        all_zero = all_zero && bytes[index] == 0;
        index += 1;
    }
    all_zero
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

impl CloudWatchRateQuote {
    #[cfg(test)]
    pub(crate) fn test_fixture(check: CheckId, region: &str, rate: i128) -> Self {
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

    #[cfg(test)]
    pub(crate) fn resolve_for_test(mut self, observed_at_ms: u64) -> Self {
        let date = observed_at_price_date(observed_at_ms);
        if let Some(date) = date {
            self.resolved_on = date;
            self.catalog_date = date;
            self.effective_date = date;
        }
        self
    }

    pub const fn check(self) -> CheckId {
        self.check
    }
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
    /// SHA-256 identity of the price source from which this quote was resolved.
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
    pub const fn currency_code(self) -> [u8; 3] {
        self.currency
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == quote_valid_for(check, self)))]
    pub(crate) fn valid_for(self, check: CheckId) -> bool {
        if usize::from(self.region_len) > self.region.len()
            || usize::from(self.sku_len) > self.sku.len()
            || usize::from(self.dimension_len) > self.dimension_code.len()
            || usize::from(self.service_len) > self.service_code.len()
            || usize::from(self.unit_len) > self.unit.len()
        {
            return false;
        }
        let unit_matches = match check {
            CheckId::UnusedCustomMetrics => bytes_prefix_eq(&self.unit, b"Metrics"),
            CheckId::OrphanedPaidAlarms => bytes_prefix_eq(&self.unit, b"Alarms"),
        };
        let expected_unit_len: u8 = match check {
            CheckId::UnusedCustomMetrics => 7,
            CheckId::OrphanedPaidAlarms => 6,
        };
        if !same_check(self.check, check) {
            return false;
        }
        if sha256_all_zero(&self.source_sha256)
            || self.region_len == 0
            || self.region_len > 32
            || self.sku_len == 0
            || self.sku_len > 256
            || self.dimension_len == 0
            || self.dimension_len > 256
            || self.service_len != 16
            || !bytes_prefix_eq(&self.service_code, b"AmazonCloudWatch")
            || self.unit_len != expected_unit_len
            || !unit_matches
            || !bytes_prefix_eq(&self.currency, b"USD")
        {
            return false;
        }
        if !valid_price_date_exec(self.effective_date) {
            return false;
        }
        if !valid_price_date_exec(self.catalog_date) {
            return false;
        }
        if !valid_price_date_exec(self.resolved_on) {
            return false;
        }
        if !date_leq_exec(self.effective_date, self.resolved_on) {
            return false;
        }
        if !date_leq_exec(self.catalog_date, self.resolved_on) {
            return false;
        }
        true
    }

    pub(crate) fn matches_observation(
        self,
        check: CheckId,
        region: &str,
        observed_at_ms: u64,
    ) -> bool {
        self.valid_for(check)
            && self.region_matches(region)
            && observed_at_price_date(observed_at_ms) == Some(self.resolved_on)
    }

    pub(crate) fn region_matches(self, region: &str) -> bool {
        let bytes = region.as_bytes();
        usize::from(self.region_len) == bytes.len()
            && bytes.len() <= self.region.len()
            && self
                .region
                .iter()
                .zip(bytes)
                .all(|(stored, source)| stored == source)
    }
}

pub(crate) fn observed_at_price_date(observed_at_ms: u64) -> Option<(u16, u8, u8)> {
    let days = observed_at_ms / 86_400_000;
    let shifted = days.checked_add(719_468)?;
    let era = shifted / 146_097;
    let era_days = era.checked_mul(146_097)?;
    let day_of_era = shifted.checked_sub(era_days)?;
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
    let month_prime = 5u64.checked_mul(day_of_year)?.checked_add(2)? / 153;
    let day_offset = 153u64.checked_mul(month_prime)?.checked_add(2)? / 5;
    let day = day_of_year.checked_sub(day_offset)?.checked_add(1)?;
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

/// Proven per-resource evidence. Absent means unknown, never zero. Protection
/// is `Some(_)` exactly when its status was actually observed.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchEvidence {
    pub resource_kind: ResourceKind,
    pub namespace_class: NamespaceClass,
    /// Custom metrics proven unobserved over the window.
    pub unused_metric_count: i128,
    /// Proven datapoints in the window; `None` when the interval was not
    /// observed.
    pub datapoints: Option<i128>,
    /// CloudWatch API reads, alarm references and dashboard queries observed over
    /// the configured lookback. Both must be complete before treating no datapoints
    /// as proof of disuse.
    pub metric_reads: Option<i128>,
    pub dashboard_references: Option<i128>,
    /// Proven CloudWatch metric reads or queries in the lookback window.
    /// `None` means query history is incomplete.
    pub metric_queries: Option<i128>,
    /// Proven references from dashboards, alarms or subscribers in scope;
    /// `None` when the dependency scope was not walked.
    pub dependency_references: Option<i128>,
    pub alarm_kind: Option<AlarmKind>,
    /// Whether the alarm's backing metric had proven activity.
    pub alarm_metric_present: Option<bool>,
    /// Whether the alarm target resource exists in the complete inventory scope.
    pub alarm_target_exists: Option<bool>,
    /// Whether required notification behavior depends on this alarm.
    pub required_notification: Option<bool>,
    /// Alarms proven orphaned and billable.
    pub orphaned_alarm_count: Option<i128>,
    /// Length of the observation window the datapoint signal covers.
    pub lookback_days: Option<i128>,
    /// Resolved USD-micros monthly unit quote; raw caller-supplied rates are
    /// not pricing authority.
    pub rate_quote: Option<CloudWatchRateQuote>,
    /// Concrete reason the catalog lookup failed, when one was attempted.
    pub rate_failure: Option<CloudWatchPriceFailure>,
    /// Protection status; `None` when not observed.
    pub protection: Option<bool>,
    /// Retention or recovery-window days; `None` when not observed (alarms
    /// have none).
    pub retention_days: Option<i128>,
}

/// Policy knobs: per-check lookbacks and cost gates, the retention floor that
/// still requires the data, and the quantity cap that keeps pricing bounded.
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
    /// Conservative starting policy: 90-day metric and 14-day alarm lookbacks,
    /// a 15-day retention floor, a 100 000-unit cap, and 1-cent gates in USD micros.
    pub const fn default_policy() -> Self {
        Self {
            metrics_lookback_days: 90,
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
pub open spec fn observed_at_price_date_spec(
    resolved: (u16, u8, u8),
    observed_at_ms: u64,
) -> bool {
    let days = (observed_at_ms / 86_400_000) as int;
    let shifted = days + 719468;
    let era = shifted / 146097;
    let day_of_era = shifted - era * 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 { month_prime + 3 } else { month_prime - 9 };
    let year = year + if month <= 2 { 1int } else { 0int };
    resolved.0 as int == year
        && resolved.1 as int == month
        && resolved.2 as int == day
}

/// Mirrors cargo `CloudWatchPolicy::default_policy`.
pub open spec fn policy_default() -> CloudWatchPolicy {
    CloudWatchPolicy {
        metrics_lookback_days: 90,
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

/// Mathematical checked multiplication, including the production overflow path.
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
                    Some(quote) if quote.usd_micros_per_unit_month < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    }
                    Some(quote) => match checked_mul_spec(
                        ev.unused_metric_count,
                        quote.usd_micros_per_unit_month,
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
            Some(_) => match ev.metric_reads {
                None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                Some(reads) if reads < 0 => {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                }
                Some(reads) if reads > 0 => Classification::NotEligible,
                Some(_) => match ev.dashboard_references {
                    None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                    Some(dashboards) if dashboards < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    }
                    Some(dashboards) if dashboards > 0 => Classification::NotEligible,
                    Some(_) => match ev.metric_queries {
                        None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                        Some(queries) if queries < 0 => {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        }
                        Some(queries) if queries > 0 => Classification::NotEligible,
                        Some(_) => match ev.dependency_references {
                            None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                            Some(refs) if refs < 0 => {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            }
                            Some(refs) if refs > 0 => Classification::NotEligible,
                            Some(_) => metric_cost_spec(ev, policy),
                        },
                    },
                },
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
                    (Some(_), Some(quote)) if quote.usd_micros_per_unit_month < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    }
                    (Some(count), Some(quote)) => match checked_mul_spec(
                        count,
                        quote.usd_micros_per_unit_month,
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
        Some(_) => match ev.alarm_target_exists {
            None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(true) => Classification::NotEligible,
            Some(false) => match ev.required_notification {
                None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                Some(true) => Classification::NotEligible,
                Some(false) => match ev.alarm_metric_present {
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

pub open spec fn classify_spec(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
) -> Classification {
    match check {
        CheckId::UnusedCustomMetrics => classify_metric_spec(ev, policy),
        CheckId::OrphanedPaidAlarms => classify_alarm_spec(ev, policy),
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

pub open spec fn date_leq(left: (u16, u8, u8), right: (u16, u8, u8)) -> bool {
    left.0 < right.0 || (left.0 == right.0 &&
        (left.1 < right.1 || (left.1 == right.1 && left.2 <= right.2)))
}

pub open spec fn valid_price_date(date: (u16, u8, u8)) -> bool {
    let max_day: int = match date.1 {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31int,
        4 | 6 | 9 | 11 => 30int,
        2 => if date.0 % 4 == 0 && (date.0 % 100 != 0 || date.0 % 400 == 0) { 29int } else { 28int },
        _ => 0int,
    };
    date.0 >= 1970 && date.2 >= 1 && (date.2 as int) <= max_day
}

pub open spec fn quote_valid_for(check: CheckId, quote: CloudWatchRateQuote) -> bool {
    (match quote.check {
        CheckId::UnusedCustomMetrics => 0int,
        CheckId::OrphanedPaidAlarms => 1int,
    }) == (match check {
        CheckId::UnusedCustomMetrics => 0int,
        CheckId::OrphanedPaidAlarms => 1int,
    })
        && !(forall|k: int| 0 <= k < 32 ==> quote.source_sha256@[k] == 0u8)
        && quote.region_len > 0
        && quote.region_len <= 32
        && quote.sku_len > 0
        && quote.sku_len <= 256
        && quote.dimension_len > 0
        && quote.dimension_len <= 256
        && quote.service_len == 16
        && quote.service_code@.subrange(0, quote.service_len as int) == b"AmazonCloudWatch"@
        && quote.unit_len == match check {
            CheckId::UnusedCustomMetrics => 7int,
            CheckId::OrphanedPaidAlarms => 6int,
        }
        && quote.unit@.subrange(0, quote.unit_len as int) == match check {
            CheckId::UnusedCustomMetrics => b"Metrics"@,
            CheckId::OrphanedPaidAlarms => b"Alarms"@,
        }
        && quote.currency@.subrange(0, 3) == b"USD"@
        && valid_price_date(quote.effective_date)
        && valid_price_date(quote.catalog_date)
        && valid_price_date(quote.resolved_on)
        &&  date_leq(quote.effective_date, quote.resolved_on)
        &&  date_leq(quote.catalog_date, quote.resolved_on)
}

pub open spec fn priced_requires_proof(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
) -> bool {
    match classify_spec(check, ev, policy) {
        Classification::Priced { .. } => {
            opt_nonneg(ev.lookback_days)
                && opt_nonneg(ev.dependency_references)
                && ev.protection == Some(false)
                && match ev.rate_quote {
                    Some(quote) => quote_valid_for(check, quote),
                    None => false,
                }
        }
        _ => true,
    }
}

} // verus!

/// Classify one resource against one check. Kind/namespace gates first, then
/// the exclusion gate, then the per-check signal path.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, policy)))]
pub fn classify(
    check: CheckId,
    ev: CloudWatchEvidence,
    policy: CloudWatchPolicy,
) -> Classification {
    match check {
        CheckId::UnusedCustomMetrics => classify_metric(ev, policy),
        CheckId::OrphanedPaidAlarms => classify_alarm(ev, policy),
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

/// Metric-only gates after the exclusion gate: quantity, signal, observation,
/// dependency scope, then cost.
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
    match ev.metric_reads {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(reads) if reads < 0 => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        Some(reads) if reads > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    match ev.dashboard_references {
        None => return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        Some(dashboards) if dashboards < 0 => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        Some(dashboards) if dashboards > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    match ev.metric_queries {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(queries) if queries < 0 => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        Some(queries) if queries > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    match ev.dependency_references {
        None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        Some(refs) if refs < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(refs) if refs > 0 => Classification::NotEligible,
        Some(_) => metric_cost(ev, policy),
    }
}

/// Metric lookback and rate gates; the priced component is
/// unused metrics × rate only.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == metric_cost_spec(ev, policy)))]
fn metric_cost(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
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
                    Some(quote) if !quote.valid_for(CheckId::UnusedCustomMetrics) => {
                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                    }
                    Some(quote) if quote.usd_micros_per_unit_month < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    }
                    Some(quote) => match flux_core::checked_mul_i128(
                        ev.unused_metric_count,
                        quote.usd_micros_per_unit_month,
                    ) {
                        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                        Some(cost) => threshold_classification(cost, policy.metrics_flag_threshold),
                    },
                }
            }
        }
    }
}

/// Alarm-only gates after the exclusion gate: tier, backing-metric activity,
/// dependency scope, orphaned count, then cost.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_alarm_spec(ev, policy)))]
fn classify_alarm(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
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
    match ev.alarm_target_exists {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(true) => return Classification::NotEligible,
        Some(false) => {}
    }
    match ev.required_notification {
        None => return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        Some(true) => return Classification::NotEligible,
        Some(false) => {}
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

/// Alarm lookback and rate gates; the priced component is
/// orphaned billable alarms × rate only.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == alarm_cost_spec(ev, policy)))]
fn alarm_cost(ev: CloudWatchEvidence, policy: CloudWatchPolicy) -> Classification {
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
                    (Some(_), Some(quote)) if !quote.valid_for(CheckId::OrphanedPaidAlarms) => {
                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                    }
                    (Some(_), Some(quote)) if quote.usd_micros_per_unit_month < 0 => {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    }
                    (Some(count), Some(quote)) => {
                        match flux_core::checked_mul_i128(count, quote.usd_micros_per_unit_month) {
                            None => {
                                Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                            }
                            Some(cost) => {
                                threshold_classification(cost, policy.alarms_flag_threshold)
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
