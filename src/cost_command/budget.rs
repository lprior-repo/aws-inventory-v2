use super::manifest::ManifestPlan;
use super::projection::OwnedRow;
use super::refusal::{Reason, Refusal, refuse};
use super::report::{self, CandidateKey};
use inventory_assessment::finance::bill::{BillExport, MAX_BILL_LINES};
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use std::collections::BTreeSet;
use std::io::ErrorKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub file_id: String,
    pub rows: Vec<OwnedRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    pub parts: Vec<Part>,
    pub claimed_rows: usize,
}

impl Export {
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.parts
            .iter()
            .fold(0usize, |total, part| total.saturating_add(part.rows.len()))
    }

    #[must_use]
    pub fn rounded_rows(&self) -> BTreeSet<usize> {
        self.parts
            .iter()
            .flat_map(|part| &part.rows)
            .filter(|row| row.cost_rounded)
            .map(|row| row.row_number)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportBudget {
    rows_read: usize,
    max_rows: usize,
    retained: u64,
}

pub const MAX_PART_ROW_GROUP_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_RETAINED_BYTES: u64 = 32 * 1024 * 1024;

impl Default for ExportBudget {
    fn default() -> Self {
        Self::new()
    }
}

impl ExportBudget {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            rows_read: 0,
            max_rows: MAX_BILL_LINES,
            retained: 0,
        }
    }

    #[must_use]
    pub const fn with_limit(max_rows: usize) -> Self {
        Self {
            rows_read: 0,
            max_rows,
            retained: 0,
        }
    }

    #[must_use]
    pub const fn from_count(rows_read: usize) -> Self {
        Self {
            rows_read,
            max_rows: MAX_BILL_LINES,
            retained: 0,
        }
    }

    #[must_use]
    pub const fn from_count_with_limit(rows_read: usize, max_rows: usize) -> Self {
        Self {
            rows_read,
            max_rows,
            retained: 0,
        }
    }

    pub fn retain_row(
        &mut self,
        file_id: &str,
        row: &super::projection::OwnedRow,
    ) -> Result<(), Refusal> {
        self.retained = self.retained.saturating_add(owned_row_bytes(row));
        if self.retained > MAX_RETAINED_BYTES {
            return Err(refuse(
                Reason::UnreadablePart,
                format!(
                    "{file_id}: the export's projected rows retain {} bytes, above the {MAX_RETAINED_BYTES} byte bound",
                    self.retained
                ),
            ));
        }
        Ok(())
    }

    #[must_use]
    pub const fn rows_read(self) -> usize {
        self.rows_read
    }

    #[must_use]
    pub const fn max_rows(self) -> usize {
        self.max_rows
    }

    #[must_use]
    pub const fn remaining(self) -> usize {
        self.max_rows.saturating_sub(self.rows_read)
    }

    pub fn admit_row(&mut self, file_id: &str) -> Result<usize, Refusal> {
        let number = self
            .rows_read
            .checked_add(1)
            .filter(|number| *number <= self.max_rows)
            .ok_or_else(|| {
                refuse(
                    Reason::TooManyRows,
                    format!(
                        "{file_id} holds row {} of the export; at most {} are read, and the command refuses rather than truncate",
                        self.rows_read.saturating_add(1),
                        self.max_rows
                    ),
                )
            })?;
        self.rows_read = number;
        Ok(number)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportAssembly {
    parts: Vec<Part>,
    claimed_rows: usize,
    budget: ExportBudget,
}

impl ExportAssembly {
    #[must_use]
    pub fn from_plan(plan: &ManifestPlan) -> Self {
        Self::with_budget(plan.parts.len(), plan.row_count, ExportBudget::new())
    }

    #[must_use]
    pub fn with_budget(part_capacity: usize, claimed_rows: usize, budget: ExportBudget) -> Self {
        Self {
            parts: Vec::with_capacity(
                part_capacity.min(inventory_assessment::finance::bill::MAX_BILL_FILES),
            ),
            claimed_rows,
            budget,
        }
    }

    #[must_use]
    pub const fn budget(&self) -> ExportBudget {
        self.budget
    }

    pub fn budget_mut(&mut self) -> &mut ExportBudget {
        &mut self.budget
    }

    pub fn push_part(&mut self, file_id: String, rows: Vec<OwnedRow>) {
        self.parts.push(Part { file_id, rows });
    }

    #[must_use]
    pub fn finish(self) -> Export {
        Export {
            parts: self.parts,
            claimed_rows: self.claimed_rows,
        }
    }
}

#[must_use]
pub fn owned_row_bytes(row: &super::projection::OwnedRow) -> u64 {
    let overhead = u64::try_from(size_of::<OwnedRow>()).unwrap_or(u64::MAX);
    let text = [
        row.line_item_type.as_deref(),
        row.reservation_arn.as_deref(),
        row.period_start.as_deref(),
        row.payer_account.as_deref(),
        row.usage_account.as_deref(),
        row.region.as_deref(),
        row.service.as_deref(),
        row.usage.as_deref(),
        row.usage_start.as_deref(),
        row.usage_end.as_deref(),
        row.usage_amount.as_deref(),
        row.amount.as_deref(),
        row.currency.as_deref(),
        row.resource_id.as_deref(),
    ]
    .into_iter()
    .map(|field| match field {
        Some(text) => u64::try_from(text.len()).unwrap_or(u64::MAX),
        None => 0,
    })
    .fold(0_u64, |total, bytes| total.saturating_add(bytes));
    text.saturating_add(overhead)
}

#[must_use]
pub fn part_open_refusal(file_id: &str, kind: ErrorKind, detail: &str) -> Refusal {
    if kind == ErrorKind::NotFound {
        refuse(
            Reason::PartMissing,
            format!("{file_id} is listed in the manifest but missing"),
        )
    } else {
        refuse(Reason::UnreadablePart, format!("{file_id}: {detail}"))
    }
}

#[must_use]
pub fn unreadable_part_panic(file_id: &str) -> Refusal {
    refuse(
        Reason::UnreadablePart,
        format!("{file_id}: the Parquet reader rejected the file"),
    )
}

#[must_use]
pub fn scope_part_refusal(file_id: &str, refusal: Refusal) -> Refusal {
    refuse(refusal.reason, format!("{file_id}: {}", refusal.detail))
}

#[must_use]
pub fn part_views(export: &Export) -> Vec<Vec<Cur2ExportRow<'_>>> {
    export
        .parts
        .iter()
        .map(|part| part.rows.iter().map(OwnedRow::view).collect())
        .collect()
}

#[must_use]
pub fn bill_exports<'id, 'rows, 'data>(
    parts: &'id [Part],
    views: &'rows [Vec<Cur2ExportRow<'data>>],
) -> Vec<BillExport<'id, 'rows, 'data>> {
    parts
        .iter()
        .zip(views)
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(part, rows)| BillExport::new(&part.file_id, rows))
        .collect()
}

pub fn with_ledger<T>(
    export: &Export,
    use_ledger: impl FnOnce(&report::Ledger<'_, '_>) -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    report::validate_counts(export.row_count(), export.claimed_rows)?;
    let views = part_views(export);
    let exports = bill_exports(&export.parts, &views);
    use_ledger(&report::reconcile(&exports)?)
}

pub fn key_lookup_batches(
    keys: &[CandidateKey],
    max_batch_size: usize,
) -> impl Iterator<Item = Vec<(&str, &str, &str)>> {
    let chunk_size = max_batch_size.max(1);
    keys.chunks(chunk_size).map(|batch| {
        batch
            .iter()
            .map(|(account, region, id)| (account.as_str(), region.as_str(), id.as_str()))
            .collect()
    })
}

#[cfg(test)]
mod tests;
