use std::cmp::Ordering;
use std::sync::Arc;

use inventory_core::inventory::{ResourceKey, ScopeKey, ScopeOutcome};

use super::fact::{
    Eligibility, Finding, MAX_EVIDENCE_SOURCE_BYTES, ReasonCode, ResourceScope, SnapshotEnvelope,
};
use crate::finance::annualized_cost::{FxRate, ObservationWindow};
use crate::finance::attribution_coverage::AttributionCoverage;
use crate::finance::gpu_sagemaker_spend::ComputeServiceTotals;
use crate::report::finance::{FinanceAttributionReport, FinanceAttributionReportError};

mod decision;

pub use self::decision::SectionStatus;
use self::decision::{
    EvidenceProjection, ScopeOutcomeClass, outcome_is_complete, outcome_is_partial,
    outcome_is_unavailable, outcome_is_unknown,
};

pub const MAX_SECTIONS: usize = 64;
pub const MAX_SECTION_ID_BYTES: usize = 128;
pub const MAX_SOURCE_LINK_BYTES: usize = MAX_EVIDENCE_SOURCE_BYTES;
pub const MAX_SCOPE_OUTCOMES: usize = 4096;
pub const MAX_FINDINGS: usize = 4096;
pub const MAX_SOURCE_LINKS: usize = 4096;
pub const MAX_RESOURCE_COVERAGE: usize = 4096;
pub const MAX_SECTION_HISTORY: usize = MAX_SECTIONS;
pub const MAX_SCOPE_EXPLANATION_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResourceDenominator {
    Known { eligible: u32, observed: u32 },
    Unknown,
}

impl ResourceDenominator {
    fn counts(self) -> (Option<u32>, Option<u32>) {
        match self {
            Self::Known { eligible, observed } => (Some(eligible), Some(observed)),
            Self::Unknown => (None, None),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScopeDenominator {
    Known { expected: u32 },
    Unknown,
}

impl ScopeDenominator {
    fn count(self) -> Option<u32> {
        match self {
            Self::Known { expected } => Some(expected),
            Self::Unknown => None,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum ViewError {
    #[error("assessment view has too many sections")]
    TooManySections,
    #[error("assessment section has too many findings")]
    TooManyFindings,
    #[error("assessment section has too many evidence links")]
    TooManySourceLinks,
    #[error("assessment section has too many resource coverage entries")]
    TooManyResourceCoverage,
    #[error("assessment section has too many scope outcomes")]
    TooManyScopeOutcomes,
    #[error("assessment section has too many scope explanations")]
    TooManyScopeExplanations,
    #[error("scope explanations do not match incomplete scope outcomes")]
    ScopeExplanationCountMismatch,
    #[error("scope explanation is empty or too long, or has no matching source link")]
    InvalidScopeExplanation,
    #[error("assessment source link is empty or too long")]
    InvalidSourceLink,
    #[error("assessment section identifier is empty or too long")]
    InvalidSectionId,
    #[error("assessment section status is inconsistent with its evidence")]
    InvalidStatus,
    #[error("assessment coverage denominator is inconsistent")]
    InvalidDenominator,
    #[error("finding has no source evidence link")]
    FindingWithoutEvidence,
    #[error("scope outcome has no source evidence link")]
    ScopeEvidenceWithoutLink,
    #[error("assessment section to replace does not exist")]
    SectionNotFound,
    #[error("assessment section identifier is duplicated")]
    DuplicateSection,
    #[error("assessment section history is at capacity")]
    HistoryFull,
    #[error("resource coverage evidence has no source evidence link")]
    ResourceCoverageWithoutLink,
    #[error("scope parent is missing resource coverage evidence")]
    MissingResourceCoverage,
    #[error("resource coverage evidence contains a duplicate resource")]
    DuplicateResourceCoverage,
    #[error("assessment view allocation failed")]
    Allocation,
    #[error("finance attribution report could not be published: {0}")]
    FinanceAttributionReport(#[from] FinanceAttributionReportError),
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct FindingView<'a> {
        finding: &'a Finding => value,
        resource: &'a ResourceKey => value,
        rank: u32 => value,
    }
}

impl<'a> FindingView<'a> {
    #[must_use]
    pub fn stable_id(&self) -> super::fact::StableId {
        self.finding.stable_id()
    }

    #[must_use]
    pub fn amount_basis(&self) -> super::fact::AmountBasis {
        self.finding.envelope().amount_basis()
    }

    #[must_use]
    pub fn coverage_class(&self) -> super::fact::CoverageClass {
        self.finding.envelope().coverage_class()
    }

    #[must_use]
    pub fn next_action(&self) -> super::fact::NextAction {
        self.finding.envelope().next_action()
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct FindingResourceBinding<'a> {
        finding: &'a Finding => value,
        resource: &'a ResourceKey => value,
    }
}

impl<'a> FindingResourceBinding<'a> {
    #[must_use]
    pub fn new(finding: &'a Finding, resource: &'a ResourceKey) -> Self {
        Self { finding, resource }
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ScopeOutcomeEvidence<'a> {
        @new(pub);
        scope: &'a ScopeKey => value,
        outcome: ScopeOutcome => value,
        evidence_source: &'a [u8] => value,
    }
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ScopeExplanation<'a> {
        @new(pub);
        outcome: ScopeOutcome => value,
        scope: &'a ScopeKey => value,
        evidence_source: &'a [u8] => value,
        explanation: &'a [u8] => value,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLink<'a> {
    key: &'a ResourceKey,
    evidence_source: &'a [u8],
}

record! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ResourceCoverageEvidence<'a> {
        @new(pub);
        resource: &'a ResourceKey,
        eligibility: Eligibility,
        observed: bool,
        evidence_source: &'a [u8],
    }
}

impl<'a> ResourceCoverageEvidence<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures
        value.account.as_str()@ == self.resource.account.as_str()@,
        value.region.as_str()@ == self.resource.region.as_str()@,
        value.kind.as_str()@ == self.resource.kind.as_str()@,
        value.id.as_str()@ == self.resource.id.as_str()@,
    ))]
    #[must_use]
    pub fn resource(&self) -> &'a ResourceKey {
        self.resource
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.eligibility,))]
    #[must_use]
    pub fn eligibility(&self) -> Eligibility {
        self.eligibility
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.observed,))]
    #[must_use]
    pub fn observed(&self) -> bool {
        self.observed
    }

    #[must_use]
    pub fn evidence_source(&self) -> &'a [u8] {
        self.evidence_source
    }
}

impl<'a> SourceLink<'a> {
    #[must_use]
    pub fn resource(&self) -> &'a ResourceKey {
        self.key
    }

    #[must_use]
    pub fn evidence_source(&self) -> &'a [u8] {
        self.evidence_source
    }
}

record! {
    #[derive(Clone, Debug, PartialEq)]
    pub struct SectionView<'a> {
        id: &'a str,
        status: SectionStatus,
        findings: Vec<FindingView<'a>> => borrow &[FindingView<'a>],
        eligible_resources: ResourceDenominator => value,
        default_resources: ResourceDenominator,
        unknown_resources: u32 => value,
        expected_scopes: ScopeDenominator => value,
        complete_scopes: u32 => value,
        partial_scopes: u32 => value,
        unavailable_scopes: u32 => value,
        unknown_scopes: u32 => value,
        source_links: Vec<SourceLink<'a>> => borrow &[SourceLink<'a>],
        scope_outcomes: Vec<ScopeOutcomeEvidence<'a>> => borrow &[ScopeOutcomeEvidence<'a>],
        resource_coverage: Vec<ResourceCoverageEvidence<'a>>,
        scope_explanations: Vec<ScopeExplanation<'a>> => borrow &[ScopeExplanation<'a>],
        evidence_complete: bool,
        observed_at_ms: u64,
    }
}

impl<'a> SectionView<'a> {
    #[must_use]
    pub fn id(&self) -> &'a str {
        self.id
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(status => ensures status == self.status,))]
    #[must_use]
    pub fn status(&self) -> SectionStatus {
        self.status
    }

    #[must_use]
    pub fn observed_resources(&self) -> Option<u32> {
        self.eligible_resources.counts().1
    }

    #[must_use]
    pub fn default_resources(&self) -> ResourceDenominator {
        self.default_resources
    }

    #[must_use]
    pub fn observed_default_resources(&self) -> Option<u32> {
        self.default_resources.counts().1
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(coverage => ensures coverage@ == self.resource_coverage@,))]
    #[must_use]
    pub fn resource_coverage(&self) -> &[ResourceCoverageEvidence<'a>] {
        &self.resource_coverage
    }

    pub fn unavailable_scope_explanations(&self) -> impl Iterator<Item = &ScopeExplanation<'a>> {
        self.scope_explanations.iter().filter(|explanation| {
            matches!(
                explanation.outcome,
                ScopeOutcome::Inaccessible | ScopeOutcome::Unsupported | ScopeOutcome::Failed
            )
        })
    }

    pub fn unknown_scope_explanations(&self) -> impl Iterator<Item = &ScopeExplanation<'a>> {
        self.scope_explanations
            .iter()
            .filter(|explanation| explanation.outcome == ScopeOutcome::Unobserved)
    }

    pub fn partial_scope_explanations(&self) -> impl Iterator<Item = &ScopeExplanation<'a>> {
        self.scope_explanations
            .iter()
            .filter(|explanation| explanation.outcome == ScopeOutcome::Partial)
    }

    #[must_use]
    pub fn observed_at_ms(&self) -> u64 {
        self.observed_at_ms
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(
        inventory_verus,
        verus_spec(green => ensures
            green ==> self.status == SectionStatus::Complete,
            green ==> self.evidence_complete,
            green ==> self.unknown_resources == 0,
            decision::section_is_unavailable(self.status) ==> !green,
        )
    )]
    #[cfg_attr(
        flux,
        flux::sig(fn(&self) -> bool{green: !green || (self.status == SectionStatus::Complete && self.evidence_complete && self.unknown_resources == 0)})
    )]
    #[must_use]
    pub fn is_green(&self) -> bool {
        decision::render_green(
            self.status,
            self.coverage_complete(),
            self.evidence_complete,
        )
    }

    #[must_use]
    pub fn coverage_complete(&self) -> bool {
        match (
            self.eligible_resources.counts(),
            self.default_resources.counts(),
            self.expected_scopes.count(),
        ) {
            (
                (Some(eligible), Some(observed)),
                (Some(defaults), Some(observed_defaults)),
                Some(scopes),
            ) => {
                self.unknown_resources == 0
                    && decision::coverage_complete(
                        (true, eligible, observed),
                        (true, defaults, observed_defaults),
                        (true, scopes, self.complete_scopes, self.unknown_scopes),
                    )
            }
            _ => false,
        }
    }
}

pub struct SectionInput<'a, 'input> {
    pub id: &'a str,
    pub status: SectionStatus,
    pub findings: &'input [&'a Finding],
    pub eligible_resources: ResourceDenominator,
    pub default_resources: ResourceDenominator,
    pub resource_coverage: &'input [ResourceCoverageEvidence<'a>],
    pub expected_scopes: ScopeDenominator,
    pub scope_outcomes: &'input [ScopeOutcomeEvidence<'a>],
    pub source_links: &'input [(&'a ResourceKey, &'a [u8])],
    pub scope_explanations: &'input [ScopeExplanation<'a>],
    pub observed_at_ms: u64,
}

#[derive(Debug, Default)]
pub struct ViewBuilder<'a> {
    sections: Vec<SectionView<'a>>,
    history: Vec<SectionView<'a>>,
    rejected_sections: Vec<&'a str>,
    finance_attribution: Option<FinanceAttributionReport<'a>>,
    compute_finance_attribution: Option<FinanceAttributionReport<'a>>,
}

impl<'a> ViewBuilder<'a> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn section(&self, id: &str) -> Option<&SectionView<'a>> {
        self.sections
            .binary_search_by(|section| section.id.cmp(id))
            .ok()
            .and_then(|index| self.sections.get(index))
    }

    pub fn add_section(&mut self, input: SectionInput<'a, '_>) -> Result<(), ViewError> {
        self.build_section(input, false, &[], None)
    }

    pub fn publish_finance_attribution(
        &mut self,
        coverage: &AttributionCoverage<'_, '_, 'a>,
    ) -> Result<(), ViewError> {
        self.finance_attribution = None;
        self.finance_attribution = Some(FinanceAttributionReport::from_coverage(coverage)?);
        Ok(())
    }

    pub fn publish_compute_finance_attribution(
        &mut self,
        spend: &ComputeServiceTotals<'a, '_>,
    ) -> Result<(), ViewError> {
        self.compute_finance_attribution = None;
        self.compute_finance_attribution =
            Some(FinanceAttributionReport::from_compute_spend(spend)?);
        Ok(())
    }

    pub fn publish_finance_attribution_with_annualization(
        &mut self,
        coverage: &AttributionCoverage<'_, '_, 'a>,
        window: ObservationWindow<'a>,
        fx: FxRate<'_>,
    ) -> Result<(), ViewError> {
        self.finance_attribution = None;
        self.finance_attribution = Some(
            FinanceAttributionReport::from_coverage_with_annualization(coverage, window, fx)?,
        );
        Ok(())
    }

    pub fn add_section_with_finding_resources(
        &mut self,
        input: SectionInput<'a, '_>,
        finding_resources: &[FindingResourceBinding<'a>],
    ) -> Result<(), ViewError> {
        self.build_section(input, false, finding_resources, None)
    }

    pub fn replace_section(&mut self, input: SectionInput<'a, '_>) -> Result<(), ViewError> {
        self.replace_section_with_finding_resources(input, &[])
    }

    pub fn replace_section_with_finding_resources(
        &mut self,
        input: SectionInput<'a, '_>,
        finding_resources: &[FindingResourceBinding<'a>],
    ) -> Result<(), ViewError> {
        let id = input.id;
        if id.is_empty() || id.len() > MAX_SECTION_ID_BYTES {
            return Err(ViewError::InvalidSectionId);
        }
        let existing = self.sections.binary_search_by(|section| section.id.cmp(id));
        if existing.is_err() && !self.is_rejected(id) {
            return Err(ViewError::SectionNotFound);
        }
        let can_record_rejection =
            self.is_rejected(id) || self.rejected_sections.try_reserve(1).is_ok();
        if let Ok(index) = existing
            && self.history.len() < MAX_SECTION_HISTORY
            && self.history.try_reserve(1).is_err()
        {
            if let Some(section) = self.sections.get_mut(index) {
                section.status = SectionStatus::Unavailable;
                section.evidence_complete = false;
            }
            if can_record_rejection && !self.is_rejected(id) {
                self.rejected_sections.push(id);
            }
            return Err(ViewError::Allocation);
        }
        let result = self.build_section(input, true, finding_resources, Some(existing));
        if result.is_err()
            && let Ok(index) = existing
        {
            self.reject_existing_section(id, index, can_record_rejection);
        }
        result
    }

    fn is_rejected(&self, id: &str) -> bool {
        self.rejected_sections.contains(&id)
    }

    fn reject_existing_section(&mut self, id: &'a str, index: usize, can_record: bool) {
        if can_record {
            self.retire_rejected_section(index);
            if !self.is_rejected(id) {
                self.rejected_sections.push(id);
            }
        } else if let Some(section) = self.sections.get_mut(index) {
            section.status = SectionStatus::Unavailable;
            section.evidence_complete = false;
        }
    }

    fn remove_rejected_section(&mut self, id: &str) {
        if let Some(index) = self
            .rejected_sections
            .iter()
            .position(|rejected| *rejected == id)
        {
            self.rejected_sections.remove(index);
        }
    }

    fn record_history(&mut self, section: SectionView<'a>) {
        if self.history.len() == MAX_SECTION_HISTORY {
            self.history.remove(0);
        }
        self.history.push(section);
    }

    fn retire_rejected_section(&mut self, index: usize) {
        if index < self.sections.len() {
            let mut retired = self.sections.remove(index);
            retired.status = SectionStatus::Unavailable;
            retired.evidence_complete = false;
            self.record_history(retired);
        }
    }

    fn build_section(
        &mut self,
        input: SectionInput<'a, '_>,
        replace_existing: bool,
        finding_resources: &[FindingResourceBinding<'a>],
        existing_index: Option<Result<usize, usize>>,
    ) -> Result<(), ViewError> {
        let inner_existing_index =
            self.validate_section_placement(&input, replace_existing, existing_index)?;
        validate_section_input(&input, finding_resources.len())?;
        let prepared = prepare_coverage(&input)?;
        validate_denominators(&input, &prepared)?;
        validate_section_status(&input, &prepared)?;
        let id = input.id;
        let section = build_section_view(input, finding_resources, prepared)?;
        self.store_section(inner_existing_index, section)?;
        self.remove_rejected_section(id);
        Ok(())
    }

    fn validate_section_placement(
        &self,
        input: &SectionInput<'a, '_>,
        replace_existing: bool,
        existing_index: Option<Result<usize, usize>>,
    ) -> Result<Result<usize, usize>, ViewError> {
        if input.id.is_empty() || input.id.len() > MAX_SECTION_ID_BYTES {
            return Err(ViewError::InvalidSectionId);
        }
        let inner_existing_index = match existing_index {
            Some(index) => index,
            None => self
                .sections
                .binary_search_by(|section| section.id.cmp(input.id)),
        };
        let rejected_index = self
            .rejected_sections
            .iter()
            .position(|rejected| *rejected == input.id);
        if replace_existing && inner_existing_index.is_err() && rejected_index.is_none() {
            return Err(ViewError::SectionNotFound);
        }
        if !replace_existing && inner_existing_index.is_ok() {
            return Err(ViewError::DuplicateSection);
        }
        if !replace_existing
            && inner_existing_index.is_err()
            && rejected_index.is_none()
            && self
                .sections
                .len()
                .saturating_add(self.rejected_sections.len())
                >= MAX_SECTIONS
        {
            return Err(ViewError::TooManySections);
        }
        Ok(inner_existing_index)
    }

    fn store_section(
        &mut self,
        existing_index: Result<usize, usize>,
        section: SectionView<'a>,
    ) -> Result<(), ViewError> {
        if let Ok(index) = existing_index {
            let previous = std::mem::replace(
                self.sections
                    .get_mut(index)
                    .ok_or(ViewError::SectionNotFound)?,
                section,
            );
            self.record_history(previous);
        } else {
            self.sections
                .try_reserve(1)
                .map_err(|_| ViewError::Allocation)?;
            self.sections.push(section);
            self.sections
                .sort_unstable_by(|left, right| left.id.cmp(right.id));
        }
        Ok(())
    }

    #[must_use]
    pub fn finish(self) -> AssessmentView<'a> {
        AssessmentView {
            identity: Arc::new(()),
            sections: self.sections,
            history: self.history,
            rejected_sections: self.rejected_sections,
            finance_attribution: self.finance_attribution,
            compute_finance_attribution: self.compute_finance_attribution,
        }
    }
}

fn build_section_view<'a>(
    input: SectionInput<'a, '_>,
    finding_resources: &[FindingResourceBinding<'a>],
    prepared: PreparedCoverage<'a>,
) -> Result<SectionView<'a>, ViewError> {
    let SectionInput {
        id,
        status,
        findings,
        eligible_resources,
        default_resources,
        expected_scopes,
        scope_explanations,
        source_links,
        observed_at_ms,
        ..
    } = input;
    let PreparedCoverage {
        scopes,
        coverage,
        outcome_counts,
        coverage_counts,
    } = prepared;
    let mut explanations =
        prepare_explanations(scope_explanations, &scopes, outcome_counts.incomplete)?;
    let links = prepare_source_links(source_links)?;
    let ranked = rank_findings(
        findings,
        finding_resources,
        &coverage,
        &links,
        status == SectionStatus::Complete,
    )?;
    explanations.sort_unstable_by(|left, right| {
        scope_outcome_index(left.outcome)
            .cmp(&scope_outcome_index(right.outcome))
            .then_with(|| left.evidence_source.cmp(right.evidence_source))
            .then_with(|| left.scope.cmp(right.scope))
            .then_with(|| left.explanation.cmp(right.explanation))
    });
    let mut section = SectionView {
        id,
        status,
        findings: ranked,
        eligible_resources,
        default_resources,
        unknown_resources: coverage_counts.unknown,
        expected_scopes,
        complete_scopes: outcome_counts.complete,
        partial_scopes: outcome_counts.partial,
        unavailable_scopes: outcome_counts.unavailable,
        unknown_scopes: outcome_counts.unknown,
        source_links: links,
        scope_outcomes: scopes,
        resource_coverage: coverage,
        scope_explanations: explanations,
        evidence_complete: false,
        observed_at_ms,
    };
    section.evidence_complete = section_evidence_complete(&section)?;
    if status == SectionStatus::Complete && !section.is_green() {
        return Err(ViewError::InvalidStatus);
    }
    Ok(section)
}

struct PreparedCoverage<'a> {
    scopes: Vec<ScopeOutcomeEvidence<'a>>,
    coverage: Vec<ResourceCoverageEvidence<'a>>,
    outcome_counts: ScopeOutcomeCounts,
    coverage_counts: ResourceCoverageCounts,
}

fn validate_section_input(
    input: &SectionInput<'_, '_>,
    finding_resources_len: usize,
) -> Result<(), ViewError> {
    if input.scope_outcomes.len() > MAX_SCOPE_OUTCOMES {
        return Err(ViewError::TooManyScopeOutcomes);
    }
    if input.findings.len() > MAX_FINDINGS || finding_resources_len > MAX_FINDINGS {
        return Err(ViewError::TooManyFindings);
    }
    if input.source_links.len() > MAX_SOURCE_LINKS {
        return Err(ViewError::TooManySourceLinks);
    }
    if input.resource_coverage.len() > MAX_RESOURCE_COVERAGE {
        return Err(ViewError::TooManyResourceCoverage);
    }
    if input.scope_explanations.len() > MAX_SCOPE_OUTCOMES {
        return Err(ViewError::TooManyScopeExplanations);
    }
    validate_explanation_text(input.scope_explanations)?;
    validate_evidence_sources(input)
}

fn validate_explanation_text(explanations: &[ScopeExplanation<'_>]) -> Result<(), ViewError> {
    if explanations.iter().any(|explanation| {
        explanation.explanation.is_empty()
            || explanation.explanation.len() > MAX_SCOPE_EXPLANATION_BYTES
    }) {
        return Err(ViewError::InvalidScopeExplanation);
    }
    Ok(())
}

fn validate_evidence_sources(input: &SectionInput<'_, '_>) -> Result<(), ViewError> {
    if input
        .source_links
        .iter()
        .any(|(_, source)| source.is_empty() || source.len() > MAX_SOURCE_LINK_BYTES)
        || input.scope_outcomes.iter().any(|scope| {
            scope.evidence_source.is_empty() || scope.evidence_source.len() > MAX_SOURCE_LINK_BYTES
        })
        || input.resource_coverage.iter().any(|resource| {
            resource.evidence_source.is_empty()
                || resource.evidence_source.len() > MAX_SOURCE_LINK_BYTES
        })
        || input.scope_explanations.iter().any(|explanation| {
            explanation.evidence_source.is_empty()
                || explanation.evidence_source.len() > MAX_SOURCE_LINK_BYTES
        })
    {
        return Err(ViewError::InvalidSourceLink);
    }
    Ok(())
}

fn prepare_coverage<'a>(input: &SectionInput<'a, '_>) -> Result<PreparedCoverage<'a>, ViewError> {
    let mut scopes = crate::try_vec_exact(input.scope_outcomes.len(), ViewError::Allocation)?;
    scopes.extend(input.scope_outcomes.iter().copied());
    scopes.sort_unstable_by(|left, right| left.scope.cmp(right.scope));
    if scopes.array_windows::<2>().any(|[a, b]| a.scope == b.scope) {
        return Err(ViewError::InvalidDenominator);
    }
    let outcome_counts = count_outcomes(&scopes)?;
    let mut coverage = crate::try_vec_exact(input.resource_coverage.len(), ViewError::Allocation)?;
    coverage.extend(input.resource_coverage.iter().copied());
    coverage.sort_unstable_by(|left, right| left.resource.cmp(right.resource));
    if coverage
        .array_windows::<2>()
        .any(|[a, b]| a.resource == b.resource)
    {
        return Err(ViewError::DuplicateResourceCoverage);
    }
    validate_scope_parents(&scopes, &coverage)?;
    let coverage_counts = count_resource_coverage(&coverage)?;
    Ok(PreparedCoverage {
        scopes,
        coverage,
        outcome_counts,
        coverage_counts,
    })
}

fn validate_scope_parents(
    scopes: &[ScopeOutcomeEvidence<'_>],
    coverage: &[ResourceCoverageEvidence<'_>],
) -> Result<(), ViewError> {
    if scopes.iter().any(|scope| {
        scope.scope.parent().is_some_and(|parent| {
            coverage
                .binary_search_by(|item| item.resource.cmp(parent))
                .is_err()
        })
    }) {
        return Err(ViewError::MissingResourceCoverage);
    }
    Ok(())
}

fn validate_denominators(
    input: &SectionInput<'_, '_>,
    prepared: &PreparedCoverage<'_>,
) -> Result<(), ViewError> {
    let (eligible, observed) = input.eligible_resources.counts();
    let (default_count, observed_defaults) = input.default_resources.counts();
    let population_not_collected = prepared.coverage.is_empty()
        && eligible.is_none()
        && default_count.is_none()
        && matches!(input.expected_scopes, ScopeDenominator::Known { expected } if expected > 0)
        && prepared
            .scopes
            .iter()
            .any(|scope| scope.outcome == ScopeOutcome::Unobserved);
    validate_declared_coverage(input, prepared, population_not_collected)?;
    let actual_expected = match input.expected_scopes {
        ScopeDenominator::Known { expected } => {
            if usize::try_from(expected).ok() != Some(input.scope_outcomes.len()) {
                return Err(ViewError::InvalidDenominator);
            }
            Some(expected)
        }
        ScopeDenominator::Unknown => None,
    };
    let eligible_counts = counted_denominator(eligible, observed);
    let default_counts = counted_denominator(default_count, observed_defaults);
    let scope_counts = (
        actual_expected.is_some(),
        actual_expected.unwrap_or(0),
        prepared.outcome_counts.complete,
        prepared.outcome_counts.unknown,
    );
    if !decision::coverage_counts_valid(eligible_counts, default_counts, scope_counts) {
        return Err(ViewError::InvalidDenominator);
    }
    Ok(())
}

fn validate_declared_coverage(
    input: &SectionInput<'_, '_>,
    prepared: &PreparedCoverage<'_>,
    population_not_collected: bool,
) -> Result<(), ViewError> {
    let (eligible, observed) = input.eligible_resources.counts();
    let (default_count, observed_defaults) = input.default_resources.counts();
    if prepared.coverage_counts.unknown == 0 {
        if !population_not_collected
            && ((eligible, observed)
                != (
                    Some(prepared.coverage_counts.eligible),
                    Some(prepared.coverage_counts.observed_eligible),
                )
                || (default_count, observed_defaults)
                    != (
                        Some(prepared.coverage_counts.defaults),
                        Some(prepared.coverage_counts.observed_defaults),
                    ))
        {
            return Err(ViewError::InvalidDenominator);
        }
    } else if eligible.is_some() || default_count.is_some() {
        return Err(ViewError::InvalidDenominator);
    }
    if observed.is_some_and(|value| eligible.is_some_and(|total| value > total))
        || observed_defaults.is_some_and(|value| default_count.is_some_and(|total| value > total))
    {
        return Err(ViewError::InvalidDenominator);
    }
    Ok(())
}

fn validate_section_status(
    input: &SectionInput<'_, '_>,
    prepared: &PreparedCoverage<'_>,
) -> Result<(), ViewError> {
    let (eligible, observed) = input.eligible_resources.counts();
    let (default_count, observed_defaults) = input.default_resources.counts();
    let actual_expected = input.expected_scopes.count();
    let eligible_counts = counted_denominator(eligible, observed);
    let default_counts = counted_denominator(default_count, observed_defaults);
    let scope_counts = (
        actual_expected.is_some(),
        actual_expected.unwrap_or(0),
        prepared.outcome_counts.complete,
        prepared.outcome_counts.unknown,
    );
    let evidence_complete = prepared.coverage_counts.unknown == 0
        && prepared
            .scopes
            .iter()
            .all(|scope| outcome_is_complete(scope_outcome_class(scope.outcome)))
        && input
            .findings
            .iter()
            .copied()
            .all(finding_evidence_complete);
    if !decision::section_admissible(
        input.status,
        eligible_counts,
        default_counts,
        scope_counts,
        evidence_complete,
    ) {
        return Err(ViewError::InvalidStatus);
    }
    if input.status == SectionStatus::Complete
        && prepared.scopes.is_empty()
        && prepared.coverage.is_empty()
        && input.findings.is_empty()
    {
        return Err(ViewError::InvalidStatus);
    }
    Ok(())
}

fn prepare_explanations<'a>(
    scope_explanations: &[ScopeExplanation<'a>],
    scopes: &[ScopeOutcomeEvidence<'a>],
    incomplete: usize,
) -> Result<Vec<ScopeExplanation<'a>>, ViewError> {
    if scope_explanations.len() != incomplete {
        return Err(ViewError::ScopeExplanationCountMismatch);
    }
    let mut explanations = crate::try_vec_exact(scope_explanations.len(), ViewError::Allocation)?;
    explanations.extend(scope_explanations.iter().copied());
    explanations.sort_unstable_by(|left, right| left.scope.cmp(right.scope));
    let mut incomplete_scopes = scopes
        .iter()
        .filter(|scope| scope.outcome != ScopeOutcome::Complete);
    for explanation in &explanations {
        let Some(scope) = incomplete_scopes.next() else {
            return Err(ViewError::ScopeExplanationCountMismatch);
        };
        if scope.scope != explanation.scope
            || scope.outcome != explanation.outcome
            || scope.evidence_source != explanation.evidence_source
        {
            return Err(ViewError::ScopeExplanationCountMismatch);
        }
    }
    if incomplete_scopes.next().is_some() {
        return Err(ViewError::ScopeExplanationCountMismatch);
    }
    Ok(explanations)
}

fn prepare_source_links<'a>(
    source_links: &[(&'a ResourceKey, &'a [u8])],
) -> Result<Vec<SourceLink<'a>>, ViewError> {
    let mut links = crate::try_vec_exact(source_links.len(), ViewError::Allocation)?;
    links.extend(
        source_links
            .iter()
            .map(|(key, evidence_source)| SourceLink {
                key,
                evidence_source,
            }),
    );
    links.sort_unstable_by(|left, right| {
        left.evidence_source
            .cmp(right.evidence_source)
            .then_with(|| left.key.id.as_str().cmp(right.key.id.as_str()))
            .then_with(|| left.key.cmp(right.key))
    });
    links.dedup_by(|left, right| {
        left.key == right.key && left.evidence_source == right.evidence_source
    });
    Ok(links)
}

fn rank_findings<'a>(
    findings: &[&'a Finding],
    finding_resources: &[FindingResourceBinding<'a>],
    coverage: &[ResourceCoverageEvidence<'a>],
    links: &[SourceLink<'a>],
    require_observed: bool,
) -> Result<Vec<FindingView<'a>>, ViewError> {
    let mut bindings = crate::try_vec_exact(finding_resources.len(), ViewError::Allocation)?;
    bindings.extend(finding_resources.iter().copied());
    bindings.sort_unstable_by_key(|binding| binding.finding.stable_id());
    let mut ranked = crate::try_vec_exact(findings.len(), ViewError::Allocation)?;
    for finding in findings.iter().copied() {
        let resource =
            finding_resource_binding(&bindings, coverage, links, finding, require_observed)?;
        ranked.push(FindingView {
            finding,
            resource,
            rank: u32::from(finding.envelope().coverage_rank()),
        });
    }
    ranked.sort_unstable_by(compare_findings);
    for (index, finding) in ranked.iter_mut().enumerate() {
        let rank = index
            .checked_add(1)
            .and_then(|rank| u32::try_from(rank).ok())
            .ok_or(ViewError::TooManyFindings)?;
        finding.rank = rank;
    }
    Ok(ranked)
}

fn finding_evidence_complete(finding: &Finding) -> bool {
    let envelope = finding.envelope();
    let context = envelope.context();
    let estimate_present = matches!(
        envelope.amount_basis(),
        super::fact::AmountBasis::KnownZero | super::fact::AmountBasis::Gross { .. }
    );
    decision::finding_evidence_complete(
        envelope.coverage_class() == super::fact::CoverageClass::Fresh,
        envelope.reason_code() == ReasonCode::None,
        estimate_present,
        context.eligibility() == Eligibility::Eligible,
        matches!(context.scope(), ResourceScope::Known(_)),
    )
}

fn section_evidence_complete(section: &SectionView<'_>) -> Result<bool, ViewError> {
    let scope_sources_linked = !section
        .scope_outcomes
        .iter()
        .any(|scope| !scope_has_source_link(&section.source_links, scope));
    if !scope_sources_linked {
        return Err(ViewError::ScopeEvidenceWithoutLink);
    }
    let resource_sources_linked = !section
        .resource_coverage
        .iter()
        .any(|resource| !resource_coverage_has_source_link(&section.source_links, resource));
    if !resource_sources_linked {
        return Err(ViewError::ResourceCoverageWithoutLink);
    }
    let finding_sources_linked = !section.findings.iter().any(|finding| {
        !finding_coverage_complete(
            &section.resource_coverage,
            &section.source_links,
            finding.finding,
            finding.resource,
            section.status == SectionStatus::Complete,
        )
    });
    if !finding_sources_linked {
        return Err(ViewError::FindingWithoutEvidence);
    }
    let scope_outcomes_complete = section
        .scope_outcomes
        .iter()
        .all(|scope| scope.outcome() == ScopeOutcome::Complete);
    let findings_complete = section
        .findings
        .iter()
        .all(|finding| finding_evidence_complete(finding.finding));
    Ok(decision::evidence_projection_complete(EvidenceProjection {
        coverage_known: section.unknown_resources == 0,
        scope_outcomes_complete,
        finding_evidence_complete: findings_complete,
        scope_sources_linked,
        resource_sources_linked,
        finding_sources_linked,
    }))
}

fn counted_denominator(total: Option<u32>, observed: Option<u32>) -> (bool, u32, u32) {
    let mut counted = (false, 0, 0);
    if let Some(declared) = total {
        counted.0 = true;
        counted.1 = declared;
    }
    if let Some(seen) = observed {
        counted.2 = seen;
    }
    counted
}

#[derive(Clone, Copy, Debug, Default)]
struct ResourceCoverageCounts {
    eligible: u32,
    observed_eligible: u32,
    defaults: u32,
    observed_defaults: u32,
    unknown: u32,
}

fn count_resource_coverage(
    coverage: &[ResourceCoverageEvidence<'_>],
) -> Result<ResourceCoverageCounts, ViewError> {
    coverage
        .iter()
        .try_fold(ResourceCoverageCounts::default(), |mut counts, resource| {
            let (total, observed) = match resource.eligibility {
                Eligibility::Eligible => (&mut counts.eligible, &mut counts.observed_eligible),
                Eligibility::DefaultResource => {
                    (&mut counts.defaults, &mut counts.observed_defaults)
                }
                Eligibility::Unknown => {
                    counts.unknown = counts
                        .unknown
                        .checked_add(1)
                        .ok_or(ViewError::InvalidDenominator)?;
                    return Ok(counts);
                }
            };
            *total = total.checked_add(1).ok_or(ViewError::InvalidDenominator)?;
            if resource.observed {
                *observed = observed
                    .checked_add(1)
                    .ok_or(ViewError::InvalidDenominator)?;
            }
            Ok(counts)
        })
}

fn resource_coverage_has_source_link(
    links: &[SourceLink<'_>],
    coverage: &ResourceCoverageEvidence<'_>,
) -> bool {
    links
        .binary_search_by(|link| {
            link.evidence_source
                .cmp(coverage.evidence_source)
                .then_with(|| link.key.id.as_str().cmp(coverage.resource.id.as_str()))
                .then_with(|| link.key.cmp(coverage.resource))
        })
        .is_ok()
}

fn scope_has_source_link(links: &[SourceLink<'_>], scope: &ScopeOutcomeEvidence<'_>) -> bool {
    match scope.scope.parent() {
        Some(parent) => links
            .binary_search_by(|link| {
                link.evidence_source
                    .cmp(scope.evidence_source)
                    .then_with(|| link.key.id.as_str().cmp(parent.id.as_str()))
                    .then_with(|| link.key.cmp(parent))
            })
            .is_ok(),
        None => true,
    }
}

fn finding_resource_binding<'a>(
    bindings: &[FindingResourceBinding<'a>],
    coverage: &[ResourceCoverageEvidence<'a>],
    links: &[SourceLink<'a>],
    finding: &Finding,
    require_observed: bool,
) -> Result<&'a ResourceKey, ViewError> {
    let resource = select_finding_resource(bindings, links, finding)?;
    let source = finding.evidence_source();
    let scope = finding.envelope().context().scope();
    let (scope_is_known, scope_bytes): (bool, &[u8]) = match &scope {
        ResourceScope::Known(known_scope) => (true, known_scope.as_bytes()),
        ResourceScope::Unknown => (false, &[]),
    };
    if !finding_context_matches_resource_account(
        scope_is_known,
        scope_bytes.len(),
        |item_index| scope_bytes.get(item_index).copied(),
        resource.account.as_str(),
    ) {
        return Err(ViewError::FindingWithoutEvidence);
    }
    let linked = links
        .binary_search_by(|link| {
            link.evidence_source
                .cmp(source)
                .then_with(|| link.key.id.as_str().cmp(resource.id.as_str()))
                .then_with(|| link.key.cmp(resource))
        })
        .is_ok();
    let covered = coverage
        .binary_search_by(|item| item.resource.cmp(resource))
        .ok()
        .and_then(|coverage_index| coverage.get(coverage_index))
        .is_some_and(|item| {
            item.evidence_source == source
                && item.eligibility == finding.envelope().context().eligibility()
                && (!require_observed || item.observed)
        });
    if linked && covered {
        Ok(resource)
    } else {
        Err(ViewError::FindingWithoutEvidence)
    }
}

fn select_finding_resource<'a>(
    bindings: &[FindingResourceBinding<'a>],
    links: &[SourceLink<'a>],
    finding: &Finding,
) -> Result<&'a ResourceKey, ViewError> {
    let stable_id = finding.stable_id();
    let index = bindings.partition_point(|binding| binding.finding.stable_id() < stable_id);
    let remaining_bindings: &[FindingResourceBinding<'a>] = match bindings.get(index..) {
        Some(remaining) => remaining,
        None => &[],
    };
    let mut matching = remaining_bindings
        .iter()
        .take_while(|binding| binding.finding.stable_id() == stable_id)
        .filter(|binding| binding.finding == finding);
    let source = finding.evidence_source();
    if let Some(binding) = matching.next() {
        if binding.resource.id.as_str().as_bytes() != finding.subject_key()
            || matching.any(|other| other.resource != binding.resource)
        {
            return Err(ViewError::FindingWithoutEvidence);
        }
        return Ok(binding.resource);
    }
    let next_index = links.partition_point(|link| {
        link.evidence_source
            .cmp(source)
            .then_with(|| link.key.id.as_str().as_bytes().cmp(finding.subject_key()))
            .is_lt()
    });
    let remaining_links: &[SourceLink<'a>] = match links.get(next_index..) {
        Some(remaining) => remaining,
        None => &[],
    };
    let mut matching_links = remaining_links.iter().take_while(|link| {
        link.evidence_source == source && link.key.id.as_str().as_bytes() == finding.subject_key()
    });
    let Some(link) = matching_links.next() else {
        return Err(ViewError::FindingWithoutEvidence);
    };
    if matching_links.next().is_some() {
        return Err(ViewError::FindingWithoutEvidence);
    }
    Ok(link.key)
}

pub(crate) fn finding_context_matches_resource_account(
    scope_is_known: bool,
    scope_len: usize,
    scope_byte: impl Fn(usize) -> Option<u8>,
    resource_account: &str,
) -> bool {
    if !scope_is_known || scope_len < 4 {
        return true;
    }
    for (index, expected) in b"aws/".iter().copied().enumerate() {
        let Some(byte) = scope_byte(index) else {
            return false;
        };
        if byte != expected {
            return true;
        }
    }
    if scope_len != 16 {
        return true;
    }
    for index in 4..scope_len {
        let Some(byte) = scope_byte(index) else {
            return false;
        };
        if !byte.is_ascii_digit() {
            return true;
        }
    }
    (4..16).zip(0..12).all(|(scope_index, account_index)| {
        scope_byte(scope_index) == resource_account.as_bytes().get(account_index).copied()
    })
}

fn finding_coverage_complete(
    coverage: &[ResourceCoverageEvidence<'_>],
    links: &[SourceLink<'_>],
    finding: &Finding,
    resource_key: &ResourceKey,
    require_observed: bool,
) -> bool {
    let source = finding.evidence_source();
    if resource_key.id.as_str().as_bytes() != finding.subject_key() {
        return false;
    }
    let linked = links
        .binary_search_by(|link| {
            link.evidence_source
                .cmp(source)
                .then_with(|| {
                    link.key
                        .id
                        .as_str()
                        .as_bytes()
                        .cmp(resource_key.id.as_str().as_bytes())
                })
                .then_with(|| link.key.cmp(resource_key))
        })
        .is_ok();
    if !linked {
        return false;
    }
    let Ok(coverage_index) = coverage.binary_search_by(|item| item.resource.cmp(resource_key))
    else {
        return false;
    };
    let Some(resource) = coverage.get(coverage_index) else {
        return false;
    };
    resource.evidence_source == source
        && (!require_observed || resource.observed)
        && resource.eligibility == finding.envelope().context().eligibility()
}

#[derive(Clone, Copy, Debug, Default)]
struct ScopeOutcomeCounts {
    complete: u32,
    partial: u32,
    unavailable: u32,
    unknown: u32,
    incomplete: usize,
}

fn count_outcomes(scopes: &[ScopeOutcomeEvidence<'_>]) -> Result<ScopeOutcomeCounts, ViewError> {
    scopes
        .iter()
        .try_fold(ScopeOutcomeCounts::default(), |mut counts, scope| {
            let class = scope_outcome_class(scope.outcome);
            counts.complete = counts
                .complete
                .checked_add(if outcome_is_complete(class) { 1 } else { 0 })
                .ok_or(ViewError::InvalidDenominator)?;
            counts.partial = counts
                .partial
                .checked_add(if outcome_is_partial(class) { 1 } else { 0 })
                .ok_or(ViewError::InvalidDenominator)?;
            counts.unavailable = counts
                .unavailable
                .checked_add(if outcome_is_unavailable(class) { 1 } else { 0 })
                .ok_or(ViewError::InvalidDenominator)?;
            counts.unknown = counts
                .unknown
                .checked_add(if outcome_is_unknown(class) { 1 } else { 0 })
                .ok_or(ViewError::InvalidDenominator)?;
            if !outcome_is_complete(class) {
                counts.incomplete = counts
                    .incomplete
                    .checked_add(1)
                    .ok_or(ViewError::InvalidDenominator)?;
            }
            Ok(counts)
        })
}

fn scope_outcome_class(outcome: ScopeOutcome) -> ScopeOutcomeClass {
    match outcome {
        ScopeOutcome::Complete => ScopeOutcomeClass::Complete,
        ScopeOutcome::Partial => ScopeOutcomeClass::Partial,
        ScopeOutcome::Inaccessible | ScopeOutcome::Unsupported | ScopeOutcome::Failed => {
            ScopeOutcomeClass::Unavailable
        }
        ScopeOutcome::Unobserved => ScopeOutcomeClass::Unknown,
    }
}

fn scope_outcome_index(outcome: ScopeOutcome) -> usize {
    match outcome {
        ScopeOutcome::Complete => 0,
        ScopeOutcome::Partial => 1,
        ScopeOutcome::Inaccessible => 2,
        ScopeOutcome::Unsupported => 3,
        ScopeOutcome::Failed => 4,
        ScopeOutcome::Unobserved => 5,
    }
}

#[derive(Debug)]
pub struct AssessmentView<'a> {
    identity: Arc<()>,
    sections: Vec<SectionView<'a>>,
    history: Vec<SectionView<'a>>,
    rejected_sections: Vec<&'a str>,
    finance_attribution: Option<FinanceAttributionReport<'a>>,
    compute_finance_attribution: Option<FinanceAttributionReport<'a>>,
}

impl PartialEq for AssessmentView<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.sections == other.sections
            && self.history == other.history
            && self.rejected_sections == other.rejected_sections
            && self.finance_attribution == other.finance_attribution
            && self.compute_finance_attribution == other.compute_finance_attribution
    }
}

impl<'a> AssessmentView<'a> {
    pub(crate) fn provenance_identity(&self) -> &Arc<()> {
        &self.identity
    }

    #[must_use]
    pub fn sections(&self) -> &[SectionView<'a>] {
        &self.sections
    }

    #[must_use]
    pub fn finance_attribution(&self) -> Option<&FinanceAttributionReport<'a>> {
        self.finance_attribution.as_ref()
    }

    #[must_use]
    pub fn compute_finance_attribution(&self) -> Option<&FinanceAttributionReport<'a>> {
        self.compute_finance_attribution.as_ref()
    }

    #[must_use]
    pub fn historical_sections(&self) -> &[SectionView<'a>] {
        &self.history
    }

    #[must_use]
    pub fn section(&self, id: &str) -> Option<&SectionView<'a>> {
        self.sections
            .binary_search_by(|section| section.id.cmp(id))
            .ok()
            .and_then(|index| self.sections.get(index))
    }

    pub fn findings(&self) -> impl Iterator<Item = FindingView<'a>> + '_ {
        self.sections
            .iter()
            .flat_map(|section| section.findings.iter().copied())
    }

    pub(crate) fn has_rejected_sections(&self) -> bool {
        !self.rejected_sections.is_empty()
    }

    pub fn is_green(&self) -> bool {
        !self.has_rejected_sections()
            && !self.sections.is_empty()
            && self.sections.iter().all(SectionView::is_green)
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, ScopeExplanation,
        ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder, ViewError,
    };
    use inventory_core::inventory::{
        AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
        ServiceId,
    };

    fn scope(operation: &str) -> ScopeKey {
        ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("ec2").unwrap(),
            OperationId::parse(operation).unwrap(),
            None,
        )
        .unwrap()
    }

    fn resource() -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("us-east-1").unwrap(),
            kind: Kind::parse("AWS::EC2::Instance").unwrap(),
            id: ResourceId::parse("i-0abc1234").unwrap(),
        }
    }

    #[kani::proof]
    fn complete_scope_evidence_roundtrips_through_the_builder() {
        let key = scope("DescribeInstances");
        let source = b"inventory://scope";
        let outcomes = [ScopeOutcomeEvidence::new(
            &key,
            ScopeOutcome::Complete,
            source,
        )];
        let mut builder = ViewBuilder::new();
        assert!(
            builder
                .add_section(SectionInput {
                    id: "inventory",
                    status: SectionStatus::Complete,
                    findings: &[],
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    resource_coverage: &[],
                    expected_scopes: ScopeDenominator::Known { expected: 1 },
                    scope_outcomes: &outcomes,
                    source_links: &[],
                    scope_explanations: &[],
                    observed_at_ms: 7,
                })
                .is_ok()
        );
        let view = builder.finish();
        let section = view.section("inventory").unwrap();
        assert!(section.is_green());
        assert!(view.is_green());
        assert_eq!(section.observed_at_ms(), 7);
        assert_eq!(section.scope_outcomes().len(), 1);
        assert_eq!(section.scope_outcomes()[0].scope(), &key);
        assert_eq!(
            section.scope_outcomes()[0].outcome(),
            ScopeOutcome::Complete
        );
        assert_eq!(section.scope_outcomes()[0].evidence_source(), source);
        kani::cover!(section.is_green());
    }

    #[kani::proof]
    fn complete_resource_and_parent_scope_evidence_roundtrips() {
        let key = resource();
        let parent_scope = ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("ec2").unwrap(),
            OperationId::parse("DescribeInstances").unwrap(),
            Some(key.clone()),
        )
        .unwrap();
        let source = b"inventory://resource";
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            super::super::fact::Eligibility::Eligible,
            true,
            source,
        )];
        let outcomes = [ScopeOutcomeEvidence::new(
            &parent_scope,
            ScopeOutcome::Complete,
            source,
        )];
        let links = [(&key, source.as_slice())];
        let mut builder = ViewBuilder::new();
        assert!(
            builder
                .add_section(SectionInput {
                    id: "inventory",
                    status: SectionStatus::Complete,
                    findings: &[],
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 1,
                        observed: 1,
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    resource_coverage: &coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 1 },
                    scope_outcomes: &outcomes,
                    source_links: &links,
                    scope_explanations: &[],
                    observed_at_ms: 7,
                })
                .is_ok()
        );
        let view = builder.finish();
        let section = view.section("inventory").unwrap();
        assert!(section.is_green());
        assert_eq!(section.observed_at_ms(), 7);
        assert_eq!(section.scope_outcomes()[0].scope(), &parent_scope);
        assert_eq!(section.scope_outcomes()[0].evidence_source(), source);
        assert_eq!(section.resource_coverage()[0].resource(), &key);
        assert_eq!(section.resource_coverage()[0].evidence_source(), source);
        assert_eq!(section.source_links()[0].resource(), &key);
        assert_eq!(section.source_links()[0].evidence_source(), source);
        kani::cover!(section.is_green());
    }

    #[kani::proof]
    fn empty_deployment_preserves_scope_gaps_and_rejects_adjacent_denominators() {
        let first = scope("DescribeInstances");
        let second = scope("ListInstances");
        let source = b"inventory://scope";
        let outcomes = [
            ScopeOutcomeEvidence::new(&first, ScopeOutcome::Unobserved, source),
            ScopeOutcomeEvidence::new(&second, ScopeOutcome::Unobserved, source),
        ];
        let explanations = [
            ScopeExplanation::new(
                ScopeOutcome::Unobserved,
                &first,
                source,
                b"scope has not been queried",
            ),
            ScopeExplanation::new(
                ScopeOutcome::Unobserved,
                &second,
                source,
                b"scope has not been queried",
            ),
        ];
        let selected: u8 = kani::any();
        let expected = match selected {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 3,
        };
        let mut builder = ViewBuilder::new();
        let result = builder.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Known { expected },
            scope_outcomes: &outcomes,
            source_links: &[],
            scope_explanations: &explanations,
            observed_at_ms: 1,
        });
        if expected == 2 {
            assert!(result.is_ok());
            let view = builder.finish();
            let section = view.section("inventory").unwrap();
            assert_eq!(section.unknown_scopes(), 2);
            assert_eq!(section.complete_scopes(), 0);
            assert_eq!(
                section.expected_scopes(),
                ScopeDenominator::Known { expected: 2 }
            );
            assert_eq!(section.scope_outcomes()[0].scope(), &first);
            assert_eq!(section.scope_outcomes()[1].scope(), &second);
            assert_eq!(
                section.scope_explanations()[0].explanation(),
                b"scope has not been queried"
            );
            assert!(!section.coverage_complete());
            assert!(!section.is_green());
            assert!(!view.is_green());
        } else {
            assert_eq!(result, Err(ViewError::InvalidDenominator));
            assert!(builder.finish().sections().is_empty());
        }
        kani::cover!(selected == 0);
        kani::cover!(selected == 1);
        kani::cover!(selected == 2);
        kani::cover!(selected >= 3);
    }

    #[kani::proof]
    fn merged_unknown_finding_scope_cannot_publish_complete() {
        use crate::evidence::fact::{
            AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext,
            EvidenceReference, FindingLog, ObservationInput, ReasonCode, ResourceScope,
        };

        let mut findings = FindingLog::new();
        let observation = |context| ObservationInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: b"i-0abc1234",
            evidence_source: b"inventory://finding",
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            period: 17,
            context,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        };
        let first = EvidenceContext::known(Eligibility::Eligible, b"scope-one").unwrap();
        let second = EvidenceContext::known(Eligibility::Eligible, b"scope-two").unwrap();
        assert_eq!(
            findings.record_observation(observation(first)),
            Ok(DedupOutcome::Added)
        );
        assert!(matches!(
            findings.record_observation(observation(second)),
            Ok(DedupOutcome::Replaced { .. })
        ));
        assert!(matches!(
            findings.entries()[0].envelope().context().scope(),
            ResourceScope::Unknown
        ));

        let key = resource();
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            b"inventory://finding",
        )];
        let scopes = [ScopeOutcomeEvidence::new(
            &scope("DescribeInstances"),
            ScopeOutcome::Complete,
            b"inventory://scope",
        )];
        let projected = [findings.entries().first().unwrap()];
        let mut builder = ViewBuilder::new();
        assert_eq!(
            builder.add_section(SectionInput {
                id: "cost",
                status: SectionStatus::Complete,
                findings: &projected,
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 1 },
                scope_outcomes: &scopes,
                source_links: &[(&key, b"inventory://finding")],
                scope_explanations: &[],
                observed_at_ms: 1,
            }),
            Err(ViewError::InvalidStatus)
        );
        assert!(builder.finish().sections().is_empty());
    }

    #[kani::proof]
    fn finding_ranks_are_one_based_presentation_positions() {
        use crate::evidence::fact::{
            AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext,
            EvidenceReference, FindingLog, ObservationInput, ReasonCode,
        };

        let context = EvidenceContext::known(Eligibility::Eligible, b"ec2").unwrap();
        let mut log = FindingLog::new();
        let first = ObservationInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: b"i-0abc1234",
            evidence_source: b"inventory://finding",
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            period: 17,
            context,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        };
        let second = ObservationInput {
            subject_key: b"i-0abc1235",
            evidence_reference: EvidenceReference::from_bytes([18; 32]),
            ..first
        };
        assert_eq!(log.record_observation(first), Ok(DedupOutcome::Added));
        assert_eq!(log.record_observation(second), Ok(DedupOutcome::Added));

        let first_key = resource();
        let second_key = ResourceKey {
            id: ResourceId::parse("i-0abc1235").unwrap(),
            ..first_key.clone()
        };
        let source = b"inventory://finding";
        let coverage = [
            ResourceCoverageEvidence::new(&first_key, Eligibility::Eligible, true, source),
            ResourceCoverageEvidence::new(&second_key, Eligibility::Eligible, true, source),
        ];
        let links = [
            (&first_key, source.as_slice()),
            (&second_key, source.as_slice()),
        ];
        let projected = [
            log.entries().first().unwrap(),
            log.entries().get(1).unwrap(),
        ];
        let mut builder = ViewBuilder::new();
        assert!(
            builder
                .add_section(SectionInput {
                    id: "cost",
                    status: SectionStatus::Complete,
                    findings: &projected,
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 2,
                        observed: 2,
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    resource_coverage: &coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 0 },
                    scope_outcomes: &[],
                    source_links: &links,
                    scope_explanations: &[],
                    observed_at_ms: 1,
                })
                .is_ok()
        );
        let view = builder.finish();
        let findings = view.section("cost").unwrap().findings();
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].rank(), 1);
        assert_eq!(findings[1].rank(), 2);
        assert_eq!(findings[0].finding().subject_key(), b"i-0abc1234");
        assert_eq!(findings[1].finding().subject_key(), b"i-0abc1235");
        kani::cover!(findings.len() == 2 && findings[0].rank() == 1 && findings[1].rank() == 2);
    }
    #[kani::proof]
    fn default_resource_denominator_roundtrips_separately_from_eligible_resources() {
        let key = resource();
        let source = b"inventory://default-resource";
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            super::super::fact::Eligibility::DefaultResource,
            true,
            source,
        )];
        let links = [(&key, source.as_slice())];
        let mut builder = ViewBuilder::new();
        assert!(
            builder
                .add_section(SectionInput {
                    id: "inventory",
                    status: SectionStatus::Complete,
                    findings: &[],
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 1,
                        observed: 1,
                    },
                    resource_coverage: &coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 0 },
                    scope_outcomes: &[],
                    source_links: &links,
                    scope_explanations: &[],
                    observed_at_ms: 9,
                })
                .is_ok()
        );
        let view = builder.finish();
        let section = view.section("inventory").unwrap();
        assert!(section.is_green());
        assert_eq!(section.eligible_resources().counts(), (Some(0), Some(0)));
        assert_eq!(section.default_resources().counts(), (Some(1), Some(1)));
        assert_eq!(section.resource_coverage()[0].resource(), &key);
        assert_eq!(
            section.resource_coverage()[0].eligibility(),
            super::super::fact::Eligibility::DefaultResource
        );
        assert_eq!(section.source_links()[0].resource(), &key);
        assert_eq!(section.source_links()[0].evidence_source(), source);
        kani::cover!(section.is_green());
    }

    #[kani::proof]
    fn rejected_complete_refresh_revokes_current_publication() {
        let key = scope("DescribeInstances");
        let complete = [ScopeOutcomeEvidence::new(
            &key,
            ScopeOutcome::Complete,
            b"inventory://scope",
        )];
        let mut builder = ViewBuilder::new();
        assert!(
            builder
                .add_section(SectionInput {
                    id: "inventory",
                    status: SectionStatus::Complete,
                    findings: &[],
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    },
                    resource_coverage: &[],
                    expected_scopes: ScopeDenominator::Known { expected: 1 },
                    scope_outcomes: &complete,
                    source_links: &[],
                    scope_explanations: &[],
                    observed_at_ms: 1,
                })
                .is_ok()
        );
        assert!(
            builder
                .section("inventory")
                .is_some_and(|section| section.is_green())
        );

        let unresolved = [ScopeOutcomeEvidence::new(
            &key,
            ScopeOutcome::Unobserved,
            b"inventory://scope",
        )];
        let explanations = [ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &key,
            b"inventory://scope",
            b"scope has not been queried",
        )];
        assert_eq!(
            builder.replace_section(SectionInput {
                id: "inventory",
                status: SectionStatus::Complete,
                findings: &[],
                eligible_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &[],
                expected_scopes: ScopeDenominator::Known { expected: 1 },
                scope_outcomes: &unresolved,
                source_links: &[],
                scope_explanations: &explanations,
                observed_at_ms: 2,
            }),
            Err(ViewError::InvalidStatus)
        );
        assert!(builder.section("inventory").is_none());
        let view = builder.finish();
        assert!(view.section("inventory").is_none());
        assert!(!view.is_green());
        assert_eq!(view.historical_sections().len(), 1);
        assert!(view.historical_sections()[0].is_green());
        kani::cover!(view.section("inventory").is_none() && !view.is_green());
    }

    #[kani::proof]
    fn unavailable_section_is_never_green() {
        let key = scope("DescribeInstances");
        let unavailable = [ScopeOutcomeEvidence::new(
            &key,
            ScopeOutcome::Inaccessible,
            b"inventory://scope",
        )];
        let explanations = [ScopeExplanation::new(
            ScopeOutcome::Inaccessible,
            &key,
            b"inventory://scope",
            b"access denied",
        )];
        let mut builder = ViewBuilder::new();
        assert!(
            builder
                .add_section(SectionInput {
                    id: "inventory",
                    status: SectionStatus::Unavailable,
                    findings: &[],
                    eligible_resources: ResourceDenominator::Unknown,
                    default_resources: ResourceDenominator::Unknown,
                    resource_coverage: &[],
                    expected_scopes: ScopeDenominator::Unknown,
                    scope_outcomes: &unavailable,
                    source_links: &[],
                    scope_explanations: &explanations,
                    observed_at_ms: 3,
                })
                .is_ok()
        );
        let view = builder.finish();
        let section = view.section("inventory").unwrap();
        assert_eq!(section.status(), SectionStatus::Unavailable);
        assert_eq!(section.unavailable_scopes(), 1);
        assert!(!section.is_green());
        assert!(!view.is_green());
        kani::cover!(section.status() == SectionStatus::Unavailable && !view.is_green());
    }
}

fn amount_micros(envelope: &SnapshotEnvelope) -> u64 {
    match envelope.amount_basis() {
        super::fact::AmountBasis::Absent | super::fact::AmountBasis::KnownZero => 0,
        super::fact::AmountBasis::Gross { usd_micros }
        | super::fact::AmountBasis::Incremental { usd_micros }
        | super::fact::AmountBasis::Uncertain { usd_micros } => usd_micros,
    }
}

fn compare_findings(left: &FindingView<'_>, right: &FindingView<'_>) -> Ordering {
    left.rank
        .cmp(&right.rank)
        .then_with(|| left.finding.rule_id().cmp(right.finding.rule_id()))
        .then_with(|| {
            left.finding
                .rule_version()
                .cmp(right.finding.rule_version())
        })
        .then_with(|| left.finding.subject_key().cmp(right.finding.subject_key()))
        .then_with(|| left.finding.stable_id().cmp(&right.finding.stable_id()))
        .then_with(|| {
            left.finding
                .evidence_source()
                .cmp(right.finding.evidence_source())
        })
        .then_with(|| left.finding.period().cmp(&right.finding.period()))
        .then_with(|| compare_envelopes(left.finding.envelope(), right.finding.envelope()))
        .then_with(|| compare_provenance(left.finding, right.finding))
}

fn reason_order(reason: ReasonCode) -> u8 {
    match reason {
        ReasonCode::FieldAbsent => 0,
        ReasonCode::PartialCoverage => 1,
        ReasonCode::StaleWindow => 2,
        ReasonCode::SourceUnreadable => 3,
        ReasonCode::RuleVersionMismatch => 4,
        ReasonCode::SuppressionExpired => 5,
        ReasonCode::None => 6,
    }
}

fn compare_envelopes(left: &SnapshotEnvelope, right: &SnapshotEnvelope) -> Ordering {
    left.coverage_rank()
        .cmp(&right.coverage_rank())
        .then_with(|| reason_order(left.reason_code()).cmp(&reason_order(right.reason_code())))
        .then_with(|| left.observed_at_ms().cmp(&right.observed_at_ms()))
        .then_with(|| left.confidence_permille().cmp(&right.confidence_permille()))
        .then_with(|| left.amount_basis_code().cmp(&right.amount_basis_code()))
        .then_with(|| amount_micros(left).cmp(&amount_micros(right)))
        .then_with(|| compare_context(left, right))
}

fn compare_context(left: &SnapshotEnvelope, right: &SnapshotEnvelope) -> Ordering {
    let left_context = left.context();
    let right_context = right.context();
    eligibility_rank(left_context.eligibility())
        .cmp(&eligibility_rank(right_context.eligibility()))
        .then_with(|| match (left_context.scope(), right_context.scope()) {
            (ResourceScope::Known(left_scope), ResourceScope::Known(right_scope)) => {
                left_scope.as_bytes().cmp(right_scope.as_bytes())
            }
            (ResourceScope::Known(_), ResourceScope::Unknown) => Ordering::Less,
            (ResourceScope::Unknown, ResourceScope::Known(_)) => Ordering::Greater,
            (ResourceScope::Unknown, ResourceScope::Unknown) => Ordering::Equal,
        })
}

fn eligibility_rank(eligibility: Eligibility) -> u8 {
    match eligibility {
        Eligibility::Eligible => 0,
        Eligibility::DefaultResource => 1,
        Eligibility::Unknown => 2,
    }
}

fn compare_provenance(left: &Finding, right: &Finding) -> Ordering {
    for (a, b) in left.provenance().iter().zip(right.provenance()) {
        let order = a
            .source()
            .cmp(b.source())
            .then_with(|| {
                a.evidence_reference()
                    .as_bytes()
                    .cmp(b.evidence_reference().as_bytes())
            })
            .then_with(|| compare_envelopes(a.observation(), b.observation()));
        if order != Ordering::Equal {
            return order;
        }
    }
    left.provenance().len().cmp(&right.provenance().len())
}
