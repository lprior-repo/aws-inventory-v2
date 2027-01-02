use super::SnapshotIdentity;
use super::s01::{SectionDirectory, SectionFrame, SectionKind, VerifiedSection};
use super::s03::ObservationHistory;
use super::s04::TagHistory;
use super::s05::ReferenceSection;
use super::s06::AuthoritySnapshot;
use super::s07::{FrameValidationError, ValidatedSnapshot};
use decision::{
    AdmittedBytes, ValidatedBytes, admit_baseline, admit_replacement, admitted_identity, advance,
    planned_bytes,
};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
#[cfg(target_vendor = "apple")]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_vendor = "apple"))]
use tempfile::Builder;

mod decision;
mod partition;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

#[cfg(target_vendor = "apple")]
static NEXT_STAGE_ID: AtomicU64 = AtomicU64::new(0);

pub type PublishError = decision::Failure<FrameValidationError, io::Error>;

impl SnapshotIdentity<'_> {
    pub fn publish(
        &self,
        destination: &Path,
        stream: &[u8],
        directory_length: usize,
    ) -> Result<(), PublishError> {
        let input =
            validate_for(stream, directory_length, Some(self)).map_err(PublishError::Invalid)?;
        publish_validated(
            destination,
            &input,
            (File::write_all, File::sync_all, sync_directory_handle),
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Admission<T> {
    Publish,
    Unchanged,
    Refuse(T),
}

impl SnapshotIdentity<'_> {
    pub fn publish_new<T>(
        &self,
        destination: &Path,
        stream: &[u8],
        directory_length: usize,
        admit: impl FnOnce(&Path) -> Admission<T>,
    ) -> Result<Admission<T>, PublishError> {
        let input =
            validate_for(stream, directory_length, Some(self)).map_err(PublishError::Invalid)?;
        validate_destination_name(destination).map_err(PublishError::BeforeRename)?;
        let name = destination.file_name().ok_or_else(|| {
            PublishError::BeforeRename(io::Error::new(
                io::ErrorKind::InvalidInput,
                "missing snapshot name",
            ))
        })?;
        let (directory, parent) = open_parent(destination).map_err(PublishError::BeforeRename)?;
        let lock = lock_directory(&directory, &parent).map_err(PublishError::BeforeRename)?;
        #[cfg(target_vendor = "apple")]
        let admission = ensure_parent_current(&directory, &parent, destination)
            .and_then(|()| {
                let admission = admit(&parent);
                ensure_parent_current(&directory, &parent, destination).map(|()| admission)
            })
            .map_err(PublishError::BeforeRename);
        #[cfg(not(target_vendor = "apple"))]
        let admission = Ok(admit(&parent));
        let result = admission.and_then(|inner_admission| match inner_admission {
            Admission::Publish => publish_locked(
                &PublishTarget {
                    directory: &directory,
                    parent: &parent,
                    destination,
                    name,
                },
                &input,
                (File::write_all, File::sync_all, sync_directory_handle),
                false,
            )
            .map(|()| Admission::Publish),
            Admission::Unchanged => sync_directory_handle(&directory)
                .map(|()| Admission::Unchanged)
                .map_err(PublishError::BeforeRename),
            refused @ Admission::Refuse(_) => Ok(refused),
        });
        let unlocked = unlock_directory(&directory, lock);
        match (result, unlocked) {
            (Ok(Admission::Publish), Err(error)) => Err(PublishError::ReleaseFailed(error)),
            (Ok(_), Err(error)) => Err(PublishError::BeforeRename(error)),
            (matched_result, Ok(())) => matched_result,
            (Err(error), Err(_)) => Err(error),
        }
    }
}

pub fn publish_snapshot(
    destination: &Path,
    stream: &[u8],
    directory_length: usize,
) -> Result<(), PublishError> {
    publish_with(
        destination,
        stream,
        directory_length,
        (File::write_all, File::sync_all, sync_directory_handle),
    )
}

fn publish_with(
    destination: &Path,
    stream: &[u8],
    directory_length: usize,
    (write, sync_file, sync_directory): (
        impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
        impl FnOnce(&File) -> io::Result<()>,
        impl FnOnce(&File) -> io::Result<()>,
    ),
) -> Result<(), PublishError> {
    let input = validate(stream, directory_length).map_err(PublishError::Invalid)?;
    publish_validated(destination, &input, (write, sync_file, sync_directory))
}

fn publish_validated(
    destination: &Path,
    input: &AdmittedBytes<'_>,
    (write, sync_file, sync_directory): (
        impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
        impl FnOnce(&File) -> io::Result<()>,
        impl FnOnce(&File) -> io::Result<()>,
    ),
) -> Result<(), PublishError> {
    validate_destination_name(destination).map_err(PublishError::BeforeRename)?;
    let name = destination.file_name().ok_or_else(|| {
        PublishError::BeforeRename(io::Error::new(
            io::ErrorKind::InvalidInput,
            "missing snapshot name",
        ))
    })?;
    let (directory, parent) = open_parent(destination).map_err(PublishError::BeforeRename)?;
    let lock = lock_directory(&directory, &parent).map_err(PublishError::BeforeRename)?;
    let result = publish_locked(
        &PublishTarget {
            directory: &directory,
            parent: &parent,
            destination,
            name,
        },
        input,
        (write, sync_file, sync_directory),
        true,
    );
    let unlocked = unlock_directory(&directory, lock);
    result.and_then(|()| unlocked.map_err(PublishError::ReleaseFailed))
}

struct PublishTarget<'a> {
    directory: &'a File,
    parent: &'a Path,
    destination: &'a Path,
    name: &'a std::ffi::OsStr,
}

fn publish_locked(
    &PublishTarget {
        directory,
        parent,
        destination,
        name,
    }: &PublishTarget<'_>,
    input: &AdmittedBytes<'_>,
    (write, sync_file, sync_directory): (
        impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
        impl FnOnce(&File) -> io::Result<()>,
        impl FnOnce(&File) -> io::Result<()>,
    ),
    replace: bool,
) -> Result<(), PublishError> {
    #[cfg(target_vendor = "apple")]
    let _ = parent;
    #[cfg(not(target_vendor = "apple"))]
    let target = parent.join(name);
    #[cfg(target_vendor = "apple")]
    let baseline = baseline_profile_at(directory, name);
    #[cfg(not(target_vendor = "apple"))]
    let baseline = baseline_profile(&target);
    let plan = admit_baseline(
        *input,
        baseline,
        FrameValidationError::MissingRequired,
        io::ErrorKind::InvalidData.into(),
    )?;
    let prefix = if name.as_encoded_bytes().iter().find(|c| c.is_ascii_digit()) == Some(&b'1') {
        ".tmp0"
    } else {
        ".stage1"
    };
    #[cfg(target_vendor = "apple")]
    let mut staged = create_staged_at(prefix, directory).map_err(PublishError::BeforeRename)?;
    #[cfg(not(target_vendor = "apple"))]
    let mut staged = create_staged(prefix, parent).map_err(PublishError::BeforeRename)?;
    let result = write(staged.as_file_mut(), planned_bytes(&plan));
    let written = advance(plan, result).map_err(|(failure, _)| failure)?;
    let ready = advance(written, sync_file(staged.as_file())).map_err(|(failure, _)| failure)?;
    let staged_identity = staged_identity(staged.as_file()).map_err(PublishError::BeforeRename)?;
    #[cfg(target_vendor = "apple")]
    publish_staged_at(&mut staged, directory, name, replace, &staged_identity)?;
    #[cfg(not(target_vendor = "apple"))]
    let persisted = if replace {
        replace_file(staged, &target)
    } else {
        staged.persist_noclobber(&target)
    };
    #[cfg(not(target_vendor = "apple"))]
    let _published = persisted.map_err(|error| {
        if still_staged(error.file.path(), &target, &staged_identity) {
            PublishError::BeforeRename(error.error)
        } else {
            PublishError::DurabilityUnknown(error.error)
        }
    })?;
    let replaced = advance(ready, Ok(())).map_err(|(failure, _)| failure)?;
    let confirmed = sync_directory(directory).and_then(|()| {
        let resolved = open_directory(destination)?;
        confirm_destination(directory, &resolved, destination, &staged_identity)?;
        #[cfg(windows)]
        let directory = parent;
        verify_published_leaf(directory, name, &staged_identity, planned_bytes(&replaced))
    });
    advance(replaced, confirmed)
        .map(|_| ())
        .map_err(|(failure, _)| failure)
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn verify_published_leaf(
    directory: &File,
    name: &std::ffi::OsStr,
    expected: &StagedIdentity,
    bytes: &[u8],
) -> io::Result<()> {
    use rustix::fs::{AtFlags, Mode, OFlags, openat, statat};
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;

    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let mut file = File::from(openat(directory, name, flags, Mode::empty())?);
    let identity = (expected.dev(), expected.ino());
    let before = file.metadata()?;
    require_publisher_control(&before)?;
    if !before.is_file() || before.nlink() != 1 || (before.dev(), before.ino()) != identity {
        return Err(io::Error::other("snapshot readback identity changed"));
    }
    let mut buffer = [0_u8; 16 * 1024];
    for chunk in bytes.chunks(buffer.len()) {
        let part = buffer
            .get_mut(..chunk.len())
            .ok_or(io::ErrorKind::InvalidData)?;
        file.read_exact(part)?;
        if part != chunk {
            return Err(io::Error::other(
                "snapshot readback differs from staged data",
            ));
        }
    }
    if file.read(&mut [0_u8; 1])? != 0 {
        return Err(io::Error::other("snapshot has trailing data"));
    }
    let current = statat(directory, name, AtFlags::SYMLINK_NOFOLLOW)?;
    if current.st_nlink != 1
        || !stat_field_matches(current.st_dev, identity.0)
        || current.st_ino != identity.1
        || current.st_ctime != before.ctime()
        || !stat_field_matches(current.st_ctime_nsec, before.ctime_nsec())
    {
        return Err(io::Error::other("snapshot changed during readback"));
    }
    Ok(())
}

#[cfg(windows)]
fn verify_published_leaf(
    directory: &Path,
    name: &std::ffi::OsStr,
    expected: &StagedIdentity,
    bytes: &[u8],
) -> io::Result<()> {
    use std::io::Read;

    let path = directory.join(name);
    let mut file = inventory_windows::open_entry(&path)?;
    let identity = inventory_windows::file_id(&file)?;
    if !file.metadata()?.is_file() || identity.links != 1 || !identity.same_file(expected) {
        return Err(io::Error::other("snapshot readback identity changed"));
    }
    let mut buffer = [0_u8; 16 * 1024];
    for chunk in bytes.chunks(buffer.len()) {
        let part = buffer
            .get_mut(..chunk.len())
            .ok_or(io::ErrorKind::InvalidData)?;
        file.read_exact(part)?;
        if part != chunk {
            return Err(io::Error::other(
                "snapshot readback differs from staged data",
            ));
        }
    }
    if file.read(&mut [0_u8; 1])? != 0 {
        return Err(io::Error::other("snapshot has trailing data"));
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
fn verify_published_leaf(
    _: &File,
    _: &std::ffi::OsStr,
    _: &StagedIdentity,
    _: &[u8],
) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(target_os = "linux")]
fn still_staged(path: &Path, target: &Path, expected: &StagedIdentity) -> bool {
    use std::os::unix::fs::MetadataExt;
    let same_file =
        |file: &std::fs::Metadata| (file.dev(), file.ino()) == (expected.dev(), expected.ino());
    std::fs::symlink_metadata(path)
        .as_ref()
        .is_ok_and(same_file)
        && match std::fs::symlink_metadata(target) {
            Ok(file) => !same_file(&file),
            Err(error) => error.kind() == io::ErrorKind::NotFound,
        }
}

#[cfg(windows)]
fn still_staged(path: &Path, target: &Path, expected: &StagedIdentity) -> bool {
    let identity = |path: &Path| inventory_windows::file_id(&inventory_windows::open_entry(path)?);
    identity(path).is_ok_and(|file| file.same_file(expected))
        && match identity(target) {
            Ok(file) => !file.same_file(expected),
            Err(error) => error.kind() == io::ErrorKind::NotFound,
        }
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
fn still_staged(_: &Path, _: &Path, _: &StagedIdentity) -> bool {
    false
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn confirm_destination(
    directory: &File,
    resolved: &File,
    destination: &Path,
    expected: &StagedIdentity,
) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let parent = resolved.metadata()?;
    let locked = directory.metadata()?;
    if (parent.dev(), parent.ino()) != (locked.dev(), locked.ino()) {
        return Err(io::Error::other(
            "snapshot parent changed during publication",
        ));
    }
    let leaf = destination.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let published = (expected.dev(), expected.ino());
    let anchored = rustix::fs::statat(resolved, leaf, rustix::fs::AtFlags::SYMLINK_NOFOLLOW)?;
    if anchored.st_nlink != 1
        || !stat_field_matches(anchored.st_dev, published.0)
        || anchored.st_ino != published.1
    {
        return Err(io::Error::other(
            "snapshot destination changed during publication",
        ));
    }
    let observed = std::fs::symlink_metadata(destination)?;
    if !observed.is_file() || observed.nlink() != 1 || (observed.dev(), observed.ino()) != published
    {
        return Err(io::Error::other(
            "snapshot caller path changed during publication",
        ));
    }
    let current = open_directory(destination)?.metadata()?;
    if (current.dev(), current.ino()) != (locked.dev(), locked.ino()) {
        return Err(io::Error::other(
            "snapshot parent changed during confirmation",
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn stat_field_matches<T: TryInto<U>, U: PartialEq>(field: T, expected: U) -> bool {
    field.try_into().is_ok_and(|actual| actual == expected)
}

#[cfg(target_vendor = "apple")]
fn ensure_parent_current(expected: &File, parent: &Path, destination: &Path) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let current = open_directory(destination)?;
    let expected = expected.metadata()?;
    let observed = current.metadata()?;
    let listed = parent.metadata()?;
    let identity = (expected.dev(), expected.ino());
    if identity != (observed.dev(), observed.ino()) || identity != (listed.dev(), listed.ino()) {
        return Err(io::Error::other("snapshot parent changed during admission"));
    }
    Ok(())
}

#[cfg(windows)]
fn confirm_destination(
    directory: &File,
    resolved: &File,
    destination: &Path,
    expected: &StagedIdentity,
) -> io::Result<()> {
    let parent = inventory_windows::file_id(resolved)?;
    if !parent.same_file(&inventory_windows::file_id(directory)?) {
        return Err(io::Error::other(
            "snapshot parent changed during publication",
        ));
    }
    let published = inventory_windows::file_id(&inventory_windows::open_entry(destination)?)?;
    if published.links != 1 || !published.same_file(expected) {
        return Err(io::Error::other(
            "snapshot destination changed during publication",
        ));
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
fn confirm_destination(_: &File, _: &File, _: &Path, _: &StagedIdentity) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(unix)]
fn validate_destination_name(destination: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    if usize::try_from(libc::PATH_MAX).is_ok_and(|limit| destination.as_os_str().len() >= limit) {
        return Err(io::Error::from_raw_os_error(libc::ENAMETOOLONG));
    }
    let component = destination
        .as_os_str()
        .as_bytes()
        .rsplit(|byte| *byte == b'/')
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing snapshot name"))?;
    if component.is_empty() || component == b"." || component == b".." {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "snapshot destination must name a file",
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn validate_destination_name(_: &Path) -> io::Result<()> {
    Ok(())
}

pub fn validate_snapshot(
    stream: &[u8],
    directory_length: usize,
) -> Result<(), FrameValidationError> {
    validate(stream, directory_length).map(|_| ())
}

fn validate(
    stream: &[u8],
    directory_length: usize,
) -> Result<AdmittedBytes<'_>, FrameValidationError> {
    validate_for(stream, directory_length, None)
}

fn validate_for<'a>(
    stream: &'a [u8],
    directory_length: usize,
    expected: Option<&SnapshotIdentity<'_>>,
) -> Result<AdmittedBytes<'a>, FrameValidationError> {
    let length = u64::try_from(stream.len()).map_err(|_| FrameValidationError::SizeLimit)?;
    let encoded = stream
        .get(..directory_length)
        .ok_or(FrameValidationError::OutOfBounds)?;
    let directory = SectionDirectory::decode(encoded, length)?;
    validate_profile(&directory)?;
    let snapshot = ValidatedSnapshot::validate(&directory, stream)?;
    let identity = snapshot
        .section(SectionKind::Identity)
        .ok_or(FrameValidationError::MissingRequired)?;
    let frame = &identity.frame;
    let admitted = admit_identity(
        &ValidatedBytes {
            bytes: stream,
            directory_length,
            required_bitmap: directory.required_bitmap(),
        },
        extent(&directory)?,
        &decision::IdentityFrame {
            kind: frame.kind.byte(),
            version: frame.version,
            codec: frame.codec.byte(),
            records: frame.count,
            offset: usize::try_from(frame.offset).map_err(|_| FrameValidationError::OutOfBounds)?,
            length: usize::try_from(frame.length).map_err(|_| FrameValidationError::OutOfBounds)?,
            declared_digest: &frame.digest,
        },
    )?;
    let observed = snapshot_identity(&admitted_identity(&admitted))?;
    for section in snapshot.sections() {
        if !opaque_section(section.frame.kind, directory.required_bitmap()) {
            validate_typed_section(&section, observed.partition)?;
        }
    }
    if let Some(present_expected) = expected {
        let partition = match present_expected.partition {
            Partition::Aws => decision::ReaderPartition::Aws,
            Partition::AwsCn => decision::ReaderPartition::AwsCn,
            Partition::AwsUsGov => decision::ReaderPartition::AwsUsGov,
        };
        let required = decision::ReaderIdentity {
            partition,
            catalog_digest: present_expected.catalog_digest,
        };
        if !decision::matches_expected_identity(&admitted, &required) {
            return Err(FrameValidationError::InvalidPayload);
        }
    }
    Ok(admitted)
}

fn admit_identity<'a>(
    input: &ValidatedBytes<'a>,
    end: usize,
    frame: &decision::IdentityFrame<'_>,
) -> Result<AdmittedBytes<'a>, FrameValidationError> {
    decision::frame_identity(*input, end, Some(*frame))
        .and_then(|framed| {
            let digest = Sha256::digest(decision::framed_identity_payload(&framed));
            admit_replacement(&framed, &digest)
        })
        .map_err(admission_error)
}

fn admission_error(error: decision::IdentityAdmissionError) -> FrameValidationError {
    use decision::IdentityAdmissionError as Error;
    match error {
        Error::Extent => FrameValidationError::LengthMismatch,
        Error::Missing => FrameValidationError::MissingRequired,
        Error::Frame => FrameValidationError::InvalidDirectory,
        Error::Count => FrameValidationError::InvalidCount,
        Error::Digest => FrameValidationError::DigestMismatch,
        Error::Payload => FrameValidationError::InvalidPayload,
    }
}

fn extent(directory: &SectionDirectory) -> Result<usize, FrameValidationError> {
    let last = directory
        .frames()
        .last()
        .ok_or(FrameValidationError::MissingRequired)?;
    let end = last
        .offset
        .checked_add(last.length)
        .ok_or(FrameValidationError::ArithmeticOverflow)?;
    usize::try_from(end).map_err(|_| FrameValidationError::OutOfBounds)
}

fn validate_profile(directory: &SectionDirectory) -> Result<(), FrameValidationError> {
    if directory.frames().iter().any(|frame| {
        !matches!(frame.kind, SectionKind::Records | SectionKind::Reserved)
            && directory.required_bitmap() & frame.kind.bit() == 0
    }) {
        return Err(FrameValidationError::MissingRequired);
    }
    Ok(())
}

fn opaque_section(kind: SectionKind, required: u8) -> bool {
    kind == SectionKind::Reserved || (kind == SectionKind::Records && required & 0x3f != 0x3f)
}

pub(super) fn validate_typed_section(
    section: &VerifiedSection<'_>,
    partition: Partition,
) -> Result<(), FrameValidationError> {
    match section.frame.kind {
        SectionKind::Sweep => validate_sweep(section, partition).map(|_| ()),
        SectionKind::History => validate_record_list(section, partition, |bytes| {
            let history = ObservationHistory::decode(bytes).ok()?;
            let key = history.identity();
            Some([key.account(), key.region(), key.kind(), key.id()])
        }),
        SectionKind::Tags => validate_record_list(section, partition, |bytes| {
            TagHistory::validated_key(bytes).ok()
        }),
        SectionKind::Edges => {
            let references = ReferenceSection::decode(section.bytes)
                .map_err(|_| FrameValidationError::InvalidReferences)?;
            validate_frame_count(section, references.entries().len())?;
            partition::validate_edges(partition, &references)
        }
        SectionKind::Authority => {
            let authority = AuthoritySnapshot::decode(section.bytes)
                .map_err(|_| FrameValidationError::InvalidPayload)?;
            validate_frame_count(section, authority.scopes.len())
        }
        SectionKind::Records => {
            super::s05::validate_records(section.bytes, section.frame.count, |region| {
                partition::validate_region(partition, region).is_ok()
            })
            .map_err(|_| FrameValidationError::InvalidPayload)
        }
        SectionKind::Identity | SectionKind::Reserved => Ok(()),
    }
}

pub(super) fn validate_sweep(
    section: &VerifiedSection<'_>,
    partition: Partition,
) -> Result<super::s02::SweepSnapshot, FrameValidationError> {
    let snapshot = super::s02::SweepSnapshot::decode(section.bytes)
        .map_err(|_| FrameValidationError::InvalidPayload)?;
    if snapshot.identity().partition() != partition {
        return Err(FrameValidationError::InvalidPayload);
    }
    if usize::try_from(section.frame.count) != Ok(snapshot.coverage().len()) {
        return Err(FrameValidationError::InvalidCount);
    }
    Ok(snapshot)
}

pub(super) fn validate_identity(
    bytes: &[u8],
) -> Result<SnapshotIdentity<'_>, FrameValidationError> {
    snapshot_identity(&decision::read_identity(bytes).ok_or(FrameValidationError::InvalidPayload)?)
}

fn reader_partition(partition: decision::ReaderPartition) -> Partition {
    match partition {
        decision::ReaderPartition::Aws => Partition::Aws,
        decision::ReaderPartition::AwsCn => Partition::AwsCn,
        decision::ReaderPartition::AwsUsGov => Partition::AwsUsGov,
    }
}

fn snapshot_identity<'a>(
    identity: &decision::ReaderIdentity<'a>,
) -> Result<SnapshotIdentity<'a>, FrameValidationError> {
    Ok(SnapshotIdentity {
        partition: reader_partition(identity.partition),
        catalog_digest: identity
            .catalog_digest
            .try_into()
            .map_err(|_| FrameValidationError::InvalidPayload)?,
    })
}

fn validate_frame_count(
    section: &VerifiedSection<'_>,
    actual: usize,
) -> Result<(), FrameValidationError> {
    if usize::try_from(section.frame.count) != Ok(actual) {
        return Err(FrameValidationError::InvalidCount);
    }
    Ok(())
}

const MAX_READER_WORKSPACE: usize = 128 * 1024 * 1024;

fn record_index_capacity(count: usize, bytes: usize) -> Result<usize, FrameValidationError> {
    let capacity = if count > 1 { count } else { 0 };
    let scratch = usize::try_from(super::s01::MAX_SECTION_BYTES)
        .map_err(|_| FrameValidationError::SizeLimit)?;
    if count > bytes
        || capacity.saturating_mul(size_of::<[&str; 4]>())
            > MAX_READER_WORKSPACE.saturating_sub(scratch)
    {
        return Err(FrameValidationError::SizeLimit);
    }
    Ok(capacity)
}

fn push_index_key<'a>(
    keys: &mut Vec<[&'a str; 4]>,
    key: [&'a str; 4],
    capacity: usize,
) -> Result<(), FrameValidationError> {
    if keys.len() == keys.capacity() {
        let remaining = capacity.saturating_sub(keys.len());
        keys.try_reserve_exact(remaining.min(keys.len().max(16)))
            .map_err(|_| FrameValidationError::SizeLimit)?;
    }
    keys.push(key);
    Ok(())
}

fn validate_record_list<'a>(
    section: &VerifiedSection<'a>,
    partition: Partition,
    validated_key: impl Fn(&'a [u8]) -> Option<[&'a str; 4]>,
) -> Result<(), FrameValidationError> {
    let mut decoder = minicbor::Decoder::new(section.bytes);
    let count = decoder
        .array()
        .map_err(|_| FrameValidationError::InvalidPayload)?
        .and_then(|count| usize::try_from(count).ok())
        .ok_or(FrameValidationError::InvalidPayload)?;
    validate_frame_count(section, count)?;
    let capacity = record_index_capacity(count, section.bytes.len())?;
    let mut keys = Vec::new();
    for _ in 0..count {
        let record = decoder
            .bytes()
            .map_err(|_| FrameValidationError::InvalidPayload)?;
        let key = validated_key(record).ok_or(FrameValidationError::InvalidPayload)?;
        let [_, region, _, _] = key;
        partition::validate_region(partition, region)?;
        if count > 1 {
            push_index_key(&mut keys, key, capacity)?;
        }
    }
    if decoder.position() != section.bytes.len() {
        return Err(FrameValidationError::InvalidPayload);
    }
    keys.sort_unstable();
    if keys
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left == right))
    {
        return Err(FrameValidationError::InvalidPayload);
    }
    Ok(())
}

#[cfg(not(target_vendor = "apple"))]
fn baseline_profile(path: &Path) -> io::Result<Option<(u8, decision::ReaderPartition, File)>> {
    let mut options = File::options();
    options.read(true);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    let file = match options.open(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    baseline_profile_file(file)
}

#[cfg(target_vendor = "apple")]
fn baseline_profile_at(
    parent: &File,
    name: &std::ffi::OsStr,
) -> io::Result<Option<(u8, decision::ReaderPartition, File)>> {
    use rustix::fs::{Mode, OFlags, openat};
    let file = match openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY,
        Mode::empty(),
    ) {
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        result => File::from(result?),
    };
    baseline_profile_file(file)
}

fn baseline_profile_file(
    mut file: File,
) -> io::Result<Option<(u8, decision::ReaderPartition, File)>> {
    use std::io::Read;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "snapshot is not a regular file",
        ));
    }
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    require_publisher_control(&metadata)?;
    const MAX_CBOR_HEAD: usize = 9;
    const MAX_DIRECTORY: usize =
        5 * MAX_CBOR_HEAD + super::s01::MAX_SECTIONS * (8 * MAX_CBOR_HEAD + 32);
    let mut buffer = [0u8; MAX_DIRECTORY];
    let length = usize::try_from(metadata.len()).map_err(io::Error::other)?;
    let prefix = buffer
        .get_mut(..length.min(MAX_DIRECTORY))
        .ok_or(io::ErrorKind::InvalidData)?;
    file.read_exact(prefix)?;
    let directory = SectionDirectory::decode_prefix(prefix, metadata.len())
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    validate_profile(&directory).map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let partition = verify_baseline(&mut file, &directory)?;
    Ok(Some((directory.required_bitmap(), partition, file)))
}

fn invalid_baseline(error: FrameValidationError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

fn verify_baseline(
    file: &mut File,
    directory: &SectionDirectory,
) -> io::Result<decision::ReaderPartition> {
    let required = directory.required_bitmap();
    let length = usize::try_from(directory.file_length()).map_err(io::Error::other)?;
    if required & SectionKind::Identity.bit() == 0
        || required & SectionKind::Reserved.bit() != 0
        || !decision::complete_extent(extent(directory).map_err(invalid_baseline)?, length)
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let identity = directory
        .frames()
        .iter()
        .find(|frame| frame.kind == SectionKind::Identity)
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut scratch = Vec::new();
    let section = read_typed_frame(file, identity, &mut scratch)?;
    validate_frame_count(&section, 1).map_err(invalid_baseline)?;
    let partition = decision::read_identity(section.bytes)
        .ok_or_else(|| invalid_baseline(FrameValidationError::InvalidPayload))?
        .partition;
    let mut buffer = [0_u8; 16 * 1024];
    for frame in directory.frames() {
        match frame.kind {
            SectionKind::Identity => continue,
            kind if opaque_section(kind, required) => {
                verify_opaque_frame(file, frame, &mut buffer)?;
            }
            SectionKind::Sweep
            | SectionKind::History
            | SectionKind::Tags
            | SectionKind::Edges
            | SectionKind::Authority
            | SectionKind::Records
            | SectionKind::Reserved => {
                let resolved_section = read_typed_frame(file, frame, &mut scratch)?;
                validate_typed_section(&resolved_section, reader_partition(partition))
                    .map_err(invalid_baseline)?;
            }
        }
    }
    Ok(partition)
}

fn verify_opaque_frame(file: &mut File, frame: &SectionFrame, buffer: &mut [u8]) -> io::Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Seek, SeekFrom};

    file.seek(SeekFrom::Start(frame.offset))?;
    let length = usize::try_from(frame.length).map_err(io::Error::other)?;
    let capacity = buffer.len();
    let mut hasher = Sha256::new();
    for offset in (0..length).step_by(capacity) {
        let n = length.saturating_sub(offset).min(capacity);
        let chunk = buffer.get_mut(..n).ok_or(io::ErrorKind::InvalidData)?;
        file.read_exact(chunk)?;
        hasher.update(&*chunk);
    }
    let digest: [u8; 32] = hasher.finalize().into();
    if digest != frame.digest {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn read_typed_frame<'a>(
    file: &mut File,
    frame: &SectionFrame,
    scratch: &'a mut Vec<u8>,
) -> io::Result<VerifiedSection<'a>> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Seek, SeekFrom};

    let length = usize::try_from(frame.length).map_err(io::Error::other)?;
    let maximum = match frame.kind {
        SectionKind::Identity => 4 * 9 + 32,
        SectionKind::Sweep => super::s02::MAX_SWEEP_CODEC_BYTES,
        SectionKind::Authority => super::s06::MAX_AUTHORITY_BYTES,
        SectionKind::History | SectionKind::Edges | SectionKind::Tags | SectionKind::Records => {
            usize::try_from(super::s01::MAX_SECTION_BYTES).map_err(io::Error::other)?
        }
        SectionKind::Reserved => return Err(io::ErrorKind::InvalidData.into()),
    };
    if length > maximum {
        return Err(io::ErrorKind::InvalidData.into());
    }
    scratch
        .try_reserve_exact(length.saturating_sub(scratch.len()))
        .map_err(io::Error::other)?;
    scratch.resize(length, 0);
    file.seek(SeekFrom::Start(frame.offset))?;
    file.read_exact(scratch)?;
    let digest: [u8; 32] = Sha256::digest(scratch.as_slice()).into();
    if digest != frame.digest {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(VerifiedSection {
        frame: *frame,
        bytes: scratch,
    })
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn require_publisher_control(metadata: &std::fs::Metadata) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o022 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "snapshot and directory must be publisher-owned and not writable by others",
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple", windows))]
fn destination_parent(destination: &Path) -> &Path {
    match destination.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn open_directory(destination: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let directory = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY)
        .open(destination_parent(destination))?;
    require_publisher_control(&directory.metadata()?)?;
    Ok(directory)
}

#[cfg(windows)]
fn open_directory(destination: &Path) -> io::Result<File> {
    let directory = inventory_windows::open_pinned(destination_parent(destination))?;
    if !directory.metadata()?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    Ok(directory)
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
fn open_directory(_: &Path) -> io::Result<File> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "directory-handle-anchored snapshot publication is unavailable",
    ))
}

fn open_parent(destination: &Path) -> io::Result<(File, PathBuf)> {
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        let directory = open_directory(destination)?;
        let anchored = PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()));
        Ok((directory, anchored))
    }
    #[cfg(any(windows, target_vendor = "apple"))]
    {
        let directory = open_directory(destination)?;
        let parent = std::fs::canonicalize(destination_parent(destination))?;
        Ok((directory, parent))
    }
    #[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
    {
        let _ = destination;
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(unix)]
type StagedIdentity = std::fs::Metadata;
#[cfg(windows)]
type StagedIdentity = inventory_windows::FileId;

#[cfg(unix)]
fn staged_identity(file: &File) -> io::Result<StagedIdentity> {
    file.metadata()
}

#[cfg(windows)]
fn staged_identity(file: &File) -> io::Result<StagedIdentity> {
    inventory_windows::file_id(file)
}

#[cfg(all(unix, not(target_vendor = "apple")))]
fn create_staged(prefix: &str, parent: &Path) -> io::Result<tempfile::NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;
    let staged = Builder::new().prefix(prefix).tempfile_in(parent)?;
    staged
        .as_file()
        .set_permissions(std::fs::Permissions::from_mode(0o600))?;
    Ok(staged)
}

#[cfg(target_vendor = "apple")]
struct StagedAt {
    file: File,
    parent: File,
    name: String,
    active: bool,
}

#[cfg(target_vendor = "apple")]
impl StagedAt {
    fn as_file(&self) -> &File {
        &self.file
    }

    fn as_file_mut(&mut self) -> &mut File {
        &mut self.file
    }
}

#[cfg(target_vendor = "apple")]
impl Drop for StagedAt {
    fn drop(&mut self) {
        if self.active
            && self.file.metadata().is_ok_and(|identity| {
                matches!(
                    matches_staged_at(&self.parent, self.name.as_ref(), &identity),
                    Ok(true)
                )
            })
        {
            let _cleanup = rustix::fs::unlinkat(
                &self.parent,
                self.name.as_str(),
                rustix::fs::AtFlags::empty(),
            );
        }
    }
}

#[cfg(target_vendor = "apple")]
fn create_staged_at(prefix: &str, parent: &File) -> io::Result<StagedAt> {
    use rustix::fs::{Mode, OFlags, openat};
    let cleanup_parent = parent.try_clone()?;
    for _ in 0..128 {
        let nonce = NEXT_STAGE_ID
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                current.checked_add(1)
            })
            .map_err(|_| io::Error::other("snapshot staging identity exhausted"))?;
        let name = format!("{prefix}-{}-{nonce}", std::process::id());
        match openat(
            parent,
            name.as_str(),
            OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::WRONLY | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        ) {
            Ok(file) => {
                return Ok(StagedAt {
                    file: File::from(file),
                    parent: cleanup_parent,
                    name,
                    active: true,
                });
            }
            Err(rustix::io::Errno::EXIST) => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not reserve a snapshot staging name",
    ))
}

#[cfg(target_vendor = "apple")]
fn matches_staged_at(
    parent: &File,
    name: &std::ffi::OsStr,
    expected: &StagedIdentity,
) -> io::Result<bool> {
    use rustix::fs::{AtFlags, statat};
    use std::os::unix::fs::MetadataExt;

    match statat(parent, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(found) => {
            Ok(stat_field_matches(found.st_dev, expected.dev()) && found.st_ino == expected.ino())
        }
        Err(rustix::io::Errno::NOENT) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

#[cfg(target_vendor = "apple")]
fn publish_staged_at(
    staged: &mut StagedAt,
    parent: &File,
    target: &std::ffi::OsStr,
    replace: bool,
    expected: &StagedIdentity,
) -> Result<(), PublishError> {
    use rustix::fs::{RenameFlags, renameat, renameat_with};
    use std::os::unix::fs::MetadataExt;
    if expected.nlink() != 1
        || !matches_staged_at(parent, staged.name.as_ref(), expected)
            .map_err(PublishError::BeforeRename)?
    {
        return Err(PublishError::BeforeRename(io::Error::other(
            "snapshot staging file changed",
        )));
    }
    let renamed = if replace {
        renameat(parent, staged.name.as_str(), parent, target)
    } else {
        renameat_with(
            parent,
            staged.name.as_str(),
            parent,
            target,
            RenameFlags::NOREPLACE,
        )
    };
    match renamed {
        Ok(()) => {
            staged.active = false;
            Ok(())
        }
        Err(error) => {
            if matches!(
                matches_staged_at(parent, staged.name.as_ref(), expected),
                Ok(true)
            ) && matches!(matches_staged_at(parent, target, expected), Ok(false))
            {
                Err(PublishError::BeforeRename(error.into()))
            } else {
                Err(PublishError::DurabilityUnknown(error.into()))
            }
        }
    }
}

#[cfg(windows)]
fn create_staged(prefix: &str, parent: &Path) -> io::Result<tempfile::NamedTempFile> {
    let user = inventory_windows::current_user_sid()?;
    let owner = inventory_windows::OwnerOnly::new(&user)?;
    Builder::new().prefix(prefix).make_in(parent, |path| {
        inventory_windows::create_owner_only_file(path, &owner)
    })
}

#[cfg(not(any(windows, target_vendor = "apple")))]
fn replace_file(
    staged: tempfile::NamedTempFile,
    target: &Path,
) -> Result<File, tempfile::PersistError> {
    staged.persist(target)
}

#[cfg(windows)]
fn replace_file(
    staged: tempfile::NamedTempFile,
    target: &Path,
) -> Result<File, tempfile::PersistError> {
    match std::fs::rename(staged.path(), target) {
        Ok(()) => Ok(staged.into_parts().0),
        Err(error) => Err(tempfile::PersistError {
            error,
            file: staged,
        }),
    }
}

#[cfg(not(windows))]
struct DirectoryLock;
#[cfg(windows)]
type DirectoryLock = File;

#[cfg(not(windows))]
fn lock_directory(directory: &File, _: &Path) -> io::Result<DirectoryLock> {
    directory.try_lock()?;
    Ok(DirectoryLock)
}

#[cfg(windows)]
fn lock_directory(_: &File, parent: &Path) -> io::Result<DirectoryLock> {
    inventory_windows::lock_file(&parent.join(".snapshot-publish.lock"))
}

#[cfg(not(windows))]
fn unlock_directory(directory: &File, _: DirectoryLock) -> io::Result<()> {
    directory.unlock()
}

#[cfg(windows)]
fn unlock_directory(_: &File, lock: DirectoryLock) -> io::Result<()> {
    drop(lock);
    Ok(())
}

#[cfg(not(windows))]
fn sync_directory_handle(directory: &File) -> io::Result<()> {
    directory.sync_all()
}

#[cfg(windows)]
fn sync_directory_handle(_: &File) -> io::Result<()> {
    Ok(())
}
