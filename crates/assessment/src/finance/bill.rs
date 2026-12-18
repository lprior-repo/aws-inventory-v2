#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

use crate::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow, Cur2Line, adapt_cur2_rows};
use crate::finance::cur_line::BillingPeriod;
use crate::prices::p01::{Currency, Money, PriceError};
use sha2::{Digest, Sha256};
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
pub struct BillExportManifest<'manifest> {
    file_id: &'manifest str,
    source_line_count: usize,
    content_digest: [u8; 32],
}

impl<'manifest> BillExportManifest<'manifest> {
    pub const fn from_upstream(
        file_id: &'manifest str,
        source_line_count: usize,
        content_digest: [u8; 32],
    ) -> Self {
        Self {
            file_id,
            source_line_count,
            content_digest,
        }
    }

    pub const fn file_id(self) -> &'manifest str {
        self.file_id
    }

    pub const fn source_line_count(self) -> usize {
        self.source_line_count
    }

    pub const fn content_digest(self) -> [u8; 32] {
        self.content_digest
    }
}

const BILL_EXPORT_DIGEST_DOMAIN: &[u8] = b"aws-inventory-v2-aibill-cur2-export-v1";

fn hash_usize(hasher: &mut Sha256, value: usize) {
    hasher.update(value.to_le_bytes());
    hasher.update([0_u8; size_of::<u128>() - size_of::<usize>()]);
}

fn hash_optional_text(hasher: &mut Sha256, value: Option<&str>) {
    match value {
        Some(text) => {
            hasher.update([1]);
            hash_usize(hasher, text.len());
            hasher.update(text.as_bytes());
        }
        None => hasher.update([0]),
    }
}

pub fn bill_export_content_digest(
    rows: &[Cur2ExportRow<'_>],
) -> Result<[u8; 32], BillError<'static>> {
    if !line_count_admitted(rows.len()) {
        return Err(BillError::TooManyLines);
    }
    let mut hasher = Sha256::new();
    hasher.update(BILL_EXPORT_DIGEST_DOMAIN);
    hash_usize(&mut hasher, rows.len());
    for row in rows {
        hash_usize(&mut hasher, row.row_number);
        for field in [
            row.line_item_type,
            row.reservation_arn,
            row.bill_billing_period_start_date,
            row.payer_account,
            row.usage_account,
            row.region,
            row.service,
            row.usage,
            row.usage_start,
            row.usage_end,
            row.usage_amount,
            row.amount,
            row.currency,
            row.resource_id,
        ] {
            hash_optional_text(&mut hasher, field);
        }
    }
    Ok(hasher.finalize().into())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BillFileManifest {
    source_line_count: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillFile<'rows, 'data> {
    file_id: &'rows str,
    manifest: BillFileManifest,
    lines: Vec<Cur2Line<'data>>,
}

impl<'rows, 'data> BillFile<'rows, 'data> {
    pub fn ingest(
        file_id: &'rows str,
        evidence: BillExportEvidence<'_, 'data>,
    ) -> Result<Self, BillError<'rows>> {
        validate_file_id(file_id)?;
        if !same_file_id(file_id, evidence.manifest.file_id) {
            return Err(BillError::ManifestIdentityMismatch);
        }
        let manifest = BillFileManifest {
            source_line_count: evidence.manifest.source_line_count,
        };
        Ok(Self {
            file_id,
            manifest,
            lines: evidence.verified_lines,
        })
    }

    pub const fn file_id(&self) -> &'rows str {
        self.file_id
    }

    pub fn lines(&self) -> &[Cur2Line<'data>] {
        &self.lines
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug)]
pub struct BillExportEvidence<'manifest, 'data> {
    manifest: BillExportManifest<'manifest>,
    verified_lines: Vec<Cur2Line<'data>>,
}

impl<'manifest, 'data> BillExportEvidence<'manifest, 'data> {
    pub fn verify(
        manifest: BillExportManifest<'manifest>,
        candidate_rows: &[Cur2ExportRow<'data>],
    ) -> Result<Self, BillError<'static>> {
        if !line_count_admitted(manifest.source_line_count)
            || !line_count_admitted(candidate_rows.len())
        {
            return Err(BillError::TooManyLines);
        }
        if candidate_rows.len() != manifest.source_line_count {
            return Err(BillError::IncompleteIngestion {
                manifest_line_count: manifest.source_line_count,
                ingested_line_count: candidate_rows.len(),
            });
        }
        if bill_export_content_digest(candidate_rows)? != manifest.content_digest {
            return Err(BillError::SourceDigestMismatch);
        }
        let verified_lines = adapt_cur2_rows(candidate_rows)?;
        Ok(Self { manifest, verified_lines })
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
    contribution_start: usize,
    contribution_end: usize,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillContribution<'a> {
    source_line: Cur2Line<'a>,
    source_file_index: usize,
    source_line_index: usize,
}

impl<'a> BillContribution<'a> {
    pub fn key(self) -> BillKey<'a> {
        key_for(&self.source_line)
    }

    pub const fn amount(self) -> Money {
        self.source_line.amount()
    }

    pub const fn source_line(self) -> Cur2Line<'a> {
        self.source_line
    }

    pub const fn source_file_index(self) -> usize {
        self.source_file_index
    }

    pub const fn source_line_index(self) -> usize {
        self.source_line_index
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillReconciliation<'a> {
    file_count: usize,
    line_count: usize,
    totals: Vec<BillTotal<'a>>,
    contributions: Vec<BillContribution<'a>>,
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

    pub fn contributions(&self) -> &[BillContribution<'a>] {
        &self.contributions
    }

    pub fn total_contributions(
        &self,
        total_index: usize,
    ) -> Option<(&BillTotal<'a>, &[BillContribution<'a>])> {
        let total = self.totals.get(total_index)?;
        let contributions = self
            .contributions
            .get(total.contribution_start..total.contribution_end)?;
        Some((total, contributions))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum BillError<'a> {
    #[error("bill input contains no files")]
    EmptyInput,
    #[error("bill file at index {file_index} contains no CUR lines")]
    EmptyFile { file_index: usize },
    #[error(
        "bill file at index {file_index} does not match its source manifest ({manifest_line_count} expected, {actual_line_count} present)"
    )]
    IncompleteFile {
        file_index: usize,
        manifest_line_count: usize,
        actual_line_count: usize,
    },
    #[error("bill ingestion retained {ingested_line_count} rows for a {manifest_line_count}-row source manifest")]
    IncompleteIngestion {
        manifest_line_count: usize,
        ingested_line_count: usize,
    },
    #[error("bill row content digest differs from the independent source export manifest")]
    SourceDigestMismatch,
    #[error("bill file identifier does not match its independent export manifest")]
    ManifestIdentityMismatch,
    #[error("CUR2 ingestion failed: {0}")]
    Cur2Adapter(#[from] Cur2AdapterError),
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

    closed spec fn bill_charge_sum<'a>(
        contributions: Seq<BillContribution<'a>>,
        start: int,
        end: int,
    ) -> int
        recommends 0 <= start <= end <= contributions.len(),
        decreases end - start,
    {
        if start < end {
            let amount = contributions[end - 1].source_line.normalized().amount_projection().units() as int;
            (if amount > 0 { amount } else { 0 })
                + bill_charge_sum(contributions, start, end - 1)
        } else {
            0
        }
    }

    closed spec fn bill_credit_sum<'a>(
        contributions: Seq<BillContribution<'a>>,
        start: int,
        end: int,
    ) -> int
        recommends 0 <= start <= end <= contributions.len(),
        decreases end - start,
    {
        if start < end {
            let amount = contributions[end - 1].source_line.normalized().amount_projection().units() as int;
            (if amount < 0 { amount } else { 0 })
                + bill_credit_sum(contributions, start, end - 1)
        } else {
            0
        }
    }

    closed spec fn bill_file_line_sum<'rows, 'data>(
        files: Seq<BillFile<'rows, 'data>>,
        end: int,
    ) -> int
        recommends 0 <= end <= files.len(),
        decreases end,
    {
        if end > 0 {
            files[end - 1].manifest.source_line_count as int
                + bill_file_line_sum(files, end - 1)
        } else {
            0
        }
    }

    closed spec fn bill_files_complete<'rows, 'data>(
        files: Seq<BillFile<'rows, 'data>>,
    ) -> bool {
        forall|file_index: int| 0 <= file_index < files.len() ==>
            files[file_index].lines@.len()
                == files[file_index].manifest.source_line_count as int
    }

    closed spec fn bill_totals_conserve<'a>(reconciliation: BillReconciliation<'a>) -> bool {
        forall|total_index: int|
            0 <= total_index < reconciliation.totals@.len() ==>
                reconciliation.totals@[total_index].contribution_start
                    < reconciliation.totals@[total_index].contribution_end
                && reconciliation.totals@[total_index].contribution_end
                    <= reconciliation.contributions@.len()
                && reconciliation.totals@[total_index].charges.units() as int
                    == bill_charge_sum(
                        reconciliation.contributions@,
                        reconciliation.totals@[total_index].contribution_start as int,
                        reconciliation.totals@[total_index].contribution_end as int,
                    )
                && reconciliation.totals@[total_index].credits.units() as int
                    == bill_credit_sum(
                        reconciliation.contributions@,
                        reconciliation.totals@[total_index].contribution_start as int,
                        reconciliation.totals@[total_index].contribution_end as int,
                    )
                && reconciliation.totals@[total_index].net.units() as int
                    == reconciliation.totals@[total_index].charges.units() as int
                        + reconciliation.totals@[total_index].credits.units() as int
                && reconciliation.totals@[total_index].net.denomination()
                    == reconciliation.totals@[total_index].key.currency
    }

    proof fn bill_charge_sum_step<'a>(
        contributions: Seq<BillContribution<'a>>,
        start: int,
        end: int,
    )
        requires 0 <= start <= end < contributions.len(),
        ensures bill_charge_sum(contributions, start, end + 1)
            == bill_charge_sum(contributions, start, end)
                + (if contributions[end].source_line.normalized().amount_projection().units() as int > 0 {
                    contributions[end].source_line.normalized().amount_projection().units() as int
                } else { 0 }),
    {
        reveal(bill_charge_sum);
    }

    proof fn bill_credit_sum_step<'a>(
        contributions: Seq<BillContribution<'a>>,
        start: int,
        end: int,
    )
        requires 0 <= start <= end < contributions.len(),
        ensures bill_credit_sum(contributions, start, end + 1)
            == bill_credit_sum(contributions, start, end)
                + (if contributions[end].source_line.normalized().amount_projection().units() as int < 0 {
                    contributions[end].source_line.normalized().amount_projection().units() as int
                } else { 0 }),
    {
        reveal(bill_credit_sum);
    }

    closed spec fn bill_total_ranges_partition<'a>(
        totals: Seq<BillTotal<'a>>,
        contribution_count: int,
    ) -> bool {
        if totals.len() == 0 {
            contribution_count == 0
        } else {
            totals[0].contribution_start == 0
                && totals[totals.len() - 1].contribution_end == contribution_count
                && (forall|total_index: int|
                    0 <= total_index < totals.len() ==>
                        totals[total_index].contribution_start < totals[total_index].contribution_end
                            && totals[total_index].contribution_end <= contribution_count)
                && (forall|total_index: int|
                    0 <= total_index + 1 < totals.len() ==>
                        totals[total_index].contribution_end
                            == totals[total_index + 1].contribution_start)
        }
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
        contribution_start: usize,
        contribution_end: usize,
    ) -> Result<BillTotal<'a>, PriceError> {
        match checked_signed_sum(charges.units(), credits.units()) {
            Ok(net) => Ok(BillTotal {
                key,
                charges,
                credits,
                net: Money::from_parts(net, key.currency),
                contribution_start,
                contribution_end,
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
    result == reconciled_total_result(key, charges, credits, contribution_start, contribution_end),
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
    contribution_start: usize,
    contribution_end: usize,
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
        contribution_start,
        contribution_end,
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
    result.is_ok() ==> result->Ok_0.file_count == files.len(),
    result.is_ok() ==> result->Ok_0.contributions@.len() == result->Ok_0.line_count,
    result.is_ok() ==> bill_totals_conserve(result->Ok_0),
    result.is_ok() ==> bill_total_ranges_partition(
        result->Ok_0.totals@,
        result->Ok_0.contributions@.len(),
    ),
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0 as int
        == bill_file_line_sum(files@, files@.len() as int),
    result.is_ok() ==> bill_files_complete(files@),
))]
fn preflight_files<'rows, 'data>(
    files: &[BillFile<'rows, 'data>],
) -> Result<usize, BillError<'rows>> {
    if files.is_empty() {
        return Err(BillError::EmptyInput);
    }
    if !file_count_admitted(files.len()) {
        return Err(BillError::TooManyFiles);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(bill_file_line_sum);
        assert(bill_file_line_sum(files@, 0) == 0);
    }
    let mut line_count = 0usize;
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= files.len(),
        invariant line_count as int == bill_file_line_sum(files@, index as int),
        invariant forall|file_index: int| 0 <= file_index < index as int ==>
            files@[file_index].lines@.len()
                == files@[file_index].manifest.source_line_count as int,
        invariant line_count <= MAX_BILL_LINES,
        decreases files.len() - index,
    ))]
    while index < files.len() {
        let Some(file) = files.get(index) else {
            return Err(BillError::TooManyFiles);
        };
        validate_file_id(file.file_id)?;
        if file.lines.len() != file.manifest.source_line_count {
            return Err(BillError::IncompleteFile {
                file_index: index,
                manifest_line_count: file.manifest.source_line_count,
                actual_line_count: file.lines.len(),
            });
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(bill_file_line_sum);
            assert(line_count as int + file.lines@.len() as int
                == bill_file_line_sum(files@, index as int + 1));
        }
        if file.lines.is_empty() {
            return Err(BillError::EmptyFile { file_index: index });
        }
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    bill_files_complete(files@),
    ensures result.is_ok() ==> result->Ok_0@.len() == line_count,
))]
fn collect_contributions<'rows, 'data>(
    files: &[BillFile<'rows, 'data>],
    line_count: usize,
) -> Result<Vec<BillContribution<'data>>, BillError<'rows>> {
    let mut contributions = Vec::new();
    contributions
        .try_reserve_exact(line_count)
        .map_err(|_| BillError::AllocationFailure)?;
    let mut file_index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant file_index <= files.len(),
        invariant contributions@.len() == bill_file_line_sum(files@, file_index as int),
        decreases files.len() - file_index,
    ))]
    while file_index < files.len() {
        let Some(file) = files.get(file_index) else {
            return Err(BillError::TooManyFiles);
        };
        let mut line_index = 0usize;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant line_index <= file.lines.len(),
            invariant contributions@.len() == bill_file_line_sum(files@, file_index as int)
                + line_index as int,
            decreases file.lines.len() - line_index,
        ))]
        while line_index < file.lines.len() {
            let Some(line) = file.lines.get(line_index) else {
                return Err(BillError::TooManyLines);
            };
            contributions.push(BillContribution {
                source_line: *line,
                source_file_index: file_index,
                source_line_index: line_index,
            });
            #[cfg(inventory_verus)]
            proof! {
                reveal(bill_file_line_sum);
                assert(contributions@.len()
                    == bill_file_line_sum(files@, file_index as int) + (line_index + 1) as int);
            }
            line_index = line_index.saturating_add(1);
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(contributions@.len() == bill_file_line_sum(files@, (file_index + 1) as int));
        }
        file_index = file_index.saturating_add(1);
    }
    contributions.sort_unstable_by(compare_contributions);
    Ok(contributions)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.payer_account == line.normalized().payer_account(),
    result.usage_account == line.normalized().usage_account(),
    result.region == line.normalized().region(),
    result.service == line.normalized().service(),
    result.usage == line.normalized().usage(),
    result.period == line.normalized().billing_period(),
    result.currency == line.currency(),
    result.resource_id == line.resource_id(),
))]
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

fn compare_contributions(left: &BillContribution<'_>, right: &BillContribution<'_>) -> Ordering {
    compare_keys(&left.key(), &right.key())
        .then_with(|| left.amount().scaled_units().cmp(&right.amount().scaled_units()))
        .then_with(|| left.source_file_index.cmp(&right.source_file_index))
        .then_with(|| left.source_line_index.cmp(&right.source_line_index))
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.file_count == file_count,
    result.is_ok() ==> result->Ok_0.line_count == line_count,
    result.is_ok() ==> result->Ok_0.contributions@ == contributions@,
    result.is_ok() ==> bill_totals_conserve(result->Ok_0),
    result.is_ok() ==> bill_total_ranges_partition(
        result->Ok_0.totals@,
        result->Ok_0.contributions@.len(),
    ),
))]
fn aggregate_contributions<'rows, 'data>(
    file_count: usize,
    line_count: usize,
    contributions: Vec<BillContribution<'data>>,
) -> Result<BillReconciliation<'data>, BillError<'rows>> {
    let mut totals = Vec::new();
    totals
        .try_reserve_exact(contributions.len())
        .map_err(|_| BillError::AllocationFailure)?;
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= contributions.len(),
        invariant totals@.len() == 0 ==> index == 0,
        invariant totals@.len() > 0 ==> totals@[0].contribution_start == 0,
        invariant totals@.len() > 0 ==> totals@[totals@.len() - 1].contribution_end == index,
        invariant forall|total_index: int| 0 <= total_index < totals@.len() ==> (
            forall|contribution_index: int|
                totals@[total_index].contribution_start as int <= contribution_index
                    < totals@[total_index].contribution_end as int ==>
                        contributions@[contribution_index].key
                            == totals@[total_index].key
        ),
        invariant forall|total_index: int| 0 <= total_index < totals@.len() ==> (
            totals@[total_index].charges.units() as int
                == bill_charge_sum(
                    contributions@,
                    totals@[total_index].contribution_start as int,
                    totals@[total_index].contribution_end as int,
                )
            && totals@[total_index].credits.units() as int
                == bill_credit_sum(
                    contributions@,
                    totals@[total_index].contribution_start as int,
                    totals@[total_index].contribution_end as int,
                )
        ),
        invariant totals@.len() <= index,
        invariant forall|total_index: int| 0 <= total_index + 1 < totals@.len() ==>
            totals@[total_index].contribution_end
                == totals@[total_index + 1].contribution_start,
        forall|total_index: int| 0 <= total_index < totals@.len() ==> (
            totals@[total_index].contribution_start < totals@[total_index].contribution_end
            && totals@[total_index].contribution_end <= index
        ),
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
        let start = index;
        let key = first.key();
        let zero = Money::new(0, key.currency);
        let (charges, credits, end) = aggregate_key(&contributions, start, key, zero)
            .map_err(BillError::Amount)?;
        index = end;
        #[cfg(inventory_verus)]
        proof! {
            assert(key.currency == charges.currency());
            assert(key.currency == credits.currency());
        }
        let total = publish_total(key, charges, credits, start, end).map_err(BillError::Amount)?;
        totals.push(total);
    }
    Ok(BillReconciliation {
        file_count,
        line_count,
        totals,
        contributions,
    })
}

#[cfg(test)]
mod tests {
    use super::{BillError, BillExportEvidence, BillFile, MAX_BILL_FILE_ID_BYTES, reconcile_bill};
    use crate::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};
    use crate::prices::p01::{Currency, Money, PriceError};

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

    fn file<'rows>(
        file_id: &'rows str,
        source_export_rows: &[Cur2ExportRow<'static>],
        candidate_rows: &[Cur2ExportRow<'static>],
    ) -> super::BillFile<'rows, 'static> {
        let digest = super::bill_export_content_digest(source_export_rows)
            .expect("source fixture is within the export limit");
        let manifest = super::BillExportManifest::from_upstream(
            file_id,
            source_export_rows.len(),
            digest,
        );
        let evidence = BillExportEvidence::verify(manifest, candidate_rows)
            .expect("candidate rows match the independently supplied source export");
        super::BillFile::ingest(file_id, evidence)
            .expect("valid billing fixture matches its source evidence")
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
        let file_rows = [charge_row, credit_row];
        let lines = [adapted(&charge_row), adapted(&credit_row)];
        let digest = super::bill_export_content_digest(&file_rows)
            .expect("source fixture is within the export limit");
        let manifest = super::BillExportManifest::from_upstream(
            "cur-export-2026-01",
            file_rows.len(),
            digest,
        );
        let evidence = BillExportEvidence::verify(manifest, &file_rows)
            .expect("the complete source export is independently verified");
        let file = BillFile::ingest("cur-export-2026-01", evidence)
            .expect("all verified file rows are ingested");
        let files = [file];
        let result = reconcile_bill(&files).expect("unique valid file reconciles");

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
        let (grouped_total, contributions) = result
            .total_contributions(0)
            .expect("the total has its source contributions");
        assert_eq!(grouped_total, &total);
        assert_eq!(contributions.len(), 2);
        assert_eq!(contributions[0].key(), total.key());
        assert_eq!(contributions[0].amount(), contributions[0].source_line().amount());
        assert_eq!(contributions[0].amount(), Money::new(-23_000_000_000, Currency::USD));
        assert_eq!(contributions[0].source_file_index(), 0);
        assert_eq!(contributions[0].source_line_index(), 1);
        assert_eq!(contributions[0].source_line(), lines[1]);
        assert_eq!(contributions[1].key(), total.key());
        assert_eq!(contributions[1].amount(), contributions[1].source_line().amount());
        assert_eq!(contributions[1].amount(), Money::new(123_000_000_000, Currency::USD));
        assert_eq!(contributions[1].source_file_index(), 0);
        assert_eq!(contributions[1].source_line_index(), 0);
        assert_eq!(contributions[1].source_line(), lines[0]);
        let charges = contributions
            .iter()
            .map(|contribution| contribution.amount().scaled_units())
            .filter(|amount| *amount > 0)
            .sum::<i128>();
        let credits = contributions
            .iter()
            .map(|contribution| contribution.amount().scaled_units())
            .filter(|amount| *amount < 0)
            .sum::<i128>();
        assert_eq!(total.charges().scaled_units(), charges);
        assert_eq!(total.credits().scaled_units(), credits);
        assert_eq!(result.contributions().len(), result.line_count());
        let sources = result
            .contributions()
            .iter()
            .map(|contribution| {
                (contribution.source_file_index(), contribution.source_line_index())
            })
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(sources.len(), result.line_count());
        assert_eq!(result.contributions()[0].source_line(), lines[1]);
        assert_eq!(result.contributions()[1].source_line(), lines[0]);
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
        let result = reconcile_bill(&[file("api-export", &[api_row], &[api_row])])
            .expect("API usage charge without a resource ID is valid");

        assert_eq!(result.line_count(), 1);
        assert_eq!(result.totals().len(), 1);
        assert_eq!(result.totals()[0].key().service(), "AmazonEC2");
        assert_eq!(result.totals()[0].key().usage(), "APICall");
        assert_eq!(result.totals()[0].key().resource_id(), None);
        assert_eq!(result.totals()[0].charges(), Money::new(7_500_000_000, Currency::USD));
        assert_eq!(result.totals()[0].credits(), Money::new(0, Currency::USD));
        assert_eq!(result.totals()[0].net(), Money::new(7_500_000_000, Currency::USD));
        let (_, contributions) = result
            .total_contributions(0)
            .expect("the unallocated total retains its input line");
        assert_eq!(contributions.len(), 1);
        assert_eq!(contributions[0].key().resource_id(), None);
        assert_eq!(contributions[0].amount(), line.amount());
        assert_eq!(contributions[0].source_file_index(), 0);
        assert_eq!(contributions[0].source_line_index(), 0);
        assert_eq!(contributions[0].source_line(), line);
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
        let file_rows = [api_row, storage_row];
        let result = reconcile_bill(&[file("mixed-usage-export", &file_rows, &file_rows)])
            .expect("valid lines with distinct usages reconcile independently");

        assert_eq!(result.totals().len(), 2);
        assert_eq!(result.totals()[0].key().usage(), "APICall");
        assert_eq!(result.totals()[0].charges(), Money::new(7_500_000_000, Currency::USD));
        assert_eq!(result.totals()[1].key().usage(), "TimedStorage-ByteHrs");
        assert_eq!(result.totals()[1].charges(), Money::new(12_500_000_000, Currency::USD));
        assert_eq!(result.contributions().len(), result.line_count());
        assert_eq!(result.contributions()[0].source_line(), lines[0]);
        assert_eq!(result.contributions()[1].source_line(), lines[1]);
        for (total_index, total) in result.totals().iter().enumerate() {
            let (grouped_total, contributions) = result
                .total_contributions(total_index)
                .expect("every total has its contribution group");
            assert_eq!(grouped_total, total);
            #[allow(clippy::arithmetic_side_effects)]
            let charges = contributions
                .iter()
                .map(|contribution| contribution.amount().scaled_units())
                .filter(|amount| *amount > 0)
                .sum::<i128>();
            #[allow(clippy::arithmetic_side_effects)]
            let credits = contributions
                .iter()
                .map(|contribution| contribution.amount().scaled_units())
                .filter(|amount| *amount < 0)
                .sum::<i128>();
            assert_eq!(total.charges().scaled_units(), charges);
            assert_eq!(total.credits().scaled_units(), credits);
            assert_eq!(total.net().scaled_units(), charges + credits);
            assert!(contributions.iter().all(|contribution| {
                contribution.key() == total.key()
                    && contribution.amount() == contribution.source_line().amount()
            }));
        }
    }

    #[test]
    fn duplicate_file_after_success_is_rejected_without_a_partial_result() {
        let input = row(1, "1.0000000000");
        let file_rows = [input];
        let accepted_file = file("same-export", &file_rows, &file_rows);
        let accepted = reconcile_bill(&[accepted_file.clone()])
            .expect("first file is accepted");
        let duplicate_files = [accepted_file.clone(), accepted_file];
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
        assert!(accepted.total_contributions(0).is_some());
    }

    #[test]
    fn overflow_at_reconciliation_boundary_does_not_poison_a_later_success() {
        let first = row(1, "8507059173023461586584365185.8");
        let second = row(2, "8507059173023461586584365185.8");
        let file_rows = [first, second];
        let file = file("overflow-export", &file_rows, &file_rows);

        assert_eq!(
            reconcile_bill(&[file]),
            Err(BillError::Amount(PriceError::Overflow)),
        );

        let valid = row(3, "1.0000000000");
        let recovered_file = file("valid-export", &[valid], &[valid]);
        let recovered = reconcile_bill(&[recovered_file])
            .expect("a failed reconciliation does not affect the next one");
        assert_eq!(recovered.line_count(), 1);
        assert_eq!(recovered.totals().len(), 1);
        assert_eq!(recovered.totals()[0].net(), Money::new(10_000_000_000, Currency::USD));
    }

    #[test]
    fn truncated_file_rows_are_rejected_by_the_source_manifest() {
        let charge = row(1, "12.3000000000");
        let credit = Cur2ExportRow {
            row_number: 2,
            line_item_type: Some("Credit"),
            amount: Some("-2.3000000000"),
            ..row(2, "-2.3000000000")
        };
        let rows = [charge, credit];
        let digest = super::bill_export_content_digest(&rows)
            .expect("source fixture is within the export limit");
        let manifest = super::BillExportManifest::from_upstream(
            "charge-and-credit",
            rows.len(),
            digest,
        );
        let evidence = BillExportEvidence::verify(manifest, &rows)
            .expect("all charge and credit source rows are verified");
        let mut file = BillFile::ingest("charge-and-credit", evidence)
            .expect("all charge and credit rows are ingested");
        file.lines.truncate(1);

        assert_eq!(
            reconcile_bill(&[file]),
            Err(BillError::IncompleteFile {
                file_index: 0,
                manifest_line_count: 2,
                actual_line_count: 1,
            }),
        );
    }

    #[test]
    fn truncated_and_substituted_rows_are_rejected_against_verified_export() {
        let charge = row(1, "1.0000000000");
        let credit = Cur2ExportRow {
            row_number: 2,
            line_item_type: Some("Credit"),
            amount: Some("-0.2500000000"),
            ..row(2, "-0.2500000000")
        };
        let source_rows = [charge, credit];
        let digest = super::bill_export_content_digest(&source_rows)
            .expect("source fixture is within the export limit");
        let manifest = super::BillExportManifest::from_upstream("truncated-export", 2, digest);
        assert_eq!(
            BillExportEvidence::verify(manifest, &source_rows[..1]).map(|_| ()),
            Err(BillError::IncompleteIngestion {
                manifest_line_count: 2,
                ingested_line_count: 1,
            }),
        );
        let substituted_rows = [charge, row(2, "9.0000000000")];
        assert_eq!(
            BillExportEvidence::verify(manifest, &substituted_rows).map(|_| ()),
            Err(BillError::SourceDigestMismatch),
        );
    }

    #[test]
    fn file_identity_rejects_invalid_and_adjacent_oversize_values() {
        let input = row(1, "1");
        let maximum_id = "x".repeat(MAX_BILL_FILE_ID_BYTES);
        let overlong_id = "x".repeat(MAX_BILL_FILE_ID_BYTES + 1);

        assert_eq!(file(&maximum_id, &[input], &[input]).file_id(), maximum_id);
        let input_rows = [input];
        let digest = super::bill_export_content_digest(&input_rows)
            .expect("source fixture is within the export limit");
        let manifest = super::BillExportManifest::from_upstream("invalid-id", 1, digest);
        let evidence = BillExportEvidence::verify(manifest, &input_rows)
            .expect("the source row is independently verified");
        assert!(matches!(BillFile::ingest("  \t", evidence), Err(BillError::InvalidFileId)));
        let manifest = super::BillExportManifest::from_upstream("invalid-id", 1, digest);
        let evidence = BillExportEvidence::verify(manifest, &input_rows)
            .expect("the source row is independently verified");
        assert!(matches!(BillFile::ingest("id\n", evidence), Err(BillError::FileIdControlCharacter)));
        let manifest = super::BillExportManifest::from_upstream("invalid-id", 1, digest);
        let evidence = BillExportEvidence::verify(manifest, &input_rows)
            .expect("the source row is independently verified");
        assert!(matches!(BillFile::ingest(&overlong_id, evidence), Err(BillError::FileIdTooLong)));
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> start < contributions.len(),
    result.is_ok() ==> contributions@[start as int].key == key,
    result.is_ok() ==> result->Ok_0.0.currency() == key.currency,
    result.is_ok() ==> result->Ok_0.1.currency() == key.currency,
    result.is_ok() ==> result->Ok_0.0.scaled_units() as int
        == bill_charge_sum(contributions@, start as int, result->Ok_0.2 as int),
    result.is_ok() ==> result->Ok_0.1.scaled_units() as int
        == bill_credit_sum(contributions@, start as int, result->Ok_0.2 as int),
    result.is_ok() ==> start < result->Ok_0.2 <= contributions.len(),
    result.is_ok() ==> forall|contribution_index: int|
        start as int <= contribution_index < result->Ok_0.2 as int ==>
            contributions@[contribution_index].key == key,
))]
fn aggregate_key<'a>(
    contributions: &[BillContribution<'a>],
    start: usize,
    key: BillKey<'a>,
    zero: Money,
) -> Result<(Money, Money, usize), PriceError> {
    let mut index = start;
    let mut charges = zero;
    let mut credits = zero;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant start <= index,
        invariant index <= contributions.len(),
        invariant charges.scaled_units() as int
            == bill_charge_sum(contributions@, start as int, index as int),
        invariant credits.scaled_units() as int
            == bill_credit_sum(contributions@, start as int, index as int),
        invariant forall|contribution_index: int|
            start as int <= contribution_index < index as int ==>
                contributions@[contribution_index].key == key,
        invariant charges.currency() == key.currency,
        invariant credits.currency() == key.currency,
        decreases contributions.len() - index,
    ))]
    while let Some(contribution) = contributions.get(index) {
        if contribution.key() != key {
            break;
        }
        #[cfg(inventory_verus)]
        let previous_index = index;
        let amount = contribution.amount().scaled_units();
        let (charge_units, credit_units) = accumulate_signed(
            charges.scaled_units(),
            credits.scaled_units(),
            amount,
        )?;
        charges = Money::new(charge_units, key.currency);
        credits = Money::new(credit_units, key.currency);
        #[cfg(inventory_verus)]
        proof! {
            bill_charge_sum_step(contributions@, start as int, previous_index as int);
            bill_credit_sum_step(contributions@, start as int, previous_index as int);
        }
        index = index.saturating_add(1);
    }
    Ok((charges, credits, index))
}
