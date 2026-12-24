//! `aws-inventory cost`: one AWS Data Exports CUR 2.0 partition on local disk
//! to a per-currency cost report, with no AWS calls.
//!
//! This file is the thin shell (file system and PostgreSQL); every decision
//! lives in the pure modules below. The behaviour is specified by
//! specs/tla/cost_command/CostCommand.tla.

pub mod convert;
pub mod fold;
pub mod manifest;
pub mod projection;
pub mod refusal;
pub mod report;

use inventory_assessment::finance::bill::{BillExport, MAX_BILL_LINES};
use parquet::file::reader::{ChunkReader, FileReader, SerializedFileReader};
use projection::{OwnedRow, plan_projection, project_row};
use refusal::{Reason, Refusal, refuse};
use report::CandidateKey;
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    Csv,
}

#[derive(Clone, Debug)]
pub struct Request {
    /// The export directory that holds `data/` and `metadata/`.
    pub cur_dir: PathBuf,
    /// `YYYY-MM`, already checked by `BillingPeriod::parse`.
    pub period: String,
    /// Environment variable that holds a PostgreSQL reader URL.
    pub database_env: Option<String>,
    pub format: Format,
}

/// Rows of one listed part, in read order.
#[derive(Clone, Debug)]
pub struct Part {
    /// Path relative to `--cur-dir`; the ledger's file ID.
    pub file_id: String,
    pub rows: Vec<OwnedRow>,
}

/// Everything read from the export before the library runs.
#[derive(Clone, Debug)]
pub struct Export {
    pub parts: Vec<Part>,
    pub claimed_rows: usize,
}

impl Export {
    pub fn row_count(&self) -> usize {
        self.parts.iter().map(|part| part.rows.len()).sum()
    }

    /// Global row numbers of cost lines whose shortest decimal was rounded.
    pub fn rounded_rows(&self) -> BTreeSet<usize> {
        self.parts
            .iter()
            .flat_map(|part| &part.rows)
            .filter(|row| row.cost_rounded)
            .map(|row| row.row_number)
            .collect()
    }
}

/// Runs the command: the rendered report, or the refusal.
pub async fn run(request: &Request) -> Result<String, Refusal> {
    let export = read_export(&request.cur_dir, &request.period)?;
    let stored = match &request.database_env {
        Some(name) => Some(read_stored_keys(name, &lookup_keys(&export)?).await?),
        None => None,
    };
    let report = cost_report(&export, &request.period, stored.as_ref())?;
    Ok(match request.format {
        Format::Json => report::render_json(&report),
        Format::Csv => report::render_csv(&report),
    })
}

/// `validate_counts` and the library ledger of `export`, handed to `use_ledger`.
fn with_ledger<T>(
    export: &Export,
    use_ledger: impl FnOnce(&report::Ledger<'_, '_>) -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    report::validate_counts(export.row_count(), export.claimed_rows)?;
    let views: Vec<Vec<_>> = export
        .parts
        .iter()
        .map(|part| part.rows.iter().map(OwnedRow::view).collect())
        .collect();
    // One export per non-empty listed part: the library refuses an empty
    // part without an authenticated source identity.
    let exports: Vec<BillExport<'_, '_, '_>> = export
        .parts
        .iter()
        .zip(&views)
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(part, rows)| BillExport::new(&part.file_id, rows))
        .collect();
    use_ledger(&report::reconcile(&exports)?)
}

/// The distinct candidate keys of the export's lines, for the stored-key read.
pub fn lookup_keys(export: &Export) -> Result<Vec<CandidateKey>, Refusal> {
    with_ledger(export, |ledger| {
        Ok(report::distinct_keys(&report::candidate_keys(
            &ledger.reconciliation,
        )))
    })
}

/// The pure pipeline of the command over an export already read: validated
/// counts, the library ledger and its roll-up. `stored`, when given, is the
/// set of stored resource keys the candidate join looks lines up in; `None`
/// leaves the join absent. The client report passes every key of its one
/// source, so its cost section equals this command's output.
pub fn cost_report(
    export: &Export,
    period: &str,
    stored: Option<&BTreeSet<CandidateKey>>,
) -> Result<report::Report, Refusal> {
    with_ledger(export, |ledger| {
        let verdicts = stored.map(|stored| {
            report::verdicts(&report::candidate_keys(&ledger.reconciliation), stored)
        });
        report::build_report(
            period,
            export.parts.len(),
            ledger,
            &export.rounded_rows(),
            verdicts.as_deref(),
        )
    })
}

/// Reads the manifest and then every listed part, in manifest order.
/// Unlisted files in the partition are never opened.
pub fn read_export(cur_dir: &Path, period: &str) -> Result<Export, Refusal> {
    let bytes = read_manifest(cur_dir, period)?;
    let plan = manifest::plan_manifest(&bytes, period)?;
    let mut parts = Vec::with_capacity(plan.parts.len());
    let mut count = 0usize;
    for file_id in plan.parts {
        let path = cur_dir.join(&file_id);
        let file = std::fs::File::open(&path).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => refuse(
                Reason::PartMissing,
                format!("{file_id} is listed in the manifest but missing"),
            ),
            _ => refuse(Reason::UnreadablePart, format!("{file_id}: {error}")),
        })?;
        let rows = read_part(file, &file_id, period, &mut count)?;
        parts.push(Part { file_id, rows });
    }
    Ok(Export {
        parts,
        claimed_rows: plan.row_count,
    })
}

fn read_manifest(cur_dir: &Path, period: &str) -> Result<Vec<u8>, Refusal> {
    let directory = cur_dir.join(manifest::metadata_dir(period));
    let no_manifest = |why: String| {
        refuse(
            Reason::NoManifest,
            format!("{}: {why}", directory.display()),
        )
    };
    let entries = std::fs::read_dir(&directory).map_err(|error| no_manifest(error.to_string()))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| no_manifest(error.to_string()))?;
        // Follows symbolic links; subdirectories (per-execution copies) do
        // not count. An entry that cannot be inspected (a dangling link)
        // counts, so it is refused rather than silently passed over.
        let is_file = std::fs::metadata(entry.path())
            .ok()
            .is_none_or(|metadata| metadata.is_file());
        if let (true, Ok(name)) = (is_file, entry.file_name().into_string()) {
            names.push(name);
        }
    }
    names.sort();
    let name = manifest::select_manifest(&names, period)?;
    let path = directory.join(name);
    let bad = |why: String| refuse(Reason::BadManifest, format!("{}: {why}", path.display()));
    let file = std::fs::File::open(&path).map_err(|error| bad(error.to_string()))?;
    let mut bytes = Vec::new();
    file.take(manifest::MAX_MANIFEST_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| bad(error.to_string()))?;
    if u64::try_from(bytes.len())
        .ok()
        .is_none_or(|len| len > manifest::MAX_MANIFEST_BYTES)
    {
        return Err(bad(format!(
            "larger than {} bytes",
            manifest::MAX_MANIFEST_BYTES
        )));
    }
    Ok(bytes)
}

/// Reads one listed part (`OpenPart` then `ReadRow` for each row). `count`
/// is the number of rows read so far across parts; rows are numbered
/// globally from 1 in manifest order (`GlobalRowNumbers`).
pub fn read_part<R: ChunkReader + 'static>(
    source: R,
    file_id: &str,
    period: &str,
    count: &mut usize,
) -> Result<Vec<OwnedRow>, Refusal> {
    // The Parquet crate asserts on some corrupt metadata (for example a
    // negative column chunk offset) instead of returning an error. Such a
    // part is unreadable: refuse it rather than abort without a reason.
    let mut read = *count;
    let rows = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_part_rows(source, file_id, period, &mut read)
    }))
    .unwrap_or_else(|_| {
        Err(refuse(
            Reason::UnreadablePart,
            format!("{file_id}: the Parquet reader rejected the file"),
        ))
    })?;
    *count = read;
    Ok(rows)
}

fn read_part_rows<R: ChunkReader + 'static>(
    source: R,
    file_id: &str,
    period: &str,
    count: &mut usize,
) -> Result<Vec<OwnedRow>, Refusal> {
    let unreadable = |why: String| refuse(Reason::UnreadablePart, format!("{file_id}: {why}"));
    let reader =
        SerializedFileReader::new(source).map_err(|error| unreadable(error.to_string()))?;
    let projection = plan_projection(reader.metadata().file_metadata().schema_descr())
        .map_err(|refusal| refuse(refusal.reason, format!("{file_id}: {}", refusal.detail)))?;
    let rows = reader
        .get_row_iter(Some(projection.schema.clone()))
        .map_err(|error| unreadable(error.to_string()))?;
    let mut owned = Vec::new();
    for row in rows {
        let row = row.map_err(|error| unreadable(error.to_string()))?;
        let number = count
            .checked_add(1)
            .filter(|number| *number <= MAX_BILL_LINES)
            .ok_or_else(|| {
                refuse(
                    Reason::TooManyRows,
                    format!(
                        "{file_id} holds row {} of the export; at most {MAX_BILL_LINES} are read, and the command refuses rather than truncate",
                        count.saturating_add(1)
                    ),
                )
            })?;
        owned.push(project_row(&row, &projection, period, number, file_id)?);
        *count = number;
    }
    Ok(owned)
}

/// The candidate keys stored in the inventory, read in one read-only,
/// repeatable-read snapshot (`ReadSnapshot`, `OneSnapshot`).
async fn read_stored_keys(
    database_env: &str,
    keys: &[CandidateKey],
) -> Result<BTreeSet<CandidateKey>, Refusal> {
    let unavailable = |why: String| refuse(Reason::DbUnavailable, why);
    let url = std::env::var(database_env)
        .map_err(|_| unavailable(format!("set {database_env} to a PostgreSQL reader URL")))?;
    let database = inventory_read::pg::Database::open_topology(&url, Duration::from_secs(30))
        .await
        .map_err(|error| unavailable(error.to_string()))?;
    let result = async {
        let mut snapshot = database
            .snapshot()
            .await
            .map_err(|error| unavailable(error.to_string()))?;
        let mut stored = BTreeSet::new();
        for batch in keys.chunks(inventory_read::model::MAX_PAGE_LIMIT) {
            let ids: Vec<(&str, &str, &str)> = batch
                .iter()
                .map(|(account, region, id)| (account.as_str(), region.as_str(), id.as_str()))
                .collect();
            // An error drops the snapshot, which rolls the transaction back.
            let found = snapshot
                .stored_resource_ids(&ids)
                .await
                .map_err(|error| unavailable(error.to_string()))?;
            stored.extend(found);
        }
        snapshot
            .finish()
            .await
            .map_err(|error| unavailable(error.to_string()))?;
        Ok(stored)
    }
    .await;
    database.close().await;
    result
}
