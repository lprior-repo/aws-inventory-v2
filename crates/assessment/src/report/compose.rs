use std::sync::Arc;

use inventory_core::inventory::{ResourceKey, ScopeKey, ScopeOutcome};
use serde_json::Value;

use crate::evidence::fact::Eligibility;
use crate::evidence::view::{AssessmentView, FindingView, SectionStatus};

use super::filter::{
    FilterDimension, FilterError, FilteredReport, FilteredSection, ReportFilter, ResourceMetadata,
};
use super::redaction::{
    AppliedRedactions, RedactionError, RedactionPolicy, ShareSafeReport, share_view,
};
use super::sections::{ReportSections, SectionSelectionError};
use super::template::{SectionId, Template};
use crate::maps::inherited_ownership::InheritedOwnershipView;
use crate::ownership::{app::{ApplicationGroup, ServiceId}, u05::{CoverageAsset, CoverageReport}};

mod decision;

const MAX_REPORT_LOCAL_ROWS: usize = crate::evidence::view::MAX_SECTIONS
    * (crate::evidence::view::MAX_RESOURCE_COVERAGE * 5
        + crate::evidence::view::MAX_FINDINGS
        + crate::evidence::view::MAX_SOURCE_LINKS * 2
        + crate::evidence::view::MAX_SCOPE_OUTCOMES * 3
        + crate::evidence::view::MAX_FINDINGS * crate::evidence::fact::MAX_PROVENANCE_SOURCES * 2);
const DIMENSIONS: [FilterDimension; 4] = [
    FilterDimension::Account,
    FilterDimension::Region,
    FilterDimension::Service,
    FilterDimension::Lifecycle,
];

#[derive(Clone, Debug)]
struct OpaqueId {
    presentation: Arc<()>,
    local: u32,
}

impl OpaqueId {
    fn new(presentation: &Arc<()>, local: usize) -> Result<Self, ComposeError> {
        Ok(Self {
            presentation: Arc::clone(presentation),
            local: u32::try_from(local).map_err(|_| ComposeError::ReferenceLimit)?,
        })
    }

    fn belongs_to(&self, presentation: &Arc<()>) -> bool {
        Arc::ptr_eq(&self.presentation, presentation)
    }
}

macro_rules! reference_type {
    ($name:ident) => {
        #[derive(Clone, Debug)]
        pub struct $name(OpaqueId);

        impl $name {
            pub const fn local_id(&self) -> u32 {
                self.0.local
            }
        }

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                self.0.local == other.0.local
                    && Arc::ptr_eq(&self.0.presentation, &other.0.presentation)
            }
        }

        impl Eq for $name {}
    };
}

reference_type!(ResourceRef);
reference_type!(ScopeRef);
reference_type!(FindingRef);
reference_type!(EvidenceRef);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceRefKind {
    Source,
    Provenance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionCoverage {
    status: SectionStatus,
    filtered_is_green: bool,
    coverage_complete: bool,
    eligible_resources: crate::evidence::view::ResourceDenominator,
    default_resources: crate::evidence::view::ResourceDenominator,
    expected_scopes: crate::evidence::view::ScopeDenominator,
    unknown_resources: u32,
    scope_counts: (u32, u32, u32, u32),
    observed_at_ms: u64,
}

impl SectionCoverage {
    pub const fn status(self) -> SectionStatus {
        self.status
    }
    pub const fn filtered_is_green(self) -> bool {
        self.filtered_is_green
    }
    pub const fn coverage_complete(self) -> bool {
        self.coverage_complete
    }
    pub const fn eligible_resources(self) -> crate::evidence::view::ResourceDenominator {
        self.eligible_resources
    }
    pub const fn default_resources(self) -> crate::evidence::view::ResourceDenominator {
        self.default_resources
    }
    pub const fn expected_scopes(self) -> crate::evidence::view::ScopeDenominator {
        self.expected_scopes
    }
    pub const fn unknown_resources(self) -> u32 {
        self.unknown_resources
    }
    pub const fn scope_counts(self) -> (u32, u32, u32, u32) {
        self.scope_counts
    }
    pub const fn observed_at_ms(self) -> u64 {
        self.observed_at_ms
    }
}

#[derive(Clone, Debug)]
pub struct ResourceRow {
    owner: u32,
    reference: ResourceRef,
    evidence: EvidenceRef,
    eligibility: Eligibility,
    observed: bool,
    safe_index: usize,
}

impl ResourceRow {
    pub fn reference(&self) -> &ResourceRef {
        &self.reference
    }
    pub fn evidence(&self) -> &EvidenceRef {
        &self.evidence
    }
    pub const fn eligibility(&self) -> Eligibility {
        self.eligibility
    }
    pub const fn observed(&self) -> bool {
        self.observed
    }
}

impl PartialEq for ResourceRow {
    fn eq(&self, other: &Self) -> bool {
        self.owner == other.owner
            && self.reference == other.reference
            && self.evidence == other.evidence
            && self.eligibility == other.eligibility
            && self.observed == other.observed
            && self.safe_index == other.safe_index
    }
}

impl Eq for ResourceRow {}

#[derive(Clone, Debug)]
pub struct FindingRow {
    owner: u32,
    reference: FindingRef,
    resource: ResourceRef,
    rank: u32,
    evidence: Vec<EvidenceRef>,
    safe_index: usize,
}

impl FindingRow {
    pub fn reference(&self) -> &FindingRef {
        &self.reference
    }
    pub fn resource(&self) -> &ResourceRef {
        &self.resource
    }
    pub const fn rank(&self) -> u32 {
        self.rank
    }
    pub fn evidence(&self) -> &[EvidenceRef] {
        &self.evidence
    }
}

impl PartialEq for FindingRow {
    fn eq(&self, other: &Self) -> bool {
        self.owner == other.owner
            && self.reference == other.reference
            && self.resource == other.resource
            && self.rank == other.rank
            && self.evidence == other.evidence
            && self.safe_index == other.safe_index
    }
}

impl Eq for FindingRow {}

#[derive(Clone, Debug)]
pub struct EvidenceLink {
    owner: u32,
    resource: ResourceRef,
    evidence: EvidenceRef,
    safe_index: usize,
}

impl EvidenceLink {
    pub fn resource(&self) -> &ResourceRef {
        &self.resource
    }
    pub fn evidence(&self) -> &EvidenceRef {
        &self.evidence
    }
}

impl PartialEq for EvidenceLink {
    fn eq(&self, other: &Self) -> bool {
        self.owner == other.owner
            && self.resource == other.resource
            && self.evidence == other.evidence
            && self.safe_index == other.safe_index
    }
}

impl Eq for EvidenceLink {}

#[derive(Clone, Debug)]
pub struct ScopeRow {
    owner: u32,
    reference: ScopeRef,
    parent: Option<ResourceRef>,
    evidence: EvidenceRef,
    outcome: ScopeOutcome,
    safe_index: usize,
}

impl ScopeRow {
    pub fn reference(&self) -> &ScopeRef {
        &self.reference
    }
    pub fn parent(&self) -> Option<&ResourceRef> {
        self.parent.as_ref()
    }
    pub fn evidence(&self) -> &EvidenceRef {
        &self.evidence
    }
    pub const fn outcome(&self) -> ScopeOutcome {
        self.outcome
    }
}

impl PartialEq for ScopeRow {
    fn eq(&self, other: &Self) -> bool {
        self.owner == other.owner
            && self.reference == other.reference
            && self.parent == other.parent
            && self.evidence == other.evidence
            && self.outcome == other.outcome
            && self.safe_index == other.safe_index
    }
}

impl Eq for ScopeRow {}

#[derive(Clone, Debug)]
pub struct ExplanationRow {
    owner: u32,
    scope: ScopeRef,
    evidence: EvidenceRef,
    outcome: ScopeOutcome,
    safe_index: usize,
}

impl ExplanationRow {
    pub fn scope(&self) -> &ScopeRef {
        &self.scope
    }
    pub fn evidence(&self) -> &EvidenceRef {
        &self.evidence
    }
    pub const fn outcome(&self) -> ScopeOutcome {
        self.outcome
    }
}

impl PartialEq for ExplanationRow {
    fn eq(&self, other: &Self) -> bool {
        self.owner == other.owner
            && self.scope == other.scope
            && self.evidence == other.evidence
            && self.outcome == other.outcome
            && self.safe_index == other.safe_index
    }
}

impl Eq for ExplanationRow {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownResourceRow {
    dimensions: Vec<FilterDimension>,
}

impl UnknownResourceRow {
    pub fn dimensions(&self) -> &[FilterDimension] {
        &self.dimensions
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownScopeRow {
    dimensions: Vec<FilterDimension>,
}

impl UnknownScopeRow {
    pub fn dimensions(&self) -> &[FilterDimension] {
        &self.dimensions
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresentationSection {
    identity: Arc<()>,
    local_id: u32,
    id: SectionId,
    coverage: SectionCoverage,
    resources: Vec<ResourceRow>,
    findings: Vec<FindingRow>,
    evidence_links: Vec<EvidenceLink>,
    scopes: Vec<ScopeRow>,
    explanations: Vec<ExplanationRow>,
    unknown_resources: Vec<UnknownResourceRow>,
    unknown_scopes: Vec<UnknownScopeRow>,
    safe_value: Value,
}

impl PresentationSection {
    pub const fn id(&self) -> SectionId {
        self.id
    }
    pub const fn coverage(&self) -> SectionCoverage {
        self.coverage
    }
    pub fn resources(&self) -> &[ResourceRow] {
        &self.resources
    }
    pub fn findings(&self) -> &[FindingRow] {
        &self.findings
    }
    pub fn evidence_links(&self) -> &[EvidenceLink] {
        &self.evidence_links
    }
    pub fn scopes(&self) -> &[ScopeRow] {
        &self.scopes
    }
    pub fn explanations(&self) -> &[ExplanationRow] {
        &self.explanations
    }
    pub fn unknown_resources(&self) -> &[UnknownResourceRow] {
        &self.unknown_resources
    }
    pub fn unknown_scopes(&self) -> &[UnknownScopeRow] {
        &self.unknown_scopes
    }
    pub fn safe_value(&self) -> &Value {
        &self.safe_value
    }

    fn owns(&self, owner: u32, reference: &OpaqueId) -> bool {
        decision::row_owned_by_section(owner, self.local_id, reference.belongs_to(&self.identity))
    }

    fn identity_matches(&self, identity: &Arc<()>) -> bool {
        Arc::ptr_eq(&self.identity, identity)
    }

    fn has_resource(&self, reference: &ResourceRef) -> bool {
        self.resources.iter().any(|row| row.reference == *reference)
            || self
                .evidence_links
                .iter()
                .any(|row| row.resource == *reference)
            || self.findings.iter().any(|row| row.resource == *reference)
            || self
                .scopes
                .iter()
                .any(|row| row.parent.as_ref() == Some(reference))
    }

    fn has_scope(&self, reference: &ScopeRef) -> bool {
        self.scopes.iter().any(|row| row.reference == *reference)
            || self.explanations.iter().any(|row| row.scope == *reference)
    }

    fn has_finding(&self, reference: &FindingRef) -> bool {
        self.findings.iter().any(|row| {
            row.reference == *reference
                && (self
                    .resources
                    .iter()
                    .any(|resource| resource.reference == row.resource)
                    || self
                        .evidence_links
                        .iter()
                        .any(|link| link.resource == row.resource)
                    || self
                        .scopes
                        .iter()
                        .any(|scope| scope.parent.as_ref() == Some(&row.resource)))
        })
    }

    fn has_evidence(&self, reference: &EvidenceRef) -> bool {
        self.resources.iter().any(|row| row.evidence == *reference)
            || self
                .evidence_links
                .iter()
                .any(|row| row.evidence == *reference)
            || self
                .findings
                .iter()
                .any(|row| row.evidence.contains(reference))
            || self.scopes.iter().any(|row| row.evidence == *reference)
            || self
                .explanations
                .iter()
                .any(|row| row.evidence == *reference)
    }

    fn safe_resource_value(&self, reference: &ResourceRef) -> Option<&Value> {
        self.resources
            .iter()
            .find(|row| row.reference == *reference)
            .and_then(|row| self.safe_resource(row))
            .or_else(|| {
                self.evidence_links
                    .iter()
                    .find(|row| row.resource == *reference)
                    .and_then(|row| self.safe_link(row)?.get("resource"))
            })
            .or_else(|| {
                self.findings
                    .iter()
                    .find(|row| row.resource == *reference)
                    .and_then(|row| self.safe_finding(row)?.get("resource"))
            })
            .or_else(|| {
                self.scopes
                    .iter()
                    .find(|row| row.parent.as_ref() == Some(reference))
                    .and_then(|row| self.safe_scope(row)?.get("scope")?.get("parent"))
            })
    }

    fn safe_scope_value(&self, reference: &ScopeRef) -> Option<&Value> {
        self.scopes
            .iter()
            .find(|row| row.reference == *reference)
            .and_then(|row| self.safe_scope(row))
            .or_else(|| {
                self.explanations
                    .iter()
                    .find(|row| row.scope == *reference)
                    .and_then(|row| self.safe_explanation(row))
            })
    }

    fn safe_evidence_value(
        &self,
        reference: &EvidenceRef,
        kind: EvidenceRefKind,
    ) -> Option<&Value> {
        match kind {
            EvidenceRefKind::Source => self
                .resources
                .iter()
                .find(|row| row.evidence == *reference)
                .and_then(|row| self.safe_resource(row))
                .or_else(|| {
                    self.evidence_links
                        .iter()
                        .find(|row| row.evidence == *reference)
                        .and_then(|row| self.safe_link(row))
                })
                .or_else(|| {
                    self.scopes
                        .iter()
                        .find(|row| row.evidence == *reference)
                        .and_then(|row| self.safe_scope(row))
                })
                .or_else(|| {
                    self.explanations
                        .iter()
                        .find(|row| row.evidence == *reference)
                        .and_then(|row| self.safe_explanation(row))
                })
                .or_else(|| self.finding_row_for_evidence(reference)),
            EvidenceRefKind::Provenance => self.finding_row_for_evidence(reference),
        }
    }

    fn finding_row_for_evidence(&self, reference: &EvidenceRef) -> Option<&Value> {
        self.findings.iter().find_map(|row| {
            row.evidence
                .iter()
                .position(|evidence| evidence == reference)
                .and_then(|_| self.safe_finding(row))
        })
    }

    pub fn safe_resource(&self, row: &ResourceRow) -> Option<&Value> {
        self.owns(row.owner, &row.reference.0)
            .then(|| safe_row(&self.safe_value, "coverage", "resources", row.safe_index))
            .flatten()
            .filter(|resource| resource.get("resource").is_some_and(Value::is_object))
    }
    pub fn safe_finding(&self, row: &FindingRow) -> Option<&Value> {
        self.owns(row.owner, &row.reference.0)
            .then(|| safe_row(&self.safe_value, "", "findings", row.safe_index))
            .flatten()
    }
    pub fn safe_link(&self, row: &EvidenceLink) -> Option<&Value> {
        self.owns(row.owner, &row.resource.0)
            .then(|| safe_row(&self.safe_value, "", "source_links", row.safe_index))
            .flatten()
            .filter(|link| link.get("resource").is_some_and(Value::is_object))
    }
    pub fn safe_scope(&self, row: &ScopeRow) -> Option<&Value> {
        self.owns(row.owner, &row.reference.0)
            .then(|| safe_row(&self.safe_value, "coverage", "scopes", row.safe_index))
            .flatten()
    }
    pub fn safe_explanation(&self, row: &ExplanationRow) -> Option<&Value> {
        self.owns(row.owner, &row.scope.0)
            .then(|| safe_row(&self.safe_value, "coverage", "explanations", row.safe_index))
            .flatten()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EvidenceKey<'a> {
    Source(&'a [u8]),
    Provenance([u8; 32]),
}

impl EvidenceKey<'_> {
    fn kind(self) -> EvidenceRefKind {
        match self {
            Self::Source(_) => EvidenceRefKind::Source,
            Self::Provenance(_) => EvidenceRefKind::Provenance,
        }
    }
}

pub struct ReportPresentation {
    identity: Arc<()>,
    source_view_identity: Arc<()>,
    resource_count: usize,
    scope_count: usize,
    finding_count: usize,
    evidence_kinds: Vec<EvidenceRefKind>,
    sections: Vec<PresentationSection>,
    safe_json: Value,
    ownership_coverage: Option<CoverageReport>,
    redactions: AppliedRedactions,
}

impl ReportPresentation {
    pub(crate) fn belongs_to_view(&self, view: &AssessmentView<'_>) -> bool {
        Arc::ptr_eq(&self.source_view_identity, view.provenance_identity())
    }

    pub fn sections(&self) -> &[PresentationSection] {
        &self.sections
    }
    pub fn safe_json(&self) -> &Value {
        &self.safe_json
    }
    pub fn ownership_coverage(&self) -> Option<&CoverageReport> {
        self.ownership_coverage.as_ref()
    }
    pub fn redactions(&self) -> AppliedRedactions {
        self.redactions
    }
    pub fn resolves_resource(&self, value: &ResourceRef) -> bool {
        self.resolves(&value.0, self.resource_count)
            && self.sections.iter().any(|section| {
                section.identity_matches(&self.identity) && section.has_resource(value)
            })
    }
    pub fn resolves_scope(&self, value: &ScopeRef) -> bool {
        self.resolves(&value.0, self.scope_count)
            && self
                .sections
                .iter()
                .any(|section| section.identity_matches(&self.identity) && section.has_scope(value))
    }
    pub fn resolves_finding(&self, value: &FindingRef) -> bool {
        self.resolves(&value.0, self.finding_count)
            && self.sections.iter().any(|section| {
                section.identity_matches(&self.identity)
                    && section.has_finding(value)
                    && section
                        .findings
                        .iter()
                        .find(|row| row.reference == *value)
                        .is_some_and(|row| {
                            self.sections.iter().any(|owner| {
                                owner.identity_matches(&self.identity)
                                    && owner.has_resource(&row.resource)
                            })
                        })
            })
    }
    pub fn resolves_evidence(&self, value: &EvidenceRef) -> bool {
        self.resolves(&value.0, self.evidence_kinds.len())
            && self.sections.iter().any(|section| {
                section.identity_matches(&self.identity) && section.has_evidence(value)
            })
    }
    pub fn resolve_resource(&self, value: &ResourceRef) -> Option<&Value> {
        if !self.resolves_resource(value) {
            return None;
        }
        self.sections
            .iter()
            .find_map(|section| section.safe_resource_value(value))
    }
    pub fn resolve_scope(&self, value: &ScopeRef) -> Option<&Value> {
        if !self.resolves_scope(value) {
            return None;
        }
        self.sections
            .iter()
            .find_map(|section| section.safe_scope_value(value))
    }
    pub fn resolve_finding(&self, value: &FindingRef) -> Option<&Value> {
        if !self.resolves_finding(value) {
            return None;
        }
        self.sections.iter().find_map(|section| {
            section
                .findings
                .iter()
                .find(|row| row.reference == *value)
                .filter(|row| self.resolve_resource(&row.resource).is_some())
                .and_then(|row| section.safe_finding(row))
        })
    }
    pub fn resolve_evidence(&self, value: &EvidenceRef) -> Option<&Value> {
        if !self.resolves_evidence(value) {
            return None;
        }
        let kind = self.evidence_kind(value)?;
        self.sections
            .iter()
            .find_map(|section| section.safe_evidence_value(value, kind))
    }
    pub fn resolves_resource_in(&self, section: &PresentationSection, value: &ResourceRef) -> bool {
        section.identity_matches(&self.identity)
            && self.resolves_resource(value)
            && section.has_resource(value)
    }
    pub fn resolves_scope_in(&self, section: &PresentationSection, value: &ScopeRef) -> bool {
        section.identity_matches(&self.identity)
            && self.resolves_scope(value)
            && section.has_scope(value)
    }
    pub fn resolves_finding_in(&self, section: &PresentationSection, value: &FindingRef) -> bool {
        section.identity_matches(&self.identity)
            && self.resolves_finding(value)
            && section.has_finding(value)
    }
    pub fn resolves_evidence_in(&self, section: &PresentationSection, value: &EvidenceRef) -> bool {
        section.identity_matches(&self.identity)
            && self.resolves_evidence(value)
            && section.has_evidence(value)
    }

    pub fn evidence_kind(&self, value: &EvidenceRef) -> Option<EvidenceRefKind> {
        if !self.resolves_evidence(value) {
            return None;
        }
        usize::try_from(value.local_id())
            .ok()
            .and_then(|index| self.evidence_kinds.get(index))
            .copied()
    }
    fn resolves(&self, value: &OpaqueId, length: usize) -> bool {
        value.belongs_to(&self.identity)
            && usize::try_from(value.local)
                .ok()
                .is_some_and(|index| index < length)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ComposeError {
    #[error("report section selection failed: {0}")]
    Selection(#[from] SectionSelectionError),
    #[error("report filter projection failed: {0}")]
    Filter(#[from] FilterError),
    #[error("share-safe report projection failed: {0}")]
    Redaction(#[from] RedactionError),
    #[error("report composition allocation failed")]
    Allocation,
    #[error("report projection did not preserve its source row associations")]
    ProjectionMismatch,
    #[error("report-local reference capacity was exceeded")]
    ReferenceLimit,
    #[error("report selection repeats a section")]
    DuplicateSection,
    #[error("ownership evidence belongs to a different resource")]
    OwnershipResourceMismatch,
    #[error("ownership service group does not contain its bound resource")]
    OwnershipResourceOutsideGroup,
    #[error("ownership service metadata disagrees with the service group")]
    OwnershipServiceMismatch,
    #[error("inventory resource is missing ownership service-group input")]
    MissingOwnershipBinding,
    #[error("ownership coverage repeats a resource binding")]
    DuplicateOwnershipBinding,
    #[error("ownership binding is outside selected inventory")]
    OwnershipBindingOutsideInventory,
}

/// Compose the normal offline report with coverage computed from resolved, typed ownership inputs.
/// Each binding couples an inventory resource to a matching ownership view and application group;
/// rows without observed eligible inventory evidence contribute no denominator.
pub fn compose_report_with_ownership<'data>(
    view: &AssessmentView<'data>,
    template: &Template,
    filter: ReportFilter<'_>,
    metadata: &[ResourceMetadata<'data>],
    policy: &RedactionPolicy<'_>,
    bindings: &[OwnershipReportBinding<'data>],
) -> Result<ReportPresentation, ComposeError> {
    compose_report_internal(view, template, filter, metadata, policy, Some(bindings))
}

/// Exact resolved service membership and ownership association for a report resource.
#[derive(Clone, Copy)]
pub struct OwnershipReportBinding<'a> {
    resource: &'a ResourceKey,
    group: &'a ApplicationGroup,
    deployed: bool,
    ownership: Option<&'a InheritedOwnershipView>,
}

impl<'a> OwnershipReportBinding<'a> {
    pub fn new(
        resource: &'a ResourceKey,
        group: &'a ApplicationGroup,
        deployed: bool,
        ownership: Option<&'a InheritedOwnershipView>,
    ) -> Result<Self, ComposeError> {
        if !group.contains_resource(resource) {
            return Err(ComposeError::OwnershipResourceOutsideGroup);
        }
        if ownership.is_some_and(|evidence| evidence.resource() != resource) {
            return Err(ComposeError::OwnershipResourceMismatch);
        }
        Ok(Self { resource, group, deployed, ownership })
    }
}

fn compose_ownership_coverage(
    view: &AssessmentView<'_>,
    selected: &ReportSections<'_, '_>,
    filtered: &FilteredReport<'_, '_>,
    metadata: &[ResourceMetadata<'_>],
    bindings: &[OwnershipReportBinding<'_>],
) -> Result<CoverageReport, ComposeError> {
    const MAX_BINDINGS: usize = 262_144;
    if bindings.len() > MAX_BINDINGS {
        return Err(ComposeError::ReferenceLimit);
    }
    let inventory = selected.sections().iter().filter(|section| section.id() == "inventory").count();
    if inventory > 1 {
        return Err(ComposeError::DuplicateSection);
    }
    let mut ordered = Vec::new();
    ordered.try_reserve_exact(bindings.len()).map_err(|_| ComposeError::Allocation)?;
    ordered.extend(bindings.iter());
    ordered.sort_unstable_by(|left, right| left.resource.cmp(right.resource));
    if ordered.windows(2).any(|pair| pair[0].resource == pair[1].resource) {
        return Err(ComposeError::DuplicateOwnershipBinding);
    }
    let mut assets = Vec::new();
    if let (Some(section), Some(projected)) = (
        selected.sections().iter().find(|section| section.id() == "inventory"),
        filtered.sections().iter().find(|section| section.id() == "inventory"),
    ) {
        let mut inventory_resources = Vec::new();
        inventory_resources.try_reserve_exact(section.resource_coverage().len()).map_err(|_| ComposeError::Allocation)?;
        inventory_resources.extend(section.resource_coverage().iter().map(|row| row.resource()));
        inventory_resources.sort_unstable();
        if inventory_resources.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(ComposeError::ProjectionMismatch);
        }
        if ordered.iter().any(|binding| inventory_resources.binary_search(&binding.resource).is_err()) {
            return Err(ComposeError::OwnershipBindingOutsideInventory);
        }
        assets.try_reserve_exact(projected.resource_coverage().len()).map_err(|_| ComposeError::Allocation)?;
        for row in projected.resource_coverage() {
            let index = ordered.binary_search_by(|binding| binding.resource.cmp(row.resource()))
                .map_err(|_| ComposeError::MissingOwnershipBinding)?;
            let binding = ordered.get(index).ok_or(ComposeError::MissingOwnershipBinding)?;
            let service = metadata.iter()
                .find(|entry| entry.resource() == row.resource())
                .and_then(ResourceMetadata::service)
                .ok_or(ComposeError::OwnershipServiceMismatch)?;
            if binding.group.service_id().as_str() != service.as_str() {
                return Err(ComposeError::OwnershipServiceMismatch);
            }
            if row.observed() && row.eligibility() == Eligibility::Eligible && binding.deployed {
                assets.push(CoverageAsset {
                    service: binding.group.service_id(),
                    deployed: true,
                    eligible: true,
                    ownership: binding.ownership,
                });
            }
        }
    } else if !bindings.is_empty() {
        return Err(ComposeError::OwnershipBindingOutsideInventory);
    }
    Ok(CoverageReport::compute(&assets))
}

pub fn compose_report<'data>(
    view: &AssessmentView<'data>,
    template: &Template,
    filter: ReportFilter<'_>,
    metadata: &[ResourceMetadata<'data>],
    policy: &RedactionPolicy<'_>,
) -> Result<ReportPresentation, ComposeError> {
    compose_report_internal(view, template, filter, metadata, policy, None)
}

fn compose_report_internal<'data>(
    view: &AssessmentView<'data>,
    template: &Template,
    filter: ReportFilter<'_>,
    metadata: &[ResourceMetadata<'data>],
    policy: &RedactionPolicy<'_>,
    ownership_bindings: Option<&[OwnershipReportBinding<'data>]>,
) -> Result<ReportPresentation, ComposeError> {
    if template.sections().len() > crate::evidence::view::MAX_SECTIONS {
        return Err(ComposeError::ReferenceLimit);
    }
    let selected = ReportSections::from_template(template, view)?;
    for (index, section) in selected.sections().iter().enumerate() {
        if selected
            .sections()
            .get(..index)
            .is_some_and(|prior| prior.iter().any(|row| row.id() == section.id()))
        {
            return Err(ComposeError::DuplicateSection);
        }
    }
    let filtered = filter.project(view, metadata)?;
    let ownership_coverage = ownership_bindings
        .map(|bindings| compose_ownership_coverage(view, &selected, &filtered, metadata, bindings))
        .transpose()?;
    let shared = share_view(view, policy)?;
    let identity = Arc::new(());
    let resources = collect_resources(&selected, &filtered)?;
    let scopes = collect_scopes(&selected, &filtered)?;
    let finding_count = selected
        .sections()
        .iter()
        .try_fold(0usize, |count, section| {
            count
                .checked_add(filtered_section(&filtered, section.id())?.findings().len())
                .ok_or(ComposeError::ReferenceLimit)
        })?;
    let evidence = collect_evidence(&selected, &filtered)?;
    let shared_json = shared.safe_view();
    let composition = CompositionContext {
        view,
        identity: &identity,
        selected: &selected,
        filtered: &filtered,
        resources: &resources,
        scopes: &scopes,
        evidence: &evidence,
        shared: &shared,
        safe: shared_json,
    };
    let sections = compose_sections(&composition)?;
    let safe_json = selected_safe_json(shared_json, &sections, filtered.had_rejected_sections())?;
    let evidence_kinds = bounded_vec(evidence.len(), |output| {
        output.extend(evidence.iter().copied().map(EvidenceKey::kind));
        Ok(())
    })?;
    Ok(ReportPresentation {
        identity,
        source_view_identity: Arc::clone(view.provenance_identity()),
        resource_count: resources.len(),
        scope_count: scopes.len(),
        finding_count,
        evidence_kinds,
        sections,
        safe_json,
        ownership_coverage,
        redactions: shared.applied_redactions(),
    })
}

fn collect_resources<'data>(
    selected: &ReportSections<'_, 'data>,
    filtered: &FilteredReport<'_, 'data>,
) -> Result<Vec<&'data ResourceKey>, ComposeError> {
    let count = selected
        .sections()
        .iter()
        .try_fold(0usize, |count, section| {
            let section = filtered_section(filtered, section.id())?;
            count
                .checked_add(section.resource_coverage().len())
                .and_then(|n| n.checked_add(section.findings().len()))
                .and_then(|n| n.checked_add(section.source_links().len()))
                .and_then(|n| n.checked_add(section.scope_outcomes().len()))
                .ok_or(ComposeError::ReferenceLimit)
        })?;
    bounded_vec(count, |output| {
        for section in selected.sections() {
            let section = filtered_section(filtered, section.id())?;
            output.extend(section.resource_coverage().iter().map(|row| row.resource()));
            output.extend(section.findings().iter().map(|row| row.resource()));
            output.extend(section.source_links().iter().map(|row| row.resource()));
            output.extend(
                section
                    .scope_outcomes()
                    .iter()
                    .filter_map(|row| row.scope().parent()),
            );
        }
        output.sort_unstable();
        output.dedup();
        Ok(())
    })
}

fn collect_scopes<'data>(
    selected: &ReportSections<'_, 'data>,
    filtered: &FilteredReport<'_, 'data>,
) -> Result<Vec<&'data ScopeKey>, ComposeError> {
    let count = selected
        .sections()
        .iter()
        .try_fold(0usize, |count, section| {
            let section = filtered_section(filtered, section.id())?;
            count
                .checked_add(section.scope_outcomes().len())
                .and_then(|n| n.checked_add(section.scope_explanations().len()))
                .ok_or(ComposeError::ReferenceLimit)
        })?;
    bounded_vec(count, |output| {
        for section in selected.sections() {
            let section = filtered_section(filtered, section.id())?;
            output.extend(section.scope_outcomes().iter().map(|row| row.scope()));
            output.extend(section.scope_explanations().iter().map(|row| row.scope()));
        }
        output.sort_unstable();
        output.dedup();
        Ok(())
    })
}

fn collect_evidence<'data>(
    selected: &ReportSections<'_, 'data>,
    filtered: &FilteredReport<'_, 'data>,
) -> Result<Vec<EvidenceKey<'data>>, ComposeError> {
    let count = selected
        .sections()
        .iter()
        .try_fold(0usize, |count, source| {
            let section = filtered_section(filtered, source.id())?;
            let provenance = section.findings().iter().try_fold(0usize, |total, row| {
                total
                    .checked_add(row.finding().provenance().len())
                    .ok_or(ComposeError::ReferenceLimit)
            })?;
            count
                .checked_add(section.resource_coverage().len())
                .and_then(|n| n.checked_add(section.scope_outcomes().len()))
                .and_then(|n| n.checked_add(section.scope_explanations().len()))
                .and_then(|n| n.checked_add(section.source_links().len()))
                .and_then(|n| provenance.checked_mul(2).and_then(|p| n.checked_add(p)))
                .ok_or(ComposeError::ReferenceLimit)
        })?;
    bounded_vec(count, |output| {
        for source in selected.sections() {
            let section = filtered_section(filtered, source.id())?;
            output.extend(
                section
                    .resource_coverage()
                    .iter()
                    .map(|row| EvidenceKey::Source(row.evidence_source())),
            );
            output.extend(
                section
                    .scope_outcomes()
                    .iter()
                    .map(|row| EvidenceKey::Source(row.evidence_source())),
            );
            output.extend(
                section
                    .scope_explanations()
                    .iter()
                    .map(|row| EvidenceKey::Source(row.evidence_source())),
            );
            output.extend(
                section
                    .source_links()
                    .iter()
                    .map(|row| EvidenceKey::Source(row.evidence_source())),
            );
            for row in section.findings() {
                for provenance in row.finding().provenance() {
                    output.push(EvidenceKey::Source(provenance.source()));
                    let reference = provenance.evidence_reference();
                    output.push(EvidenceKey::Provenance(*reference.as_bytes()));
                }
            }
        }
        output.sort_unstable_by(|left, right| evidence_order(left, right));
        output.dedup_by(|left, right| evidence_order(left, right).is_eq());
        Ok(())
    })
}

fn selected_safe_json(
    safe: &Value,
    selected: &[PresentationSection],
    rejected: bool,
) -> Result<Value, ComposeError> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(selected.len())
        .map_err(|_| ComposeError::Allocation)?;
    output.extend(selected.iter().map(|section| section.safe_value().clone()));
    let source = safe.as_object().ok_or(ComposeError::ProjectionMismatch)?;
    let mut object = serde_json::Map::new();
    for (key, value) in source {
        if !matches!(
            key.as_str(),
            "sections"
                | "historical_sections"
                | "coverage_state"
                | "is_green"
                | "has_rejected_sections"
        ) {
            object.insert(key.clone(), value.clone());
        }
    }
    let coverage_state = if selected.is_empty() {
        "empty"
    } else {
        "reported"
    };
    let is_green = !rejected
        && !selected.is_empty()
        && selected
            .iter()
            .all(|section| section.coverage.filtered_is_green());
    object.insert("sections".to_owned(), Value::Array(output));
    object.insert("historical_sections".to_owned(), Value::Array(Vec::new()));
    object.insert(
        "coverage_state".to_owned(),
        Value::String(coverage_state.to_owned()),
    );
    object.insert("is_green".to_owned(), Value::Bool(is_green));
    if rejected {
        object.insert("has_rejected_sections".to_owned(), Value::Bool(true));
    }
    Ok(Value::Object(object))
}

struct CompositionContext<'a, 'view, 'data> {
    view: &'a AssessmentView<'data>,
    identity: &'a Arc<()>,
    selected: &'a ReportSections<'view, 'data>,
    filtered: &'a FilteredReport<'view, 'data>,
    resources: &'a [&'data ResourceKey],
    scopes: &'a [&'data ScopeKey],
    evidence: &'a [EvidenceKey<'data>],
    shared: &'a ShareSafeReport<'data>,
    safe: &'a Value,
}

struct SectionProjection<'view, 'data> {
    local_id: u32,
    id: SectionId,
    source: &'view crate::evidence::view::SectionView<'data>,
    filtered: &'view FilteredSection<'view, 'data>,
    safe_value: Value,
    presentation_base: usize,
    source_base: usize,
}

struct SectionRowsContext<'a, 'data> {
    identity: &'a Arc<()>,
    owner: u32,
    resources: &'a [&'data ResourceKey],
    scopes: &'a [&'data ScopeKey],
    evidence: &'a [EvidenceKey<'data>],
    shared: &'a ShareSafeReport<'data>,
    presentation_base: usize,
    source_base: usize,
}

fn compose_sections(
    context: &CompositionContext<'_, '_, '_>,
) -> Result<Vec<PresentationSection>, ComposeError> {
    let safe_sections = context
        .safe
        .get("sections")
        .and_then(Value::as_array)
        .ok_or(ComposeError::ProjectionMismatch)?;
    bounded_vec(context.selected.sections().len(), |output| {
        let mut presentation_base = 0usize;
        for (selection_index, source) in context.selected.sections().iter().enumerate() {
            let id = SectionId::parse(source.id()).ok_or(ComposeError::ProjectionMismatch)?;
            let filtered = filtered_section(context.filtered, source.id())?;
            let safe_section = safe_sections
                .iter()
                .find(|section| section.get("id").and_then(Value::as_str) == Some(source.id()))
                .ok_or(ComposeError::ProjectionMismatch)?;
            let safe_value = filtered_safe_section(source, filtered, safe_section.clone())?;
            let source_base = finding_offset(context.view, source.id())?;
            if !decision::stable_projection_matches(
                selection_index
                    .checked_add(1)
                    .ok_or(ComposeError::ReferenceLimit)?,
                output
                    .len()
                    .checked_add(1)
                    .ok_or(ComposeError::ReferenceLimit)?,
                context
                    .selected
                    .sections()
                    .get(selection_index)
                    .is_some_and(|row| row.id() == source.id()),
                std::ptr::eq(
                    *source,
                    *context
                        .selected
                        .sections()
                        .get(selection_index)
                        .ok_or(ComposeError::ProjectionMismatch)?,
                ),
            ) {
                return Err(ComposeError::ProjectionMismatch);
            }
            let local_id =
                u32::try_from(selection_index).map_err(|_| ComposeError::ReferenceLimit)?;
            let section = SectionProjection {
                local_id,
                id,
                source,
                filtered,
                safe_value,
                presentation_base,
                source_base,
            };
            output.push(compose_section(context, section)?);
            presentation_base = presentation_base
                .checked_add(filtered.findings().len())
                .ok_or(ComposeError::ReferenceLimit)?;
        }
        Ok(())
    })
}

fn compose_section(
    context: &CompositionContext<'_, '_, '_>,
    section: SectionProjection<'_, '_>,
) -> Result<PresentationSection, ComposeError> {
    let SectionProjection {
        local_id,
        id,
        source,
        filtered,
        safe_value,
        presentation_base,
        source_base,
    } = section;
    let rows = SectionRowsContext {
        identity: context.identity,
        owner: local_id,
        resources: context.resources,
        scopes: context.scopes,
        evidence: context.evidence,
        shared: context.shared,
        presentation_base,
        source_base,
    };
    let scope_counts = filtered.source_scope_counts();
    let source_coverage_complete = source.coverage_complete();
    let coverage = SectionCoverage {
        status: filtered.source_status(),
        filtered_is_green: filtered.is_green(),
        coverage_complete: source_coverage_complete,
        eligible_resources: filtered.source_eligible_resources(),
        default_resources: filtered.source_default_resources(),
        expected_scopes: filtered.source_expected_scopes(),
        unknown_resources: filtered.source_unknown_resources(),
        scope_counts,
        observed_at_ms: filtered.observed_at_ms(),
    };
    if !decision::coverage_is_preserved(source_coverage_complete, coverage.coverage_complete()) {
        return Err(ComposeError::ProjectionMismatch);
    }
    let safe_object = safe_value
        .as_object()
        .ok_or(ComposeError::ProjectionMismatch)?;
    let safe_coverage = safe_object
        .get("coverage")
        .and_then(Value::as_object)
        .ok_or(ComposeError::ProjectionMismatch)?;
    let resources_safe = array(safe_coverage, "resources")?;
    let findings_safe = array(safe_object, "findings")?;
    let links_safe = array(safe_object, "source_links")?;
    let scopes_safe = array(safe_coverage, "scopes")?;
    let explanations_safe = array(safe_coverage, "explanations")?;
    let resources_rows = resource_rows(&rows, source, filtered, resources_safe)?;
    let finding_rows = finding_rows(&rows, source, filtered, findings_safe, resources_safe)?;
    let evidence_links = link_rows(&rows, source, filtered, links_safe)?;
    let scope_rows = scope_rows(&rows, source, filtered, scopes_safe)?;
    let explanations = explanation_rows(&rows, source, filtered, explanations_safe)?;
    let unknown_resources = unknown_resource_rows(context.filtered, source.id())?;
    let unknown_scopes = unknown_scope_rows(context.filtered, source.id())?;
    Ok(PresentationSection {
        identity: Arc::clone(context.identity),
        local_id,
        id,
        coverage,
        resources: resources_rows,
        findings: finding_rows,
        evidence_links,
        scopes: scope_rows,
        explanations,
        unknown_resources,
        unknown_scopes,
        safe_value,
    })
}

fn filtered_safe_section<'view, 'data>(
    source: &crate::evidence::view::SectionView<'data>,
    filtered: &FilteredSection<'view, 'data>,
    mut safe: Value,
) -> Result<Value, ComposeError> {
    let object = safe
        .as_object_mut()
        .ok_or(ComposeError::ProjectionMismatch)?;
    let coverage = object
        .get_mut("coverage")
        .and_then(Value::as_object_mut)
        .ok_or(ComposeError::ProjectionMismatch)?;
    filter_json_array(
        coverage,
        "resources",
        source.resource_coverage(),
        filtered.resource_coverage(),
        |a, b| {
            std::ptr::eq(a.resource(), b.resource())
                && a.eligibility() == b.eligibility()
                && a.observed() == b.observed()
                && a.evidence_source() == b.evidence_source()
        },
    )?;
    filter_json_array(
        coverage,
        "scopes",
        source.scope_outcomes(),
        filtered.scope_outcomes(),
        |a, b| {
            std::ptr::eq(a.scope(), b.scope())
                && a.outcome() == b.outcome()
                && a.evidence_source() == b.evidence_source()
        },
    )?;
    filter_json_array(
        coverage,
        "explanations",
        source.scope_explanations(),
        filtered.scope_explanations(),
        |a, b| {
            std::ptr::eq(a.scope(), b.scope())
                && a.outcome() == b.outcome()
                && a.evidence_source() == b.evidence_source()
                && a.explanation() == b.explanation()
        },
    )?;
    filter_json_array(
        object,
        "findings",
        source.findings(),
        filtered.findings(),
        |a, b| {
            std::ptr::eq(a.finding(), b.finding())
                && std::ptr::eq(a.resource(), b.resource())
                && a.rank() == b.rank()
        },
    )?;
    filter_json_array(
        object,
        "source_links",
        source.source_links(),
        filtered.source_links(),
        |a, b| std::ptr::eq(a, *b) && a.evidence_source() == b.evidence_source(),
    )?;
    object.insert("is_green".to_owned(), Value::Bool(filtered.is_green()));
    Ok(safe)
}

fn filter_json_array<T, U>(
    object: &mut serde_json::Map<String, Value>,
    field: &str,
    source: &[T],
    selected: &[U],
    same: impl FnMut(&T, &U) -> bool,
) -> Result<(), ComposeError> {
    let original = match object.remove(field) {
        Some(Value::Array(rows)) => rows,
        _ => return Err(ComposeError::ProjectionMismatch),
    };
    if original.len() != source.len() {
        return Err(ComposeError::ProjectionMismatch);
    }
    let positions = row_positions(source, selected, same)?;
    let mut projected = Vec::new();
    projected
        .try_reserve_exact(positions.len())
        .map_err(|_| ComposeError::Allocation)?;
    let mut positions = positions.into_iter().peekable();
    for (index, row) in original.into_iter().enumerate() {
        if positions.peek().copied() == Some(index) {
            projected.push(row);
            positions.next();
        }
    }
    if positions.next().is_some() {
        return Err(ComposeError::ProjectionMismatch);
    }
    object.insert(field.to_owned(), Value::Array(projected));
    Ok(())
}

fn resource_rows<'data>(
    context: &SectionRowsContext<'_, 'data>,
    source: &crate::evidence::view::SectionView<'data>,
    filtered: &FilteredSection<'_, 'data>,
    safe: &[Value],
) -> Result<Vec<ResourceRow>, ComposeError> {
    let positions = row_positions(
        source.resource_coverage(),
        filtered.resource_coverage(),
        |a, b| {
            std::ptr::eq(a.resource(), b.resource())
                && a.eligibility() == b.eligibility()
                && a.observed() == b.observed()
                && a.evidence_source() == b.evidence_source()
        },
    )?;
    validate_positions(&positions, safe)?;
    bounded_vec(positions.len(), |rows| {
        for (index, row) in filtered.resource_coverage().iter().enumerate() {
            rows.push(ResourceRow {
                owner: context.owner,
                reference: ResourceRef(opaque(
                    context.identity,
                    context.resources,
                    row.resource(),
                )?),
                evidence: EvidenceRef(evidence_id(
                    context.identity,
                    context.evidence,
                    EvidenceKey::Source(row.evidence_source()),
                )?),
                eligibility: row.eligibility(),
                observed: row.observed(),
                safe_index: index,
            });
        }
        Ok(())
    })
}

fn finding_rows<'data>(
    context: &SectionRowsContext<'_, 'data>,
    source: &crate::evidence::view::SectionView<'data>,
    filtered: &FilteredSection<'_, 'data>,
    safe: &[Value],
    safe_resources: &[Value],
) -> Result<Vec<FindingRow>, ComposeError> {
    let positions = row_positions(source.findings(), filtered.findings(), |a, b| {
        std::ptr::eq(a.finding(), b.finding())
            && std::ptr::eq(a.resource(), b.resource())
            && a.rank() == b.rank()
    })?;
    validate_positions(&positions, safe)?;
    bounded_vec(positions.len(), |rows| {
        for (index, (row, source_index)) in filtered.findings().iter().zip(positions).enumerate() {
            let evidence_links = bounded_vec(
                row.finding()
                    .provenance()
                    .len()
                    .checked_mul(2)
                    .ok_or(ComposeError::ReferenceLimit)?,
                |links| {
                    for provenance in row.finding().provenance() {
                        links.push(EvidenceRef(evidence_id(
                            context.identity,
                            context.evidence,
                            EvidenceKey::Source(provenance.source()),
                        )?));
                        let reference = provenance.evidence_reference();
                        links.push(EvidenceRef(evidence_id(
                            context.identity,
                            context.evidence,
                            EvidenceKey::Provenance(*reference.as_bytes()),
                        )?));
                    }
                    Ok(())
                },
            )?;
            let original_index = context
                .source_base
                .checked_add(source_index)
                .ok_or(ComposeError::ReferenceLimit)?;
            let safe_row = safe.get(index).ok_or(ComposeError::ProjectionMismatch)?;
            let local_id =
                u32::try_from(original_index).map_err(|_| ComposeError::ReferenceLimit)?;
            if !context
                .shared
                .finding_matches(local_id, row.finding(), row.resource(), row.rank())
            {
                return Err(ComposeError::ProjectionMismatch);
            }
            let safe_resource = filtered
                .resource_coverage()
                .binary_search_by(|resource| resource.resource().cmp(row.resource()))
                .ok()
                .and_then(|index| safe_resources.get(index));
            validate_safe_finding(safe_row, row, original_index, safe_resource)?;
            rows.push(FindingRow {
                owner: context.owner,
                reference: FindingRef(OpaqueId::new(
                    context.identity,
                    context
                        .presentation_base
                        .checked_add(rows.len())
                        .ok_or(ComposeError::ReferenceLimit)?,
                )?),
                resource: ResourceRef(opaque(context.identity, context.resources, row.resource())?),
                rank: row.rank(),
                evidence: evidence_links,
                safe_index: index,
            });
        }
        Ok(())
    })
}

fn link_rows<'data>(
    context: &SectionRowsContext<'_, 'data>,
    source: &crate::evidence::view::SectionView<'data>,
    filtered: &FilteredSection<'_, 'data>,
    safe: &[Value],
) -> Result<Vec<EvidenceLink>, ComposeError> {
    let positions = row_positions(source.source_links(), filtered.source_links(), |a, b| {
        std::ptr::eq(a, *b)
    })?;
    validate_positions(&positions, safe)?;
    bounded_vec(positions.len(), |rows| {
        for (index, link) in filtered.source_links().iter().enumerate() {
            rows.push(EvidenceLink {
                owner: context.owner,
                resource: ResourceRef(opaque(
                    context.identity,
                    context.resources,
                    link.resource(),
                )?),
                evidence: EvidenceRef(evidence_id(
                    context.identity,
                    context.evidence,
                    EvidenceKey::Source(link.evidence_source()),
                )?),
                safe_index: index,
            });
        }
        Ok(())
    })
}

fn scope_rows<'data>(
    context: &SectionRowsContext<'_, 'data>,
    source: &crate::evidence::view::SectionView<'data>,
    filtered: &FilteredSection<'_, 'data>,
    safe: &[Value],
) -> Result<Vec<ScopeRow>, ComposeError> {
    let positions = row_positions(
        source.scope_outcomes(),
        filtered.scope_outcomes(),
        |a, b| {
            std::ptr::eq(a.scope(), b.scope())
                && a.outcome() == b.outcome()
                && a.evidence_source() == b.evidence_source()
        },
    )?;
    validate_positions(&positions, safe)?;
    bounded_vec(positions.len(), |rows| {
        for (index, row) in filtered.scope_outcomes().iter().enumerate() {
            rows.push(ScopeRow {
                owner: context.owner,
                reference: ScopeRef(opaque(context.identity, context.scopes, row.scope())?),
                parent: row
                    .scope()
                    .parent()
                    .map(|key| opaque(context.identity, context.resources, key).map(ResourceRef))
                    .transpose()?,
                evidence: EvidenceRef(evidence_id(
                    context.identity,
                    context.evidence,
                    EvidenceKey::Source(row.evidence_source()),
                )?),
                outcome: row.outcome(),
                safe_index: index,
            });
        }
        Ok(())
    })
}

fn explanation_rows<'data>(
    context: &SectionRowsContext<'_, 'data>,
    source: &crate::evidence::view::SectionView<'data>,
    filtered: &FilteredSection<'_, 'data>,
    safe: &[Value],
) -> Result<Vec<ExplanationRow>, ComposeError> {
    let positions = row_positions(
        source.scope_explanations(),
        filtered.scope_explanations(),
        |a, b| {
            std::ptr::eq(a.scope(), b.scope())
                && a.outcome() == b.outcome()
                && a.evidence_source() == b.evidence_source()
                && a.explanation() == b.explanation()
        },
    )?;
    validate_positions(&positions, safe)?;
    bounded_vec(positions.len(), |rows| {
        for (index, row) in filtered.scope_explanations().iter().enumerate() {
            rows.push(ExplanationRow {
                owner: context.owner,
                scope: ScopeRef(opaque(context.identity, context.scopes, row.scope())?),
                evidence: EvidenceRef(evidence_id(
                    context.identity,
                    context.evidence,
                    EvidenceKey::Source(row.evidence_source()),
                )?),
                outcome: row.outcome(),
                safe_index: index,
            });
        }
        Ok(())
    })
}

fn unknown_resource_rows<'data>(
    filtered: &FilteredReport<'_, 'data>,
    section: &str,
) -> Result<Vec<UnknownResourceRow>, ComposeError> {
    let count = filtered
        .unknown_resources()
        .iter()
        .filter(|row| row.section_id() == section)
        .count();
    bounded_vec(count, |output| {
        for row in filtered
            .unknown_resources()
            .iter()
            .filter(|row| row.section_id() == section)
        {
            output.push(UnknownResourceRow {
                dimensions: dimensions(row.dimensions())?,
            });
        }
        Ok(())
    })
}

fn unknown_scope_rows<'data>(
    filtered: &FilteredReport<'_, 'data>,
    section: &str,
) -> Result<Vec<UnknownScopeRow>, ComposeError> {
    let count = filtered
        .unknown_scopes()
        .iter()
        .filter(|row| row.section_id() == section)
        .count();
    bounded_vec(count, |output| {
        for row in filtered
            .unknown_scopes()
            .iter()
            .filter(|row| row.section_id() == section)
        {
            output.push(UnknownScopeRow {
                dimensions: dimensions(row.dimensions())?,
            });
        }
        Ok(())
    })
}

fn dimensions(
    mask: super::filter::UnknownDimensions,
) -> Result<Vec<FilterDimension>, ComposeError> {
    bounded_vec(DIMENSIONS.len(), |output| {
        output.extend(
            DIMENSIONS
                .iter()
                .copied()
                .filter(|dimension| mask.contains(*dimension)),
        );
        Ok(())
    })
}

fn row_positions<T, U>(
    source: &[T],
    selected: &[U],
    mut same: impl FnMut(&T, &U) -> bool,
) -> Result<Vec<usize>, ComposeError> {
    if source.len() > MAX_REPORT_LOCAL_ROWS || selected.len() > source.len() {
        return Err(ComposeError::ReferenceLimit);
    }
    bounded_vec(selected.len(), |indexes| {
        let mut cursor = 0usize;
        for row in selected {
            let tail = source
                .get(cursor..)
                .ok_or(ComposeError::ProjectionMismatch)?;
            let offset = tail
                .iter()
                .position(|candidate| same(candidate, row))
                .ok_or(ComposeError::ProjectionMismatch)?;
            let position = cursor
                .checked_add(offset)
                .ok_or(ComposeError::ProjectionMismatch)?;
            if !decision::projection_position_valid(cursor, position, source.len()) {
                return Err(ComposeError::ProjectionMismatch);
            }
            cursor = position
                .checked_add(1)
                .ok_or(ComposeError::ProjectionMismatch)?;
            indexes.push(position);
        }
        Ok(())
    })
}

fn validate_safe_finding(
    safe: &Value,
    finding: &FindingView<'_>,
    local_id: usize,
    resource: Option<&Value>,
) -> Result<(), ComposeError> {
    let local_id_value = u64::try_from(local_id).map_err(|_| ComposeError::ReferenceLimit)?;
    let expected_local = safe.get("report_local_id").and_then(Value::as_u64);
    let expected_rank = safe.get("rank").and_then(Value::as_u64);
    let redacted = safe.get("stable_id").is_none();
    let identity_matches = safe
        .get("stable_id")
        .and_then(Value::as_array)
        .is_some_and(|bytes| {
            bytes.len() == finding.stable_id().as_bytes().len()
                && bytes
                    .iter()
                    .zip(finding.stable_id().as_bytes())
                    .all(|(value, byte)| value.as_u64() == Some(u64::from(*byte)))
        });
    let local_redacted_match = expected_local == Some(local_id_value);
    let identity_valid = decision::safe_identifier_matches(
        expected_local.is_some() || identity_matches,
        identity_matches,
        redacted && local_redacted_match,
    ) && (expected_local.is_none() || local_redacted_match);
    let provenance = safe
        .get("provenance")
        .and_then(Value::as_array)
        .ok_or(ComposeError::ProjectionMismatch)?;
    let provenance_matches = provenance.len() == finding.finding().provenance().len()
        && provenance
            .iter()
            .zip(finding.finding().provenance())
            .all(|(safe, source)| {
                if expected_local.is_some() {
                    safe.get("report_local_id").and_then(Value::as_u64) == Some(local_id_value)
                        && safe.get("evidence_reference").is_none()
                } else {
                    safe.get("report_local_id").is_none()
                        && bytes_match(
                            safe.get("evidence_reference"),
                            source.evidence_reference().as_bytes(),
                        )
                        && bytes_match(safe.get("source"), source.source())
                }
            });
    let resource_matches = safe.get("resource").is_some_and(Value::is_object)
        && resource.is_none_or(|coverage| safe.get("resource") == coverage.get("resource"));
    if expected_rank == Some(u64::from(finding.rank()))
        && identity_valid
        && provenance_matches
        && resource_matches
    {
        Ok(())
    } else {
        Err(ComposeError::ProjectionMismatch)
    }
}

fn bytes_match(value: Option<&Value>, expected: &[u8]) -> bool {
    value.and_then(Value::as_array).is_some_and(|actual| {
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(value, byte)| value.as_u64() == Some(u64::from(*byte)))
    })
}

fn validate_positions(positions: &[usize], safe: &[Value]) -> Result<(), ComposeError> {
    if !decision::parallel_rows_match(positions.len(), safe.len()) {
        Err(ComposeError::ProjectionMismatch)
    } else {
        Ok(())
    }
}

fn bounded_vec<T>(
    count: usize,
    fill: impl FnOnce(&mut Vec<T>) -> Result<(), ComposeError>,
) -> Result<Vec<T>, ComposeError> {
    if count > MAX_REPORT_LOCAL_ROWS {
        return Err(ComposeError::ReferenceLimit);
    }
    let mut values = Vec::new();
    values
        .try_reserve_exact(count)
        .map_err(|_| ComposeError::Allocation)?;
    fill(&mut values)?;
    Ok(values)
}

fn finding_offset(view: &AssessmentView<'_>, section_id: &str) -> Result<usize, ComposeError> {
    let mut offset = 0usize;
    for section in view.sections() {
        if section.id() == section_id {
            return Ok(offset);
        }
        offset = offset
            .checked_add(section.findings().len())
            .ok_or(ComposeError::ReferenceLimit)?;
    }
    Err(ComposeError::ProjectionMismatch)
}

fn filtered_section<'view, 'data>(
    report: &'view FilteredReport<'view, 'data>,
    id: &str,
) -> Result<&'view FilteredSection<'view, 'data>, ComposeError> {
    report
        .sections()
        .iter()
        .find(|section| section.id() == id)
        .ok_or(ComposeError::ProjectionMismatch)
}

fn array<'a>(
    object: &'a serde_json::Map<String, Value>,
    field: &str,
) -> Result<&'a [Value], ComposeError> {
    object
        .get(field)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or(ComposeError::ProjectionMismatch)
}

fn safe_row<'a>(value: &'a Value, parent: &str, field: &str, index: usize) -> Option<&'a Value> {
    let object = if parent.is_empty() {
        value
    } else {
        value.get(parent)?
    };
    object.get(field)?.as_array()?.get(index)
}

fn opaque<T: Ord>(
    identity: &Arc<()>,
    entries: &[&T],
    target: &T,
) -> Result<OpaqueId, ComposeError> {
    let index = entries
        .binary_search_by(|candidate| (*candidate).cmp(target))
        .map_err(|_| ComposeError::ProjectionMismatch)?;
    OpaqueId::new(identity, index)
}

fn evidence_id(
    identity: &Arc<()>,
    entries: &[EvidenceKey<'_>],
    target: EvidenceKey<'_>,
) -> Result<OpaqueId, ComposeError> {
    let index = entries
        .binary_search_by(|candidate| evidence_order(candidate, &target))
        .map_err(|_| ComposeError::ProjectionMismatch)?;
    OpaqueId::new(identity, index)
}

fn evidence_order(left: &EvidenceKey<'_>, right: &EvidenceKey<'_>) -> std::cmp::Ordering {
    match (left, right) {
        (EvidenceKey::Source(a), EvidenceKey::Source(b)) => a.cmp(b),
        (EvidenceKey::Source(_), EvidenceKey::Provenance(_)) => std::cmp::Ordering::Less,
        (EvidenceKey::Provenance(_), EvidenceKey::Source(_)) => std::cmp::Ordering::Greater,
        (EvidenceKey::Provenance(a), EvidenceKey::Provenance(b)) => a.cmp(b),
    }
}
