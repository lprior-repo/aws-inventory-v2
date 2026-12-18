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
use inventory_core::inventory::{AccountId, OperationId, ResourceId, ServiceId};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tempfile::Builder;

mod decision;
mod partition;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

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
            input,
            (File::write_all, File::sync_all, File::sync_all),
        )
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
        (File::write_all, File::sync_all, File::sync_all),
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
    publish_validated(destination, input, (write, sync_file, sync_directory))
}

fn publish_validated(
    destination: &Path,
    input: AdmittedBytes<'_>,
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
    directory
        .try_lock()
        .map_err(|error| PublishError::BeforeRename(error.into()))?;
    let result = publish_locked(
        &directory,
        &parent,
        destination,
        name,
        input,
        (write, sync_file, sync_directory),
    );
    let unlocked = directory.unlock();
    result.and(unlocked.map_err(PublishError::ReleaseFailed))
}

fn publish_locked(
    directory: &File,
    parent: &Path,
    destination: &Path,
    name: &std::ffi::OsStr,
    input: AdmittedBytes<'_>,
    (write, sync_file, sync_directory): (
        impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
        impl FnOnce(&File) -> io::Result<()>,
        impl FnOnce(&File) -> io::Result<()>,
    ),
) -> Result<(), PublishError> {
    let target = parent.join(name);
    let plan = admit_baseline(
        input,
        baseline_profile(&target),
        FrameValidationError::MissingRequired,
        io::ErrorKind::InvalidData.into(),
    )?;
    let prefix = if name.as_encoded_bytes().iter().find(|c| c.is_ascii_digit()) == Some(&b'1') {
        ".tmp0"
    } else {
        ".stage1"
    };
    let mut staged = Builder::new()
        .prefix(prefix)
        .tempfile_in(parent)
        .map_err(PublishError::BeforeRename)?;
    private_mode(staged.as_file()).map_err(PublishError::BeforeRename)?;
    let result = write(staged.as_file_mut(), planned_bytes(&plan));
    let written = advance(plan, result).map_err(|(failure, _)| failure)?;
    let ready = advance(written, sync_file(staged.as_file())).map_err(|(failure, _)| failure)?;
    let staged_identity = staged
        .as_file()
        .metadata()
        .map_err(PublishError::BeforeRename)?;
    let _published = staged.persist(&target).map_err(|error| {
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
        verify_published_leaf(directory, name, &staged_identity, planned_bytes(&replaced))
    });
    advance(replaced, confirmed)
        .map(|_| ())
        .map_err(|(failure, _)| failure)
}

#[cfg(target_os = "linux")]
fn verify_published_leaf(
    directory: &File,
    name: &std::ffi::OsStr,
    expected: &std::fs::Metadata,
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
        || (current.st_dev, current.st_ino) != identity
        || current.st_ctime != before.ctime()
        || i64::try_from(current.st_ctime_nsec) != Ok(before.ctime_nsec())
    {
        return Err(io::Error::other("snapshot changed during readback"));
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn verify_published_leaf(
    _: &File,
    _: &std::ffi::OsStr,
    _: &std::fs::Metadata,
    _: &[u8],
) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(target_os = "linux")]
fn still_staged(path: &Path, target: &Path, expected: &std::fs::Metadata) -> bool {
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

#[cfg(not(target_os = "linux"))]
fn still_staged(_: &Path, _: &Path, _: &std::fs::Metadata) -> bool {
    false
}

#[cfg(target_os = "linux")]
fn confirm_destination(
    directory: &File,
    resolved: &File,
    destination: &Path,
    expected: &std::fs::Metadata,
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
    if anchored.st_nlink != 1 || (anchored.st_dev, anchored.st_ino) != published {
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

#[cfg(not(target_os = "linux"))]
fn confirm_destination(_: &File, _: &File, _: &Path, _: &std::fs::Metadata) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(unix)]
fn validate_destination_name(destination: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    #[cfg(target_os = "linux")]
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
        ValidatedBytes {
            bytes: stream,
            directory_length,
            required_bitmap: directory.required_bitmap(),
        },
        extent(&directory)?,
        decision::IdentityFrame {
            kind: frame.kind.byte(),
            version: frame.version,
            codec: frame.codec.byte(),
            records: frame.count,
            offset: usize::try_from(frame.offset).map_err(|_| FrameValidationError::OutOfBounds)?,
            length: usize::try_from(frame.length).map_err(|_| FrameValidationError::OutOfBounds)?,
            declared_digest: &frame.digest,
        },
    )?;
    let observed = snapshot_identity(admitted_identity(&admitted))?;
    for section in snapshot.sections() {
        if !opaque_section(section.frame.kind, directory.required_bitmap()) {
            validate_typed_section(section, observed.partition)?;
        }
    }
    if let Some(expected) = expected {
        let partition = match expected.partition {
            Partition::Aws => decision::ReaderPartition::Aws,
            Partition::AwsCn => decision::ReaderPartition::AwsCn,
            Partition::AwsUsGov => decision::ReaderPartition::AwsUsGov,
        };
        let required = decision::ReaderIdentity {
            partition,
            catalog_digest: expected.catalog_digest,
        };
        if !decision::matches_expected_identity(&admitted, required) {
            return Err(FrameValidationError::InvalidPayload);
        }
    }
    Ok(admitted)
}

fn admit_identity<'a>(
    input: ValidatedBytes<'a>,
    end: usize,
    frame: decision::IdentityFrame<'_>,
) -> Result<AdmittedBytes<'a>, FrameValidationError> {
    decision::frame_identity(input, end, Some(frame))
        .and_then(|framed| {
            let digest = Sha256::digest(decision::framed_identity_payload(&framed));
            admit_replacement(framed, &digest)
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
    section: VerifiedSection<'_>,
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
    section: VerifiedSection<'_>,
    partition: Partition,
) -> Result<i64, FrameValidationError> {
    use super::s02::{
        MAX_SWEEP_ACCOUNTS, MAX_SWEEP_CODEC_BYTES, MAX_SWEEP_COVERAGE, MAX_SWEEP_OPERATIONS,
        MAX_SWEEP_REGIONS, MAX_SWEEP_SERVICES,
    };
    let invalid = |_| FrameValidationError::InvalidPayload;
    let partition_code = match partition {
        Partition::Aws => 0,
        Partition::AwsCn => 1,
        Partition::AwsUsGov => 2,
    };
    let mut decoder = minicbor::Decoder::new(section.bytes);
    if section.bytes.len() > MAX_SWEEP_CODEC_BYTES
        || decoder.array().map_err(invalid)? != Some(12)
        || decoder.u32().map_err(invalid)? != 1
        || decoder.u8().map_err(invalid)? != partition_code
    {
        return Err(FrameValidationError::InvalidPayload);
    }
    let axes = [
        sweep_axis(&mut decoder, MAX_SWEEP_ACCOUNTS, AccountId::is_valid)?,
        sweep_axis(&mut decoder, MAX_SWEEP_REGIONS, |region| {
            partition::validate_region(partition, region).is_ok()
        })?,
        sweep_axis(&mut decoder, MAX_SWEEP_SERVICES, ServiceId::is_valid)?,
        sweep_axis(&mut decoder, MAX_SWEEP_OPERATIONS, OperationId::is_valid)?,
    ];
    let mode = decoder.u8().map_err(invalid)?;
    let start = decoder.i64().map_err(invalid)?;
    let end = decoder.i64().map_err(invalid)?;
    let completion = decoder.u8().map_err(invalid)?;
    if mode > 1
        || start < 0
        || end < start
        || completion > 1
        || !ResourceId::is_valid(decoder.str().map_err(invalid)?)
    {
        return Err(FrameValidationError::InvalidPayload);
    }
    let count = sweep_count(&mut decoder, MAX_SWEEP_COVERAGE)?;
    validate_sweep_coverage(&mut decoder, &axes, count, completion == 0)?;
    if decoder.position() != section.bytes.len() {
        return Err(FrameValidationError::InvalidPayload);
    }
    validate_frame_count(section, count)?;
    Ok(end)
}

fn sweep_count(
    decoder: &mut minicbor::Decoder<'_>,
    maximum: usize,
) -> Result<usize, FrameValidationError> {
    let count = decoder
        .array()
        .map_err(|_| FrameValidationError::InvalidPayload)?
        .and_then(|count| usize::try_from(count).ok())
        .ok_or(FrameValidationError::InvalidPayload)?;
    if count > maximum || count > decoder.input().len().saturating_sub(decoder.position()) {
        return Err(FrameValidationError::InvalidPayload);
    }
    Ok(count)
}

fn sweep_axis<'a>(
    decoder: &mut minicbor::Decoder<'a>,
    maximum: usize,
    valid: impl Fn(&str) -> bool,
) -> Result<Vec<&'a str>, FrameValidationError> {
    let count = sweep_count(decoder, maximum)?;
    if count == 0 {
        return Err(FrameValidationError::InvalidPayload);
    }
    let mut values = Vec::new();
    values
        .try_reserve_exact(count)
        .map_err(|_| FrameValidationError::SizeLimit)?;
    for _ in 0..count {
        let value = decoder
            .str()
            .map_err(|_| FrameValidationError::InvalidPayload)?;
        if !valid(value) || values.last().is_some_and(|&previous| previous >= value) {
            return Err(FrameValidationError::InvalidPayload);
        }
        values.push(value);
    }
    Ok(values)
}

fn validate_sweep_coverage(
    decoder: &mut minicbor::Decoder<'_>,
    axes: &[Vec<&str>; 4],
    count: usize,
    complete: bool,
) -> Result<(), FrameValidationError> {
    let invalid = |_| FrameValidationError::InvalidPayload;
    if complete
        && axes
            .iter()
            .try_fold(1_usize, |size, axis| size.checked_mul(axis.len()))
            != Some(count)
    {
        return Err(FrameValidationError::InvalidPayload);
    }
    let mut previous = None;
    for _ in 0..count {
        if decoder.array().map_err(invalid)? != Some(5) {
            return Err(FrameValidationError::InvalidPayload);
        }
        let key = [
            decoder.str().map_err(invalid)?,
            decoder.str().map_err(invalid)?,
            decoder.str().map_err(invalid)?,
            decoder.str().map_err(invalid)?,
        ];
        let outcome = decoder.u8().map_err(invalid)?;
        if outcome > 5
            || (complete && outcome != 0)
            || previous.is_some_and(|previous| previous >= key)
            || axes
                .iter()
                .zip(key)
                .any(|(axis, value)| axis.binary_search(&value).is_err())
        {
            return Err(FrameValidationError::InvalidPayload);
        }
        previous = Some(key);
    }
    Ok(())
}

pub(super) fn validate_identity(
    bytes: &[u8],
) -> Result<SnapshotIdentity<'_>, FrameValidationError> {
    snapshot_identity(decision::read_identity(bytes).ok_or(FrameValidationError::InvalidPayload)?)
}

fn reader_partition(partition: decision::ReaderPartition) -> Partition {
    match partition {
        decision::ReaderPartition::Aws => Partition::Aws,
        decision::ReaderPartition::AwsCn => Partition::AwsCn,
        decision::ReaderPartition::AwsUsGov => Partition::AwsUsGov,
    }
}

fn snapshot_identity(
    identity: decision::ReaderIdentity<'_>,
) -> Result<SnapshotIdentity<'_>, FrameValidationError> {
    Ok(SnapshotIdentity {
        partition: reader_partition(identity.partition),
        catalog_digest: identity
            .catalog_digest
            .try_into()
            .map_err(|_| FrameValidationError::InvalidPayload)?,
    })
}

fn validate_frame_count(
    section: VerifiedSection<'_>,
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

fn validate_record_list<'a>(
    section: VerifiedSection<'a>,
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
            if keys.len() == keys.capacity() {
                let remaining = capacity.saturating_sub(keys.len());
                keys.try_reserve_exact(remaining.min(keys.len().max(16)))
                    .map_err(|_| FrameValidationError::SizeLimit)?;
            }
            keys.push(key);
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

fn baseline_profile(path: &Path) -> io::Result<Option<(u8, decision::ReaderPartition, File)>> {
    use std::io::Read;
    let mut options = File::options();
    options.read(true);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    let mut file = match options.open(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "snapshot is not a regular file",
        ));
    }
    #[cfg(target_os = "linux")]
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
    use sha2::{Digest, Sha256};
    use std::io::{Read, Seek, SeekFrom};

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
    let section = read_typed_frame(file, *identity, &mut scratch)?;
    validate_frame_count(section, 1).map_err(invalid_baseline)?;
    let partition = decision::read_identity(section.bytes)
        .ok_or_else(|| invalid_baseline(FrameValidationError::InvalidPayload))?
        .partition;
    let mut buffer = [0_u8; 16 * 1024];
    for frame in directory.frames() {
        match frame.kind {
            SectionKind::Identity => continue,
            kind if opaque_section(kind, required) => {
                file.seek(SeekFrom::Start(frame.offset))?;
                let mut remaining = usize::try_from(frame.length).map_err(io::Error::other)?;
                let mut hasher = Sha256::new();
                while remaining != 0 {
                    let n = remaining.min(buffer.len());
                    let chunk = buffer.get_mut(..n).ok_or(io::ErrorKind::InvalidData)?;
                    file.read_exact(chunk)?;
                    hasher.update(&*chunk);
                    remaining = remaining.saturating_sub(n);
                }
                let digest: [u8; 32] = hasher.finalize().into();
                if digest != frame.digest {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            }
            _ => {
                let section = read_typed_frame(file, *frame, &mut scratch)?;
                validate_typed_section(section, reader_partition(partition))
                    .map_err(invalid_baseline)?;
            }
        }
    }
    Ok(partition)
}

fn read_typed_frame<'a>(
    file: &mut File,
    frame: SectionFrame,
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
    let digest: [u8; 32] = Sha256::digest(&*scratch).into();
    if digest != frame.digest {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(VerifiedSection {
        frame,
        bytes: scratch,
    })
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
fn destination_parent(destination: &Path) -> &Path {
    match destination.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

#[cfg(target_os = "linux")]
fn open_directory(destination: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let directory = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY)
        .open(destination_parent(destination))?;
    require_publisher_control(&directory.metadata()?)?;
    Ok(directory)
}

#[cfg(not(target_os = "linux"))]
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
    #[cfg(not(target_os = "linux"))]
    {
        let _ = destination;
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(unix)]
fn private_mode(file: &File) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn private_mode(_: &File) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "private snapshot permissions unavailable",
    ))
}
