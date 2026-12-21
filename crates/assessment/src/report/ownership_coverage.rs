use crate::{
    evidence::{fact::Eligibility, view::AssessmentView},
    maps::inherited_ownership::InheritedOwnershipView,
    ownership::{
        app::{ApplicationGroup, ServiceId},
        report::{CoverageAsset, OwnershipReport},
    },
    report::{
        filter::{FilteredReport, ResourceMetadata},
        sections::ReportSections,
    },
};
use inventory_core::inventory::ResourceKey;
use thiserror::Error;

pub const MAX_OWNERSHIP_COVERAGE_BINDINGS: usize = 262_144;

/// Typed service membership and resolved ownership for one exact inventory identity.
#[derive(Clone, Copy)]
pub struct OwnershipCoverageBinding<'a> {
    resource: &'a ResourceKey,
    service: &'a ServiceId,
    deployed: bool,
    ownership: Option<&'a InheritedOwnershipView>,
}

impl<'a> OwnershipCoverageBinding<'a> {
    pub fn from_group(
        resource: &'a ResourceKey,
        group: &'a ApplicationGroup,
        deployed: bool,
        ownership: Option<&'a InheritedOwnershipView>,
    ) -> Result<Self, OwnershipCoverageError> {
        if !group.contains_resource(resource) {
            return Err(OwnershipCoverageError::ResourceOutsideServiceGroup);
        }
        if ownership.is_some_and(|view| view.resource() != resource) {
            return Err(OwnershipCoverageError::OwnershipResourceMismatch);
        }
        Ok(Self {
            resource,
            service: group.service_id(),
            deployed,
            ownership,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum OwnershipCoverageError {
    #[error("ownership evidence belongs to a different inventory resource")]
    OwnershipResourceMismatch,
    #[error("ownership coverage bindings exceed the supported bound")]
    TooManyBindings,
    #[error("ownership coverage repeats an inventory resource")]
    DuplicateBinding,
    #[error("assessment inventory section repeats a resource")]
    DuplicateInventoryResource,
    #[error("resource service metadata disagrees with the supplied service group")]
    MetadataServiceMismatch,
    #[error("resource is not a member of the supplied service group")]
    ResourceOutsideServiceGroup,
    #[error("ownership coverage binding is not in the assessment inventory section")]
    BindingOutsideInventory,
    #[error("assessment inventory resource has no typed ownership coverage binding")]
    MissingBinding,
    #[error("report selected the inventory section more than once")]
    DuplicateInventorySection,
    #[error("ownership coverage allocation failed")]
    Allocation,
}

pub(super) fn render_ownership_coverage(
    view: &AssessmentView<'_>,
    selected: &ReportSections<'_, '_>,
    filtered: &FilteredReport<'_, '_>,
    metadata: &[ResourceMetadata<'_>],
    bindings: &[OwnershipCoverageBinding<'_>],
) -> Result<String, OwnershipCoverageError> {
    if bindings.len() > MAX_OWNERSHIP_COVERAGE_BINDINGS {
        return Err(OwnershipCoverageError::TooManyBindings);
    }
    let mut ordered: Vec<&OwnershipCoverageBinding<'_>> = Vec::new();
    ordered
        .try_reserve_exact(bindings.len())
        .map_err(|_| OwnershipCoverageError::Allocation)?;
    ordered.extend(bindings.iter());
    ordered.sort_unstable_by(|left, right| left.resource.cmp(right.resource));
    if ordered
        .windows(2)
        .any(|pair| pair[0].resource == pair[1].resource)
    {
        return Err(OwnershipCoverageError::DuplicateBinding);
    }
    let inventory_count = view
        .sections()
        .iter()
        .filter(|section| section.id() == "inventory")
        .try_fold(0usize, |count, section| {
            count.checked_add(section.resource_coverage().len())
        })
        .filter(|count| *count <= MAX_OWNERSHIP_COVERAGE_BINDINGS)
        .ok_or(OwnershipCoverageError::TooManyBindings)?;
    let mut inventory_resources = Vec::new();
    inventory_resources
        .try_reserve_exact(inventory_count)
        .map_err(|_| OwnershipCoverageError::Allocation)?;
    inventory_resources.extend(
        view.sections()
            .iter()
            .filter(|section| section.id() == "inventory")
            .flat_map(|section| section.resource_coverage().iter().map(|row| row.resource())),
    );
    inventory_resources.sort_unstable();
    if inventory_resources
        .windows(2)
        .any(|pair| pair[0] == pair[1])
    {
        return Err(OwnershipCoverageError::DuplicateInventoryResource);
    }
    if ordered.iter().any(|binding| {
        inventory_resources
            .binary_search(&binding.resource)
            .is_err()
    }) {
        return Err(OwnershipCoverageError::BindingOutsideInventory);
    }
    let selected_inventory_count = selected
        .sections()
        .iter()
        .filter(|section| section.id() == "inventory")
        .count();
    if selected_inventory_count > 1 {
        return Err(OwnershipCoverageError::DuplicateInventorySection);
    }
    let selected_count = selected
        .sections()
        .iter()
        .filter(|section| section.id() == "inventory")
        .filter_map(|section| {
            filtered
                .sections()
                .iter()
                .find(|candidate| candidate.id() == section.id())
        })
        .try_fold(0usize, |count, section| {
            count.checked_add(section.resource_coverage().len())
        })
        .filter(|count| *count <= MAX_OWNERSHIP_COVERAGE_BINDINGS)
        .ok_or(OwnershipCoverageError::TooManyBindings)?;
    let mut assets = Vec::new();
    assets
        .try_reserve_exact(selected_count)
        .map_err(|_| OwnershipCoverageError::Allocation)?;
    for section in selected
        .sections()
        .iter()
        .filter(|section| section.id() == "inventory")
    {
        let projected = filtered
            .sections()
            .iter()
            .find(|candidate| candidate.id() == section.id())
            .ok_or(OwnershipCoverageError::BindingOutsideInventory)?;
        for row in projected.resource_coverage() {
            let index = ordered
                .binary_search_by(|binding| binding.resource.cmp(row.resource()))
                .map_err(|_| OwnershipCoverageError::MissingBinding)?;
            let binding = ordered
                .get(index)
                .ok_or(OwnershipCoverageError::MissingBinding)?;
            let metadata_service = metadata
                .iter()
                .find(|item| item.resource() == row.resource())
                .and_then(ResourceMetadata::service);
            let inventory_service =
                inventory_core::inventory::ServiceId::parse(binding.service.as_str()).ok();
            if inventory_service.as_ref() != metadata_service {
                return Err(OwnershipCoverageError::MetadataServiceMismatch);
            }
            if binding.deployed && row.eligibility() == Eligibility::Eligible {
                assets.push(CoverageAsset {
                    service: binding.service,
                    deployed: true,
                    eligible: true,
                    ownership: row.observed().then_some(binding.ownership).flatten(),
                });
            }
        }
    }
    Ok(OwnershipReport::from_assets(&assets).render())
}
