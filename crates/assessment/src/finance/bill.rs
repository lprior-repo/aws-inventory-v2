#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

use crate::finance::cur2_adapter::Cur2Line;
use crate::finance::cur_line::BillingPeriod;
use crate::prices::p01::{Currency, Money, PriceError};
use std::cmp::Ordering;
use thiserror::Error;

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const MAX_BILL_FILES: usize = 4096;
pub const MAX_BILL_LINES: usize = 100_000;
pub const MAX_BILL_FILE_ID_BYTES: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillFile<'rows, 'data> {
    file_id: &'rows str,
    lines: &'rows [Cur2Line<'data>],
}

impl<'rows, 'data> BillFile<'rows, 'data> {
    pub const fn new(file_id: &'rows str, lines: &'rows [Cur2Line<'data>]) -> Self {
        Self { file_id, lines }
    }

    pub const fn file_id(self) -> &'rows str {
        self.file_id
    }

    pub const fn lines(self) -> &'rows [Cur2Line<'data>] {
        self.lines
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillKey<'a> {
    payer_account: &'a str,
    usage_account: &'a str,
    region: &'a str,
    service: &'a str,
    usage: &'a str,
    period: BillingPeriod<'a>,
    currency: Currency,
    resource_id: Option<&'a str>,
}

impl<'a> BillKey<'a> {
    pub const fn payer_account(self) -> &'a str {
        self.payer_account
    }

    pub const fn usage_account(self) -> &'a str {
        self.usage_account
    }

    pub const fn region(self) -> &'a str {
        self.region
    }

    pub const fn service(self) -> &'a str {
        self.service
    }

    pub const fn usage(self) -> &'a str {
        self.usage
    }

    pub const fn period(self) -> BillingPeriod<'a> {
        self.period
    }

    pub const fn currency(self) -> Currency {
        self.currency
    }

    pub const fn resource_id(self) -> Option<&'a str> {
        self.resource_id
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillTotal<'a> {
    key: BillKey<'a>,
    charges: Money,
    credits: Money,
    net: Money,
}

impl<'a> BillTotal<'a> {
    pub const fn key(self) -> BillKey<'a> {
        self.key
    }

    pub const fn charges(self) -> Money {
        self.charges
    }

    pub const fn credits(self) -> Money {
        self.credits
    }

    pub const fn net(self) -> Money {
        self.net
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillReconciliation<'a> {
    file_count: usize,
    line_count: usize,
    totals: Vec<BillTotal<'a>>,
}

impl<'a> BillReconciliation<'a> {
    pub const fn file_count(&self) -> usize {
        self.file_count
    }

    pub const fn line_count(&self) -> usize {
        self.line_count
    }

    pub fn totals(&self) -> &[BillTotal<'a>] {
        &self.totals
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum BillError<'a> {
    #[error("bill input has more than {MAX_BILL_FILES} files")]
    TooManyFiles,
    #[error("bill input has more than {MAX_BILL_LINES} CUR lines")]
    TooManyLines,
    #[error("bill file identifier is empty or contains only whitespace")]
    InvalidFileId,
    #[error("bill file identifier exceeds {MAX_BILL_FILE_ID_BYTES} bytes")]
    FileIdTooLong,
    #[error("bill file identifier contains a control character")]
    FileIdControlCharacter,
    #[error("bill file was already accepted: {file_id}")]
    DuplicateFileId { file_id: &'a str },
    #[error("could not reserve space for bill reconciliation")]
    AllocationFailure,
    #[error("bill amount arithmetic failed: {0}")]
    Amount(#[from] PriceError),
}

pub type BillingError<'a> = BillError<'a>;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 4096]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (count <= MAX_BILL_FILES),))]
fn file_count_admitted(count: usize) -> bool {
    count <= MAX_BILL_FILES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 100000]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (count <= MAX_BILL_LINES),))]
fn line_count_admitted(count: usize) -> bool {
    count <= MAX_BILL_LINES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(byte_len: usize, has_visible_character: bool) -> bool[
        has_visible_character && byte_len > 0 && byte_len <= 4096
    ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == (has_visible_character && byte_len > 0 && byte_len <= MAX_BILL_FILE_ID_BYTES),
    )
)]
fn file_id_admitted(byte_len: usize, has_visible_character: bool) -> bool {
    has_visible_character && byte_len > 0 && byte_len <= MAX_BILL_FILE_ID_BYTES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: &str, right: &str) -> bool[left@ == right@]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(equal => ensures equal == (left@ == right@),)
)]
fn same_file_id(left: &str, right: &str) -> bool {
    left == right
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
struct Contribution<'a> {
    key: BillKey<'a>,
    amount: Money,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SignedAmount {
    #[cfg_attr(flux, flux::variant(SignedAmount[0]))]
    Zero,
    #[cfg_attr(flux, flux::variant(SignedAmount[1]))]
    Charge,
    #[cfg_attr(flux, flux::variant(SignedAmount[2]))]
    Credit,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(amount: i128) -> SignedAmount[if amount > 0 { 1 } else if amount < 0 { 2 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == signed_amount_spec(amount),))]
fn signed_amount(amount: i128) -> SignedAmount {
    if amount > 0 {
        SignedAmount::Charge
    } else if amount < 0 {
        SignedAmount::Credit
    } else {
        SignedAmount::Zero
    }
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn duplicate_file_exists<'rows, 'data>(
        files: Seq<BillFile<'rows, 'data>>,
    ) -> bool {
        exists|left: int, right: int|
            0 <= left < right < files.len()
                && files[left].file_id@ == files[right].file_id@
    }

    closed spec fn signed_amount_spec(amount: i128) -> SignedAmount {
        if amount > 0 { SignedAmount::Charge }
        else if amount < 0 { SignedAmount::Credit }
        else { SignedAmount::Zero }
    }

    closed spec fn checked_signed_sum(left: i128, right: i128) -> Result<i128, PriceError> {
        if i128::MIN as int <= left as int + right as int <= i128::MAX as int {
            Ok((left as int + right as int) as i128)
        } else {
            Err(PriceError::Overflow)
        }
    }

    closed spec fn reconciled_total_result<'a>(
        key: BillKey<'a>,
        charges: Money,
        credits: Money,
    ) -> Result<BillTotal<'a>, PriceError> {
        match checked_signed_sum(charges.units(), credits.units()) {
            Ok(net) => Ok(BillTotal {
                key,
                charges,
                credits,
                net: Money::from_parts(net, key.currency),
            }),
            Err(error) => Err(error),
        }
    }

    closed spec fn signed_split_result(
        charges: i128,
        credits: i128,
        amount: i128,
    ) -> Result<(i128, i128), PriceError> {
        if amount > 0 {
            match checked_signed_sum(charges, amount) {
                Ok(total) => Ok((total, credits)),
                Err(error) => Err(error),
            }
        } else if amount < 0 {
            match checked_signed_sum(credits, amount) {
                Ok(total) => Ok((charges, total)),
                Err(error) => Err(error),
            }
        } else {
            Ok((charges, credits))
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == reconciled_total_result(key, charges, credits),
    result.is_ok() ==> result->Ok_0.key == key,
    result.is_ok() ==> result->Ok_0.charges == charges,
    result.is_ok() ==> result->Ok_0.credits == credits,
    result.is_ok() ==> result->Ok_0.net.units() as int
        == charges.units() as int + credits.units() as int,
    result.is_ok() ==> result->Ok_0.net.denomination() == key.currency,
))]
fn publish_total<'a>(
    key: BillKey<'a>,
    charges: Money,
    credits: Money,
) -> Result<BillTotal<'a>, PriceError> {
    let net_units = crate::prices::p01::decision::checked_sum(
        charges.scaled_units(),
        credits.scaled_units(),
        PriceError::Overflow,
    )?;
    Ok(BillTotal {
        key,
        charges,
        credits,
        net: Money::new(net_units, key.currency),
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == signed_split_result(charges, credits, amount),
))]
fn accumulate_signed(
    charges: i128,
    credits: i128,
    amount: i128,
) -> Result<(i128, i128), PriceError> {
    match signed_amount(amount) {
        SignedAmount::Charge => {
            match crate::prices::p01::decision::checked_sum(charges, amount, PriceError::Overflow) {
                Ok(total) => Ok((total, credits)),
                Err(error) => Err(error),
            }
        }
        SignedAmount::Credit => {
            match crate::prices::p01::decision::checked_sum(credits, amount, PriceError::Overflow) {
                Ok(total) => Ok((charges, total)),
                Err(error) => Err(error),
            }
        }
        SignedAmount::Zero => Ok((charges, credits)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> !duplicate_file_exists(files@),
))]
pub fn reconcile_bill<'rows, 'data>(
    files: &[BillFile<'rows, 'data>],
) -> Result<BillReconciliation<'data>, BillError<'rows>> {
    let line_count = preflight_files(files)?;
    if !line_count_admitted(line_count) {
        return Err(BillError::TooManyLines);
    }

    if let Some(file_id) = duplicate_file_id(files)? {
        return Err(BillError::DuplicateFileId { file_id });
    }
    let contributions = collect_contributions(files, line_count)?;
    aggregate_contributions(files.len(), line_count, contributions)
}

fn preflight_files<'rows, 'data>(
    files: &[BillFile<'rows, 'data>],
) -> Result<usize, BillError<'rows>> {
    if !file_count_admitted(files.len()) {
        return Err(BillError::TooManyFiles);
    }
    let mut line_count = 0usize;
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= files.len(),
        line_count <= MAX_BILL_LINES,
        decreases files.len() - index,
    ))]
    while index < files.len() {
        let Some(file) = files.get(index) else {
            return Err(BillError::TooManyFiles);
        };
        validate_file_id(file.file_id)?;
        line_count = line_count
            .checked_add(file.lines.len())
            .ok_or(BillError::TooManyLines)?;
        if !line_count_admitted(line_count) {
            return Err(BillError::TooManyLines);
        }
        index = index.saturating_add(1);
    }
    Ok(line_count)
}

fn validate_file_id<'a>(file_id: &'a str) -> Result<(), BillError<'a>> {
    if file_id.len() > MAX_BILL_FILE_ID_BYTES {
        return Err(BillError::FileIdTooLong);
    }
    if !file_id_admitted(
        file_id.len(),
        file_id.chars().any(|character| !character.is_whitespace()),
    ) {
        return Err(BillError::InvalidFileId);
    }
    if file_id.chars().any(char::is_control) {
        return Err(BillError::FileIdControlCharacter);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.is_some() == duplicate_file_exists(files@),
))]
fn duplicate_file_id<'rows, 'data>(
    files: &[BillFile<'rows, 'data>],
) -> Result<Option<&'rows str>, BillError<'rows>> {
    let mut ordered_ids = Vec::new();
    ordered_ids
        .try_reserve_exact(files.len())
        .map_err(|_| BillError::AllocationFailure)?;
    for (index, file) in files.iter().enumerate() {
        ordered_ids.push((index, file.file_id));
    }
    ordered_ids.sort_unstable_by(|left, right| {
        left.1
            .cmp(right.1)
            .then_with(|| left.0.cmp(&right.0))
    });

    let mut previous_id = None;
    let mut earliest_duplicate: Option<(usize, &'rows str)> = None;
    for &(index, file_id) in &ordered_ids {
        if let Some(previous) = previous_id
            && same_file_id(previous, file_id)
            && earliest_duplicate.is_none_or(|(earliest, _)| index < earliest)
        {
            earliest_duplicate = Some((index, file_id));
        }
        previous_id = Some(file_id);
    }
    Ok(earliest_duplicate.map(|(_, file_id)| file_id))
}

fn collect_contributions<'rows, 'data>(
    files: &[BillFile<'rows, 'data>],
    line_count: usize,
) -> Result<Vec<Contribution<'data>>, BillError<'rows>> {
    let mut contributions = Vec::new();
    contributions
        .try_reserve_exact(line_count)
        .map_err(|_| BillError::AllocationFailure)?;
    let mut file_index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant file_index <= files.len(),
        contributions@.len() <= line_count,
        decreases files.len() - file_index,
    ))]
    while file_index < files.len() {
        let Some(file) = files.get(file_index) else {
            return Err(BillError::TooManyFiles);
        };
        let mut line_index = 0usize;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant line_index <= file.lines.len(),
            contributions@.len() <= line_count,
            decreases file.lines.len() - line_index,
        ))]
        while line_index < file.lines.len() {
            let Some(line) = file.lines.get(line_index) else {
                return Err(BillError::TooManyLines);
            };
            contributions.push(Contribution {
                key: key_for(line),
                amount: line.amount(),
            });
            line_index = line_index.saturating_add(1);
        }
        file_index = file_index.saturating_add(1);
    }
    contributions.sort_unstable_by(compare_contributions);
    Ok(contributions)
}

fn key_for<'a>(line: &Cur2Line<'a>) -> BillKey<'a> {
    let normalized = line.normalized();
    BillKey {
        payer_account: normalized.payer_account(),
        usage_account: normalized.usage_account(),
        region: normalized.region(),
        service: normalized.service(),
        usage: normalized.usage(),
        period: normalized.billing_period(),
        currency: line.currency(),
        resource_id: line.resource_id(),
    }
}

fn compare_contributions(left: &Contribution<'_>, right: &Contribution<'_>) -> Ordering {
    compare_keys(&left.key, &right.key)
        .then_with(|| left.amount.scaled_units().cmp(&right.amount.scaled_units()))
}

fn compare_keys(left: &BillKey<'_>, right: &BillKey<'_>) -> Ordering {
    left.payer_account
        .cmp(right.payer_account)
        .then_with(|| left.usage_account.cmp(right.usage_account))
        .then_with(|| left.region.cmp(right.region))
        .then_with(|| left.service.cmp(right.service))
        .then_with(|| left.usage.cmp(right.usage))
        .then_with(|| {
            (left.period.year(), left.period.month()).cmp(&(right.period.year(), right.period.month()))
        })
        .then_with(|| left.currency.code().cmp(&right.currency.code()))
        .then_with(|| left.resource_id.cmp(&right.resource_id))
}

fn aggregate_contributions<'a>(
    file_count: usize,
    line_count: usize,
    contributions: Vec<Contribution<'a>>,
) -> Result<BillReconciliation<'a>, BillError<'a>> {
    let mut totals = Vec::new();
    totals
        .try_reserve_exact(contributions.len())
        .map_err(|_| BillError::AllocationFailure)?;
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= contributions.len(),
        totals@.len() <= index,
        forall|total_index: int| 0 <= total_index < totals@.len() ==> (
            totals@[total_index].net.units() as int
                == totals@[total_index].charges.units() as int
                    + totals@[total_index].credits.units() as int
            && totals@[total_index].net.denomination()
                == totals@[total_index].key.currency
        ),
        decreases contributions.len() - index,
    ))]
    while let Some(first) = contributions.get(index) {
        let key = first.key;
        let zero = Money::new(0, key.currency);
        let (charges, credits) = aggregate_key(&contributions, &mut index, key, zero)?;
        #[cfg(inventory_verus)]
        proof! {
            assert(key.currency == charges.currency());
            assert(key.currency == credits.currency());
        }
        let total = publish_total(key, charges, credits)?;
        totals.push(total);
    }
    Ok(BillReconciliation {
        file_count,
        line_count,
        totals,
    })
}

#[cfg(test)]
mod tests {
    use super::{BillError, BillFile, MAX_BILL_FILE_ID_BYTES, reconcile_bill};
    use crate::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};
    use crate::prices::p01::{Currency, Money};

    fn row(row_number: usize, amount: &'static str) -> Cur2ExportRow<'static> {
        Cur2ExportRow {
            row_number,
            line_item_type: Some("Usage"),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
            payer_account: Some("123456789012"),
            usage_account: Some("210987654321"),
            region: Some("us-east-1"),
            service: Some("AmazonEC2"),
            usage: Some("BoxUsage:m7i.large"),
            usage_start: Some("2026-01-05T12:00:00Z"),
            usage_end: Some("2026-01-05T13:00:00Z"),
            usage_amount: Some("1"),
            amount: Some(amount),
            currency: Some("USD"),
            resource_id: None,
        }
    }

    fn adapted(row: &Cur2ExportRow<'static>) -> crate::finance::cur2_adapter::Cur2Line<'static> {
        match adapt_cur2_row(row) {
            Ok(line) => line,
            Err(_) => panic!("billing fixture must adapt"),
        }
    }

    #[test]
    fn charges_and_credits_reconcile_with_unallocated_resource_amounts() {
        let charge_row = row(1, "12.3000000000");
        let credit_row = Cur2ExportRow {
            row_number: 2,
            line_item_type: Some("Credit"),
            usage: Some("BoxUsage:m7i.large"),
            amount: Some("-2.3000000000"),
            ..row(2, "-2.3000000000")
        };
        let lines = [adapted(&charge_row), adapted(&credit_row)];
        let result = reconcile_bill(&[BillFile::new("cur-export-2026-01", &lines)])
            .expect("unique valid file reconciles");

        assert_eq!(result.file_count(), 1);
        assert_eq!(result.line_count(), 2);
        assert_eq!(result.totals().len(), 1);
        let total = result.totals()[0];
        assert_eq!(total.key().payer_account(), "123456789012");
        assert_eq!(total.key().usage_account(), "210987654321");
        assert_eq!(total.key().region(), "us-east-1");
        assert_eq!(total.key().service(), "AmazonEC2");
        assert_eq!(total.key().period().year(), 2026);
        assert_eq!(total.key().period().month(), 1);
        assert_eq!(total.key().currency(), Currency::USD);
        assert_eq!(total.key().resource_id(), None);
        assert_eq!(total.charges(), Money::new(123_000_000_000, Currency::USD));
        assert_eq!(total.credits(), Money::new(-23_000_000_000, Currency::USD));
        assert_eq!(total.net(), Money::new(100_000_000_000, Currency::USD));
    }

    #[test]
    fn api_charge_without_resource_id_is_retained_as_unallocated() {
        let api_row = Cur2ExportRow {
            line_item_type: Some("Usage"),
            usage: Some("APICall"),
            amount: Some("0.7500000000"),
            ..row(7, "0.7500000000")
        };
        let line = adapted(&api_row);
        assert_eq!(line.resource_id(), None);
        let result = reconcile_bill(&[BillFile::new("api-export", &[line])])
            .expect("API usage charge without a resource ID is valid");

        assert_eq!(result.line_count(), 1);
        assert_eq!(result.totals().len(), 1);
        assert_eq!(result.totals()[0].key().service(), "AmazonEC2");
        assert_eq!(result.totals()[0].key().usage(), "APICall");
        assert_eq!(result.totals()[0].key().resource_id(), None);
        assert_eq!(result.totals()[0].charges(), Money::new(7_500_000_000, Currency::USD));
        assert_eq!(result.totals()[0].credits(), Money::new(0, Currency::USD));
        assert_eq!(result.totals()[0].net(), Money::new(7_500_000_000, Currency::USD));
    }

    #[test]
    fn distinct_usage_descriptions_remain_distinct_reconciliation_keys() {
        let api_row = Cur2ExportRow {
            line_item_type: Some("Usage"),
            usage: Some("APICall"),
            amount: Some("0.7500000000"),
            ..row(7, "0.7500000000")
        };
        let storage_row = Cur2ExportRow {
            line_item_type: Some("Usage"),
            usage: Some("TimedStorage-ByteHrs"),
            amount: Some("1.2500000000"),
            ..row(8, "1.2500000000")
        };
        let lines = [adapted(&api_row), adapted(&storage_row)];
        let result = reconcile_bill(&[BillFile::new("mixed-usage-export", &lines)])
            .expect("valid lines with distinct usages reconcile independently");

        assert_eq!(result.totals().len(), 2);
        assert_eq!(result.totals()[0].key().usage(), "APICall");
        assert_eq!(result.totals()[0].charges(), Money::new(7_500_000_000, Currency::USD));
        assert_eq!(result.totals()[1].key().usage(), "TimedStorage-ByteHrs");
        assert_eq!(result.totals()[1].charges(), Money::new(12_500_000_000, Currency::USD));
    }

    #[test]
    fn duplicate_file_after_success_is_rejected_without_a_partial_result() {
        let input = row(1, "1.0000000000");
        let lines = [adapted(&input)];
        let accepted = reconcile_bill(&[BillFile::new("same-export", &lines)])
            .expect("first file is accepted");
        let duplicate_files = [
            BillFile::new("same-export", &lines),
            BillFile::new("same-export", &lines),
        ];
        let rejected = reconcile_bill(&duplicate_files);

        assert_eq!(accepted.line_count(), 1);
        assert_eq!(accepted.totals().len(), 1);
        assert_eq!(accepted.totals()[0].net(), Money::new(10_000_000_000, Currency::USD));
        assert_eq!(
            rejected,
            Err(BillError::DuplicateFileId {
                file_id: "same-export"
            })
        );
    }

    #[test]
    fn file_identity_rejects_invalid_and_adjacent_oversize_values() {
        let input = row(1, "1");
        let lines = [adapted(&input)];
        let maximum_id = "x".repeat(MAX_BILL_FILE_ID_BYTES);
        let overlong_id = "x".repeat(MAX_BILL_FILE_ID_BYTES + 1);

        assert!(reconcile_bill(&[BillFile::new(&maximum_id, &lines)]).is_ok());
        assert_eq!(reconcile_bill(&[BillFile::new("  \t", &lines)]), Err(BillError::InvalidFileId));
        assert_eq!(reconcile_bill(&[BillFile::new("id\n", &lines)]), Err(BillError::FileIdControlCharacter));
        assert_eq!(reconcile_bill(&[BillFile::new(&overlong_id, &lines)]), Err(BillError::FileIdTooLong));
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn aggregate_key<'a>(
    contributions: &[Contribution<'a>],
    index: &mut usize,
    key: BillKey<'a>,
    zero: Money,
) -> Result<(Money, Money), BillError<'a>> {
    let mut charges = zero;
    let mut credits = zero;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant *index <= contributions.len(),
        zero.currency() == key.currency,
        charges.currency() == key.currency,
        credits.currency() == key.currency,
        decreases contributions.len() - *index,
    ))]
    while let Some(contribution) = contributions.get(*index) {
        if compare_keys(&contribution.key, &key) != Ordering::Equal {
            break;
        }
        let (charge_units, credit_units) = accumulate_signed(
            charges.scaled_units(),
            credits.scaled_units(),
            contribution.amount.scaled_units(),
        )?;
        charges = Money::new(charge_units, key.currency);
        credits = Money::new(credit_units, key.currency);
        *index = index.saturating_add(1);
    }
    Ok((charges, credits))
}
