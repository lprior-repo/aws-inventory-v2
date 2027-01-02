use crate::snapshot::{
    SnapshotIdentity,
    snap::{self, SnapshotError},
};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

#[path = "h05/decision.rs"]
pub(super) mod decision;
#[cfg(inventory_verus)]
#[path = "../../../../proofaiq06.rs"]
mod proofaiq06;
#[path = "h05/selector.rs"]
pub(super) mod selector;
#[cfg(inventory_verus)]
#[path = "h05/verus_proofs.rs"]
mod verus_proofs;

use selector::{select_as_of_snapshot, selected_snapshot_record};

pub const MAX_HISTORY_SNAPSHOTS: usize = 16_384;

pub const MAX_HISTORY_INPUT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_FIXED_OFFSET_SECONDS: i32 = 50_400;
const MAX_SNAPSHOT_FILE_BYTES: u64 = 268_435_456;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(u64);

impl SnapshotId {
    pub fn new(value: u64) -> Result<Self, HistoryError> {
        if value == 0 {
            return Err(HistoryError::InvalidSnapshotId);
        }
        Ok(Self(value))
    }

    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Debug)]
struct IndexedFile {
    path: PathBuf,
    sha256: [u8; 32],
    file_len: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedOffset {
    seconds_east_of_utc: i32,
}

impl FixedOffset {
    pub fn new(seconds_east_of_utc: i32) -> Result<Self, HistoryError> {
        if !(-MAX_FIXED_OFFSET_SECONDS..=MAX_FIXED_OFFSET_SECONDS).contains(&seconds_east_of_utc) {
            return Err(HistoryError::InvalidTimeZoneOffset);
        }
        Ok(Self {
            seconds_east_of_utc,
        })
    }

    #[must_use]
    pub const fn seconds_east_of_utc(self) -> i32 {
        self.seconds_east_of_utc
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct HistoryPolicy {
        timezone: FixedOffset => const_take,
        retention_start_utc_ms: i64 => const_take,
    }
}

impl HistoryPolicy {
    pub fn new(timezone: FixedOffset, retention_start_local_ms: i64) -> Result<Self, HistoryError> {
        Ok(Self {
            timezone,
            retention_start_utc_ms: local_to_utc(retention_start_local_ms, timezone)?,
        })
    }

    pub fn from_utc(
        timezone: FixedOffset,
        retention_start_utc_ms: i64,
    ) -> Result<Self, HistoryError> {
        if retention_start_utc_ms < 0 {
            return Err(HistoryError::InvalidTimestamp);
        }
        Ok(Self {
            timezone,
            retention_start_utc_ms,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HistoryFileInput<'a> {
    pub id: SnapshotId,
    pub path: &'a Path,
}

#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    #[error("snapshot identifier must be nonzero")]
    InvalidSnapshotId,
    #[error("snapshot identifiers must be unique")]
    DuplicateSnapshotId(SnapshotId),
    #[error("snapshot file digests must be unique")]
    DuplicateSnapshotDigest,
    #[error("history index exceeds its snapshot limit")]
    TooManySnapshots,
    #[error("history inputs exceed their aggregate byte limit")]
    HistoryInputBytesExceeded,
    #[error("fixed time-zone offset must be within fourteen hours of UTC")]
    InvalidTimeZoneOffset,
    #[error("timestamp must be nonnegative")]
    InvalidTimestamp,
    #[error("timestamp conversion overflowed")]
    TimestampOverflow,
    #[error("as-of time precedes the retained history boundary")]
    BeforeRetentionBoundary,
    #[error("snapshot file changed after index construction")]
    FileDigestMismatch,
    #[error("history index allocation failed")]
    Allocation,
    #[error("history index contains an invalid file reference")]
    InvalidIndexReference,
    #[error("snapshot file I/O failed: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Snapshot(#[from] SnapshotError),
}

#[derive(Debug)]
pub struct HistoryIndex {
    policy: HistoryPolicy,
    snapshots: Vec<(u64, i64, usize)>,
    files: Vec<IndexedFile>,
}

record! {
    #[derive(Clone, Copy)]
    pub struct SnapshotSelection<'index> {
        id: SnapshotId => const_value,
        created_at_ms: i64 => const_value,
        file: &'index IndexedFile,
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SnapshotMetadata {
        id: SnapshotId => const_take,
        created_at_ms: i64 => const_take,
    }
}

impl std::fmt::Debug for SnapshotSelection<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SnapshotSelection")
            .field("id", &self.id)
            .field("created_at_ms", &self.created_at_ms)
            .finish()
    }
}

impl HistoryIndex {
    pub fn build(
        expected: &SnapshotIdentity<'_>,
        policy: HistoryPolicy,
        inputs: &[HistoryFileInput<'_>],
    ) -> Result<Self, HistoryError> {
        validate_input_count(inputs)?;
        validate_unique_ids(inputs)?;
        let mut preflight = crate::try_vec_exact(inputs.len(), HistoryError::Allocation)?;
        let total_bytes = inputs.iter().try_fold(0_u64, |total, input| {
            let stamp = FileStamp::observe(input.path)?;
            let length = stamp.length;
            preflight.push(stamp);
            total
                .checked_add(length)
                .filter(|bytes| *bytes <= MAX_HISTORY_INPUT_BYTES)
                .ok_or(HistoryError::HistoryInputBytesExceeded)
        })?;
        let mut snapshots = crate::try_vec_exact(inputs.len(), HistoryError::Allocation)?;
        let mut files = crate::try_vec_exact(inputs.len(), HistoryError::Allocation)?;
        let mut consumed_bytes = 0_u64;
        for (input, observed) in inputs.iter().zip(preflight) {
            let remaining_bytes = total_bytes
                .checked_sub(consumed_bytes)
                .ok_or(HistoryError::HistoryInputBytesExceeded)?;
            let slot = files.len();
            let (record, file) = index_file(expected, input, &observed, remaining_bytes, slot)?;
            consumed_bytes = consumed_bytes
                .checked_add(file.file_len)
                .ok_or(HistoryError::HistoryInputBytesExceeded)?;
            snapshots.push(record);
            files.push(file);
        }
        reject_duplicate_digests(&files)?;
        snapshots.sort_unstable_by_key(|record| (record.1, record.0));
        Ok(Self {
            policy,
            snapshots,
            files,
        })
    }

    #[must_use]
    pub const fn policy(&self) -> HistoryPolicy {
        self.policy
    }

    pub fn snapshots(
        &self,
    ) -> impl DoubleEndedIterator<Item = SnapshotMetadata> + ExactSizeIterator + '_ {
        self.snapshots
            .iter()
            .map(decision::metadata_entry)
            .map(|(id, created_at_ms)| SnapshotMetadata {
                id: SnapshotId(id),
                created_at_ms,
            })
    }

    pub fn with_snapshot_id<T>(
        &self,
        expected: &SnapshotIdentity<'_>,
        id: SnapshotId,
        consume: impl FnOnce(SnapshotId, &snap::Snapshot<'_>) -> T,
    ) -> Result<Option<T>, HistoryError> {
        self.with_snapshot_id_bytes(expected, id, |snapshot_id, snapshot, _| {
            consume(snapshot_id, snapshot)
        })
    }

    pub fn with_snapshot_id_bytes<T>(
        &self,
        expected: &SnapshotIdentity<'_>,
        id: SnapshotId,
        consume: impl FnOnce(SnapshotId, &snap::Snapshot<'_>, &[u8]) -> T,
    ) -> Result<Option<T>, HistoryError> {
        let Some((_, created_at_ms, file_slot)) =
            decision::find_snapshot_record(&self.snapshots, id.value())
        else {
            return Ok(None);
        };
        let file = self
            .files
            .get(file_slot)
            .ok_or(HistoryError::InvalidIndexReference)?;
        consume_indexed_snapshot(expected, id, created_at_ms, file, consume).map(Some)
    }

    pub fn as_of(
        &self,
        local_timestamp_ms: i64,
    ) -> Result<Option<SnapshotSelection<'_>>, HistoryError> {
        let Some(selected) = self.select_as_of(local_timestamp_ms)? else {
            return Ok(None);
        };
        verify_indexed_file_digest(selected.file)?;
        Ok(Some(selected))
    }

    fn select_as_of(
        &self,
        local_timestamp_ms: i64,
    ) -> Result<Option<SnapshotSelection<'_>>, HistoryError> {
        let timestamp_utc_ms = local_to_utc(local_timestamp_ms, self.policy.timezone)?;
        if timestamp_utc_ms < self.policy.retention_start_utc_ms {
            return Err(HistoryError::BeforeRetentionBoundary);
        }
        let selected_index = select_as_of_snapshot(
            &self.snapshots,
            self.files.len(),
            timestamp_utc_ms,
            self.policy.retention_start_utc_ms,
        );
        match selected_snapshot_record(&self.snapshots, selected_index) {
            Some((id, created_at_ms, file_slot)) => {
                let file = self
                    .files
                    .get(file_slot)
                    .ok_or(HistoryError::InvalidIndexReference)?;
                Ok(Some(SnapshotSelection {
                    id: SnapshotId(id),
                    created_at_ms,
                    file,
                }))
            }
            None => Ok(None),
        }
    }

    pub fn with_as_of<T>(
        &self,
        expected: &SnapshotIdentity<'_>,
        local_timestamp_ms: i64,
        consume: impl FnOnce(SnapshotId, &snap::Snapshot<'_>) -> T,
    ) -> Result<Option<T>, HistoryError> {
        self.with_as_of_bytes(expected, local_timestamp_ms, |snapshot_id, snapshot, _| {
            consume(snapshot_id, snapshot)
        })
    }

    pub fn with_as_of_bytes<T>(
        &self,
        expected: &SnapshotIdentity<'_>,
        local_timestamp_ms: i64,
        consume: impl FnOnce(SnapshotId, &snap::Snapshot<'_>, &[u8]) -> T,
    ) -> Result<Option<T>, HistoryError> {
        let Some(selected) = self.select_as_of(local_timestamp_ms)? else {
            return Ok(None);
        };
        let value = consume_indexed_snapshot(
            expected,
            selected.id,
            selected.created_at_ms,
            selected.file,
            consume,
        )?;
        Ok(Some(value))
    }
}

fn consume_indexed_snapshot<T>(
    expected: &SnapshotIdentity<'_>,
    id: SnapshotId,
    created_at_ms: i64,
    file: &IndexedFile,
    consume: impl FnOnce(SnapshotId, &snap::Snapshot<'_>, &[u8]) -> T,
) -> Result<T, HistoryError> {
    let bytes = read_indexed_file(file)?;
    let observed_digest: [u8; 32] = Sha256::digest(&bytes).into();
    let snapshot = snap::open(expected, &bytes)?;
    if !decision::indexed_payload_matches(
        &file.sha256,
        &observed_digest,
        created_at_ms,
        snapshot.finished_at_ms(),
    ) {
        return Err(HistoryError::FileDigestMismatch);
    }
    Ok(consume(id, &snapshot, bytes.as_slice()))
}

fn validate_input_count(inputs: &[HistoryFileInput<'_>]) -> Result<(), HistoryError> {
    if inputs.len() > MAX_HISTORY_SNAPSHOTS {
        return Err(HistoryError::TooManySnapshots);
    }
    Ok(())
}

fn validate_unique_ids(inputs: &[HistoryFileInput<'_>]) -> Result<(), HistoryError> {
    let mut ids = crate::try_vec_exact(inputs.len(), HistoryError::Allocation)?;
    ids.extend(inputs.iter().map(|input| input.id));
    ids.sort_unstable();
    if let Some(pair) = ids.windows(2).find(|pair| {
        pair.first()
            .zip(pair.get(1))
            .is_some_and(|(left, right)| left == right)
    }) && let Some(id) = pair.first()
    {
        return Err(HistoryError::DuplicateSnapshotId(*id));
    }
    Ok(())
}

fn validate_file_metadata(metadata: &std::fs::Metadata) -> Result<(), HistoryError> {
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "snapshot path is not a regular file",
        )
        .into());
    }
    if metadata.len() > MAX_SNAPSHOT_FILE_BYTES {
        return Err(SnapshotError::FileSize.into());
    }
    Ok(())
}

struct FileStamp {
    length: u64,
    #[cfg(unix)]
    identity: (u64, u64),
    #[cfg(windows)]
    identity: inventory_windows::FileId,
}

impl FileStamp {
    fn observe(path: &Path) -> Result<Self, HistoryError> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        let metadata = std::fs::symlink_metadata(path)?;
        validate_file_metadata(&metadata)?;
        Ok(Self {
            length: metadata.len(),
            #[cfg(unix)]
            identity: (metadata.dev(), metadata.ino()),
            #[cfg(windows)]
            identity: inventory_windows::file_id(&open_snapshot_file(path)?)?,
        })
    }

    fn verify(&self, file: &File) -> Result<(), HistoryError> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        let metadata = file.metadata()?;
        if metadata.len() != self.length {
            return Err(HistoryError::FileDigestMismatch);
        }
        #[cfg(unix)]
        if self.identity != (metadata.dev(), metadata.ino()) {
            return Err(HistoryError::FileDigestMismatch);
        }
        #[cfg(windows)]
        if !self.identity.same_file(&inventory_windows::file_id(file)?) {
            return Err(HistoryError::FileDigestMismatch);
        }
        Ok(())
    }
}

fn index_file(
    expected: &SnapshotIdentity<'_>,
    input: &HistoryFileInput<'_>,
    observed: &FileStamp,
    aggregate_limit: u64,
    file_slot: usize,
) -> Result<((u64, i64, usize), IndexedFile), HistoryError> {
    let path = std::path::absolute(input.path)?;
    let mut file = open_snapshot_file(&path)?;
    observed.verify(&file)?;
    let bytes = read_bounded(&mut file, aggregate_limit)?;
    let sha256 = Sha256::digest(&bytes).into();
    let file_len = u64::try_from(bytes.len()).map_err(|_| SnapshotError::FileSize)?;
    let snapshot = snap::open(expected, &bytes)?;
    Ok((
        (input.id.value(), snapshot.finished_at_ms(), file_slot),
        IndexedFile {
            path,
            sha256,
            file_len,
        },
    ))
}

fn open_snapshot_file(path: &Path) -> Result<File, HistoryError> {
    let file = crate::input_file::open_leaf(path)?;
    validate_file_metadata(&file.metadata()?)?;
    Ok(file)
}

fn read_bounded(file: &mut File, aggregate_limit: u64) -> Result<Vec<u8>, HistoryError> {
    let length = file.metadata()?.len();
    let limit = aggregate_limit.min(MAX_SNAPSHOT_FILE_BYTES);
    if length > limit {
        return Err(HistoryError::HistoryInputBytesExceeded);
    }
    let mut bytes = Vec::new();
    let mut reader = file.take(limit.saturating_add(1));
    let mut chunk = [0_u8; 8_192];
    let mut pending = NonZeroUsize::new(reader.read(&mut chunk)?);
    while let Some(nonzero) = pending {
        let read = nonzero.get();
        let next_len = bytes
            .len()
            .checked_add(read)
            .ok_or(HistoryError::HistoryInputBytesExceeded)?;
        let next_len_u64 =
            u64::try_from(next_len).map_err(|_| HistoryError::HistoryInputBytesExceeded)?;
        if next_len_u64 > limit {
            return Err(HistoryError::HistoryInputBytesExceeded);
        }
        bytes
            .try_reserve(read)
            .map_err(|_| HistoryError::Allocation)?;
        bytes.extend_from_slice(chunk.get(..read).ok_or(HistoryError::Allocation)?);
        pending = NonZeroUsize::new(reader.read(&mut chunk)?);
    }
    if u64::try_from(bytes.len()).map_err(|_| SnapshotError::FileSize)? != length {
        return Err(HistoryError::FileDigestMismatch);
    }
    Ok(bytes)
}

fn read_indexed_file(snapshot: &IndexedFile) -> Result<Vec<u8>, HistoryError> {
    let mut file = open_snapshot_file(&snapshot.path)?;
    let metadata = file.metadata()?;
    validate_file_metadata(&metadata)?;
    read_bounded(&mut file, snapshot.file_len)
}
fn verify_indexed_file_digest(snapshot: &IndexedFile) -> Result<(), HistoryError> {
    let file = open_snapshot_file(&snapshot.path)?;
    let metadata = file.metadata()?;
    validate_file_metadata(&metadata)?;
    if metadata.len() != snapshot.file_len {
        return Err(HistoryError::FileDigestMismatch);
    }
    let mut reader = file.take(snapshot.file_len.saturating_add(1));
    let mut hasher = Sha256::new();
    let mut bytes_read = 0_u64;
    let mut chunk = [0_u8; 8_192];
    let mut pending = NonZeroUsize::new(reader.read(&mut chunk)?);
    while let Some(nonzero) = pending {
        let read = nonzero.get();
        bytes_read = bytes_read
            .checked_add(u64::try_from(read).map_err(|_| SnapshotError::FileSize)?)
            .ok_or(HistoryError::HistoryInputBytesExceeded)?;
        if bytes_read > snapshot.file_len {
            return Err(HistoryError::FileDigestMismatch);
        }
        let bytes = chunk.get(..read).ok_or(HistoryError::FileDigestMismatch)?;
        hasher.update(bytes);
        pending = NonZeroUsize::new(reader.read(&mut chunk)?);
    }
    if bytes_read != snapshot.file_len || reader.get_ref().metadata()?.len() != snapshot.file_len {
        return Err(HistoryError::FileDigestMismatch);
    }
    let observed_digest: [u8; 32] = hasher.finalize().into();
    if !decision::digest_matches(&snapshot.sha256, &observed_digest) {
        return Err(HistoryError::FileDigestMismatch);
    }
    Ok(())
}

fn reject_duplicate_digests(snapshots: &[IndexedFile]) -> Result<(), HistoryError> {
    let mut digests = crate::try_vec_exact(snapshots.len(), HistoryError::Allocation)?;
    digests.extend(snapshots.iter().map(|snapshot| snapshot.sha256));
    digests.sort_unstable();
    if digests.windows(2).any(|pair| pair.first() == pair.get(1)) {
        return Err(HistoryError::DuplicateSnapshotDigest);
    }
    Ok(())
}

fn local_to_utc(local_timestamp_ms: i64, timezone: FixedOffset) -> Result<i64, HistoryError> {
    if local_timestamp_ms < 0 {
        return Err(HistoryError::InvalidTimestamp);
    }
    let offset_ms = i64::from(timezone.seconds_east_of_utc)
        .checked_mul(1_000)
        .ok_or(HistoryError::TimestampOverflow)?;
    let utc_timestamp_ms = local_timestamp_ms
        .checked_sub(offset_ms)
        .ok_or(HistoryError::TimestampOverflow)?;
    if utc_timestamp_ms < 0 {
        return Err(HistoryError::InvalidTimestamp);
    }
    Ok(utc_timestamp_ms)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn substituted_leaf_after_preflight_fails_before_snapshot_decode() -> Result<(), HistoryError> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("history.snap");
        let original = dir.path().join("original.snap");
        std::fs::write(&path, b"before")?;
        let observed = FileStamp::observe(&path)?;
        let identity = SnapshotIdentity {
            partition: inventory_fleet_core::Partition::Aws,
            catalog_digest: &[0; 32],
        };
        let input = HistoryFileInput {
            id: SnapshotId::new(1)?,
            path: &path,
        };
        std::fs::rename(&path, &original)?;
        std::os::unix::fs::symlink(&original, &path)?;
        assert!(matches!(
            index_file(&identity, &input, &observed, 6, 0),
            Err(HistoryError::Io(_))
        ));
        std::fs::remove_file(&path)?;
        std::fs::write(&path, b"second")?;
        assert!(matches!(
            index_file(&identity, &input, &observed, 6, 0),
            Err(HistoryError::FileDigestMismatch)
        ));
        Ok(())
    }
}
