//! `aws-inventory cost`: one AWS Data Exports CUR 2.0 partition on local disk
//! to a per-currency cost report, with no AWS calls.
//!
//! This file is the thin shell (file system and PostgreSQL); every decision
//! lives in the pure modules below. The behaviour is specified by
//! specs/tla/cost_command/CostCommand.tla.

pub mod budget;
pub mod convert;
pub mod fold;
pub mod manifest;
pub mod projection;
pub mod refusal;
pub mod report;

pub use budget::{Export, Part};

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

pub fn lookup_keys(export: &Export) -> Result<Vec<CandidateKey>, Refusal> {
    budget::with_ledger(export, |ledger| {
        Ok(report::distinct_keys(&report::candidate_keys(
            &ledger.reconciliation,
        )))
    })
}

pub fn cost_report(
    export: &Export,
    period: &str,
    stored: Option<&BTreeSet<CandidateKey>>,
) -> Result<report::Report, Refusal> {
    budget::with_ledger(export, |ledger| {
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

pub fn read_export(cur_dir: &Path, period: &str) -> Result<Export, Refusal> {
    let bytes = read_manifest(cur_dir, period)?;
    let plan = manifest::plan_manifest(&bytes, period)?;
    let mut assembly = budget::ExportAssembly::from_plan(&plan);
    for file_id in plan.parts {
        let path = cur_dir.join(&file_id);
        let file = std::fs::File::open(&path).map_err(|error| {
            budget::part_open_refusal(&file_id, error.kind(), &error.to_string())
        })?;
        let rows = read_part_with_budget(file, &file_id, period, assembly.budget_mut())?;
        assembly.push_part(file_id, rows);
    }
    Ok(assembly.finish())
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
    let mut observed = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| no_manifest(error.to_string()))?;
        let is_file = std::fs::metadata(entry.path())
            .ok()
            .map(|metadata| metadata.is_file());
        let name = entry.file_name().into_string().ok();
        observed.push(manifest::DirectoryEntry { name, is_file });
    }
    let names = manifest::filter_manifest_candidates(&observed);
    let name = manifest::select_manifest(&names, period)?;
    let path = directory.join(name);
    let bad = |why: String| refuse(Reason::BadManifest, format!("{}: {why}", path.display()));
    let file = std::fs::File::open(&path).map_err(|error| bad(error.to_string()))?;
    let mut bytes = Vec::new();
    file.take(manifest::manifest_read_limit())
        .read_to_end(&mut bytes)
        .map_err(|error| bad(error.to_string()))?;
    manifest::validate_manifest_size(bytes.len(), &path.display().to_string())?;
    Ok(bytes)
}

pub fn read_part<R: ChunkReader + 'static>(
    source: R,
    file_id: &str,
    period: &str,
    count: &mut usize,
) -> Result<Vec<OwnedRow>, Refusal> {
    let mut budget = budget::ExportBudget::from_count(*count);
    let rows = read_part_with_budget(source, file_id, period, &mut budget)?;
    *count = budget.rows_read();
    Ok(rows)
}

fn read_part_with_budget<R: ChunkReader + 'static>(
    source: R,
    file_id: &str,
    period: &str,
    budget: &mut budget::ExportBudget,
) -> Result<Vec<OwnedRow>, Refusal> {
    let mut staged = *budget;
    let rows = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_part_rows(source, file_id, period, &mut staged)
    }))
    .unwrap_or_else(|_| Err(budget::unreadable_part_panic(file_id)))?;
    *budget = staged;
    Ok(rows)
}

fn read_part_rows<R: ChunkReader + 'static>(
    source: R,
    file_id: &str,
    period: &str,
    budget: &mut budget::ExportBudget,
) -> Result<Vec<OwnedRow>, Refusal> {
    let unreadable = |why: String| refuse(Reason::UnreadablePart, format!("{file_id}: {why}"));
    let reader =
        SerializedFileReader::new(source).map_err(|error| unreadable(error.to_string()))?;
    let projection = plan_projection(reader.metadata().file_metadata().schema_descr())
        .map_err(|refusal| budget::scope_part_refusal(file_id, refusal))?;
    let rows = reader
        .get_row_iter(Some(projection.schema.clone()))
        .map_err(|error| unreadable(error.to_string()))?;
    let mut owned = Vec::new();
    for row in rows {
        let row = row.map_err(|error| unreadable(error.to_string()))?;
        let number = budget.admit_row(file_id)?;
        owned.push(project_row(&row, &projection, period, number, file_id)?);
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
        for ids in budget::key_lookup_batches(keys, inventory_read::model::MAX_PAGE_LIMIT) {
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
