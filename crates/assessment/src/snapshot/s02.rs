#![forbid(unsafe_code)]

#[path = "s02/decision.rs"]
mod decision;
pub use decision::SweepMode;
#[cfg(kani)]
mod proofs;

use inventory_core::inventory::{
    AccountId, EpochMillis, OperationId, Region, ResourceId, ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use minicbor::{Decoder, Encoder, encode::Write};
pub const MAX_SWEEP_ACCOUNTS: usize = 256;
pub const MAX_SWEEP_REGIONS: usize = 128;
pub const MAX_SWEEP_SERVICES: usize = 256;
pub const MAX_SWEEP_OPERATIONS: usize = 4096;
pub const MAX_SWEEP_COVERAGE: usize = 4096;
pub const MAX_SWEEP_CODEC_BYTES: usize = 1_048_576;
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepCompletion {
    Complete,
    Incomplete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepIdentityInput {
    pub partition: Partition,
    pub accounts: Vec<AccountId>,
    pub regions: Vec<Region>,
    pub services: Vec<ServiceId>,
    pub operations: Vec<OperationId>,
    pub mode: SweepMode,
    pub started_at: EpochMillis,
    pub finished_at: EpochMillis,
    pub completion: SweepCompletion,
    pub sweep_id: ResourceId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepIdentity {
    partition: Partition,
    accounts: Vec<AccountId>,
    regions: Vec<Region>,
    services: Vec<ServiceId>,
    operations: Vec<OperationId>,
    mode: SweepMode,
    started_at: EpochMillis,
    finished_at: EpochMillis,
    completion: SweepCompletion,
    sweep_id: ResourceId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeCoverage {
    account: AccountId,
    region: Region,
    service: ServiceId,
    operation: OperationId,
    outcome: ScopeOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepSnapshot {
    identity: SweepIdentity,
    coverage: Vec<ScopeCoverage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SweepCodecError {
    #[error("sweep snapshot exceeds the codec byte budget")]
    Bytes,
    #[error("sweep snapshot contains an invalid or non-canonical field")]
    Invalid,
    #[error("sweep snapshot collection exceeds its bound")]
    Bounds,
    #[error("sweep snapshot allocation failed")]
    Allocation,
    #[error("sweep snapshot CBOR encoding failed")]
    Encode,
}

impl SweepIdentity {
    pub fn new(input: SweepIdentityInput) -> Result<Self, SweepCodecError> {
        let SweepIdentityInput {
            partition,
            accounts,
            regions,
            services,
            operations,
            mode,
            started_at,
            finished_at,
            completion,
            sweep_id,
        } = input;
        let accounts = canonicalize(accounts, MAX_SWEEP_ACCOUNTS)?;
        let regions = canonicalize(regions, MAX_SWEEP_REGIONS)?;
        let services = canonicalize(services, MAX_SWEEP_SERVICES)?;
        let operations = canonicalize(operations, MAX_SWEEP_OPERATIONS)?;
        if accounts.is_empty()
            || regions.is_empty()
            || regions.iter().any(|region| match region {
                Region::Global => false,
                Region::Regional(region) => !partition.accepts_region(region.as_str()),
            })
            || services.is_empty()
            || operations.is_empty()
            || decision::interval_gate(started_at.value(), finished_at.value()).is_err()
        {
            return Err(SweepCodecError::Invalid);
        }
        Ok(Self {
            partition,
            accounts,
            regions,
            services,
            operations,
            mode,
            started_at,
            finished_at,
            completion,
            sweep_id,
        })
    }

    pub fn partition(&self) -> Partition {
        self.partition
    }

    pub fn accounts(&self) -> &[AccountId] {
        &self.accounts
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    pub fn services(&self) -> &[ServiceId] {
        &self.services
    }

    pub fn operations(&self) -> &[OperationId] {
        &self.operations
    }

    pub fn mode(&self) -> SweepMode {
        self.mode
    }

    pub fn started_at(&self) -> EpochMillis {
        self.started_at
    }

    pub fn finished_at(&self) -> EpochMillis {
        self.finished_at
    }

    pub fn completion(&self) -> SweepCompletion {
        self.completion
    }

    pub fn sweep_id(&self) -> &ResourceId {
        &self.sweep_id
    }
}

impl ScopeCoverage {
    pub fn new(
        account: AccountId,
        region: Region,
        service: ServiceId,
        operation: OperationId,
        outcome: ScopeOutcome,
    ) -> Self {
        Self {
            account,
            region,
            service,
            operation,
            outcome,
        }
    }

    pub fn account(&self) -> &AccountId {
        &self.account
    }
    pub fn region(&self) -> &Region {
        &self.region
    }
    pub fn service(&self) -> &ServiceId {
        &self.service
    }
    pub fn operation(&self) -> &OperationId {
        &self.operation
    }
    pub fn outcome(&self) -> ScopeOutcome {
        self.outcome
    }
}

impl PartialOrd for ScopeCoverage {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScopeCoverage {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (
            &self.account,
            &self.region,
            &self.service,
            &self.operation,
            outcome_code(self.outcome),
        )
            .cmp(&(
                &other.account,
                &other.region,
                &other.service,
                &other.operation,
                outcome_code(other.outcome),
            ))
    }
}

impl SweepSnapshot {
    pub fn new(
        identity: SweepIdentity,
        coverage: Vec<ScopeCoverage>,
    ) -> Result<Self, SweepCodecError> {
        if identity.completion == SweepCompletion::Complete
            && expected_coverage_count(&identity)
                .filter(|expected| *expected <= MAX_SWEEP_COVERAGE)
                .is_none()
        {
            return Err(SweepCodecError::Bounds);
        }
        let coverage = canonicalize(coverage, MAX_SWEEP_COVERAGE)?;
        if coverage
            .windows(2)
            .any(|pair| match (pair.first(), pair.get(1)) {
                (Some(left), Some(right)) => same_scope(left, right),
                _ => false,
            })
            || coverage
                .iter()
                .any(|entry| !identity_contains(&identity, entry))
            || (identity.completion == SweepCompletion::Complete
                && !coverage_is_complete(&identity, &coverage))
        {
            return Err(SweepCodecError::Invalid);
        }
        Ok(Self { identity, coverage })
    }

    pub fn identity(&self) -> &SweepIdentity {
        &self.identity
    }

    pub fn completion(&self) -> SweepCompletion {
        self.identity.completion()
    }

    pub fn coverage(&self) -> &[ScopeCoverage] {
        &self.coverage
    }

    pub fn encode<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), SweepCodecError> {
        let required = encoded_size_upper_bound(self)?;
        if required > MAX_SWEEP_CODEC_BYTES {
            return Err(SweepCodecError::Bytes);
        }
        let write = encode_fields(self, encoder);
        write.map_err(|_| SweepCodecError::Encode)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, SweepCodecError> {
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(encoded_size_upper_bound(self)?)
            .map_err(|_| SweepCodecError::Allocation)?;
        let mut encoder = Encoder::new(&mut bytes);
        self.encode(&mut encoder)?;
        if bytes.len() > MAX_SWEEP_CODEC_BYTES {
            return Err(SweepCodecError::Bytes);
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SweepCodecError> {
        if bytes.len() > MAX_SWEEP_CODEC_BYTES {
            return Err(SweepCodecError::Bytes);
        }
        let mut decoder = Decoder::new(bytes);
        if decoder.array().map_err(|_| SweepCodecError::Invalid)? != Some(12)
            || decoder.u32().map_err(|_| SweepCodecError::Invalid)? != VERSION
        {
            return Err(SweepCodecError::Invalid);
        }
        let partition = decode_partition(decoder.u8().map_err(|_| SweepCodecError::Invalid)?)?;
        let accounts = decode_list(&mut decoder, MAX_SWEEP_ACCOUNTS, decode_account)?;
        let regions = decode_list(&mut decoder, MAX_SWEEP_REGIONS, decode_region)?;
        let services = decode_list(&mut decoder, MAX_SWEEP_SERVICES, decode_service)?;
        let operations = decode_list(&mut decoder, MAX_SWEEP_OPERATIONS, decode_operation)?;
        let mode = decode_mode(decoder.u8().map_err(|_| SweepCodecError::Invalid)?)?;
        let started_at = decode_time(decoder.i64().map_err(|_| SweepCodecError::Invalid)?)?;
        let finished_at = decode_time(decoder.i64().map_err(|_| SweepCodecError::Invalid)?)?;
        let completion = decode_completion(decoder.u8().map_err(|_| SweepCodecError::Invalid)?)?;
        let sweep_id = ResourceId::parse(decoder.str().map_err(|_| SweepCodecError::Invalid)?)
            .map_err(|_| SweepCodecError::Invalid)?;
        if !strictly_sorted(&accounts)
            || !strictly_sorted(&regions)
            || !strictly_sorted(&services)
            || !strictly_sorted(&operations)
        {
            return Err(SweepCodecError::Invalid);
        }
        let identity = SweepIdentity::new(SweepIdentityInput {
            partition,
            accounts,
            regions,
            services,
            operations,
            mode,
            started_at,
            finished_at,
            completion,
            sweep_id,
        })?;
        let coverage = decode_list(&mut decoder, MAX_SWEEP_COVERAGE, decode_coverage)?;
        if decoder.position() != bytes.len() || !strictly_sorted(&coverage) {
            return Err(SweepCodecError::Invalid);
        }
        Self::new(identity, coverage)
    }

    pub fn decode_for_identity(
        bytes: &[u8],
        expected: &SweepIdentity,
    ) -> Result<Self, SweepCodecError> {
        let decoded = Self::decode(bytes)?;
        compare_identity_fields(expected, &decoded.identity)
            .map_err(|_| SweepCodecError::Invalid)?;
        Ok(decoded)
    }
}

fn compare_identity_fields(
    expected: &SweepIdentity,
    actual: &SweepIdentity,
) -> Result<(), decision::IdentityMismatch> {
    decision::identity_match(decision::IdentityComparisons {
        accounts: expected.accounts == actual.accounts,
        regions: expected.regions == actual.regions,
        services: expected.services == actual.services,
        operations: expected.operations == actual.operations,
        partition: expected.partition == actual.partition,
        mode: expected.mode == actual.mode,
        started_at: expected.started_at == actual.started_at,
        finished_at: expected.finished_at == actual.finished_at,
        completion: expected.completion == actual.completion,
        sweep_id: expected.sweep_id == actual.sweep_id,
    })
}

fn encode_fields<W: Write>(
    snapshot: &SweepSnapshot,
    encoder: &mut Encoder<W>,
) -> Result<(), minicbor::encode::Error<W::Error>> {
    encoder
        .array(12)?
        .u32(VERSION)?
        .u8(partition_code(snapshot.identity.partition))?;
    encode_texts(encoder, &snapshot.identity.accounts, AccountId::as_str)?;
    encode_regions(encoder, &snapshot.identity.regions)?;
    encode_texts(encoder, &snapshot.identity.services, ServiceId::as_str)?;
    encode_texts(encoder, &snapshot.identity.operations, OperationId::as_str)?;
    encoder
        .u8(decision::encode_selection(snapshot.identity.mode))?
        .i64(snapshot.identity.started_at.value())?
        .i64(snapshot.identity.finished_at.value())?
        .u8(completion_code(snapshot.identity.completion))?
        .str(snapshot.identity.sweep_id.as_str())?;
    encoder.array(
        u64::try_from(snapshot.coverage.len())
            .map_err(|_| minicbor::encode::Error::message("coverage length"))?,
    )?;
    snapshot.coverage.iter().try_for_each(|entry| {
        encoder
            .array(5)?
            .str(entry.account.as_str())?
            .str(entry.region.as_str())?
            .str(entry.service.as_str())?
            .str(entry.operation.as_str())?
            .u8(outcome_code(entry.outcome))?;
        Ok(())
    })
}

fn encode_texts<W: Write, T>(
    encoder: &mut Encoder<W>,
    values: &[T],
    text: impl Fn(&T) -> &str,
) -> Result<(), minicbor::encode::Error<W::Error>> {
    encoder.array(
        u64::try_from(values.len()).map_err(|_| minicbor::encode::Error::message("list length"))?,
    )?;
    values.iter().try_for_each(|value| {
        encoder.str(text(value))?;
        Ok(())
    })
}

fn encode_regions<W: Write>(
    encoder: &mut Encoder<W>,
    values: &[Region],
) -> Result<(), minicbor::encode::Error<W::Error>> {
    encoder.array(
        u64::try_from(values.len())
            .map_err(|_| minicbor::encode::Error::message("region length"))?,
    )?;
    values.iter().try_for_each(|region| {
        encoder.str(region.as_str())?;
        Ok(())
    })
}

fn decode_list<T>(
    decoder: &mut Decoder<'_>,
    max: usize,
    decode: fn(&mut Decoder<'_>) -> Result<T, SweepCodecError>,
) -> Result<Vec<T>, SweepCodecError> {
    let count = decoder
        .array()
        .map_err(|_| SweepCodecError::Invalid)?
        .and_then(|count| usize::try_from(count).ok())
        .filter(|count| *count <= max)
        .ok_or(SweepCodecError::Bounds)?;
    let mut values = Vec::new();
    values
        .try_reserve_exact(count)
        .map_err(|_| SweepCodecError::Allocation)?;
    (0..count).try_for_each(|_| decode(decoder).map(|value| values.push(value)))?;
    Ok(values)
}

fn decode_account(decoder: &mut Decoder<'_>) -> Result<AccountId, SweepCodecError> {
    AccountId::parse(decoder.str().map_err(|_| SweepCodecError::Invalid)?)
        .map_err(|_| SweepCodecError::Invalid)
}
fn decode_region(decoder: &mut Decoder<'_>) -> Result<Region, SweepCodecError> {
    Region::parse(decoder.str().map_err(|_| SweepCodecError::Invalid)?)
        .map_err(|_| SweepCodecError::Invalid)
}
fn decode_service(decoder: &mut Decoder<'_>) -> Result<ServiceId, SweepCodecError> {
    ServiceId::parse(decoder.str().map_err(|_| SweepCodecError::Invalid)?)
        .map_err(|_| SweepCodecError::Invalid)
}
fn decode_operation(decoder: &mut Decoder<'_>) -> Result<OperationId, SweepCodecError> {
    OperationId::parse(decoder.str().map_err(|_| SweepCodecError::Invalid)?)
        .map_err(|_| SweepCodecError::Invalid)
}
fn decode_coverage(decoder: &mut Decoder<'_>) -> Result<ScopeCoverage, SweepCodecError> {
    if decoder.array().map_err(|_| SweepCodecError::Invalid)? != Some(5) {
        return Err(SweepCodecError::Invalid);
    }
    Ok(ScopeCoverage::new(
        decode_account(decoder)?,
        decode_region(decoder)?,
        decode_service(decoder)?,
        decode_operation(decoder)?,
        decode_outcome(decoder.u8().map_err(|_| SweepCodecError::Invalid)?)?,
    ))
}

fn decode_time(value: i64) -> Result<EpochMillis, SweepCodecError> {
    EpochMillis::new(value).map_err(|_| SweepCodecError::Invalid)
}
fn decode_partition(value: u8) -> Result<Partition, SweepCodecError> {
    match value {
        0 => Ok(Partition::Aws),
        1 => Ok(Partition::AwsCn),
        2 => Ok(Partition::AwsUsGov),
        _ => Err(SweepCodecError::Invalid),
    }
}
fn decode_mode(value: u8) -> Result<SweepMode, SweepCodecError> {
    decision::decode_selection(value).map_err(|_| SweepCodecError::Invalid)
}
fn decode_completion(value: u8) -> Result<SweepCompletion, SweepCodecError> {
    match value {
        0 => Ok(SweepCompletion::Complete),
        1 => Ok(SweepCompletion::Incomplete),
        _ => Err(SweepCodecError::Invalid),
    }
}
fn decode_outcome(value: u8) -> Result<ScopeOutcome, SweepCodecError> {
    match value {
        0 => Ok(ScopeOutcome::Complete),
        1 => Ok(ScopeOutcome::Partial),
        2 => Ok(ScopeOutcome::Inaccessible),
        3 => Ok(ScopeOutcome::Unsupported),
        4 => Ok(ScopeOutcome::Failed),
        5 => Ok(ScopeOutcome::Unobserved),
        _ => Err(SweepCodecError::Invalid),
    }
}
fn partition_code(value: Partition) -> u8 {
    match value {
        Partition::Aws => 0,
        Partition::AwsCn => 1,
        Partition::AwsUsGov => 2,
    }
}

fn completion_code(value: SweepCompletion) -> u8 {
    match value {
        SweepCompletion::Complete => 0,
        SweepCompletion::Incomplete => 1,
    }
}
fn outcome_code(value: ScopeOutcome) -> u8 {
    match value {
        ScopeOutcome::Complete => 0,
        ScopeOutcome::Partial => 1,
        ScopeOutcome::Inaccessible => 2,
        ScopeOutcome::Unsupported => 3,
        ScopeOutcome::Failed => 4,
        ScopeOutcome::Unobserved => 5,
    }
}

fn encoded_size_upper_bound(snapshot: &SweepSnapshot) -> Result<usize, SweepCodecError> {
    let text_bytes = snapshot
        .identity
        .accounts
        .iter()
        .map(|value| value.as_str().len())
        .chain(
            snapshot
                .identity
                .regions
                .iter()
                .map(|value| value.as_str().len()),
        )
        .chain(
            snapshot
                .identity
                .services
                .iter()
                .map(|value| value.as_str().len()),
        )
        .chain(
            snapshot
                .identity
                .operations
                .iter()
                .map(|value| value.as_str().len()),
        )
        .chain(std::iter::once(snapshot.identity.sweep_id.as_str().len()))
        .chain(snapshot.coverage.iter().flat_map(|entry| {
            [
                entry.account.as_str().len(),
                entry.region.as_str().len(),
                entry.service.as_str().len(),
                entry.operation.as_str().len(),
            ]
        }))
        .try_fold(0_usize, |total, size| total.checked_add(size))
        .ok_or(SweepCodecError::Bytes)?;
    let item_count = snapshot
        .identity
        .accounts
        .len()
        .checked_add(snapshot.identity.regions.len())
        .and_then(|count| count.checked_add(snapshot.identity.services.len()))
        .and_then(|count| count.checked_add(snapshot.identity.operations.len()))
        .and_then(|count| count.checked_add(snapshot.coverage.len().checked_mul(5)?))
        .ok_or(SweepCodecError::Bytes)?;
    128_usize
        .checked_add(text_bytes)
        .and_then(|size| size.checked_add(item_count.checked_mul(9)?))
        .filter(|size| *size <= MAX_SWEEP_CODEC_BYTES)
        .ok_or(SweepCodecError::Bytes)
}

fn strictly_sorted<T: Ord>(values: &[T]) -> bool {
    values
        .windows(2)
        .all(|pair| match (pair.first(), pair.get(1)) {
            (Some(left), Some(right)) => left < right,
            _ => false,
        })
}

fn same_scope(left: &ScopeCoverage, right: &ScopeCoverage) -> bool {
    left.account == right.account
        && left.region == right.region
        && left.service == right.service
        && left.operation == right.operation
}

fn identity_contains(identity: &SweepIdentity, coverage: &ScopeCoverage) -> bool {
    identity.accounts.binary_search(&coverage.account).is_ok()
        && identity.regions.binary_search(&coverage.region).is_ok()
        && identity.services.binary_search(&coverage.service).is_ok()
        && identity
            .operations
            .binary_search(&coverage.operation)
            .is_ok()
}

fn expected_coverage_count(identity: &SweepIdentity) -> Option<usize> {
    identity
        .accounts
        .len()
        .checked_mul(identity.regions.len())
        .and_then(|count| count.checked_mul(identity.services.len()))
        .and_then(|count| count.checked_mul(identity.operations.len()))
}

fn coverage_is_complete(identity: &SweepIdentity, coverage: &[ScopeCoverage]) -> bool {
    let Some(expected) = expected_coverage_count(identity) else {
        return false;
    };
    let all_complete = coverage
        .iter()
        .all(|entry| entry.outcome == ScopeOutcome::Complete);
    decision::complete_coverage(expected, coverage.len(), all_complete)
}

fn canonicalize<T: Ord>(mut values: Vec<T>, max: usize) -> Result<Vec<T>, SweepCodecError> {
    if values.len() > max {
        return Err(SweepCodecError::Bounds);
    }
    values.sort_unstable();
    if values
        .windows(2)
        .any(|pair| match (pair.first(), pair.get(1)) {
            (Some(left), Some(right)) => left == right,
            _ => false,
        })
    {
        return Err(SweepCodecError::Invalid);
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_predicate_rejects_reverse_and_accepts_equal() {
        assert!(decision::interval_valid(5, 5));
        assert!(!decision::interval_valid(6, 5));
    }
}
