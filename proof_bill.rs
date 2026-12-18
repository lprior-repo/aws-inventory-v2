#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

use crate::finance::cur_line::BillingPeriod;
use crate::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow, Cur2Line, adapt_cur2_rows};
use crate::prices::p01::{Currency, Money, PriceError};
use std::cmp::Ordering;

#[path = "crates/assessment/src/finance/bill/decision.rs"]
mod decision;
#[path = "proof_source_identity.rs"]
mod source_identity;

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
pub const MAX_BILL_FILES: usize = 4096;
#[cfg(not(inventory_verus))]
pub const MAX_BILL_LINES: usize = 100_000;
#[cfg(not(inventory_verus))]
pub const MAX_BILL_FILE_ID_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillEvidenceQualification {
    ValidatedCurRowsWithoutAuthenticatedSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillCalculationStatus {
    ProvisionalUnverified,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillFile<'rows, 'data> {
    file_id: &'rows str,
    input_line_count: usize,
    content_checksum: [u8; 32],
    source_row_numbers: Vec<usize>,
    lines: Vec<Cur2Line<'data>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillExport<'id, 'rows, 'data> {
    file_id: &'id str,
    candidate_rows: &'rows [Cur2ExportRow<'data>],
}

impl<'id, 'rows, 'data> BillExport<'id, 'rows, 'data> {
    pub const fn new(file_id: &'id str, candidate_rows: &'rows [Cur2ExportRow<'data>]) -> Self {
        Self {
            file_id,
            candidate_rows,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillSourceEvidence {
    content_checksum: [u8; 32],
    first_source_row_index: usize,
    source_row_count: usize,
}

impl BillSourceEvidence {
    pub const fn content_checksum(self) -> [u8; 32] {
        self.content_checksum
    }

    pub const fn first_source_row_index(self) -> usize {
        self.first_source_row_index
    }

    pub const fn source_row_count(self) -> usize {
        self.source_row_count
    }
}

impl<'rows, 'data> BillFile<'rows, 'data> {
    pub fn ingest(
        file_id: &'rows str,
        candidate_rows: &[Cur2ExportRow<'data>],
    ) -> Result<Self, BillError<'rows>> {
        validate_file_id(file_id)?;
        if !line_count_admitted(candidate_rows.len()) {
            return Err(BillError::TooManyLines);
        }
        let lines = adapt_cur2_rows(candidate_rows)?;
        let (content_checksum, source_row_numbers) =
            source_identity::fingerprints(file_id, &lines)?;
        Ok(Self {
            file_id,
            input_line_count: candidate_rows.len(),
            content_checksum,
            source_row_numbers,
            lines,
        })
    }

    pub const fn file_id(&self) -> &'rows str {
        self.file_id
    }

    pub const fn content_checksum(&self) -> [u8; 32] {
        self.content_checksum
    }

    pub fn lines(&self) -> &[Cur2Line<'data>] {
        &self.lines
    }

    pub fn source_row_numbers(&self) -> &[usize] {
        &self.source_row_numbers
    }
}

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillReconciliation<'a> {
    file_count: usize,
    line_count: usize,
    source_evidence: Vec<BillSourceEvidence>,
    source_row_numbers: Vec<usize>,
    totals: Vec<BillTotal<'a>>,
    contributions: Vec<BillContribution<'a>>,
}

impl<'a> BillReconciliation<'a> {
    pub const fn file_count(&self) -> usize {
        self.file_count
    }

    pub const fn evidence_qualification(&self) -> BillEvidenceQualification {
        BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource
    }

    pub const fn status(&self) -> BillCalculationStatus {
        BillCalculationStatus::ProvisionalUnverified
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

    pub fn source_evidence(&self) -> &[BillSourceEvidence] {
        &self.source_evidence
    }

    pub fn source_rows(&self, source_index: usize) -> Option<(&BillSourceEvidence, &[usize])> {
        let evidence = self.source_evidence.get(source_index)?;
        let end = evidence
            .first_source_row_index
            .checked_add(evidence.source_row_count)?;
        let row_numbers = self
            .source_row_numbers
            .get(evidence.first_source_row_index..end)?;
        Some((evidence, row_numbers))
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BillError<'a> {
    EmptyInput,
    EmptyFile { file_index: usize },
    IncompleteFile {
        file_index: usize,
        manifest_line_count: usize,
        actual_line_count: usize,
    },
    Cur2Adapter(Cur2AdapterError),
    TooManyFiles,
    TooManyLines,
    InvalidFileId,
    FileIdTooLong,
    FileIdControlCharacter,
    DuplicateSourceChecksum { file_id: &'a str },
    DuplicateFileId { file_id: &'a str },
    DuplicateSourceRow { file_id: &'a str, row_number: usize },
    SourceIdentityOverflow,
    AllocationFailure,
    Amount(PriceError),
}

pub type BillingError<'a> = BillError<'a>;
#[verifier::external_type_specification]
pub struct ExBillError<'a>(crate::bill_file::BillError<'a>);
impl<'a> From<crate::finance::cur2_adapter::Cur2AdapterError> for BillError<'a> {
    fn from(e: crate::finance::cur2_adapter::Cur2AdapterError) -> Self { BillError::Cur2Adapter(e) }
}
impl<'a> From<crate::prices::p01::PriceError> for BillError<'a> {
    fn from(e: crate::prices::p01::PriceError) -> Self { BillError::Amount(e) }
}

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

#[cfg(inventory_verus)]
verus! {
    pub assume_specification<'rows, 'data> [crate::bill_file::duplicate_file_id] (_0: &[crate::bill_file::BillFile<'rows, 'data>]) -> std::result::Result<std::option::Option<&'rows str>, crate::bill_file::BillError<'rows>>;
    pub assume_specification<'rows, 'data> [crate::bill_file::collect_source_evidence] (_0: &[crate::bill_file::BillFile<'rows, 'data>], _1: usize) -> std::result::Result<(std::vec::Vec<crate::bill_file::BillSourceEvidence>, std::vec::Vec<usize>), crate::bill_file::BillError<'rows>>;
    pub assume_specification<'a> [crate::cur2_adapter_file::Cur2Line::<'a>::currency] (_0: crate::cur2_adapter_file::Cur2Line<'a>) -> crate::prices_p01_file::Currency;
    pub assume_specification<F> [std::cmp::Ordering::then_with] (_0: std::cmp::Ordering, _1: F) -> std::cmp::Ordering
    where
        F: std::ops::FnOnce() -> std::cmp::Ordering;
    pub assume_specification<'a> [crate::bill_file::validate_file_id] (_0: &'a str) -> std::result::Result<(), crate::bill_file::BillError<'a>>;
    pub assume_specification [crate::bill_file::compare_contributions] (_0: &crate::bill_file::BillContribution<'_>, _1: &crate::bill_file::BillContribution<'_>) -> std::cmp::Ordering;
    pub assume_specification<'a> [crate::bill_file::BillContribution::<'a>::key] (_0: crate::bill_file::BillContribution<'a>) -> crate::bill_file::BillKey<'a>;
    pub assume_specification<'a> [crate::bill_file::BillContribution::<'a>::amount] (_0: crate::bill_file::BillContribution<'a>) -> crate::prices_p01_file::Money;
    pub const MAX_BILL_FILES: usize = 4096;
    pub const MAX_BILL_LINES: usize = 100_000;
    pub const MAX_BILL_FILE_ID_BYTES: usize = 4096;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct BillSourceEvidence {
        content_checksum: [u8; 32],
        first_source_row_index: usize,
        source_row_count: usize,
    }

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

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct BillTotal<'a> {
        key: BillKey<'a>,
        charges: Money,
        credits: Money,
        net: Money,
        contribution_start: usize,
        contribution_end: usize,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct BillContribution<'a> {
        source_line: Cur2Line<'a>,
        source_file_index: usize,
        source_line_index: usize,
    }

    impl<'a> BillContribution<'a> {
        pub closed spec fn key_spec(&self) -> BillKey<'a> {
            BillKey {
                payer_account: self.source_line.payer_projection(),
                usage_account: self.source_line.usage_account_projection(),
                region: self.source_line.region_projection(),
                service: self.source_line.service_projection(),
                usage: self.source_line.usage_projection(),
                period: self.source_line.billing_period_projection(),
                currency: self.source_line.currency_projection(),
                resource_id: self.source_line.resource_projection(),
            }
        }
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct BillReconciliation<'a> {
        file_count: usize,
        line_count: usize,
        source_evidence: Vec<BillSourceEvidence>,
        source_row_numbers: Vec<usize>,
        totals: Vec<BillTotal<'a>>,
        contributions: Vec<BillContribution<'a>>,
    }

    pub closed spec fn recon_file_count(r: BillReconciliation) -> usize {
        r.file_count
    }

    pub closed spec fn recon_line_count(r: BillReconciliation) -> usize {
        r.line_count
    }

    pub closed spec fn recon_contrib_len(r: BillReconciliation) -> int {
        r.contributions@.len() as int
    }

    pub closed spec fn recon_totals(r: BillReconciliation) -> Seq<BillTotal> {
        r.totals@
    }

    pub closed spec fn duplicate_source_checksum_exists<'rows, 'data>(
        files: Seq<BillFile<'rows, 'data>>,
    ) -> bool {
        exists|left: int, right: int|
            0 <= left < right < files.len()
                && files[left].content_checksum == files[right].content_checksum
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
            let amount = contributions[end - 1].source_line.amount_projection().units() as int;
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
            let amount = contributions[end - 1].source_line.amount_projection().units() as int;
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
            files[end - 1].input_line_count as int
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
                == files[file_index].input_line_count as int
    }

    pub closed spec fn bill_totals_conserve<'a>(reconciliation: BillReconciliation<'a>) -> bool {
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
                + (if contributions[end].source_line.amount_projection().units() as int > 0 {
                    contributions[end].source_line.amount_projection().units() as int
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
                + (if contributions[end].source_line.amount_projection().units() < 0 {
                    contributions[end].source_line.amount_projection().units()
                } else { 0 }),
    {
        reveal(bill_credit_sum);
    }

    pub closed spec fn bill_total_ranges_partition<'a>(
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
    let Some(net_units) = decision::checked_add(charges.scaled_units(), credits.scaled_units())
    else {
        return Err(PriceError::Overflow);
    };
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
    result.is_ok() ==> !duplicate_source_checksum_exists(files@),
    result.is_ok() ==> recon_file_count(result->Ok_0) == files.len(),
    result.is_ok() ==> recon_contrib_len(result->Ok_0) == recon_line_count(result->Ok_0) as int,
    result.is_ok() ==> bill_totals_conserve(result->Ok_0),
    result.is_ok() ==> bill_total_ranges_partition(
        recon_totals(result->Ok_0),
        recon_contrib_len(result->Ok_0) as int,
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
    if let Some(file_id) = duplicate_source_checksum(files)? {
        return Err(BillError::DuplicateSourceChecksum { file_id });
    }
    let (source_evidence, source_row_numbers) = collect_source_evidence(files, line_count)?;
    let contributions = collect_contributions(files, line_count)?;
    aggregate_contributions(
        files.len(),
        line_count,
        source_evidence,
        source_row_numbers,
        contributions,
    )
}

pub fn reconcile_bill_exports<'id, 'rows, 'data>(
    exports: &[BillExport<'id, 'rows, 'data>],
) -> Result<BillReconciliation<'data>, BillError<'id>> {
    if exports.is_empty() {
        return Err(BillError::EmptyInput);
    }
    if !file_count_admitted(exports.len()) {
        return Err(BillError::TooManyFiles);
    }
    exports.iter().try_fold(0usize, |count, export| {
        count
            .checked_add(export.candidate_rows.len())
            .filter(|total| *total <= MAX_BILL_LINES)
            .ok_or(BillError::TooManyLines)
    })?;
    let mut files = Vec::new();
    files
        .try_reserve_exact(exports.len())
        .map_err(|_| BillError::AllocationFailure)?;
    for export in exports {
        files.push(BillFile::ingest(export.file_id, export.candidate_rows)?);
    }
    reconcile_bill(&files)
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
        invariant
            index <= files.len(),
            line_count as int == bill_file_line_sum(files@, index as int),
            forall|file_index: int| 0 <= file_index < index as int ==>
                files@[file_index].lines@.len()
                    == files@[file_index].input_line_count as int,
            line_count <= MAX_BILL_LINES,
        decreases files.len() - index,
    ))]
    while index < files.len() {
        let Some(file) = files.get(index) else {
            return Err(BillError::TooManyFiles);
        };
        validate_file_id(file.file_id)?;
        if file.lines.len() != file.input_line_count {
            return Err(BillError::IncompleteFile {
                file_index: index,
                manifest_line_count: file.input_line_count,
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

fn collect_source_evidence<'rows, 'data>(
    files: &[BillFile<'rows, 'data>],
    line_count: usize,
) -> Result<(Vec<BillSourceEvidence>, Vec<usize>), BillError<'rows>> {
    let mut evidence = Vec::new();
    evidence
        .try_reserve_exact(files.len())
        .map_err(|_| BillError::AllocationFailure)?;
    let mut row_numbers = Vec::new();
    row_numbers
        .try_reserve_exact(line_count)
        .map_err(|_| BillError::AllocationFailure)?;
    for file in files {
        let first_source_row_index = row_numbers.len();
        row_numbers.extend_from_slice(&file.source_row_numbers);
        evidence.push(BillSourceEvidence {
            content_checksum: file.content_checksum,
            first_source_row_index,
            source_row_count: file.source_row_numbers.len(),
        });
    }
    Ok((evidence, row_numbers))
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
    result.is_ok() ==> result->Ok_0.is_some() == duplicate_source_checksum_exists(files@),
))]
fn duplicate_source_checksum<'rows, 'data>(
    files: &[BillFile<'rows, 'data>],
) -> Result<Option<&'rows str>, BillError<'rows>> {
    let mut ordered = Vec::new();
    ordered
        .try_reserve_exact(files.len())
        .map_err(|_| BillError::AllocationFailure)?;
    for (index, file) in files.iter().enumerate() {
        ordered.push((index, file.content_checksum, file.file_id));
    }
    ordered.sort_unstable_by(|left, right| {
        left.1
            .cmp(&right.1)
            .then_with(|| left.2.cmp(right.2))
            .then_with(|| left.0.cmp(&right.0))
    });
    for pair_index in 0..ordered.len().saturating_sub(1) {
        if ordered[pair_index].1 == ordered[pair_index + 1].1 {
            return Ok(Some(ordered[pair_index + 1].2));
        }
    }
    Ok(None)
}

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
    ordered_ids
        .sort_unstable_by(|left, right| left.1.cmp(right.1).then_with(|| left.0.cmp(&right.0)));

    for index in 1..ordered_ids.len() {
        if decision::adjacent_duplicate_id(&ordered_ids, index) {
            let Some((_, file_id)) = ordered_ids.get(index).copied() else {
                return Err(BillError::TooManyFiles);
            };
            return Ok(Some(file_id));
        }
    }
    Ok(None)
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
        invariant
            file_index <= files.len(),
            contributions@.len() == bill_file_line_sum(files@, file_index as int),
        decreases files.len() - file_index,
    ))]
    while file_index < files.len() {
        let Some(file) = files.get(file_index) else {
            return Err(BillError::TooManyFiles);
        };
        let mut line_index = 0usize;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                line_index <= file.lines.len(),
                contributions@.len() == bill_file_line_sum(files@, file_index as int)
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
    result.payer_account == line.payer_projection(),
    result.usage_account == line.usage_account_projection(),
    result.region == line.region_projection(),
    result.service == line.service_projection(),
    result.usage == line.usage_projection(),
    result.period == line.billing_period_projection(),
    result.currency == line.currency_projection(),
    result.resource_id == line.resource_projection(),
))]
fn key_for<'a>(line: &Cur2Line<'a>) -> BillKey<'a> {
    let normalized = line.normalized();
    #[cfg(inventory_verus)]
    proof! {
        assert(normalized == line.normalized_spec());
        assert(normalized.payer_projection() == line.payer_projection());
        assert(normalized.usage_account_projection() == line.usage_account_projection());
        assert(normalized.region_projection() == line.region_projection());
        assert(normalized.service_projection() == line.service_projection());
        assert(normalized.usage_projection() == line.usage_projection());
        assert(normalized.period_projection() == line.period_projection());
        assert(normalized.amount_projection().denomination() == line.currency_projection());
        assert(normalized.resource_projection() == line.resource_projection());
    }
    BillKey {
        payer_account: normalized.payer_account(),
        usage_account: normalized.usage_account(),
        region: normalized.region(),
        service: normalized.service(),
        usage: normalized.usage(),
        period: normalized.billing_period(),
        currency: normalized.amount().currency(),
        resource_id: normalized.resource_id(),
    }
}

fn compare_contributions(left: &BillContribution<'_>, right: &BillContribution<'_>) -> Ordering {
    compare_keys(&left.key(), &right.key())
        .then_with(|| {
            left.amount()
                .scaled_units()
                .cmp(&right.amount().scaled_units())
        })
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
            (left.period.year(), left.period.month())
                .cmp(&(right.period.year(), right.period.month()))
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
        result->Ok_0.contributions@.len() as int,
    ),
))]
fn aggregate_contributions<'rows, 'data>(
    file_count: usize,
    line_count: usize,
    source_evidence: Vec<BillSourceEvidence>,
    source_row_numbers: Vec<usize>,
    contributions: Vec<BillContribution<'data>>,
) -> Result<BillReconciliation<'data>, BillError<'rows>> {
    let mut totals = Vec::new();
    totals
        .try_reserve_exact(contributions.len())
        .map_err(|_| BillError::AllocationFailure)?;
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= contributions.len(),
            totals@.len() == 0 ==> index == 0,
            totals@.len() > 0 ==> totals@[0].contribution_start == 0,
            totals@.len() > 0 ==> totals@[totals@.len() - 1].contribution_end == index,
            forall|total_index: int| 0 <= total_index < totals@.len() ==> (
                #[trigger] totals@[total_index].contribution_start
                    < totals@[total_index].contribution_end
                && forall|contribution_index: int|
                    totals@[total_index].contribution_start as int <= contribution_index
                        < totals@[total_index].contribution_end as int ==>
                            #[trigger] contributions@[contribution_index].key_spec()
                                == totals@[total_index].key
            ),
            forall|total_index: int| 0 <= total_index < totals@.len() ==> (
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
            totals@.len() <= index,
            forall|total_index: int| 0 <= total_index + 1 < totals@.len() ==>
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
        let (charges, credits, end) =
            aggregate_key(&contributions, start, key, zero).map_err(|e| BillError::Amount(e))?;
        index = end;
        #[cfg(inventory_verus)]
        proof! {
            assert(key.currency == charges.denomination());
            assert(key.currency == credits.denomination());
        }
        let total = publish_total(key, charges, credits, start, end).map_err(|e| BillError::Amount(e))?;
        totals.push(total);
    }
    Ok(BillReconciliation {
        file_count,
        line_count,
        source_evidence,
        source_row_numbers,
        totals,
        contributions,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        BillError, BillEvidenceQualification, BillFile, MAX_BILL_FILE_ID_BYTES, reconcile_bill,
    };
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
        rows: &[Cur2ExportRow<'static>],
    ) -> super::BillFile<'rows, 'static> {
        super::BillFile::ingest(file_id, rows).expect("valid billing rows adapt")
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
        let file = file("cur-export-2026-01", &file_rows);
        let files = [file];
        let result = reconcile_bill(&files).expect("unique valid file reconciles");

        assert_eq!(result.file_count(), 1);
        assert_eq!(
            result.evidence_qualification(),
            BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource,
        );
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
        assert_eq!(
            contributions[0].amount(),
            contributions[0].source_line().amount()
        );
        assert_eq!(
            contributions[0].amount(),
            Money::new(-23_000_000_000, Currency::USD)
        );
        assert_eq!(contributions[0].source_file_index(), 0);
        assert_eq!(contributions[0].source_line_index(), 1);
        assert_eq!(contributions[0].source_line(), lines[1]);
        assert_eq!(contributions[1].key(), total.key());
        assert_eq!(
            contributions[1].amount(),
            contributions[1].source_line().amount()
        );
        assert_eq!(
            contributions[1].amount(),
            Money::new(123_000_000_000, Currency::USD)
        );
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
                (
                    contribution.source_file_index(),
                    contribution.source_line_index(),
                )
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
        let result = reconcile_bill(&[file("api-export", &[api_row])])
            .expect("API usage charge without a resource ID is valid");

        assert_eq!(result.line_count(), 1);
        assert_eq!(result.totals().len(), 1);
        assert_eq!(result.totals()[0].key().service(), "AmazonEC2");
        assert_eq!(result.totals()[0].key().usage(), "APICall");
        assert_eq!(result.totals()[0].key().resource_id(), None);
        assert_eq!(
            result.totals()[0].charges(),
            Money::new(7_500_000_000, Currency::USD)
        );
        assert_eq!(result.totals()[0].credits(), Money::new(0, Currency::USD));
        assert_eq!(
            result.totals()[0].net(),
            Money::new(7_500_000_000, Currency::USD)
        );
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
        let result = reconcile_bill(&[file("mixed-usage-export", &file_rows)])
            .expect("valid lines with distinct usages reconcile independently");

        assert_eq!(result.totals().len(), 2);
        assert_eq!(result.totals()[0].key().usage(), "APICall");
        assert_eq!(
            result.totals()[0].charges(),
            Money::new(7_500_000_000, Currency::USD)
        );
        assert_eq!(result.totals()[1].key().usage(), "TimedStorage-ByteHrs");
        assert_eq!(
            result.totals()[1].charges(),
            Money::new(12_500_000_000, Currency::USD)
        );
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
    fn duplicate_content_after_success_is_rejected_without_a_partial_result() {
        let input = row(1, "1.0000000000");
        let file_rows = [input];
        let accepted_file = file("same-export", &file_rows);
        let accepted = reconcile_bill(&[accepted_file.clone()]).expect("first file is accepted");
        let duplicate_files = [accepted_file.clone(), accepted_file];
        let rejected = reconcile_bill(&duplicate_files);

        assert_eq!(accepted.line_count(), 1);
        assert_eq!(accepted.totals().len(), 1);
        assert_eq!(
            accepted.totals()[0].net(),
            Money::new(10_000_000_000, Currency::USD)
        );
        assert_eq!(
            rejected,
            Err(BillError::DuplicateFileId {
                file_id: "same-export"
            })
        );
        assert!(accepted.total_contributions(0).is_some());
    }

    #[test]
    fn repeated_source_identifier_with_changed_content_is_rejected_deterministically() {
        let first_row = row(1, "1.0000000000");
        let changed_row = row(1, "2.0000000000");
        let first = file("same-path", &[first_row]);
        let changed = file("same-path", &[changed_row]);
        let reverse_order = [changed.clone(), first.clone()];
        let forward_order = [first, changed];

        assert_eq!(
            reconcile_bill(&forward_order),
            Err(BillError::DuplicateFileId {
                file_id: "same-path"
            }),
        );
        assert_eq!(
            reconcile_bill(&reverse_order),
            Err(BillError::DuplicateFileId {
                file_id: "same-path"
            }),
        );
    }

    #[test]
    fn duplicate_content_diagnostic_is_stable_when_exports_are_reordered() {
        let row = row(1, "1.0000000000");
        let alpha = file("alpha", &[row]);
        let beta = file("beta", &[row]);

        assert_eq!(
            reconcile_bill(&[alpha.clone(), beta.clone()]),
            Err(BillError::DuplicateSourceChecksum { file_id: "beta" }),
        );
        assert_eq!(
            reconcile_bill(&[beta, alpha]),
            Err(BillError::DuplicateSourceChecksum { file_id: "beta" }),
        );
    }

    #[test]
    fn identical_source_under_distinct_labels_is_rejected() {
        let input = row(1, "1.0000000000");
        let rows = [input];
        let first = file("cur-export", &rows);
        let retry = file("retry-cur-export", &rows);

        assert_eq!(first.content_checksum(), retry.content_checksum());
        assert_eq!(
            reconcile_bill(&[first, retry]),
            Err(BillError::DuplicateSourceChecksum {
                file_id: "retry-cur-export"
            })
        );
    }

    #[test]
    fn repeated_source_row_is_rejected_but_equal_amount_rows_with_distinct_numbers_remain() {
        let same_row = row(1, "1.0000000000");
        let repeated_rows = [same_row, same_row];
        assert_eq!(
            BillFile::ingest("repeated-row", &repeated_rows),
            Err(BillError::DuplicateSourceRow {
                file_id: "repeated-row",
                row_number: 1,
            })
        );

        let first = row(1, "1.0000000000");
        let second = row(2, "1.0000000000");
        let distinct_rows = [first, second];
        let result = reconcile_bill(&[file("distinct-rows", &distinct_rows)])
            .expect("distinct source row identities are both counted");
        assert_eq!(result.line_count(), 2);
        assert_eq!(
            result.totals()[0].net(),
            Money::new(20_000_000_000, Currency::USD)
        );
    }

    #[test]
    fn overflow_at_reconciliation_boundary_does_not_poison_a_later_success() {
        let first = row(1, "8507059173023461586584365185.8");
        let second = row(2, "8507059173023461586584365185.8");
        let file_rows = [first, second];
        let overflow_file = file("overflow-export", &file_rows);

        assert_eq!(
            reconcile_bill(&[overflow_file]),
            Err(BillError::Amount(PriceError::Overflow)),
        );

        let valid = row(3, "1.0000000000");
        let recovered_file = file("valid-export", &[valid]);
        let recovered = reconcile_bill(&[recovered_file])
            .expect("a failed reconciliation does not affect the next one");
        assert_eq!(recovered.line_count(), 1);
        assert_eq!(recovered.totals().len(), 1);
        assert_eq!(
            recovered.totals()[0].net(),
            Money::new(10_000_000_000, Currency::USD)
        );
    }

    #[test]
    fn truncated_bill_file_is_rejected_without_publishing_a_partial_ledger() {
        let input = row(1, "1.0000000000");
        let mut truncated_file = file("truncated-export", &[input]);
        truncated_file.lines.truncate(0);

        assert_eq!(
            reconcile_bill(&[truncated_file]),
            Err(BillError::IncompleteFile {
                file_index: 0,
                manifest_line_count: 1,
                actual_line_count: 0,
            }),
        );
    }

    #[test]
    fn full_width_charge_and_credit_amounts_reconcile_exactly() {
        let maximum = row(1, "17014118346046923173168730371.5884105727");
        let minimum = Cur2ExportRow {
            line_item_type: Some("Credit"),
            amount: Some("-17014118346046923173168730371.5884105728"),
            ..row(2, "-17014118346046923173168730371.5884105728")
        };
        let result = reconcile_bill(&[file("full-width", &[maximum, minimum])])
            .expect("the separate charge and credit sums each fit i128");

        assert_eq!(result.totals().len(), 1);
        assert_eq!(result.totals()[0].charges().scaled_units(), i128::MAX);
        assert_eq!(result.totals()[0].credits().scaled_units(), i128::MIN);
        assert_eq!(result.totals()[0].net().scaled_units(), -1);
    }

    #[test]
    fn caller_labels_do_not_control_source_deduplication() {
        let first_row = row(1, "1.0000000000");
        let second_row = row(2, "2.0000000000");
        let first = file("source-a", &[first_row]);
        let second = file("source-b", &[second_row]);
        let result =
            reconcile_bill(&[first, second]).expect("distinct source identifiers are distinct");
        assert_eq!(result.line_count(), 2);
        assert_eq!(
            result.totals()[0].net(),
            Money::new(30_000_000_000, Currency::USD)
        );
    }

    #[test]
    fn file_identity_rejects_invalid_and_adjacent_oversize_values() {
        let input = row(1, "1");
        let maximum_id = "x".repeat(MAX_BILL_FILE_ID_BYTES);
        let overlong_id = "x".repeat(MAX_BILL_FILE_ID_BYTES + 1);

        assert_eq!(file(&maximum_id, &[input]).file_id(), maximum_id);
        assert!(matches!(
            BillFile::ingest("  \t", &[input]),
            Err(BillError::InvalidFileId)
        ));
        assert!(matches!(
            BillFile::ingest("id\n", &[input]),
            Err(BillError::FileIdControlCharacter)
        ));
        assert!(matches!(
            BillFile::ingest(&overlong_id, &[input]),
            Err(BillError::FileIdTooLong)
        ));
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> start < contributions.len(),
    result.is_ok() ==> contributions@[start as int].key_spec() == key,
    result.is_ok() ==> result->Ok_0.0.denomination() == key.currency,
    result.is_ok() ==> result->Ok_0.1.denomination() == key.currency,
    result.is_ok() ==> result->Ok_0.0.scaled_units() as int
        == bill_charge_sum(contributions@, start as int, result->Ok_0.2 as int),
    result.is_ok() ==> result->Ok_0.1.scaled_units() as int
        == bill_credit_sum(contributions@, start as int, result->Ok_0.2 as int),
    result.is_ok() ==> start < result->Ok_0.2 <= contributions.len(),
    result.is_ok() ==> forall|contribution_index: int|
        start as int <= contribution_index < result->Ok_0.2 as int ==>
            contributions@[contribution_index].key_spec() == key,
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
        invariant
            start <= index,
            index <= contributions.len(),
            charges.scaled_units() as int
                == bill_charge_sum(contributions@, start as int, index as int),
            credits.scaled_units() as int
                == bill_credit_sum(contributions@, start as int, index as int),
            forall|contribution_index: int|
                start as int <= contribution_index < index as int ==>
                    contributions@[contribution_index].key_spec() == key,
            charges.denomination() == key.currency,
            credits.denomination() == key.currency,
        decreases contributions.len() - index,
    ))]
    while let Some(contribution) = contributions.get(index) {
        if contribution.key() != key {
            break;
        }
        #[cfg(inventory_verus)]
        let previous_index = index;
        let amount = contribution.amount().scaled_units();
        let (charge_units, credit_units) =
            decision::accumulate_signed(charges.scaled_units(), credits.scaled_units(), amount)
                .ok_or(PriceError::Overflow)?;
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
