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
    pub const fn rule_id(self) -> &'static [u8] {
        match self {
            ContainerCheck::IdleEksNodeGroup => IDLE_NODE_GROUP_RULE_ID,
            ContainerCheck::LowRequestedCpu => LOW_REQUESTED_CPU_RULE_ID,
        }
    }

    pub const fn subject_kind(self) -> SubjectKind {
        match self {
            ContainerCheck::IdleEksNodeGroup => SubjectKind::EksNodeGroup,
            ContainerCheck::LowRequestedCpu => SubjectKind::EcsService,
        }
    }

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
    #[error("priced savings does not fit the ledger's u64 amount")]
    SavingsOutOfRange,
    #[error("container intake encountered an impossible internal state")]
    InternalState,
    #[error("observation rejected by finding log: {0}")]
    Fact(#[from] FactError),
    #[error("section rejected by view builder: {0}")]
    View(#[from] ViewError),
}

fn priced_savings_micros(
    classification: Classification,
) -> Result<Option<u64>, ContainersIntakeError> {
    match classification {
        Classification::HygieneFinding | Classification::NoWaste | Classification::Protected => {
            Ok(None)
        }
        Classification::NotAssessed(_) | Classification::NotEligible => {
            Err(ContainersIntakeError::Unpublishable(classification))
        }
    }
}

fn evidence_source_matches(check: ContainerCheck, source: &[u8]) -> bool {
    match check {
        ContainerCheck::IdleEksNodeGroup => source == b"eks:ListNodegroups+pod-placement:Complete30d;non-system-filter",
        ContainerCheck::LowRequestedCpu => source == b"cloudwatch:GetMetricData:ECSServiceCpuP95:Complete30d",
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

    pub fn entries(&self) -> &[Finding] {
        self.log.entries()
    }

    pub fn view(&self) -> Result<ViewBuilder<'_>, ContainersIntakeError> {
        let mut builder = ViewBuilder::new();
        for section in &self.sections {
        if section.coverage.is_empty() {
            continue;
        }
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
            let eligible_resources = if has_unknown {
                ResourceDenominator::Unknown
            } else {
                let count = u32::try_from(section.coverage.len())
                    .map_err(|_| ViewError::InvalidDenominator)?;
                ResourceDenominator::Known {
                    eligible: count,
                    observed: count,
                }
            };
            let input = SectionInput {
                id: section.id.as_str(),
                status: if all_unknown {
                    SectionStatus::Unavailable
                } else if has_unknown {
                    SectionStatus::Partial
                } else {
                    SectionStatus::Complete
                },
                findings: &findings,
                eligible_resources,
                default_resources: if has_unknown {
                    ResourceDenominator::Unknown
                } else {
                    ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0,
                    }
                },
                resource_coverage: &resource_coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &links,
                scope_explanations: &[],
                observed_at_ms,
            };
            builder.add_section_with_finding_resources(input, &bindings)?;
        }
        Ok(builder)
    }

    fn current_period(&self, observation: ContainersObservation<'_>) -> Option<u64> {
        self.sections
            .iter()
            .flat_map(|section| section.coverage.iter())
            .filter(|current| current.check == observation.check && current.resource == *observation.resource)
            .map(|current| current.period)
            .max()
    }

    fn stale_period(&self, observation: ContainersObservation<'_>) -> Option<u64> {
        self.current_period(observation)
            .filter(|period| observation.period < *period)
    }

    fn replaces_current(&self, observation: ContainersObservation<'_>) -> bool {
        self.current_period(observation).is_some()
    }

    fn replace_current(
        &mut self,
        section_id: &str,
        observation: ContainersObservation<'_>,
        finding: Option<Finding>,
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
        if let Some(finding) = finding {
            target.current.push(CurrentFinding {
                finding,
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
    if let Some(current_period) = intake.stale_period(observation) {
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
        record_unknown_observation(intake, observation, section_id)?;
        return Err(ContainersIntakeError::Unpublishable(
            observation.classification,
        ));
    }

    if observation.classification == Classification::NoWaste {
        let replaced = intake.replaces_current(observation);
        let dedup = intake.log.record_observation(ObservationInput {
            rule_id: observation.check.rule_id(),
            rule_version: RULE_VERSION,
            subject_key: observation.resource.id.as_str().as_bytes(),
            evidence_source: observation.evidence_source,
            evidence_reference: observation.evidence_reference,
            period: observation.period,
            observed_at_ms: observation.observed_at_ms,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Absent,
            context: EvidenceContext::known(
                Eligibility::Eligible,
                observation.resource.digest().as_bytes(),
            )?,
        })?;
        intake.replace_current(section_id, observation, None, false)?;
        return Ok(if replaced {
            ContainersIntakeOutcome::Replaced
        } else if matches!(dedup, DedupOutcome::Duplicate { .. }) {
            ContainersIntakeOutcome::Duplicate
        } else {
            ContainersIntakeOutcome::NoFinding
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
            amount_basis: AmountBasis::Absent,
            context,
        };
        let outcome = intake.log.record_observation(input)?;
        let finding = recorded_finding(&intake.log, observation, false)?;
        let replaced = intake.replaces_current(observation);
        intake.replace_current(
            section_id,
            observation,
            Some(finding),
            false,
        )?;
        return Ok(if replaced {
            ContainersIntakeOutcome::Replaced
        } else {
            match outcome {
                DedupOutcome::Added => ContainersIntakeOutcome::Published,
                DedupOutcome::Duplicate { .. } => ContainersIntakeOutcome::Duplicate,
            }
        });
    }
    let savings = priced_savings_micros(observation.classification)?;
    let subject_key = observation.resource.id.as_str().as_bytes();
    let scope_id = observation.resource.digest();
    let amount_basis = match savings {
        Some(micros) => AmountBasis::Gross { usd_micros: micros },
        None => AmountBasis::Absent,
    };
    let context = EvidenceContext::known(Eligibility::Eligible, scope_id.as_bytes())?;
    let input = ObservationInput {
        rule_id: observation.check.rule_id(),
        rule_version: RULE_VERSION,
        subject_key: &subject_key,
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
    let replaces_current = intake.replaces_current(observation);
    let dedup = intake.log.record_observation(input)?;
    let finding = recorded_finding(&intake.log, observation, false)?;
    intake.replace_current(section_id, observation, Some(finding), false)?;
    Ok(match dedup {
        DedupOutcome::Duplicate { .. } => ContainersIntakeOutcome::Duplicate,
        DedupOutcome::Replaced { .. } => ContainersIntakeOutcome::Replaced,
        DedupOutcome::Added if replaces_current => ContainersIntakeOutcome::Replaced,
        DedupOutcome::Added => ContainersIntakeOutcome::Published,
    })
}

fn record_unknown_observation(
    intake: &mut ContainersIntake,
    observation: ContainersObservation<'_>,
    section_id: &str,
) -> Result<(), ContainersIntakeError> {
    intake.replace_current(section_id, observation, None, true)
}

fn recorded_finding(
    log: &FindingLog,
    observation: ContainersObservation<'_>,
    unknown: bool,
) -> Result<Finding, ContainersIntakeError> {
    let subject_key = observation.resource.id.as_str().as_bytes();
    match log.entries().iter().find(|finding| {
        finding.rule_id() == observation.check.rule_id()
            && finding.rule_version() == RULE_VERSION
            && finding.subject_key() == subject_key
            && finding.period() == observation.period
            && (unknown || finding_scope_matches(finding, observation.resource))
    }) {
        Some(finding) => Ok(*finding),
        None => Err(ContainersIntakeError::InternalState),
    }
}

fn check_subject_kind_str(check: ContainerCheck) -> &'static str {
    match check {
        ContainerCheck::IdleEksNodeGroup => "AWS::EKS::Nodegroup",
        ContainerCheck::LowRequestedCpu => "AWS::ECS::Service",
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
    #[error("finding carries no priced amount; no savings claim is made")]
    NoPricedAmount,
    #[error("savings amount text allocation failed")]
    Allocation,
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
        .filter(|section| section.status() == SectionStatus::Complete)
        .ok_or(ContainersProjectionError::SectionNotCurrent)?;
    let finding = *section
        .findings()
        .iter()
        .find(|view| view.resource() == identity.resource && identity.matches(view.finding()))
        .ok_or(ContainersProjectionError::IdentityNotBound)?;
    let amount = priced_amount_micros(finding.finding());
    let amount_text = match amount {
        Some(amount) => {
            write_usd_decimal(amount_buffer, amount)?;
            Some(amount_buffer.as_str())
        }
        None => {
            amount_buffer.clear();
            None
        }
    };
    SavingsRecommendationInput::new(finding, amount_text, currency, billing_period)
        .map_err(|_| ContainersProjectionError::NoPricedAmount)
}

pub(crate) fn priced_amount_micros(finding: &Finding) -> Option<u64> {
    let envelope = finding.envelope();
    let eligible = envelope.context().eligibility() == Eligibility::Eligible;
    let known_scope = matches!(envelope.context().scope(), ResourceScope::Known(_));
    if envelope.coverage_class() != CoverageClass::Fresh
        || envelope.reason_code() != ReasonCode::None
        || !eligible
        || !known_scope
    {
        return None;
    }
    match envelope.amount_basis() {
        AmountBasis::Gross { usd_micros } => Some(usd_micros),
        _ => None,
    }
}

fn write_usd_decimal(
    buffer: &mut String,
    usd_micros: u64,
) -> Result<(), ContainersProjectionError> {
    const MICROS_PER_DOLLAR: u64 = 1_000_000;
    let dollars = usd_micros / MICROS_PER_DOLLAR;
    let micros = usd_micros % MICROS_PER_DOLLAR;
    write_decimal(buffer, dollars)?;
    if micros == 0 {
        return Ok(());
    }
    buffer.push('.');
    let mut divisor = 100_000;
    while divisor > 0 {
        let digit = (micros / divisor) % 10;
        let digit = u8::try_from(digit).map_err(|_| ContainersProjectionError::Allocation)?;
        buffer.push(char::from(b'0' + digit));
        divisor /= 10;
    }
    while buffer.ends_with('0') {
        buffer.pop();
    }
    Ok(())
}

pub(crate) fn write_decimal(
    buffer: &mut String,
    value: u64,
) -> Result<(), ContainersProjectionError> {
    const MAX_DIGITS: usize = 20;
    buffer.clear();
    if value == 0 {
        buffer.push('0');
        return Ok(());
    }
    let mut reversed = [0u8; MAX_DIGITS];
    let mut len = 0usize;
    let mut remaining = value;
    while remaining > 0 {
        let digit =
            u8::try_from(remaining % 10).map_err(|_| ContainersProjectionError::Allocation)?;
        if let Some(slot) = reversed.get_mut(len) {
            *slot = b'0' + digit;
        }
        let Some(next_len) = len.checked_add(1) else {
            return Err(ContainersProjectionError::Allocation);
        };
        len = next_len;
        remaining /= 10;
    }
    for index in (0..len).rev() {
        if let Some(byte) = reversed.get(index)
            && let Some(character) = char::from_u32(u32::from(*byte))
        {
            buffer.push(character);
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests_plain {
    pub(crate) use super::{
        ContainerCheck, ContainersFindingIdentity, ContainersIntake, ContainersIntakeError,
        ContainersIntakeOutcome, ContainersObservation, ContainersProjectionError,
        IDLE_NODE_GROUP_RULE_ID, LOW_REQUESTED_CPU_RULE_ID, RULE_VERSION,
        current_savings_recommendation, priced_amount_micros, record_containers_observation,
        resource_key, write_decimal,
    };
    pub(crate) use crate::evidence::fact::{AmountBasis, EvidenceReference};
    pub(crate) use crate::evidence::view::{SectionStatus, ViewBuilder};
    pub(crate) use crate::report::csv::savings::BillingPeriod;
    pub(crate) use crate::report::csv::savings::encode_savings_csv;
    pub(crate) use crate::report::redaction::{RedactionPolicy, share_view};
    pub(crate) use crate::waste::wcontainers01::{
        CheckId, Classification, ContainersEvidence, SubjectKind,
    };
    pub(crate) use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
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
