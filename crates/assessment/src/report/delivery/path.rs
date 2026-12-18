use super::bounds::{BoundsError, OutputLimits, PreparedReport, plan_delivery, prepare_view_summary};
pub mod decision;
#[cfg(target_os = "linux")]
mod publication_decision;
use super::path::decision::{PathDecision, classify_path_facts};
#[cfg(target_os = "linux")]
use publication_decision::{PublicationDecision, classify_publication};
use crate::evidence::view::AssessmentView;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(target_os = "linux")]
const DIRECTORY_FLAGS: rustix::fs::OFlags = rustix::fs::OFlags::RDONLY
    .union(rustix::fs::OFlags::DIRECTORY)
    .union(rustix::fs::OFlags::NOFOLLOW)
    .union(rustix::fs::OFlags::CLOEXEC);
#[cfg(target_os = "linux")]
static NEXT_TEMPORARY_ID: AtomicU64 = AtomicU64::new(0);

#[cfg(all(test, target_os = "linux"))]
mod test_faults {
    use std::cell::{Cell, RefCell};
    use std::io;
    use std::path::PathBuf;

    #[derive(Clone, Copy, Debug)]
    pub(super) enum PublicationFailure {
        WriteAfter(usize),
        Rename,
        DirectorySync,
    }

    std::thread_local! {
        static FAILURE: Cell<Option<PublicationFailure>> = const { Cell::new(None) };
        static AFTER_RENAME: RefCell<Option<Box<dyn FnOnce() -> io::Result<()>>>> = RefCell::new(None);
    }

    struct RestoreFailure(Option<PublicationFailure>);

    impl Drop for RestoreFailure {
        fn drop(&mut self) {
            FAILURE.with(|failure| failure.set(self.0));
        }
    }

    pub(super) fn with_publication_failure<T>(
        failure: PublicationFailure,
        operation: impl FnOnce() -> T,
    ) -> T {
        let previous = FAILURE.with(|state| state.replace(Some(failure)));
        let restore = RestoreFailure(previous);
        let result = operation();
        drop(restore);
        result
    }

    pub(super) fn take_write_failure() -> Option<usize> {
        FAILURE.with(|state| match state.get() {
            Some(PublicationFailure::WriteAfter(prefix)) => {
                state.set(None);
                Some(prefix)
            }
            _ => None,
        })
    }

    pub(super) fn take_rename_failure() -> bool {
        FAILURE.with(|state| {
            if matches!(state.get(), Some(PublicationFailure::Rename)) {
                state.set(None);
                true
            } else {
                false
            }
        })
    }

    pub(super) fn take_directory_sync_failure() -> bool {
        FAILURE.with(|state| {
            if matches!(state.get(), Some(PublicationFailure::DirectorySync)) {
                state.set(None);
                true
            } else {
                false
            }
        })
    }

    pub(super) fn with_parent_replacement_after_rename<T>(
        destination: PathBuf,
        moved_parent: PathBuf,
        remote_parent: PathBuf,
        operation: impl FnOnce() -> T,
    ) -> T {
        let previous = AFTER_RENAME.with(|state| {
            state.replace(Some(Box::new(move || {
                std::fs::rename(&destination, &moved_parent)?;
                std::os::unix::fs::symlink(remote_parent, destination)
            })))
        });
        let restore = RestoreParentAction(previous);
        let result = operation();
        drop(restore);
        result
    }

    struct RestoreParentAction(Option<Box<dyn FnOnce() -> io::Result<()>>>);

    impl Drop for RestoreParentAction {
        fn drop(&mut self) {
            AFTER_RENAME.with(|state| *state.borrow_mut() = self.0.take());
        }
    }

    pub(super) fn run_parent_replacement_after_rename() -> io::Result<()> {
        let action = AFTER_RENAME.with(|state| state.borrow_mut().take());
        match action {
            Some(action) => action(),
            None => Ok(()),
        }
    }
}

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
    parent: File,
    parent_identity: FileIdentity,
    file_identity: FileIdentity,
    byte_len: usize,
}

impl PublishedReport {
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn open_file(&self) -> Result<File, DeliveryError> {
        open_published_file(&self.parent, &self.file_name, self.file_identity)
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
    let components_valid = !requested.is_empty()
        && requested.split('/').all(is_platform_safe_component);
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
        || (requested.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && requested.as_bytes().get(1).is_some_and(|byte| *byte == b':'))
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
    device.get(..prefix.len()).is_some_and(|value| value.eq_ignore_ascii_case(prefix))
        && device.get(prefix.len()..).is_some_and(is_ascii_device_digit)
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
    let mut components = requested
        .split(['/', '\\'])
        .peekable();
    while let Some(component) = components.next() {
        if components.peek().is_some() {
            inspect_parent_component(&parent, component)?;
            parent = File::from(
                openat(&parent, component, DIRECTORY_FLAGS, rustix::fs::Mode::empty())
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
    #[cfg(not(target_os = "linux"))]
    {
        let _ = root_path;
        Err(PathError::UnsupportedPlatform)
    }
}

fn validate_report(
    report: &PreparedReport,
    limits: OutputLimits,
) -> Result<&[u8], DeliveryError> {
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
    publish_approved_bytes(approved, bytes)
}

fn publish_approved_report(
    approved: ApprovedOutputPath,
    report: PreparedReport,
    limits: OutputLimits,
) -> Result<PublishedReport, DeliveryError> {
    let bytes = validate_report(&report, limits)?;
    publish_approved_bytes(approved, bytes)
}

fn publish_approved_bytes(
    approved: ApprovedOutputPath,
    bytes: &[u8],
) -> Result<PublishedReport, DeliveryError> {
    let published_identity = publish_handle_relative(
        &approved.parent_path,
        &approved.parent,
        &approved.file_name,
        bytes,
    )?;
    let parent_identity = file_identity(&approved.parent).map_err(|_| {
        DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report parent identity could not be confirmed",
        ))
    })?;
    Ok(PublishedReport {
        file_name: approved.file_name,
        parent: approved.parent,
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
) -> Result<FileIdentity, DeliveryError> {
    ensure_approved_parent_current(parent_path, parent)?;
    let staged = create_staged_file(parent, bytes)?;
    let publication = publish_staged_file(
        parent_path,
        parent,
        &staged.name,
        target,
        staged.identity,
        staged.byte_len,
    );
    match publication {
        Ok(()) => Ok(staged.identity),
        Err(publication_error) => match rustix::fs::unlinkat(
            parent,
            staged.name.as_str(),
            rustix::fs::AtFlags::empty(),
        ) {
            Ok(()) | Err(rustix::io::Errno::NOENT) => Err(publication_error),
            Err(cleanup_error) => Err(DeliveryError::Io(io::Error::other(format!(
                "{publication_error}; report staging cleanup failed: {cleanup_error}"
            )))),
        },
    }
}

#[cfg(target_os = "linux")]
struct StagedFile {
    name: String,
    identity: FileIdentity,
    byte_len: usize,
}

#[cfg(target_os = "linux")]
fn create_staged_file(parent: &File, bytes: &[u8]) -> Result<StagedFile, DeliveryError> {
    use rustix::fs::{Mode, OFlags, openat};

    let nonce = NEXT_TEMPORARY_ID
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| current.checked_add(1))
        .map_err(|_| DeliveryError::Io(io::Error::other("report staging identity exhausted")))?;
    let staged_name = format!(".inventory-report-{}-{nonce}.tmp", std::process::id());
    let flags = OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::WRONLY | OFlags::CLOEXEC;
    let mut staged = match openat(parent, staged_name.as_str(), flags, Mode::RUSR | Mode::WUSR) {
        Ok(file) => File::from(file),
        Err(error) => return Err(DeliveryError::Io(error.into())),
    };
    classify_staged_write(
        parent,
        staged_name.as_str(),
        bytes.len(),
        write_staged_bytes(&mut staged, bytes),
    )?;
    let staged_byte_len = match staged.metadata() {
        Ok(metadata) => match usize::try_from(metadata.len()) {
            Ok(length) => length,
            Err(error) => {
                return Err(cleanup_staged_file(
                    parent,
                    staged_name.as_str(),
                    DeliveryError::Io(io::Error::other(error.to_string())),
                ));
            }
        },
        Err(error) => {
            return Err(cleanup_staged_file(
                parent,
                staged_name.as_str(),
                DeliveryError::Io(error),
            ));
        }
    };
    let stage_decision = classify_publication(
        true,
        staged_byte_len,
        bytes.len(),
        false,
        false,
        false,
    );
    if stage_decision != PublicationDecision::ReadyForReplacement {
        return Err(cleanup_staged_file(
            parent,
            staged_name.as_str(),
            DeliveryError::Io(io::Error::other(
                "staged report byte count does not match requested output",
            )),
        ));
    }
    let identity = match file_identity(&staged) {
        Ok(identity) => identity,
        Err(error) => {
            return Err(cleanup_staged_file(parent, staged_name.as_str(), error));
        }
    };
    Ok(StagedFile { name: staged_name, identity, byte_len: staged_byte_len })
}

#[cfg(target_os = "linux")]
fn classify_staged_write(
    parent: &File,
    staged_name: &str,
    expected_bytes: usize,
    result: io::Result<()>,
) -> Result<usize, DeliveryError> {
    let complete = result.is_ok();
    let staged_bytes = if complete { expected_bytes } else { 0 };
    let decision = classify_publication(complete, staged_bytes, expected_bytes, false, false, false);
    match (decision, result) {
        (PublicationDecision::ReadyForReplacement, Ok(())) => Ok(staged_bytes),
        (PublicationDecision::StagingFailed, Err(error)) => Err(cleanup_staged_file(
            parent,
            staged_name,
            DeliveryError::Io(error),
        )),
        (PublicationDecision::StagingFailed, Ok(())) => Err(cleanup_staged_file(
            parent,
            staged_name,
            DeliveryError::Io(io::Error::other(
                "report staging byte count does not match requested output",
            )),
        )),
        _ => Err(DeliveryError::Io(io::Error::other(
            "report staging outcome could not be classified",
        ))),
    }
}

#[cfg(target_os = "linux")]
fn cleanup_staged_file(parent: &File, staged_name: &str, error: DeliveryError) -> DeliveryError {
    match rustix::fs::unlinkat(parent, staged_name, rustix::fs::AtFlags::empty()) {
        Ok(()) | Err(rustix::io::Errno::NOENT) => error,
        Err(cleanup_error) => DeliveryError::Io(io::Error::other(format!(
            "{error}; report staging cleanup failed: {cleanup_error}"
        ))),
    }
}

#[cfg(target_os = "linux")]
fn write_staged_bytes(staged: &mut File, bytes: &[u8]) -> io::Result<()> {
    #[cfg(all(test, target_os = "linux"))]
    if let Some(prefix_len) = test_faults::take_write_failure() {
        let prefix_len = prefix_len.min(bytes.len());
        let prefix = bytes
            .get(..prefix_len)
            .ok_or_else(|| io::Error::other("injected report write prefix was out of range"))?;
        staged.write_all(prefix)?;
        return Err(io::Error::other("injected report write failure"));
    }
    staged
        .write_all(bytes)
        .and_then(|()| staged.flush())
        .and_then(|()| staged.sync_all())
}

#[cfg(target_os = "linux")]
fn publish_staged_file(
    parent_path: &Path,
    parent: &File,
    staged: &str,
    target: &str,
    staged_identity: FileIdentity,
    staged_byte_len: usize,
) -> Result<(), DeliveryError> {
    ensure_replaceable_target(parent, target)?;
    ensure_approved_parent_current(parent_path, parent)?;
    let ready = classify_publication(true, staged_byte_len, staged_byte_len, false, false, false);
    if ready != PublicationDecision::ReadyForReplacement {
        return Err(DeliveryError::Io(io::Error::other(
            "report publication was not ready for replacement",
        )));
    }
    classify_replacement(
        staged_byte_len,
        replace_staged_file(parent, staged, target),
    )?;
    let confirmation = confirm_published_file(parent_path, parent, target, staged_identity);
    classify_confirmation(staged_byte_len, confirmation)
}

#[cfg(target_os = "linux")]
fn ensure_replaceable_target(parent: &File, target: &str) -> Result<(), DeliveryError> {
    match rustix::fs::statat(parent, target, rustix::fs::AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat)
            if rustix::fs::FileType::from_raw_mode(stat.st_mode)
                != rustix::fs::FileType::RegularFile =>
        {
            Err(DeliveryError::Path(PathError::NonFileTarget))
        }
        Err(rustix::io::Errno::NOENT) | Ok(_) => Ok(()),
        Err(error) => Err(DeliveryError::Io(error.into())),
    }
}

#[cfg(all(test, target_os = "linux"))]
fn replace_staged_file(parent: &File, staged: &str, target: &str) -> Result<(), DeliveryError> {
    if test_faults::take_rename_failure() {
        return Err(DeliveryError::Io(io::Error::other("injected report rename failure")));
    }
    rustix::fs::renameat(parent, staged, parent, target)
        .map_err(|error| DeliveryError::Io(error.into()))
}

#[cfg(all(target_os = "linux", not(test)))]
fn replace_staged_file(parent: &File, staged: &str, target: &str) -> Result<(), DeliveryError> {
    rustix::fs::renameat(parent, staged, parent, target)
        .map_err(|error| DeliveryError::Io(error.into()))
}

#[cfg(target_os = "linux")]
fn classify_replacement(
    staged_byte_len: usize,
    replacement: Result<(), DeliveryError>,
) -> Result<(), DeliveryError> {
    let decision = classify_publication(
        true,
        staged_byte_len,
        staged_byte_len,
        true,
        replacement.is_ok(),
        false,
    );
    match (decision, replacement) {
        (PublicationDecision::ReplacementFailed, Err(error)) => Err(error),
        (PublicationDecision::Indeterminate, Ok(())) => Ok(()),
        _ => Err(DeliveryError::Io(io::Error::other(
            "report replacement outcome could not be classified",
        ))),
    }
}

#[cfg(target_os = "linux")]
fn classify_confirmation(
    staged_byte_len: usize,
    confirmation: io::Result<()>,
) -> Result<(), DeliveryError> {
    let decision = classify_publication(
        true,
        staged_byte_len,
        staged_byte_len,
        true,
        true,
        confirmation.is_ok(),
    );
    match (decision, confirmation) {
        (PublicationDecision::Published, Ok(())) => Ok(()),
        (PublicationDecision::Indeterminate, Err(error)) => {
            Err(DeliveryError::PublicationIndeterminate(error))
        }
        _ => Err(DeliveryError::Io(io::Error::other(
            "published report outcome could not be classified",
        ))),
    }
}

#[cfg(target_os = "linux")]
fn confirm_published_file(
    parent_path: &Path,
    parent: &File,
    target: &str,
    staged_identity: FileIdentity,
) -> io::Result<()> {
    #[cfg(all(test, target_os = "linux"))]
    test_faults::run_parent_replacement_after_rename()?;
    ensure_approved_parent_current(parent_path, parent).map_err(|_| {
        io::Error::other("approved report parent path changed after publication")
    })?;
    #[cfg(all(test, target_os = "linux"))]
    if test_faults::take_directory_sync_failure() {
        return Err(io::Error::other("injected report directory synchronization failure"));
    }
    parent.sync_all()?;
    ensure_approved_parent_current(parent_path, parent).map_err(|_| {
        io::Error::other("approved report parent path changed after publication")
    })?;
    let identity = target_identity(parent, target)
        .map_err(|_| io::Error::other("published report target could not be confirmed"))?;
    if identity != staged_identity {
        return Err(io::Error::other(
            "published report target no longer has the staged file identity",
        ));
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn file_identity(_: &File) -> Result<FileIdentity, DeliveryError> {
    Err(DeliveryError::Path(PathError::UnsupportedPlatform))
}

#[cfg(target_os = "linux")]
fn file_identity(file: &File) -> Result<FileIdentity, DeliveryError> {
    use std::os::unix::fs::MetadataExt;

    let metadata = file.metadata().map_err(DeliveryError::Io)?;
    Ok(FileIdentity { device: metadata.dev(), inode: metadata.ino() })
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

#[cfg(not(target_os = "linux"))]
fn open_published_file(_: &File, _: &str, _: FileIdentity) -> Result<File, DeliveryError> {
    Err(DeliveryError::Path(PathError::UnsupportedPlatform))
}
#[cfg(target_os = "linux")]
fn target_identity(parent: &File, target: &str) -> Result<FileIdentity, DeliveryError> {
    let metadata = rustix::fs::statat(parent, target, rustix::fs::AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|error| DeliveryError::PublicationIndeterminate(error.into()))?;
    if rustix::fs::FileType::from_raw_mode(metadata.st_mode) != rustix::fs::FileType::RegularFile {
        return Err(DeliveryError::Path(PathError::NonFileTarget));
    }
    Ok(FileIdentity { device: metadata.st_dev, inode: metadata.st_ino })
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

#[cfg(not(target_os = "linux"))]
fn publish_handle_relative(
    _: &Path,
    _: &File,
    _: &str,
    _: &[u8],
) -> Result<FileIdentity, DeliveryError> {
    Err(DeliveryError::Path(PathError::UnsupportedPlatform))
}

#[cfg(all(test, target_os = "linux"))]
#[path = "path/publication_failure_tests.rs"]
mod publication_failure_tests;

pub fn write_view_summary(
    destination: impl AsRef<Path>,
    requested: &str,
    view: &AssessmentView<'_>,
    limits: OutputLimits,
) -> Result<PublishedReport, DeliveryError> {
    let report = prepare_view_summary(view, limits)?;
    publish_report(destination, requested, report, limits)
}
