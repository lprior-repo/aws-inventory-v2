use inventory_core::inventory::ResourceKey;

use crate::evidence::fact::Eligibility;
use crate::evidence::view::{
    AssessmentView, MAX_RESOURCE_COVERAGE, MAX_SECTIONS, ResourceCoverageEvidence, SectionStatus,
};
use crate::report::delivery::bounds::{
    BoundsError, BoundedReport, OutputLimits, PreparedReport,
};

use super::field::{FieldError, MAX_CSV_FIELD_BYTES, append_field, encoded_field_len};

mod decision;
#[cfg(test)]
mod tests;
#[cfg(inventory_verus)]
mod proofs;

pub const OWNERSHIP_CSV_HEADER: &str = "resource_id,owner,resolution,coverage\r\n";
pub const MAX_OWNERSHIP_ASSIGNMENTS: usize = 4096;
pub const MAX_OWNERSHIP_OWNER_BYTES: usize = MAX_CSV_FIELD_BYTES;
pub const MAX_OWNERSHIP_RESOURCE_EVIDENCE: usize = MAX_SECTIONS * MAX_RESOURCE_COVERAGE;
pub const MAX_OWNERSHIP_CSV_BYTES: usize = inventory_core::record::MAX_RECORD_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OwnershipCsvError {
    #[error("resource IDs are ambiguous in ownership CSV output")]
    AmbiguousResourceId,
    #[error("owner assignments contain resources absent from the inventory view")]
    UnmatchedAssignment,
    #[error("inventory section is missing from the assessment view")]
    MissingInventorySection,
    #[error("share-safe inventory projection cannot be paired by full resource identity")]
    SafeProjectionMismatch,
    #[error("ownership CSV has too many owner assignments")]
    TooManyAssignments,
    #[error("ownership CSV resource evidence exceeds its bound")]
    TooManyResources,
    #[error("ownership CSV output exceeds the byte limit")]
    OutputTooLarge,
    #[error("unable to allocate ownership CSV output")]
    Allocation,
    #[error("resolved owner must be nonempty")]
    EmptyOwner,
    #[error(transparent)]
    Field(#[from] FieldError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrivateExportAuthorization(PrivateExportSelection);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrivateExportSelection(());

impl PrivateExportSelection {
    pub const fn deliberately_selected() -> Self {
        Self(())
    }
}

impl PrivateExportAuthorization {
    pub const fn new(selection: PrivateExportSelection) -> Self {
        Self(selection)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnershipAssignment<'a> {
    resource: &'a ResourceKey,
    owner: Option<&'a str>,
}

impl<'a> OwnershipAssignment<'a> {
    pub fn resolved(
        resource: &'a ResourceKey,
        owner: &'a str,
    ) -> Result<Self, OwnershipCsvError> {
        if !decision::owner_length_valid(owner.len()) {
            return Err(OwnershipCsvError::EmptyOwner);
        }
        encoded_field_len(owner)?;
        Ok(Self {
            resource,
            owner: Some(owner),
        })
    }

    pub const fn unresolved(resource: &'a ResourceKey) -> Self {
        Self {
            resource,
            owner: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Coverage {
    Complete,
    Partial,
    Unavailable,
    Unknown,
}

impl Coverage {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Unavailable => "unavailable",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Copy)]
struct ResourceRow<'a> {
    resource: &'a ResourceKey,
    output_id: Option<&'a str>,
    coverage: Coverage,
}

#[derive(Clone, Copy)]
struct SafeCsvResource<'a> {
    output_id: Option<&'a str>,
    coverage: Coverage,
}

type OwnerCell<'a> = decision::OwnerCell<'a>;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.resolution == decision::safe_owner_cell_spec(
        true,
        matches!(resource.coverage, Coverage::Complete | Coverage::Partial),
        binding.resolved(),
        binding.owner().is_some(),
        resource.output_id.is_some(),
    ).0,
    result.value.is_some() == decision::safe_owner_cell_spec(
        true,
        matches!(resource.coverage, Coverage::Complete | Coverage::Partial),
        binding.resolved(),
        binding.owner().is_some(),
        resource.output_id.is_some(),
    ).1,
    result.value.is_some() ==> result.resolution == decision::RESOLUTION_RESOLVED,
    result.value.is_some() ==> resource.output_id.is_some(),
))]
fn safe_owner_cell<'a>(
    binding: crate::report::redaction::SafeOwnerBinding<'a>,
    resource: &SafeCsvResource<'_>,
) -> OwnerCell<'a> {
    decision::safe_owner_cell(
        true,
        matches!(resource.coverage, Coverage::Complete | Coverage::Partial),
        binding.resolved(),
        binding.owner(),
        resource.output_id,
    )
}

fn coverage_verified(coverage: Coverage) -> bool {
    matches!(coverage, Coverage::Complete | Coverage::Partial)
}

fn private_owner<'a>(
    resource: &ResourceRow<'_>,
    assignment: &'a OwnershipAssignment<'_>,
    expose_owners: bool,
) -> OwnerCell<'a> {
    decision::safe_owner_cell(
        true,
        coverage_verified(resource.coverage),
        decision::assignment_resolved(assignment.owner.is_some()),
        assignment.owner,
        if expose_owners { resource.output_id } else { None },
    )
}

#[derive(Clone, Copy)]
struct CsvOutputPolicy {
    expose_owners: bool,
    maximum_bytes: usize,
}

#[derive(Clone, Copy)]
struct OutputCapacity {
    bytes: usize,
    exceeds_output_limit: bool,
    exceeds_delivery_limit: bool,
}

struct CapacityAccumulator {
    bytes: usize,
    maximum_bytes: usize,
    delivery_limit: u128,
    exceeds_output_limit: bool,
    exceeds_delivery_limit: bool,
}

impl CapacityAccumulator {
    fn new(maximum_bytes: usize, delivery_limit: u128) -> Self {
        let bytes = OWNERSHIP_CSV_HEADER.len();
        Self {
            bytes,
            maximum_bytes,
            delivery_limit,
            exceeds_output_limit: bytes > maximum_bytes,
            exceeds_delivery_limit: exceeds_delivery_limit(bytes, delivery_limit),
        }
    }

    fn add_row(
        &mut self,
        resource_id: &str,
        owner: OwnerCell<'_>,
        coverage: Coverage,
    ) -> Result<(), OwnershipCsvError> {
        for (index, field) in [
            resource_id,
            owner.value.unwrap_or(""),
            resolution_text(owner),
            coverage.as_str(),
        ]
        .into_iter()
        .enumerate()
        {
            let field_length = encoded_field_len(field)?;
            self.bytes = self
                .bytes
                .checked_add(field_length)
                .and_then(|length| length.checked_add(usize::from(index < 3)))
                .ok_or(OwnershipCsvError::OutputTooLarge)?;
            self.exceeds_output_limit |= self.bytes > self.maximum_bytes;
            self.exceeds_delivery_limit |= exceeds_delivery_limit(self.bytes, self.delivery_limit);
        }
        self.bytes = self
            .bytes
            .checked_add(2)
            .ok_or(OwnershipCsvError::OutputTooLarge)?;
        self.exceeds_output_limit |= self.bytes > self.maximum_bytes;
        self.exceeds_delivery_limit |= exceeds_delivery_limit(self.bytes, self.delivery_limit);
        Ok(())
    }

    fn finish(self) -> OutputCapacity {
        OutputCapacity {
            bytes: self.bytes,
            exceeds_output_limit: self.exceeds_output_limit,
            exceeds_delivery_limit: self.exceeds_delivery_limit,
        }
    }
}

fn check_capacity_plan(
    capacity: OutputCapacity,
    limits: OutputLimits,
) -> Result<(), OwnershipDeliveryError> {
    if limits.max_files() == 0 {
        return Err(BoundsError::FileLimitExceeded {
            actual: 1,
            limit: 0,
        }
        .into());
    }
    if capacity.exceeds_delivery_limit {
        let actual = u128::try_from(capacity.bytes).map_err(|_| BoundsError::SizeOverflow)?;
        return Err(BoundsError::ByteLimitExceeded {
            actual,
            limit: limits.max_bytes(),
        }
        .into());
    }
    if capacity.exceeds_output_limit {
        return Err(OwnershipCsvError::OutputTooLarge.into());
    }
    Ok(())
}

fn check_csv_capacity(capacity: OutputCapacity) -> Result<usize, OwnershipCsvError> {
    if capacity.exceeds_output_limit {
        Err(OwnershipCsvError::OutputTooLarge)
    } else {
        Ok(capacity.bytes)
    }
}

pub fn encode_private_ownership_csv(
    view: &AssessmentView<'_>,
    assignments: &[OwnershipAssignment<'_>],
    _authorization: PrivateExportAuthorization,
) -> Result<String, OwnershipCsvError> {
    validate_owner_assignments(assignments)?;
    let section = view
        .section("inventory")
        .ok_or(OwnershipCsvError::MissingInventorySection)?;
    encode_from_resources(
        collect_resources(section)?,
        assignments,
        CsvOutputPolicy {
            expose_owners: true,
            maximum_bytes: MAX_OWNERSHIP_CSV_BYTES,
        },
    )
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum OwnershipDeliveryError {
    #[error(transparent)]
    Csv(#[from] OwnershipCsvError),
    #[error(transparent)]
    Bounds(#[from] BoundsError),
}

pub fn prepare_private_ownership_export(
    view: &AssessmentView<'_>,
    assignments: &[OwnershipAssignment<'_>],
    _authorization: PrivateExportAuthorization,
    limits: OutputLimits,
) -> Result<PreparedReport, OwnershipDeliveryError> {
    validate_owner_assignments(assignments)?;
    limits.validate()?;
    let section = view
        .section("inventory")
        .ok_or(OwnershipCsvError::MissingInventorySection)?;
    let resources = collect_resources(section)?;
    let ordered = order_assignments(&resources, assignments)?;
    let policy = CsvOutputPolicy {
        expose_owners: true,
        maximum_bytes: MAX_OWNERSHIP_CSV_BYTES,
    };
    let capacity = output_capacity(&resources, &ordered, policy, limits.max_bytes())?;
    check_capacity_plan(capacity, limits)?;
    let encoded = encode_ordered_resources(&resources, &ordered, policy, capacity.bytes)?;
    Ok(prepare_ownership_artifact(&encoded, limits)?)
}

pub fn prepare_share_safe_ownership_export(
    report: &crate::report::redaction::ShareSafeReport,
    limits: OutputLimits,
) -> Result<PreparedReport, OwnershipDeliveryError> {
    limits.validate()?;
    let capacity = safe_output_capacity(
        report,
        MAX_OWNERSHIP_CSV_BYTES,
        limits.max_bytes(),
    )?;
    check_capacity_plan(capacity, limits)?;
    let encoded = encode_share_safe_ownership_csv_with_capacity(report, capacity.bytes)?;
    Ok(prepare_ownership_artifact(&encoded, limits)?)
}

fn prepare_ownership_artifact(
    encoded: &str,
    limits: OutputLimits,
) -> Result<PreparedReport, BoundsError> {
    let file = encoded.as_bytes();
    crate::report::delivery::bounds::plan_delivery(&[file], limits)?;
    let mut report = BoundedReport::new(limits);
    report.reserve_file()?;
    report.write_chunk(file)?;
    report.finish_file()?;
    report.finish()
}

pub fn encode_share_safe_ownership_csv(
    report: &crate::report::redaction::ShareSafeReport,
) -> Result<String, OwnershipCsvError> {
    let capacity = safe_output_capacity(report, MAX_OWNERSHIP_CSV_BYTES, u128::MAX)?;
    encode_share_safe_ownership_csv_with_capacity(report, check_csv_capacity(capacity)?)
}

fn encode_share_safe_ownership_csv_with_capacity(
    report: &crate::report::redaction::ShareSafeReport,
    capacity: usize,
) -> Result<String, OwnershipCsvError> {
    let mut output = String::new();
    output
        .try_reserve_exact(capacity)
        .map_err(|_| OwnershipCsvError::Allocation)?;
    output.push_str(OWNERSHIP_CSV_HEADER);
    for safe in report.inventory_resources() {
        let resource = SafeCsvResource {
            output_id: safe.resource_id(),
            coverage: safe_coverage(safe),
        };
        for binding in safe.ownership_bindings() {
            write_safe_binding(&mut output, &resource, binding)?;
        }
    }
    if output.len() > MAX_OWNERSHIP_CSV_BYTES {
        return Err(OwnershipCsvError::OutputTooLarge);
    }
    Ok(output)
}

fn safe_output_capacity(
    report: &crate::report::redaction::ShareSafeReport,
    maximum_bytes: usize,
    delivery_limit: u128,
) -> Result<OutputCapacity, OwnershipCsvError> {
    let mut capacity = CapacityAccumulator::new(maximum_bytes, delivery_limit);
    let mut rows = 0usize;
    let mut resources = 0usize;
    let mut identities: Vec<&str> = Vec::new();
    for safe in report.inventory_resources() {
        resources = resources
            .checked_add(1)
            .ok_or(OwnershipCsvError::TooManyResources)?;
        if resources > MAX_OWNERSHIP_RESOURCE_EVIDENCE {
            return Err(OwnershipCsvError::TooManyResources);
        }
        if safe.section_id() != Some("inventory") {
            return Err(OwnershipCsvError::SafeProjectionMismatch);
        }
        let output_id = safe.resource_id();
        let resource_id = output_id.unwrap_or("");
        if !resource_id.is_empty() {
            identities
                .try_reserve(1)
                .map_err(|_| OwnershipCsvError::Allocation)?;
            identities.push(resource_id);
        }
        let coverage = safe_coverage(safe);
        let resource = SafeCsvResource {
            output_id,
            coverage,
        };
        let mut binding_count = 0usize;
        for binding in safe.ownership_bindings() {
            binding_count = binding_count
                .checked_add(1)
                .ok_or(OwnershipCsvError::TooManyAssignments)?;
            rows = rows.checked_add(1).ok_or(OwnershipCsvError::TooManyAssignments)?;
            if binding_count > crate::report::redaction::MAX_OWNER_BINDINGS_PER_RESOURCE
                || rows > crate::report::redaction::MAX_OWNER_BINDING_ROWS
            {
                return Err(OwnershipCsvError::TooManyAssignments);
            }
            let cell = safe_owner_cell(binding, &resource);
            capacity.add_row(resource_id, cell, coverage)?;
        }
        if binding_count == 0 {
            return Err(OwnershipCsvError::SafeProjectionMismatch);
        }
    }
    identities.sort_unstable();
    if identities
        .array_windows::<2>()
        .any(|[left, right]| left == right)
    {
        return Err(OwnershipCsvError::AmbiguousResourceId);
    }
    Ok(capacity.finish())
}

fn write_safe_binding(
    output: &mut String,
    resource: &SafeCsvResource<'_>,
    binding: crate::report::redaction::SafeOwnerBinding<'_>,
) -> Result<(), OwnershipCsvError> {
    write_serialized_row(
        output,
        resource.output_id.unwrap_or(""),
        safe_owner_cell(binding, resource),
        resource.coverage,
    )
}


fn safe_coverage(row: crate::report::redaction::SafeResourceRow<'_>) -> Coverage {
    if row.eligibility() == Some("unknown") || row.observed() != Some(true) {
        return Coverage::Unknown;
    }
    match row.section_status() {
        Some("partial") => Coverage::Partial,
        Some("unavailable") => Coverage::Unavailable,
        Some("complete") => Coverage::Complete,
        _ => Coverage::Unknown,
    }
}

fn encode_from_resources(
    resources: Vec<ResourceRow<'_>>,
    assignments: &[OwnershipAssignment<'_>],
    policy: CsvOutputPolicy,
) -> Result<String, OwnershipCsvError> {
    let ordered_assignments = order_assignments(&resources, assignments)?;
    let capacity = output_capacity(&resources, &ordered_assignments, policy, u128::MAX)?;
    encode_ordered_resources(
        &resources,
        &ordered_assignments,
        policy,
        check_csv_capacity(capacity)?,
    )
}

fn order_assignments<'a>(
    resources: &[ResourceRow<'_>],
    assignments: &'a [OwnershipAssignment<'a>],
) -> Result<Vec<OwnershipAssignment<'a>>, OwnershipCsvError> {
    validate_owner_assignments(assignments)?;
    let mut ordered = Vec::new();
    ordered
        .try_reserve_exact(assignments.len())
        .map_err(|_| OwnershipCsvError::Allocation)?;
    ordered.extend(assignments.iter().copied());
    ordered.sort_unstable_by(compare_assignments);
    ordered.dedup();
    ensure_assignments_observed(resources, &ordered)?;
    Ok(ordered)
}

fn encode_ordered_resources(
    resources: &[ResourceRow<'_>],
    assignments: &[OwnershipAssignment<'_>],
    policy: CsvOutputPolicy,
    capacity: usize,
) -> Result<String, OwnershipCsvError> {
    let mut output = String::new();
    output
        .try_reserve_exact(capacity)
        .map_err(|_| OwnershipCsvError::Allocation)?;
    output.push_str(OWNERSHIP_CSV_HEADER);
    write_rows(&mut output, resources, assignments, policy.expose_owners)?;
    Ok(output)
}

fn validate_owner_assignments(
    assignments: &[OwnershipAssignment<'_>],
) -> Result<(), OwnershipCsvError> {
    if assignments.len() > MAX_OWNERSHIP_ASSIGNMENTS {
        return Err(OwnershipCsvError::TooManyAssignments);
    }
    Ok(())
}

fn sort_and_reject_ambiguous_ids(
    resources: &mut [ResourceRow<'_>],
) -> Result<(), OwnershipCsvError> {
    resources.sort_unstable_by(|left, right| {
        left.resource
            .id
            .as_str()
            .cmp(right.resource.id.as_str())
            .then_with(|| left.resource.cmp(right.resource))
            .then_with(|| right.coverage.cmp(&left.coverage))
    });
    if resources.array_windows::<2>().any(|[left, right]| {
        left.resource.id == right.resource.id && left.resource != right.resource
    }) {
        return Err(OwnershipCsvError::AmbiguousResourceId);
    }
    resources.sort_unstable_by(|left, right| {
        left.resource
            .cmp(right.resource)
            .then_with(|| right.coverage.cmp(&left.coverage))
    });
    Ok(())
}

fn collect_resources<'a>(
    section: &crate::evidence::view::SectionView<'a>,
) -> Result<Vec<ResourceRow<'a>>, OwnershipCsvError> {
    let evidence_count = section.resource_coverage().len();
    if evidence_count > MAX_OWNERSHIP_RESOURCE_EVIDENCE {
        return Err(OwnershipCsvError::TooManyResources);
    }
    let mut resources = Vec::new();
    resources
        .try_reserve_exact(evidence_count)
        .map_err(|_| OwnershipCsvError::Allocation)?;
    for evidence in section.resource_coverage() {
        resources.push(ResourceRow {
            resource: evidence.resource(),
            output_id: Some(evidence.resource().id.as_str()),
            coverage: evidence_coverage(section.status(), evidence),
        });
    }
    sort_and_reject_ambiguous_ids(&mut resources)?;
    resources.dedup_by(|later, earlier| later.resource == earlier.resource);
    Ok(resources)
}

fn evidence_coverage(status: SectionStatus, evidence: &ResourceCoverageEvidence<'_>) -> Coverage {
    if evidence.eligibility() == Eligibility::Unknown || !evidence.observed() {
        return Coverage::Unknown;
    }
    match status {
        SectionStatus::Unknown => Coverage::Unknown,
        SectionStatus::Unavailable => Coverage::Unavailable,
        SectionStatus::Partial => Coverage::Partial,
        SectionStatus::Complete => Coverage::Complete,
    }
}

fn ensure_assignments_observed(
    resources: &[ResourceRow<'_>],
    assignments: &[OwnershipAssignment<'_>],
) -> Result<(), OwnershipCsvError> {
    let mut resource_index = 0usize;
    for assignment in assignments {
        while resources
            .get(resource_index)
            .is_some_and(|resource| resource.resource < assignment.resource)
        {
            resource_index = resource_index
                .checked_add(1)
                .ok_or(OwnershipCsvError::UnmatchedAssignment)?;
        }
        if !resources
            .get(resource_index)
            .is_some_and(|resource| resource.resource == assignment.resource)
        {
            return Err(OwnershipCsvError::UnmatchedAssignment);
        }
    }
    Ok(())
}

fn compare_assignments(
    left: &OwnershipAssignment<'_>,
    right: &OwnershipAssignment<'_>,
) -> std::cmp::Ordering {
    left.resource
        .cmp(right.resource)
        .then_with(|| left.owner.cmp(&right.owner))
}

fn output_capacity(
    resources: &[ResourceRow<'_>],
    assignments: &[OwnershipAssignment<'_>],
    policy: CsvOutputPolicy,
    delivery_limit: u128,
) -> Result<OutputCapacity, OwnershipCsvError> {
    let mut capacity = CapacityAccumulator::new(policy.maximum_bytes, delivery_limit);
    let mut assignment_index = 0usize;
    for resource in resources {
        while assignments
            .get(assignment_index)
            .is_some_and(|assignment| assignment.resource < resource.resource)
        {
            assignment_index = assignment_index
                .checked_add(1)
                .ok_or(OwnershipCsvError::OutputTooLarge)?;
        }
        let start = assignment_index;
        while assignments
            .get(assignment_index)
            .is_some_and(|assignment| assignment.resource == resource.resource)
        {
            let assignment = assignments
                .get(assignment_index)
                .ok_or(OwnershipCsvError::TooManyAssignments)?;
            capacity.add_row(
                resource.output_id.unwrap_or(""),
                private_owner(resource, assignment, policy.expose_owners),
                resource.coverage,
            )?;
            assignment_index = assignment_index
                .checked_add(1)
                .ok_or(OwnershipCsvError::OutputTooLarge)?;
        }
        if start == assignment_index {
            capacity.add_row(
                resource.output_id.unwrap_or(""),
                empty_owner_cell(resource.coverage),
                resource.coverage,
            )?;
        }
    }
    Ok(capacity.finish())
}


fn exceeds_delivery_limit(bytes: usize, limit: u128) -> bool {
    u128::try_from(bytes).map_or(true, |bytes| bytes > limit)
}

fn write_rows(
    output: &mut String,
    resources: &[ResourceRow<'_>],
    assignments: &[OwnershipAssignment<'_>],
    expose_owners: bool,
) -> Result<(), OwnershipCsvError> {
    let mut assignment_index = 0usize;
    for resource in resources {
        while assignments
            .get(assignment_index)
            .is_some_and(|assignment| assignment.resource < resource.resource)
        {
            assignment_index = assignment_index
                .checked_add(1)
                .ok_or(OwnershipCsvError::OutputTooLarge)?;
        }
        let start = assignment_index;
        while assignments
            .get(assignment_index)
            .is_some_and(|assignment| assignment.resource == resource.resource)
        {
            let assignment = assignments
                .get(assignment_index)
                .ok_or(OwnershipCsvError::TooManyAssignments)?;
            write_row(
                output,
                resource,
                private_owner(resource, assignment, expose_owners),
            )?;
            assignment_index = assignment_index
                .checked_add(1)
                .ok_or(OwnershipCsvError::OutputTooLarge)?;
        }
        if start == assignment_index {
            write_row(
                output,
                resource,
                empty_owner_cell(resource.coverage),
            )?;
        }
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    requires owner.value.is_none() || owner.resolution == decision::RESOLUTION_RESOLVED,
    ensures result.is_ok() ==> owner.value.is_none() || resolution_text(owner)@ == "resolved"@,
))]
fn write_row(
    output: &mut String,
    resource: &ResourceRow<'_>,
    owner: OwnerCell<'_>,
) -> Result<(), OwnershipCsvError> {
    write_serialized_row(
        output,
        resource.output_id.unwrap_or(""),
        owner,
        resource.coverage,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    requires owner.value.is_none() || owner.resolution == decision::RESOLUTION_RESOLVED,
    ensures result.is_ok() ==> owner.value.is_none() || resolution_text(owner)@ == "resolved"@,
))]
fn write_serialized_row(
    output: &mut String,
    resource_id: &str,
    owner: OwnerCell<'_>,
    coverage: Coverage,
) -> Result<(), OwnershipCsvError> {
    append_field(output, resource_id)?;
    output.push(',');
    append_field(output, owner.value.unwrap_or(""))?;
    output.push(',');
    output.push_str(resolution_text(owner));
    output.push(',');
    output.push_str(coverage.as_str());
    output.push_str("\r\n");
    Ok(())
}

fn empty_owner_cell(coverage: Coverage) -> OwnerCell<'static> {
    decision::safe_owner_cell(
        coverage != Coverage::Unknown,
        matches!(coverage, Coverage::Complete | Coverage::Partial),
        false,
        None,
        Some("selected"),
    )
}
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    owner.resolution == decision::RESOLUTION_UNKNOWN ==> result@ == "unknown"@,
    owner.resolution == decision::RESOLUTION_UNRESOLVED ==> result@ == "unresolved"@,
    owner.resolution == decision::RESOLUTION_UNVERIFIED ==> result@ == "unverified"@,
    owner.resolution == decision::RESOLUTION_RESOLVED ==> result@ == "resolved"@,
    owner.resolution == decision::RESOLUTION_WITHHELD ==> result@ == "withheld"@,
))]
fn resolution_text(owner: OwnerCell<'_>) -> &'static str {
    match owner.resolution {
        decision::RESOLUTION_UNKNOWN => "unknown",
        decision::RESOLUTION_UNRESOLVED => "unresolved",
        decision::RESOLUTION_UNVERIFIED => "unverified",
        decision::RESOLUTION_RESOLVED => "resolved",
        _ => "withheld",
    }
}

