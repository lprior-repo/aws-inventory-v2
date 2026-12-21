use std::collections::HashMap;

use inventory_core::inventory::{AccountId, Region, ResourceKey, ScopeKey, ServiceId};
use thiserror::Error;

use crate::evidence::view::{
    AssessmentView, FindingView, ResourceCoverageEvidence, ScopeExplanation, ScopeOutcomeEvidence,
    SectionView, SourceLink,
};

#[path = "filter/decision.rs"]
mod decision;

pub const MAX_RESOURCE_METADATA: usize = 262_144;
pub const MAX_LIFECYCLE_VALUE_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterDimension {
    Account,
    Region,
    Service,
    Lifecycle,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum FilterError {
    #[error("invalid {dimension:?} selector")]
    InvalidSelector { dimension: FilterDimension },
    #[error("resource metadata contains a duplicate full resource identity")]
    DuplicateMetadata,
    #[error("resource metadata exceeds the bounded input limit")]
    TooManyMetadata,
    #[error("resource metadata references a resource absent from the view")]
    MetadataWithoutResource,
    #[error("report filter allocation failed")]
    Allocation,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum LifecycleStateError {
    #[error("lifecycle state must not be empty")]
    Empty,
    #[error("lifecycle state has {actual_bytes} bytes, max {max_bytes}")]
    TooLong {
        actual_bytes: usize,
        max_bytes: usize,
    },
    #[error("lifecycle state contains a control character")]
    ControlCharacter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LifecycleState<'a>(&'a str);

impl<'a> LifecycleState<'a> {
    pub fn new(value: &'a str) -> Result<Self, LifecycleStateError> {
        if value.is_empty() {
            return Err(LifecycleStateError::Empty);
        }
        if value.len() > MAX_LIFECYCLE_VALUE_BYTES {
            return Err(LifecycleStateError::TooLong {
                actual_bytes: value.len(),
                max_bytes: MAX_LIFECYCLE_VALUE_BYTES,
            });
        }
        if value.chars().any(char::is_control) {
            return Err(LifecycleStateError::ControlCharacter);
        }
        Ok(Self(value))
    }

    pub fn as_str(self) -> &'a str {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceMetadata<'a> {
    resource: &'a ResourceKey,
    service: Option<&'a ServiceId>,
    lifecycle: Option<LifecycleState<'a>>,
}

impl<'a> ResourceMetadata<'a> {
    pub fn new(
        resource: &'a ResourceKey,
        service: Option<&'a ServiceId>,
        lifecycle: Option<LifecycleState<'a>>,
    ) -> Self {
        Self {
            resource,
            service,
            lifecycle,
        }
    }

    pub fn resource(&self) -> &'a ResourceKey {
        self.resource
    }

    pub fn service(&self) -> Option<&'a ServiceId> {
        self.service
    }

    pub fn lifecycle(&self) -> Option<LifecycleState<'a>> {
        self.lifecycle
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReportFilter<'a> {
    account: Option<&'a str>,
    region: Option<&'a str>,
    service: Option<&'a str>,
    lifecycle: Option<LifecycleState<'a>>,
}

impl<'a> ReportFilter<'a> {
    pub fn new(
        account: Option<&'a str>,
        region: Option<&'a str>,
        service: Option<&'a str>,
        lifecycle: Option<LifecycleState<'a>>,
    ) -> Result<Self, FilterError> {
        let account_valid = account.is_none_or(AccountId::is_valid);
        let region_valid = region.is_none_or(Region::is_valid);
        let service_valid = service.is_none_or(ServiceId::is_valid);
        if !decision::selectors_valid(account_valid, region_valid, service_valid, true) {
            let dimension = match decision::invalid_selector_dimension(
                account_valid,
                region_valid,
                service_valid,
            ) {
                0 => FilterDimension::Account,
                1 => FilterDimension::Region,
                _ => FilterDimension::Service,
            };
            return Err(FilterError::InvalidSelector { dimension });
        }
        Ok(Self {
            account,
            region,
            service,
            lifecycle,
        })
    }

    pub fn is_empty(self) -> bool {
        self.account.is_none()
            && self.region.is_none()
            && self.service.is_none()
            && self.lifecycle.is_none()
    }

    pub fn account(&self) -> Option<&'a str> {
        self.account
    }

    pub fn region(&self) -> Option<&'a str> {
        self.region
    }

    pub fn service(&self) -> Option<&'a str> {
        self.service
    }

    pub fn lifecycle(&self) -> Option<LifecycleState<'a>> {
        self.lifecycle
    }

    pub fn project<'view, 'data>(
        self,
        view: &'view AssessmentView<'data>,
        metadata: &[ResourceMetadata<'data>],
    ) -> Result<FilteredReport<'view, 'data>, FilterError> {
        project_report(view, self, metadata)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    fn resource_matches(
        self,
        resource: &ResourceKey,
        metadata: Option<&ResourceMetadata<'_>>,
    ) -> ResourceMatch {
        let service = metadata.and_then(|item| item.service);
        let lifecycle = metadata.and_then(|item| item.lifecycle);
        let account_equal = self
            .account
            .is_none_or(|value| decision::strings_equal(value, resource.account.as_str()));
        let region_equal = self
            .region
            .is_none_or(|value| decision::strings_equal(value, resource.region.as_str()));
        let service_equal = match (self.service, service) {
            (Some(selector), Some(value)) => decision::strings_equal(selector, value.as_str()),
            _ => true,
        };
        let lifecycle_equal = match (self.lifecycle, lifecycle) {
            (Some(selector), Some(value)) => {
                decision::strings_equal(selector.as_str(), value.as_str())
            }
            _ => true,
        };
        let account_compatible =
            decision::field_matches(self.account.is_some(), true, account_equal);
        let region_compatible = decision::field_matches(self.region.is_some(), true, region_equal);
        let service_compatible =
            decision::field_matches(self.service.is_some(), service.is_some(), service_equal);
        let lifecycle_compatible = decision::field_matches(
            self.lifecycle.is_some(),
            lifecycle.is_some(),
            lifecycle_equal,
        );
        let retained = decision::resource_compatible(
            account_compatible,
            region_compatible,
            service_compatible,
            lifecycle_compatible,
        );
        let mut unknown = UnknownDimensions::default();
        if service.is_none() {
            unknown.insert(FilterDimension::Service);
        }
        if lifecycle.is_none() {
            unknown.insert(FilterDimension::Lifecycle);
        }
        ResourceMatch { retained, unknown }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    fn scope_matches(
        self,
        scope: &ScopeKey,
        metadata: Option<&ResourceMetadata<'_>>,
    ) -> ResourceMatch {
        let lifecycle = metadata.and_then(|item| item.lifecycle);
        let parent_outcome = scope
            .parent()
            .map(|parent| self.resource_matches(parent, metadata));
        let parent_retained = parent_outcome.is_none_or(|outcome| outcome.retained);
        let account_equal = self
            .account
            .is_none_or(|value| decision::strings_equal(value, scope.account().as_str()));
        let region_equal = self
            .region
            .is_none_or(|value| decision::strings_equal(value, scope.region().as_str()));
        let service_equal = self
            .service
            .is_none_or(|value| decision::strings_equal(value, scope.service().as_str()));
        let lifecycle_equal = match (self.lifecycle, lifecycle) {
            (Some(selector), Some(value)) => {
                decision::strings_equal(selector.as_str(), value.as_str())
            }
            _ => true,
        };
        let account_compatible =
            decision::field_matches(self.account.is_some(), true, account_equal);
        let region_compatible = decision::field_matches(self.region.is_some(), true, region_equal);
        let service_compatible =
            decision::field_matches(self.service.is_some(), true, service_equal);
        let lifecycle_compatible = decision::field_matches(
            self.lifecycle.is_some(),
            lifecycle.is_some(),
            lifecycle_equal,
        );
        let scope_retained = decision::resource_compatible(
            account_compatible,
            region_compatible,
            service_compatible,
            lifecycle_compatible,
        );
        let retained = decision::scope_parent_compatible(parent_retained, scope_retained);
        let mut unknown = UnknownDimensions::default();
        if lifecycle.is_none() {
            unknown.insert(FilterDimension::Lifecycle);
        }
        ResourceMatch { retained, unknown }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnknownDimensions(u8);

impl UnknownDimensions {
    fn insert(&mut self, dimension: FilterDimension) {
        self.0 |= match dimension {
            FilterDimension::Account => 1,
            FilterDimension::Region => 2,
            FilterDimension::Service => 4,
            FilterDimension::Lifecycle => 8,
        };
    }

    fn extend(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn contains(self, dimension: FilterDimension) -> bool {
        let bit = match dimension {
            FilterDimension::Account => 1,
            FilterDimension::Region => 2,
            FilterDimension::Service => 4,
            FilterDimension::Lifecycle => 8,
        };
        self.0 & bit != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResourceMatch {
    retained: bool,
    unknown: UnknownDimensions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownResource<'a> {
    section_id: &'a str,
    resource: &'a ResourceKey,
    dimensions: UnknownDimensions,
}

impl<'a> UnknownResource<'a> {
    pub fn section_id(self) -> &'a str {
        self.section_id
    }

    pub fn resource(self) -> &'a ResourceKey {
        self.resource
    }

    pub fn dimensions(self) -> UnknownDimensions {
        self.dimensions
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownScope<'a> {
    section_id: &'a str,
    scope: &'a ScopeKey,
    dimensions: UnknownDimensions,
}

impl<'a> UnknownScope<'a> {
    pub fn section_id(self) -> &'a str {
        self.section_id
    }

    pub fn scope(self) -> &'a ScopeKey {
        self.scope
    }

    pub fn dimensions(self) -> UnknownDimensions {
        self.dimensions
    }
}

#[derive(Debug, PartialEq)]
pub struct FilteredSection<'view, 'data> {
    source: &'view SectionView<'data>,
    findings: Vec<FindingView<'data>>,
    resource_coverage: Vec<ResourceCoverageEvidence<'data>>,
    scope_outcomes: Vec<ScopeOutcomeEvidence<'data>>,
    scope_explanations: Vec<ScopeExplanation<'data>>,
    source_links: Vec<&'view SourceLink<'data>>,
}

impl<'view, 'data> FilteredSection<'view, 'data> {
    pub fn id(&self) -> &'data str {
        self.source.id()
    }

    pub fn source_status(&self) -> crate::evidence::view::SectionStatus {
        self.source.status()
    }

    pub fn source_eligible_resources(&self) -> crate::evidence::view::ResourceDenominator {
        self.source.eligible_resources()
    }

    pub fn source_default_resources(&self) -> crate::evidence::view::ResourceDenominator {
        self.source.default_resources()
    }

    pub fn source_expected_scopes(&self) -> crate::evidence::view::ScopeDenominator {
        self.source.expected_scopes()
    }

    pub fn source_unknown_resources(&self) -> u32 {
        self.source.unknown_resources()
    }

    pub fn source_scope_counts(&self) -> (u32, u32, u32, u32) {
        (
            self.source.complete_scopes(),
            self.source.partial_scopes(),
            self.source.unavailable_scopes(),
            self.source.unknown_scopes(),
        )
    }

    pub fn observed_at_ms(&self) -> u64 {
        self.source.observed_at_ms()
    }

    pub fn findings(&self) -> &[FindingView<'data>] {
        &self.findings
    }

    pub fn resource_coverage(&self) -> &[ResourceCoverageEvidence<'data>] {
        &self.resource_coverage
    }

    pub fn scope_outcomes(&self) -> &[ScopeOutcomeEvidence<'data>] {
        &self.scope_outcomes
    }

    pub fn scope_explanations(&self) -> &[ScopeExplanation<'data>] {
        &self.scope_explanations
    }

    pub fn source_links(&self) -> &[&'view SourceLink<'data>] {
        &self.source_links
    }

    pub const fn coverage_is_recomputed(&self) -> bool {
        false
    }

    pub const fn is_green(&self) -> bool {
        false
    }
}

#[derive(Debug, PartialEq)]
pub struct FilteredReport<'view, 'data> {
    sections: Vec<FilteredSection<'view, 'data>>,
    historical_sections: Vec<FilteredSection<'view, 'data>>,
    source_was_green: bool,
    had_rejected_sections: bool,
    unknown_resources: Vec<UnknownResource<'data>>,
    unknown_scopes: Vec<UnknownScope<'data>>,
}

impl<'view, 'data> FilteredReport<'view, 'data> {
    pub fn sections(&self) -> &[FilteredSection<'view, 'data>] {
        &self.sections
    }

    pub fn historical_sections(&self) -> &[FilteredSection<'view, 'data>] {
        &self.historical_sections
    }

    pub fn source_was_green(&self) -> bool {
        self.source_was_green
    }

    pub fn had_rejected_sections(&self) -> bool {
        self.had_rejected_sections
    }

    pub fn unknown_resources(&self) -> &[UnknownResource<'data>] {
        &self.unknown_resources
    }

    pub fn unknown_scopes(&self) -> &[UnknownScope<'data>] {
        &self.unknown_scopes
    }

    pub const fn coverage_is_recomputed(&self) -> bool {
        false
    }

    pub const fn is_green(&self) -> bool {
        false
    }
}

/// Unknown-metadata rows shared by every projected section, with hash indexes
/// from (section id, key) to their position so repeated rows merge in O(1).
#[derive(Default)]
struct UnknownRows<'data> {
    resources: Vec<UnknownResource<'data>>,
    resource_positions: HashMap<(&'data str, &'data ResourceKey), usize>,
    scopes: Vec<UnknownScope<'data>>,
    scope_positions: HashMap<(&'data str, &'data ScopeKey), usize>,
}

impl<'data> UnknownRows<'data> {
    fn add_resource(
        &mut self,
        section_id: &'data str,
        resource: &'data ResourceKey,
        dimensions: UnknownDimensions,
    ) -> Result<(), FilterError> {
        if let Some(existing) = self
            .resource_positions
            .get(&(section_id, resource))
            .and_then(|position| self.resources.get_mut(*position))
        {
            existing.dimensions.extend(dimensions);
            return Ok(());
        }
        self.resources
            .try_reserve(1)
            .map_err(|_| FilterError::Allocation)?;
        self.resource_positions
            .try_reserve(1)
            .map_err(|_| FilterError::Allocation)?;
        self.resource_positions
            .insert((section_id, resource), self.resources.len());
        self.resources.push(UnknownResource {
            section_id,
            resource,
            dimensions,
        });
        Ok(())
    }

    fn add_scope(
        &mut self,
        section_id: &'data str,
        scope: &'data ScopeKey,
        dimensions: UnknownDimensions,
    ) -> Result<(), FilterError> {
        if let Some(existing) = self
            .scope_positions
            .get(&(section_id, scope))
            .and_then(|position| self.scopes.get_mut(*position))
        {
            existing.dimensions.extend(dimensions);
            return Ok(());
        }
        self.scopes
            .try_reserve(1)
            .map_err(|_| FilterError::Allocation)?;
        self.scope_positions
            .try_reserve(1)
            .map_err(|_| FilterError::Allocation)?;
        self.scope_positions
            .insert((section_id, scope), self.scopes.len());
        self.scopes.push(UnknownScope {
            section_id,
            scope,
            dimensions,
        });
        Ok(())
    }
}

pub fn project_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
    filter: ReportFilter<'_>,
    metadata: &[ResourceMetadata<'data>],
) -> Result<FilteredReport<'view, 'data>, FilterError> {
    let ordered_metadata = order_and_validate_metadata(view, metadata)?;
    project_report_with_ordered_metadata(view, filter, &ordered_metadata)
}

pub(super) fn project_report_with_ordered_metadata<'view, 'data>(
    view: &'view AssessmentView<'data>,
    filter: ReportFilter<'_>,
    ordered_metadata: &[&ResourceMetadata<'data>],
) -> Result<FilteredReport<'view, 'data>, FilterError> {
    let mut sections = Vec::new();
    sections
        .try_reserve_exact(view.sections().len())
        .map_err(|_| FilterError::Allocation)?;
    let mut historical_sections = Vec::new();
    historical_sections
        .try_reserve_exact(view.historical_sections().len())
        .map_err(|_| FilterError::Allocation)?;
    let mut unknown = UnknownRows::default();
    for section in view.sections() {
        sections.push(project_section(
            section,
            filter,
            ordered_metadata,
            &mut unknown,
        )?);
    }
    for section in view.historical_sections() {
        historical_sections.push(project_section(
            section,
            filter,
            ordered_metadata,
            &mut unknown,
        )?);
    }
    Ok(FilteredReport {
        sections,
        historical_sections,
        source_was_green: view.is_green(),
        had_rejected_sections: view.has_rejected_sections(),
        unknown_resources: unknown.resources,
        unknown_scopes: unknown.scopes,
    })
}

pub(super) fn order_and_validate_metadata<'metadata, 'data>(
    view: &AssessmentView<'data>,
    metadata: &'metadata [ResourceMetadata<'data>],
) -> Result<Vec<&'metadata ResourceMetadata<'data>>, FilterError> {
    if metadata.len() > MAX_RESOURCE_METADATA {
        return Err(FilterError::TooManyMetadata);
    }
    let mut ordered: Vec<&'metadata ResourceMetadata<'data>> = Vec::new();
    ordered
        .try_reserve_exact(metadata.len())
        .map_err(|_| FilterError::Allocation)?;
    ordered.extend(metadata.iter());
    ordered.sort_unstable_by(|left, right| left.resource.cmp(right.resource));
    let unique = !ordered
        .array_windows::<2>()
        .any(|[left, right]| left.resource == right.resource);
    let mut sections = view.sections().iter().chain(view.historical_sections());
    let resource_count = sections.try_fold(0usize, |total, section| {
        total
            .checked_add(section_resources(section).count())
            .ok_or(FilterError::TooManyMetadata)
    })?;
    if resource_count > MAX_RESOURCE_METADATA {
        return Err(FilterError::TooManyMetadata);
    }
    let mut resources = Vec::new();
    resources
        .try_reserve_exact(resource_count)
        .map_err(|_| FilterError::Allocation)?;
    resources.extend(
        view.sections()
            .iter()
            .chain(view.historical_sections())
            .flat_map(section_resources),
    );
    resources.sort_unstable();
    resources.dedup();
    let all_bound = ordered
        .iter()
        .all(|item| resources.binary_search(&item.resource).is_ok());
    if !decision::metadata_valid(unique, all_bound) {
        return Err(if unique {
            FilterError::MetadataWithoutResource
        } else {
            FilterError::DuplicateMetadata
        });
    }
    Ok(ordered)
}

fn section_resources<'a>(section: &'a SectionView<'_>) -> impl Iterator<Item = &'a ResourceKey> {
    section
        .resource_coverage()
        .iter()
        .map(|item| item.resource())
        .chain(section.findings().iter().map(|item| item.resource()))
        .chain(
            section
                .scope_outcomes()
                .iter()
                .filter_map(|item| item.scope().parent()),
        )
        .chain(section.source_links().iter().map(|item| item.resource()))
}

fn metadata_for<'metadata, 'data>(
    ordered: &[&'metadata ResourceMetadata<'data>],
    resource: &ResourceKey,
) -> Option<&'metadata ResourceMetadata<'data>> {
    ordered
        .binary_search_by(|item| item.resource.cmp(resource))
        .ok()
        .and_then(|index| ordered.get(index).copied())
}

fn project_explanations<'data>(
    section: &SectionView<'data>,
    retained: &[ScopeOutcomeEvidence<'data>],
) -> Result<Vec<ScopeExplanation<'data>>, FilterError> {
    let mut explanations = Vec::new();
    explanations
        .try_reserve_exact(section.scope_explanations().len())
        .map_err(|_| FilterError::Allocation)?;
    explanations.extend(section.scope_explanations().iter().copied().filter(|item| {
        retained
            .iter()
            .any(|outcome| outcome.scope() == item.scope())
    }));
    Ok(explanations)
}

fn project_links<'view, 'data>(
    section: &'view SectionView<'data>,
    filter: ReportFilter<'_>,
    metadata: &[&ResourceMetadata<'data>],
    unknown: &mut UnknownRows<'data>,
) -> Result<Vec<&'view SourceLink<'data>>, FilterError> {
    let mut links = Vec::new();
    links
        .try_reserve_exact(section.source_links().len())
        .map_err(|_| FilterError::Allocation)?;
    for link in section.source_links() {
        let resource = link.resource();
        let outcome = filter.resource_matches(resource, metadata_for(metadata, resource));
        if outcome.retained {
            if !outcome.unknown.is_empty() {
                unknown.add_resource(section.id(), resource, outcome.unknown)?;
            }
            links.push(link);
        }
    }
    Ok(links)
}

fn project_resources<'data>(
    section: &SectionView<'data>,
    filter: ReportFilter<'_>,
    metadata: &[&ResourceMetadata<'data>],
    unknown: &mut UnknownRows<'data>,
) -> Result<Vec<ResourceCoverageEvidence<'data>>, FilterError> {
    let mut retained = Vec::new();
    retained
        .try_reserve_exact(section.resource_coverage().len())
        .map_err(|_| FilterError::Allocation)?;
    for evidence in section.resource_coverage() {
        let resource = evidence.resource();
        let outcome = filter.resource_matches(resource, metadata_for(metadata, resource));
        if outcome.retained {
            if !outcome.unknown.is_empty() {
                unknown.add_resource(section.id(), resource, outcome.unknown)?;
            }
            retained.push(*evidence);
        }
    }
    Ok(retained)
}

fn project_scopes<'data>(
    section: &SectionView<'data>,
    filter: ReportFilter<'_>,
    metadata: &[&ResourceMetadata<'data>],
    unknown: &mut UnknownRows<'data>,
) -> Result<Vec<ScopeOutcomeEvidence<'data>>, FilterError> {
    let mut retained = Vec::new();
    retained
        .try_reserve_exact(section.scope_outcomes().len())
        .map_err(|_| FilterError::Allocation)?;
    for evidence in section.scope_outcomes() {
        let scope = evidence.scope();
        let binding = scope
            .parent()
            .and_then(|resource| metadata_for(metadata, resource));
        let outcome = filter.scope_matches(scope, binding);
        if outcome.retained {
            if !outcome.unknown.is_empty() {
                unknown.add_scope(section.id(), scope, outcome.unknown)?;
            }
            retained.push(*evidence);
        }
    }
    Ok(retained)
}

fn project_findings<'data>(
    section: &SectionView<'data>,
    filter: ReportFilter<'_>,
    metadata: &[&ResourceMetadata<'data>],
) -> Result<Vec<FindingView<'data>>, FilterError> {
    let mut retained = Vec::new();
    retained
        .try_reserve_exact(section.findings().len())
        .map_err(|_| FilterError::Allocation)?;
    for finding in section.findings() {
        if filter
            .resource_matches(
                finding.resource(),
                metadata_for(metadata, finding.resource()),
            )
            .retained
        {
            retained.push(*finding);
        }
    }
    Ok(retained)
}

fn project_section<'view, 'data>(
    section: &'view SectionView<'data>,
    filter: ReportFilter<'_>,
    metadata: &[&ResourceMetadata<'data>],
    unknown: &mut UnknownRows<'data>,
) -> Result<FilteredSection<'view, 'data>, FilterError> {
    let resource_coverage = project_resources(section, filter, metadata, unknown)?;
    let scope_outcomes = project_scopes(section, filter, metadata, unknown)?;
    let findings = project_findings(section, filter, metadata)?;
    let scope_explanations = project_explanations(section, &scope_outcomes)?;
    let source_links = project_links(section, filter, metadata, unknown)?;
    Ok(FilteredSection {
        source: section,
        findings,
        resource_coverage,
        scope_outcomes,
        scope_explanations,
        source_links,
    })
}
