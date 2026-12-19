use inventory_core::inventory::{ResourceKey, ScopeKey};

use crate::evidence::view::{AssessmentView, SectionView};

use super::filter::{
    FilterError, FilteredReport, LifecycleState, ReportFilter, ResourceMetadata,
    order_and_validate_metadata, project_report_with_ordered_metadata,
};

#[path = "filter_controls/decision.rs"]
mod decision;
mod html;
pub use html::FilterControlsHtmlError;

#[cfg(inventory_verus)]
#[path = "filter_controls/proofs.rs"]
mod proofs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionState<'a> {
    Unfiltered,
    Selected(&'a str),
    SelectedUnavailable(&'a str),
}

impl<'a> SelectionState<'a> {
    pub fn value(self) -> Option<&'a str> {
        match self {
            Self::Unfiltered => None,
            Self::Selected(value) | Self::SelectedUnavailable(value) => Some(value),
        }
    }

    pub fn is_available(self) -> bool {
        !matches!(self, Self::SelectedUnavailable(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterControls<'data, 'selection> {
    accounts: Vec<&'data str>,
    regions: Vec<&'data str>,
    services: Vec<&'data str>,
    lifecycles: Vec<&'data str>,
    account: SelectionState<'selection>,
    region: SelectionState<'selection>,
    service: SelectionState<'selection>,
    lifecycle: SelectionState<'selection>,
}

impl<'data, 'selection> FilterControls<'data, 'selection> {
    pub fn accounts(&self) -> &[&'data str] {
        &self.accounts
    }

    pub fn regions(&self) -> &[&'data str] {
        &self.regions
    }

    pub fn services(&self) -> &[&'data str] {
        &self.services
    }

    pub fn lifecycles(&self) -> &[&'data str] {
        &self.lifecycles
    }

    pub fn account(&self) -> SelectionState<'selection> {
        self.account
    }

    pub fn region(&self) -> SelectionState<'selection> {
        self.region
    }

    pub fn service(&self) -> SelectionState<'selection> {
        self.service
    }

    pub fn lifecycle(&self) -> SelectionState<'selection> {
        self.lifecycle
    }

    pub fn all_selections_available(&self) -> bool {
        decision::all_selections_available(
            self.account.is_available(),
            self.region.is_available(),
            self.service.is_available(),
            self.lifecycle.is_available(),
        )
    }
}

#[derive(Debug, PartialEq)]
pub struct HtmlFilterDrilldown {
    html: String,
    narrowed: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum FilterControlsRenderError {
    #[error(transparent)]
    Filter(#[from] FilterError),
    #[error(transparent)]
    Html(#[from] FilterControlsHtmlError),
}

impl HtmlFilterDrilldown {
    pub fn as_html(&self) -> &str {
        &self.html
    }

    pub fn has_narrowed_report(&self) -> bool {
        self.narrowed
    }
}

#[derive(Debug, PartialEq)]
pub struct FilterControlsProjection<'view, 'data, 'selection> {
    controls: FilterControls<'data, 'selection>,
    report: Option<FilteredReport<'view, 'data>>,
}

impl<'view, 'data, 'selection> FilterControlsProjection<'view, 'data, 'selection> {
    pub fn controls(&self) -> &FilterControls<'data, 'selection> {
        &self.controls
    }

    pub fn report(&self) -> Option<&FilteredReport<'view, 'data>> {
        self.report.as_ref()
    }

    pub fn into_parts(
        self,
    ) -> (
        FilterControls<'data, 'selection>,
        Option<FilteredReport<'view, 'data>>,
    ) {
        (self.controls, self.report)
    }
}

pub fn project_with_controls<'view, 'data, 'selection>(
    view: &'view AssessmentView<'data>,
    filter: ReportFilter<'selection>,
    metadata: &[ResourceMetadata<'data>],
) -> Result<FilterControlsProjection<'view, 'data, 'selection>, FilterError> {
    let ordered_metadata = order_and_validate_metadata(view, metadata)?;
    let controls = build_controls(view, filter, &ordered_metadata)?;
    let report = project_available_selection(view, filter, &ordered_metadata, &controls)?;
    Ok(FilterControlsProjection { controls, report })
}

pub fn render_report_html<'view, 'data, 'selection>(
    view: &'view AssessmentView<'data>,
    filter: ReportFilter<'selection>,
    metadata: &[ResourceMetadata<'data>],
) -> Result<HtmlFilterDrilldown, FilterControlsRenderError> {
    let projection = project_with_controls(view, filter, metadata)?;
    let (controls, report) = projection.into_parts();
    let narrowed = report.is_some();
    let html = html::render_html_drilldown(&controls, report.as_ref())?;
    Ok(HtmlFilterDrilldown { html, narrowed })
}

fn project_available_selection<'view, 'data, 'selection>(
    view: &'view AssessmentView<'data>,
    filter: ReportFilter<'selection>,
    metadata: &[&ResourceMetadata<'data>],
    controls: &FilterControls<'data, 'selection>,
) -> Result<Option<FilteredReport<'view, 'data>>, FilterError> {
    if controls.all_selections_available() {
        project_report_with_ordered_metadata(view, filter, metadata).map(Some)
    } else {
        Ok(None)
    }
}

fn build_controls<'data, 'selection>(
    view: &AssessmentView<'data>,
    filter: ReportFilter<'selection>,
    metadata: &[&ResourceMetadata<'data>],
) -> Result<FilterControls<'data, 'selection>, FilterError> {
    let mut accounts = Vec::new();
    let mut regions = Vec::new();
    let mut services = Vec::new();
    let mut lifecycles = Vec::new();
    for section in view.sections().iter().chain(view.historical_sections()) {
        collect_section_options(section, &mut accounts, &mut regions, &mut services)?;
    }
    for item in metadata {
        if let Some(service) = item.service() {
            services
                .try_reserve(1)
                .map_err(|_| FilterError::Allocation)?;
            services.push(service.as_str());
        }
        if let Some(lifecycle) = item.lifecycle() {
            lifecycles
                .try_reserve(1)
                .map_err(|_| FilterError::Allocation)?;
            lifecycles.push(lifecycle.as_str());
        }
    }
    canonicalize(&mut accounts);
    canonicalize(&mut regions);
    canonicalize(&mut services);
    canonicalize(&mut lifecycles);
    Ok(FilterControls {
        account: selected_state(filter.account(), &accounts),
        region: selected_state(filter.region(), &regions),
        service: selected_state(filter.service(), &services),
        lifecycle: selected_lifecycle_state(filter.lifecycle(), &lifecycles),
        accounts,
        regions,
        services,
        lifecycles,
    })
}

fn collect_section_options<'data>(
    section: &SectionView<'data>,
    accounts: &mut Vec<&'data str>,
    regions: &mut Vec<&'data str>,
    services: &mut Vec<&'data str>,
) -> Result<(), FilterError> {
    for item in section.resource_coverage() {
        add_resource_options(item.resource(), accounts, regions)?;
    }
    for item in section.source_links() {
        add_resource_options(item.resource(), accounts, regions)?;
    }
    for item in section.findings() {
        add_resource_options(item.resource(), accounts, regions)?;
    }
    for item in section.scope_outcomes() {
        let scope = item.scope();
        add_scope_options(scope, accounts, regions, services)?;
    }
    Ok(())
}

fn add_resource_options<'data>(
    resource: &'data ResourceKey,
    accounts: &mut Vec<&'data str>,
    regions: &mut Vec<&'data str>,
) -> Result<(), FilterError> {
    accounts
        .try_reserve(1)
        .map_err(|_| FilterError::Allocation)?;
    accounts.push(resource.account.as_str());
    regions
        .try_reserve(1)
        .map_err(|_| FilterError::Allocation)?;
    regions.push(resource.region.as_str());
    Ok(())
}

fn add_scope_options<'data>(
    scope: &'data ScopeKey,
    accounts: &mut Vec<&'data str>,
    regions: &mut Vec<&'data str>,
    services: &mut Vec<&'data str>,
) -> Result<(), FilterError> {
    accounts
        .try_reserve(1)
        .map_err(|_| FilterError::Allocation)?;
    accounts.push(scope.account().as_str());
    regions
        .try_reserve(1)
        .map_err(|_| FilterError::Allocation)?;
    regions.push(scope.region().as_str());
    services
        .try_reserve(1)
        .map_err(|_| FilterError::Allocation)?;
    services.push(scope.service().as_str());
    Ok(())
}

fn canonicalize(options: &mut Vec<&str>) {
    options.sort_unstable();
    options.dedup();
}

fn selected_state<'a>(selected: Option<&'a str>, options: &[&str]) -> SelectionState<'a> {
    let found = selected.is_some_and(|value| options.binary_search(&value).is_ok());
    match (
        decision::selection_state(selected.is_some(), found),
        selected,
    ) {
        (0, _) => SelectionState::Unfiltered,
        (1, Some(value)) => SelectionState::Selected(value),
        (_, Some(value)) => SelectionState::SelectedUnavailable(value),
        (_, None) => SelectionState::Unfiltered,
    }
}

fn selected_lifecycle_state<'a>(
    selected: Option<LifecycleState<'a>>,
    options: &[&str],
) -> SelectionState<'a> {
    match selected {
        None => SelectionState::Unfiltered,
        Some(value) => selected_state(Some(value.as_str()), options),
    }
}
