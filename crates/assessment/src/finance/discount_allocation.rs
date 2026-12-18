use crate::finance::charge_category::{ChargeCategory, classify_cur_line};
use crate::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportManifest, Cur2ExportRow, Cur2Line, MAX_CUR2_ROWS,
    ValidatedCur2Export, adapt_cur2_rows,
};
use crate::prices::p01::Money;
use std::collections::HashSet;
use thiserror::Error;

mod decision;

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscountAllocation {
    source_row_number: usize,
    allocations: Vec<AllocatedChargeGroup>,
    unallocated_remainder: Money,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl DiscountAllocation {
    pub const fn source_row_number(&self) -> usize {
        self.source_row_number
    }

    pub fn allocations(&self) -> &[AllocatedChargeGroup] {
        &self.allocations
    }

    pub const fn unallocated_remainder(&self) -> Money {
        self.unallocated_remainder
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartialDiscountAllocation {
    source_row_number: usize,
    observed_allocations: Vec<AllocatedChargeGroup>,
    observed_remainder: Money,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl PartialDiscountAllocation {
    pub const fn source_row_number(&self) -> usize {
        self.source_row_number
    }

    pub fn observed_allocations(&self) -> &[AllocatedChargeGroup] {
        &self.observed_allocations
    }

    pub const fn observed_remainder(&self) -> Money {
        self.observed_remainder
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartialUsageEvidence<'data> {
    rows: Vec<Cur2Line<'data>>,
}

impl<'data> PartialUsageEvidence<'data> {
    pub fn from_rows(
        export_rows: &[Cur2ExportRow<'data>],
    ) -> Result<Self, DiscountAllocationError> {
        Ok(Self {
            rows: adapt_usage_rows(export_rows)?,
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompleteCurEvidence<'source, 'data> {
    manifest: Cur2ExportManifest<'source>,
    rows: Vec<Cur2Line<'data>>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'source, 'data> CompleteCurEvidence<'source, 'data> {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.manifest.expected_row_count == validated_export.manifest.expected_row_count,
        result.manifest.identity@ == validated_export.manifest.identity@,
        result.manifest.content_digest == validated_export.manifest.content_digest,
        result.rows@.len() == validated_export.manifest.expected_row_count,
    ))]
    pub fn from_complete_export(validated_export: ValidatedCur2Export<'source, 'data>) -> Self {
        let (manifest, rows) = validated_export.into_parts();
        Self { manifest, rows }
    }

    pub const fn manifest(&self) -> Cur2ExportManifest<'source> {
        self.manifest
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum DiscountAllocationError {
    #[error("source row {row_number} is not an explicit discount or credit")]
    InvalidSourceCategory { row_number: usize },
    #[error("unverified CUR2 rows cannot be published as a completed allocation")]
    PartialEvidence(PartialDiscountAllocation),
    #[error(
        "complete CUR2 evidence contains no eligible linked usage target; discount remains unallocated"
    )]
    NoEligibleTarget(DiscountAllocation),
    #[error(transparent)]
    Cur2Adapter(#[from] Cur2AdapterError),
    #[error("discount has more than {MAX_CUR2_ROWS} candidate input rows")]
    TooManyRows,
    #[error("CUR row number {row_number} occurs more than once in allocation input")]
    DuplicateRowNumber { row_number: usize },
    #[error("could not reserve space for discount allocations")]
    AllocationFailure,
    #[error("linked usage row {row_number} has a different currency")]
    CurrencyMismatch { row_number: usize },
    #[error("discount remainder arithmetic overflowed")]
    RemainderOverflow,
}

pub fn allocate_discount<'data>(
    discount: &Cur2Line<'data>,
    usage_evidence: PartialUsageEvidence<'data>,
) -> Result<PartialDiscountAllocation, DiscountAllocationError> {
    let (allocation, _) = calculate_discount(discount, usage_evidence.rows)?;
    Err(DiscountAllocationError::PartialEvidence(allocation))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    complete_discount_result_matches(discount, &usage_evidence, result),
))]
pub fn allocate_discount_complete<'data>(
    discount: &Cur2Line<'data>,
    usage_evidence: CompleteCurEvidence<'_, 'data>,
) -> Result<DiscountAllocation, DiscountAllocationError> {
    let (observed, has_eligible_target) = calculate_discount(discount, usage_evidence.rows)?;
    let allocation = DiscountAllocation {
        source_row_number: observed.source_row_number,
        allocations: observed.observed_allocations,
        unallocated_remainder: observed.observed_remainder,
    };
    if has_eligible_target {
        Ok(allocation)
    } else {
        Err(DiscountAllocationError::NoEligibleTarget(allocation))
    }
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn discount_result_matches(
        discount: &Cur2Line<'_>,
        rows: Seq<Cur2Line<'_>>,
        result: Result<(PartialDiscountAllocation, bool), DiscountAllocationError>,
    ) -> bool {
        match result {
            Ok((allocation, has_target)) =>
                allocation.source_row_number() == discount.row_number()
                    && decision::allocation_total_with_remainder(
                        allocation.observed_allocations@,
                        allocation.observed_remainder.scaled_units() as int,
                    ) == discount.amount().scaled_units() as int
                    && decision::allocations_linked(
                        discount,
                        rows,
                        rows.len(),
                        allocation.observed_allocations@,
                    )
                    && has_target == decision::has_linked_usage(discount, rows),
            Err(_) => true,
        }
    }

    closed spec fn complete_discount_result_matches(
        discount: &Cur2Line<'_>,
        evidence: &CompleteCurEvidence<'_, '_>,
        result: Result<DiscountAllocation, DiscountAllocationError>,
    ) -> bool {
        match result {
            Ok(allocation) =>
                allocation.source_row_number() == discount.row_number()
                    && decision::allocation_total_with_remainder(
                        allocation.allocations@,
                        allocation.unallocated_remainder.scaled_units() as int,
                    ) == discount.amount().scaled_units() as int
                    && decision::allocations_linked(
                        discount,
                        evidence.rows@,
                        evidence.rows@.len(),
                        allocation.allocations@,
                    )
                    && decision::has_linked_usage(discount, evidence.rows@)
                    && (discount.amount().scaled_units() != 0
                        ==> allocation.allocations@.len() > 0),
            Err(DiscountAllocationError::NoEligibleTarget(allocation)) =>
                allocation.source_row_number() == discount.row_number()
                    && allocation.allocations@.len() == 0
                    && allocation.unallocated_remainder == discount.amount()
                    && decision::allocation_total_with_remainder(
                        allocation.allocations@,
                        allocation.unallocated_remainder.scaled_units() as int,
                    ) == discount.amount().scaled_units() as int
                    && decision::allocations_linked(
                        discount,
                        evidence.rows@,
                        evidence.rows@.len(),
                        allocation.allocations@,
                    )
                    && !decision::has_linked_usage(discount, evidence.rows@),
            Err(_) => true,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    discount_result_matches(discount, rows@, result),
))]
fn calculate_discount<'data>(
    discount: &Cur2Line<'data>,
    mut rows: Vec<Cur2Line<'data>>,
) -> Result<(PartialDiscountAllocation, bool), DiscountAllocationError> {
    let source_category = classify_cur_line(discount).category();
    if source_category != ChargeCategory::Discount && source_category != ChargeCategory::Credit {
        return Err(DiscountAllocationError::InvalidSourceCategory {
            row_number: discount.row_number(),
        });
    }
    validate_unique_rows(&rows)?;
    let amount = discount.amount();
    if !rows.contains(discount) {
        return Err(DiscountAllocationError::PartialEvidence(
            PartialDiscountAllocation {
                source_row_number: discount.row_number(),
                observed_allocations: Vec::new(),
                observed_remainder: amount,
            },
        ));
    }

    rows.sort_unstable_by_key(|row| row.row_number());
    let currency = amount.currency();
    let mut has_eligible_target = false;
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= rows.len(),
            has_eligible_target == decision::has_linked_usage_before(
                discount,
                rows@,
                index as int,
            ),
        decreases rows.len() - index,
    ))]
    while let Some(usage) = rows.get(index) {
        let linked = decision::linked_cur_rows(discount, usage);
        let eligible = decision::is_usage_line(usage.line_item_type());
        if linked && eligible {
            if usage.currency() != currency {
                return Err(DiscountAllocationError::CurrencyMismatch {
                    row_number: usage.row_number(),
                });
            }
            has_eligible_target |= usage.amount().scaled_units() > 0;
        }
        index = index.saturating_add(1);
    }

    let allocation = allocate_linked_usage(discount, &rows)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(has_eligible_target == decision::has_linked_usage(discount, rows@));
    }
    Ok((allocation, has_eligible_target))
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn allocation_result_matches(
        discount: &Cur2Line<'_>,
        rows: Seq<Cur2Line<'_>>,
        result: Result<PartialDiscountAllocation, DiscountAllocationError>,
    ) -> bool {
        match result {
            Ok(allocation) =>
                allocation.source_row_number() == discount.row_number()
                    && decision::allocation_total_with_remainder(
                        allocation.observed_allocations@,
                        allocation.observed_remainder.scaled_units() as int,
                    ) == discount.amount().scaled_units() as int
                    && decision::allocations_linked(
                        discount,
                        rows,
                        rows.len(),
                        allocation.observed_allocations@,
                    ),
            Err(_) => true,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    allocation_result_matches(discount, rows@, result),
))]
fn allocate_linked_usage(
    discount: &Cur2Line<'_>,
    rows: &[Cur2Line<'_>],
) -> Result<PartialDiscountAllocation, DiscountAllocationError> {
    let amount = discount.amount();
    let currency = amount.currency();
    let mut remaining = amount.scaled_units();
    let mut allocations = Vec::new();
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= rows.len(),
            remaining as int
                + decision::allocated_total(allocations@, allocations@.len() as int)
                == amount.scaled_units() as int,
            decision::allocations_linked(discount, rows@, index as int, allocations@),
        decreases rows.len() - index,
    ))]
    while let Some(usage) = rows.get(index) {
        let allocated = decision::allocate_for_target(
            remaining,
            usage.amount().scaled_units(),
            decision::linked_cur_rows(discount, usage),
            decision::is_usage_line(usage.line_item_type()),
        );
        if allocated != 0 {
            remaining = remaining
                .checked_sub(allocated)
                .ok_or(DiscountAllocationError::RemainderOverflow)?;
            allocations
                .try_reserve(1)
                .map_err(|_| DiscountAllocationError::AllocationFailure)?;
            allocations.push(AllocatedChargeGroup {
                row_number: usage.row_number(),
                amount: Money::new(allocated, currency),
            });
            #[cfg(inventory_verus)]
            proof! {
                assert(decision::linked_cur_rows(discount, usage));
                assert(decision::is_usage_line(usage.line_item_type()));
                assert(usage.amount().scaled_units() > 0);
            }
        }
        index = index.saturating_add(1);
    }
    Ok(PartialDiscountAllocation {
        source_row_number: discount.row_number(),
        observed_allocations: allocations,
        observed_remainder: Money::new(remaining, currency),
    })
}

fn adapt_usage_rows<'data>(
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
        CompleteCurEvidence, DiscountAllocationError, PartialDiscountAllocation,
        PartialUsageEvidence, allocate_discount, allocate_discount_complete,
    };
    use crate::finance::cur2_adapter::{
        Cur2ExportManifest, Cur2ExportRow, Cur2Line, ValidatedCur2Export, adapt_cur2_row,
        ingest_complete_cur2_export,
    };
    use crate::prices::p01::Currency;

    fn row<'a>(
        row_number: usize,
        line_item_type: &'a str,
        amount: &'a str,
        usage: &'a str,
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
            usage: Some(usage),
            usage_start: Some("2026-10-03T00:00:00Z"),
            usage_end: Some("2026-10-03T01:00:00Z"),
            usage_amount: Some("1"),
            amount: Some(amount),
            currency: Some("USD"),
            resource_id,
        }
    }

    fn adapt<'a>(row: &Cur2ExportRow<'a>) -> Cur2Line<'a> {
        adapt_cur2_row(row).expect("valid allocation fixture")
    }

    fn update_text(digest: &mut sha2::Sha256, value: Option<&str>) {
        use sha2::Digest;
        match value {
            Some(value) => {
                digest.update([1]);
                digest.update((value.len() as u128).to_be_bytes());
                digest.update(value.as_bytes());
            }
            None => digest.update([0]),
        }
    }

    fn export_content_digest(identity: &str, rows: &[Cur2ExportRow<'_>]) -> [u8; 32] {
        use sha2::Digest;
        let mut digest = sha2::Sha256::new();
        digest.update(b"inventory-assessment-cur2-export-v1");
        update_text(&mut digest, Some(identity));
        digest.update((rows.len() as u128).to_be_bytes());
        for row in rows {
            digest.update((row.row_number as u128).to_be_bytes());
            update_text(&mut digest, row.line_item_type);
            update_text(&mut digest, row.reservation_arn);
            update_text(&mut digest, row.bill_billing_period_start_date);
            update_text(&mut digest, row.payer_account);
            update_text(&mut digest, row.usage_account);
            update_text(&mut digest, row.region);
            update_text(&mut digest, row.service);
            update_text(&mut digest, row.usage);
            update_text(&mut digest, row.usage_start);
            update_text(&mut digest, row.usage_end);
            update_text(&mut digest, row.usage_amount);
            update_text(&mut digest, row.amount);
            update_text(&mut digest, row.currency);
            update_text(&mut digest, row.resource_id);
        }
        digest.finalize().into()
    }

    fn validated_export<'source, 'data>(
        identity: &'source str,
        manifest_rows: &[Cur2ExportRow<'_>],
        submitted_rows: &'source [Cur2ExportRow<'data>],
    ) -> ValidatedCur2Export<'source, 'data> {
        let manifest = Cur2ExportManifest::new(
            identity,
            manifest_rows.len(),
            export_content_digest(identity, manifest_rows),
        )
        .expect("independent CUR2 source manifest fixture");
        ingest_complete_cur2_export(manifest, submitted_rows)
            .expect("complete CUR2 export rows validate")
    }

    #[test]
    fn complete_export_rows_enable_allocation_and_no_target_stays_visible() {
        let discount_row = row(70, "Discount", "-3.25", "BoxUsage:m7i.large", Some("i-1"));
        let usage_row = row(71, "Usage", "10.00", "BoxUsage:m7i.large", Some("i-1"));
        let complete_rows = [discount_row, usage_row];
        let submitted_rows = [discount_row, usage_row];
        let validated =
            validated_export("cur2://2026-10/complete", &complete_rows, &submitted_rows);
        let evidence = CompleteCurEvidence::from_complete_export(validated);
        let allocation = allocate_discount_complete(&adapt(&discount_row), evidence)
            .expect("validated linked usage allocates");
        assert_eq!(allocation.source_row_number(), 70);
        assert_eq!(allocation.allocations().len(), 1);
        assert_eq!(allocation.allocations()[0].row_number(), 71);
        assert_eq!(
            allocation.allocations()[0].amount().scaled_units(),
            -32_500_000_000
        );
        assert_eq!(allocation.unallocated_remainder().scaled_units(), 0);

        let unrelated = row(72, "Usage", "10.00", "BoxUsage:m7i.large", Some("i-2"));
        let no_target_rows = [discount_row, unrelated];
        let no_target_submission = [discount_row, unrelated];
        let no_target_validated = validated_export(
            "cur2://2026-10/no-target",
            &no_target_rows,
            &no_target_submission,
        );
        let no_target_evidence = CompleteCurEvidence::from_complete_export(no_target_validated);
        match allocate_discount_complete(&adapt(&discount_row), no_target_evidence) {
            Err(DiscountAllocationError::NoEligibleTarget(allocation)) => {
                assert!(allocation.allocations().is_empty());
                assert_eq!(
                    allocation.unallocated_remainder().scaled_units(),
                    -32_500_000_000
                );
                assert_eq!(allocation.unallocated_remainder().currency(), Currency::USD);
            }
            Err(error) => panic!("expected visible unallocated discount, got {error}"),
            Ok(_) => panic!("no linked target cannot report successful allocation"),
        }
    }

    #[test]
    fn caller_fabricated_or_mismatched_rows_never_publish_complete_allocation() {
        let discount_row = row(70, "Discount", "-3.25", "BoxUsage:m7i.large", Some("i-1"));
        let linked_usage = row(71, "Usage", "10.00", "BoxUsage:m7i.large", Some("i-1"));
        let discount = adapt(&discount_row);

        let fabricated_rows = [discount_row, linked_usage];
        let fabricated = expect_partial(&discount, &fabricated_rows);
        assert_eq!(fabricated.observed_allocations().len(), 1);
        assert_eq!(fabricated.observed_allocations()[0].row_number(), 71);
        assert_eq!(
            fabricated.observed_allocations()[0].amount().scaled_units(),
            -32_500_000_000
        );
        assert_eq!(fabricated.observed_remainder().scaled_units(), 0);

        let mismatched_usage = row(72, "Usage", "10.00", "BoxUsage:m7i.xlarge", Some("i-1"));
        let mismatched_rows = [discount_row, mismatched_usage];
        let mismatched = expect_partial(&discount, &mismatched_rows);
        assert!(mismatched.observed_allocations().is_empty());
        assert_eq!(
            mismatched.observed_remainder().scaled_units(),
            -32_500_000_000
        );
    }

    fn expect_partial(
        source: &Cur2Line<'_>,
        rows: &[Cur2ExportRow<'_>],
    ) -> PartialDiscountAllocation {
        let evidence = PartialUsageEvidence::from_rows(rows).expect("valid partial CUR2 rows");
        match allocate_discount(source, evidence) {
            Err(DiscountAllocationError::PartialEvidence(allocation)) => allocation,
            Err(error) => panic!("expected partial evidence error, got {error}"),
            Ok(_) => panic!("partial evidence must not report a completed allocation"),
        }
    }

    #[test]
    fn partial_rows_preserve_unallocated_discount_without_success() {
        let source_row = row(10, "Discount", "-3.25", "BoxUsage:m7i.large", Some("i-1"));
        let usage_row = row(11, "Usage", "10.00", "BoxUsage:m7i.large", Some("i-1"));
        let source = adapt(&source_row);

        let missing_source = expect_partial(&source, &[usage_row]);
        assert!(missing_source.observed_allocations().is_empty());
        assert_eq!(
            missing_source.observed_remainder().scaled_units(),
            -32_500_000_000
        );
        assert_eq!(
            missing_source.observed_remainder().currency(),
            Currency::USD
        );

        let source_only = expect_partial(&source, &[source_row]);
        assert!(source_only.observed_allocations().is_empty());
        assert_eq!(
            source_only.observed_remainder().scaled_units(),
            -32_500_000_000
        );
        assert_eq!(source_only.observed_remainder().currency(), Currency::USD);
    }

    #[test]
    fn partial_usage_evidence_requires_positive_resource_linkage() {
        let source_row = row(20, "Discount", "-3.25", "BoxUsage:m7i.large", Some("i-1"));
        let wrong_usage_row = row(21, "Usage", "10.00", "BoxUsage:m7i.xlarge", Some("i-1"));
        let source_without_resource_row = row(24, "Discount", "-3.25", "BoxUsage:m7i.large", None);
        let usage_without_resource_row = row(25, "Usage", "10.00", "BoxUsage:m7i.large", None);
        let source = adapt(&source_row);
        let source_without_resource = adapt(&source_without_resource_row);

        for target_row in [
            wrong_usage_row,
            row(22, "Usage", "10.00", "BoxUsage:m7i.large", None),
        ] {
            let export_rows = [source_row, target_row];
            let result = expect_partial(&source, &export_rows);
            assert!(result.observed_allocations().is_empty());
            assert_eq!(result.observed_remainder().scaled_units(), -32_500_000_000);
        }

        let export_rows = [source_without_resource_row, usage_without_resource_row];
        let result = expect_partial(&source_without_resource, &export_rows);
        assert!(result.observed_allocations().is_empty());
        assert_eq!(result.observed_remainder().scaled_units(), -32_500_000_000);

        let linked_row = row(23, "Usage", "10.00", "BoxUsage:m7i.large", Some("i-1"));
        let export_rows = [source_row, linked_row];
        let result = expect_partial(&source, &export_rows);
        assert_eq!(result.observed_allocations().len(), 1);
        assert_eq!(result.observed_allocations()[0].row_number(), 23);
        assert_eq!(
            result.observed_allocations()[0].amount().scaled_units(),
            -32_500_000_000
        );
        assert_eq!(result.observed_remainder().scaled_units(), 0);
    }

    #[test]
    fn a_truncated_slice_cannot_publish_a_successful_allocation() {
        let source_row = row(40, "Discount", "-15.00", "BoxUsage:m7i.large", Some("i-1"));
        let first_usage = row(41, "Usage", "10.00", "BoxUsage:m7i.large", Some("i-1"));
        let omitted_usage = row(42, "Usage", "10.00", "BoxUsage:m7i.large", Some("i-1"));
        let source = adapt(&source_row);

        let partial = expect_partial(&source, &[source_row, first_usage]);
        assert_eq!(partial.observed_allocations().len(), 1);
        assert_eq!(partial.observed_allocations()[0].row_number(), 41);
        assert_eq!(
            partial.observed_allocations()[0].amount().scaled_units(),
            -100_000_000_000
        );
        assert_eq!(partial.observed_remainder().scaled_units(), -50_000_000_000);
        assert_eq!(
            partial.observed_allocations()[0].amount().scaled_units()
                + partial.observed_remainder().scaled_units(),
            source.amount().scaled_units(),
        );

        let complete_rows = [source_row, first_usage, omitted_usage];
        let complete_rows_are_still_partial = expect_partial(&source, &complete_rows);
        let identity = "cur2://2026-10/truncated-case";
        let manifest = Cur2ExportManifest::new(
            identity,
            complete_rows.len(),
            export_content_digest(identity, &complete_rows),
        )
        .expect("the independent manifest binds identity, count, and content");
        assert_eq!(
            ingest_complete_cur2_export(manifest, &[source_row, first_usage]),
            Err(
                crate::finance::cur2_adapter::Cur2AdapterError::ManifestRowCountMismatch {
                    expected: complete_rows.len(),
                    actual: 2,
                }
            ),
        );
        let substituted_row = row(42, "Usage", "11.00", "BoxUsage:m7i.large", Some("i-1"));
        let substituted_rows = [source_row, first_usage, substituted_row];

        assert_eq!(
            ingest_complete_cur2_export(manifest, &substituted_rows),
            Err(crate::finance::cur2_adapter::Cur2AdapterError::ManifestContentMismatch),
        );
        let validated_source = ingest_complete_cur2_export(manifest, &complete_rows)
            .expect("the independent manifest validates all committed rows");
        assert_eq!(
            validated_source.manifest().expected_row_count(),
            complete_rows.len()
        );
        assert_eq!(
            complete_rows_are_still_partial.observed_allocations().len(),
            2
        );
        assert_eq!(
            complete_rows_are_still_partial
                .observed_remainder()
                .scaled_units(),
            0
        );

        let evidence = CompleteCurEvidence::from_complete_export(validated_source);
        let allocation = allocate_discount_complete(&source, evidence)
            .expect("complete linked rows publish their allocation");
        assert_eq!(allocation.allocations().len(), 2);
        assert_eq!(allocation.allocations()[0].row_number(), 41);
        assert_eq!(allocation.allocations()[1].row_number(), 42);
        assert_eq!(allocation.unallocated_remainder().scaled_units(), 0);
    }

    #[test]
    fn repeated_row_numbers_cannot_spend_capacity_twice() {
        let source_row = row(30, "Discount", "-15.00", "BoxUsage:m7i.large", Some("i-1"));
        let target_row = row(31, "Usage", "10.00", "BoxUsage:m7i.large", Some("i-1"));
        let source = adapt(&source_row);
        let repeated_rows = [target_row, target_row];
        let repeated_export = [source_row, repeated_rows[0], repeated_rows[1]];
        assert_eq!(
            PartialUsageEvidence::from_rows(&repeated_export)
                .and_then(|evidence| allocate_discount(&source, evidence))
                .map(|_| ()),
            Err(DiscountAllocationError::DuplicateRowNumber { row_number: 31 }),
        );

        let export_rows = [source_row, target_row];
        let result = expect_partial(&source, &export_rows);
        assert_eq!(
            result.observed_allocations()[0].amount().scaled_units(),
            -100_000_000_000
        );
        assert_eq!(result.observed_remainder().scaled_units(), -50_000_000_000);
        assert_eq!(
            result.observed_allocations()[0].amount().scaled_units()
                + result.observed_remainder().scaled_units(),
            source.amount().scaled_units(),
        );
    }
}
