//! wcloudwatch01 — CloudWatch Logs waste checks: infinite log retention and
//! stale billed log storage.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: the resolved per-GiB monthly storage rate comes from an exact
//! CloudWatch price quote, and proven billed storage is supplied as evidence. Missing required evidence yields
//! [`Classification::NotAssessed`], never a zero, a negative, or a savings
//! claim. A hygiene flag alone (indefinite retention with no proven billed
//! bytes or resolved rate) never produces a billing claim — the priced
//! component is the computed monthly storage cost itself.
//!
//! | ID | Eligible kind | AWS source / units | Evidenced signal | Threshold / lookback | Exclusions | Remediation | Priced component |
//! |---|---|---|---|---|---|---|---|
//! | `wcloudwatch01.infinite_log_retention` | evidenced CloudWatch Logs log group | `logs:DescribeLogGroups` `retentionInDays` absent; GiB-month | indefinite retention (no `retentionInDays`) plus proven billed storage | cost >= retention flag threshold (default 100 whole currency units/GiB-month); recommended retention 365 days | log streams, finite retention, negative quantities, invalid policy, unresolved or negative rate | set explicit retention (`recommended_retention_days`) | `storage_gib * storage_per_gib_month` |
//! | `wcloudwatch01.stale_billed_storage` | evidenced CloudWatch Logs log group still billed for storage | `logs:DescribeLogGroups` `lastIngestionTime`; GiB-month | billed storage plus last ingestion strictly older than the lookback | ingestion > `stale_after_days` (default 90) and cost >= stale flag threshold (default 100 whole currency units/GiB-month) | log streams, groups at or inside the lookback (active), missing observation interval, negative quantities, invalid policy, unresolved or negative rate | delete the stale group after capture | `storage_gib * storage_per_gib_month` |
//!
//! Each check ID is isolated: a log group only ever matches the check whose
//! signal it actually exhibits, and only its own evidence and priced component
//! are emitted. Retention is indefinite exactly when AWS reports no
//! `retentionInDays`; staleness is strictly older than the configured lookback.
//!
//! The consumer boundary [`assess_log_groups`] deduplicates repeated identical
//! evidence per `(subject, ID)`, fails closed on conflicting evidence for a
//! subject, and emits one item per subject and stable ID. A retention or
//! protection lock on a subject still prices its waste but suppresses the
//! cleanup guidance. Unknown or partial evidence is not a negative, a zero, or
//! proof of completion: it is [`Classification::NotAssessed`].
//!
//! Periods bind evidence to prices. Both the per-GiB rate and the observation
//! carry the period they were proven for; pricing joins only on an exact
//! match, so an observation from one period is never priced at another
//! period's rate — a stale cross-binding yields
//! [`NotAssessedReason::StaleRatePeriod`], never a savings claim.
//! [`project_savings`] then projects priced findings into savings items for a
//! single projection period: each item carries its subject, stable ID,
//! evidence period and either the priced component or an explicit unpriced
//! reason (including [`SavingsOutcome::OutOfProjectionPeriod`]). Only priced
//! outcomes carry a savings amount.

#[cfg(not(inventory_verus))]
#[path = "wcloudwatch01/flux_core.rs"]
mod flux_core;
#[cfg(not(inventory_verus))]
use crate::prices::p01::{Currency, Unit, UsageQuantity};
#[cfg(not(inventory_verus))]
use crate::prices::p02::PriceIndex;
#[cfg(not(inventory_verus))]
use crate::prices::quote::{ItemRateQuery, price_item_quantity};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::Region;
#[cfg(not(inventory_verus))]
use inventory_fleet_core::Partition;

#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions. The production classifier shares this core with
// Cargo builds, and the proof harness imports this module directly.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    InfiniteLogRetention,
    StaleBilledStorage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    LogGroup,
    LogStream,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogGroupEvidence {
    pub resource_kind: ResourceKind,
    pub retention_in_days: Option<i128>,
    pub last_ingestion_days_ago: Option<i128>,
    pub storage_gib: i128,
    /// Observation period this evidence was proven in. Pricing joins only
    /// when it equals the rate's proven period.
    pub observed_period: u64,
    pub retention_locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchPolicy {
    pub retention_flag_threshold: i128,
    pub stale_flag_threshold: i128,
    pub recommended_retention_days: i128,
    pub stale_after_days: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogRates {
    pub storage_per_gib_month: Option<i128>,
    /// Observation period this rate was proven for.
    pub storage_rate_period: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    SetRetention,
    DeleteStaleGroup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub label: &'static str,
    pub remediation: Remediation,
}

pub const CHECK_TABLE_LEN: usize = 2;
pub const CHECK_TABLE: [CheckSpec; CHECK_TABLE_LEN] = [
    CheckSpec {
        id: CheckId::InfiniteLogRetention,
        label: "Infinite log retention",
        remediation: Remediation::SetRetention,
    },
    CheckSpec {
        id: CheckId::StaleBilledStorage,
        label: "Stale billed log storage",
        remediation: Remediation::DeleteStaleGroup,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingRate,
    MissingObservation,
    InvalidPolicy,
    ConflictingEvidence,
    ArithmeticOverflow,
    /// Evidence was proven in a different observation period than the rate;
    /// no cross-period pricing claim is made.
    StaleRatePeriod,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: int, remediation: Option<Remediation> },
    BelowThreshold { monthly_cost: int },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

/// Mirrors the quote-backed rate using the same fixed point scale as Cargo.
pub open spec fn rates_all() -> LogRates {
    LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 }
}

/// Mirrors cargo `CloudWatchPolicy::default_policy` with whole-unit thresholds.
pub open spec fn policy_default() -> CloudWatchPolicy {
    CloudWatchPolicy {
        retention_flag_threshold: 100,
        stale_flag_threshold: 100,
        recommended_retention_days: 365,
        stale_after_days: 90,
    }
}

/// Mirrors cargo `spec_for`.
pub open spec fn remediation_for(check: CheckId) -> Remediation {
    match check {
        CheckId::InfiniteLogRetention => Remediation::SetRetention,
        CheckId::StaleBilledStorage => Remediation::DeleteStaleGroup,
    }
}

/// Amounts use the fixed-point scale in `Money::scaled_units`; thresholds
/// remain whole currency units. Non-positive costs never flag.
pub open spec fn threshold_classification(cost: int, threshold: int) -> Classification {
    if cost > 0 && cost >= threshold * 10_000_000_000 {
        Classification::Priced {
            monthly_savings: cost,
            remediation: None,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

/// Quantity, period, rate, and checked multiplication shared by the executable
/// and specification paths. No overflowing product is converted into savings.
pub open spec fn checked_monthly_cost_spec(
    ev: LogGroupEvidence,
    rates: LogRates,
) -> Result<i128, NotAssessedReason> {
    if ev.storage_gib < 0 {
        Err(NotAssessedReason::InvalidQuantity)
    } else if ev.observed_period != rates.storage_rate_period {
        Err(NotAssessedReason::StaleRatePeriod)
    } else {
        match rates.storage_per_gib_month {
            None => Err(NotAssessedReason::MissingRate),
            Some(rate) if rate < 0 => Err(NotAssessedReason::InvalidRate),
            Some(rate) => {
                let product = ev.storage_gib as int * rate as int;
                if i128::MIN as int <= product && product <= i128::MAX as int {
                    Ok(product as i128)
                } else {
                    Err(NotAssessedReason::ArithmeticOverflow)
                }
            }
        }
    }
}

/// Either-side invariant: Priced implies positive savings equal to the cost at
/// or above the threshold; BelowThreshold implies a cost strictly below the
/// threshold or non-positive.
pub open spec fn either_side(cost: int, threshold: int) -> bool {
    match threshold_classification(cost, threshold) {
        Classification::Priced { monthly_savings, .. } => {
            monthly_savings == cost && cost > 0 && cost >= threshold * 10_000_000_000
        }
        Classification::BelowThreshold { monthly_cost: c } => {
            c == cost && (cost <= 0 || cost < threshold * 10_000_000_000)
        }
        _ => false,
    }
}

/// The shared priced path: quantity gate, rate gate, then the single
/// threshold decision on the computed monthly storage cost.
pub open spec fn priced_gate(
    ev: LogGroupEvidence,
    check: CheckId,
    rates: LogRates,
    threshold: int,
) -> Classification {
    match checked_monthly_cost(ev, rates) {
        Err(reason) => Classification::NotAssessed(reason),
        Ok(cost) => {
            let base = threshold_classification(cost as int, threshold);
            match base {
                Classification::Priced { monthly_savings, .. } =>
                    Classification::Priced {
                        monthly_savings,
                        remediation: if ev.retention_locked {
                            None
                        } else {
                            Some(remediation_for(check))
                        },
                    },
                other => other,
            }
        }
    }
}

/// One (check, log group) classification, mirroring cargo `classify` ordering
/// exactly: kind gate, per-check signal gate, then quantity/policy/rate gates,
/// then the computed cost against the check's threshold.
pub open spec fn classify(
    check: CheckId,
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    if ev.resource_kind != ResourceKind::LogGroup {
        Classification::NotEligible
    } else {
        match check {
            CheckId::InfiniteLogRetention => {
                match ev.retention_in_days {
                    Some(_) => Classification::NotEligible,
                    None => {
                        if ev.storage_gib < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if policy.recommended_retention_days < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                        } else {
                            priced_gate(ev, check, rates, policy.retention_flag_threshold as int)
                        }
                    }
                }
            }
            CheckId::StaleBilledStorage => {
                match ev.last_ingestion_days_ago {
                    None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                    Some(days) => {
                        if days < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if policy.stale_after_days <= 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                        } else if days <= policy.stale_after_days {
                            Classification::NotEligible
                        } else {
                            priced_gate(ev, check, rates, policy.stale_flag_threshold as int)
                        }
                    }
                }
            }
        }
    }
}

/// Priced implies the signal is real: indefinite retention for the infinite
/// check, ingestion strictly beyond the lookback for the stale check.
pub open spec fn priced_implies_signal(
    check: CheckId,
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> bool {
    match classify(check, ev, policy, rates) {
        Classification::Priced { .. } => match check {
            CheckId::InfiniteLogRetention => ev.retention_in_days.is_none(),
            CheckId::StaleBilledStorage => match ev.last_ingestion_days_ago {
                Some(days) => days > policy.stale_after_days,
                None => false,
            },
        },
        _ => true,
    }
}

/// Priced savings are strictly positive and equal the computed monthly cost.
pub open spec fn priced_savings_positive(
    check: CheckId,
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> bool {
    match classify(check, ev, policy, rates) {
        Classification::Priced { monthly_savings, .. } => {
            match checked_monthly_cost(ev, rates) {
                Ok(cost) => monthly_savings > 0 && monthly_savings == cost as int,
                Err(_) => false,
            }
        }
        _ => true,
    }
}

/// A retention or protection lock blocks cleanup guidance but never pricing.
pub open spec fn retention_blocks_guidance(
    check: CheckId,
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> bool {
    match classify(check, ev, policy, rates) {
        Classification::Priced { remediation, .. } => match remediation {
            None => true,
            Some(_) => !ev.retention_locked,
        },
        _ => true,
    }
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per CloudWatch Logs waste signal.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Log group whose retention is indefinite (AWS reports no retentionInDays).
    InfiniteLogRetention,
    /// Log group with proven billed storage and no ingestion strictly older
    /// than the configured lookback.
    StaleBilledStorage,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::InfiniteLogRetention => "wcloudwatch01.infinite_log_retention",
            CheckId::StaleBilledStorage => "wcloudwatch01.stale_billed_storage",
        }
    }

    /// All stable CloudWatch waste IDs in policy-table order.
    pub const fn all() -> [Self; 2] {
        [Self::InfiniteLogRetention, Self::StaleBilledStorage]
    }
}

/// Resource kinds this slice distinguishes; only log groups carry retention
/// and billed storage subject to these checks.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    LogGroup,
    LogStream,
}

/// Proven per-log-group evidence. Absent means unknown, never zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogGroupEvidence {
    pub resource_kind: ResourceKind,
    /// Retention in days as reported by AWS; `None` means indefinite
    /// retention (no retentionInDays reported).
    pub retention_in_days: Option<i128>,
    /// Whole days since the last proven ingestion event; `None` means the
    /// observation interval is unavailable.
    pub last_ingestion_days_ago: Option<i128>,
    /// Proven billed storage in whole GiB, scaled 1:1.
    pub storage_gib: i128,
    /// Observation period this evidence was proven in. Pricing joins only
    /// when it equals the rate's proven period.
    pub observed_period: u64,
    /// Retention/protection lock; blocks cleanup guidance but not pricing.
    pub retention_locked: bool,
}

/// Policy knobs: the monthly cost gate per check, the remediation target
/// retention, and the staleness lookback window.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchPolicy {
    /// Monthly cost at or above which an infinite-retention group flags.
    pub retention_flag_threshold: i128,
    /// Monthly cost at or above which a stale group flags.
    pub stale_flag_threshold: i128,
    /// Retention recommended as the remediation target for indefinite groups.
    pub recommended_retention_days: i128,
    /// A group is stale only when its last ingestion is strictly older than
    /// this many days.
    pub stale_after_days: i128,
}

#[cfg(not(inventory_verus))]
impl CloudWatchPolicy {
    /// Conservative starting policy: 100 whole-currency-unit/GiB-month gates,
    /// remediation retention, 90-day staleness lookback.
    pub const fn default_policy() -> Self {
        Self {
            retention_flag_threshold: 100,
            stale_flag_threshold: 100,
            recommended_retention_days: 365,
            stale_after_days: 90,
        }
    }
}

/// Resolved per-GiB monthly storage rate in `Money::scaled_units` for the
/// group's region. `None` means unresolved — the group is then not-assessed
/// rather than priced at a guess.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogRates {
    storage_per_gib_month: Option<i128>,
    /// Observation period this rate was proven for.
    storage_rate_period: u64,
    currency: Option<Currency>,
    unit: Option<Unit>,
    rate_date: Option<crate::prices::p01::PriceDate>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogRateResolutionError {
    InvalidQuoteAuthority,
    InvalidRateAmount,
}

#[cfg(not(inventory_verus))]
impl LogRates {
    /// Unresolved pricing is an explicit absence, never a scalar zero-rate
    /// fallback. It remains useful when AWS pricing could not be resolved.
    pub const fn unresolved(storage_rate_period: u64) -> Self {
        Self {
            storage_per_gib_month: None,
            storage_rate_period,
            currency: None,
            unit: None,
            rate_date: None,
        }
    }

    /// Build billing authority only from an exact one-GiB-month CloudWatch
    /// quote in the expected partition and region. The internal scalar is
    /// retained in `Money::scaled_units` after checking the typed quote.
    pub fn from_quote(
        quote: crate::prices::quote::PricedItemRate<'_, '_>,
        quantity: UsageQuantity,
        expected_region: &Region,
        storage_rate_period: u64,
    ) -> Result<Self, LogRateResolutionError> {
        let selected = quote.selected();
        let priced = quote.priced();
        let money = priced.amount();
        let canonical_rate = selected
            .rate()
            .as_rate()
            .ok_or(LogRateResolutionError::InvalidQuoteAuthority)?;
        let recomputed = crate::prices::p01::price_quantity(canonical_rate, quantity)
            .map_err(|_| LogRateResolutionError::InvalidQuoteAuthority)?;
        let exact_cloudwatch_dimensions = selected.offer().dimensions().len() == 2
            && selected
                .offer()
                .dimensions()
                .iter()
                .any(|(key, value)| key == "servicecode" && value == "AmazonCloudWatch")
            && selected
                .offer()
                .dimensions()
                .iter()
                .any(|(key, value)| key == "regionCode" && value == expected_region.as_str());
        let exact_quote = selected.source().partition() == Partition::Aws
            && selected.source().region() == expected_region
            && selected.offer().sku() == "CW-LOG-STORAGE"
            && selected.candidate().sku == "CW-LOG-STORAGE"
            && selected.candidate().dimension_code == "CW-LOG-STORAGE.ONDEMAND.GBMONTH"
            && exact_cloudwatch_dimensions
            && selected.rate().unit() == "GB-Mo"
            && selected.rate().term_type() == "OnDemand"
            && priced.unit() == Unit::GBMonth
            && quantity.unit() == Unit::GBMonth
            && quantity.amount().scaled_units() == 10_i128.pow(crate::prices::p01::MONEY_SCALE)
            && money.amount().currency() == Currency::USD
            && selected.rate().amount().currency() == Currency::USD
            && money.rate_date() == selected.rate().rate_date()
            && recomputed == money;
        if !exact_quote {
            return Err(LogRateResolutionError::InvalidQuoteAuthority);
        }
        let rate = money.amount().scaled_units();
        if rate < 0 {
            return Err(LogRateResolutionError::InvalidRateAmount);
        }
        Ok(Self {
            storage_per_gib_month: Some(rate),
            storage_rate_period,
            currency: Some(money.amount().currency()),
            unit: Some(money.unit()),
            rate_date: Some(money.rate_date()),
        })
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// Proven storage or the observation interval is negative.
    InvalidQuantity,
    /// Evidence was proven in a different observation period than the rate;
    /// no cross-period pricing claim is made.
    StaleRatePeriod,
    /// The resolved per-GiB rate is negative.
    InvalidRate,
    /// The per-GiB storage rate was not resolved.
    MissingRate,
    /// The staleness observation interval is unavailable.
    MissingObservation,
    /// The configured lookback or remediation retention is invalid.
    InvalidPolicy,
    /// Repeated evidence for one subject disagrees; no claim is made.
    ConflictingEvidence,
    /// A required multiply would overflow i128.
    ArithmeticOverflow,
}

/// Cleanup guidance emitted with a priced finding.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    /// Set an explicit retention on the indefinite group.
    SetRetention,
    /// Delete the stale group after capture.
    DeleteStaleGroup,
}

/// The outcome for one (check, log group) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly storage cost recovered by the check's remediation;
    /// guidance is suppressed when the group is retention-locked.
    Priced {
        monthly_savings: i128,
        remediation: Option<Remediation>,
    },
    /// Fixed-point cost computed but strictly below the whole-currency check
    /// threshold (or non-positive).
    BelowThreshold { monthly_cost: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// The group does not exhibit this check's signal or kind.
    NotEligible,
}
/// Resolve the proven quantity and rate with the same checked multiplication
/// in Cargo and Verus. The specification above is the executable's contract.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(checked_monthly_cost_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_monthly_cost_spec(ev, rates),
))]
pub(crate) fn checked_monthly_cost(
    ev: LogGroupEvidence,
    rates: LogRates,
) -> Result<i128, NotAssessedReason> {
    if ev.storage_gib < 0 {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    if ev.observed_period != rates.storage_rate_period {
        return Err(NotAssessedReason::StaleRatePeriod);
    }
    let rate = match rates.storage_per_gib_month {
        Some(rate) => rate,
        None => return Err(NotAssessedReason::MissingRate),
    };
    if rate < 0
        || rates.currency != Some(Currency::USD)
        || rates.unit != Some(Unit::GBMonth)
        || rates.rate_date.is_none()
    {
        return Err(NotAssessedReason::InvalidRate);
    }
    match flux_core::checked_monthly_cost(ev.storage_gib, rate) {
        Some(cost) => Ok(cost),
        None => Err(NotAssessedReason::ArithmeticOverflow),
    }
}

/// One row of the policy table: the stable ID, its eligible kind, AWS source
/// and units, the evidenced signal, threshold and lookback, exclusions and
/// remediation.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub quantity_unit: &'static str,
    pub evidenced_signal: &'static str,
    /// Illustrative published default, not an enforcement bound; `classify`
    /// uses the caller's `CloudWatchPolicy::stale_after_days`.
    pub stale_days_threshold: i128,
    /// Illustrative published default; the effective lookback is
    /// `CloudWatchPolicy::stale_after_days` for each classification.
    pub lookback_days: i128,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}

#[cfg(not(inventory_verus))]
const INFINITE_RETENTION_SPEC: CheckSpec = CheckSpec {
    id: CheckId::InfiniteLogRetention,
    eligible_kind: "evidenced CloudWatch Logs log group",
    aws_source: "logs:DescribeLogGroups retentionInDays (absent) and storedBytes",
    quantity_unit: "GiB-month",
    evidenced_signal: "indefinite retention (no retentionInDays) plus proven billed storage",
    stale_days_threshold: 0,
    lookback_days: 0,
    exclusions: "log streams, finite retention, negative quantities, unresolved or negative rate",
    remediation: Remediation::SetRetention,
};

#[cfg(not(inventory_verus))]
const STALE_BILLED_SPEC: CheckSpec = CheckSpec {
    id: CheckId::StaleBilledStorage,
    eligible_kind: "evidenced CloudWatch Logs log group still billed for storage",
    aws_source: "logs:DescribeLogGroups lastIngestionTime and storedBytes",
    quantity_unit: "GiB-month",
    evidenced_signal: "billed storage plus last ingestion strictly older than configured stale_after_days",
    stale_days_threshold: 90,
    lookback_days: 90,
    exclusions: "log streams, groups at or inside the lookback (active), missing observation interval, negative quantities, unresolved or negative rate",
    remediation: Remediation::DeleteStaleGroup,
};

/// The policy table; one row per stable ID.
#[cfg(not(inventory_verus))]
pub const CHECK_TABLE_LEN: usize = 2;
#[cfg(not(inventory_verus))]
pub const CHECK_TABLE: [CheckSpec; CHECK_TABLE_LEN] = [INFINITE_RETENTION_SPEC, STALE_BILLED_SPEC];

#[cfg(not(inventory_verus))]
pub const fn spec_for(check: CheckId) -> CheckSpec {
    match check {
        CheckId::InfiniteLogRetention => INFINITE_RETENTION_SPEC,
        CheckId::StaleBilledStorage => STALE_BILLED_SPEC,
    }
}

/// Cost is in `Money::scaled_units`; thresholds remain whole currency units.
/// A positive threshold that cannot be scaled is unreachable by any i128 cost.
#[cfg(not(inventory_verus))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let meets_threshold = flux_core::meets_threshold(cost, threshold, CLOUDWATCH_MONEY_SCALE);
    if cost > 0 && meets_threshold {
        Classification::Priced {
            monthly_savings: cost,
            remediation: None,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

#[cfg(not(inventory_verus))]
pub fn classify(
    check: CheckId,
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    if ev.resource_kind != ResourceKind::LogGroup {
        return Classification::NotEligible;
    }
    match check {
        CheckId::InfiniteLogRetention => classify_infinite_retention(ev, policy, rates),
        CheckId::StaleBilledStorage => classify_stale_billed(ev, policy, rates),
    }
}

#[cfg(not(inventory_verus))]
fn classify_infinite_retention(
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    if !flux_core::indefinite_retention(ev.retention_in_days) {
        return Classification::NotEligible;
    }
    if ev.storage_gib < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if policy.recommended_retention_days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    priced_path(
        ev,
        rates,
        policy.retention_flag_threshold,
        Remediation::SetRetention,
    )
}

#[cfg(not(inventory_verus))]
fn classify_stale_billed(
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    let days_ago = match ev.last_ingestion_days_ago {
        Some(days) => days,
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
    };
    if days_ago < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if policy.stale_after_days <= 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if !flux_core::stale_observation(days_ago, policy.stale_after_days) {
        return Classification::NotEligible;
    }
    priced_path(
        ev,
        rates,
        policy.stale_flag_threshold,
        Remediation::DeleteStaleGroup,
    )
}

/// Shared priced path: quantity gate, rate gate, overflow-safe multiply, then
/// the threshold decision with the check's remediation attached.
#[cfg(not(inventory_verus))]
fn priced_path(
    ev: LogGroupEvidence,
    rates: LogRates,
    threshold: i128,
    remediation: Remediation,
) -> Classification {
    let monthly_cost = match checked_monthly_cost(ev, rates) {
        Ok(cost) => cost,
        Err(reason) => return Classification::NotAssessed(reason),
    };
    match threshold_classification(monthly_cost, threshold) {
        Classification::Priced {
            monthly_savings, ..
        } => Classification::Priced {
            monthly_savings,
            remediation: if ev.retention_locked {
                None
            } else {
                Some(remediation)
            },
        },
        other => other,
    }
}

/// Maximum evidence rows accepted by the consumer boundary.
#[cfg(not(inventory_verus))]
pub const MAX_EVIDENCE_ROWS: usize = 1024;
/// Deterministic period used by the compact default evidence/rate fixtures.
#[cfg(not(inventory_verus))]
pub const FIXTURE_PERIOD: u64 = 7;
/// Scale used by `Money::scaled_units`; reported monthly amounts and rates
/// retain this fixed-point precision instead of rounding to whole currency.
#[cfg(not(inventory_verus))]
pub const CLOUDWATCH_MONEY_SCALE: i128 = 10_i128.pow(crate::prices::p01::MONEY_SCALE);

/// One observed log group with the AWS region that scopes both evidence and price.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionalLogGroupEvidence<'a> {
    pub subject: &'a str,
    pub region: &'a Region,
    pub evidence: LogGroupEvidence,
}

/// One emitted assessment for a subject and stable check ID.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    subject: &'a str,
    check: CheckId,
    /// Original evidence backing this check's classification.
    evidence: LogGroupEvidence,
    evidence_period: u64,
    classification: Classification,
}

#[cfg(not(inventory_verus))]
impl<'a> Assessment<'a> {
    pub const fn subject(&self) -> &'a str {
        self.subject
    }
    pub const fn check(&self) -> CheckId {
        self.check
    }
    pub const fn evidence(&self) -> LogGroupEvidence {
        self.evidence
    }
    pub const fn evidence_period(&self) -> u64 {
        self.evidence_period
    }
    pub const fn classification(&self) -> Classification {
        self.classification
    }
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
    evidence: LogGroupEvidence,
    classification: Classification,
) -> Result<(), ConsumerError> {
    out.try_reserve(1)
        .map_err(|_| ConsumerError::AllocationFailed)?;
    out.push(Assessment {
        subject,
        check,
        evidence,
        evidence_period: evidence.observed_period,
        classification,
    });
    Ok(())
}

/// Consumer boundary: turns observed log-group evidence into assessments, one
/// item per `(subject, stable ID)`. Repeated identical evidence is
/// deduplicated; repeated evidence that disagrees for one subject fails closed
/// as `ConflictingEvidence` for both IDs of that subject. Input beyond
/// [`MAX_EVIDENCE_ROWS`] is rejected before any assessment is produced.
#[cfg(not(inventory_verus))]
pub fn assess_log_groups<'a>(
    rows: &[(&'a str, LogGroupEvidence)],
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Result<Vec<Assessment<'a>>, ConsumerError> {
    if rows.len() > MAX_EVIDENCE_ROWS {
        return Err(ConsumerError::TooManyRows);
    }
    let mut out = Vec::new();
    for (index, &(subject, evidence)) in rows.iter().enumerate() {
        if rows.iter().take(index).any(|&(seen, _)| seen == subject) {
            continue;
        }
        let conflicting = rows
            .iter()
            .any(|&(seen, other)| seen == subject && other != evidence);
        for spec in CHECK_TABLE {
            let classification = if conflicting {
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            } else {
                classify(spec.id, evidence, policy, rates)
            };
            push_assessment(&mut out, subject, spec.id, evidence, classification)?;
        }
    }
    Ok(out)
}

/// Explicit result of projecting one assessment into a savings report.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    /// Verified monthly savings and guidance for the exact evidence period.
    /// Locked evidence carries `None` guidance through this projection.
    Priced {
        monthly_savings: i128,
        remediation: Option<Remediation>,
    },
    /// The price/evidence period differed from the requested projection period.
    OutOfProjectionPeriod,
    /// The assessment was not priced; its reason remains observable.
    Unpriced(Classification),
}

/// One savings projection bound to the subject, stable ID, and evidence period.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsItem<'a> {
    subject: &'a str,
    check: CheckId,
    /// Original evidence for this one subject and stable ID.
    evidence: LogGroupEvidence,
    evidence_period: u64,
    outcome: SavingsOutcome,
}

#[cfg(not(inventory_verus))]
impl<'a> SavingsItem<'a> {
    pub const fn subject(&self) -> &'a str {
        self.subject
    }
    pub const fn check(&self) -> CheckId {
        self.check
    }
    pub const fn evidence(&self) -> LogGroupEvidence {
        self.evidence
    }
    pub const fn evidence_period(&self) -> u64 {
        self.evidence_period
    }
    pub const fn outcome(&self) -> SavingsOutcome {
        self.outcome
    }
}

/// Price proof carried with every regional report item. Constructed only after
/// an exact, typed CloudWatch offer is validated against the assessment scope.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchPriceAuthority<'a> {
    subject: &'a str,
    region: &'a Region,
    partition: Partition,
    currency: Currency,
    unit: Unit,
    rate_date: crate::prices::p01::PriceDate,
    sku: &'static str,
    dimension_code: &'static str,
    rate_per_gib_month: i128,
    evidence_period: u64,
}

#[cfg(not(inventory_verus))]
impl<'a> CloudWatchPriceAuthority<'a> {
    pub const fn subject(&self) -> &'a str {
        self.subject
    }
    pub const fn region(&self) -> &'a Region {
        self.region
    }
    pub const fn partition(&self) -> Partition {
        self.partition
    }
    pub const fn currency(&self) -> Currency {
        self.currency
    }
    pub const fn unit(&self) -> Unit {
        self.unit
    }
    pub const fn rate_date(&self) -> crate::prices::p01::PriceDate {
        self.rate_date
    }
    pub const fn sku(&self) -> &'static str {
        self.sku
    }
    pub const fn dimension_code(&self) -> &'static str {
        self.dimension_code
    }
    /// Fixed-point rate in `Money::scaled_units`.
    pub const fn rate_per_gib_month(&self) -> i128 {
        self.rate_per_gib_month
    }
    pub const fn evidence_period(&self) -> u64 {
        self.evidence_period
    }
}

/// Regional report item binds one subject/check/evidence projection to the
/// exact CloudWatch quote authority that priced it.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionalSavingsItem<'a> {
    authority: CloudWatchPriceAuthority<'a>,
    item: SavingsItem<'a>,
}

#[cfg(not(inventory_verus))]
impl<'a> RegionalSavingsItem<'a> {
    pub const fn region(&self) -> &'a Region {
        self.authority.region()
    }
    pub const fn authority(&self) -> CloudWatchPriceAuthority<'a> {
        self.authority
    }
    pub const fn subject(&self) -> &'a str {
        self.item.subject()
    }
    pub const fn check(&self) -> CheckId {
        self.item.check()
    }
    pub const fn evidence(&self) -> LogGroupEvidence {
        self.item.evidence()
    }
    pub const fn evidence_period(&self) -> u64 {
        self.item.evidence_period()
    }
    pub const fn outcome(&self) -> SavingsOutcome {
        self.item.outcome()
    }
}

/// Failure to produce a complete savings projection.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsProjectionError {
    TooManyRows,
    AllocationFailed,
}

/// An observation request with a malformed exact quote or mismatched region
/// failed before a complete savings projection could be produced.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudWatchAssessmentError {
    InvalidQuote(LogRateResolutionError),
    QuoteUnavailable,
    RegionMismatch,
    EvidencePeriodMismatch,
    Consumer(ConsumerError),
    Projection(SavingsProjectionError),
}

/// Deterministic, pure savings projection. The input boundary is already
/// deduplicated per subject and check; this function also fails closed on
/// duplicate conflicts. Only a priced assessment whose evidence period equals
/// `projection_period` can emit a savings amount. Every other assessment is
/// retained with an explicit unpriced reason.
#[cfg(not(inventory_verus))]
pub fn project_savings<'a>(
    assessments: &[Assessment<'a>],
    projection_period: u64,
) -> Result<Vec<SavingsItem<'a>>, SavingsProjectionError> {
    if assessments.len() > MAX_EVIDENCE_ROWS {
        return Err(SavingsProjectionError::TooManyRows);
    }
    let mut out = Vec::new();
    for (index, assessment) in assessments.iter().enumerate() {
        if assessments
            .iter()
            .take(index)
            .any(|prior| prior.subject == assessment.subject && prior.check == assessment.check)
        {
            continue;
        }
        let conflicting = assessments.iter().enumerate().any(|(other_index, other)| {
            other_index != index
                && other.subject == assessment.subject
                && other.check == assessment.check
                && (other.evidence != assessment.evidence
                    || other.evidence.observed_period != other.evidence_period
                    || assessment.evidence.observed_period != assessment.evidence_period
                    || other.evidence_period != assessment.evidence_period
                    || other.classification != assessment.classification)
        });
        let outcome = if conflicting {
            SavingsOutcome::Unpriced(Classification::NotAssessed(
                NotAssessedReason::ConflictingEvidence,
            ))
        } else if assessment.evidence.observed_period != assessment.evidence_period {
            SavingsOutcome::Unpriced(Classification::NotAssessed(
                NotAssessedReason::StaleRatePeriod,
            ))
        } else if assessment.evidence_period != projection_period {
            SavingsOutcome::OutOfProjectionPeriod
        } else {
            match assessment.classification {
                Classification::Priced {
                    monthly_savings,
                    remediation,
                } if monthly_savings > 0
                    && remediation
                        == if assessment.evidence.retention_locked {
                            None
                        } else {
                            Some(spec_for(assessment.check).remediation)
                        } =>
                {
                    SavingsOutcome::Priced {
                        monthly_savings,
                        remediation,
                    }
                }
                Classification::Priced { .. } => SavingsOutcome::Unpriced(
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
                ),
                other => SavingsOutcome::Unpriced(other),
            }
        };
        out.try_reserve(1)
            .map_err(|_| SavingsProjectionError::AllocationFailed)?;
        out.push(SavingsItem {
            subject: assessment.subject,
            check: assessment.check,
            evidence: assessment.evidence,
            evidence_period: assessment.evidence_period,
            outcome,
        });
    }
    Ok(out)
}

/// Resolve an exact typed CloudWatch price from the regional index and query,
/// then connect same-period regional log-group observations through assessment
/// and report projection. Missing quotes are errors rather than fallback rates;
/// malformed, wrong-region, or stale authority cannot publish partial results.
#[cfg(not(inventory_verus))]
pub fn assess_and_project_log_groups<'a>(
    rows: &[RegionalLogGroupEvidence<'a>],
    policy: CloudWatchPolicy,
    price_index: &PriceIndex,
    query: ItemRateQuery<'_>,
    unit_quantity: UsageQuantity,
    expected_region: &Region,
    storage_rate_period: u64,
    projection_period: u64,
) -> Result<Vec<RegionalSavingsItem<'a>>, CloudWatchAssessmentError> {
    if rows.len() > MAX_EVIDENCE_ROWS {
        return Err(CloudWatchAssessmentError::Consumer(
            ConsumerError::TooManyRows,
        ));
    }
    if rows.iter().any(|row| row.region != expected_region) {
        return Err(CloudWatchAssessmentError::RegionMismatch);
    }
    if rows
        .iter()
        .any(|row| row.evidence.observed_period != storage_rate_period)
        || storage_rate_period != projection_period
    {
        return Err(CloudWatchAssessmentError::EvidencePeriodMismatch);
    }
    if query.region != expected_region {
        return Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority,
        ));
    }
    if unit_quantity.unit() != Unit::GBMonth
        || unit_quantity.amount().scaled_units() != 10_i128.pow(crate::prices::p01::MONEY_SCALE)
        || query.partition != Partition::Aws
        || query.service_code != "AmazonCloudWatch"
        || query.term_type != "OnDemand"
        || query.tier != 0
        || query.candidates.len() != 1
        || query.candidates.first().is_none_or(|candidate| {
            candidate.sku != "CW-LOG-STORAGE"
                || candidate.dimension_code != "CW-LOG-STORAGE.ONDEMAND.GBMONTH"
        })
        || query.dimensions.len() != 2
        || !query
            .dimensions
            .contains(&("servicecode", "AmazonCloudWatch"))
        || !query
            .dimensions
            .contains(&("regionCode", expected_region.as_str()))
        || !query.term_attributes.is_empty()
        || !query.applicable_to.is_empty()
    {
        return Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority,
        ));
    }
    if query.currency != Currency::USD {
        return Err(CloudWatchAssessmentError::InvalidQuote(
            LogRateResolutionError::InvalidQuoteAuthority,
        ));
    }
    let quote = price_item_quantity(price_index, query, unit_quantity)
        .map_err(|_| CloudWatchAssessmentError::QuoteUnavailable)?;
    let rates = LogRates::from_quote(quote, unit_quantity, expected_region, storage_rate_period)
        .map_err(CloudWatchAssessmentError::InvalidQuote)?;
    let selected = quote.selected();
    let priced = quote.priced();
    let authority = CloudWatchPriceAuthority {
        subject: "",
        region: expected_region,
        partition: selected.source().partition(),
        currency: priced.amount().currency(),
        unit: priced.unit(),
        rate_date: priced.rate_date(),
        sku: "CW-LOG-STORAGE",
        dimension_code: "CW-LOG-STORAGE.ONDEMAND.GBMONTH",
        rate_per_gib_month: rates.storage_per_gib_month.ok_or(
            CloudWatchAssessmentError::InvalidQuote(LogRateResolutionError::InvalidQuoteAuthority),
        )?,
        evidence_period: storage_rate_period,
    };
    let mut evidence_rows = Vec::new();
    evidence_rows
        .try_reserve(rows.len())
        .map_err(|_| CloudWatchAssessmentError::Consumer(ConsumerError::AllocationFailed))?;
    evidence_rows.extend(rows.iter().map(|row| (row.subject, row.evidence)));
    let assessments = assess_log_groups(&evidence_rows, policy, rates)
        .map_err(CloudWatchAssessmentError::Consumer)?;
    let projected = project_savings(&assessments, projection_period)
        .map_err(CloudWatchAssessmentError::Projection)?;
    let mut regional = Vec::new();
    regional.try_reserve(projected.len()).map_err(|_| {
        CloudWatchAssessmentError::Projection(SavingsProjectionError::AllocationFailed)
    })?;
    regional.extend(projected.into_iter().map(|item| RegionalSavingsItem {
        authority: CloudWatchPriceAuthority {
            subject: item.subject(),
            ..authority
        },
        item,
    }));
    Ok(regional)
}

#[cfg(test)]
mod tests;

#[cfg(kani)]
mod kani_proofs;
