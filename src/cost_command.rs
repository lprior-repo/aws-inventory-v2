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

const MAX_PART_ROW_GROUP_BYTES: u64 = 64 * 1024 * 1024;

const MAX_RETAINED_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Default)]
struct ExportBudget {
    rows: usize,
    retained: u64,
}

fn owned_row_bytes(row: &OwnedRow) -> u64 {
    const OVERHEAD: u64 = 64;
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
    .map(|field| field.map_or(0_u64, |text| u64::try_from(text.len()).unwrap_or(u64::MAX)))
    .fold(0_u64, |total, bytes| total.saturating_add(bytes));
    text.saturating_add(OVERHEAD)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    Csv,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub cur_dir: PathBuf,

    pub period: String,

    pub database_env: Option<String>,
    pub format: Format,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub file_id: String,
    pub rows: Vec<OwnedRow>,
}

#[derive(Clone, Debug)]
pub struct Export {
    pub parts: Vec<Part>,
    pub claimed_rows: usize,
}

impl Export {
    pub fn row_count(&self) -> usize {
        self.parts.iter().map(|part| part.rows.len()).sum()
    }

    pub fn rounded_rows(&self) -> BTreeSet<usize> {
        self.parts
            .iter()
            .flat_map(|part| &part.rows)
            .filter(|row| row.cost_rounded)
            .map(|row| row.row_number)
            .collect()
    }
}

pub async fn run(request: &Request) -> Result<String, Refusal> {
    let export = read_export(&request.cur_dir, &request.period)?;
    let ledger = reconcile(&export)?;
    let stored = match &request.database_env {
        Some(name) => Some(read_stored_keys(name, &lookup_keys(&ledger)).await?),
        None => None,
    };
    let report = cost_report(&export, &ledger, &request.period, stored.as_ref())?;
    Ok(match request.format {
        Format::Json => report::render_json(&report),
        Format::Csv => report::render_csv(&report),
    })
}

pub fn reconcile(export: &Export) -> Result<report::Ledger<'_, '_>, Refusal> {
    report::validate_counts(export.row_count(), export.claimed_rows)?;
    let views: Vec<Vec<_>> = export
        .parts
        .iter()
        .map(|part| part.rows.iter().map(OwnedRow::view).collect())
        .collect();

    let exports: Vec<BillExport<'_, '_, '_>> = export
        .parts
        .iter()
        .zip(&views)
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(part, rows)| BillExport::new(&part.file_id, rows))
        .collect();
    report::reconcile(&exports)
}

pub fn lookup_keys(ledger: &report::Ledger<'_, '_>) -> Vec<CandidateKey> {
    report::distinct_keys(&report::candidate_keys(&ledger.reconciliation))
}

pub fn cost_report(
    export: &Export,
    ledger: &report::Ledger<'_, '_>,
    period: &str,
    stored: Option<&BTreeSet<CandidateKey>>,
) -> Result<report::Report, Refusal> {
    let verdicts = stored
        .map(|stored| report::verdicts(&report::candidate_keys(&ledger.reconciliation), stored));
    report::build_report(
        period,
        export.parts.len(),
        ledger,
        &export.rounded_rows(),
        verdicts.as_deref(),
    )
}

pub fn read_export(cur_dir: &Path, period: &str) -> Result<Export, Refusal> {
    let bytes = read_manifest(cur_dir, period)?;
    let plan = manifest::plan_manifest(&bytes, period)?;
    let mut parts = Vec::with_capacity(plan.parts.len());
    let mut budget = ExportBudget::default();
    for file_id in plan.parts {
        let path = cur_dir.join(&file_id);
        let file = open_no_follow(&path).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => refuse(
                Reason::PartMissing,
                format!("{file_id} is listed in the manifest but missing"),
            ),
            _ => refuse(Reason::UnreadablePart, format!("{file_id}: {error}")),
        })?;
        let rows = read_budgeted_part(file, &file_id, period, &mut budget)?;
        parts.push(Part { file_id, rows });
    }
    Ok(Export {
        parts,
        claimed_rows: plan.row_count,
    })
}

fn open_no_follow(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY | libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
    }
    Ok(file)
}

fn read_manifest(cur_dir: &Path, period: &str) -> Result<Vec<u8>, Refusal> {
    let directory = cur_dir.join(manifest::metadata_dir(period)?);
    let no_manifest = |why: String| {
        refuse(
            Reason::NoManifest,
            format!("{}: {why}", directory.display()),
        )
    };
    let entries = std::fs::read_dir(&directory).map_err(|error| no_manifest(error.to_string()))?;
    let mut names = Vec::with_capacity(2);
    for entry in entries {
        let entry = entry.map_err(|error| no_manifest(error.to_string()))?;
        let name = entry.file_name();
        if !name
            .as_encoded_bytes()
            .ends_with(manifest::MANIFEST_SUFFIX.as_bytes())
        {
            continue;
        }
        if entry
            .file_type()
            .is_ok_and(|kind| !kind.is_file() && !kind.is_symlink())
        {
            continue;
        }
        names.push(name);
        if names.len() == 2 {
            names.sort_unstable();
            break;
        }
    }
    let name = manifest::select_candidates(names.into_iter(), period)?;
    let path = directory.join(name);
    let bad = |why: String| refuse(Reason::BadManifest, format!("{}: {why}", path.display()));
    let file = open_no_follow(&path).map_err(|error| bad(error.to_string()))?;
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

pub fn read_part<R: ChunkReader + 'static>(
    source: R,
    file_id: &str,
    period: &str,
    count: &mut usize,
) -> Result<Vec<OwnedRow>, Refusal> {
    let mut budget = ExportBudget {
        rows: *count,
        retained: 0,
    };
    let rows = read_budgeted_part(source, file_id, period, &mut budget)?;
    *count = budget.rows;
    Ok(rows)
}

fn read_budgeted_part<R: ChunkReader + 'static>(
    source: R,
    file_id: &str,
    period: &str,
    budget: &mut ExportBudget,
) -> Result<Vec<OwnedRow>, Refusal> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_part_rows(source, file_id, period, budget)
    }))
    .unwrap_or_else(|_| {
        Err(refuse(
            Reason::UnreadablePart,
            format!("{file_id}: the Parquet reader rejected the file"),
        ))
    })
}

fn read_part_rows<R: ChunkReader + 'static>(
    source: R,
    file_id: &str,
    period: &str,
    budget: &mut ExportBudget,
) -> Result<Vec<OwnedRow>, Refusal> {
    let unreadable = |why: String| refuse(Reason::UnreadablePart, format!("{file_id}: {why}"));
    let reader =
        SerializedFileReader::new(source).map_err(|error| unreadable(error.to_string()))?;

    for group in reader.metadata().row_groups() {
        let bytes = u64::try_from(group.total_byte_size())
            .map_err(|_| unreadable("a row group reports a negative byte size".to_owned()))?;
        if bytes > MAX_PART_ROW_GROUP_BYTES {
            return Err(unreadable(format!(
                "a row group holds {bytes} bytes, above the {MAX_PART_ROW_GROUP_BYTES} byte bound"
            )));
        }
    }
    let projection = plan_projection(reader.metadata().file_metadata().schema_descr())
        .map_err(|refusal| refuse(refusal.reason, format!("{file_id}: {}", refusal.detail)))?;
    let rows = reader
        .get_row_iter(Some(projection.schema.clone()))
        .map_err(|error| unreadable(error.to_string()))?;
    let mut owned = Vec::new();
    for row in rows {
        let row = row.map_err(|error| unreadable(error.to_string()))?;
        let number = budget
            .rows
            .checked_add(1)
            .filter(|number| *number <= MAX_BILL_LINES)
            .ok_or_else(|| {
                refuse(
                    Reason::TooManyRows,
                    format!(
                        "{file_id} holds row {} of the export; at most {MAX_BILL_LINES} are read, and the command refuses rather than truncate",
                        budget.rows.saturating_add(1)
                    ),
                )
            })?;
        let projected = project_row(&row, &projection, period, number, file_id)?;
        budget.retained = budget.retained.saturating_add(owned_row_bytes(&projected));
        if budget.retained > MAX_RETAINED_BYTES {
            return Err(unreadable(format!(
                "the export's projected rows retain {} bytes, above the {MAX_RETAINED_BYTES} byte bound",
                budget.retained
            )));
        }
        owned.push(projected);
        budget.rows = number;
    }
    Ok(owned)
}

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
