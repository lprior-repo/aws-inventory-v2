use std::fmt::{self, Write};

use crate::evidence::fact::{MAX_PROVENANCE_SOURCES, ObservationKey, StableId};
use crate::evidence::view::{AssessmentView, FindingView, SectionStatus};

pub mod decision;
pub use crate::evidence::fact::EvidenceReference;

pub const MAX_REPORT_RENDER_BYTES: usize = 1024 * 1024 * 16;
pub const MAX_REPORT_FINDINGS: usize =
    crate::evidence::view::MAX_SECTIONS * crate::evidence::view::MAX_FINDINGS;
pub const MAX_REPORT_EVIDENCE_LINKS: usize = MAX_REPORT_FINDINGS * MAX_PROVENANCE_SOURCES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceRenderScope {
    Private,
    Withheld,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceCoverageScope {
    CurrentSectionsOnly,
}

pub use decision::EvidenceAvailability;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceAnchor(pub(crate) EvidenceReference);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceLabel(pub(crate) EvidenceReference);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceLink {
    anchor: EvidenceAnchor,
    label: EvidenceLabel,
}

impl EvidenceAnchor {
    pub const fn reference(self) -> EvidenceReference {
        self.0
    }
}

impl EvidenceLabel {
    pub const fn reference(self) -> EvidenceReference {
        self.0
    }
}

impl EvidenceLink {
    pub const fn anchor(self) -> EvidenceAnchor {
        self.anchor
    }

    pub const fn label(self) -> EvidenceLabel {
        self.label
    }
}

use decision::{
    evidence_availability, evidence_availability_has_evidence, evidence_link_components_if_present,
    within_limit,
};

#[cfg(inventory_verus)]
mod proofs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceResolution {
    Unresolved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceReferenceRecord {
    anchor: EvidenceAnchor,
    reference: EvidenceReference,
    resolution: EvidenceResolution,
}

fn evidence_reference_slot(report: &EvidenceReport, reference: EvidenceReference) -> Option<usize> {
    report
        .anchors
        .binary_search_by(|anchor| anchor.0.as_bytes().cmp(reference.as_bytes()))
        .ok()
}

fn evidence_link_for_reference(reference: Option<EvidenceReference>) -> Option<EvidenceLink> {
    let bytes = reference.map(|reference| *reference.as_bytes());
    let (Some(anchor), Some(label)) = evidence_link_components_if_present(bytes) else {
        return None;
    };
    Some(EvidenceLink {
        anchor: EvidenceAnchor(EvidenceReference::from_bytes(anchor)),
        label: EvidenceLabel(EvidenceReference::from_bytes(label)),
    })
}

fn write_evidence_anchor(
    writer: &mut impl fmt::Write,
    reference: EvidenceReference,
    report: &EvidenceReport,
) -> fmt::Result {
    let slot = evidence_reference_slot(report, reference).ok_or(fmt::Error)?;
    write!(writer, "evidence-{slot}")
}

fn write_evidence_label(
    writer: &mut impl fmt::Write,
    reference: EvidenceReference,
    report: &EvidenceReport,
) -> fmt::Result {
    let slot = evidence_reference_slot(report, reference).ok_or(fmt::Error)?;
    write!(writer, "External evidence reference (unresolved) {slot}")
}

fn write_evidence_link(
    writer: &mut impl fmt::Write,
    link: EvidenceLink,
    report: &EvidenceReport,
) -> fmt::Result {
    writer.write_str("[")?;
    write_evidence_label(writer, link.label().reference(), report)?;
    writer.write_str("](#")?;
    write_evidence_anchor(writer, link.anchor().reference(), report)?;
    writer.write_str(")")
}

impl EvidenceLink {
    pub const fn resolution(self) -> EvidenceResolution {
        EvidenceResolution::Unresolved
    }
}

impl EvidenceReferenceRecord {
    pub const fn anchor(self) -> EvidenceAnchor {
        self.anchor
    }

    pub const fn reference(self) -> EvidenceReference {
        self.reference
    }

    pub const fn resolution(self) -> EvidenceResolution {
        self.resolution
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingEvidence {
    finding_id: Option<StableId>,
    observation_key: Option<ObservationKey>,
    links: Vec<EvidenceLink>,
    availability: EvidenceAvailability,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl FindingEvidence {
    pub const fn finding_id(&self) -> Option<StableId> {
        self.finding_id
    }

    pub const fn observation_key(&self) -> Option<ObservationKey> {
        self.observation_key
    }

    #[cfg_attr(flux, flux::sig(fn(&self) -> EvidenceAvailability{availability:
        availability == self.availability
    }))]
    #[cfg_attr(inventory_verus, verus_spec(availability => ensures
        availability == self.availability,
    ))]
    pub fn availability(&self) -> EvidenceAvailability {
        self.availability
    }

    pub fn links(&self) -> &[EvidenceLink] {
        &self.links
    }

    #[cfg_attr(inventory_verus, verus_spec(has_evidence => ensures
        has_evidence == (self.availability != EvidenceAvailability::Missing),
    ))]
    #[cfg_attr(flux, flux::sig(fn(&self) -> bool[
        evidence_availability_has_evidence(self.availability)
    ]))]
    pub fn has_evidence(&self) -> bool {
        evidence_availability_has_evidence(self.availability)
    }

    pub const fn is_linked(&self) -> bool {
        matches!(self.availability, EvidenceAvailability::Linked)
    }

    pub const fn is_withheld(&self) -> bool {
        matches!(self.availability, EvidenceAvailability::Withheld)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct EvidenceReport {
    findings: Vec<FindingEvidence>,
    anchors: Vec<EvidenceAnchor>,
    coverage: EvidenceCoverage,
}

#[derive(Debug, PartialEq, Eq)]
pub struct EvidenceCoverage {
    complete: bool,
    partial: bool,
    unknown: bool,
    unavailable: bool,
    sections: Vec<EvidenceSectionCoverage>,
    historical_sections_omitted: usize,
    scope: EvidenceCoverageScope,
    render_scope: EvidenceRenderScope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceSectionCoverage {
    status: SectionStatus,
    complete: bool,
    findings: usize,
    eligible_known: bool,
    defaults_known: bool,
    scopes_known: bool,
    unknown_resources: u32,
    partial_scopes: u32,
    unavailable_scopes: u32,
    unknown_scopes: u32,
}

impl EvidenceSectionCoverage {
    pub const fn status(self) -> SectionStatus {
        self.status
    }

    pub const fn is_complete(self) -> bool {
        self.complete
    }

    pub const fn finding_count(self) -> usize {
        self.findings
    }

    pub const fn eligible_known(self) -> bool {
        self.eligible_known
    }

    pub const fn defaults_known(self) -> bool {
        self.defaults_known
    }

    pub const fn scopes_known(self) -> bool {
        self.scopes_known
    }

    pub const fn unknown_resources(self) -> u32 {
        self.unknown_resources
    }

    pub const fn partial_scopes(self) -> u32 {
        self.partial_scopes
    }

    pub const fn unavailable_scopes(self) -> u32 {
        self.unavailable_scopes
    }

    pub const fn unknown_scopes(self) -> u32 {
        self.unknown_scopes
    }
}

impl EvidenceCoverage {
    fn from_view(
        view: &AssessmentView<'_>,
        render_scope: EvidenceRenderScope,
    ) -> Result<Self, EvidenceReportError> {
        let mut coverage = Self {
            complete: false,
            partial: false,
            unknown: view.sections().is_empty() || !view.historical_sections().is_empty(),
            unavailable: false,
            sections: Vec::new(),
            historical_sections_omitted: view.historical_sections().len(),
            scope: EvidenceCoverageScope::CurrentSectionsOnly,
            render_scope,
        };
        coverage
            .sections
            .try_reserve_exact(view.sections().len())
            .map_err(|_| EvidenceReportError::Allocation)?;
        for section in view.sections() {
            let status = section.status();
            coverage.complete |= status == SectionStatus::Complete && section.coverage_complete();
            coverage.partial |= status == SectionStatus::Partial;
            coverage.unknown |= status == SectionStatus::Unknown;
            coverage.unavailable |= status == SectionStatus::Unavailable;
            if status == SectionStatus::Complete && !section.coverage_complete() {
                coverage.unknown = true;
            }
            coverage.sections.push(EvidenceSectionCoverage {
                status,
                complete: section.coverage_complete(),
                findings: section.findings().len(),
                eligible_known: matches!(
                    section.eligible_resources(),
                    crate::evidence::view::ResourceDenominator::Known { .. }
                ),
                defaults_known: matches!(
                    section.default_resources(),
                    crate::evidence::view::ResourceDenominator::Known { .. }
                ),
                scopes_known: matches!(
                    section.expected_scopes(),
                    crate::evidence::view::ScopeDenominator::Known { .. }
                ),
                unknown_resources: section.unknown_resources(),
                partial_scopes: section.partial_scopes(),
                unavailable_scopes: section.unavailable_scopes(),
                unknown_scopes: section.unknown_scopes(),
            });
        }
        Ok(coverage)
    }

    const fn unknown(render_scope: EvidenceRenderScope) -> Self {
        Self {
            complete: false,
            partial: false,
            unknown: true,
            unavailable: false,
            sections: Vec::new(),
            historical_sections_omitted: 0,
            scope: EvidenceCoverageScope::CurrentSectionsOnly,
            render_scope,
        }
    }

    pub const fn includes_complete(&self) -> bool {
        self.complete
    }

    pub const fn includes_partial(&self) -> bool {
        self.partial
    }

    pub const fn includes_unknown(&self) -> bool {
        self.unknown
    }

    pub const fn includes_unavailable(&self) -> bool {
        self.unavailable
    }

    pub const fn is_complete(&self) -> bool {
        self.complete
            && !self.partial
            && !self.unknown
            && !self.unavailable
            && self.historical_sections_omitted == 0
    }

    pub fn sections(&self) -> &[EvidenceSectionCoverage] {
        &self.sections
    }

    pub const fn historical_sections_omitted(&self) -> usize {
        self.historical_sections_omitted
    }

    pub const fn render_scope(&self) -> EvidenceRenderScope {
        self.render_scope
    }

    pub const fn scope(&self) -> EvidenceCoverageScope {
        self.scope
    }
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceReportError {
    #[cfg_attr(
        not(inventory_verus),
        error("report has more findings than the supported bound")
    )]
    TooManyFindings,
    #[cfg_attr(
        not(inventory_verus),
        error("report has more evidence links than the supported bound")
    )]
    TooManyEvidenceLinks,
    #[cfg_attr(not(inventory_verus), error("report evidence allocation failed"))]
    Allocation,
    #[cfg_attr(
        not(inventory_verus),
        error("rendered evidence report exceeds its byte bound")
    )]
    OutputLimit,
}

pub fn render_evidence_report(
    view: &AssessmentView<'_>,
    render_scope: EvidenceRenderScope,
) -> Result<String, EvidenceReportError> {
    EvidenceReport::render_with_scope(view, render_scope)
}

pub fn render_evidence_references(
    findings: &[(StableId, Option<EvidenceReference>)],
    render_scope: EvidenceRenderScope,
) -> Result<String, EvidenceReportError> {
    EvidenceReport::render_references_with_scope(findings, render_scope)
}

impl EvidenceReport {
    pub fn from_view_with_scope(
        view: &AssessmentView<'_>,
        render_scope: EvidenceRenderScope,
    ) -> Result<Self, EvidenceReportError> {
        let finding_count = view.findings().count();
        if !within_limit(finding_count, MAX_REPORT_FINDINGS) {
            return Err(EvidenceReportError::TooManyFindings);
        }
        let link_count = if render_scope == EvidenceRenderScope::Private {
            view.findings().try_fold(0usize, |count, finding| {
                count.checked_add(finding.finding().provenance().len())
            })
        } else {
            Some(0)
        };
        let Some(link_count) = link_count else {
            return Err(EvidenceReportError::TooManyEvidenceLinks);
        };
        if !within_limit(link_count, MAX_REPORT_EVIDENCE_LINKS) {
            return Err(EvidenceReportError::TooManyEvidenceLinks);
        }

        let mut findings = Vec::new();
        findings
            .try_reserve_exact(finding_count)
            .map_err(|_| EvidenceReportError::Allocation)?;
        let mut anchors = Vec::new();
        anchors
            .try_reserve_exact(link_count)
            .map_err(|_| EvidenceReportError::Allocation)?;
        for finding in view.findings() {
            append_finding(finding, render_scope, &mut findings, &mut anchors)?;
        }
        let coverage = EvidenceCoverage::from_view(view, render_scope)?;
        Self::finish(findings, anchors, coverage)
    }

    pub fn from_references_with_scope(
        findings: &[(StableId, Option<EvidenceReference>)],
        render_scope: EvidenceRenderScope,
    ) -> Result<EvidenceReport, EvidenceReportError> {
        if !within_limit(findings.len(), MAX_REPORT_FINDINGS) {
            return Err(EvidenceReportError::TooManyFindings);
        }
        let link_count = if render_scope == EvidenceRenderScope::Private {
            findings
                .iter()
                .filter(|(_, reference)| reference.is_some())
                .count()
        } else {
            0
        };
        if !within_limit(link_count, MAX_REPORT_EVIDENCE_LINKS) {
            return Err(EvidenceReportError::TooManyEvidenceLinks);
        }
        let mut projected_findings = Vec::new();
        projected_findings
            .try_reserve_exact(findings.len())
            .map_err(|_| EvidenceReportError::Allocation)?;
        let mut anchors = Vec::new();
        anchors
            .try_reserve_exact(link_count)
            .map_err(|_| EvidenceReportError::Allocation)?;

        for (finding_id, reference) in findings.iter().copied() {
            let mut links = Vec::new();
            if render_scope == EvidenceRenderScope::Private
                && let Some(link) = evidence_link_for_reference(reference)
            {
                links
                    .try_reserve_exact(1)
                    .map_err(|_| EvidenceReportError::Allocation)?;
                links.push(link);
                anchors.push(link.anchor());
            }
            let availability = match render_scope {
                EvidenceRenderScope::Withheld if reference.is_some() => {
                    EvidenceAvailability::Withheld
                }
                EvidenceRenderScope::Withheld => EvidenceAvailability::Missing,
                EvidenceRenderScope::Private => evidence_availability(reference.is_some()),
            };
            projected_findings.push(FindingEvidence {
                finding_id: if render_scope == EvidenceRenderScope::Private {
                    Some(finding_id)
                } else {
                    None
                },
                observation_key: None,
                links,
                availability,
            });
        }
        Self::finish(
            projected_findings,
            anchors,
            EvidenceCoverage::unknown(render_scope),
        )
    }

    fn finish(
        findings: Vec<FindingEvidence>,
        mut anchors: Vec<EvidenceAnchor>,
        coverage: EvidenceCoverage,
    ) -> Result<Self, EvidenceReportError> {
        anchors.sort_unstable_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
        anchors.dedup_by(|left, right| left.0 == right.0);
        Ok(Self {
            findings,
            anchors,
            coverage,
        })
    }

    pub fn render_with_scope(
        view: &AssessmentView<'_>,
        render_scope: EvidenceRenderScope,
    ) -> Result<String, EvidenceReportError> {
        render_report(&Self::from_view_with_scope(view, render_scope)?)
    }

    pub fn coverage(&self) -> &EvidenceCoverage {
        &self.coverage
    }

    pub fn findings(&self) -> &[FindingEvidence] {
        &self.findings
    }

    pub fn find_finding(
        &self,
        finding_id: StableId,
    ) -> Result<Option<&FindingEvidence>, FindingLookupError> {
        self.unique_finding(|finding| finding.finding_id() == Some(finding_id))
    }

    pub fn find_finding_at(
        &self,
        observation_key: ObservationKey,
    ) -> Result<Option<&FindingEvidence>, FindingLookupError> {
        self.unique_finding(|finding| finding.observation_key() == Some(observation_key))
    }

    fn unique_finding(
        &self,
        mut matches: impl FnMut(&FindingEvidence) -> bool,
    ) -> Result<Option<&FindingEvidence>, FindingLookupError> {
        let mut findings = self.findings.iter().filter(|finding| matches(finding));
        let found = findings.next();
        if findings.next().is_some() {
            return Err(FindingLookupError::Ambiguous);
        }
        Ok(found)
    }

    pub fn find_anchor(&self, reference: EvidenceReference) -> Option<EvidenceAnchor> {
        self.anchors
            .binary_search_by(|anchor| anchor.0.as_bytes().cmp(reference.as_bytes()))
            .ok()
            .and_then(|index| self.anchors.get(index).copied())
    }

    pub fn anchors(&self) -> &[EvidenceAnchor] {
        &self.anchors
    }

    pub fn references(&self) -> impl Iterator<Item = EvidenceReferenceRecord> + '_ {
        self.anchors
            .iter()
            .copied()
            .map(|anchor| EvidenceReferenceRecord {
                anchor,
                reference: anchor.reference(),
                resolution: EvidenceResolution::Unresolved,
            })
    }
}

impl EvidenceReport {
    pub fn render_references_with_scope(
        findings: &[(StableId, Option<EvidenceReference>)],
        render_scope: EvidenceRenderScope,
    ) -> Result<String, EvidenceReportError> {
        let report = Self::from_references_with_scope(findings, render_scope)?;
        render_report(&report)
    }
}

fn render_report(report: &EvidenceReport) -> Result<String, EvidenceReportError> {
    let mut writer = BoundedReportWriter {
        output: String::new(),
        error: None,
    };
    if write_report(&mut writer, report).is_err() {
        return Err(match writer.error {
            Some(error) => error,
            None => EvidenceReportError::Allocation,
        });
    }
    Ok(writer.output)
}

struct BoundedReportWriter {
    output: String,
    error: Option<EvidenceReportError>,
}

impl Write for BoundedReportWriter {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let Some(next_len) = self.output.len().checked_add(text.len()) else {
            self.error = Some(EvidenceReportError::OutputLimit);
            return Err(fmt::Error);
        };
        if next_len > MAX_REPORT_RENDER_BYTES {
            self.error = Some(EvidenceReportError::OutputLimit);
            return Err(fmt::Error);
        }
        if self.output.try_reserve(text.len()).is_err() {
            self.error = Some(EvidenceReportError::Allocation);
            return Err(fmt::Error);
        }
        self.output.push_str(text);
        Ok(())
    }
}

fn write_report(writer: &mut impl fmt::Write, report: &EvidenceReport) -> fmt::Result {
    write_coverage(writer, &report.coverage)?;
    for finding in &report.findings {
        write_finding(writer, finding, report.coverage.render_scope(), report)?;
    }
    if report.findings.is_empty() {
        writer.write_str("findings=none\n")?;
    }
    if report.coverage.render_scope() == EvidenceRenderScope::Private {
        write_references(writer, report)?;
    }
    Ok(())
}

fn write_coverage(writer: &mut impl fmt::Write, coverage: &EvidenceCoverage) -> fmt::Result {
    writer.write_str("coverage-scope=current-sections-only\n")?;
    writer.write_str("render-scope=")?;
    match coverage.render_scope() {
        EvidenceRenderScope::Private => writer.write_str("private")?,
        EvidenceRenderScope::Withheld => writer.write_str("withheld")?,
    }
    writer.write_str("\n")?;
    writeln!(
        writer,
        "historical-sections-omitted={}",
        coverage.historical_sections_omitted()
    )?;
    for (present, status) in [
        (coverage.is_complete(), "complete"),
        (coverage.partial, "partial"),
        (coverage.unknown, "unknown"),
        (coverage.unavailable, "unavailable"),
    ] {
        if present {
            writer.write_str("coverage=")?;
            writer.write_str(status)?;
            writer.write_str("\n")?;
        }
    }
    for section in coverage.sections() {
        writer.write_str("section status=")?;
        match section.status() {
            SectionStatus::Complete => writer.write_str("complete")?,
            SectionStatus::Partial => writer.write_str("partial")?,
            SectionStatus::Unknown => writer.write_str("unknown")?,
            SectionStatus::Unavailable => writer.write_str("unavailable")?,
        }
        writeln!(
            writer,
            " findings={} eligible-known={} defaults-known={} scopes-known={} coverage-complete={} unknown-resources={} partial-scopes={} unavailable-scopes={} unknown-scopes={}",
            section.finding_count(),
            section.eligible_known(),
            section.defaults_known(),
            section.scopes_known(),
            section.is_complete(),
            section.unknown_resources(),
            section.partial_scopes(),
            section.unavailable_scopes(),
            section.unknown_scopes(),
        )?;
    }
    Ok(())
}

fn write_finding(
    writer: &mut impl fmt::Write,
    finding: &FindingEvidence,
    render_scope: EvidenceRenderScope,
    report: &EvidenceReport,
) -> fmt::Result {
    if render_scope == EvidenceRenderScope::Withheld {
        writer.write_str("finding=unidentified resource=unresolved")?;
        return match finding.availability() {
            EvidenceAvailability::Missing => writer.write_str(" evidence=lacking-evidence\n"),
            EvidenceAvailability::Linked | EvidenceAvailability::Withheld => {
                writer.write_str(" evidence=withheld\n")
            }
        };
    }
    writer.write_str("finding=")?;
    if finding.finding_id().is_some() {
        writer.write_str("redacted")?;
    } else {
        writer.write_str("unidentified")?;
    }
    writer.write_str(" resource=unresolved")?;
    if finding.links().is_empty() {
        writer.write_str(" evidence=lacking-evidence\n")?;
        return Ok(());
    }
    writer.write_str(" evidence=unresolved ")?;
    for (index, link) in finding.links().iter().enumerate() {
        if index > 0 {
            writer.write_str(" ")?;
        }
        write_evidence_link(writer, *link, report)?;
    }
    writer.write_str("\n")
}

fn write_references(writer: &mut impl fmt::Write, report: &EvidenceReport) -> fmt::Result {
    for record in report.references() {
        let reference = record.reference();
        writer.write_str("<a id=\"")?;
        write_evidence_anchor(writer, reference, report)?;
        writer.write_str("\"></a> ")?;
        write_evidence_label(writer, reference, report)?;
        writer.write_str(" (unresolved)\n")?;
    }
    Ok(())
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingLookupError {
    #[cfg_attr(
        not(inventory_verus),
        error("finding identity matches multiple report entries")
    )]
    Ambiguous,
}

fn append_finding(
    finding: FindingView<'_>,
    render_scope: EvidenceRenderScope,
    findings: &mut Vec<FindingEvidence>,
    anchors: &mut Vec<EvidenceAnchor>,
) -> Result<(), EvidenceReportError> {
    let provenance = finding.finding().provenance();
    let mut links = Vec::new();
    if render_scope == EvidenceRenderScope::Private {
        links
            .try_reserve_exact(provenance.len())
            .map_err(|_| EvidenceReportError::Allocation)?;
    }
    for item in provenance {
        if render_scope == EvidenceRenderScope::Private
            && let Some(link) = evidence_link_for_reference(Some(item.evidence_reference()))
        {
            links.push(link);
            anchors.push(link.anchor());
        }
    }
    let availability = match render_scope {
        EvidenceRenderScope::Withheld if !provenance.is_empty() => EvidenceAvailability::Withheld,
        EvidenceRenderScope::Withheld => EvidenceAvailability::Missing,
        EvidenceRenderScope::Private => decision::evidence_availability(!provenance.is_empty()),
    };
    let (finding_id, observation_key) = match render_scope {
        EvidenceRenderScope::Private => (
            Some(finding.stable_id()),
            Some(finding.finding().observation_key()),
        ),
        EvidenceRenderScope::Withheld => (None, None),
    };
    findings.push(FindingEvidence {
        finding_id,
        observation_key,
        links,
        availability,
    });
    Ok(())
}
