use crate::finance::charge_category::{ChargeCategory, classify_cur_line};
use crate::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, Cur2Line, MAX_CUR2_ROWS, adapt_cur2_rows,
};
use crate::prices::p01::Money;
use std::collections::{HashMap, HashSet};
use thiserror::Error;

mod decision;
mod target_decision;

pub use decision::{AllocationScope, ExportCompleteness, UnallocatedReason};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocatedChargeGroup {
    row_number: usize,
    amount: Money,
}

impl AllocatedChargeGroup {
    pub const fn row_number(self) -> usize {
        self.row_number
    }

    pub const fn amount(self) -> Money {
        self.amount
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscountAllocationProvenance {
    DeclaredCurLinkage,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscountQualification {
    EligibleLinkedUsage,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscountAllocation {
    source_row_number: usize,
    allocations: Vec<AllocatedChargeGroup>,
    remainder: Money,
    provenance: DiscountAllocationProvenance,
    scope: AllocationScope,
    export_completeness: ExportCompleteness,
    qualification: DiscountQualification,
}

impl DiscountAllocation {
    pub const fn source_row_number(&self) -> usize {
        self.source_row_number
    }

    pub fn allocations(&self) -> &[AllocatedChargeGroup] {
        &self.allocations
    }

    pub const fn remainder(&self) -> Money {
        self.remainder
    }

    pub const fn provenance(&self) -> DiscountAllocationProvenance {
        self.provenance
    }

    pub const fn scope(&self) -> AllocationScope {
        self.scope
    }

    pub const fn export_completeness(&self) -> ExportCompleteness {
        self.export_completeness
    }

    pub const fn qualification(&self) -> DiscountQualification {
        self.qualification
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclaredDiscountOutcome {
    Allocated(DiscountAllocation),
    Unallocated {
        source_row_number: usize,
        amount: Money,
        reason: UnallocatedReason,
        scope: AllocationScope,
        export_completeness: ExportCompleteness,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredDiscountAllocations {
    outcomes: Vec<DeclaredDiscountOutcome>,
}

impl DeclaredDiscountAllocations {
    pub fn outcomes(&self) -> &[DeclaredDiscountOutcome] {
        &self.outcomes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct LinkageKey<'data> {
    payer_account: &'data str,
    usage_account: Option<&'data str>,
    region: &'data str,
    service: &'data str,
    usage: &'data str,
    period: &'data str,
    usage_start: &'data str,
    usage_end: &'data str,
    resource_id: &'data str,
}

impl<'data> LinkageKey<'data> {
    fn from_line(line: &Cur2Line<'data>) -> Option<Self> {
        let usage_account = line.normalized().usage_account()?;
        Some(Self {
            payer_account: line.normalized().payer_account(),
            usage_account: Some(usage_account),
            region: line.normalized().region(),
            service: line.normalized().service(),
            usage: line.normalized().usage(),
            period: line.normalized().period(),
            usage_start: line.usage_interval().start(),
            usage_end: line.usage_interval().end(),
            resource_id: line.resource_id()?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredCurRows<'data> {
    rows: Vec<Cur2Line<'data>>,
    eligible_usage: HashMap<LinkageKey<'data>, Vec<Cur2Line<'data>>>,
}

impl<'data> DeclaredCurRows<'data> {
    pub fn from_rows(
        export_rows: &[Cur2ExportRow<'data>],
    ) -> Result<Self, DiscountAllocationError> {
        let mut rows = adapt_rows(export_rows)?;
        validate_unique_rows(&rows)?;
        rows.sort_unstable_by_key(|row| row.row_number());
        let eligible_usage = index_eligible_usage(&rows)?;
        Ok(Self {
            rows,
            eligible_usage,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum DiscountAllocationError {
    #[error(transparent)]
    Cur2Adapter(#[from] Cur2AdapterError),
    #[error("discount input has more than {MAX_CUR2_ROWS} CUR rows")]
    TooManyRows,
    #[error("CUR row number {row_number} occurs more than once in declared input")]
    DuplicateRowNumber { row_number: usize },
    #[error("could not reserve space for discount allocations")]
    AllocationFailure,
    #[error("discount source row {row_number} is absent from declared CUR rows")]
    MissingSourceRow { row_number: usize },
    #[error("source row {row_number} is not an explicit discount or credit")]
    InvalidSourceCategory { row_number: usize },
    #[error("linked usage row {row_number} has a different currency")]
    CurrencyMismatch { row_number: usize },
    #[error("discount remainder arithmetic overflowed")]
    RemainderOverflow,
    #[error("eligible usage row {row_number} is missing allocation capacity")]
    MissingUsageCapacity { row_number: usize },
    #[error(
        "discount row {row_number} has no remaining eligible usage capacity in provided rows only (export completeness unknown); {remainder:?} remains unallocated"
    )]
    NoRemainingEligibleCapacity {
        row_number: usize,
        remainder: Money,
        scope: AllocationScope,
        export_completeness: ExportCompleteness,
    },
    #[error(
        "discount row {row_number} has no eligible linked usage in provided rows only (export completeness unknown); {remainder:?} remains unallocated"
    )]
    NoEligibleTarget {
        row_number: usize,
        remainder: Money,
        scope: AllocationScope,
        export_completeness: ExportCompleteness,
    },
}

pub fn allocate_discount(
    source_row_number: usize,
    declared_rows: &DeclaredCurRows<'_>,
) -> Result<DiscountAllocation, DiscountAllocationError> {
    let rows = &declared_rows.rows;
    let Some(discount) = rows
        .iter()
        .find(|row| row.row_number() == source_row_number)
    else {
        return Err(DiscountAllocationError::MissingSourceRow {
            row_number: source_row_number,
        });
    };
    let category = classify_cur_line(discount).category();
    if category != ChargeCategory::Discount && category != ChargeCategory::Credit {
        return Err(DiscountAllocationError::InvalidSourceCategory {
            row_number: source_row_number,
        });
    }
    allocate_discount_targets(declared_rows, discount, None)
}

fn allocate_discount_with_capacity(
    source_row_number: usize,
    declared_rows: &DeclaredCurRows<'_>,
    capacities: Option<&mut HashMap<usize, i128>>,
) -> Result<DiscountAllocation, DiscountAllocationError> {
    let rows = &declared_rows.rows;
    let Some(discount) = rows
        .iter()
        .find(|row| row.row_number() == source_row_number)
    else {
        return Err(DiscountAllocationError::MissingSourceRow {
            row_number: source_row_number,
        });
    };
    let category = classify_cur_line(discount).category();
    if category != ChargeCategory::Discount && category != ChargeCategory::Credit {
        return Err(DiscountAllocationError::InvalidSourceCategory {
            row_number: source_row_number,
        });
    }
    allocate_discount_targets(declared_rows, discount, capacities)
}

fn allocate_discount_targets(
    declared_rows: &DeclaredCurRows<'_>,
    discount: &Cur2Line<'_>,
    capacities: Option<&mut HashMap<usize, i128>>,
) -> Result<DiscountAllocation, DiscountAllocationError> {
    let targets = LinkageKey::from_line(discount)
        .and_then(|key| declared_rows.eligible_usage.get(&key))
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    validate_linked_usage_currency(discount, targets)?;
    allocate_linked_usage(discount, targets, capacities)
}

fn validate_linked_usage_currency(
    discount: &Cur2Line<'_>,
    targets: &[Cur2Line<'_>],
) -> Result<(), DiscountAllocationError> {
    for usage in targets {
        if usage.currency() != discount.currency() {
            return Err(DiscountAllocationError::CurrencyMismatch {
                row_number: usage.row_number(),
            });
        }
    }
    Ok(())
}

fn allocate_linked_usage(
    discount: &Cur2Line<'_>,
    targets: &[Cur2Line<'_>],
    capacities: Option<&mut HashMap<usize, i128>>,
) -> Result<DiscountAllocation, DiscountAllocationError> {
    let amount = discount.amount();
    let currency = amount.currency();
    let plan = plan_linked_usage(discount, targets, capacities.as_deref())?;
    if let Some(decision) = target_decision::classify_unallocated_target(
        discount.row_number(),
        plan.has_eligible_target,
        plan.has_remaining_capacity,
        capacities.is_some(),
        plan.remainder,
    ) {
        let remainder = Money::new(decision.amount, currency);
        return Err(match decision.reason {
            UnallocatedReason::NoEligibleTarget => DiscountAllocationError::NoEligibleTarget {
                row_number: decision.source_row_number,
                remainder,
                scope: decision.scope,
                export_completeness: decision.export_completeness,
            },
            UnallocatedReason::NoRemainingEligibleCapacity => {
                DiscountAllocationError::NoRemainingEligibleCapacity {
                    row_number: decision.source_row_number,
                    remainder,
                    scope: decision.scope,
                    export_completeness: decision.export_completeness,
                }
            }
        });
    }
    if let Some(remaining_capacity) = capacities {
        update_usage_capacities(remaining_capacity, &plan.allocations)?;
    }
    Ok(DiscountAllocation {
        source_row_number: discount.row_number(),
        allocations: plan.allocations,
        remainder: Money::new(plan.remainder, currency),
        provenance: DiscountAllocationProvenance::DeclaredCurLinkage,
        scope: AllocationScope::ProvidedRowsOnly,
        export_completeness: ExportCompleteness::Unknown,
        qualification: DiscountQualification::EligibleLinkedUsage,
    })
}

struct UsageAllocationPlan {
    allocations: Vec<AllocatedChargeGroup>,
    remainder: i128,
    has_eligible_target: bool,
    has_remaining_capacity: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == DeclaredDiscountOutcome::Unallocated {
        source_row_number,
        amount,
        reason,
        scope: AllocationScope::ProvidedRowsOnly,
        export_completeness: ExportCompleteness::Unknown,
    },
))]
fn publish_unallocated(
    source_row_number: usize,
    amount: Money,
    reason: UnallocatedReason,
) -> DeclaredDiscountOutcome {
    let decision =
        target_decision::unallocated_decision(source_row_number, amount.scaled_units(), reason);
    DeclaredDiscountOutcome::Unallocated {
        source_row_number: decision.source_row_number,
        amount: Money::new(decision.amount, amount.currency()),
        reason: decision.reason,
        scope: decision.scope,
        export_completeness: decision.export_completeness,
    }
}

fn plan_linked_usage(
    discount: &Cur2Line<'_>,
    targets: &[Cur2Line<'_>],
    capacities: Option<&HashMap<usize, i128>>,
) -> Result<UsageAllocationPlan, DiscountAllocationError> {
    let currency = discount.amount().currency();
    let mut remainder = discount.amount().scaled_units();
    let mut allocations = Vec::new();
    let mut has_eligible_target = false;
    let mut has_remaining_capacity = false;
    for usage in targets {
        let capacity = match capacities {
            Some(remaining) => remaining.get(&usage.row_number()).copied().ok_or(
                DiscountAllocationError::MissingUsageCapacity {
                    row_number: usage.row_number(),
                },
            )?,
            None => usage.amount().scaled_units(),
        };
        let eligible = decision::eligible_linked_usage(discount, usage);
        has_eligible_target |= eligible.is_some();
        has_remaining_capacity |=
            target_decision::has_remaining_eligible_capacity(eligible, capacity);
        let allocated = target_decision::allocate_for_target(remainder, capacity, eligible);
        if allocated != 0 {
            remainder = target_decision::remaining_after_allocation(remainder, allocated)
                .ok_or(DiscountAllocationError::RemainderOverflow)?;
            allocations
                .try_reserve(1)
                .map_err(|_| DiscountAllocationError::AllocationFailure)?;
            allocations.push(AllocatedChargeGroup {
                row_number: usage.row_number(),
                amount: Money::new(allocated, currency),
            });
        }
    }
    Ok(UsageAllocationPlan {
        allocations,
        remainder,
        has_eligible_target,
        has_remaining_capacity,
    })
}

pub fn allocate_declared_discounts(
    declared_rows: &DeclaredCurRows<'_>,
) -> Result<DeclaredDiscountAllocations, DiscountAllocationError> {
    let mut capacities = initial_usage_capacities(declared_rows)?;
    let mut outcomes = Vec::new();
    for source in &declared_rows.rows {
        let category = classify_cur_line(source).category();
        if category != ChargeCategory::Discount && category != ChargeCategory::Credit {
            continue;
        }
        outcomes
            .try_reserve(1)
            .map_err(|_| DiscountAllocationError::AllocationFailure)?;
        match allocate_discount_with_capacity(
            source.row_number(),
            declared_rows,
            Some(&mut capacities),
        ) {
            Ok(allocation) => outcomes.push(DeclaredDiscountOutcome::Allocated(allocation)),
            Err(DiscountAllocationError::NoEligibleTarget {
                row_number,
                remainder,
                ..
            }) => outcomes.push(publish_unallocated(
                row_number,
                remainder,
                UnallocatedReason::NoEligibleTarget,
            )),
            Err(DiscountAllocationError::NoRemainingEligibleCapacity {
                row_number,
                remainder,
                ..
            }) => outcomes.push(publish_unallocated(
                row_number,
                remainder,
                UnallocatedReason::NoRemainingEligibleCapacity,
            )),
            Err(error) => return Err(error),
        }
    }
    Ok(DeclaredDiscountAllocations { outcomes })
}

fn update_usage_capacities(
    capacities: &mut HashMap<usize, i128>,
    allocations: &[AllocatedChargeGroup],
) -> Result<(), DiscountAllocationError> {
    let mut updates = Vec::new();
    updates
        .try_reserve(allocations.len())
        .map_err(|_| DiscountAllocationError::AllocationFailure)?;
    for allocation in allocations {
        let capacity = capacities.get(&allocation.row_number()).copied().ok_or(
            DiscountAllocationError::MissingUsageCapacity {
                row_number: allocation.row_number(),
            },
        )?;
        let used = allocation
            .amount()
            .scaled_units()
            .checked_abs()
            .ok_or(DiscountAllocationError::RemainderOverflow)?;
        let updated = capacity
            .checked_sub(used)
            .ok_or(DiscountAllocationError::RemainderOverflow)?;
        updates.push((allocation.row_number(), updated));
    }
    for (row_number, capacity) in updates {
        match capacities.get_mut(&row_number) {
            Some(remaining) => *remaining = capacity,
            None => return Err(DiscountAllocationError::MissingUsageCapacity { row_number }),
        }
    }
    Ok(())
}

fn initial_usage_capacities(
    declared_rows: &DeclaredCurRows<'_>,
) -> Result<HashMap<usize, i128>, DiscountAllocationError> {
    let mut capacities = HashMap::new();
    capacities
        .try_reserve(declared_rows.rows.len())
        .map_err(|_| DiscountAllocationError::AllocationFailure)?;
    for row in &declared_rows.rows {
        if classify_cur_line(row).category() == ChargeCategory::Usage {
            capacities.insert(row.row_number(), row.amount().scaled_units().max(0));
        }
    }
    Ok(capacities)
}

fn index_eligible_usage<'data>(
    rows: &[Cur2Line<'data>],
) -> Result<HashMap<LinkageKey<'data>, Vec<Cur2Line<'data>>>, DiscountAllocationError> {
    let mut index = HashMap::new();
    index
        .try_reserve(rows.len())
        .map_err(|_| DiscountAllocationError::AllocationFailure)?;
    for row in rows {
        let is_eligible = classify_cur_line(row).category() == ChargeCategory::Usage
            && row.amount().scaled_units() > 0
            && row.usage_amount().scaled_units() > 0;
        let Some(key) = is_eligible.then(|| LinkageKey::from_line(row)).flatten() else {
            continue;
        };
        match index.entry(key) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                let mut targets = Vec::new();
                targets
                    .try_reserve(1)
                    .map_err(|_| DiscountAllocationError::AllocationFailure)?;
                targets.push(*row);
                entry.insert(targets);
            }
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                entry
                    .get_mut()
                    .try_reserve(1)
                    .map_err(|_| DiscountAllocationError::AllocationFailure)?;
                entry.get_mut().push(*row);
            }
        }
    }
    Ok(index)
}

fn adapt_rows<'data>(
    export_rows: &[Cur2ExportRow<'data>],
) -> Result<Vec<Cur2Line<'data>>, DiscountAllocationError> {
    if export_rows.len() > MAX_CUR2_ROWS {
        return Err(DiscountAllocationError::TooManyRows);
    }
    Ok(adapt_cur2_rows(export_rows)?)
}

fn validate_unique_rows(rows: &[Cur2Line<'_>]) -> Result<(), DiscountAllocationError> {
    let mut row_numbers = HashSet::new();
    row_numbers
        .try_reserve(rows.len())
        .map_err(|_| DiscountAllocationError::AllocationFailure)?;
    for row in rows {
        if !row_numbers.insert(row.row_number()) {
            return Err(DiscountAllocationError::DuplicateRowNumber {
                row_number: row.row_number(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        AllocationScope, DeclaredCurRows, DeclaredDiscountOutcome, DiscountAllocationError,
        DiscountAllocationProvenance, DiscountQualification, ExportCompleteness, UnallocatedReason,
        allocate_declared_discounts, allocate_discount,
    };
    use crate::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow};
    use crate::prices::p01::Currency;

    fn row<'a>(
        row_number: usize,
        line_item_type: &'a str,
        amount: &'a str,
        currency: &'a str,
        resource_id: Option<&'a str>,
    ) -> Cur2ExportRow<'a> {
        Cur2ExportRow {
            row_number,
            line_item_type: Some(line_item_type),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-10-01T00:00:00Z"),
            payer_account: Some("123456789012"),
            usage_account: Some("210987654321"),
            region: Some("us-east-1"),
            service: Some("AmazonEC2"),
            usage: Some("BoxUsage:m7i.large"),
            usage_start: Some("2026-10-03T00:00:00Z"),
            usage_end: Some("2026-10-03T01:00:00Z"),
            usage_amount: Some("1"),
            amount: Some(amount),
            currency: Some(currency),
            resource_id,
            bedrock_model: None,
        }
    }

    fn declared<'a>(
        rows: &[Cur2ExportRow<'a>],
    ) -> Result<DeclaredCurRows<'a>, DiscountAllocationError> {
        DeclaredCurRows::from_rows(rows)
    }

    #[test]
    fn missing_usage_accounts_never_link_and_keep_discount_unallocated() {
        let discount = Cur2ExportRow {
            usage_account: None,
            ..row(12, "Discount", "-5.00", "USD", Some("i-1"))
        };
        let usage = Cur2ExportRow {
            usage_account: None,
            ..row(13, "Usage", "10.00", "USD", Some("i-1"))
        };
        let rows = [discount, usage];
        let declared_rows = declared(&rows).expect("missing usage accounts remain valid CUR rows");
        assert_eq!(
            allocate_discount(12, &declared_rows),
            Err(DiscountAllocationError::NoEligibleTarget {
                row_number: 12,
                remainder: crate::prices::p01::Money::new(-50_000_000_000, Currency::USD),
                scope: AllocationScope::ProvidedRowsOnly,
                export_completeness: ExportCompleteness::Unknown,
            }),
        );
        let outcomes = allocate_declared_discounts(&declared_rows)
            .expect("consumer records unlinked discount as unallocated");
        assert!(matches!(
            outcomes.outcomes().first(),
            Some(DeclaredDiscountOutcome::Unallocated {
                source_row_number: 12,
                amount,
                reason: UnallocatedReason::NoEligibleTarget,
                scope: AllocationScope::ProvidedRowsOnly,
                export_completeness: ExportCompleteness::Unknown,
            }) if amount.scaled_units() == -50_000_000_000
                && amount.currency() == Currency::USD
        ));
    }

    #[test]
    fn public_allocation_qualifies_declared_linkage_without_claiming_export_completeness() {
        let discount = row(10, "Discount", "-3.25", "USD", Some("i-1"));
        let usage = row(11, "Usage", "10.00", "USD", Some("i-1"));
        let rows = [discount, usage];
        let result = allocate_discount(10, &declared(&rows).expect("valid declared rows"))
            .expect("eligible declared discount allocates");

        assert_eq!(result.source_row_number(), 10);
        assert_eq!(result.allocations().len(), 1);
        assert_eq!(result.allocations()[0].row_number(), 11);
        assert_eq!(
            result.allocations()[0].amount().scaled_units(),
            -32_500_000_000
        );
        assert_eq!(result.remainder().scaled_units(), 0);
        assert_eq!(result.remainder().currency(), Currency::USD);
        assert_eq!(
            result.provenance(),
            DiscountAllocationProvenance::DeclaredCurLinkage
        );
        assert_eq!(result.scope(), AllocationScope::ProvidedRowsOnly);
        assert_eq!(result.export_completeness(), ExportCompleteness::Unknown);
        assert_eq!(
            result.qualification(),
            DiscountQualification::EligibleLinkedUsage
        );
    }

    #[test]
    fn no_eligible_target_after_eligible_input_retains_signed_discount() {
        let discount = row(20, "Discount", "-10.00", "USD", Some("i-1"));
        let linked_usage = row(21, "Usage", "100.00", "USD", Some("i-1"));
        let eligible_rows = [discount, linked_usage];
        let eligible = allocate_discount(20, &declared(&eligible_rows).expect("valid rows"))
            .expect("eligible allocation succeeds");
        assert_eq!(
            eligible.allocations()[0].amount().scaled_units(),
            -100_000_000_000
        );
        assert_eq!(
            eligible.qualification(),
            DiscountQualification::EligibleLinkedUsage
        );

        let unrelated_usage = row(22, "Usage", "10.00", "USD", Some("i-2"));
        let linked_fee = row(23, "Fee", "10.00", "USD", Some("i-1"));
        let no_target_rows = [discount, unrelated_usage, linked_fee];
        let declared_rows = declared(&no_target_rows).expect("valid rows");
        assert_eq!(
            allocate_discount(20, &declared_rows),
            Err(DiscountAllocationError::NoEligibleTarget {
                row_number: 20,
                remainder: crate::prices::p01::Money::new(-100_000_000_000, Currency::USD),
                scope: AllocationScope::ProvidedRowsOnly,
                export_completeness: ExportCompleteness::Unknown,
            }),
        );
        let consumer = allocate_declared_discounts(&declared_rows)
            .expect("provided discount rows produce visible outcomes");
        assert_eq!(consumer.outcomes().len(), 1);
        assert!(matches!(
            consumer.outcomes().first(),
            Some(DeclaredDiscountOutcome::Unallocated {
                source_row_number: 20,
                amount,
                reason: UnallocatedReason::NoEligibleTarget,
                scope: AllocationScope::ProvidedRowsOnly,
                export_completeness: ExportCompleteness::Unknown,
            }) if amount.scaled_units() == -100_000_000_000 && amount.currency() == Currency::USD
        ));
    }

    #[test]
    fn consumer_allocates_shared_usage_capacity_once_and_keeps_excess_visible() {
        let first = row(70, "Discount", "-7.50", "USD", Some("i-shared"));
        let second = row(71, "Discount", "-7.50", "USD", Some("i-shared"));
        let third = row(72, "Discount", "-2.00", "USD", Some("i-shared"));
        let usage = row(73, "Usage", "10.00", "USD", Some("i-shared"));
        let rows = [first, second, third, usage];
        let outcomes = allocate_declared_discounts(&declared(&rows).expect("valid rows"))
            .expect("declared discounts produce consumer outcomes");
        assert_eq!(outcomes.outcomes().len(), 3);
        assert!(matches!(
            outcomes.outcomes().first(),
            Some(DeclaredDiscountOutcome::Allocated(allocation))
                if allocation.allocations().first().is_some_and(|target| {
                    target.row_number() == 73
                        && target.amount().scaled_units() == -75_000_000_000
                })
                    && allocation.remainder().scaled_units() == 0
        ));
        assert!(matches!(
            outcomes.outcomes().get(1),
            Some(DeclaredDiscountOutcome::Allocated(allocation))
                if allocation.allocations().first().is_some_and(|target| {
                    target.row_number() == 73
                        && target.amount().scaled_units() == -25_000_000_000
                })
                    && allocation.remainder().scaled_units() == -50_000_000_000
        ));
        assert!(matches!(
            outcomes.outcomes().get(2),
            Some(DeclaredDiscountOutcome::Unallocated {
                source_row_number: 72,
                amount,
                reason: UnallocatedReason::NoRemainingEligibleCapacity,
                scope: AllocationScope::ProvidedRowsOnly,
                export_completeness: ExportCompleteness::Unknown,
            }) if amount.scaled_units() == -20_000_000_000
                && amount.currency() == Currency::USD
        ));
    }

    #[test]
    fn consumer_allocations_reject_when_shared_capacity_is_exhausted() {
        let first = row(70, "Discount", "-7.50", "USD", Some("i-shared"));
        let second = row(71, "Discount", "-7.50", "USD", Some("i-shared"));
        let third = row(72, "Discount", "-2.00", "USD", Some("i-shared"));
        let usage = row(73, "Usage", "10.00", "USD", Some("i-shared"));
        let rows = [first, second, third, usage];
        let outcomes = allocate_declared_discounts(&declared(&rows).expect("valid rows"))
            .expect("consumer records allocated and unallocated amounts");
        assert_eq!(outcomes.outcomes().len(), 3);
        assert!(matches!(
            outcomes.outcomes().get(1),
            Some(DeclaredDiscountOutcome::Allocated(allocation))
                if allocation.allocations().first().is_some_and(|target| {
                    target.row_number() == 73
                        && target.amount().scaled_units() == -25_000_000_000
                })
                    && allocation.remainder().scaled_units() == -50_000_000_000
        ));
        assert!(matches!(
            outcomes.outcomes().get(2),
            Some(DeclaredDiscountOutcome::Unallocated {
                source_row_number: 72,
                amount,
                reason: UnallocatedReason::NoRemainingEligibleCapacity,
                scope: AllocationScope::ProvidedRowsOnly,
                export_completeness: ExportCompleteness::Unknown,
            }) if amount.scaled_units() == -20_000_000_000
        ));
    }

    #[test]
    fn source_presence_category_and_declared_linkage_are_checked() {
        let discount = row(30, "Discount", "-11.00", "USD", Some("i-1"));
        let usage = row(31, "Usage", "10.00", "USD", Some("i-1"));
        let unrelated_usage = row(32, "Usage", "10.00", "USD", Some("i-other"));
        let no_link = [discount, unrelated_usage];
        assert_eq!(
            allocate_discount(30, &declared(&no_link).expect("valid declared rows")),
            Err(DiscountAllocationError::NoEligibleTarget {
                row_number: 30,
                remainder: crate::prices::p01::Money::new(-110_000_000_000, Currency::USD),
                scope: AllocationScope::ProvidedRowsOnly,
                export_completeness: ExportCompleteness::Unknown,
            }),
        );
        assert_eq!(
            allocate_discount(30, &declared(&[usage]).expect("valid rows")),
            Err(DiscountAllocationError::MissingSourceRow { row_number: 30 }),
        );

        let wrong_category = row(30, "Usage", "-11.00", "USD", Some("i-1"));
        assert_eq!(
            allocate_discount(30, &declared(&[wrong_category]).expect("valid rows")),
            Err(DiscountAllocationError::InvalidSourceCategory { row_number: 30 }),
        );

        let unrelated_usage = row(32, "Usage", "10.00", "USD", Some("i-other"));
        let no_link = [discount, unrelated_usage];
        assert_eq!(
            allocate_discount(30, &declared(&no_link).expect("valid rows")),
            Err(DiscountAllocationError::NoEligibleTarget {
                row_number: 30,
                remainder: crate::prices::p01::Money::new(-110_000_000_000, Currency::USD),
                scope: AllocationScope::ProvidedRowsOnly,
                export_completeness: ExportCompleteness::Unknown,
            }),
        );
    }

    #[test]
    fn signed_credit_and_excess_discount_preserve_all_amounts() {
        let credit = row(40, "Credit", "2.00", "USD", Some("i-credit"));
        let usage = row(41, "Usage", "1.25", "USD", Some("i-credit"));
        let credit_rows = [credit, usage];
        let positive = allocate_discount(40, &declared(&credit_rows).expect("valid credit rows"))
            .expect("credit allocates");
        assert_eq!(
            positive.allocations()[0].amount().scaled_units(),
            12_500_000_000
        );
        assert_eq!(positive.remainder().scaled_units(), 7_500_000_000);
        assert_eq!(
            positive.allocations()[0].amount().scaled_units() + positive.remainder().scaled_units(),
            20_000_000_000,
        );

        let excess = row(50, "Discount", "-15.00", "USD", Some("i-excess"));
        let capacity = row(51, "Usage", "10.00", "USD", Some("i-excess"));
        let excess_rows = [excess, capacity];
        let negative = allocate_discount(50, &declared(&excess_rows).expect("valid excess rows"))
            .expect("excess discount allocates without clamping");
        assert_eq!(
            negative.allocations()[0].amount().scaled_units(),
            -100_000_000_000
        );
        assert_eq!(negative.remainder().scaled_units(), -50_000_000_000);
        assert_eq!(
            negative.allocations()[0].amount().scaled_units() + negative.remainder().scaled_units(),
            -150_000_000_000,
        );
    }

    #[test]
    fn malformed_duplicate_and_currency_mismatch_inputs_reject_atomically() {
        let discount = row(60, "Discount", "-15.00", "USD", Some("i-1"));
        let usage = row(61, "Usage", "10.00", "USD", Some("i-1"));
        assert_eq!(
            declared(&[discount, usage, usage]),
            Err(DiscountAllocationError::DuplicateRowNumber { row_number: 61 }),
        );

        let eur_usage = row(62, "Usage", "10.00", "EUR", Some("i-1"));
        assert_eq!(
            allocate_discount(
                60,
                &declared(&[discount, usage, eur_usage]).expect("valid rows")
            ),
            Err(DiscountAllocationError::CurrencyMismatch { row_number: 62 }),
        );

        let malformed = Cur2ExportRow {
            usage_amount: Some("not-money"),
            ..usage
        };
        assert!(matches!(
            declared(&[discount, malformed]),
            Err(DiscountAllocationError::Cur2Adapter(
                Cur2AdapterError::InvalidUsageAmount { row_number: 61, .. }
            )),
        ));
    }
}
