#[cfg(inventory_verus)]
use vstd::prelude::*;
#[path = "wother08/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    SandboxStackExpiredCleanup,
    SandboxStackExpiredRetained,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::SandboxStackExpiredCleanup => "wother08.sandbox_stack_expired_cleanup",
            CheckId::SandboxStackExpiredRetained => "wother08.sandbox_stack_expired_retained",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Sandbox,
    Production,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackState {
    CreateComplete,
    UpdateComplete,
    RollbackComplete,
    UpdateRollbackComplete,
    CreateFailed,
    RollbackFailed,
    UpdateFailed,
    InProgress,
    Deleted,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn state_terminal(state: StackState) -> bool {
        match state {
            StackState::CreateComplete | StackState::UpdateComplete
            | StackState::RollbackComplete | StackState::UpdateRollbackComplete
            | StackState::CreateFailed | StackState::RollbackFailed
            | StackState::UpdateFailed => true,
            StackState::InProgress | StackState::Deleted => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl StackState {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == state_terminal(*self)))]
    pub const fn is_terminal(&self) -> bool {
        matches!(
            self,
            StackState::CreateComplete
                | StackState::UpdateComplete
                | StackState::RollbackComplete
                | StackState::UpdateRollbackComplete
                | StackState::CreateFailed
                | StackState::RollbackFailed
                | StackState::UpdateFailed
        )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackEvidence {
    pub environment: Option<Environment>,
    pub status: Option<StackState>,
    pub age_days: Option<i128>,
    pub retention_protected: Option<bool>,
    #[cfg(any(test, inventory_verus))]
    pub monthly_cost_cents: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyRow {
    pub check: CheckId,
    pub expiry_days: i128,
    pub min_savings_cents: i128,
}

impl PolicyRow {
    pub const CLEANUP: PolicyRow = PolicyRow {
        check: CheckId::SandboxStackExpiredCleanup,
        expiry_days: 90,
        min_savings_cents: 1000,
    };
    pub const RETAINED: PolicyRow = PolicyRow {
        check: CheckId::SandboxStackExpiredRetained,
        expiry_days: 90,
        min_savings_cents: 1000,
    };
    pub const TABLE: [PolicyRow; 2] = [PolicyRow::CLEANUP, PolicyRow::RETAINED];
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn policy_cleanup_spec() -> PolicyRow {
        PolicyRow { check: CheckId::SandboxStackExpiredCleanup, expiry_days: 90, min_savings_cents: 1000 }
    }
    pub open spec fn policy_retained_spec() -> PolicyRow {
        PolicyRow { check: CheckId::SandboxStackExpiredRetained, expiry_days: 90, min_savings_cents: 1000 }
    }


    pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced { monthly_savings: cost }
        } else {
            Classification::BelowThreshold { monthly_cost: cost }
        }
    }

    pub open spec fn classify_spec(
        check: CheckId, ev: StackEvidence, monthly_cost_cents: Option<i128>, policy: PolicyRow,
    ) -> Classification {
        match ev.environment {
            None => Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag),
            Some(env) => if env != Environment::Sandbox {
                Classification::NotEligible
            } else {
                match ev.status {
                    None => Classification::NotAssessed(NotAssessedReason::MissingStatus),
                    Some(status) => if !state_terminal(status) {
                        Classification::NotEligible
                    } else {
                        match ev.age_days {
                            None => Classification::NotAssessed(NotAssessedReason::MissingLastUpdate),
                            Some(age) => if age < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidAge)
                            } else if age < policy.expiry_days {
                                Classification::NotEligible
                            } else {
                                match check {
                                    CheckId::SandboxStackExpiredCleanup => match ev.retention_protected {
                                        Some(protected) => if !protected {
                                            match monthly_cost_cents {
                                                None => Classification::Unpriced(NotAssessedReason::MissingCost),
                                                Some(cost) if cost < 0 => Classification::NotAssessed(NotAssessedReason::InvalidCost),
                                                Some(cost) => threshold_classification_spec(cost, policy.min_savings_cents),
                                            }
                                        } else { Classification::NotEligible },
                                        None => Classification::NotAssessed(NotAssessedReason::MissingProtection),
                                    },
                                    CheckId::SandboxStackExpiredRetained => match ev.retention_protected {
                                        Some(true) => Classification::Retained,
                                        None => Classification::NotAssessed(NotAssessedReason::MissingProtection),
                                        Some(false) => Classification::NotEligible,
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn either_side(cost: i128, threshold: i128) -> bool {
        match threshold_classification_spec(cost, threshold) {
            Classification::Priced { monthly_savings } =>
                monthly_savings == cost && cost > 0 && cost >= threshold,
            Classification::BelowThreshold { monthly_cost } =>
                monthly_cost == cost && (cost <= 0 || cost < threshold),
            _ => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEnvironmentTag,
    MissingStatus,
    MissingLastUpdate,
    InvalidAge,
    InvalidCost,
    MissingCost,
    MissingProtection,
    MissingStackResourceInventory,
    IncompleteStackResourceInventory,
    MissingStackOwnerEvidence,
    IncompleteStackOwnerInventory,
    OwnerExempt,
    ConflictingEvidence,
    QuoteUnavailable,
    InvalidQuote,
    StaleQuote,
    WrongCurrency,
    WrongScope,
    WrongService,
    MissingUsageInterval,
    InvalidUsagePeriod,
    InvalidQuoteUnit,
    FractionalCentQuote,
    InvalidPolicy,
    BatchTooLarge,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    Unpriced(NotAssessedReason),
    Retained,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_cleanup_spec()))]
pub fn policy_cleanup() -> PolicyRow {
    PolicyRow {
        check: CheckId::SandboxStackExpiredCleanup,
        expiry_days: 90,
        min_savings_cents: 1000,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_retained_spec()))]
pub fn policy_retained() -> PolicyRow {
    PolicyRow {
        check: CheckId::SandboxStackExpiredRetained,
        expiry_days: 90,
        min_savings_cents: 1000,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (!protected)))]
#[cfg_attr(flux, flux::sig(fn(protected: bool[@is_protected]) -> bool[!is_protected]))]
const fn cleanup_allowed(protected: bool) -> bool {
    #[cfg(inventory_verus)]
    {
        !protected
    }
    #[cfg(not(inventory_verus))]
    {
        flux_core::cleanup_is_allowed(protected)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_classification_spec(cost, threshold)))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    #[cfg(inventory_verus)]
    let reaches_threshold = cost > 0 && cost >= threshold;
    #[cfg(not(inventory_verus))]
    let reaches_threshold = flux_core::savings_reaches_threshold(cost, threshold);
    if reaches_threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

#[cfg(any(test, inventory_verus))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, ev.monthly_cost_cents, policy)))]
pub fn classify(check: CheckId, ev: StackEvidence, policy: PolicyRow) -> Classification {
    classify_core(check, ev, ev.monthly_cost_cents, policy)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, monthly_cost_cents, policy)))]
fn classify_core(
    check: CheckId,
    ev: StackEvidence,
    monthly_cost_cents: Option<i128>,
    policy: PolicyRow,
) -> Classification {
    match ev.environment {
        None => Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag),
        Some(Environment::Production) => Classification::NotEligible,
        Some(Environment::Sandbox) => match ev.status {
            None => Classification::NotAssessed(NotAssessedReason::MissingStatus),
            Some(status) if !status.is_terminal() => Classification::NotEligible,
            Some(_) => match ev.age_days {
                None => Classification::NotAssessed(NotAssessedReason::MissingLastUpdate),
                Some(age) if age < 0 => Classification::NotAssessed(NotAssessedReason::InvalidAge),
                Some(age) if !age_reaches_lookback(age, policy.expiry_days) => {
                    Classification::NotEligible
                }
                Some(_) => match check {
                    CheckId::SandboxStackExpiredCleanup => match ev.retention_protected {
                        Some(protected) => {
                            if cleanup_allowed(protected) {
                                match monthly_cost_cents {
                                    None => {
                                        Classification::Unpriced(NotAssessedReason::MissingCost)
                                    }
                                    Some(cost) if cost < 0 => {
                                        Classification::NotAssessed(NotAssessedReason::InvalidCost)
                                    }
                                    Some(cost) => {
                                        threshold_classification(cost, policy.min_savings_cents)
                                    }
                                }
                            } else {
                                Classification::NotEligible
                            }
                        }
                        None => Classification::NotAssessed(NotAssessedReason::MissingProtection),
                    },
                    CheckId::SandboxStackExpiredRetained => match ev.retention_protected {
                        Some(true) => Classification::Retained,
                        None => Classification::NotAssessed(NotAssessedReason::MissingProtection),
                        Some(false) => Classification::NotEligible,
                    },
                },
            },
        },
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthlyUsage {
    quantity: crate::prices::p01::UsageQuantity,
    start: crate::prices::p02::PriceInstant,
    end: crate::prices::p02::PriceInstant,
}

#[cfg(not(inventory_verus))]
impl MonthlyUsage {
    pub const fn quantity(self) -> crate::prices::p01::UsageQuantity {
        self.quantity
    }

    pub const fn end(self) -> crate::prices::p02::PriceInstant {
        self.end
    }

    pub const fn start(self) -> crate::prices::p02::PriceInstant {
        self.start
    }

    pub fn new(
        quantity: crate::prices::p01::UsageQuantity,
        start: crate::prices::p02::PriceInstant,
        end: crate::prices::p02::PriceInstant,
    ) -> Result<Self, NotAssessedReason> {
        if !is_calendar_month(start, end) {
            return Err(NotAssessedReason::InvalidUsagePeriod);
        }
        Ok(Self {
            quantity,
            start,
            end,
        })
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackPriceEvidence<'a> {
    pub stack_id: &'a str,
    pub resource_id: &'a str,
    pub resource_service: &'a str,
    pub resource_service_code: &'a str,
    pub index: &'a crate::prices::p02::PriceIndex,
    pub region: &'a inventory_core::inventory::Region,
    pub service_code: &'a str,
    pub sku: &'a str,
    pub dimension_code: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
    pub term_attributes: &'a [(&'a str, &'a str)],
    pub applicable_to: &'a [&'a str],
    pub monthly_usage: Option<MonthlyUsage>,
    pub assessment_at: crate::prices::p02::PriceInstant,
    pub currency: crate::prices::p01::Currency,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct Record<'a> {
    pub subject: i128,
    pub stack_id: &'a str,
    pub resource_id: &'a str,
    pub resource_service: &'a str,
    pub resource_service_code: &'a str,
    pub resource_sku: &'a str,
    pub resource_dimension_code: &'a str,
    pub resource_dimensions: &'a [(&'a str, &'a str)],
    pub evidence: StackEvidence,
    pub membership: Option<StackResourceMembership<'a>>,
    pub stack_inventory: StackResourceInventory<'a>,
    pub price: Option<StackPriceEvidence<'a>>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackResourceMembership<'a> {
    pub stack_id: &'a str,
    pub resource_id: &'a str,
    pub scope_complete: bool,
    pub relationship_verified: bool,
}

/// Evidence required to assess a stack-level expiry check. A complete inventory
/// includes every resource in the stack and observed owner-exemption state.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackResourceInventory<'a> {
    pub stack_id: &'a str,
    pub resource_ids: &'a [&'a str],
    pub resource_evidence: InventoryCompleteness,
    pub owner_evidence: OwnerEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryCompleteness {
    Missing,
    Incomplete,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerEvidence {
    Missing,
    Incomplete,
    Complete { exempt: bool },
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub subject: i128,
    pub stack_id: &'a str,
    pub resource_id: &'a str,
    pub check: CheckId,
    pub classification: Classification,
}

#[cfg(not(inventory_verus))]
const MAX_PRICE_AGE_DAYS: i64 = 31;

#[cfg(not(inventory_verus))]
fn ordinal_day(date: crate::prices::p01::PriceDate) -> Option<i64> {
    let year = i64::from(date.year()).checked_sub(i64::from(date.month() <= 2))?;
    let month = i64::from(date.month());
    let day = i64::from(date.day());
    let era = year.div_euclid(400);
    let year_of_era = year.checked_sub(era.checked_mul(400)?)?;
    let adjusted_month = month.checked_add(if month > 2 { -3 } else { 9 })?;
    let day_of_year = 153i64
        .checked_mul(adjusted_month)?
        .checked_add(2)?
        .checked_div(5)?
        .checked_add(day)?
        .checked_sub(1)?;
    let day_of_era = year_of_era
        .checked_mul(365)?
        .checked_add(year_of_era / 4)?
        .checked_sub(year_of_era / 100)?
        .checked_add(day_of_year)?;
    era.checked_mul(146_097)?.checked_add(day_of_era)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (
    start.1 >= 1 && start.1 <= 12
    && end.1 >= 1 && end.1 <= 12
    && start.2 == 1 && end.2 == 1
    && start.3 == 0 && end.3 == 0
    && if start.1 < 12 {
        end.0 == start.0 && end.1 == start.1 + 1
    } else {
        start.1 == 12 && end.1 == 1
            && end.0 > start.0 && end.0 - start.0 == 1
    }
)))]
pub(crate) fn monthly_interval_bounds_valid(
    start: (u32, u32, u32, u32),
    end: (u32, u32, u32, u32),
) -> bool {
    #[cfg(inventory_verus)]
    let consecutive = if start.1 < 12 {
        end.0 == start.0 && end.1 == start.1 + 1
    } else {
        start.1 == 12 && end.1 == 1 && end.0 > start.0 && end.0 - start.0 == 1
    };
    #[cfg(not(inventory_verus))]
    let consecutive = if start.1 < 12 {
        end.0 == start.0 && start.1.checked_add(1) == Some(end.1)
    } else {
        start.1 == 12 && end.1 == 1 && end.0 > start.0 && end.0.checked_sub(start.0) == Some(1)
    };
    (1..=12).contains(&start.1)
        && (1..=12).contains(&end.1)
        && start.2 == 1
        && end.2 == 1
        && start.3 == 0
        && end.3 == 0
        && consecutive
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (
    end_day < assessment_day
        || (end_day == assessment_day && end_second <= assessment_second)
)))]
#[cfg_attr(flux, flux::sig(fn(end_day: i128[@ed], end_second: i128[@es], assessment_day: i128[@ad], assessment_second: i128[@asec]) -> bool[ed < ad || (ed == ad && es <= asec)]))]
pub(crate) fn monthly_interval_end_not_after_assessment(
    end_day: i128,
    end_second: i128,
    assessment_day: i128,
    assessment_second: i128,
) -> bool {
    #[cfg(inventory_verus)]
    {
        end_day < assessment_day || (end_day == assessment_day && end_second <= assessment_second)
    }
    #[cfg(not(inventory_verus))]
    {
        flux_core::interval_end_not_after_assessment(
            end_day,
            end_second,
            assessment_day,
            assessment_second,
        )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (age_days >= lookback_days)))]
const fn age_reaches_lookback(age_days: i128, lookback_days: i128) -> bool {
    #[cfg(inventory_verus)]
    {
        age_days >= lookback_days
    }
    #[cfg(not(inventory_verus))]
    {
        flux_core::age_reaches_lookback(age_days, lookback_days)
    }
}

#[cfg(not(inventory_verus))]
fn is_calendar_month(
    start: crate::prices::p02::PriceInstant,
    end: crate::prices::p02::PriceInstant,
) -> bool {
    let start_date = start.date();
    let end_date = end.date();
    monthly_interval_bounds_valid(
        (
            u32::from(start_date.year()),
            u32::from(start_date.month()),
            u32::from(start_date.day()),
            start.second_of_day(),
        ),
        (
            u32::from(end_date.year()),
            u32::from(end_date.month()),
            u32::from(end_date.day()),
            end.second_of_day(),
        ),
    )
}

#[cfg(not(inventory_verus))]
fn arn_scope(value: &str) -> Option<(&str, &str, &str, &str, &str)> {
    let mut parts = value.splitn(6, ':');
    let (Some("arn"), Some(partition), Some(service), Some(region), Some(account), Some(resource)) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return None;
    };
    if service == "cloudformation" && !resource.starts_with("stack/") {
        return None;
    }
    if !matches!(partition, "aws" | "aws-us-gov" | "aws-cn")
        || region.is_empty()
        || account.len() != 12
        || !account.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some((partition, service, region, account, resource))
}

#[cfg(not(inventory_verus))]
fn quote_scope_matches(quote: StackPriceEvidence<'_>, record: Record<'_>) -> bool {
    let Some((stack_partition, "cloudformation", stack_region, stack_account, _)) =
        arn_scope(quote.stack_id)
    else {
        return false;
    };
    let Some((resource_partition, resource_service, resource_region, resource_account, _)) =
        arn_scope(quote.resource_id)
    else {
        return false;
    };
    let Some(membership) = record.membership else {
        return false;
    };
    membership.scope_complete
        && membership.relationship_verified
        && membership.stack_id == record.stack_id
        && membership.resource_id == record.resource_id
        && quote.stack_id == record.stack_id
        && quote.resource_id == record.resource_id
        && quote.resource_service == record.resource_service
        && quote.resource_service_code == record.resource_service_code
        && quote.sku == record.resource_sku
        && quote.dimension_code == record.resource_dimension_code
        && quote.dimensions == record.resource_dimensions
        && resource_service == record.resource_service
        && stack_partition == "aws"
        && stack_partition == resource_partition
        && stack_region == resource_region
        && stack_account == resource_account
        && resource_region == quote.region.as_str()
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(amount: i128[@scaled_amount]) -> Result<i128, NotAssessedReason>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    amount >= 0 && amount % 100_000_000 == 0 ==> result == Ok::<i128, NotAssessedReason>((amount / 100_000_000) as i128),
    amount < 0 ==> result == Err::<i128, NotAssessedReason>(NotAssessedReason::InvalidQuote),
    amount >= 0 && amount % 100_000_000 != 0 ==> result == Err::<i128, NotAssessedReason>(NotAssessedReason::FractionalCentQuote),
))]
pub(crate) fn price_amount_to_monthly_cents(amount: i128) -> Result<i128, NotAssessedReason> {
    if amount < 0 {
        return Err(NotAssessedReason::InvalidQuote);
    }
    #[cfg(inventory_verus)]
    let exact_cents = amount >= 0 && amount % 100_000_000 == 0;
    #[cfg(not(inventory_verus))]
    let exact_cents = flux_core::scaled_amount_is_exact_cents(amount);
    if !exact_cents {
        return Err(NotAssessedReason::FractionalCentQuote);
    }
    #[cfg(inventory_verus)]
    let cents = amount / 100_000_000;
    #[cfg(not(inventory_verus))]
    let cents = flux_core::scaled_amount_to_cents(amount);
    Ok(cents)
}

#[cfg(not(inventory_verus))]
fn quoted_monthly_cost_cents(quote: StackPriceEvidence<'_>) -> Result<i128, NotAssessedReason> {
    use crate::prices::{
        p01::{Currency, Unit},
        quote::{
            ItemPricingError, ItemRateError, ItemRateQuery, RateCandidate, UnpricedReason,
            price_item_quantity,
        },
    };
    if quote.index.partition() != inventory_fleet_core::Partition::Aws
        || quote.index.region() != quote.region
    {
        return Err(NotAssessedReason::WrongScope);
    }
    if !quote
        .dimensions
        .iter()
        .any(|(key, value)| *key == "servicecode" && *value == quote.service_code)
    {
        return Err(NotAssessedReason::WrongService);
    }
    if !quote
        .dimensions
        .iter()
        .any(|(key, value)| *key == "regionCode" && *value == quote.region.as_str())
    {
        return Err(NotAssessedReason::WrongScope);
    }
    if quote.currency != Currency::USD {
        return Err(NotAssessedReason::WrongCurrency);
    }
    let publication_at =
        crate::prices::p02::PriceInstant::parse(quote.index.publication_timestamp())
            .map_err(|_| NotAssessedReason::StaleQuote)?;
    if publication_at > quote.assessment_at {
        return Err(NotAssessedReason::StaleQuote);
    }
    let Some(quote_age) = ordinal_day(quote.assessment_at.date())
        .zip(ordinal_day(publication_at.date()))
        .and_then(|(assessment, source)| assessment.checked_sub(source))
    else {
        return Err(NotAssessedReason::StaleQuote);
    };
    if !(0..=MAX_PRICE_AGE_DAYS).contains(&quote_age) {
        return Err(NotAssessedReason::StaleQuote);
    }
    let Some(monthly_usage) = quote.monthly_usage else {
        return Err(NotAssessedReason::MissingUsageInterval);
    };
    let interval_end_date = monthly_usage.end.date();
    let assessment_date = quote.assessment_at.date();
    if !is_calendar_month(monthly_usage.start, monthly_usage.end)
        || !monthly_interval_end_not_after_assessment(
            i128::from(
                ordinal_day(interval_end_date).ok_or(NotAssessedReason::InvalidUsagePeriod)?,
            ),
            i128::from(monthly_usage.end.second_of_day()),
            i128::from(ordinal_day(assessment_date).ok_or(NotAssessedReason::InvalidUsagePeriod)?),
            i128::from(quote.assessment_at.second_of_day()),
        )
    {
        return Err(NotAssessedReason::InvalidUsagePeriod);
    }
    let monthly_quantity = monthly_usage.quantity;
    if monthly_quantity.unit() == Unit::FixedFee {
        return Err(NotAssessedReason::InvalidQuoteUnit);
    }
    if monthly_quantity.amount().scaled_units() <= 0 {
        return Err(NotAssessedReason::InvalidQuote);
    }
    let candidate = [RateCandidate {
        sku: quote.sku,
        dimension_code: quote.dimension_code,
    }];
    let query = ItemRateQuery {
        partition: inventory_fleet_core::Partition::Aws,
        region: quote.region,
        service_code: quote.service_code,
        dimensions: quote.dimensions,
        candidates: &candidate,
        term_attributes: quote.term_attributes,
        applicable_to: quote.applicable_to,
        term_type: "OnDemand",
        currency: quote.currency,
        at: quote.assessment_at,
        tier: 0,
    };
    let priced =
        price_item_quantity(quote.index, query, monthly_quantity).map_err(|error| match error {
            ItemPricingError::Selection(ItemRateError::Unpriced(
                UnpricedReason::CurrencyAbsent,
            )) => NotAssessedReason::WrongCurrency,
            ItemPricingError::Selection(ItemRateError::Unpriced(
                UnpricedReason::EffectiveDateAbsent,
            )) => NotAssessedReason::StaleQuote,
            ItemPricingError::Selection(ItemRateError::Unpriced(_)) => {
                NotAssessedReason::QuoteUnavailable
            }
            ItemPricingError::Selection(
                ItemRateError::PartitionMismatch | ItemRateError::RegionAbsent,
            ) => NotAssessedReason::WrongScope,
            ItemPricingError::Selection(ItemRateError::UnitMismatch) => {
                NotAssessedReason::InvalidQuoteUnit
            }
            _ => NotAssessedReason::InvalidQuote,
        })?;
    let Some(age) = ordinal_day(quote.assessment_at.date())
        .zip(ordinal_day(publication_at.date()))
        .and_then(|(quoted, source)| quoted.checked_sub(source))
    else {
        return Err(NotAssessedReason::StaleQuote);
    };
    if !(0..=MAX_PRICE_AGE_DAYS).contains(&age) {
        return Err(NotAssessedReason::StaleQuote);
    }
    if priced.priced().amount().currency() != quote.currency {
        return Err(NotAssessedReason::WrongCurrency);
    }
    price_amount_to_monthly_cents(priced.priced().amount().scaled_units())
}

#[cfg(not(inventory_verus))]
pub fn assess<'a>(records: &[Record<'a>]) -> Vec<Assessment<'a>> {
    assess_table(records, &PolicyRow::TABLE)
}

#[cfg(not(inventory_verus))]
pub const MAX_RECORDS: usize = 10_000;

#[cfg(not(inventory_verus))]
fn eligible_stack(evidence: StackEvidence) -> bool {
    PolicyRow::TABLE
        .iter()
        .any(|row| classify_core(row.check, evidence, None, *row) != Classification::NotEligible)
}

#[cfg(not(inventory_verus))]
fn stack_inventory_is_complete(record: &Record<'_>) -> bool {
    let inventory = record.stack_inventory;
    inventory.stack_id == record.stack_id
        && inventory.resource_evidence == InventoryCompleteness::Complete
        && matches!(
            inventory.owner_evidence,
            OwnerEvidence::Complete { exempt: false }
        )
        && inventory.resource_ids.contains(&record.resource_id)
}

#[cfg(not(inventory_verus))]
pub fn assess_table<'a>(records: &[Record<'a>], policy: &[PolicyRow]) -> Vec<Assessment<'a>> {
    use std::collections::HashMap;

    let too_many_records = records.len() > MAX_RECORDS;
    let eligible_subjects = if too_many_records {
        0
    } else {
        records
            .iter()
            .filter(|record| eligible_stack(record.evidence))
            .count()
    };
    let invalid_policy = too_many_records
        || policy.iter().enumerate().any(|(index, row)| {
            row.expiry_days <= 0
                || row.min_savings_cents <= 0
                || policy
                    .iter()
                    .take(index)
                    .any(|prior| prior.check == row.check)
        });
    let mut grouped: Vec<(&Record<'_>, bool)> = Vec::new();
    let mut positions: HashMap<i128, usize> = HashMap::new();
    grouped.reserve(eligible_subjects);
    positions.reserve(eligible_subjects);
    for record in records {
        match positions.get(&record.subject).copied() {
            Some(index) => {
                let Some((first, conflicted)) = grouped.get_mut(index) else {
                    let recovered_index = grouped.len();
                    positions.insert(record.subject, recovered_index);
                    grouped.push((record, false));
                    continue;
                };
                if first.stack_id != record.stack_id
                    || first.resource_id != record.resource_id
                    || first.resource_service != record.resource_service
                    || first.resource_service_code != record.resource_service_code
                    || first.resource_sku != record.resource_sku
                    || first.resource_dimension_code != record.resource_dimension_code
                    || first.resource_dimensions != record.resource_dimensions
                    || first.evidence != record.evidence
                    || first.membership != record.membership
                    || first.stack_inventory != record.stack_inventory
                    || first.price != record.price
                {
                    *conflicted = true;
                }
            }
            None => {
                let index = grouped.len();
                positions.insert(record.subject, index);
                grouped.push((record, false));
            }
        }
    }

    let mut out = Vec::new();
    let mut emitted_checks = Vec::new();
    out.reserve(grouped.len().saturating_mul(policy.len()));
    emitted_checks.reserve(policy.len());
    for row in policy {
        if emitted_checks.contains(&row.check) {
            continue;
        }
        emitted_checks.push(row.check);
        for (first, conflicting) in grouped.iter().take(MAX_RECORDS) {
            let classification = if invalid_policy {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if *conflicting {
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            } else if !stack_inventory_is_complete(first) {
                match first.stack_inventory {
                    inventory if inventory.resource_evidence == InventoryCompleteness::Missing => {
                        Classification::NotAssessed(
                            NotAssessedReason::MissingStackResourceInventory,
                        )
                    }
                    inventory
                        if inventory.resource_evidence == InventoryCompleteness::Incomplete =>
                    {
                        Classification::NotAssessed(
                            NotAssessedReason::IncompleteStackResourceInventory,
                        )
                    }
                    inventory if inventory.owner_evidence == OwnerEvidence::Missing => {
                        Classification::NotAssessed(NotAssessedReason::MissingStackOwnerEvidence)
                    }
                    inventory if inventory.owner_evidence == OwnerEvidence::Incomplete => {
                        Classification::NotAssessed(
                            NotAssessedReason::IncompleteStackOwnerInventory,
                        )
                    }
                    inventory
                        if inventory.owner_evidence == OwnerEvidence::Complete { exempt: true } =>
                    {
                        Classification::NotAssessed(NotAssessedReason::OwnerExempt)
                    }
                    _ => Classification::NotAssessed(NotAssessedReason::WrongScope),
                }
            } else if row.check == CheckId::SandboxStackExpiredCleanup {
                let no_price = classify_core(row.check, first.evidence, None, *row);
                if no_price != Classification::Unpriced(NotAssessedReason::MissingCost) {
                    no_price
                } else {
                    let quoted = match first.price {
                        None => Err(NotAssessedReason::QuoteUnavailable),
                        Some(quote)
                            if quote.resource_service != first.resource_service
                                || quote.resource_service_code != first.resource_service_code
                                || quote.service_code != first.resource_service_code =>
                        {
                            Err(NotAssessedReason::WrongService)
                        }
                        Some(quote) if !quote_scope_matches(quote, **first) => {
                            Err(NotAssessedReason::WrongScope)
                        }
                        Some(quote) => quoted_monthly_cost_cents(quote),
                    };
                    match quoted {
                        Ok(cost) => classify_core(row.check, first.evidence, Some(cost), *row),
                        Err(NotAssessedReason::MissingCost) => {
                            Classification::Unpriced(NotAssessedReason::MissingCost)
                        }
                        Err(NotAssessedReason::QuoteUnavailable) => {
                            Classification::NotAssessed(NotAssessedReason::QuoteUnavailable)
                        }
                        Err(reason) => Classification::NotAssessed(reason),
                    }
                }
            } else {
                classify_core(row.check, first.evidence, None, *row)
            };
            if classification != Classification::NotEligible {
                out.push(Assessment {
                    subject: first.subject,
                    stack_id: first.stack_id,
                    resource_id: first.resource_id,
                    check: row.check,
                    classification,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
    use crate::prices::p02::{PriceInstant, ingest_offer_file};
    use inventory_core::inventory::Region;
    use inventory_fleet_core::Partition;
    use serde_json::{Map, json};
    use std::sync::LazyLock;

    const AGE: i128 = 120;
    const COST: i128 = 2500;
    const REGION: &str = "us-east-1";
    const SERVICE: &str = "AWSLambda";
    const SKU: &str = "SYNTHETIC-LAMBDA-REQUESTS";
    const DIMENSION: &str = "SYNTHETIC-LAMBDA-REQUESTS.RATE.SharedRate";
    const QUOTE_AT: &str = "2026-12-02T00:00:00Z";
    const TERM_ATTRIBUTES: [(&str, &str); 0] = [];
    const APPLICABLE_TO: [&str; 0] = [];
    const RESOURCE_DIMENSIONS: [(&str, &str); 3] = [
        ("location", "US East (N. Virginia)"),
        ("regionCode", REGION),
        ("servicecode", SERVICE),
    ];

    static PRICE_FIXTURE: LazyLock<(crate::prices::p02::PriceIndex, Region)> =
        LazyLock::new(|| {
            let mut currencies = Map::new();
            currencies.insert("USD".to_owned(), json!("0.000001"));
            let offer = fixture(serde_json::to_vec(&json!({
                "formatVersion": "v1.0",
                "publicationDate": "2026-12-01T00:00:00Z",
                "products": {
                    (SKU): {
                        "sku": SKU,
                        "attributes": {
                            "location": "US East (N. Virginia)",
                            "regionCode": REGION,
                            "servicecode": SERVICE
                        }
                    }
                },
                "terms": {"OnDemand": {
                    (SKU): {
                        "SYNTHETIC-LAMBDA-REQUESTS.RATE": {
                            "sku": SKU,
                            "offerTermCode": "RATE",
                            "effectiveDate": "2026-12-01T00:00:00Z",
                            "termAttributes": {},
                            "priceDimensions": {
                                (DIMENSION): {
                                    "rateCode": DIMENSION,
                                    "description": "Synthetic fixture only: Lambda request rate",
                                    "unit": "Requests",
                                    "beginRange": "0",
                                    "endRange": "Inf",
                                    "appliesTo": [],
                                    "pricePerUnit": currencies
                                }
                            }
                        }
                    }
                }}
            })));
            let region = fixture(Region::parse(REGION));
            let index = fixture(ingest_offer_file(Partition::Aws, region.clone(), &offer));
            (index, region)
        });

    fn fixture<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
        assert!(
            result.is_ok(),
            "fixture creation failed: {:?}",
            result.as_ref().err()
        );
        match result {
            Ok(value) => value,
            Err(_) => std::process::abort(),
        }
    }

    fn price_fixture() -> (&'static crate::prices::p02::PriceIndex, &'static Region) {
        (&PRICE_FIXTURE.0, &PRICE_FIXTURE.1)
    }

    fn priced_evidence() -> StackPriceEvidence<'static> {
        let (index, region) = price_fixture();
        StackPriceEvidence {
            stack_id: "arn:aws:cloudformation:us-east-1:123456789012:stack/sandbox/stack-001",
            resource_id: "arn:aws:lambda:us-east-1:123456789012:function:sandbox-handler",
            resource_service: "lambda",
            resource_service_code: SERVICE,
            index,
            region,
            service_code: SERVICE,
            sku: SKU,
            dimension_code: DIMENSION,
            dimensions: &RESOURCE_DIMENSIONS,
            term_attributes: &TERM_ATTRIBUTES,
            applicable_to: &APPLICABLE_TO,
            monthly_usage: Some(fixture(MonthlyUsage::new(
                fixture(UsageQuantity::new(
                    Unit::Requests,
                    fixture(DecimalScaled::parse("25000000")),
                )),
                fixture(PriceInstant::parse("2026-11-01T00:00:00Z")),
                fixture(PriceInstant::parse("2026-12-01T00:00:00Z")),
            ))),
            assessment_at: fixture(PriceInstant::parse(QUOTE_AT)),
            currency: fixture(Currency::parse("USD")),
        }
    }

    fn sandbox_expired(protected: Option<bool>, cost: Option<i128>) -> StackEvidence {
        StackEvidence {
            environment: Some(Environment::Sandbox),
            status: Some(StackState::UpdateComplete),
            age_days: Some(AGE),
            retention_protected: protected,
            monthly_cost_cents: cost,
        }
    }

    fn first<T>(items: &[T]) -> &T {
        match items.first() {
            Some(item) => item,
            None => panic!("expected at least one assessment"),
        }
    }

    fn second<T>(items: &[T]) -> &T {
        match items.get(1) {
            Some(item) => item,
            None => panic!("expected at least two assessments"),
        }
    }

    fn record(subject: i128, evidence: StackEvidence) -> Record<'static> {
        Record {
            subject,
            stack_id: "arn:aws:cloudformation:us-east-1:123456789012:stack/sandbox/stack-001",
            resource_id: "arn:aws:lambda:us-east-1:123456789012:function:sandbox-handler",
            resource_service: "lambda",
            resource_service_code: "AWSLambda",
            resource_sku: "SYNTHETIC-LAMBDA-REQUESTS",
            resource_dimension_code: "SYNTHETIC-LAMBDA-REQUESTS.RATE.SharedRate",
            resource_dimensions: &RESOURCE_DIMENSIONS,
            evidence,
            membership: Some(StackResourceMembership {
                stack_id: "arn:aws:cloudformation:us-east-1:123456789012:stack/sandbox/stack-001",
                resource_id: "arn:aws:lambda:us-east-1:123456789012:function:sandbox-handler",
                scope_complete: true,
                relationship_verified: true,
            }),
            stack_inventory: StackResourceInventory {
                stack_id: "arn:aws:cloudformation:us-east-1:123456789012:stack/sandbox/stack-001",
                resource_ids: &["arn:aws:lambda:us-east-1:123456789012:function:sandbox-handler"],
                resource_evidence: InventoryCompleteness::Complete,
                owner_evidence: OwnerEvidence::Complete { exempt: false },
            },
            price: if evidence.monthly_cost_cents.is_some() {
                Some(priced_evidence())
            } else {
                None
            },
        }
    }

    #[test]
    fn expired_unprotected_priced_by_cleanup_id_only() {
        let rec = record(1, sandbox_expired(Some(false), Some(COST)));
        let items = assess_table(&[rec], &PolicyRow::TABLE);
        assert_eq!(items.len(), 1);
        assert_eq!(first(&items).subject, 1);
        assert_eq!(first(&items).check, CheckId::SandboxStackExpiredCleanup);
        assert_eq!(
            first(&items).classification,
            Classification::Priced {
                monthly_savings: COST
            }
        );
    }

    #[test]
    fn expired_protected_retained_by_retained_id_only() {
        let rec = record(1, sandbox_expired(Some(true), Some(COST)));
        let items = assess_table(&[rec], &PolicyRow::TABLE);
        assert_eq!(items.len(), 1);
        assert_eq!(first(&items).check, CheckId::SandboxStackExpiredRetained);
        assert_eq!(first(&items).classification, Classification::Retained);
    }

    #[test]
    fn expired_without_quote_is_not_assessed() {
        let rec = record(1, sandbox_expired(Some(false), None));
        let items = assess_table(&[rec], &PolicyRow::TABLE);
        assert_eq!(items.len(), 1);
        assert_eq!(
            first(&items).classification,
            Classification::NotAssessed(NotAssessedReason::QuoteUnavailable)
        );
    }

    #[test]
    fn threshold_exact_equality_prices() {
        assert_eq!(
            threshold_classification(1000, 1000),
            Classification::Priced {
                monthly_savings: 1000
            }
        );
    }

    #[test]
    fn threshold_one_below_does_not_price() {
        assert_eq!(
            threshold_classification(999, 1000),
            Classification::BelowThreshold { monthly_cost: 999 }
        );
    }

    #[test]
    fn threshold_one_above_prices() {
        assert_eq!(
            threshold_classification(1001, 1000),
            Classification::Priced {
                monthly_savings: 1001
            }
        );
    }

    #[test]
    fn zero_cost_is_below_threshold_not_priced() {
        assert_eq!(
            threshold_classification(0, 1000),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
    }

    #[test]
    fn age_exactly_at_lookback_is_expired() {
        let ev = StackEvidence {
            age_days: Some(90),
            ..sandbox_expired(Some(false), Some(COST))
        };
        assert_eq!(
            classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
            Classification::Priced {
                monthly_savings: COST
            }
        );
    }

    #[test]
    fn age_one_below_lookback_does_not_match() {
        let ev = StackEvidence {
            age_days: Some(89),
            ..sandbox_expired(Some(false), Some(COST))
        };
        assert_eq!(
            classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
            Classification::NotEligible
        );
    }

    #[test]
    fn production_stack_is_not_eligible() {
        let ev = StackEvidence {
            environment: Some(Environment::Production),
            ..sandbox_expired(Some(false), Some(COST))
        };
        for row in PolicyRow::TABLE {
            assert_eq!(classify(row.check, ev, row), Classification::NotEligible);
        }
    }

    #[test]
    fn in_progress_stack_is_not_eligible() {
        let ev = StackEvidence {
            status: Some(StackState::InProgress),
            ..sandbox_expired(Some(false), Some(COST))
        };
        for row in PolicyRow::TABLE {
            assert_eq!(classify(row.check, ev, row), Classification::NotEligible);
        }
    }

    #[test]
    fn deleted_stack_is_not_eligible() {
        let ev = StackEvidence {
            status: Some(StackState::Deleted),
            ..sandbox_expired(Some(false), Some(COST))
        };
        for row in PolicyRow::TABLE {
            assert_eq!(classify(row.check, ev, row), Classification::NotEligible);
        }
    }

    #[test]
    fn failed_terminal_states_are_eligible() {
        for status in [
            StackState::CreateFailed,
            StackState::RollbackFailed,
            StackState::UpdateFailed,
        ] {
            let ev = StackEvidence {
                status: Some(status),
                ..sandbox_expired(Some(false), Some(COST))
            };
            assert_eq!(
                classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
                Classification::Priced {
                    monthly_savings: COST
                }
            );
        }
    }

    #[test]
    fn missing_protection_is_not_assessed() {
        let ev = StackEvidence {
            retention_protected: None,
            ..sandbox_expired(Some(false), Some(COST))
        };
        assert_eq!(
            classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
            Classification::NotAssessed(NotAssessedReason::MissingProtection)
        );
        assert_eq!(
            classify(
                CheckId::SandboxStackExpiredRetained,
                ev,
                PolicyRow::RETAINED
            ),
            Classification::NotAssessed(NotAssessedReason::MissingProtection)
        );
    }

    #[test]
    fn missing_environment_tag_is_not_assessed() {
        let ev = StackEvidence {
            environment: None,
            ..sandbox_expired(Some(false), Some(COST))
        };
        for row in PolicyRow::TABLE {
            assert_eq!(
                classify(row.check, ev, row),
                Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag)
            );
        }
    }

    #[test]
    fn missing_status_is_not_assessed() {
        let ev = StackEvidence {
            status: None,
            ..sandbox_expired(Some(false), Some(COST))
        };
        for row in PolicyRow::TABLE {
            assert_eq!(
                classify(row.check, ev, row),
                Classification::NotAssessed(NotAssessedReason::MissingStatus)
            );
        }
    }

    #[test]
    fn missing_last_update_is_not_assessed() {
        let ev = StackEvidence {
            age_days: None,
            ..sandbox_expired(Some(false), Some(COST))
        };
        for row in PolicyRow::TABLE {
            assert_eq!(
                classify(row.check, ev, row),
                Classification::NotAssessed(NotAssessedReason::MissingLastUpdate)
            );
        }
    }

    #[test]
    fn negative_age_is_invalid() {
        let ev = StackEvidence {
            age_days: Some(-1),
            ..sandbox_expired(Some(false), Some(COST))
        };
        for row in PolicyRow::TABLE {
            assert_eq!(
                classify(row.check, ev, row),
                Classification::NotAssessed(NotAssessedReason::InvalidAge)
            );
        }
    }

    #[test]
    fn negative_cost_is_invalid_not_savings() {
        let ev = sandbox_expired(Some(false), Some(-500));
        assert_eq!(
            classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
            Classification::NotAssessed(NotAssessedReason::InvalidCost)
        );
    }

    #[test]
    fn protection_blocks_cleanup_id_but_retained_id_owns_finding() {
        let ev = sandbox_expired(Some(true), Some(COST));
        assert_eq!(
            classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::SandboxStackExpiredRetained,
                ev,
                PolicyRow::RETAINED
            ),
            Classification::Retained
        );
    }

    #[test]
    fn valid_then_rejected_then_recovered() {
        let policy = PolicyRow::TABLE;
        let good = record(7, sandbox_expired(Some(false), Some(COST)));
        let items = assess_table(std::slice::from_ref(&good), &policy);
        assert_eq!(
            items,
            vec![Assessment {
                subject: 7,
                stack_id: good.stack_id,
                resource_id: good.resource_id,
                check: CheckId::SandboxStackExpiredCleanup,
                classification: Classification::Priced {
                    monthly_savings: COST
                },
            }]
        );
        let broken = StackEvidence {
            status: None,
            ..good.evidence
        };
        let items = assess_table(&[record(7, broken)], &policy);
        assert_eq!(
            items,
            vec![
                Assessment {
                    subject: 7,
                    stack_id: good.stack_id,
                    resource_id: good.resource_id,
                    check: CheckId::SandboxStackExpiredCleanup,
                    classification: Classification::NotAssessed(NotAssessedReason::MissingStatus),
                },
                Assessment {
                    subject: 7,
                    stack_id: good.stack_id,
                    resource_id: good.resource_id,
                    check: CheckId::SandboxStackExpiredRetained,
                    classification: Classification::NotAssessed(NotAssessedReason::MissingStatus),
                },
            ]
        );
        let items = assess_table(&[good], &policy);
        assert_eq!(
            items,
            vec![Assessment {
                subject: 7,
                stack_id: good.stack_id,
                resource_id: good.resource_id,
                check: CheckId::SandboxStackExpiredCleanup,
                classification: Classification::Priced {
                    monthly_savings: COST
                },
            }]
        );
    }

    #[test]
    fn duplicate_identical_evidence_collapses_to_one_item() {
        let rec = record(3, sandbox_expired(Some(false), Some(COST)));
        let items = assess_table(&[rec, rec, rec], &PolicyRow::TABLE);
        assert_eq!(items.len(), 1);
        assert_eq!(
            first(&items).classification,
            Classification::Priced {
                monthly_savings: COST
            }
        );
    }

    #[test]
    fn conflicting_evidence_never_resolves_first_wins() {
        let a = record(3, sandbox_expired(Some(false), Some(COST)));
        let b = record(3, sandbox_expired(Some(true), Some(COST)));
        let items = assess_table(&[a, b], &PolicyRow::TABLE);
        assert_eq!(items.len(), 2);
        for item in &items {
            assert_eq!(
                item.classification,
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            );
        }
        let items = assess_table(&[b, a], &PolicyRow::TABLE);
        assert_eq!(items.len(), 2);
        for item in &items {
            assert_eq!(
                item.classification,
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            );
        }
    }

    #[test]
    fn distinct_subjects_each_emit_only_their_own_id() {
        let unprotected = record(1, sandbox_expired(Some(false), Some(COST)));
        let protected = record(2, sandbox_expired(Some(true), Some(COST)));
        let items = assess_table(&[unprotected, protected], &PolicyRow::TABLE);
        assert_eq!(items.len(), 2);
        assert_eq!(first(&items).subject, 1);
        assert_eq!(first(&items).check, CheckId::SandboxStackExpiredCleanup);
        assert_eq!(
            first(&items).classification,
            Classification::Priced {
                monthly_savings: COST
            }
        );
        assert_eq!(second(&items).subject, 2);
        assert_eq!(second(&items).check, CheckId::SandboxStackExpiredRetained);
        assert_eq!(second(&items).classification, Classification::Retained);
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::SandboxStackExpiredCleanup.as_str(),
            "wother08.sandbox_stack_expired_cleanup"
        );
        assert_eq!(
            CheckId::SandboxStackExpiredRetained.as_str(),
            "wother08.sandbox_stack_expired_retained"
        );
    }
}
