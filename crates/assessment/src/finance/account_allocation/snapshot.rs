use super::{
    AccountAggregationObservation, AccountAllocationError, AccountCategoryTotal,
    AccountCategoryTotals, AccountCharge, AccountIdentity, AccountScopeTotal,
    AccountSourceIdentity, AccountTotal, MAX_ACCOUNT_SNAPSHOT_BYTES, allocate_account_charges,
    allocate_accounts,
};
use crate::finance::bill::BillReconciliation;
use crate::finance::charge_category::ChargeCategory;
use crate::prices::p01::{Currency, Money};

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
