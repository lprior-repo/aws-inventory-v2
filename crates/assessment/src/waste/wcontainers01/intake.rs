use inventory_core::inventory::{AccountId, InventoryError, Kind, Region, ResourceId, ResourceKey};

use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ObservationInput, ReasonCode, ResourceScope,
};
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{BillingPeriod, SavingsRecommendationInput};

use super::{Classification, ContainersEvidence, SubjectKind, classify};

fn finding_scope_matches(finding: &Finding, resource: &ResourceKey) -> bool {
    match finding.envelope().context().scope() {
        ResourceScope::Known(scope) => scope.as_bytes() == resource.digest().as_bytes(),
        ResourceScope::Unknown => false,
    }
}

pub const IDLE_NODE_GROUP_RULE_ID: &[u8] = b"wcontainers01.idle_eks_node_group";
pub const LOW_REQUESTED_CPU_RULE_ID: &[u8] = b"wcontainers01.low_requested_cpu";
pub const RULE_VERSION: &[u8] = b"1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerCheck {
    IdleEksNodeGroup,
    LowRequestedCpu,
}

impl ContainerCheck {
    #[must_use]
    pub const fn rule_id(self) -> &'static [u8] {
        match self {
            ContainerCheck::IdleEksNodeGroup => IDLE_NODE_GROUP_RULE_ID,
            ContainerCheck::LowRequestedCpu => LOW_REQUESTED_CPU_RULE_ID,
        }
    }

    #[must_use]
    pub const fn subject_kind(self) -> SubjectKind {
        match self {
            ContainerCheck::IdleEksNodeGroup => SubjectKind::EksNodeGroup,
            ContainerCheck::LowRequestedCpu => SubjectKind::KubernetesPod,
        }
    }

    #[must_use]
    pub const fn check_id(self) -> super::CheckId {
        match self {
            ContainerCheck::IdleEksNodeGroup => super::CheckId::IdleEksNodeGroup,
            ContainerCheck::LowRequestedCpu => super::CheckId::LowRequestedCpu,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersObservation<'a> {
    pub check: ContainerCheck,
    pub resource: &'a ResourceKey,
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,

    pub threshold: i128,

    pub classification: Classification,

    pub evidence: ContainersEvidence,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ContainersIntakeError {
    #[error("observation subject does not match the check's subject kind")]
    SubjectKindMismatch,
    #[error("observation evidence source does not match the check's AWS provenance")]
    EvidenceSourceMismatch,
    #[error("container intake cannot mix account or region scopes")]
    MixedScope,
    #[error(
        "observation period {observation_period} is older than current period {current_period}"
    )]
    StaleObservation {
        observation_period: u64,
        current_period: u64,
    },
    #[error("classification cannot be published: {0:?}")]
    Unpublishable(Classification),
    #[error("container intake encountered an impossible internal state")]
    InternalState,
    #[error("observation rejected by finding log: {0}")]
    Fact(#[from] FactError),
    #[error("section rejected by view builder: {0}")]
    View(#[from] ViewError),
}

fn evidence_source_matches(check: ContainerCheck, source: &[u8]) -> bool {
    match check {
        ContainerCheck::IdleEksNodeGroup => {
            source == b"eks:ListNodegroups+pod-placement:Complete30d;non-system-filter"
        }
        ContainerCheck::LowRequestedCpu => {
            source == b"kubernetes:PodResources+metrics:CpuP95:Complete30d"
        }
    }
}

fn classification_reproducible(
    check: ContainerCheck,
    evidence: &ContainersEvidence,
    threshold: i128,
    classification: Classification,
) -> bool {
    classify(check.check_id(), *evidence, threshold) == classification
}

struct SectionProjections<'a> {
    findings: Vec<&'a Finding>,
    resource_coverage: Vec<ResourceCoverageEvidence<'a>>,
    links: Vec<(&'a ResourceKey, &'a [u8])>,
    bindings: Vec<FindingResourceBinding<'a>>,
    has_unknown: bool,
    all_unknown: bool,
    observed_at_ms: u64,
}

fn project_section(
    section: &ContainersSection,
) -> Result<SectionProjections<'_>, ContainersIntakeError> {
    let findings = section
        .current
        .iter()
        .map(|item| &item.finding)
        .collect::<Vec<_>>();
    let resource_coverage = section
        .coverage
        .iter()
        .map(|item| {
            ResourceCoverageEvidence::new(
                &item.resource,
                if item.unknown {
                    Eligibility::Unknown
                } else {
                    Eligibility::Eligible
                },
                !item.unknown,
                &item.evidence_source,
            )
        })
        .collect::<Vec<_>>();
    let links = section
        .coverage
        .iter()
        .map(|item| (&item.resource, item.evidence_source.as_slice()))
        .collect::<Vec<_>>();
    let bindings = section
        .current
        .iter()
        .map(|item| FindingResourceBinding::new(&item.finding, &item.resource))
        .collect::<Vec<_>>();
    let has_unknown = section.coverage.iter().any(|item| item.unknown);
    let all_unknown = section.coverage.iter().all(|item| item.unknown);
    let observed_at_ms = section
        .coverage
        .iter()
        .map(|item| item.observed_at_ms)
        .max()
        .ok_or(ContainersIntakeError::InternalState)?;
    Ok(SectionProjections {
        findings,
        resource_coverage,
        links,
        bindings,
        has_unknown,
        all_unknown,
        observed_at_ms,
    })
}

fn section_status(projections: &SectionProjections<'_>) -> SectionStatus {
    if projections.all_unknown {
        SectionStatus::Unavailable
    } else if projections.has_unknown || !projections.findings.is_empty() {
        SectionStatus::Partial
    } else {
        SectionStatus::Complete
    }
}

fn eligible_denominator(
    projections: &SectionProjections<'_>,
    coverage_len: usize,
) -> Result<ResourceDenominator, ContainersIntakeError> {
    if projections.has_unknown {
        return Ok(ResourceDenominator::Unknown);
    }
    let count = u32::try_from(coverage_len).map_err(|_| ViewError::InvalidDenominator)?;
    Ok(ResourceDenominator::Known {
        eligible: count,
        observed: count,
    })
}

fn default_denominator(projections: &SectionProjections<'_>) -> ResourceDenominator {
    if projections.has_unknown {
        ResourceDenominator::Unknown
    } else {
        ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        }
    }
}

fn add_section_view<'a>(
    builder: &mut ViewBuilder<'a>,
    section: &'a ContainersSection,
) -> Result<(), ContainersIntakeError> {
    let projections = project_section(section)?;
    let eligible_resources = eligible_denominator(&projections, section.coverage.len())?;
    let input = SectionInput {
        id: section.id.as_str(),
        status: section_status(&projections),
        findings: &projections.findings,
        eligible_resources,
        default_resources: default_denominator(&projections),
        resource_coverage: &projections.resource_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &projections.links,
        scope_explanations: &[],
        observed_at_ms: projections.observed_at_ms,
    };
    builder.add_section_with_finding_resources(input, &projections.bindings)?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainersIntakeOutcome {
    Published,
    NoFinding,
    Duplicate,
    Replaced,
}

#[derive(Debug)]
struct CurrentFinding {
    finding: Finding,
    resource: ResourceKey,
}

#[derive(Debug)]
struct CurrentCoverage {
    check: ContainerCheck,
    resource: ResourceKey,
    period: u64,
    unknown: bool,
    evidence_source: Vec<u8>,
    observed_at_ms: u64,
}

#[derive(Debug)]
struct ContainersSection {
    id: String,
    current: Vec<CurrentFinding>,
    coverage: Vec<CurrentCoverage>,
}

#[derive(Debug, Default)]
pub struct ContainersIntake {
    log: FindingLog,
    scope: Option<(AccountId, Region)>,
    sections: Vec<ContainersSection>,
}

impl ContainersIntake {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn accept_scope(&mut self, resource: &ResourceKey) -> Result<(), ContainersIntakeError> {
        let next = (resource.account.clone(), resource.region.clone());
        match &self.scope {
            Some(scope) if scope != &next => Err(ContainersIntakeError::MixedScope),
            Some(_) => Ok(()),
            None => {
                self.scope = Some(next);
                Ok(())
            }
        }
    }

    #[must_use]
    pub fn entries(&self) -> &[Finding] {
        self.log.entries()
    }

    pub fn view(&self) -> Result<ViewBuilder<'_>, ContainersIntakeError> {
        let mut builder = ViewBuilder::new();
        for section in &self.sections {
            if section.coverage.is_empty() {
                continue;
            }
            add_section_view(&mut builder, section)?;
        }
        Ok(builder)
    }

    fn current_period(&self, observation: &ContainersObservation<'_>) -> Option<u64> {
        self.sections
            .iter()
            .flat_map(|section| section.coverage.iter())
            .filter(|current| {
                current.check == observation.check && current.resource == *observation.resource
            })
            .map(|current| current.period)
            .max()
    }

    fn stale_period(&self, observation: &ContainersObservation<'_>) -> Option<u64> {
        self.current_period(observation)
            .filter(|period| observation.period < *period)
    }

    fn replace_current(
        &mut self,
        section_id: &str,
        observation: &ContainersObservation<'_>,
        finding: Option<&Finding>,
        unknown: bool,
    ) -> Result<(), ContainersIntakeError> {
        for section in &mut self.sections {
            section.current.retain(|current| {
                current.finding.rule_id() != observation.check.rule_id()
                    || current.finding.rule_version() != RULE_VERSION
                    || current.resource != *observation.resource
            });
            section.coverage.retain(|coverage| {
                coverage.check != observation.check || coverage.resource != *observation.resource
            });
        }
        self.sections
            .retain(|section| !section.current.is_empty() || !section.coverage.is_empty());
        let target = self.section_mut(section_id)?;
        if let Some(present_finding) = finding {
            target.current.push(CurrentFinding {
                finding: *present_finding,
                resource: observation.resource.clone(),
            });
        }
        target.coverage.push(CurrentCoverage {
            check: observation.check,
            resource: observation.resource.clone(),
            period: observation.period,
            unknown,
            evidence_source: observation.evidence_source.to_vec(),
            observed_at_ms: observation.observed_at_ms,
        });
        Ok(())
    }

    fn add_duplicate_coverage(
        &mut self,
        section_id: &str,
        observation: &ContainersObservation<'_>,
    ) -> Result<(), ContainersIntakeError> {
        let finding = self.sections.iter_mut().find_map(|section| {
            section
                .current
                .iter()
                .position(|current| {
                    current.finding.rule_id() == observation.check.rule_id()
                        && current.resource == *observation.resource
                })
                .map(|index| section.current.remove(index))
        });
        let moves_finding = finding.is_some();
        if moves_finding {
            for section in &mut self.sections {
                section.coverage.retain(|coverage| {
                    coverage.check != observation.check
                        || coverage.resource != *observation.resource
                });
            }
            self.sections
                .retain(|section| !section.current.is_empty() || !section.coverage.is_empty());
        }
        let target = self.section_mut(section_id)?;
        if let Some(present_finding) = finding {
            target.current.push(present_finding);
        }
        if !target.coverage.iter().any(|coverage| {
            coverage.check == observation.check
                && coverage.resource == *observation.resource
                && coverage.period == observation.period
        }) {
            target.coverage.push(CurrentCoverage {
                check: observation.check,
                resource: observation.resource.clone(),
                period: observation.period,
                unknown: false,
                evidence_source: observation.evidence_source.to_vec(),
                observed_at_ms: observation.observed_at_ms,
            });
        }
        Ok(())
    }

    fn section_mut(
        &mut self,
        section_id: &str,
    ) -> Result<&mut ContainersSection, ContainersIntakeError> {
        let existing = self
            .sections
            .iter()
            .position(|section| section.id == section_id);
        if existing.is_none() {
            self.sections.push(ContainersSection {
                id: section_id.to_owned(),
                current: Vec::new(),
                coverage: Vec::new(),
            });
        }
        let index = match existing {
            Some(index) => index,
            None => self
                .sections
                .len()
                .checked_sub(1)
                .ok_or(ContainersIntakeError::InternalState)?,
        };
        self.sections
            .get_mut(index)
            .ok_or(ContainersIntakeError::InternalState)
    }
}

pub fn record_containers_observation(
    intake: &mut ContainersIntake,
    observation: ContainersObservation<'_>,
    section_id: &str,
) -> Result<ContainersIntakeOutcome, ContainersIntakeError> {
    if observation.resource.kind.as_str() != check_subject_kind_str(observation.check) {
        return Err(ContainersIntakeError::SubjectKindMismatch);
    }
    if !evidence_source_matches(observation.check, observation.evidence_source) {
        return Err(ContainersIntakeError::EvidenceSourceMismatch);
    }
    if !classification_reproducible(
        observation.check,
        &observation.evidence,
        observation.threshold,
        observation.classification,
    ) {
        return Err(ContainersIntakeError::Unpublishable(
            observation.classification,
        ));
    }
    if let Some(current_period) = intake.stale_period(&observation) {
        return Err(ContainersIntakeError::StaleObservation {
            observation_period: observation.period,
            current_period,
        });
    }
    intake.accept_scope(observation.resource)?;
    if matches!(
        observation.classification,
        Classification::NotAssessed(_) | Classification::NotEligible
    ) {
        record_unknown_observation(intake, &observation, section_id)?;
        return Err(ContainersIntakeError::Unpublishable(
            observation.classification,
        ));
    }

    if observation.classification == Classification::NoWaste {
        let dedup = intake.log.record_observation(ObservationInput {
            rule_id: observation.check.rule_id(),
            rule_version: RULE_VERSION,
            subject_key: observation.resource.id.as_str().as_bytes(),
            evidence_source: observation.evidence_source,
            evidence_reference: observation.evidence_reference,
            period: observation.period,
            observed_at_ms: observation.observed_at_ms,
            coverage_class: CoverageClass::NoCoverage,
            reason_code: ReasonCode::FieldAbsent,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Absent,
            context: EvidenceContext::known(
                Eligibility::Eligible,
                observation.resource.digest().as_bytes(),
            )?,
        })?;
        if matches!(dedup, DedupOutcome::Duplicate { .. }) {
            intake.add_duplicate_coverage(section_id, &observation)?;
        } else {
            intake.replace_current(section_id, &observation, None, false)?;
        }
        return Ok(match dedup {
            DedupOutcome::Duplicate { .. } => ContainersIntakeOutcome::Duplicate,
            DedupOutcome::Replaced { .. } => ContainersIntakeOutcome::Replaced,
            DedupOutcome::Added => ContainersIntakeOutcome::NoFinding,
        });
    }

    if matches!(
        observation.classification,
        Classification::HygieneFinding | Classification::Protected
    ) {
        let subject_key = observation.resource.id.as_str().as_bytes();
        let scope_id = observation.resource.digest();
        let context = EvidenceContext::known(Eligibility::Eligible, scope_id.as_bytes())?;
        let input = ObservationInput {
            rule_id: observation.check.rule_id(),
            rule_version: RULE_VERSION,
            subject_key,
            evidence_source: observation.evidence_source,
            evidence_reference: observation.evidence_reference,
            period: observation.period,
            observed_at_ms: observation.observed_at_ms,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
            context,
        };
        let outcome = intake.log.record_observation(input)?;
        let finding = recorded_finding(&intake.log, &observation)?;
        if matches!(outcome, DedupOutcome::Duplicate { .. }) {
            intake.add_duplicate_coverage(section_id, &observation)?;
        } else {
            intake.replace_current(section_id, &observation, Some(&finding), false)?;
        }
        return Ok(match outcome {
            DedupOutcome::Added => ContainersIntakeOutcome::Published,
            DedupOutcome::Duplicate { .. } => ContainersIntakeOutcome::Duplicate,
            DedupOutcome::Replaced { .. } => ContainersIntakeOutcome::Replaced,
        });
    }
    let subject_key = observation.resource.id.as_str().as_bytes();
    let scope_id = observation.resource.digest();
    let amount_basis = AmountBasis::Uncertain { usd_micros: 0 };
    let context = EvidenceContext::known(Eligibility::Eligible, scope_id.as_bytes())?;
    let input = ObservationInput {
        rule_id: observation.check.rule_id(),
        rule_version: RULE_VERSION,
        subject_key,
        evidence_source: observation.evidence_source,
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis,
    };
    let dedup = intake.log.record_observation(input)?;
    let finding = recorded_finding(&intake.log, &observation)?;
    intake.replace_current(section_id, &observation, Some(&finding), false)?;
    Ok(match dedup {
        DedupOutcome::Duplicate { .. } => ContainersIntakeOutcome::Duplicate,
        DedupOutcome::Replaced { .. } => ContainersIntakeOutcome::Replaced,
        DedupOutcome::Added => ContainersIntakeOutcome::Published,
    })
}

fn record_unknown_observation(
    intake: &mut ContainersIntake,
    observation: &ContainersObservation<'_>,
    section_id: &str,
) -> Result<(), ContainersIntakeError> {
    let mut destination_observed = false;
    for section in &mut intake.sections {
        section.current.retain(|current| {
            current.finding.rule_id() != observation.check.rule_id()
                || current.resource != *observation.resource
        });
        if let Some(coverage) = section.coverage.iter_mut().find(|coverage| {
            coverage.check == observation.check && coverage.resource == *observation.resource
        }) {
            coverage.period = observation.period;
            coverage.unknown = true;
            coverage.evidence_source = observation.evidence_source.to_vec();
            coverage.observed_at_ms = observation.observed_at_ms;
            destination_observed |= section.id == section_id;
        }
    }
    if !destination_observed {
        let target = intake.section_mut(section_id)?;
        target.coverage.push(CurrentCoverage {
            check: observation.check,
            resource: observation.resource.clone(),
            period: observation.period,
            unknown: true,
            evidence_source: observation.evidence_source.to_vec(),
            observed_at_ms: observation.observed_at_ms,
        });
    }
    Ok(())
}

fn recorded_finding(
    log: &FindingLog,
    observation: &ContainersObservation<'_>,
) -> Result<Finding, ContainersIntakeError> {
    let subject_key = observation.resource.id.as_str().as_bytes();
    match log.entries().iter().find(|finding| {
        finding.rule_id() == observation.check.rule_id()
            && finding.rule_version() == RULE_VERSION
            && finding.subject_key() == subject_key
            && finding.period() == observation.period
            && finding_scope_matches(finding, observation.resource)
    }) {
        Some(finding) => Ok(*finding),
        None => Err(ContainersIntakeError::InternalState),
    }
}

fn check_subject_kind_str(check: ContainerCheck) -> &'static str {
    match check {
        ContainerCheck::IdleEksNodeGroup => "AWS::EKS::Nodegroup",
        ContainerCheck::LowRequestedCpu => "AWS::Kubernetes::Pod",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainersFindingIdentity<'a> {
    pub check: ContainerCheck,
    pub resource: &'a ResourceKey,
    pub period: u64,
}

impl ContainersFindingIdentity<'_> {
    fn matches(&self, finding: &Finding) -> bool {
        let subject_key = self.resource.id.as_str().as_bytes();
        finding.rule_id() == self.check.rule_id()
            && finding.rule_version() == RULE_VERSION
            && finding.period() == self.period
            && finding.subject_key() == subject_key
            && finding_scope_matches(finding, self.resource)
            && finding.envelope().context().eligibility() == Eligibility::Eligible
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ContainersProjectionError {
    #[error("current section is not published; no recommendation is current")]
    SectionNotCurrent,
    #[error("no finding is bound to this identity in the current section")]
    IdentityNotBound,
    #[error("currency must be a three-letter uppercase code")]
    InvalidCurrency,
    #[error("savings recommendation currency is not USD")]
    UnsupportedCurrency,
    #[error("savings recommendation billing period is not Monthly")]
    UnsupportedBillingPeriod,
}

pub fn current_savings_recommendation<'a>(
    builder: &ViewBuilder<'a>,
    identity: &ContainersFindingIdentity<'_>,
    section_id: &str,
    amount_buffer: &'a mut String,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, ContainersProjectionError> {
    let section = builder
        .section(section_id)
        .filter(|section| {
            matches!(
                section.status(),
                SectionStatus::Complete | SectionStatus::Partial
            )
        })
        .ok_or(ContainersProjectionError::SectionNotCurrent)?;
    let finding = *section
        .findings()
        .iter()
        .find(|view| view.resource() == identity.resource && identity.matches(view.finding()))
        .ok_or(ContainersProjectionError::IdentityNotBound)?;
    amount_buffer.clear();
    if matches!(
        finding.amount_basis(),
        AmountBasis::Gross { .. } | AmountBasis::Incremental { .. }
    ) {
        if currency != "USD" {
            return Err(ContainersProjectionError::UnsupportedCurrency);
        }
        if billing_period != BillingPeriod::Monthly {
            return Err(ContainersProjectionError::UnsupportedBillingPeriod);
        }
    }
    SavingsRecommendationInput::new(finding, None, currency, billing_period)
        .map_err(|_| ContainersProjectionError::InvalidCurrency)
}

pub fn resource_key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

#[cfg(test)]
pub(crate) mod tests_plain {
    pub(crate) use super::{
        ContainerCheck, ContainersFindingIdentity, ContainersIntake, ContainersIntakeError,
        ContainersIntakeOutcome, ContainersObservation, IDLE_NODE_GROUP_RULE_ID,
        LOW_REQUESTED_CPU_RULE_ID, RULE_VERSION, current_savings_recommendation,
        record_containers_observation, resource_key,
    };
    pub(crate) use crate::evidence::fact::{
        AmountBasis, CoverageClass, EvidenceReference, ReasonCode,
    };
    pub(crate) use crate::evidence::view::{SectionStatus, ViewBuilder};
    pub(crate) use crate::report::csv::savings::BillingPeriod;
    pub(crate) use crate::report::csv::savings::encode_savings_csv;
    pub(crate) use crate::report::redaction::{RedactionPolicy, share_view};
    pub(crate) use inventory_core::inventory::ResourceKey;
}
