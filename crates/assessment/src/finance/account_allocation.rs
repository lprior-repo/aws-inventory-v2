use crate::finance::bill::{BillContribution, BillReconciliation};
use crate::finance::charge_category::{ChargeCategory, classify_cur_line};
use crate::finance::cur_line::BillingPeriod;
use crate::prices::p01::{Currency, Money};
use std::cmp::Ordering;
use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "account_allocation/decision.rs"]
mod decision;

pub const MAX_ACCOUNT_ALLOCATION_LINES: usize = 100_000;
pub const MAX_ACCOUNT_SOURCE_ID_BYTES: usize = 4096;
pub const MAX_ACCOUNT_SNAPSHOT_BYTES: usize = 64 * 1024 * 1024;

/// The allocator's source and data lifetimes stay distinct for ledger-derived charges.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccountSourceIdentity<'source> {
    CurRow {
        source_file_id: &'source str,
        source_line_index: usize,
    },
    External(&'source str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountChargeInput<'a> {
    pub source_id: &'a str,
    pub account_id: Option<&'a str>,
    pub period: BillingPeriod<'a>,
    pub payer_account: &'a str,
    pub service: &'a str,
    pub region: &'a str,
    pub amount: Money,
    pub category: ChargeCategory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountCharge<'source, 'data> {
    source_id: AccountSourceIdentity<'source>,
    account_id: Option<&'data str>,
    period: BillingPeriod<'data>,
    payer_account: &'data str,
    service: &'data str,
    region: &'data str,
    amount: Money,
    category: ChargeCategory,
}

impl<'data> AccountCharge<'data, 'data> {
    pub fn new(input: AccountChargeInput<'data>) -> Result<Self, AccountAllocationError> {
        let AccountChargeInput {
            source_id,
            account_id,
            period,
            payer_account,
            service,
            region,
            amount,
            category,
        } = input;
        if source_id.is_empty()
            || source_id.len() > MAX_ACCOUNT_SOURCE_ID_BYTES
            || source_id.bytes().any(|byte| byte.is_ascii_control())
        {
            return Err(AccountAllocationError::InvalidSourceIdentity);
        }
        if !valid_account_id(payer_account) {
            return Err(AccountAllocationError::InvalidPayerIdentity);
        }
        if account_id.is_some_and(|account| !valid_account_id(account)) {
            return Err(AccountAllocationError::InvalidAccountIdentity);
        }
        if !valid_grouping_identity(service) || !valid_grouping_identity(region) {
            return Err(AccountAllocationError::InvalidGroupingIdentity);
        }
        Ok(AccountCharge {
            source_id: AccountSourceIdentity::External(source_id),
            account_id,
            period,
            payer_account,
            service,
            region,
            amount,
            category,
        })
    }
}

impl<'source, 'data> AccountCharge<'source, 'data> {
    fn from_contribution(
        contribution: BillContribution<'source, 'data>,
    ) -> AccountCharge<'source, 'data> {
        let key = contribution.key();
        let line = contribution.source_line();
        AccountCharge {
            source_id: AccountSourceIdentity::CurRow {
                source_file_id: contribution.source_file_id(),
                source_line_index: contribution.source_line_index(),
            },
            account_id: key.usage_account(),
            period: key.period(),
            payer_account: key.payer_account(),
            service: key.service(),
            region: key.region(),
            amount: contribution.amount(),
            category: classify_cur_line(&line).category(),
        }
    }

    pub const fn source_id(self) -> AccountSourceIdentity<'source> {
        self.source_id
    }

    pub const fn account_id(self) -> Option<&'data str> {
        self.account_id
    }

    pub const fn period(self) -> BillingPeriod<'data> {
        self.period
    }

    pub const fn amount(self) -> Money {
        self.amount
    }

    pub const fn category(self) -> ChargeCategory {
        self.category
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AccountAllocationError {
    #[error("owned account snapshot exceeds {MAX_ACCOUNT_SNAPSHOT_BYTES} bytes")]
    SnapshotTooLarge,
    #[error("account allocation exceeds {MAX_ACCOUNT_ALLOCATION_LINES} lines")]
    TooManyLines,
    #[error("account identity must be a 12-digit AWS account ID")]
    InvalidAccountIdentity,
    #[error("payer identity is not a 12-digit AWS account ID")]
    InvalidPayerIdentity,
    #[error("financial grouping identity exceeds the supported bounds")]
    InvalidGroupingIdentity,
    #[error("account source identity is missing, too long, or contains control characters")]
    InvalidSourceIdentity,
    #[error("could not reserve account allocation output space")]
    AllocationFailure,
    #[error("account allocation total exceeds the supported amount range")]
    Overflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccountIdentity<'a> {
    Account(&'a str),
    UnallocatedAccount,
}

impl<'a> AccountIdentity<'a> {
    pub const fn account_id(self) -> Option<&'a str> {
        match self {
            Self::Account(account) => Some(account),
            Self::UnallocatedAccount => None,
        }
    }

    pub const fn is_unallocated(self) -> bool {
        matches!(self, Self::UnallocatedAccount)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountCategoryTotal<'data, 'source> {
    period: BillingPeriod<'data>,
    payer_account: &'data str,
    service: &'data str,
    region: &'data str,
    currency: Currency,
    account: AccountIdentity<'data>,
    category: ChargeCategory,
    amount: Money,
    line_count: usize,
    source_ids: Vec<AccountSourceIdentity<'source>>,
}

impl<'data, 'source> AccountCategoryTotal<'data, 'source> {
    pub const fn period(&self) -> BillingPeriod<'data> {
        self.period
    }
    pub const fn service(&self) -> &'data str {
        self.service
    }
    pub const fn region(&self) -> &'data str {
        self.region
    }
    pub const fn payer_account(&self) -> &'data str {
        self.payer_account
    }
    pub const fn currency(&self) -> Currency {
        self.currency
    }
    pub const fn account(&self) -> AccountIdentity<'data> {
        self.account
    }
    pub const fn category(&self) -> ChargeCategory {
        self.category
    }
    pub const fn amount(&self) -> Money {
        self.amount
    }
    pub const fn line_count(&self) -> usize {
        self.line_count
    }
    pub fn source_ids(&self) -> &[AccountSourceIdentity<'source>] {
        &self.source_ids
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountTotal<'a> {
    period: BillingPeriod<'a>,
    payer_account: &'a str,
    service: &'a str,
    region: &'a str,
    currency: Currency,
    account: AccountIdentity<'a>,
    amount: Money,
    line_count: usize,
}

impl<'a> AccountTotal<'a> {
    pub const fn period(&self) -> BillingPeriod<'a> {
        self.period
    }
    pub const fn service(&self) -> &'a str {
        self.service
    }
    pub const fn region(&self) -> &'a str {
        self.region
    }
    pub const fn payer_account(&self) -> &'a str {
        self.payer_account
    }
    pub const fn currency(&self) -> Currency {
        self.currency
    }
    pub const fn account(&self) -> AccountIdentity<'a> {
        self.account
    }
    pub const fn amount(&self) -> Money {
        self.amount
    }
    pub const fn line_count(&self) -> usize {
        self.line_count
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountScopeTotal<'a> {
    period: BillingPeriod<'a>,
    payer_account: &'a str,
    service: &'a str,
    region: &'a str,
    currency: Currency,
    source_total: Money,
    attributed_total: Money,
    unallocated_total: Money,
    source_line_count: usize,
    attributed_line_count: usize,
    unallocated_line_count: usize,
}

impl<'a> AccountScopeTotal<'a> {
    pub const fn period(self) -> BillingPeriod<'a> {
        self.period
    }
    pub const fn service(self) -> &'a str {
        self.service
    }
    pub const fn region(self) -> &'a str {
        self.region
    }
    pub const fn payer_account(self) -> &'a str {
        self.payer_account
    }
    pub const fn currency(self) -> Currency {
        self.currency
    }
    pub const fn source_total(self) -> Money {
        self.source_total
    }
    pub const fn attributed_total(self) -> Money {
        self.attributed_total
    }
    pub const fn unallocated_total(self) -> Money {
        self.unallocated_total
    }
    pub const fn source_line_count(self) -> usize {
        self.source_line_count
    }
    pub const fn attributed_line_count(self) -> usize {
        self.attributed_line_count
    }
    pub const fn unallocated_line_count(self) -> usize {
        self.unallocated_line_count
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountAllocationSnapshot {
    observation: AccountAggregationObservation,
    categories: Vec<AccountCategorySnapshot>,
    accounts: Vec<AccountTotalSnapshot>,
    scopes: Vec<AccountScopeSnapshot>,
}

impl AccountAllocationSnapshot {
    pub const fn observation(&self) -> AccountAggregationObservation {
        self.observation
    }
    pub fn categories(&self) -> &[AccountCategorySnapshot] {
        &self.categories
    }
    pub fn accounts(&self) -> &[AccountTotalSnapshot] {
        &self.accounts
    }
    pub fn scopes(&self) -> &[AccountScopeSnapshot] {
        &self.scopes
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountCategorySnapshot {
    period: String,
    payer_account: String,
    service: String,
    region: String,
    currency: Currency,
    account: OwnedAccountIdentity,
    category: ChargeCategory,
    amount: Money,
    line_count: usize,
    source_ids: Vec<OwnedAccountSourceIdentity>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedAccountIdentity {
    Account(String),
    UnallocatedAccount,
}

impl OwnedAccountIdentity {
    pub fn account_id(&self) -> Option<&str> {
        match self {
            Self::Account(value) => Some(value),
            Self::UnallocatedAccount => None,
        }
    }

    pub const fn is_unallocated(&self) -> bool {
        matches!(self, Self::UnallocatedAccount)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedAccountSourceIdentity {
    CurRow {
        source_file_id: String,
        source_line_index: usize,
    },
    External(String),
}

impl OwnedAccountSourceIdentity {
    pub fn source_file_id(&self) -> Option<&str> {
        match self {
            Self::CurRow { source_file_id, .. } => Some(source_file_id),
            Self::External(_) => None,
        }
    }

    pub const fn source_line_index(&self) -> Option<usize> {
        match self {
            Self::CurRow {
                source_line_index, ..
            } => Some(*source_line_index),
            Self::External(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountTotalSnapshot {
    period: String,
    payer_account: String,
    service: String,
    region: String,
    currency: Currency,
    account: OwnedAccountIdentity,
    amount: Money,
    line_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountScopeSnapshot {
    period: String,
    payer_account: String,
    service: String,
    region: String,
    currency: Currency,
    source_total: Money,
    attributed_total: Money,
    unallocated_total: Money,
    source_line_count: usize,
    attributed_line_count: usize,
    unallocated_line_count: usize,
}

impl AccountCategorySnapshot {
    pub fn period(&self) -> &str {
        &self.period
    }
    pub fn payer_account(&self) -> &str {
        &self.payer_account
    }
    pub fn service(&self) -> &str {
        &self.service
    }
    pub fn region(&self) -> &str {
        &self.region
    }
    pub const fn currency(&self) -> Currency {
        self.currency
    }
    pub fn account(&self) -> &OwnedAccountIdentity {
        &self.account
    }
    pub const fn category(&self) -> ChargeCategory {
        self.category
    }
    pub const fn amount(&self) -> Money {
        self.amount
    }
    pub const fn line_count(&self) -> usize {
        self.line_count
    }
    pub fn source_ids(&self) -> &[OwnedAccountSourceIdentity] {
        &self.source_ids
    }
}

impl AccountTotalSnapshot {
    pub fn period(&self) -> &str {
        &self.period
    }
    pub fn payer_account(&self) -> &str {
        &self.payer_account
    }
    pub fn service(&self) -> &str {
        &self.service
    }
    pub fn region(&self) -> &str {
        &self.region
    }
    pub const fn currency(&self) -> Currency {
        self.currency
    }
    pub fn account(&self) -> &OwnedAccountIdentity {
        &self.account
    }
    pub const fn amount(&self) -> Money {
        self.amount
    }
    pub const fn line_count(&self) -> usize {
        self.line_count
    }
}

impl AccountScopeSnapshot {
    pub fn period(&self) -> &str {
        &self.period
    }
    pub fn payer_account(&self) -> &str {
        &self.payer_account
    }
    pub fn service(&self) -> &str {
        &self.service
    }
    pub fn region(&self) -> &str {
        &self.region
    }
    pub const fn currency(&self) -> Currency {
        self.currency
    }
    pub const fn source_total(&self) -> Money {
        self.source_total
    }
    pub const fn attributed_total(&self) -> Money {
        self.attributed_total
    }
    pub const fn unallocated_total(&self) -> Money {
        self.unallocated_total
    }
    pub const fn source_line_count(&self) -> usize {
        self.source_line_count
    }
    pub const fn attributed_line_count(&self) -> usize {
        self.attributed_line_count
    }
    pub const fn unallocated_line_count(&self) -> usize {
        self.unallocated_line_count
    }
}

pub fn allocate_accounts_snapshot<'source, 'data>(
    reconciliation: &BillReconciliation<'source, 'data>,
) -> Result<AccountAllocationSnapshot, AccountAllocationError> {
    let totals = allocate_accounts(reconciliation)?;
    snapshot_totals(&totals)
}

pub fn allocate_account_charges_snapshot<'a>(
    charges: &[AccountCharge<'a, 'a>],
) -> Result<AccountAllocationSnapshot, AccountAllocationError> {
    let totals = allocate_account_charges(charges)?;
    snapshot_totals(&totals)
}

struct SnapshotBudget {
    used: usize,
}

impl SnapshotBudget {
    fn reserve(&mut self, bytes: usize) -> Result<(), AccountAllocationError> {
        self.used = self
            .used
            .checked_add(bytes)
            .filter(|used| *used <= MAX_ACCOUNT_SNAPSHOT_BYTES)
            .ok_or(AccountAllocationError::SnapshotTooLarge)?;
        Ok(())
    }

    fn copy(&mut self, value: &str) -> Result<String, AccountAllocationError> {
        self.reserve(value.len())?;
        let mut owned = String::new();
        owned
            .try_reserve_exact(value.len())
            .map_err(|_| AccountAllocationError::AllocationFailure)?;
        owned.push_str(value);
        Ok(owned)
    }
}

fn snapshot_totals<'data, 'source>(
    totals: &AccountCategoryTotals<'data, 'source>,
) -> Result<AccountAllocationSnapshot, AccountAllocationError> {
    let mut budget = SnapshotBudget { used: 0 };
    let mut categories = Vec::new();
    categories
        .try_reserve_exact(totals.categories.len())
        .map_err(|_| AccountAllocationError::AllocationFailure)?;
    for total in &totals.categories {
        categories.push(snapshot_category(total, &mut budget)?);
    }
    let mut accounts = Vec::new();
    accounts
        .try_reserve_exact(totals.accounts.len())
        .map_err(|_| AccountAllocationError::AllocationFailure)?;
    for total in &totals.accounts {
        accounts.push(snapshot_account(total, &mut budget)?);
    }
    let mut scopes = Vec::new();
    scopes
        .try_reserve_exact(totals.scopes.len())
        .map_err(|_| AccountAllocationError::AllocationFailure)?;
    for total in &totals.scopes {
        scopes.push(snapshot_scope(total, &mut budget)?);
    }
    Ok(AccountAllocationSnapshot {
        observation: totals.observation,
        categories,
        accounts,
        scopes,
    })
}

fn snapshot_category<'data, 'source>(
    total: &AccountCategoryTotal<'data, 'source>,
    budget: &mut SnapshotBudget,
) -> Result<AccountCategorySnapshot, AccountAllocationError> {
    let mut source_ids = Vec::new();
    source_ids
        .try_reserve_exact(total.source_ids.len())
        .map_err(|_| AccountAllocationError::AllocationFailure)?;
    for source in &total.source_ids {
        source_ids.push(match source {
            AccountSourceIdentity::CurRow {
                source_file_id,
                source_line_index,
            } => OwnedAccountSourceIdentity::CurRow {
                source_file_id: budget.copy(source_file_id)?,
                source_line_index: *source_line_index,
            },
            AccountSourceIdentity::External(value) => {
                OwnedAccountSourceIdentity::External(budget.copy(value)?)
            }
        });
    }
    Ok(AccountCategorySnapshot {
        period: budget.copy(total.period.as_str())?,
        payer_account: budget.copy(total.payer_account)?,
        service: budget.copy(total.service)?,
        region: budget.copy(total.region)?,
        currency: total.currency,
        account: snapshot_identity(total.account, budget)?,
        category: total.category,
        amount: total.amount,
        line_count: total.line_count,
        source_ids,
    })
}

fn snapshot_account(
    total: &AccountTotal<'_>,
    budget: &mut SnapshotBudget,
) -> Result<AccountTotalSnapshot, AccountAllocationError> {
    Ok(AccountTotalSnapshot {
        period: budget.copy(total.period.as_str())?,
        payer_account: budget.copy(total.payer_account)?,
        service: budget.copy(total.service)?,
        region: budget.copy(total.region)?,
        currency: total.currency,
        account: snapshot_identity(total.account, budget)?,
        amount: total.amount,
        line_count: total.line_count,
    })
}

fn snapshot_scope(
    total: &AccountScopeTotal<'_>,
    budget: &mut SnapshotBudget,
) -> Result<AccountScopeSnapshot, AccountAllocationError> {
    Ok(AccountScopeSnapshot {
        period: budget.copy(total.period.as_str())?,
        payer_account: budget.copy(total.payer_account)?,
        service: budget.copy(total.service)?,
        region: budget.copy(total.region)?,
        currency: total.currency,
        source_total: total.source_total,
        attributed_total: total.attributed_total,
        unallocated_total: total.unallocated_total,
        source_line_count: total.source_line_count,
        attributed_line_count: total.attributed_line_count,
        unallocated_line_count: total.unallocated_line_count,
    })
}

fn snapshot_identity(
    account: AccountIdentity<'_>,
    budget: &mut SnapshotBudget,
) -> Result<OwnedAccountIdentity, AccountAllocationError> {
    match account {
        AccountIdentity::Account(value) => Ok(OwnedAccountIdentity::Account(budget.copy(value)?)),
        AccountIdentity::UnallocatedAccount => Ok(OwnedAccountIdentity::UnallocatedAccount),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountAggregationObservation {
    ObservedEmpty,
    ObservedLines,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountCategoryTotals<'data, 'source> {
    observation: AccountAggregationObservation,
    categories: Vec<AccountCategoryTotal<'data, 'source>>,
    accounts: Vec<AccountTotal<'data>>,
    scopes: Vec<AccountScopeTotal<'data>>,
}

impl<'data, 'source> AccountCategoryTotals<'data, 'source> {
    pub const fn observation(&self) -> AccountAggregationObservation {
        self.observation
    }
    pub fn categories(&self) -> &[AccountCategoryTotal<'data, 'source>] {
        &self.categories
    }
    pub fn accounts(&self) -> &[AccountTotal<'data>] {
        &self.accounts
    }
    pub fn scopes(&self) -> &[AccountScopeTotal<'data>] {
        &self.scopes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ScopeKey<'a> {
    period: BillingPeriod<'a>,
    payer_account: &'a str,
    service: &'a str,
    region: &'a str,
    currency: Currency,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BucketKey<'a> {
    scope: ScopeKey<'a>,
    account: AccountIdentity<'a>,
    category: ChargeCategory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry<'data, 'source> {
    key: BucketKey<'data>,
    amount: Money,
    source_id: AccountSourceIdentity<'source>,
}

pub fn allocate_accounts<'source, 'data>(
    reconciliation: &BillReconciliation<'source, 'data>,
) -> Result<AccountCategoryTotals<'data, 'source>, AccountAllocationError> {
    let contributions = reconciliation.contributions();
    if contributions.len() > MAX_ACCOUNT_ALLOCATION_LINES {
        return Err(AccountAllocationError::TooManyLines);
    }
    if contributions
        .iter()
        .any(|contribution| !valid_account_id(contribution.key().payer_account()))
    {
        return Err(AccountAllocationError::InvalidPayerIdentity);
    }
    if contributions.iter().any(|contribution| {
        contribution
            .key()
            .usage_account()
            .is_some_and(|account| !valid_account_id(account))
    }) {
        return Err(AccountAllocationError::InvalidAccountIdentity);
    }
    if contributions.iter().any(|contribution| {
        let key = contribution.key();
        !valid_grouping_identity(key.service()) || !valid_grouping_identity(key.region())
    }) {
        return Err(AccountAllocationError::InvalidGroupingIdentity);
    }
    let mut entries = Vec::new();
    entries
        .try_reserve_exact(contributions.len())
        .map_err(|_| AccountAllocationError::AllocationFailure)?;
    for contribution in contributions {
        entries.push(entry_for(&AccountCharge::from_contribution(*contribution)));
    }
    aggregate_entries(entries)
}

pub fn allocate_account_charges<'a>(
    charges: &[AccountCharge<'a, 'a>],
) -> Result<AccountCategoryTotals<'a, 'a>, AccountAllocationError> {
    if charges.len() > MAX_ACCOUNT_ALLOCATION_LINES {
        return Err(AccountAllocationError::TooManyLines);
    }
    let mut entries = Vec::new();
    if charges
        .iter()
        .any(|charge| !valid_account_id(charge.payer_account))
    {
        return Err(AccountAllocationError::InvalidPayerIdentity);
    }
    if charges.iter().any(|charge| {
        !valid_grouping_identity(charge.service) || !valid_grouping_identity(charge.region)
    }) {
        return Err(AccountAllocationError::InvalidGroupingIdentity);
    }
    entries
        .try_reserve_exact(charges.len())
        .map_err(|_| AccountAllocationError::AllocationFailure)?;
    for charge in charges {
        entries.push(entry_for(charge));
    }
    aggregate_entries(entries)
}

fn valid_grouping_identity(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_ACCOUNT_SOURCE_ID_BYTES
        && !value.bytes().any(|byte| byte.is_ascii_control())
}

fn entry_for<'data, 'source>(charge: &AccountCharge<'source, 'data>) -> Entry<'data, 'source> {
    let account = match charge.account_id {
        Some(account) => AccountIdentity::Account(account),
        None => AccountIdentity::UnallocatedAccount,
    };
    Entry {
        key: BucketKey {
            scope: ScopeKey {
                period: charge.period,
                payer_account: charge.payer_account,
                service: charge.service,
                region: charge.region,
                currency: charge.amount.currency(),
            },
            account,
            category: charge.category,
        },
        amount: charge.amount,
        source_id: charge.source_id,
    }
}

fn aggregate_entries<'data, 'source>(
    mut entries: Vec<Entry<'data, 'source>>,
) -> Result<AccountCategoryTotals<'data, 'source>, AccountAllocationError> {
    if entries.len() > MAX_ACCOUNT_ALLOCATION_LINES {
        return Err(AccountAllocationError::TooManyLines);
    }
    if entries.is_empty() {
        return Ok(AccountCategoryTotals {
            observation: AccountAggregationObservation::ObservedEmpty,
            categories: Vec::new(),
            accounts: Vec::new(),
            scopes: Vec::new(),
        });
    }
    entries.sort_unstable_by(compare_entries);
    let mut categories = Vec::new();
    let mut start = 0;
    while start < entries.len() {
        let end = bucket_end(&entries, start)?;
        let group = entries
            .get(start..end)
            .ok_or(AccountAllocationError::Overflow)?;
        push_category(&mut categories, group)?;
        start = end;
    }
    let accounts = aggregate_accounts(&categories)?;
    let scopes = aggregate_scopes(&categories)?;
    Ok(AccountCategoryTotals {
        observation: AccountAggregationObservation::ObservedLines,
        categories,
        accounts,
        scopes,
    })
}

fn bucket_end(entries: &[Entry<'_, '_>], start: usize) -> Result<usize, AccountAllocationError> {
    let first = entries.get(start).ok_or(AccountAllocationError::Overflow)?;
    let key = first.key;
    let mut end = start
        .checked_add(1)
        .ok_or(AccountAllocationError::Overflow)?;
    while end < entries.len() && entries.get(end).is_some_and(|entry| entry.key == key) {
        end = end.checked_add(1).ok_or(AccountAllocationError::Overflow)?;
    }
    Ok(end)
}

fn push_category<'data, 'source>(
    output: &mut Vec<AccountCategoryTotal<'data, 'source>>,
    entries: &[Entry<'data, 'source>],
) -> Result<(), AccountAllocationError> {
    let first = entries.first().ok_or(AccountAllocationError::Overflow)?;
    output
        .try_reserve(1)
        .map_err(|_| AccountAllocationError::AllocationFailure)?;
    let mut source_ids = Vec::new();
    source_ids
        .try_reserve_exact(entries.len())
        .map_err(|_| AccountAllocationError::AllocationFailure)?;
    for entry in entries {
        source_ids.push(entry.source_id);
    }
    source_ids.sort_unstable();
    let amount = checked_sum(entries.iter().map(|entry| entry.amount.scaled_units()))?;
    output.push(AccountCategoryTotal {
        period: first.key.scope.period,
        payer_account: first.key.scope.payer_account,
        service: first.key.scope.service,
        region: first.key.scope.region,
        currency: first.key.scope.currency,
        account: first.key.account,
        category: first.key.category,
        amount: Money::new(amount, first.key.scope.currency),
        line_count: entries.len(),
        source_ids,
    });
    Ok(())
}

fn aggregate_accounts<'data, 'source>(
    categories: &[AccountCategoryTotal<'data, 'source>],
) -> Result<Vec<AccountTotal<'data>>, AccountAllocationError> {
    let mut output = Vec::new();
    let mut start = 0;
    while start < categories.len() {
        let end = account_end(categories, start)?;
        let group = categories
            .get(start..end)
            .ok_or(AccountAllocationError::Overflow)?;
        let first = group.first().ok_or(AccountAllocationError::Overflow)?;
        let amount = checked_sum(group.iter().map(|total| total.amount.scaled_units()))?;
        let line_count = group.iter().try_fold(0usize, |count, total| {
            count
                .checked_add(total.line_count)
                .ok_or(AccountAllocationError::Overflow)
        })?;
        output
            .try_reserve(1)
            .map_err(|_| AccountAllocationError::AllocationFailure)?;
        output.push(AccountTotal {
            period: first.period,
            payer_account: first.payer_account,
            service: first.service,
            region: first.region,
            currency: first.currency,
            account: first.account,
            amount: Money::new(amount, first.currency),
            line_count,
        });
        start = end;
    }
    Ok(output)
}

fn account_end(
    categories: &[AccountCategoryTotal<'_, '_>],
    start: usize,
) -> Result<usize, AccountAllocationError> {
    let first = categories
        .get(start)
        .ok_or(AccountAllocationError::Overflow)?;
    let mut end = start
        .checked_add(1)
        .ok_or(AccountAllocationError::Overflow)?;
    while end < categories.len() {
        let Some(next) = categories.get(end) else {
            break;
        };
        if next.period != first.period
            || next.payer_account != first.payer_account
            || next.service != first.service
            || next.region != first.region
            || next.currency != first.currency
            || next.account != first.account
        {
            break;
        }
        end = end.checked_add(1).ok_or(AccountAllocationError::Overflow)?;
    }
    Ok(end)
}

fn aggregate_scopes<'data, 'source>(
    categories: &[AccountCategoryTotal<'data, 'source>],
) -> Result<Vec<AccountScopeTotal<'data>>, AccountAllocationError> {
    let mut output = Vec::new();
    let mut start = 0;
    while start < categories.len() {
        let end = scope_end(categories, start)?;
        let group = categories
            .get(start..end)
            .ok_or(AccountAllocationError::Overflow)?;
        push_scope(&mut output, group)?;
        start = end;
    }
    Ok(output)
}

fn scope_end(
    categories: &[AccountCategoryTotal<'_, '_>],
    start: usize,
) -> Result<usize, AccountAllocationError> {
    let first = categories
        .get(start)
        .ok_or(AccountAllocationError::Overflow)?;
    let mut end = start
        .checked_add(1)
        .ok_or(AccountAllocationError::Overflow)?;
    while end < categories.len() {
        let Some(next) = categories.get(end) else {
            break;
        };
        if next.period != first.period
            || next.payer_account != first.payer_account
            || next.service != first.service
            || next.region != first.region
            || next.currency != first.currency
        {
            break;
        }
        end = end.checked_add(1).ok_or(AccountAllocationError::Overflow)?;
    }
    Ok(end)
}

fn push_scope<'data, 'source>(
    output: &mut Vec<AccountScopeTotal<'data>>,
    categories: &[AccountCategoryTotal<'data, 'source>],
) -> Result<(), AccountAllocationError> {
    let first = categories.first().ok_or(AccountAllocationError::Overflow)?;
    let source_total = checked_sum(categories.iter().map(|total| total.amount.scaled_units()))?;
    let attributed_total = checked_sum(
        categories
            .iter()
            .filter(|total| !total.account.is_unallocated())
            .map(|total| total.amount.scaled_units()),
    )?;
    let unallocated_total = checked_sum(
        categories
            .iter()
            .filter(|total| total.account.is_unallocated())
            .map(|total| total.amount.scaled_units()),
    )?;
    if !decision::checked_add_matches(attributed_total, unallocated_total, source_total) {
        return Err(AccountAllocationError::Overflow);
    }
    let mut source_line_count = 0usize;
    let mut attributed_line_count = 0usize;
    let mut unallocated_line_count = 0usize;
    for total in categories {
        source_line_count = source_line_count
            .checked_add(total.line_count)
            .ok_or(AccountAllocationError::Overflow)?;
        let count = if total.account.is_unallocated() {
            &mut unallocated_line_count
        } else {
            &mut attributed_line_count
        };
        *count = count
            .checked_add(total.line_count)
            .ok_or(AccountAllocationError::Overflow)?;
    }
    output
        .try_reserve(1)
        .map_err(|_| AccountAllocationError::AllocationFailure)?;
    output.push(AccountScopeTotal {
        period: first.period,
        payer_account: first.payer_account,
        service: first.service,
        region: first.region,
        currency: first.currency,
        source_total: Money::new(source_total, first.currency),
        attributed_total: Money::new(attributed_total, first.currency),
        unallocated_total: Money::new(unallocated_total, first.currency),
        source_line_count,
        attributed_line_count,
        unallocated_line_count,
    });
    Ok(())
}

fn checked_sum(values: impl Iterator<Item = i128>) -> Result<i128, AccountAllocationError> {
    decision::checked_sum(values).ok_or(AccountAllocationError::Overflow)
}

fn compare_entries(left: &Entry<'_, '_>, right: &Entry<'_, '_>) -> Ordering {
    compare_scopes(left.key.scope, right.key.scope)
        .then_with(|| compare_accounts(left.key.account, right.key.account))
        .then_with(|| category_rank(left.key.category).cmp(&category_rank(right.key.category)))
        .then_with(|| left.amount.scaled_units().cmp(&right.amount.scaled_units()))
}

fn compare_scopes(left: ScopeKey<'_>, right: ScopeKey<'_>) -> Ordering {
    left.period
        .year()
        .cmp(&right.period.year())
        .then_with(|| left.period.month().cmp(&right.period.month()))
        .then_with(|| left.payer_account.cmp(right.payer_account))
        .then_with(|| left.service.cmp(right.service))
        .then_with(|| left.region.cmp(right.region))
        .then_with(|| left.currency.code().cmp(&right.currency.code()))
}

fn compare_accounts(left: AccountIdentity<'_>, right: AccountIdentity<'_>) -> Ordering {
    decision::compare_accounts(left.account_id(), right.account_id())
}

fn category_rank(category: ChargeCategory) -> u8 {
    decision::category_rank(category)
}

fn valid_account_id(account: &str) -> bool {
    decision::valid_account_id(account)
}

#[cfg(test)]
mod snapshot_budget_tests {
    use super::{AccountAllocationError, MAX_ACCOUNT_SNAPSHOT_BYTES, SnapshotBudget};

    #[test]
    fn utf8_copy_budget_accepts_exact_limit_and_rejects_one_more() {
        let mut budget = SnapshotBudget { used: 0 };
        budget
            .reserve(MAX_ACCOUNT_SNAPSHOT_BYTES - "é".len())
            .expect("reserve leaves exact UTF-8 space");
        assert_eq!(budget.copy("é").expect("exact byte limit is accepted"), "é");
        assert_eq!(budget.used, MAX_ACCOUNT_SNAPSHOT_BYTES);
        assert_eq!(
            budget.copy("é"),
            Err(AccountAllocationError::SnapshotTooLarge)
        );
    }
}
