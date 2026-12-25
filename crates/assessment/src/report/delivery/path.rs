use super::bounds::{
    BoundsError, OutputLimits, PreparedReport, plan_delivery, prepare_view_summary,
};
pub mod decision;
use super::path::decision::{PathDecision, classify_path_facts};
use crate::evidence::view::AssessmentView;
use std::fs::{self, File};
use std::io;
#[cfg(target_os = "linux")]
use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "linux", windows))]
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::{file_identity, publish_handle_relative};

#[cfg(target_os = "linux")]
const DIRECTORY_FLAGS: rustix::fs::OFlags = rustix::fs::OFlags::RDONLY
    .union(rustix::fs::OFlags::DIRECTORY)
    .union(rustix::fs::OFlags::NOFOLLOW)
    .union(rustix::fs::OFlags::CLOEXEC);
#[cfg(any(target_os = "linux", windows))]
static NEXT_TEMPORARY_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, thiserror::Error)]
pub enum PathError {
    #[error("report output path must be relative")]
    AbsolutePath,
    #[error("report output path contains parent traversal")]
    ParentTraversal,
    #[error("report output path contains an invalid component")]
    InvalidComponent,
    #[error("report filename has an empty stem")]
    EmptyStem,
    #[error("report output extension is not allowed")]
    DisallowedExtension,
    #[error("report output path traverses a symbolic link")]
    SymlinkComponent,
    #[error("report output path contains a non-directory parent")]
    NonDirectoryParent,
    #[error("report output path refers to a non-file entry")]
    NonFileTarget,
    #[error("report destination is not a directory")]
    DestinationNotDirectory,
    #[error("approved report parent directory no longer matches its resolved path")]
    ApprovedParentChanged,
    #[error("handle-relative report publication is unsupported on this platform")]
    UnsupportedPlatform,
    #[error("could not inspect report output path")]
    Io(#[from] io::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum DeliveryError {
    #[error(transparent)]
    Path(#[from] PathError),
    #[error(transparent)]
    Bounds(#[from] BoundsError),
    #[error("a single-file destination requires exactly one bounded report file")]
    ExpectedSingleFile,
    #[error("bounded report plan does not match its encoded output")]
    PlanMismatch,
    #[error("could not write or publish report output")]
    Io(#[source] io::Error),
    #[error("report was published but its destination directory could not be synchronized")]
    PublicationIndeterminate(#[source] io::Error),
    #[error("report output already exists and is never replaced")]
    TargetExists,
}

/// Whether publication may replace an existing output entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clobber {
    /// Plain `renameat`: an existing regular file is replaced.
    Replace,
    /// `renameat2(RENAME_NOREPLACE)`: an existing entry of any type is
    /// `TargetExists`, also when another process creates it meanwhile.
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    device: u64,
    inode: u64,
}

impl FileIdentity {
    pub fn device(&self) -> u64 {
        self.device
    }

    pub fn inode(&self) -> u64 {
        self.inode
    }
}

#[derive(Debug)]
pub struct PublishedReport {
    file_name: String,
    // Held to pin `parent_path`.
    #[cfg_attr(windows, expect(dead_code))]
    parent: File,
    #[cfg(windows)]
    parent_path: PathBuf,
    parent_identity: FileIdentity,
    file_identity: FileIdentity,
    byte_len: usize,
}

impl PublishedReport {
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn open_file(&self) -> Result<File, DeliveryError> {
        #[cfg(not(windows))]
        let parent = &self.parent;
        #[cfg(windows)]
        let parent = &self.parent_path;
        open_published_file(parent, &self.file_name, self.file_identity)
    }

    pub fn parent_identity(&self) -> FileIdentity {
        self.parent_identity
    }

    pub fn file_identity(&self) -> FileIdentity {
        self.file_identity
    }

    pub fn byte_len(&self) -> usize {
        self.byte_len
    }
}

#[derive(Debug)]
pub struct ApprovedOutputPath {
    parent_path: PathBuf,
    parent: File,
    file_name: String,
}

impl ApprovedOutputPath {
    pub fn publish(
        self,
        report: PreparedReport,
        limits: OutputLimits,
    ) -> Result<PublishedReport, DeliveryError> {
        publish_approved_report(self, report, limits)
    }
}

fn parse_requested_path(requested: &str) -> Result<(), PathError> {
    match classify_path(requested) {
        PathDecision::Accepted => Ok(()),
        PathDecision::AbsolutePath => Err(PathError::AbsolutePath),
        PathDecision::ParentTraversal => Err(PathError::ParentTraversal),
        PathDecision::InvalidComponent => Err(PathError::InvalidComponent),
        PathDecision::EmptyStem => Err(PathError::EmptyStem),
        PathDecision::DisallowedExtension => Err(PathError::DisallowedExtension),
    }
}

fn classify_path(requested: &str) -> PathDecision {
    let absolute = is_absolute_path(requested);
    let parent_traversal = requested
        .split(['/', '\\'])
        .any(|component| component == "..");
    let components_valid =
        !requested.is_empty() && requested.split('/').all(is_platform_safe_component);
    let filename = requested
        .rsplit(['/', '\\'])
        .next()
        .map_or("", |filename| filename);
    let (extension_allowed, stem_nonempty) = filename
        .rsplit_once('.')
        .map_or((false, false), |(stem, extension)| {
            (is_allowed_extension(extension), !stem.is_empty())
        });
    classify_path_facts(
        absolute,
        parent_traversal,
        components_valid,
        extension_allowed,
        stem_nonempty,
    )
}

fn is_absolute_path(requested: &str) -> bool {
    requested.starts_with('/')
        || requested.starts_with('\\')
        || (requested
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
            && requested
                .as_bytes()
                .get(1)
                .is_some_and(|byte| *byte == b':'))
}

fn is_platform_safe_component(component: &str) -> bool {
    if component.is_empty()
        || component == "."
        || component.ends_with('.')
        || component.ends_with(' ')
        || component.chars().any(|character| {
            character.is_control()
                || matches!(character, ':' | '<' | '>' | '"' | '|' | '?' | '*' | '\\')
        })
    {
        return false;
    }
    let device = component.split('.').next().map_or("", |device| device);
    !["CON", "PRN", "AUX", "NUL"]
        .iter()
        .any(|reserved| device.eq_ignore_ascii_case(reserved))
        && !has_reserved_numeric_suffix(device, "COM")
        && !has_reserved_numeric_suffix(device, "LPT")
}

fn has_reserved_numeric_suffix(device: &str, prefix: &str) -> bool {
    device
        .get(..prefix.len())
        .is_some_and(|value| value.eq_ignore_ascii_case(prefix))
        && device
            .get(prefix.len()..)
            .is_some_and(is_ascii_device_digit)
}

fn is_ascii_device_digit(suffix: &str) -> bool {
    matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
}

fn is_allowed_extension(extension: &str) -> bool {
    ["csv", "html", "json", "parquet", "pdf"]
        .iter()
        .any(|allowed| extension.eq_ignore_ascii_case(allowed))
}

#[cfg(target_os = "linux")]
fn open_approved_root(root_path: &Path) -> Result<File, PathError> {
    use rustix::fs::{open, openat};

    let mut directory = File::from(
        open("/", DIRECTORY_FLAGS, rustix::fs::Mode::empty())
            .map_err(|error| PathError::Io(error.into()))?,
    );
    for component in root_path.components() {
        if let std::path::Component::Normal(name) = component {
            directory = File::from(
                openat(&directory, name, DIRECTORY_FLAGS, rustix::fs::Mode::empty())
                    .map_err(|error| PathError::Io(error.into()))?,
            );
        }
    }
    Ok(directory)
}

#[cfg(target_os = "linux")]
fn open_requested_parent(root: &File, requested: &str) -> Result<(File, String), PathError> {
    use rustix::fs::openat;

    let mut parent = File::from(
        openat(root, ".", DIRECTORY_FLAGS, rustix::fs::Mode::empty())
            .map_err(|error| PathError::Io(error.into()))?,
    );
    let mut components = requested.split(['/', '\\']).peekable();
    while let Some(component) = components.next() {
        if components.peek().is_some() {
            inspect_parent_component(&parent, component)?;
            parent = File::from(
                openat(
                    &parent,
                    component,
                    DIRECTORY_FLAGS,
                    rustix::fs::Mode::empty(),
                )
                .map_err(|error| PathError::Io(error.into()))?,
            );
        } else {
            inspect_target(&parent, component)?;
            return Ok((parent, component.to_owned()));
        }
    }
    Err(PathError::InvalidComponent)
}

#[cfg(target_os = "linux")]
fn inspect_parent_component(parent: &File, component: &str) -> Result<(), PathError> {
    use rustix::fs::{AtFlags, FileType, statat};

    match statat(parent, component, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if FileType::from_raw_mode(stat.st_mode) == FileType::Symlink => {
            Err(PathError::SymlinkComponent)
        }
        Ok(stat) if FileType::from_raw_mode(stat.st_mode) != FileType::Directory => {
            Err(PathError::NonDirectoryParent)
        }
        Ok(_) => Ok(()),
        Err(error) => Err(PathError::Io(error.into())),
    }
}

#[cfg(target_os = "linux")]
fn inspect_target(parent: &File, file_name: &str) -> Result<(), PathError> {
    use rustix::fs::{AtFlags, FileType, statat};

    match statat(parent, file_name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if FileType::from_raw_mode(stat.st_mode) == FileType::Symlink => {
            Err(PathError::SymlinkComponent)
        }
        Ok(stat) if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile => {
            Err(PathError::NonFileTarget)
        }
        Ok(_) => Ok(()),
        Err(rustix::io::Errno::NOENT) => Ok(()),
        Err(error) => Err(PathError::Io(error.into())),
    }
}

pub fn resolve_output_path(
    destination: impl AsRef<Path>,
    requested: &str,
) -> Result<ApprovedOutputPath, PathError> {
    parse_requested_path(requested)?;
    let root_path = fs::canonicalize(destination)?;
    if !fs::metadata(&root_path)?.is_dir() {
        return Err(PathError::DestinationNotDirectory);
    }
    #[cfg(target_os = "linux")]
    {
        let root = open_approved_root(&root_path)?;
        let (parent, file_name) = open_requested_parent(&root, requested)?;
        let parent_path = requested
            .rsplit_once(['/', '\\'])
            .map_or_else(|| root_path.clone(), |(parent, _)| root_path.join(parent));
        Ok(ApprovedOutputPath {
            parent_path,
            parent,
            file_name,
        })
    }
    #[cfg(windows)]
    {
        let (parent, parent_path, file_name) =
            windows::open_requested_parent(&root_path, requested)?;
        Ok(ApprovedOutputPath {
            parent_path,
            parent,
            file_name,
        })
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = root_path;
        Err(PathError::UnsupportedPlatform)
    }
}

fn validate_report(report: &PreparedReport, limits: OutputLimits) -> Result<&[u8], DeliveryError> {
    if report.plan().file_count() != 1 {
        return Err(DeliveryError::ExpectedSingleFile);
    }
    let bytes = report.file(0).ok_or(DeliveryError::ExpectedSingleFile)?;
    let approved_plan = plan_delivery(&[bytes], limits)?;
    if approved_plan != report.plan() {
        return Err(DeliveryError::PlanMismatch);
    }
    Ok(bytes)
}

pub fn publish_report(
    destination: impl AsRef<Path>,
    requested: &str,
    report: PreparedReport,
    limits: OutputLimits,
) -> Result<PublishedReport, DeliveryError> {
    let bytes = validate_report(&report, limits)?;
    let approved = resolve_output_path(destination, requested)?;
    publish_approved_bytes(approved, bytes, Clobber::Replace)
}

/// `publish_report` that never replaces: an existing `requested` entry, or
/// one created by another process before the rename, is `TargetExists`, and
/// the staged file is removed.
pub fn publish_report_new(
    destination: impl AsRef<Path>,
    requested: &str,
    report: PreparedReport,
    limits: OutputLimits,
) -> Result<PublishedReport, DeliveryError> {
    let bytes = validate_report(&report, limits)?;
    let approved = resolve_output_path(destination, requested)?;
    publish_approved_bytes(approved, bytes, Clobber::Never)
}

fn publish_approved_report(
    approved: ApprovedOutputPath,
    report: PreparedReport,
    limits: OutputLimits,
) -> Result<PublishedReport, DeliveryError> {
    let bytes = validate_report(&report, limits)?;
    publish_approved_bytes(approved, bytes, Clobber::Replace)
}

fn publish_approved_bytes(
    approved: ApprovedOutputPath,
    bytes: &[u8],
    clobber: Clobber,
) -> Result<PublishedReport, DeliveryError> {
    let published_identity = publish_handle_relative(
        &approved.parent_path,
        &approved.parent,
        &approved.file_name,
        bytes,
        clobber,
    )?;
    let parent_identity = file_identity(&approved.parent).map_err(|_| {
        DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report parent identity could not be confirmed",
        ))
    })?;
    Ok(PublishedReport {
        file_name: approved.file_name,
        parent: approved.parent,
        #[cfg(windows)]
        parent_path: approved.parent_path,
        parent_identity,
        file_identity: published_identity,
        byte_len: bytes.len(),
    })
}

#[cfg(target_os = "linux")]
fn publish_handle_relative(
    parent_path: &Path,
    parent: &File,
    target: &str,
    bytes: &[u8],
    clobber: Clobber,
) -> Result<FileIdentity, DeliveryError> {
    ensure_approved_parent_current(parent_path, parent)?;
    let staged = create_staged_file(parent, bytes)?;
    let publication = publish_staged_file(
        parent_path,
        parent,
        &staged.name,
        target,
        staged.identity,
        clobber,
    );
    match publication {
        Ok(()) => Ok(staged.identity),
        Err(publication_error) => {
            match rustix::fs::unlinkat(parent, staged.name.as_str(), rustix::fs::AtFlags::empty()) {
                Ok(()) | Err(rustix::io::Errno::NOENT) => Err(publication_error),
                Err(cleanup_error) => Err(DeliveryError::Io(io::Error::other(format!(
                    "{publication_error}; report staging cleanup failed: {cleanup_error}"
                )))),
            }
        }
    }
}

#[cfg(target_os = "linux")]
struct StagedFile {
    name: String,
    identity: FileIdentity,
}

#[cfg(target_os = "linux")]
fn create_staged_file(parent: &File, bytes: &[u8]) -> Result<StagedFile, DeliveryError> {
    use rustix::fs::{Mode, OFlags, openat, unlinkat};

    let staged_name = staging_name("tmp")?;
    let flags = OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::WRONLY | OFlags::CLOEXEC;
    let mut staged = match openat(parent, staged_name.as_str(), flags, Mode::RUSR | Mode::WUSR) {
        Ok(file) => File::from(file),
        Err(error) => return Err(DeliveryError::Io(error.into())),
    };
    let result = staged
        .write_all(bytes)
        .and_then(|()| staged.flush())
        .and_then(|()| staged.sync_all());
    if let Err(error) = result {
        return match unlinkat(parent, staged_name.as_str(), rustix::fs::AtFlags::empty()) {
            Ok(()) => Err(DeliveryError::Io(error)),
            Err(cleanup) => Err(DeliveryError::Io(io::Error::other(format!(
                "{error}; report staging cleanup failed: {cleanup}"
            )))),
        };
    }
    let identity = match file_identity(&staged) {
        Ok(identity) => identity,
        Err(error) => {
            let cleanup = unlinkat(parent, staged_name.as_str(), rustix::fs::AtFlags::empty());
            return match cleanup {
                Ok(()) => Err(error),
                Err(cleanup_error) => Err(DeliveryError::Io(io::Error::other(format!(
                    "{error}; report staging cleanup failed: {cleanup_error}"
                )))),
            };
        }
    };
    Ok(StagedFile {
        name: staged_name,
        identity,
    })
}

#[cfg(any(target_os = "linux", windows))]
fn staging_name(suffix: &str) -> Result<String, DeliveryError> {
    let nonce = NEXT_TEMPORARY_ID
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .map_err(|_| DeliveryError::Io(io::Error::other("report staging identity exhausted")))?;
    Ok(format!(
        ".inventory-report-{}-{nonce}.{suffix}",
        std::process::id()
    ))
}

#[cfg(target_os = "linux")]
fn publish_staged_file(
    parent_path: &Path,
    parent: &File,
    staged: &str,
    target: &str,
    staged_identity: FileIdentity,
    clobber: Clobber,
) -> Result<(), DeliveryError> {
    match rustix::fs::statat(parent, target, rustix::fs::AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) if clobber == Clobber::Never => return Err(DeliveryError::TargetExists),
        Ok(stat)
            if rustix::fs::FileType::from_raw_mode(stat.st_mode)
                != rustix::fs::FileType::RegularFile =>
        {
            return Err(DeliveryError::Path(PathError::NonFileTarget));
        }
        Err(rustix::io::Errno::NOENT) => {}
        Ok(_) => {}
        Err(error) => return Err(DeliveryError::Io(error.into())),
    }
    ensure_approved_parent_current(parent_path, parent)?;
    rename_entry(parent, staged, target, clobber)?;
    finish_publication(
        parent_path,
        parent,
        target,
        staged_identity,
        rustix::fs::FileType::RegularFile,
    )
}

/// After the rename: the parent is still the approved one, is fsynced, and
/// `target` is the staged entry. Any failure is `PublicationIndeterminate`.
#[cfg(target_os = "linux")]
fn finish_publication(
    parent_path: &Path,
    parent: &File,
    target: &str,
    staged_identity: FileIdentity,
    file_type: rustix::fs::FileType,
) -> Result<(), DeliveryError> {
    ensure_approved_parent_current(parent_path, parent).map_err(|_| {
        DeliveryError::PublicationIndeterminate(io::Error::other(
            "approved report parent path changed after publication",
        ))
    })?;
    parent
        .sync_all()
        .map_err(DeliveryError::PublicationIndeterminate)?;
    ensure_approved_parent_current(parent_path, parent).map_err(|_| {
        DeliveryError::PublicationIndeterminate(io::Error::other(
            "approved report parent path changed after publication",
        ))
    })?;
    if target_identity(parent, target, file_type).map_err(|_| {
        DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report target could not be confirmed",
        ))
    })? != staged_identity
    {
        return Err(DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report target no longer has the staged file identity",
        )));
    }
    Ok(())
}

/// The one rename of a publication; with `Never`, `EEXIST` is `TargetExists`.
#[cfg(target_os = "linux")]
fn rename_entry(
    parent: &File,
    staged: &str,
    target: &str,
    clobber: Clobber,
) -> Result<(), DeliveryError> {
    use rustix::fs::{RenameFlags, renameat, renameat_with};

    let renamed = match clobber {
        Clobber::Replace => renameat(parent, staged, parent, target),
        Clobber::Never => renameat_with(parent, staged, parent, target, RenameFlags::NOREPLACE),
    };
    match renamed {
        Ok(()) => Ok(()),
        Err(rustix::io::Errno::EXIST) if clobber == Clobber::Never => {
            Err(DeliveryError::TargetExists)
        }
        Err(error) => Err(DeliveryError::Io(error.into())),
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn file_identity(_: &File) -> Result<FileIdentity, DeliveryError> {
    Err(DeliveryError::Path(PathError::UnsupportedPlatform))
}

#[cfg(target_os = "linux")]
fn file_identity(file: &File) -> Result<FileIdentity, DeliveryError> {
    use std::os::unix::fs::MetadataExt;

    let metadata = file.metadata().map_err(DeliveryError::Io)?;
    Ok(FileIdentity {
        device: metadata.dev(),
        inode: metadata.ino(),
    })
}

#[cfg(target_os = "linux")]
fn open_published_file(
    parent: &File,
    target: &str,
    expected: FileIdentity,
) -> Result<File, DeliveryError> {
    let file = File::from(
        rustix::fs::openat(
            parent,
            target,
            rustix::fs::OFlags::RDONLY
                .union(rustix::fs::OFlags::NONBLOCK)
                .union(rustix::fs::OFlags::NOFOLLOW)
                .union(rustix::fs::OFlags::CLOEXEC),
            rustix::fs::Mode::empty(),
        )
        .map_err(|error| DeliveryError::PublicationIndeterminate(error.into()))?,
    );
    if file_identity(&file)? != expected {
        return Err(DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report was replaced before it could be opened",
        )));
    }
    Ok(file)
}

#[cfg(windows)]
use windows::open_published_file;

#[cfg(not(any(target_os = "linux", windows)))]
fn open_published_file(_: &File, _: &str, _: FileIdentity) -> Result<File, DeliveryError> {
    Err(DeliveryError::Path(PathError::UnsupportedPlatform))
}
#[cfg(target_os = "linux")]
fn target_identity(
    parent: &File,
    target: &str,
    file_type: rustix::fs::FileType,
) -> Result<FileIdentity, DeliveryError> {
    let metadata = rustix::fs::statat(parent, target, rustix::fs::AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|error| DeliveryError::PublicationIndeterminate(error.into()))?;
    if rustix::fs::FileType::from_raw_mode(metadata.st_mode) != file_type {
        return Err(DeliveryError::Path(PathError::NonFileTarget));
    }
    Ok(FileIdentity {
        device: metadata.st_dev,
        inode: metadata.st_ino,
    })
}

#[cfg(target_os = "linux")]
fn ensure_approved_parent_current(parent_path: &Path, expected: &File) -> Result<(), PathError> {
    use std::os::unix::fs::MetadataExt;

    let current = open_approved_root(parent_path).map_err(|_| PathError::ApprovedParentChanged)?;
    let current_metadata = current.metadata()?;
    let expected_metadata = expected.metadata()?;
    if current_metadata.dev() != expected_metadata.dev()
        || current_metadata.ino() != expected_metadata.ino()
    {
        return Err(PathError::ApprovedParentChanged);
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", windows)))]
fn publish_handle_relative(
    _: &Path,
    _: &File,
    _: &str,
    _: &[u8],
    _: Clobber,
) -> Result<FileIdentity, DeliveryError> {
    Err(DeliveryError::Path(PathError::UnsupportedPlatform))
}
/// A single new entry name under `destination`: the component rules of
/// `classify_path` without the extension rule (a bundle directory has none).
/// A caller checks `--output` with it before building the report.
pub fn entry_name_valid(name: &str) -> bool {
    !is_absolute_path(name)
        && !name.contains(['/', '\\'])
        && name != ".."
        && is_platform_safe_component(name)
}

/// The files of one multi-file `PreparedReport` as a new directory
/// `destination/dir_name`, file `i` named `names[i]`: a private staging
/// directory (0700) holding each file (`O_EXCL`, written, fsynced), fsynced
/// itself, then published with one `RENAME_NOREPLACE` rename and an fsync of
/// `destination`. The directory appears whole or not at all; an existing
/// entry is `TargetExists`; a failure before the rename removes the staging
/// directory. `byte_len` of the result is the bundle's total size.
pub fn publish_bundle_new(
    destination: impl AsRef<Path>,
    dir_name: &str,
    report: &PreparedReport,
    limits: OutputLimits,
    names: &[&str],
) -> Result<PublishedReport, DeliveryError> {
    if !entry_name_valid(dir_name) {
        return Err(PathError::InvalidComponent.into());
    }
    let mut files = Vec::new();
    files
        .try_reserve_exact(names.len())
        .map_err(|_| DeliveryError::Io(io::Error::other("bundle allocation failed")))?;
    for (index, name) in names.iter().enumerate() {
        parse_requested_path(name)?;
        if name.contains(['/', '\\']) || names.iter().take(index).any(|other| other == name) {
            return Err(PathError::InvalidComponent.into());
        }
        files.push(report.file(index).ok_or(DeliveryError::PlanMismatch)?);
    }
    if plan_delivery(&files, limits)? != report.plan() {
        return Err(DeliveryError::PlanMismatch);
    }
    let byte_len = files
        .iter()
        .map(|bytes| bytes.len())
        .fold(0usize, usize::saturating_add);
    let root_path = fs::canonicalize(destination).map_err(PathError::Io)?;
    if !fs::metadata(&root_path).map_err(PathError::Io)?.is_dir() {
        return Err(PathError::DestinationNotDirectory.into());
    }
    #[cfg(windows)]
    return windows::publish_bundle(&root_path, dir_name, names, &files, byte_len);
    #[cfg(not(windows))]
    publish_bundle_linux(&root_path, dir_name, names, &files, byte_len)
}

#[cfg(target_os = "linux")]
fn publish_bundle_linux(
    root_path: &Path,
    dir_name: &str,
    names: &[&str],
    files: &[&[u8]],
    byte_len: usize,
) -> Result<PublishedReport, DeliveryError> {
    let parent = open_approved_root(root_path)?;
    match rustix::fs::statat(&parent, dir_name, rustix::fs::AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => return Err(DeliveryError::TargetExists),
        Err(rustix::io::Errno::NOENT) => {}
        Err(error) => return Err(DeliveryError::Io(error.into())),
    }
    let staged = staging_name("dir")?;
    rustix::fs::mkdirat(&parent, staged.as_str(), rustix::fs::Mode::RWXU)
        .map_err(|error| DeliveryError::Io(error.into()))?;
    let published = stage_and_rename_bundle(root_path, &parent, &staged, dir_name, names, files);
    let identity = match published {
        Ok(identity) => identity,
        Err(error) => return Err(remove_staged_bundle(&parent, &staged, names, error)),
    };
    finish_publication(
        root_path,
        &parent,
        dir_name,
        identity,
        rustix::fs::FileType::Directory,
    )?;
    let parent_identity = file_identity(&parent).map_err(|_| {
        DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report parent identity could not be confirmed",
        ))
    })?;
    Ok(PublishedReport {
        file_name: dir_name.to_owned(),
        parent,
        parent_identity,
        file_identity: identity,
        byte_len,
    })
}

#[cfg(target_os = "linux")]
fn stage_and_rename_bundle(
    root_path: &Path,
    parent: &File,
    staged: &str,
    dir_name: &str,
    names: &[&str],
    files: &[&[u8]],
) -> Result<FileIdentity, DeliveryError> {
    use rustix::fs::{Mode, OFlags, openat};

    let directory = File::from(
        openat(parent, staged, DIRECTORY_FLAGS, Mode::empty())
            .map_err(|error| DeliveryError::Io(error.into()))?,
    );
    let flags = OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::WRONLY | OFlags::CLOEXEC;
    for (name, bytes) in names.iter().zip(files) {
        let mut file = File::from(
            openat(&directory, *name, flags, Mode::RUSR | Mode::WUSR)
                .map_err(|error| DeliveryError::Io(error.into()))?,
        );
        file.write_all(bytes)
            .and_then(|()| file.flush())
            .and_then(|()| file.sync_all())
            .map_err(DeliveryError::Io)?;
    }
    directory.sync_all().map_err(DeliveryError::Io)?;
    let identity = file_identity(&directory)?;
    ensure_approved_parent_current(root_path, parent)?;
    rename_entry(parent, staged, dir_name, Clobber::Never)?;
    Ok(identity)
}

/// Removes the staging directory and its files after a failure before the
/// rename; a cleanup failure is reported with the original error.
#[cfg(target_os = "linux")]
fn remove_staged_bundle(
    parent: &File,
    staged: &str,
    names: &[&str],
    error: DeliveryError,
) -> DeliveryError {
    use rustix::fs::{AtFlags, Mode, openat, unlinkat};

    let cleanup = openat(parent, staged, DIRECTORY_FLAGS, Mode::empty()).and_then(|directory| {
        for name in names {
            match unlinkat(&directory, *name, AtFlags::empty()) {
                Ok(()) | Err(rustix::io::Errno::NOENT) => {}
                Err(error) => return Err(error),
            }
        }
        unlinkat(parent, staged, AtFlags::REMOVEDIR)
    });
    match cleanup {
        Ok(()) | Err(rustix::io::Errno::NOENT) => error,
        Err(cleanup_error) => DeliveryError::Io(io::Error::other(format!(
            "{error}; report staging cleanup failed: {cleanup_error}"
        ))),
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn publish_bundle_linux(
    _: &Path,
    _: &str,
    _: &[&str],
    _: &[&[u8]],
    _: usize,
) -> Result<PublishedReport, DeliveryError> {
    Err(DeliveryError::Path(PathError::UnsupportedPlatform))
}

pub fn write_view_summary(
    destination: impl AsRef<Path>,
    requested: &str,
    view: &AssessmentView<'_>,
    limits: OutputLimits,
) -> Result<PublishedReport, DeliveryError> {
    let report = prepare_view_summary(view, limits)?;
    publish_report(destination, requested, report, limits)
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
