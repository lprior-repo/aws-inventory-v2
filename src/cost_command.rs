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
use projection::{OwnedRow, plan_projection, project_columns};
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
        Format::Csv => report::render_csv(&report)
            .map_err(|_| refuse(Reason::Overflow, "cost CSV field exceeds output budget"))?,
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
        let verdicts = stored.map(|inner_stored| {
            report::verdicts(
                &report::candidate_keys(&ledger.reconciliation),
                inner_stored,
            )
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
    let root = ExportRoot::open(cur_dir).map_err(|e| refuse(Reason::NoManifest, e.to_string()))?;
    let bytes = read_manifest(&root, cur_dir, period)?;
    let plan = manifest::plan_manifest(&bytes, period)?;
    let mut assembly = budget::ExportAssembly::from_plan(&plan);
    for file_id in plan.parts {
        let file = root.file(Path::new(&file_id)).map_err(|error| {
            budget::part_open_refusal(&file_id, error.kind(), &error.to_string())
        })?;
        let rows = read_part(file, &file_id, period, assembly.budget_mut())?;
        assembly.push_part(file_id, rows);
    }
    Ok(assembly.finish())
}

fn read_manifest(root: &ExportRoot, cur_dir: &Path, period: &str) -> Result<Vec<u8>, Refusal> {
    let directory = cur_dir.join(manifest::metadata_dir(period));
    let no_manifest = |why: String| {
        refuse(
            Reason::NoManifest,
            format!("{}: {why}", directory.display()),
        )
    };
    let relative = manifest::metadata_dir(period);
    let metadata = root
        .directory(Path::new(&relative))
        .map_err(|e| no_manifest(e.to_string()))?;
    let mut names = metadata
        .manifests()
        .map_err(|e| no_manifest(e.to_string()))?;
    names.sort();
    let name = manifest::select_candidates(names.into_iter(), period)?;
    let path = directory.join(&name);
    let bad = |why: String| refuse(Reason::BadManifest, format!("{}: {why}", path.display()));
    let file = metadata
        .file(Path::new(&name))
        .map_err(|error| bad(error.to_string()))?;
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
    budget: &mut budget::ExportBudget,
) -> Result<Vec<OwnedRow>, Refusal> {
    let mut staged = *budget;
    let rows = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_part_rows(source, file_id, period, &mut staged)
    })) {
        Ok(rows) => rows?,
        Err(_) => return Err(budget::unreadable_part_panic(file_id)),
    };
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
    let mut remaining = budget.remaining();
    for group in reader.metadata().row_groups() {
        let count = usize::try_from(group.num_rows())
            .map_err(|_| unreadable(format!("invalid row group count: {}", group.num_rows())))?;
        remaining = remaining.checked_sub(count).ok_or_else(|| {
            refuse(
                Reason::TooManyRows,
                format!(
                    "{file_id}: row groups exceed the export limit of {} rows",
                    budget.max_rows()
                ),
            )
        })?;
        let bytes = u64::try_from(group.total_byte_size())
            .map_err(|_| unreadable("a row group reports a negative byte size".to_owned()))?;
        if bytes > budget::MAX_PART_ROW_GROUP_BYTES {
            return Err(unreadable(format!(
                "a row group holds {bytes} bytes, above the {} byte bound",
                budget::MAX_PART_ROW_GROUP_BYTES
            )));
        }
    }
    let projection = plan_projection(reader.metadata().file_metadata().schema_descr())
        .map_err(|refusal| budget::scope_part_refusal(file_id, refusal))?;
    let rows = reader
        .get_row_iter(Some(projection.schema))
        .map_err(|error| unreadable(error.to_string()))?;
    let mut owned = Vec::new();
    for row in rows {
        let owned_row = row.map_err(|error| unreadable(error.to_string()))?;
        let number = budget.admit_row(file_id)?;
        let projected = project_columns(&owned_row, &projection.columns, period, number, file_id)?;
        budget.retain_row(file_id, &projected)?;
        owned.push(projected);
    }
    Ok(owned)
}

async fn read_stored_keys(
    database_env: &str,
    keys: &[CandidateKey],
) -> Result<BTreeSet<CandidateKey>, Refusal> {
    let unavailable = |_| refuse(Reason::DbUnavailable, "PostgreSQL operation failed");
    let url = std::env::var(database_env).map_err(|_| {
        refuse(
            Reason::DbUnavailable,
            format!("set {database_env} to a PostgreSQL reader URL"),
        )
    })?;
    let database = inventory_read::pg::Database::open_topology(&url, Duration::from_secs(30))
        .await
        .map_err(unavailable)?;
    let result = async {
        let mut snapshot = database.snapshot().await.map_err(unavailable)?;
        let mut stored = BTreeSet::new();
        for ids in budget::key_lookup_batches(keys, inventory_read::model::MAX_PAGE_LIMIT) {
            let found = snapshot
                .stored_resource_ids(&ids)
                .await
                .map_err(unavailable)?;
            stored.extend(found);
        }
        snapshot.finish().await.map_err(unavailable)?;
        Ok(stored)
    }
    .await;
    database.close().await;
    result
}

struct ExportRoot {
    #[cfg(unix)]
    fd: std::os::fd::OwnedFd,
    #[cfg(not(unix))]
    path: std::path::PathBuf,
    #[cfg(windows)]
    handles: Vec<std::sync::Arc<std::fs::File>>,
}

impl ExportRoot {
    fn open(path: &Path) -> std::io::Result<Self> {
        #[cfg(unix)]
        {
            use rustix::fs::{Mode, OFlags};
            Ok(Self {
                fd: rustix::fs::open(
                    path,
                    OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
                    Mode::empty(),
                )?,
            })
        }
        #[cfg(not(unix))]
        {
            reject_link(path)?;
            Ok(Self {
                #[cfg(windows)]
                handles: vec![std::sync::Arc::new(open_windows(path, true)?)],
                path: path.canonicalize()?,
            })
        }
    }

    fn directory(&self, path: &Path) -> std::io::Result<Self> {
        #[cfg(unix)]
        let mut dir = Self {
            fd: self.fd.try_clone()?,
        };
        #[cfg(not(unix))]
        let mut dir = Self {
            path: self.path.clone(),
            #[cfg(windows)]
            handles: self.handles.clone(),
        };
        for component in path.components() {
            let std::path::Component::Normal(name) = component else {
                return Err(std::io::ErrorKind::InvalidInput.into());
            };
            #[cfg(unix)]
            {
                use rustix::fs::{Mode, OFlags, openat};
                dir.fd = openat(
                    &dir.fd,
                    name,
                    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
                    Mode::empty(),
                )?;
            }
            #[cfg(not(unix))]
            {
                dir.path.push(name);
                reject_link(&dir.path)?;
                #[cfg(windows)]
                dir.handles
                    .push(std::sync::Arc::new(open_windows(&dir.path, true)?));
            }
        }
        Ok(dir)
    }

    fn manifests(&self) -> std::io::Result<Vec<std::ffi::OsString>> {
        let mut names = Vec::new();
        #[cfg(unix)]
        let entries = rustix::fs::Dir::read_from(&self.fd)?.map(|item| {
            use std::os::unix::ffi::OsStrExt;
            let entry = item?;
            let name = std::ffi::OsStr::from_bytes(entry.file_name().to_bytes());
            Ok::<_, std::io::Error>((
                name.to_owned(),
                entry.file_type() == rustix::fs::FileType::Directory,
            ))
        });
        #[cfg(not(unix))]
        let entries = std::fs::read_dir(&self.path)?.map(|item| {
            let entry = item?;
            Ok::<_, std::io::Error>((entry.file_name(), entry.file_type()?.is_dir()))
        });
        for entry in entries {
            let (name, is_dir) = entry?;
            if is_dir || !manifest::is_manifest_name(&name) {
                continue;
            }
            names.push(name);
            if names.len() == 2 {
                break;
            }
        }
        Ok(names)
    }

    fn file(&self, path: &Path) -> std::io::Result<std::fs::File> {
        let dir = self.directory(path.parent().ok_or(std::io::ErrorKind::InvalidInput)?)?;
        let name = path.file_name().ok_or(std::io::ErrorKind::InvalidInput)?;
        #[cfg(unix)]
        let file = {
            use rustix::fs::{Mode, OFlags, openat};
            std::fs::File::from(openat(
                &dir.fd,
                name,
                OFlags::RDONLY
                    | OFlags::NOFOLLOW
                    | OFlags::CLOEXEC
                    | OFlags::NONBLOCK
                    | OFlags::NOCTTY,
                Mode::empty(),
            )?)
        };
        #[cfg(not(unix))]
        let file = {
            let target = dir.path.join(name);
            reject_link(&target)?;
            #[cfg(windows)]
            let file = open_windows(&target, false)?;
            #[cfg(not(windows))]
            let file = std::fs::File::open(target)?;
            file
        };
        if !file.metadata()?.is_file() {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        Ok(file)
    }
}

#[cfg(windows)]
fn open_windows(path: &Path, directory: bool) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let mut options = std::fs::File::options();
    options.read(true).share_mode(1);
    if directory {
        options
            .access_mode(0x80)
            .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS);
    } else {
        options.custom_flags(OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    if meta.file_attributes() & 0x400 != 0 || meta.is_dir() != directory {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    Ok(file)
}

#[cfg(not(unix))]
fn reject_link(path: &Path) -> std::io::Result<()> {
    let metadata = std::fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
    }
    if metadata.is_symlink() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    Ok(())
}

#[cfg(all(test, unix))]
#[test]
fn confined_exports_reject_redirected_directories_and_files() -> std::io::Result<()> {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir()?;
    let outside = tempfile::tempdir()?;
    std::fs::write(outside.path().join("part"), b"data")?;
    symlink(outside.path(), root.path().join("data"))?;
    symlink(outside.path().join("part"), root.path().join("part"))?;
    let export = ExportRoot::open(root.path())?;
    assert!(export.file(Path::new("data/part")).is_err());
    assert!(export.file(Path::new("part")).is_err());
    assert!(export.directory(Path::new("..")).is_err());
    Ok(())
}
