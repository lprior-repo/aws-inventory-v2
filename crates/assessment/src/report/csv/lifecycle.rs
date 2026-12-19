use std::fmt::Write as _;

use inventory_core::inventory::{EpochMillis, ResourceKey};
use thiserror::Error;

use crate::evidence::view::{AssessmentView, ResourceCoverageEvidence};
use crate::report::redaction::{SafeResourceRow, ShareSafeReport};

use super::field::{FieldError, append_field, encoded_field_len};

#[path = "lifecycle/decision.rs"]
mod decision;

pub const MAX_LIFECYCLE_RESOURCES: usize = 4096;
pub const MAX_LIFECYCLE_OBSERVATIONS: usize = 4096;
pub const MAX_LIFECYCLE_CSV_OUTPUT_BYTES: usize = 64 * 1024 * 1024;
pub const LIFECYCLE_CSV_HEADER: &str = "resource_id,state,observed_at,coverage\r\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(Error))]
pub enum LifecycleStateError {
    #[cfg_attr(not(inventory_verus), error("lifecycle state must not be empty"))]
    Empty,
    #[cfg_attr(
        not(inventory_verus),
        error("lifecycle state has {actual_bytes} bytes, max {max_bytes}")
    )]
    TooLong {
        actual_bytes: usize,
        max_bytes: usize,
    },
    #[cfg_attr(
        not(inventory_verus),
        error("lifecycle state contains a control character")
    )]
    ControlCharacter,
}

#[cfg_attr(flux, flux::refined_by(byte_len: int))]
#[cfg_attr(flux, flux::invariant(0 < byte_len && byte_len <= MAX_LIFECYCLE_STATE_BYTES))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LifecycleState<'a> {
    #[cfg_attr(flux, flux::field(&'a str[byte_len]))]
    value: &'a str,
}

impl<'a> LifecycleState<'a> {
    #[cfg_attr(flux, flux::sig(fn(value: &'a str) -> Result<LifecycleState<'a>, LifecycleStateError>))]
    pub fn new(value: &'a str) -> Result<Self, LifecycleStateError> {
        if !decision::state_length_is_valid(value.len()) {
            return if value.is_empty() {
                Err(LifecycleStateError::Empty)
            } else {
                Err(LifecycleStateError::TooLong {
                    actual_bytes: value.len(),
                    max_bytes: MAX_LIFECYCLE_STATE_BYTES,
                })
            };
        }
        if value.chars().any(char::is_control) {
            return Err(LifecycleStateError::ControlCharacter);
        }
        Ok(Self { value })
    }

    pub fn as_str(self) -> &'a str {
        self.value
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(Error))]
pub enum LifecycleObservationError {
    #[cfg_attr(
        not(inventory_verus),
        error(
            "unknown lifecycle state must have unknown coverage and known state must have known coverage"
        )
    )]
    StateCoverageMismatch,
    #[cfg_attr(
        not(inventory_verus),
        error("lifecycle evidence source is empty or too long")
    )]
    UnlinkedEvidenceSource,
}

pub use self::decision::{
    LifecycleCoverage, LifecycleCoverageAssertion, MAX_LIFECYCLE_STATE_BYTES,
};

impl LifecycleCoverage {
    pub fn as_str(self) -> &'static str {
        decision::coverage_text(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LifecycleObservation<'resource, 'source, 'state> {
    resource: &'resource ResourceKey,
    evidence_source: &'source [u8],
    source_as_of_ms: u64,
    state: Option<LifecycleState<'state>>,
    observed_at: Option<EpochMillis>,
    coverage: LifecycleCoverageAssertion,
}

impl<'resource, 'source, 'state> LifecycleObservation<'resource, 'source, 'state> {
    pub fn new(
        resource: &'resource ResourceKey,
        evidence_source: &'source [u8],
        source_as_of_ms: u64,
        state: Option<LifecycleState<'state>>,
        observed_at: Option<EpochMillis>,
        coverage: LifecycleCoverageAssertion,
    ) -> Result<Self, LifecycleObservationError> {
        if state.is_some() == (coverage == LifecycleCoverageAssertion::Unknown) {
            return Err(LifecycleObservationError::StateCoverageMismatch);
        }
        if evidence_source.is_empty()
            || evidence_source.len() > crate::evidence::view::MAX_SOURCE_LINK_BYTES
        {
            return Err(LifecycleObservationError::UnlinkedEvidenceSource);
        }
        Ok(Self {
            resource,
            evidence_source,
            source_as_of_ms,
            state,
            observed_at,
            coverage,
        })
    }

    pub fn source_as_of_ms(&self) -> u64 {
        self.source_as_of_ms
    }

    pub fn resource(&self) -> &'resource ResourceKey {
        self.resource
    }

    pub fn state(&self) -> Option<LifecycleState<'state>> {
        self.state
    }

    pub fn observed_at(&self) -> Option<EpochMillis> {
        self.observed_at
    }

    pub fn coverage_assertion(&self) -> LifecycleCoverageAssertion {
        self.coverage
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LifecycleCsvError {
    #[error("assessment view has no inventory section")]
    MissingInventorySection,
    #[error("inventory view has {actual} resources, max {max}")]
    TooManyResources { actual: usize, max: usize },
    #[error("lifecycle input has {actual} observations, max {max}")]
    TooManyObservations { actual: usize, max: usize },
    #[error("lifecycle observations contain a duplicate full resource identity")]
    DuplicateObservation,
    #[error("inventory view has distinct resources with an ambiguous shared resource_id")]
    AmbiguousResourceIds,
    #[error("lifecycle observation does not match a resource in the inventory view")]
    UnmatchedObservation,
    #[error("lifecycle CSV output exceeds its byte limit")]
    OutputTooLarge,
    #[error("lifecycle CSV allocation failed")]
    Allocation,
    #[error("lifecycle CSV numeric formatting failed")]
    NumericFormatting,
    #[error("lifecycle CSV field encoding failed: {0}")]
    Field(#[from] FieldError),
    #[error("share-safe lifecycle projection does not match the authoritative inventory view")]
    ShareProjectionMismatch,
    #[error("share-safe inventory row has redacted or missing resource identity")]
    RedactedResourceIdentity,
    #[error("lifecycle observation evidence is not linked to the authoritative resource row")]
    UnlinkedLifecycleEvidence,
    #[error("lifecycle evidence timestamp is later than its assessment cutoff")]
    FutureObservation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LifecycleRow<'resource, 'state> {
    resource_id: &'resource str,
    state: Option<LifecycleState<'state>>,
    observed_at: Option<EpochMillis>,
    coverage: LifecycleCoverage,
}

impl<'resource, 'state> LifecycleRow<'resource, 'state> {
    pub fn resource_id(&self) -> &'resource str {
        self.resource_id
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures
        value.is_some() == self.state.is_some(),
        value.is_some() ==> value.unwrap().value@ == self.state.unwrap().value@,
    ))]
    pub fn state(&self) -> Option<LifecycleState<'state>> {
        self.state
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures
        value.is_some() == self.observed_at.is_some(),
        value.is_some() ==> value.unwrap() == self.observed_at.unwrap(),
    ))]
    pub fn observed_at(&self) -> Option<EpochMillis> {
        self.observed_at
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.coverage,))]
    pub fn coverage(&self) -> LifecycleCoverage {
        self.coverage
    }
}

pub fn project_lifecycle<'safe, 'data, 'resource, 'state>(
    view: &AssessmentView<'data>,
    observations: &[LifecycleObservation<'resource, '_, 'state>],
    share_safe: &'safe ShareSafeReport,
) -> Result<Vec<LifecycleRow<'safe, 'state>>, LifecycleCsvError> {
    let section = view
        .section("inventory")
        .ok_or(LifecycleCsvError::MissingInventorySection)?;
    let resources = section.resource_coverage();
    if resources.len() > MAX_LIFECYCLE_RESOURCES {
        return Err(LifecycleCsvError::TooManyResources {
            actual: resources.len(),
            max: MAX_LIFECYCLE_RESOURCES,
        });
    }
    validate_unique_resource_ids(resources)?;
    if observations.len() > MAX_LIFECYCLE_OBSERVATIONS {
        return Err(LifecycleCsvError::TooManyObservations {
            actual: observations.len(),
            max: MAX_LIFECYCLE_OBSERVATIONS,
        });
    }
    let ordered = ordered_observations(observations)?;
    validate_observations_match_view(resources, &ordered, section.observed_at_ms())?;
    let resource_ids = validate_share_projection(resources, share_safe)?;
    let section_complete = section.is_green();
    build_rows(resources, &resource_ids, &ordered, section_complete)
}

pub fn encode_lifecycle_csv(
    view: &AssessmentView<'_>,
    observations: &[LifecycleObservation<'_, '_, '_>],
    share_safe: &ShareSafeReport,
) -> Result<String, LifecycleCsvError> {
    let rows = project_lifecycle(view, observations, share_safe)?;
    let capacity = output_capacity(&rows)?;
    let mut output = String::new();
    output
        .try_reserve_exact(capacity)
        .map_err(|_| LifecycleCsvError::Allocation)?;
    output.push_str(LIFECYCLE_CSV_HEADER);
    for row in &rows {
        append_row(&mut output, row)?;
    }
    Ok(output)
}

fn ordered_observations<'observations, 'resource, 'source, 'state>(
    observations: &'observations [LifecycleObservation<'resource, 'source, 'state>],
) -> Result<Vec<&'observations LifecycleObservation<'resource, 'source, 'state>>, LifecycleCsvError>
{
    let mut ordered: Vec<&'observations LifecycleObservation<'resource, 'source, 'state>> =
        Vec::new();
    ordered
        .try_reserve_exact(observations.len())
        .map_err(|_| LifecycleCsvError::Allocation)?;
    ordered.extend(observations.iter());
    ordered.sort_unstable_by(|left, right| {
        left.resource
            .account
            .cmp(&right.resource.account)
            .then_with(|| left.resource.region.cmp(&right.resource.region))
            .then_with(|| left.resource.kind.cmp(&right.resource.kind))
            .then_with(|| left.resource.id.cmp(&right.resource.id))
    });
    if ordered
        .array_windows::<2>()
        .any(|[left, right]| same_resource_identity(left.resource, right.resource))
    {
        return Err(LifecycleCsvError::DuplicateObservation);
    }
    Ok(ordered)
}

fn validate_observations_match_view(
    resources: &[ResourceCoverageEvidence<'_>],
    observations: &[&LifecycleObservation<'_, '_, '_>],
    section_observed_at_ms: u64,
) -> Result<(), LifecycleCsvError> {
    for observation in observations {
        if observation.source_as_of_ms > section_observed_at_ms {
            return Err(LifecycleCsvError::FutureObservation);
        }
        let coverage = resources
            .binary_search_by(|coverage| coverage.resource().cmp(observation.resource))
            .ok()
            .and_then(|index| resources.get(index))
            .filter(|coverage| same_resource_identity(coverage.resource(), observation.resource))
            .ok_or(LifecycleCsvError::UnmatchedObservation)?;
        if coverage.evidence_source() != observation.evidence_source {
            return Err(LifecycleCsvError::UnlinkedLifecycleEvidence);
        }
        if observation.observed_at.is_some_and(|timestamp| {
            u64::try_from(timestamp.value())
                .map_or(true, |value| value > observation.source_as_of_ms)
        }) {
            return Err(LifecycleCsvError::FutureObservation);
        }
    }
    Ok(())
}

fn build_rows<'safe, 'state>(
    resources: &[ResourceCoverageEvidence<'_>],
    resource_ids: &[&'safe str],
    observations: &[&LifecycleObservation<'_, '_, 'state>],
    section_complete: bool,
) -> Result<Vec<LifecycleRow<'safe, 'state>>, LifecycleCsvError> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(resources.len())
        .map_err(|_| LifecycleCsvError::Allocation)?;
    let mut next_observation = observations.iter().peekable();
    for (resource, resource_id) in resources.iter().zip(resource_ids) {
        let resource_key = resource.resource();
        let observation = match next_observation.peek() {
            Some(candidate) if candidate.resource == resource_key => {
                next_observation.next().copied()
            }
            _ => None,
        };
        let resource_complete = section_complete
            && resource.observed()
            && observation
                .is_some_and(|value| value.coverage == LifecycleCoverageAssertion::Complete);
        rows.push(project_row(resource_id, observation, resource_complete));
    }
    Ok(rows)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(row => ensures
    row.resource_id == resource_id,
    row.state == observation.and_then(|value| value.state),
    row.observed_at == observation.and_then(|value| value.observed_at),
    row.coverage == decision::projected_coverage(
            observation.is_some(),
            observation.map_or(LifecycleCoverageAssertion::Unknown, |value| value.coverage),
            complete_evidence,
        ),
))]
fn project_row<'resource, 'state>(
    resource_id: &'resource str,
    observation: Option<&LifecycleObservation<'_, '_, 'state>>,
    complete_evidence: bool,
) -> LifecycleRow<'resource, 'state> {
    let (state, observed_at, supplied_coverage) = match observation {
        Some(observation) => (
            observation.state,
            observation.observed_at,
            observation.coverage,
        ),
        None => (None, None, LifecycleCoverageAssertion::Unknown),
    };
    LifecycleRow {
        resource_id,
        state,
        observed_at,
        coverage: decision::projected_coverage(
            observation.is_some(),
            supplied_coverage,
            complete_evidence,
        ),
    }
}

fn output_capacity(rows: &[LifecycleRow<'_, '_>]) -> Result<usize, LifecycleCsvError> {
    rows.iter()
        .try_fold(LIFECYCLE_CSV_HEADER.len(), |total, row| {
            let row_length = record_length(row)?;
            total
                .checked_add(row_length)
                .filter(|length| *length <= MAX_LIFECYCLE_CSV_OUTPUT_BYTES)
                .ok_or(LifecycleCsvError::OutputTooLarge)
        })
}

fn record_length(row: &LifecycleRow<'_, '_>) -> Result<usize, LifecycleCsvError> {
    let fields = [
        row.resource_id,
        decision::state_text(row.state.map(LifecycleState::as_str)),
        row.coverage.as_str(),
    ];
    let field_length = fields.iter().try_fold(0usize, |total, value| {
        total
            .checked_add(encoded_field_len(value)?)
            .ok_or(LifecycleCsvError::OutputTooLarge)
    })?;
    let timestamp_length = match row.observed_at {
        Some(timestamp) => epoch_millis_length(timestamp)?,
        None => 0,
    };
    field_length
        .checked_add(timestamp_length)
        .and_then(|length| length.checked_add(5))
        .ok_or(LifecycleCsvError::OutputTooLarge)
}

fn append_row(output: &mut String, row: &LifecycleRow<'_, '_>) -> Result<(), LifecycleCsvError> {
    append_field(output, row.resource_id)?;
    output.push(',');
    append_field(
        output,
        decision::state_text(row.state.map(LifecycleState::as_str)),
    )?;
    output.push(',');
    if let Some(timestamp) = row.observed_at {
        write!(output, "{}", timestamp.value())
            .map_err(|_| LifecycleCsvError::NumericFormatting)?;
    }
    output.push(',');
    append_field(output, row.coverage.as_str())?;
    output.push_str("\r\n");
    Ok(())
}

fn validate_share_projection<'safe>(
    resources: &[ResourceCoverageEvidence<'_>],
    share_safe: &'safe ShareSafeReport,
) -> Result<Vec<&'safe str>, LifecycleCsvError> {
    let mut safe_rows = safe_inventory_rows(share_safe, resources.len())?;
    safe_rows.sort_unstable_by(|left, right| safe_identity(left).cmp(&safe_identity(right)));
    let mut resource_ids = Vec::new();
    resource_ids
        .try_reserve_exact(resources.len())
        .map_err(|_| LifecycleCsvError::Allocation)?;
    for resource in resources {
        let key = resource.resource();
        let identity = resource_identity(key);
        let safe_row = safe_rows
            .binary_search_by(|safe| safe_identity(safe).cmp(&Some(identity)))
            .ok()
            .and_then(|index| safe_rows.get(index))
            .ok_or(LifecycleCsvError::ShareProjectionMismatch)?;
        if safe_row.section_id() != Some("inventory")
            || safe_row.account() != Some(key.account.as_str())
            || safe_row.region() != Some(key.region.as_str())
            || safe_row.resource_type() != Some(key.kind.as_str())
            || safe_row.resource_id() != Some(key.id.as_str())
        {
            return Err(LifecycleCsvError::ShareProjectionMismatch);
        }
        resource_ids.push(
            safe_row
                .resource_id()
                .ok_or(LifecycleCsvError::RedactedResourceIdentity)?,
        );
    }
    Ok(resource_ids)
}

fn safe_inventory_rows<'safe>(
    share_safe: &'safe ShareSafeReport,
    expected_len: usize,
) -> Result<Vec<SafeResourceRow<'safe>>, LifecycleCsvError> {
    if expected_len > MAX_LIFECYCLE_RESOURCES {
        return Err(LifecycleCsvError::TooManyResources {
            actual: expected_len,
            max: MAX_LIFECYCLE_RESOURCES,
        });
    }
    let mut rows = Vec::new();
    rows.try_reserve_exact(expected_len)
        .map_err(|_| LifecycleCsvError::Allocation)?;
    for row in share_safe.inventory_resources() {
        if rows.len() == expected_len {
            return Err(LifecycleCsvError::ShareProjectionMismatch);
        }
        if row.resource_id().is_none()
            || row.account().is_none()
            || row.region().is_none()
            || row.resource_type().is_none()
        {
            return Err(LifecycleCsvError::RedactedResourceIdentity);
        }
        rows.push(row);
    }
    if rows.len() != expected_len {
        return Err(LifecycleCsvError::ShareProjectionMismatch);
    }
    Ok(rows)
}

type ResourceIdentity<'a> = (&'a str, &'a str, &'a str, &'a str);

fn safe_identity<'safe>(row: &SafeResourceRow<'safe>) -> Option<ResourceIdentity<'safe>> {
    Some((
        row.account()?,
        row.region()?,
        row.resource_type()?,
        row.resource_id()?,
    ))
}

fn resource_identity(resource: &ResourceKey) -> ResourceIdentity<'_> {
    (
        resource.account.as_str(),
        resource.region.as_str(),
        resource.kind.as_str(),
        resource.id.as_str(),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == resources.array_windows::<2>().all(|pair| pair[0].resource.id != pair[1].resource.id),
))]
fn validate_unique_resource_ids(
    resources: &[ResourceCoverageEvidence<'_>],
) -> Result<(), LifecycleCsvError> {
    let mut ids = Vec::new();
    ids.try_reserve_exact(resources.len())
        .map_err(|_| LifecycleCsvError::Allocation)?;
    ids.extend(
        resources
            .iter()
            .map(|resource| resource.resource().id.as_str()),
    );
    ids.sort_unstable();
    if ids.windows(2).any(|pair| pair.first() == pair.get(1)) {
        return Err(LifecycleCsvError::AmbiguousResourceIds);
    }
    Ok(())
}

fn same_resource_identity(left: &ResourceKey, right: &ResourceKey) -> bool {
    decision::identity_matches(
        left.account.as_str() == right.account.as_str(),
        left.region.as_str() == right.region.as_str(),
        left.kind.as_str() == right.kind.as_str(),
        left.id.as_str() == right.id.as_str(),
    )
}

fn epoch_millis_length(value: EpochMillis) -> Result<usize, LifecycleCsvError> {
    let mut remaining =
        u64::try_from(value.value()).map_err(|_| LifecycleCsvError::NumericFormatting)?;
    let mut digits = 1usize;
    while remaining >= 10 {
        remaining /= 10;
        digits = digits
            .checked_add(1)
            .ok_or(LifecycleCsvError::OutputTooLarge)?;
    }
    Ok(digits)
}
