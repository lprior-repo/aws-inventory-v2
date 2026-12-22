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

#[cfg(inventory_verus)]
use vstd::prelude::verus_verify;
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
    AvoidableStorageNotProven,
    StaleRatePeriod,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: int, remediation: Option<Remediation> },
    BelowThreshold { monthly_cost: int },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub open spec fn rates_all() -> LogRates {
    LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 }
}

pub open spec fn policy_default() -> CloudWatchPolicy {
    CloudWatchPolicy {
        retention_flag_threshold: 100,
        stale_flag_threshold: 100,
        recommended_retention_days: 365,
        stale_after_days: 90,
    }
}

pub open spec fn remediation_for(check: CheckId) -> Remediation {
    match check {
        CheckId::InfiniteLogRetention => Remediation::SetRetention,
        CheckId::StaleBilledStorage => Remediation::DeleteStaleGroup,
    }
}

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

pub open spec fn priced_gate(
    ev: LogGroupEvidence,
    check: CheckId,
    rates: LogRates,
    threshold: int,
) -> Classification {
    match checked_monthly_cost_spec(ev, rates) {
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
                        } else if ev.storage_gib == 0 {
                            Classification::NotEligible
                        } else {
                            Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
                        }
                    }
                }
            }
            CheckId::StaleBilledStorage => {
                if ev.observed_period != rates.storage_rate_period {
                    Classification::NotAssessed(NotAssessedReason::StaleRatePeriod)
                } else { match ev.last_ingestion_days_ago {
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
                } }
            }
        }
    }
}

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

pub open spec fn priced_savings_positive(
    check: CheckId,
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> bool {
    match classify(check, ev, policy, rates) {
        Classification::Priced { monthly_savings, .. } => {
            match checked_monthly_cost_spec(ev, rates) {
                Ok(cost) => monthly_savings > 0 && monthly_savings == cost as int,
                Err(_) => false,
            }
        }
        _ => true,
    }
}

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

}
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    InfiniteLogRetention,
    StaleBilledStorage,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::InfiniteLogRetention => "wcloudwatch01.infinite_log_retention",
            CheckId::StaleBilledStorage => "wcloudwatch01.stale_billed_storage",
        }
    }

    pub const fn all() -> [Self; 2] {
        [Self::InfiniteLogRetention, Self::StaleBilledStorage]
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    LogGroup,
    LogStream,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogGroupEvidence {
    pub resource_kind: ResourceKind,
    pub retention_in_days: Option<i128>,
    pub last_ingestion_days_ago: Option<i128>,
    pub storage_gib: i128,
    pub observed_period: u64,
    pub retention_locked: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchPolicy {
    pub retention_flag_threshold: i128,
    pub stale_flag_threshold: i128,
    pub recommended_retention_days: i128,
    pub stale_after_days: i128,
}

#[cfg(not(inventory_verus))]
impl CloudWatchPolicy {
    pub const fn default_policy() -> Self {
        Self {
            retention_flag_threshold: 100,
            stale_flag_threshold: 100,
            recommended_retention_days: 365,
            stale_after_days: 90,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogRates {
    storage_per_gib_month: Option<i128>,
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
    pub const fn unresolved(storage_rate_period: u64) -> Self {
        Self {
            storage_per_gib_month: None,
            storage_rate_period,
            currency: None,
            unit: None,
            rate_date: None,
        }
    }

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
            && money.currency() == Currency::USD
            && selected.rate().amount().currency() == Currency::USD
            && priced.rate_date() == canonical_rate.rate_date()
            && recomputed == priced;
        if !exact_quote {
            return Err(LogRateResolutionError::InvalidQuoteAuthority);
        }
        let rate = money.scaled_units();
        if rate < 0 {
            return Err(LogRateResolutionError::InvalidRateAmount);
        }
        Ok(Self {
            storage_per_gib_month: Some(rate),
            storage_rate_period,
            currency: Some(money.currency()),
            unit: Some(priced.unit()),
            rate_date: Some(priced.rate_date()),
        })
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    StaleRatePeriod,
    InvalidRate,
    MissingRate,
    MissingObservation,
    InvalidPolicy,
    ConflictingEvidence,
    ArithmeticOverflow,
    AvoidableStorageNotProven,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    SetRetention,
    DeleteStaleGroup,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced {
        monthly_savings: i128,
        remediation: Option<Remediation>,
    },
    BelowThreshold {
        monthly_cost: i128,
    },
    NotAssessed(NotAssessedReason),
    NotEligible,
}
#[cfg_attr(inventory_verus, verus_verify)]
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
    if rate < 0 {
        return Err(NotAssessedReason::InvalidRate);
    }
    #[cfg(not(inventory_verus))]
    if rates.currency != Some(Currency::USD)
        || rates.unit != Some(Unit::GBMonth)
        || rates.rate_date.is_none()
    {
        return Err(NotAssessedReason::InvalidRate);
    }

    let result = flux_core::checked_monthly_cost(ev.storage_gib, rate);
    match result {
        Some(cost) => Ok(cost),
        None => Err(NotAssessedReason::ArithmeticOverflow),
    }
}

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
    pub exclusions: &'static str,
    pub remediation: Remediation,
}

#[cfg(not(inventory_verus))]
const INFINITE_RETENTION_SPEC: CheckSpec = CheckSpec {
    id: CheckId::InfiniteLogRetention,
    eligible_kind: "evidenced CloudWatch Logs log group",
    aws_source: "logs:DescribeLogGroups retentionInDays (absent) and storedBytes",
    quantity_unit: "GiB-month",
    evidenced_signal: "indefinite retention (no retentionInDays) with reported storedBytes evidence",
    stale_days_threshold: 0,
    lookback_days: 0,
    exclusions: "log streams, finite retention, negative storage quantities, invalid retention policy",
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
        CheckId::InfiniteLogRetention => classify_infinite_retention(ev, policy),
        CheckId::StaleBilledStorage => classify_stale_billed(ev, policy, rates),
    }
}

#[cfg(not(inventory_verus))]
fn classify_infinite_retention(ev: LogGroupEvidence, policy: CloudWatchPolicy) -> Classification {
    if !flux_core::indefinite_retention(ev.retention_in_days.is_some()) {
        return Classification::NotEligible;
    }
    if ev.storage_gib < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if policy.recommended_retention_days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if ev.storage_gib == 0 {
        return Classification::NotEligible;
    }
    Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
}

#[cfg(not(inventory_verus))]
fn classify_stale_billed(
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    priced_path(ev, policy, rates)
}

#[cfg(not(inventory_verus))]
fn stale_classification(result: flux_core::StalePricing) -> Classification {
    match result {
        flux_core::StalePricing::NotStale => Classification::NotEligible,
        flux_core::StalePricing::BelowThreshold { monthly_cost } => {
            Classification::BelowThreshold { monthly_cost }
        }
        flux_core::StalePricing::Priced {
            monthly_savings,
            remediation,
        } => Classification::Priced {
            monthly_savings,
            remediation: remediation
                .map(|flux_core::StaleRemediation::DeleteStaleGroup| Remediation::DeleteStaleGroup),
        },
    }
}
#[cfg(not(inventory_verus))]
pub(crate) fn priced_path(
    ev: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    if ev.resource_kind != ResourceKind::LogGroup {
        return Classification::NotEligible;
    }
    if ev.observed_period != rates.storage_rate_period {
        return Classification::NotAssessed(NotAssessedReason::StaleRatePeriod);
    }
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
    if !flux_core::past_stale_threshold(days_ago, policy.stale_after_days) {
        return Classification::NotEligible;
    }
    let monthly_cost = match checked_monthly_cost(ev, rates) {
        Ok(cost) => cost,
        Err(reason) => return Classification::NotAssessed(reason),
    };
    stale_classification(flux_core::classify_stale_pricing(
        days_ago,
        policy.stale_after_days,
        monthly_cost,
        policy.stale_flag_threshold,
        ev.retention_locked,
        flux_core::StaleRemediation::DeleteStaleGroup,
    ))
}

#[cfg(not(inventory_verus))]
pub const MAX_EVIDENCE_ROWS: usize = 1024;
#[cfg(not(inventory_verus))]
pub const FIXTURE_PERIOD: u64 = 7;
#[cfg(not(inventory_verus))]
pub const CLOUDWATCH_MONEY_SCALE: i128 = 10_i128.pow(crate::prices::p01::MONEY_SCALE);

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionalLogGroupEvidence<'a> {
    pub subject: &'a str,
    pub region: &'a Region,
    pub evidence: LogGroupEvidence,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    subject: &'a str,
    check: CheckId,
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
                assessment_classification(spec.id, evidence, policy, rates)
            };
            push_assessment(&mut out, subject, spec.id, evidence, classification)?;
        }
    }
    Ok(out)
}

#[cfg(not(inventory_verus))]
fn assessment_classification(
    check: CheckId,
    evidence: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> Classification {
    let classification = classify(check, evidence, policy, rates);
    if check != CheckId::InfiniteLogRetention
        || classification
            != Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven)
    {
        return classification;
    }
    if evidence.observed_period != rates.storage_rate_period {
        return Classification::NotAssessed(NotAssessedReason::StaleRatePeriod);
    }
    match rates.storage_per_gib_month {
        Some(rate) if rate >= 0 => classification,
        Some(_) => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced {
        monthly_savings: i128,
        remediation: Option<Remediation>,
    },
    OutOfProjectionPeriod,
    Unpriced(Classification),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsItem<'a> {
    subject: &'a str,
    check: CheckId,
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
    pub const fn rate_per_gib_month(&self) -> i128 {
        self.rate_per_gib_month
    }
    pub const fn evidence_period(&self) -> u64 {
        self.evidence_period
    }
}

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

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsProjectionError {
    TooManyRows,
    AllocationFailed,
}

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
        } else if assessment.evidence_period != projection_period {
            SavingsOutcome::OutOfProjectionPeriod
        } else if assessment.evidence.observed_period != assessment.evidence_period {
            SavingsOutcome::Unpriced(Classification::NotAssessed(
                NotAssessedReason::StaleRatePeriod,
            ))
        } else if assessment.check == CheckId::InfiniteLogRetention {
            match assessment.classification {
                Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
                    SavingsOutcome::Unpriced(Classification::NotAssessed(
                        NotAssessedReason::AvoidableStorageNotProven,
                    ))
                }
                other => SavingsOutcome::Unpriced(other),
            }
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

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchAssessmentPeriods {
    pub storage_rate: u64,
    pub projection: u64,
}

#[cfg(not(inventory_verus))]
pub fn assess_and_project_log_groups<'a>(
    rows: &[RegionalLogGroupEvidence<'a>],
    policy: CloudWatchPolicy,
    price_index: &PriceIndex,
    query: ItemRateQuery<'_>,
    unit_quantity: UsageQuantity,
    expected_region: &'a Region,
    periods: CloudWatchAssessmentPeriods,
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
        .any(|row| row.evidence.observed_period != periods.storage_rate)
        || periods.storage_rate != periods.projection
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
    let rates = LogRates::from_quote(quote, unit_quantity, expected_region, periods.storage_rate)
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
        evidence_period: periods.storage_rate,
    };
    let mut evidence_rows = Vec::new();
    evidence_rows
        .try_reserve(rows.len())
        .map_err(|_| CloudWatchAssessmentError::Consumer(ConsumerError::AllocationFailed))?;
    evidence_rows.extend(rows.iter().map(|row| (row.subject, row.evidence)));
    let assessments = assess_log_groups(&evidence_rows, policy, rates)
        .map_err(CloudWatchAssessmentError::Consumer)?;
    let projected = project_savings(&assessments, periods.projection)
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
