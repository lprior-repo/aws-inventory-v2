use crate::{
    evidence::{fact::Eligibility, view::AssessmentView},
    maps::inherited_ownership::InheritedOwnershipView,
    ownership::{
        app::{ApplicationGroup, ServiceId},
        report::{CoverageAsset, OwnershipReport},
    },
    report::{
        filter::{FilteredReport, FilteredSection, ResourceMetadata},
        sections::ReportSections,
    },
};
use inventory_core::inventory::ResourceKey;
use thiserror::Error;

pub const MAX_OWNERSHIP_COVERAGE_BINDINGS: usize = 262_144;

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
    #[error("ownership service metadata disagrees with the service group")]
    ServiceMetadataMismatch,
}

pub(super) fn ownership_coverage_report(
    view: &AssessmentView<'_>,
    selected: &ReportSections<'_, '_>,
    filtered: &FilteredReport<'_, '_>,
    metadata: &[ResourceMetadata<'_>],
    bindings: &[OwnershipCoverageBinding<'_>],
) -> Result<OwnershipReport, OwnershipCoverageError> {
    if bindings.len() > MAX_OWNERSHIP_COVERAGE_BINDINGS {
        return Err(OwnershipCoverageError::TooManyBindings);
    }
    let ordered = ordered_bindings(bindings)?;
    let inventory_resources = inventory_resources(view)?;
    if ordered.iter().any(|binding| {
        inventory_resources
            .binary_search(&binding.resource)
            .is_err()
    }) {
        return Err(OwnershipCoverageError::BindingOutsideInventory);
    }
    let assets = coverage_assets(selected, filtered, &ordered, metadata)?;
    Ok(OwnershipReport::from_assets(&assets))
}

fn ordered_bindings<'a, 'data>(
    bindings: &'a [OwnershipCoverageBinding<'data>],
) -> Result<Vec<&'a OwnershipCoverageBinding<'data>>, OwnershipCoverageError> {
    let mut ordered: Vec<&'a OwnershipCoverageBinding<'data>> =
        crate::try_vec_exact(bindings.len(), OwnershipCoverageError::Allocation)?;
    ordered.extend(bindings.iter());
    ordered.sort_unstable_by(|left, right| left.resource.cmp(right.resource));
    if ordered
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left.resource == right.resource))
    {
        return Err(OwnershipCoverageError::DuplicateBinding);
    }
    Ok(ordered)
}

fn inventory_resources<'data>(
    view: &AssessmentView<'data>,
) -> Result<Vec<&'data ResourceKey>, OwnershipCoverageError> {
    let inventory_count = view
        .sections()
        .iter()
        .filter(|section| section.id() == "inventory")
        .try_fold(0usize, |count, section| {
            count.checked_add(section.resource_coverage().len())
        })
        .filter(|count| *count <= MAX_OWNERSHIP_COVERAGE_BINDINGS)
        .ok_or(OwnershipCoverageError::TooManyBindings)?;
    let mut resources = crate::try_vec_exact(inventory_count, OwnershipCoverageError::Allocation)?;
    resources.extend(
        view.sections()
            .iter()
            .filter(|section| section.id() == "inventory")
            .flat_map(|section| section.resource_coverage().iter().map(|row| row.resource())),
    );
    resources.sort_unstable();
    if resources
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left == right))
    {
        return Err(OwnershipCoverageError::DuplicateInventoryResource);
    }
    Ok(resources)
}

fn coverage_assets<'a>(
    selected: &ReportSections<'_, '_>,
    filtered: &FilteredReport<'_, '_>,
    ordered: &[&OwnershipCoverageBinding<'a>],
    metadata: &[ResourceMetadata<'_>],
) -> Result<Vec<CoverageAsset<'a>>, OwnershipCoverageError> {
    let inventory = selected
        .sections()
        .iter()
        .filter(|section| section.id() == "inventory");
    if inventory.clone().count() > 1 {
        return Err(OwnershipCoverageError::DuplicateInventorySection);
    }
    let selected_count = inventory
        .clone()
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
    let mut assets = crate::try_vec_exact(selected_count, OwnershipCoverageError::Allocation)?;
    for section in inventory {
        let projected = filtered
            .sections()
            .iter()
            .find(|candidate| candidate.id() == section.id())
            .ok_or(OwnershipCoverageError::BindingOutsideInventory)?;
        append_section_assets(&mut assets, projected, ordered, metadata)?;
    }
    Ok(assets)
}

fn append_section_assets<'a>(
    assets: &mut Vec<CoverageAsset<'a>>,
    section: &FilteredSection<'_, '_>,
    ordered: &[&OwnershipCoverageBinding<'a>],
    metadata: &[ResourceMetadata<'_>],
) -> Result<(), OwnershipCoverageError> {
    for row in section.resource_coverage() {
        let index = ordered
            .binary_search_by(|binding| binding.resource.cmp(row.resource()))
            .map_err(|_| OwnershipCoverageError::MissingBinding)?;
        let binding = ordered
            .get(index)
            .ok_or(OwnershipCoverageError::MissingBinding)?;
        if let Some(service) = metadata
            .iter()
            .find(|entry| entry.resource() == row.resource())
            .and_then(ResourceMetadata::service)
            && binding.service.as_str() != service.as_str()
        {
            return Err(OwnershipCoverageError::ServiceMetadataMismatch);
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
    Ok(())
}
