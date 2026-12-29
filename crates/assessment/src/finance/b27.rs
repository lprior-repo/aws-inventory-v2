use crate::finance::bill::verified_checksum::VerifiedShardChecksum;
use crate::finance::bill::{
    BillError, BillFile, BillReconciliation, BillSourceIdentity, BillTotal, reconcile_bill,
};
mod cost;
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::finance::cur_line::BillingPeriod;
use crate::finance::cur2_adapter::{
    Cur2AdapterError, Cur2CostColumn, Cur2CostEvidence, Cur2CostRowEvidence, Cur2CostShardEvidence,
    Cur2ExportRow,
};
use crate::prices::p01::Money;
use parquet::basic::Compression;
use parquet::file::metadata::RowGroupMetaData;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::record::{Field, Row};
use sha2::{Digest, Sha256};
use std::fs::{self, File, Metadata};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path};
use thiserror::Error;

pub const MAX_CUR2_MANIFEST_BYTES: usize = 2_097_152;
pub const MAX_CUR2_SHARDS: usize = 2;
pub const MAX_CUR2_MANIFEST_ENTRIES: usize = 64;
pub const MAX_CUR2_SHARD_BYTES: u64 = 268_435_456;
pub const MAX_CUR2_TOTAL_BYTES: u64 = 536_870_912;
pub const MAX_CUR2_ROW_GROUP_BYTES: u64 = 16_777_216;
pub const MAX_CUR2_ROWS: usize = 100_000;
pub const MAX_CUR2_ROW_GROUPS: usize = 4096;
pub const MAX_CUR2_COLUMNS: usize = 256;
pub const MAX_CUR2_FIELD_BYTES: usize = 4096;
pub const MAX_CUR2_PARTITION_BYTES: usize = 4096;

const MANIFEST_FORMAT_VERSION: u8 = 1;
const MANIFEST_DOMAIN: &[u8] = b"inventory-assessment-cur2-shard-v1";
const CUR2_REQUIRED_COLUMNS: &[&str] = &[
    "bill_billing_period_start_date",
    "bill_payer_account_id",
    "line_item_line_item_type",
    "line_item_usage_account_id",
    "line_item_usage_start_date",
    "line_item_usage_end_date",
    "line_item_usage_amount",
    "line_item_currency_code",
    "line_item_usage_type",
    "product_servicecode",
    "product_region",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cur2Coverage {
    CompleteProvisional,
    MixedCostBasis,
    IncompleteMissingShard,
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Cur2ReadResult {
        coverage: Cur2Coverage => const_value,
        loaded_shards: Vec<LoadedShard> => borrow &[LoadedShard],
        ledger: Option<Cur2Ledger>,
        cost_evidence: Option<Cur2CostEvidence>,
    }
}

impl Cur2ReadResult {
    pub const fn ledger(&self) -> Option<&Cur2Ledger> {
        self.ledger.as_ref()
    }
    pub const fn cost_evidence(&self) -> Option<&Cur2CostEvidence> {
        self.cost_evidence.as_ref()
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct LoadedShard {
        partition: String => borrow &str,
        sha256: [u8; 32] => const_value,
        row_count: usize => const_value,
        selected_cost_column: Cur2CostColumn => const_value,
        has_net_unblended_cost: bool => const_value,
        has_unblended_cost: bool => const_value,
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Cur2Ledger {
        status: Cur2EvidenceStatus => const_value,
        file_count: usize => const_value,
        line_count: usize => const_value,
        source_checksums: Vec<[u8; 32]> => borrow &[[u8; 32]],
        totals: Vec<Cur2Total> => borrow &[Cur2Total],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cur2EvidenceStatus {
    ProvisionalManifestMatched,
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Cur2Total {
        payer_account: String,
        usage_account: Option<String>,
        region: String => borrow &str,
        service: String => borrow &str,
        usage: String => borrow &str,
        period: String => borrow &str,
        currency: [u8; 3] => const_value,
        resource_id: Option<String>,
        charges: i128 => const_value,
        credits: i128 => const_value,
        net: i128 => const_value,
    }
}

impl Cur2Total {
    pub fn payer_account(&self) -> &str {
        &self.payer_account
    }
    pub fn usage_account(&self) -> Option<&str> {
        self.usage_account.as_deref()
    }
    pub fn resource_id(&self) -> Option<&str> {
        self.resource_id.as_deref()
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct CurManifest {
        period: String,
        version: u32 => const_value,
        expected_shards: usize => const_value,
        shards: Vec<ManifestShard>,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ManifestShard {
    partition: String,
    path: String,
    sha256: [u8; 32],
    byte_len: u64,
    version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadBounds {
    max_shards: usize,
    max_shard_bytes: u64,
    max_total_bytes: u64,
    max_rows: usize,
    max_row_groups: usize,
    max_columns: usize,
    max_row_group_bytes: u64,
}

impl ReadBounds {
    pub const fn standard() -> Self {
        Self {
            max_shards: MAX_CUR2_SHARDS,
            max_shard_bytes: MAX_CUR2_SHARD_BYTES,
            max_total_bytes: MAX_CUR2_TOTAL_BYTES,
            max_rows: MAX_CUR2_ROWS,
            max_row_groups: MAX_CUR2_ROW_GROUPS,
            max_columns: MAX_CUR2_COLUMNS,
            max_row_group_bytes: MAX_CUR2_ROW_GROUP_BYTES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum ReadPlanError {
    #[error("CUR manifest exceeds the byte limit")]
    ManifestTooLarge,
    #[error("CUR manifest is malformed or uses an unsupported version")]
    InvalidManifest,
    #[error("CUR manifest billing period does not match the requested period")]
    PeriodMismatch,
    #[error("CUR manifest contains duplicate or invalid partitions")]
    InvalidPartitions,
    #[error("CUR manifest has more selected shards than the read budget")]
    TooManyShards,
    #[error("CUR manifest or shard path is not a safe relative path")]
    InvalidPath,
    #[error("CUR shard size or aggregate size exceeds the read budget")]
    SizeLimit,
    #[error("CUR shard is missing or is not a regular file")]
    MissingShard,
    #[error("CUR shard byte length differs from its manifest")]
    LengthMismatch,
    #[error("CUR shard checksum does not match its pinned manifest digest")]
    ChecksumMismatch,
    #[error("CUR Parquet schema is not the supported flat CUR 2.0 schema")]
    SchemaMismatch,
    #[error("CUR Parquet reader rejected the file or codec")]
    Parquet,
    #[error("CUR Parquet row or row-group budget exceeded")]
    RowLimit,
    #[error("CUR Parquet record contains invalid or oversized field data")]
    InvalidRecord,
    #[error("CUR manifest and shard billing periods disagree")]
    RowPeriodMismatch,
    #[error("CUR2 adapter rejected the decoded record: {0}")]
    Cur2Adapter(#[from] Cur2AdapterError),
    #[error("could not allocate bounded CUR reader storage")]
    AllocationFailure,
    #[error("CUR source identity or amount overflowed")]
    Arithmetic,
    #[error("CUR ledger rejected duplicate, incomplete, or inconsistent source data")]
    LedgerValidation,
    #[error("local CUR read failed")]
    Io,
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ReadPlan {
        period: String,
        expected_shards: usize => const_value,
        shards: Vec<ManifestShard>,
        missing_shards: usize => const_value,
        bounds: ReadBounds,
    }
}

impl CurManifest {
    pub fn parse(bytes: &[u8]) -> Result<Self, ReadPlanError> {
        if bytes.len() > MAX_CUR2_MANIFEST_BYTES {
            return Err(ReadPlanError::ManifestTooLarge);
        }
        let mut deserializer = serde_json::Deserializer::from_slice(bytes);
        let manifest: CurManifest = serde::Deserialize::deserialize(&mut deserializer)
            .map_err(|_| ReadPlanError::InvalidManifest)?;
        deserializer
            .end()
            .map_err(|_| ReadPlanError::InvalidManifest)?;
        validate_manifest(&manifest)?;
        Ok(manifest)
    }

    pub fn billing_period(&self) -> &str {
        &self.period
    }
    pub fn shard_count(&self) -> usize {
        self.shards.len()
    }
}

impl<'de> serde::Deserialize<'de> for CurManifest {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Document {
            format_version: u8,
            billing_period: String,
            current_version: u32,
            expected_shards: usize,
            shards: Vec<ShardDocument>,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct ShardDocument {
            partition: String,
            path: String,
            sha256: String,
            bytes: u64,
            version: u32,
        }
        let raw = <Document as serde::Deserialize>::deserialize(deserializer)?;
        if raw.format_version != MANIFEST_FORMAT_VERSION {
            return Err(serde::de::Error::custom("unsupported CUR manifest version"));
        }
        if raw.shards.len() > MAX_CUR2_MANIFEST_ENTRIES {
            return Err(serde::de::Error::custom("too many CUR shard entries"));
        }
        let shards = raw
            .shards
            .into_iter()
            .map(|shard| {
                if shard.sha256.len() != 64 {
                    return Err(serde::de::Error::custom("invalid SHA-256"));
                }
                let sha256 = decision::decode_sha256(&shard.sha256)
                    .ok_or_else(|| serde::de::Error::custom("invalid SHA-256"))?;
                Ok(ManifestShard {
                    partition: shard.partition,
                    path: shard.path,
                    sha256,
                    byte_len: shard.bytes,
                    version: shard.version,
                })
            })
            .collect::<Result<Vec<_>, D::Error>>()?;
        Ok(Self {
            period: raw.billing_period,
            version: raw.current_version,
            expected_shards: raw.expected_shards,
            shards,
        })
    }
}

fn validate_manifest(manifest: &CurManifest) -> Result<(), ReadPlanError> {
    BillingPeriod::parse(&manifest.period).map_err(|_| ReadPlanError::InvalidManifest)?;
    if manifest.version == 0
        || manifest.expected_shards == 0
        || manifest.expected_shards > MAX_CUR2_SHARDS
        || manifest.shards.len() > MAX_CUR2_MANIFEST_ENTRIES
    {
        return Err(ReadPlanError::InvalidManifest);
    }
    let mut current_count = 0_usize;
    for (index, shard) in manifest.shards.iter().enumerate() {
        if !partition_admitted(&shard.partition) {
            return Err(ReadPlanError::InvalidPartitions);
        }
        if shard.path.len() > MAX_CUR2_PARTITION_BYTES || !safe_relative_path(&shard.path) {
            return Err(ReadPlanError::InvalidPath);
        }
        if shard.byte_len == 0 || shard.version == 0 || shard.version > manifest.version {
            return Err(ReadPlanError::InvalidPartitions);
        }
        if shard.version == manifest.version {
            current_count = current_count
                .checked_add(1)
                .ok_or(ReadPlanError::InvalidPartitions)?;
        }
        if manifest
            .shards
            .iter()
            .skip(index.saturating_add(1))
            .any(|other| {
                other.version == shard.version
                    && (other.partition == shard.partition || other.path == shard.path)
            })
        {
            return Err(ReadPlanError::InvalidPartitions);
        }
    }
    if current_count > manifest.expected_shards {
        return Err(ReadPlanError::InvalidPartitions);
    }
    Ok(())
}

fn partition_admitted(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_CUR2_PARTITION_BYTES
        && !value.chars().any(char::is_control)
}

fn safe_relative_path(value: &str) -> bool {
    let path = Path::new(value);
    !path.as_os_str().is_empty()
        && !path.is_absolute()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

fn bounds_admitted(bounds: ReadBounds) -> bool {
    bounds.max_shards <= MAX_CUR2_SHARDS
        && bounds.max_shard_bytes <= MAX_CUR2_SHARD_BYTES
        && bounds.max_total_bytes <= MAX_CUR2_TOTAL_BYTES
        && bounds.max_rows <= MAX_CUR2_ROWS
        && bounds.max_row_groups <= MAX_CUR2_ROW_GROUPS
        && bounds.max_columns <= MAX_CUR2_COLUMNS
        && bounds.max_row_group_bytes <= MAX_CUR2_ROW_GROUP_BYTES
}

pub fn plan_cur2_read(
    manifest: &CurManifest,
    period: &BillingPeriod<'_>,
    bounds: &ReadBounds,
) -> Result<ReadPlan, ReadPlanError> {
    if !decision::period_matches(manifest.period.as_bytes(), period.as_str().as_bytes()) {
        return Err(ReadPlanError::PeriodMismatch);
    }
    validate_manifest(manifest)?;
    if !bounds_admitted(*bounds) {
        return Err(ReadPlanError::SizeLimit);
    }
    let mut shards =
        crate::try_vec_exact(manifest.expected_shards, ReadPlanError::AllocationFailure)?;
    let mut total = 0_u64;
    for shard in manifest
        .shards
        .iter()
        .filter(|shard| decision::version_is_current(shard.version, manifest.version))
    {
        if shards.len() >= bounds.max_shards {
            return Err(ReadPlanError::TooManyShards);
        }
        if shard.byte_len > bounds.max_shard_bytes {
            return Err(ReadPlanError::SizeLimit);
        }
        total = total
            .checked_add(shard.byte_len)
            .filter(|size| *size <= bounds.max_total_bytes)
            .ok_or(ReadPlanError::SizeLimit)?;
        shards.push(shard.clone());
    }
    let missing_shards = manifest
        .expected_shards
        .checked_sub(shards.len())
        .ok_or(ReadPlanError::InvalidPartitions)?;
    Ok(ReadPlan {
        period: manifest.period.clone(),
        expected_shards: manifest.expected_shards,
        shards,
        missing_shards,
        bounds: *bounds,
    })
}

impl ReadPlan {
    pub fn selected_partitions(&self) -> impl Iterator<Item = &str> {
        self.shards.iter().map(|shard| shard.partition.as_str())
    }
    pub fn billing_period(&self) -> &str {
        &self.period
    }
}

pub fn read_cur2_from_local_manifest(
    root: &Path,
    manifest_path: &Path,
    period: &BillingPeriod<'_>,
    bounds: &ReadBounds,
) -> Result<Cur2ReadResult, ReadPlanError> {
    read_cur2_from_local_manifest_with(root, manifest_path, period, bounds, |_, _| {
        Ok::<(), std::convert::Infallible>(())
    })
    .map(|(result, _)| result)
}

pub fn read_cur2_from_local_manifest_with<T, E>(
    root: &Path,
    manifest_path: &Path,
    period: &BillingPeriod<'_>,
    bounds: &ReadBounds,
    consume: impl for<'id, 'data> FnOnce(
        &BillReconciliation<'id, 'data>,
        &Cur2CostEvidence,
    ) -> Result<T, E>,
) -> Result<(Cur2ReadResult, Option<Result<T, E>>), ReadPlanError> {
    if !safe_relative_path(manifest_path.to_str().ok_or(ReadPlanError::InvalidPath)?) {
        return Err(ReadPlanError::InvalidPath);
    }
    let root = fs::canonicalize(root).map_err(|_| ReadPlanError::Io)?;
    let full_path = root.join(manifest_path);
    let metadata = fs::symlink_metadata(&full_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            ReadPlanError::MissingShard
        } else {
            ReadPlanError::Io
        }
    })?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(ReadPlanError::InvalidPath);
    }
    if metadata.len()
        > u64::try_from(MAX_CUR2_MANIFEST_BYTES).map_err(|_| ReadPlanError::SizeLimit)?
    {
        return Err(ReadPlanError::ManifestTooLarge);
    }
    let canonical = fs::canonicalize(&full_path).map_err(|_| ReadPlanError::Io)?;
    if !canonical.starts_with(&root) {
        return Err(ReadPlanError::InvalidPath);
    }
    let bytes = read_bounded_file(&canonical, &metadata, MAX_CUR2_MANIFEST_BYTES)?;
    let manifest = CurManifest::parse(&bytes)?;
    read_cur2_manifest_with(&root, &manifest, period, bounds, consume)
}

fn read_bounded_file(
    path: &Path,
    expected: &Metadata,
    maximum: usize,
) -> Result<Vec<u8>, ReadPlanError> {
    let mut file = File::open(path).map_err(|_| ReadPlanError::Io)?;
    let opened = file.metadata().map_err(|_| ReadPlanError::Io)?;
    compare_file_identity(expected, &opened)?;
    let expected_len = expected.len();
    let maximum_u64 = u64::try_from(maximum).map_err(|_| ReadPlanError::SizeLimit)?;
    if opened.len() != expected_len || expected_len > maximum_u64 {
        return Err(ReadPlanError::ManifestTooLarge);
    }
    let capacity = usize::try_from(expected_len).map_err(|_| ReadPlanError::ManifestTooLarge)?;
    let mut bytes = crate::try_vec_exact(capacity, ReadPlanError::AllocationFailure)?;
    (&mut file)
        .take(maximum_u64.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| ReadPlanError::Io)?;
    if u64::try_from(bytes.len()).map_err(|_| ReadPlanError::SizeLimit)? != expected_len {
        return Err(ReadPlanError::LengthMismatch);
    }
    let after_read = file.metadata().map_err(|_| ReadPlanError::Io)?;
    compare_file_identity(expected, &after_read)?;
    if after_read.len() != expected_len {
        return Err(ReadPlanError::LengthMismatch);
    }
    Ok(bytes)
}

pub fn read_cur2_manifest_with<T, E>(
    root: &Path,
    manifest: &CurManifest,
    period: &BillingPeriod<'_>,
    bounds: &ReadBounds,
    consume: impl for<'id, 'data> FnOnce(
        &BillReconciliation<'id, 'data>,
        &Cur2CostEvidence,
    ) -> Result<T, E>,
) -> Result<(Cur2ReadResult, Option<Result<T, E>>), ReadPlanError> {
    let plan = plan_cur2_read(manifest, period, bounds)?;
    let root = fs::canonicalize(root).map_err(|_| ReadPlanError::Io)?;
    let mut rows = Vec::<OwnedCur2Row>::new();
    let mut loaded = crate::try_vec_exact(plan.shards.len(), ReadPlanError::AllocationFailure)?;
    let mut verified_checksums =
        crate::try_vec_exact(plan.shards.len(), ReadPlanError::AllocationFailure)?;
    let mut ranges = crate::try_vec_exact(plan.shards.len(), ReadPlanError::AllocationFailure)?;
    let mut observed_bytes = 0_u64;
    let mut observed_row_groups = 0_usize;
    for shard in &plan.shards {
        let canonical = match resolve_shard_path(&root, &shard.path) {
            Ok(path) => path,
            Err(ReadPlanError::MissingShard) => return Ok((incomplete(loaded), None)),
            Err(error) => return Err(error),
        };
        match read_shard(
            &canonical,
            shard,
            &plan,
            &mut rows,
            &mut observed_bytes,
            &mut observed_row_groups,
        ) {
            Ok((loaded_shard, range, verified_checksum)) => {
                ranges.push(range);
                loaded.push(loaded_shard);
                verified_checksums.push(verified_checksum);
            }
            Err(ReadPlanError::MissingShard) => return Ok((incomplete(loaded), None)),
            Err(error) => return Err(error),
        }
    }
    if plan.missing_shards > 0 {
        return Ok((incomplete(loaded), None));
    }
    let owned_exports = build_exports(&rows, &ranges)?;
    let files = ingest_verified_shards(&plan, &loaded, &owned_exports, verified_checksums)?;
    let cost_evidence = cost::build_evidence(&loaded, &ranges, &rows, &files)?;
    if !cost_evidence.rows().is_empty() && cost_evidence.metric().is_none() {
        return Ok((
            Cur2ReadResult {
                coverage: Cur2Coverage::MixedCostBasis,
                loaded_shards: loaded,
                ledger: None,
                cost_evidence: Some(cost_evidence),
            },
            None,
        ));
    }
    let reconciliation = reconcile_bill(&files).map_err(map_ledger_error)?;
    let ledger = own_ledger(&reconciliation)?;
    let consumed = consume(&reconciliation, &cost_evidence);
    Ok((
        Cur2ReadResult {
            coverage: Cur2Coverage::CompleteProvisional,
            loaded_shards: loaded,
            ledger: Some(ledger),
            cost_evidence: Some(cost_evidence),
        },
        Some(consumed),
    ))
}

fn ingest_verified_shards<'source, 'rows>(
    plan: &ReadPlan,
    loaded: &'source [LoadedShard],
    owned_exports: &[Vec<Cur2ExportRow<'rows>>],
    verified_checksums: Vec<VerifiedShardChecksum>,
) -> Result<Vec<BillFile<'source, 'rows>>, ReadPlanError> {
    let selected_count = plan.shards.len();
    let loaded_count = loaded.len();
    let verified_count = verified_checksums.len();
    let exported_count = owned_exports.len();
    if decision::admitted_complete_shards(
        plan.expected_shards,
        selected_count,
        plan.bounds.max_shards,
        loaded_count,
        verified_count,
        exported_count,
        plan.missing_shards,
    ) != Some(selected_count)
    {
        return Err(ReadPlanError::InvalidRecord);
    }
    let mut files = crate::try_vec_exact(loaded_count, ReadPlanError::AllocationFailure)?;
    let paired = plan
        .shards
        .iter()
        .zip(loaded.iter())
        .zip(owned_exports.iter())
        .zip(verified_checksums);
    for (((manifest_shard, shard), candidate_rows), checksum) in paired {
        if !decision::verified_shard_matches(
            &manifest_shard.partition,
            &manifest_shard.sha256,
            &shard.partition,
            &shard.sha256,
            &checksum.checksum(),
            shard.row_count,
            candidate_rows.len(),
        ) {
            return Err(ReadPlanError::InvalidRecord);
        }
        let file = BillFile::ingest_manifest_verified(&shard.partition, candidate_rows, checksum)
            .map_err(map_ledger_error)?;
        files.push(file);
    }
    Ok(files)
}

fn incomplete(loaded_shards: Vec<LoadedShard>) -> Cur2ReadResult {
    Cur2ReadResult {
        coverage: Cur2Coverage::IncompleteMissingShard,
        loaded_shards,
        ledger: None,
        cost_evidence: None,
    }
}

fn resolve_shard_path(root: &Path, relative: &str) -> Result<std::path::PathBuf, ReadPlanError> {
    if !safe_relative_path(relative) {
        return Err(ReadPlanError::InvalidPath);
    }
    let candidate = root.join(relative);
    let metadata = match fs::symlink_metadata(&candidate) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(ReadPlanError::MissingShard);
        }
        Err(_) => return Err(ReadPlanError::Io),
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(ReadPlanError::InvalidPath);
    }
    let canonical = fs::canonicalize(&candidate).map_err(|_| ReadPlanError::Io)?;
    if !canonical.starts_with(root) {
        return Err(ReadPlanError::InvalidPath);
    }
    Ok(canonical)
}

fn read_shard(
    path: &Path,
    shard: &ManifestShard,
    plan: &ReadPlan,
    rows: &mut Vec<OwnedCur2Row>,
    observed_bytes: &mut u64,
    observed_row_groups: &mut usize,
) -> Result<(LoadedShard, (usize, usize), VerifiedShardChecksum), ReadPlanError> {
    let path_metadata = fs::symlink_metadata(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            ReadPlanError::MissingShard
        } else {
            ReadPlanError::Io
        }
    })?;
    if !path_metadata.is_file() || path_metadata.file_type().is_symlink() {
        return Err(ReadPlanError::MissingShard);
    }
    let file = File::open(path).map_err(|_| ReadPlanError::Io)?;
    let opened_metadata = file.metadata().map_err(|_| ReadPlanError::Io)?;
    compare_file_identity(&path_metadata, &opened_metadata)?;
    if opened_metadata.len() != shard.byte_len {
        return Err(ReadPlanError::LengthMismatch);
    }
    if shard.byte_len > plan.bounds.max_shard_bytes {
        return Err(ReadPlanError::SizeLimit);
    }
    *observed_bytes = observed_bytes
        .checked_add(shard.byte_len)
        .filter(|length| *length <= plan.bounds.max_total_bytes)
        .ok_or(ReadPlanError::SizeLimit)?;
    let (reader, digest) = verified_snapshot_reader(&file, shard.byte_len, &shard.sha256)?;
    let cost_schema = cost::validate_schema(reader.metadata(), plan.bounds.max_columns)?;
    validate_row_groups(
        reader.metadata().row_groups(),
        plan.bounds,
        observed_row_groups,
    )?;
    let expected_rows = usize::try_from(reader.metadata().file_metadata().num_rows())
        .map_err(|_| ReadPlanError::RowLimit)?;
    let start = rows.len();
    let total_rows = start
        .checked_add(expected_rows)
        .filter(|count| *count <= plan.bounds.max_rows)
        .ok_or(ReadPlanError::RowLimit)?;
    if total_rows > rows.capacity() {
        rows.try_reserve(total_rows.saturating_sub(rows.len()))
            .map_err(|_| ReadPlanError::AllocationFailure)?;
    }
    if reader.num_row_groups() > plan.bounds.max_row_groups {
        return Err(ReadPlanError::RowLimit);
    }
    let iterator = reader
        .get_row_iter(None)
        .map_err(|_| ReadPlanError::Parquet)?;
    for record in iterator {
        let record = record.map_err(|_| ReadPlanError::Parquet)?;
        let row_number = rows
            .len()
            .checked_sub(start)
            .and_then(|n| n.checked_add(1))
            .ok_or(ReadPlanError::Arithmetic)?;
        rows.push(owned_row(row_number, &record, &plan.period)?);
    }
    let row_count = rows
        .len()
        .checked_sub(start)
        .ok_or(ReadPlanError::Arithmetic)?;
    if row_count != expected_rows {
        return Err(ReadPlanError::Parquet);
    }
    let verified_checksum = VerifiedShardChecksum::after_manifest_match(digest);
    let end = rows.len();
    let loaded = LoadedShard {
        partition: shard.partition.clone(),
        sha256: digest,
        row_count,
        selected_cost_column: cost_schema.selected_cost_column,
        has_net_unblended_cost: cost_schema.has_net_unblended_cost,
        has_unblended_cost: cost_schema.has_unblended_cost,
    };
    Ok((loaded, (start, end), verified_checksum))
}

fn compare_file_identity(path: &Metadata, opened: &Metadata) -> Result<(), ReadPlanError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if path.dev() != opened.dev() || path.ino() != opened.ino() {
            return Err(ReadPlanError::MissingShard);
        }
    }
    #[cfg(not(unix))]
    if path.len() != opened.len() {
        return Err(ReadPlanError::MissingShard);
    }
    Ok(())
}

fn verified_snapshot_reader(
    file: &File,
    expected_len: u64,
    expected_digest: &[u8; 32],
) -> Result<(SerializedFileReader<File>, [u8; 32]), ReadPlanError> {
    let (snapshot, digest) = snapshot_and_hash_file(file, expected_len)?;
    if &digest != expected_digest {
        return Err(ReadPlanError::ChecksumMismatch);
    }
    let reader = SerializedFileReader::new(snapshot).map_err(|_| ReadPlanError::Parquet)?;
    Ok((reader, digest))
}

fn snapshot_and_hash_file(
    file: &File,
    expected_len: u64,
) -> Result<(File, [u8; 32]), ReadPlanError> {
    let mut source = file.try_clone().map_err(|_| ReadPlanError::Io)?;
    source
        .seek(SeekFrom::Start(0))
        .map_err(|_| ReadPlanError::Io)?;
    let mut snapshot = tempfile::tempfile().map_err(|_| ReadPlanError::Io)?;
    let mut hasher = Sha256::new();
    hasher.update(MANIFEST_DOMAIN);
    hasher.update(expected_len.to_le_bytes());
    let mut buffer = [0_u8; 64 * 1024];
    let buffer_len = u64::try_from(buffer.len()).map_err(|_| ReadPlanError::Arithmetic)?;
    let mut consumed = 0_u64;
    while consumed < expected_len {
        let remaining = expected_len
            .checked_sub(consumed)
            .ok_or(ReadPlanError::Arithmetic)?;
        let requested =
            usize::try_from(remaining.min(buffer_len)).map_err(|_| ReadPlanError::Arithmetic)?;
        let target = buffer.get_mut(..requested).ok_or(ReadPlanError::Io)?;
        let read = source.read(target).map_err(|_| ReadPlanError::Io)?;
        if read == 0 {
            return Err(ReadPlanError::LengthMismatch);
        }
        let chunk = buffer.get(..read).ok_or(ReadPlanError::Io)?;
        snapshot.write_all(chunk).map_err(|_| ReadPlanError::Io)?;
        hasher.update(chunk);
        consumed = consumed
            .checked_add(u64::try_from(read).map_err(|_| ReadPlanError::Arithmetic)?)
            .filter(|length| *length <= expected_len)
            .ok_or(ReadPlanError::SizeLimit)?;
    }
    let mut extra = [0_u8; 1];
    if source.read(&mut extra).map_err(|_| ReadPlanError::Io)? != 0 {
        return Err(ReadPlanError::LengthMismatch);
    }
    snapshot
        .seek(SeekFrom::Start(0))
        .map_err(|_| ReadPlanError::Io)?;
    Ok((snapshot, hasher.finalize().into()))
}

fn validate_row_groups(
    groups: &[RowGroupMetaData],
    bounds: ReadBounds,
    observed: &mut usize,
) -> Result<(), ReadPlanError> {
    *observed = observed
        .checked_add(groups.len())
        .filter(|count| *count <= bounds.max_row_groups)
        .ok_or(ReadPlanError::RowLimit)?;
    for group in groups {
        let bytes = u64::try_from(group.total_byte_size()).map_err(|_| ReadPlanError::SizeLimit)?;
        if bytes > bounds.max_row_group_bytes {
            return Err(ReadPlanError::SizeLimit);
        }
        for column in group.columns() {
            match column.compression() {
                Compression::UNCOMPRESSED | Compression::SNAPPY => {}
                _ => return Err(ReadPlanError::Parquet),
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct OwnedCur2Row {
    row_number: usize,
    line_item_type: Option<String>,
    reservation_arn: Option<String>,
    billing_period_start: String,
    payer_account: Option<String>,
    usage_account: Option<String>,
    region: Option<String>,
    service: Option<String>,
    usage: Option<String>,
    usage_start: Option<String>,
    usage_end: Option<String>,
    usage_amount: Option<String>,
    amount: Option<String>,
    selected_cost_column: Cur2CostColumn,
    currency: Option<String>,
    resource_id: Option<String>,
    bedrock_model: Option<String>,
}

fn owned_row(row_number: usize, record: &Row, period: &str) -> Result<OwnedCur2Row, ReadPlanError> {
    validate_record(record, period)?;
    let selected_cost = cost::selected_row_cost(record)?;
    Ok(OwnedCur2Row {
        row_number,
        line_item_type: record_text(record, "line_item_line_item_type")?,
        reservation_arn: record_text(record, "reservation_reservation_a_r_n")?,
        billing_period_start: required_text(record, "bill_billing_period_start_date")?,
        payer_account: record_text(record, "bill_payer_account_id")?,
        usage_account: record_text(record, "line_item_usage_account_id")?,
        region: match record_text(record, "product_region")?.filter(|region| !region.is_empty()) {
            Some(region) => Some(region),
            None => record_text(record, "line_item_availability_zone")?.and_then(region_from_zone),
        },
        service: record_text(record, "product_servicecode")?,
        usage: record_text(record, "line_item_usage_type")?,
        usage_start: record_text(record, "line_item_usage_start_date")?,
        usage_end: record_text(record, "line_item_usage_end_date")?,
        usage_amount: record_text(record, "line_item_usage_amount")?,
        amount: Some(selected_cost.text),
        selected_cost_column: selected_cost.selected_cost_column,
        currency: record_text(record, "line_item_currency_code")?,
        resource_id: record_text(record, "line_item_resource_id")?,
        bedrock_model: record_text(record, "product_model")?.filter(|model| !model.is_empty()),
    })
}

fn region_from_zone(mut zone: String) -> Option<String> {
    if !zone.pop()?.is_ascii_lowercase() {
        return None;
    }
    let mut parts = zone.rsplitn(3, '-');
    let number = parts.next()?;
    let location = parts.next()?;
    let area = parts.next()?;
    let area_supported = !area.is_empty()
        && (area.bytes().all(|byte| byte.is_ascii_lowercase())
            || matches!(
                area,
                "us-gov" | "us-iso" | "us-isob" | "eu-isoe" | "us-isof" | "eusc-de"
            ));
    if !area_supported
        || location.is_empty()
        || !location.bytes().all(|byte| byte.is_ascii_lowercase())
        || number.is_empty()
        || !number.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some(zone)
}

fn validate_record(record: &Row, period: &str) -> Result<(), ReadPlanError> {
    for (name, field) in record.get_column_iter() {
        if name.len() > MAX_CUR2_FIELD_BYTES {
            return Err(ReadPlanError::InvalidRecord);
        }
        match field {
            Field::Null => {}
            Field::Str(value) if value.len() <= MAX_CUR2_FIELD_BYTES => {}
            Field::Str(_) => return Err(ReadPlanError::InvalidRecord),
            _ => return Err(ReadPlanError::SchemaMismatch),
        }
    }
    let actual = required_text(record, "bill_billing_period_start_date")?;
    let month = actual.get(..7).ok_or(ReadPlanError::InvalidRecord)?;
    if month != period {
        return Err(ReadPlanError::RowPeriodMismatch);
    }
    Ok(())
}

fn required_text(record: &Row, name: &str) -> Result<String, ReadPlanError> {
    record_text(record, name)?.ok_or(ReadPlanError::InvalidRecord)
}

fn record_text(record: &Row, name: &str) -> Result<Option<String>, ReadPlanError> {
    let mut found = None;
    for (field_name, field) in record.get_column_iter() {
        if field_name != name {
            continue;
        }
        if found.is_some() {
            return Err(ReadPlanError::SchemaMismatch);
        }
        found = match field {
            Field::Null => None,
            Field::Str(value) if value.len() <= MAX_CUR2_FIELD_BYTES => Some(copy_text(value)?),
            Field::Str(_) => return Err(ReadPlanError::InvalidRecord),
            _ => return Err(ReadPlanError::SchemaMismatch),
        };
    }
    Ok(found)
}

fn copy_text(value: &str) -> Result<String, ReadPlanError> {
    let mut output = String::new();
    output
        .try_reserve_exact(value.len())
        .map_err(|_| ReadPlanError::AllocationFailure)?;
    output.push_str(value);
    Ok(output)
}

fn build_exports<'rows>(
    rows: &'rows [OwnedCur2Row],
    ranges: &[(usize, usize)],
) -> Result<Vec<Vec<Cur2ExportRow<'rows>>>, ReadPlanError> {
    let mut output = crate::try_vec_exact(ranges.len(), ReadPlanError::AllocationFailure)?;
    for (start, end) in ranges {
        let mut shard = crate::try_vec_exact(
            end.checked_sub(*start).ok_or(ReadPlanError::Arithmetic)?,
            ReadPlanError::AllocationFailure,
        )?;
        for index in *start..*end {
            let row = rows.get(index).ok_or(ReadPlanError::InvalidRecord)?;
            shard.push(export_row(row));
        }
        output.push(shard);
    }
    Ok(output)
}

fn export_row(row: &OwnedCur2Row) -> Cur2ExportRow<'_> {
    Cur2ExportRow {
        row_number: row.row_number,
        line_item_type: row.line_item_type.as_deref(),
        reservation_arn: row.reservation_arn.as_deref(),
        bill_billing_period_start_date: Some(&row.billing_period_start),
        payer_account: row.payer_account.as_deref(),
        usage_account: row.usage_account.as_deref(),
        region: row.region.as_deref(),
        service: row.service.as_deref(),
        usage: row.usage.as_deref(),
        usage_start: row.usage_start.as_deref(),
        usage_end: row.usage_end.as_deref(),
        usage_amount: row.usage_amount.as_deref(),
        amount: row.amount.as_deref(),
        currency: row.currency.as_deref(),
        resource_id: row.resource_id.as_deref(),
        bedrock_model: row.bedrock_model.as_deref(),
    }
}

fn own_ledger(source: &BillReconciliation<'_, '_>) -> Result<Cur2Ledger, ReadPlanError> {
    let mut source_checksums = crate::try_vec_exact(
        source.source_evidence().len(),
        ReadPlanError::AllocationFailure,
    )?;
    for evidence in source.source_evidence() {
        source_checksums.push(evidence.content_checksum());
    }
    let mut totals = crate::try_vec_exact(source.totals().len(), ReadPlanError::AllocationFailure)?;
    for total in source.totals() {
        totals.push(own_total(total)?);
    }
    Ok(Cur2Ledger {
        status: Cur2EvidenceStatus::ProvisionalManifestMatched,
        file_count: source.file_count(),
        line_count: source.line_count(),
        source_checksums,
        totals,
    })
}

fn own_total(total: &BillTotal<'_>) -> Result<Cur2Total, ReadPlanError> {
    let key = total.key();
    Ok(Cur2Total {
        payer_account: copy_text(key.payer_account())?,
        usage_account: key.usage_account().map(copy_text).transpose()?,
        region: copy_text(key.region())?,
        service: copy_text(key.service())?,
        usage: copy_text(key.usage())?,
        period: copy_text(key.period().as_str())?,
        currency: key.currency().code(),
        resource_id: key.resource_id().map(copy_text).transpose()?,
        charges: money_units(total.charges())?,
        credits: money_units(total.credits())?,
        net: money_units(total.net())?,
    })
}

fn money_units(money: Money) -> Result<i128, ReadPlanError> {
    if money.currency().code().len() != 3 {
        return Err(ReadPlanError::Arithmetic);
    }
    Ok(money.scaled_units())
}

fn map_ledger_error(error: BillError<'_>) -> ReadPlanError {
    match error {
        BillError::Cur2Adapter(error) => ReadPlanError::Cur2Adapter(error),
        BillError::Amount(crate::prices::p01::PriceError::Overflow) => ReadPlanError::Arithmetic,
        _ => ReadPlanError::LedgerValidation,
    }
}

#[cfg(test)]
mod tests {
    use super::{MANIFEST_DOMAIN, verified_snapshot_reader};
    use parquet::basic::Compression;
    use parquet::data_type::{ByteArray, ByteArrayType};
    use parquet::file::properties::WriterProperties;
    use parquet::file::reader::FileReader;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::record::Field;
    use parquet::schema::parser::parse_message_type;
    use sha2::{Digest, Sha256};
    use std::error::Error;
    use std::io::{Seek, SeekFrom, Write};
    use std::sync::Arc;

    #[test]
    fn standard_zone_fallback_uses_region_and_never_returns_a_zone() {
        for (zone, expected) in [
            ("us-east-1a", "us-east-1"),
            ("eu-central-12z", "eu-central-12"),
            ("us-gov-west-1a", "us-gov-west-1"),
            ("us-iso-east-1a", "us-iso-east-1"),
            ("us-isob-east-1a", "us-isob-east-1"),
            ("eu-isoe-west-1a", "eu-isoe-west-1"),
            ("us-isof-south-1a", "us-isof-south-1"),
            ("eusc-de-east-1a", "eusc-de-east-1"),
        ] {
            assert_eq!(
                super::region_from_zone(zone.to_owned()).as_deref(),
                Some(expected)
            );
        }
        for zone in [
            "",
            "us-east-1",
            "us-east-1aa",
            "us-west-2-lax-1a",
            "use1-az1",
            "us-east-a",
            "us-east-1é",
        ] {
            assert_eq!(super::region_from_zone(zone.to_owned()), None);
        }
    }

    fn fixture(value: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        let schema = Arc::new(parse_message_type(
            "message cur { REQUIRED BYTE_ARRAY value (UTF8); }",
        )?);
        let properties = Arc::new(
            WriterProperties::builder()
                .set_compression(Compression::UNCOMPRESSED)
                .build(),
        );
        let mut bytes = Vec::new();
        let mut writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
        let mut group = writer.next_row_group()?;
        let mut column = group.next_column()?.ok_or("missing fixture column")?;
        column
            .typed::<ByteArrayType>()
            .write_batch(&[ByteArray::from(value)], Some(&[1]), None)?;
        column.close()?;
        group.close()?;
        writer.close()?;
        Ok(bytes)
    }

    #[test]
    fn decoded_parquet_bytes_are_the_hashed_immutable_snapshot() -> Result<(), Box<dyn Error>> {
        let accepted_bytes = fixture("accepted")?;
        let replacement_bytes = fixture("rejected")?;
        if accepted_bytes.len() != replacement_bytes.len() {
            return Err("fixture length mismatch".into());
        }
        let expected_len = u64::try_from(accepted_bytes.len())?;
        let mut source = tempfile::tempfile()?;
        source.write_all(&accepted_bytes)?;
        let mut hasher = Sha256::new();
        hasher.update(MANIFEST_DOMAIN);
        hasher.update(expected_len.to_le_bytes());
        hasher.update(&accepted_bytes);
        let expected_digest: [u8; 32] = hasher.finalize().into();
        let (reader, actual_digest) =
            verified_snapshot_reader(&source, expected_len, &expected_digest)?;
        if actual_digest != expected_digest {
            return Err("digest mismatch".into());
        }

        source.seek(SeekFrom::Start(0))?;
        source.write_all(&replacement_bytes)?;
        source.set_len(expected_len)?;
        let mut rows = reader.get_row_iter(None)?;
        let row = rows.next().ok_or("snapshot contained no row")??;
        let (_, value) = row
            .get_column_iter()
            .next()
            .ok_or("snapshot contained no column")?;
        if !matches!(value, Field::Str(value) if value == "accepted") {
            return Err("snapshot row value mismatch".into());
        }
        Ok(())
    }
}
