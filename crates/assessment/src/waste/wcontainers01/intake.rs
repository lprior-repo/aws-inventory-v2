//! wcontainers01 intake — local evidence-to-savings adapter for the two
//! container checks.
//!
//! Sole local path from `wcontainers01.idle_eks_node_group` and
//! `wcontainers01.low_requested_cpu` classifications to publishable savings
//! recommendations. Kept local to this module (no shared/central registry):
//! this slice owns its own adapter.
//!
//! Observations enter through the canonical ledger
//! [`FindingLog::record_observation`] keyed on a canonical [`ResourceKey`]
//! subject and evidence source. Mutable recording is separate from view
//! construction: [`ContainersIntake::view`] builds a fresh [`ViewBuilder`]
//! borrowing the intake's stable, owned snapshot. The caller drops that view
//! before the next mutation. Savings input is constructed only from the
//! current section finding, so a stale price never stays current.
//! Reproducible missing or invalid evidence is recorded as an explicit
//! unknown/absent observation and makes the affected subject unavailable;
//! unrelated identities in the same section remain independently assessable.
//! Valid signals without a catalog offer retain fresh, eligible measurements
//! with absent amounts rather than fabricated savings. Forged classifications
//! and wrong resource kinds are rejected
//! before either store is touched. Recovery republishes a fresh assessment.
//! Subject keys longer than the ledger's scope-id bound fail closed.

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

/// Canonical subject key: the subject resource key, byte-encoded with NUL
/// field separators. Bounded by the underlying key field limits; the ledger
/// rejects longer keys fail-closed.
pub fn containers_subject_key(resource: &ResourceKey) -> Vec<u8> {
    let mut key = Vec::new();
    for part in [
        resource.account.as_str(),
        resource.region.as_str(),
        resource.kind.as_str(),
        resource.id.as_str(),
    ] {
        key.extend_from_slice(part.as_bytes());
        key.push(0);
    }
    key
}

fn canonical_scope_matches(scope: ResourceScope, resource: &ResourceKey) -> bool {
    let ResourceScope::Known(scope) = scope else {
        return false;
    };
    let mut remaining = scope.as_bytes();
    for part in [
        resource.account.as_str(),
        resource.region.as_str(),
        resource.kind.as_str(),
        resource.id.as_str(),
    ] {
        let Some(after_part) = remaining.strip_prefix(part.as_bytes()) else {
            return false;
        };
        let Some(after_separator) = after_part.strip_prefix(b"\0") else {
            return false;
        };
        remaining = after_separator;
    }
    remaining.is_empty()
}

fn finding_scope_matches(finding: &Finding, resource: &ResourceKey) -> bool {
    canonical_scope_matches(finding.envelope().context().scope(), resource)
}

/// Rule id + version for one container check; ids are the stable check-id
/// strings, never renumbered.
pub const IDLE_NODE_GROUP_RULE_ID: &[u8] = b"wcontainers01.idle_eks_node_group";
pub const LOW_REQUESTED_CPU_RULE_ID: &[u8] = b"wcontainers01.low_requested_cpu";
pub const RULE_VERSION: &[u8] = b"1";

/// Single concrete container check served by this adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerCheck {
    IdleEksNodeGroup,
    LowRequestedCpu,
}

impl ContainerCheck {
    /// Stable registration key; never renumbered.
    pub const fn rule_id(self) -> &'static [u8] {
        match self {
            ContainerCheck::IdleEksNodeGroup => IDLE_NODE_GROUP_RULE_ID,
            ContainerCheck::LowRequestedCpu => LOW_REQUESTED_CPU_RULE_ID,
        }
    }

    /// The evidence subject kind this check requires; the intake rejects an
    /// observation whose evidence kind does not match, so a subject never
    /// carries a finding from the wrong check.
    pub const fn subject_kind(self) -> SubjectKind {
        match self {
            ContainerCheck::IdleEksNodeGroup => SubjectKind::EksNodeGroup,
            ContainerCheck::LowRequestedCpu => SubjectKind::EcsService,
        }
    }

    /// The pure-core check id this adapter check corresponds to.
    pub const fn check_id(self) -> super::CheckId {
        match self {
            ContainerCheck::IdleEksNodeGroup => super::CheckId::IdleEksNodeGroup,
            ContainerCheck::LowRequestedCpu => super::CheckId::LowRequestedCpu,
        }
    }
}

/// Bounded observation for one scoped subject and period. Idle utilization
/// belongs to `AWS::EKS::Nodegroup`; ECS CPU-unit requests and CloudWatch
/// utilization basis points belong to `AWS::ECS::Service`. The classifier's
/// scalar arithmetic is not a quote: absent catalog-backed monthly pricing,
/// even a positive calculated amount is retained as unavailable evidence.
/// Only measurement-only `NoWaste` outcomes map to a known-zero amount;
/// price-dependent outcomes remain unpriced and missing evidence remains unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersObservation<'a> {
    pub check: ContainerCheck,
    pub resource: &'a ResourceKey,
    /// Exact allowlisted measurement source only; never quote provenance.
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
    /// Threshold supplied to the pure classify path. Intake replays exactly
    /// this threshold and accepts only its exact classification.
    pub threshold: i128,
    /// The classification this observation publishes. A `Priced` scalar is
    /// accepted only when an exact monthly catalog offer exists. Without that
    /// offer, price-dependent `BelowThreshold`/`Protected` outcomes stay
    /// unpriced; only measurement-only `NoWaste` publishes known-zero, while
    /// `NotAssessed`/`NotEligible` are retained as unknown.
    pub classification: Classification,
    /// The observation evidence. Intake re-runs the core classification, then
    /// requires the published offer binding before any calculated amount can
    /// enter the savings consumer. Without an offer, valid signal amounts are
    /// preserved as fresh and eligible but unpriced observations.
    pub evidence: ContainersEvidence,
}

/// Errors surfaced by the container intake adapter.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ContainersIntakeError {
    #[error("observation subject does not match the check's subject kind")]
    SubjectKindMismatch,
    #[error("observation evidence source does not match the check's AWS provenance")]
    EvidenceSourceMismatch,
    #[error("no published, exact-scope container price offer is available; savings are not assessed")]
    UnsupportedCatalogPrice,
    #[error("classification cannot be published: {0:?}")]
    Unpublishable(Classification),
    #[error("priced savings does not fit the ledger's u64 amount")]
    SavingsOutOfRange,
    #[error("canonical ledger is missing the observation just recorded")]
    MissingRecordedObservation,
    #[error("current report section is unavailable")]
    MissingCurrentSection,
    #[error("observation rejected by finding log: {0}")]
    Fact(#[from] FactError),
    #[error("section rejected by view builder: {0}")]
    View(#[from] ViewError),
}

/// Which classifications carry a claimable price: only Priced.
fn priced_savings_micros(
    classification: Classification,
) -> Result<Option<u64>, ContainersIntakeError> {
    match classification {
        Classification::Priced { monthly_savings } => {
            if monthly_savings <= 0 {
                return Err(ContainersIntakeError::Unpublishable(classification));
            }
            let micros = u64::try_from(monthly_savings)
                .map_err(|_| ContainersIntakeError::SavingsOutOfRange)?;
            Ok(Some(micros))
        }
        Classification::BelowThreshold { .. }
        | Classification::NoWaste
        | Classification::Protected => Ok(None),
        Classification::NotAssessed(_) | Classification::NotEligible => {
            Err(ContainersIntakeError::Unpublishable(classification))
        }
    }
}

/// Validate that an observation's classification and amount were actually
/// produced by this check's own classify path on the supplied evidence: the
/// claimed savings must equal the pure core's computed savings, and a priced
/// claim must be positive. A hand-built price can therefore never diverge
/// from the classification, and the caller's threshold decision is carried in
/// the classification it supplies.
// These are factual telemetry sources only. Price provenance must never be
// encoded as a caller-selected source label; the container price modules have
// no supported monthly offer for either service.
fn evidence_source_matches(check: ContainerCheck, source: &[u8]) -> bool {
    match check {
        ContainerCheck::IdleEksNodeGroup => {
            source == b"cloudwatch:ContainerInsights:node_cpu_utilization"
        }
        ContainerCheck::LowRequestedCpu => {
            source == b"ecs:TaskDefinition+cloudwatch:ECSServiceCpuUtilizationAverage"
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
/// Outcome of one mutable intake turn. View construction is a separate,
/// read-only operation on the resulting stable snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainersIntakeOutcome {
    /// First observation for this subject/period was recorded.
    Published,
    /// Identical re-observation; the current snapshot stays as published.
    Duplicate,
    /// Newer observation superseded the prior one in the current snapshot.
    Replaced,
}

#[derive(Debug)]
struct CurrentFinding {
    finding: Finding,
    resource: ResourceKey,
    unknown: bool,
    unpriced: bool,
}

#[derive(Debug)]
struct ContainersSection {
    id: String,
    current: Vec<CurrentFinding>,
}

/// Mutable container ledger plus an owned, stable snapshot for fresh views.
/// No `ViewBuilder` is stored here: every view borrows this value only for the
/// consumer's scope, so that borrow ends before the next recording turn.
#[derive(Debug, Default)]
pub struct ContainersIntake {
    log: FindingLog,
    sections: Vec<ContainersSection>,
}

impl ContainersIntake {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &[Finding] {
        self.log.entries()
    }

    /// Build a fresh view of every current container section. The returned
    /// builder borrows this intake, not a mutable ledger borrow held across
    /// turns. Canonical identity is checked by the existing typed
    /// `FindingResourceBinding::new_scoped` path during section construction.
    pub fn view(&self) -> Result<ViewBuilder<'_>, ContainersIntakeError> {
        let mut builder = ViewBuilder::new();
        for section in &self.sections {
            if section.current.is_empty() {
                continue;
            }
            let findings = section.current.iter().map(|item| &item.finding).collect::<Vec<_>>();
            let resource_coverage = section.current.iter().map(|item| {
                ResourceCoverageEvidence::new(
                    &item.resource,
                    if item.unknown { Eligibility::Unknown } else { Eligibility::Eligible },
                    !item.unknown,
                    item.finding.evidence_source(),
                )
            }).collect::<Vec<_>>();
            let links = section.current.iter().map(|item| {
                (&item.resource, item.finding.evidence_source())
            }).collect::<Vec<_>>();
            let bindings = section.current.iter().map(|item| {
                FindingResourceBinding::new_scoped(&item.finding, &item.resource)
            }).collect::<Vec<_>>();
            let unknown_count = section.current.iter().filter(|item| item.unknown).count();
            let unpriced_count = section.current.iter().filter(|item| item.unpriced).count();
            let has_unknown = unknown_count != 0;
            let observed_at_ms = section.current.iter()
                .map(|item| item.finding.envelope().observed_at_ms())
                .max()
                .unwrap_or(0);
            let eligible_resources = if has_unknown {
                ResourceDenominator::Unknown
            } else {
                let count = u32::try_from(section.current.len()).map_err(|_| ViewError::InvalidDenominator)?;
                ResourceDenominator::Known { eligible: count, observed: count }
            };
            let status = if !has_unknown && unpriced_count == 0 {
                SectionStatus::Complete
            } else if unknown_count + unpriced_count == section.current.len() {
                SectionStatus::Unavailable
            } else {
                SectionStatus::Partial
            };
            let input = SectionInput {
                id: section.id.as_str(),
                status,
                findings: &findings,
                eligible_resources,
                default_resources: if has_unknown { ResourceDenominator::Unknown } else { ResourceDenominator::Known { eligible: 0, observed: 0 } },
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

    fn replaces_current(
        &self,
        section_id: &str,
        observation: ContainersObservation<'_>,
    ) -> bool {
        self.sections
            .iter()
            .find(|section| section.id == section_id)
            .and_then(|section| section.current.iter().find(|current| {
                current.finding.rule_id() == observation.check.rule_id()
                    && current.finding.rule_version() == RULE_VERSION
                    && &current.resource == observation.resource
            }))
            .is_some()
    }

    fn section_mut(&mut self, section_id: &str) -> Result<&mut ContainersSection, ContainersIntakeError> {
        if let Some(index) = self
            .sections
            .iter()
            .position(|section| section.id == section_id)
        {
            return self
                .sections
                .get_mut(index)
                .ok_or(ContainersIntakeError::MissingCurrentSection);
        }
        self.sections.push(ContainersSection {
            id: section_id.to_owned(),
            current: Vec::new(),
        });
        self.sections
            .last_mut()
            .ok_or(ContainersIntakeError::MissingCurrentSection)
    }
}

/// Record one observation without holding a view borrow across the mutation.
/// A reproducible `NotAssessed`/`NotEligible` result is persisted as unknown
/// evidence before returning `Unpublishable`; this retires any earlier
/// successful projection for the affected subject instead of leaving stale
/// savings behind. Other validation failures do not mutate either store.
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
    if matches!(
        observation.classification,
        Classification::NotAssessed(_) | Classification::NotEligible
    ) {
        record_unknown_observation(intake, observation, section_id)?;
        return Err(ContainersIntakeError::Unpublishable(
            observation.classification,
        ));
    }
    // The published catalog has no EKS node-group or ECS service offer with
    // which this policy can prove a monthly USD amount. The scalar rates on
    // ContainersEvidence are caller data, not quote authority: never let them
    // reach the savings ledger. Preserve the measured subject as fresh,
    // eligible, and unpriced so no savings or zero-savings claim is made.
    if super::requires_unavailable_monthly_offer(
        observation.check.check_id(),
        observation.classification,
    ) {
        record_unpriced_observation(intake, observation, section_id)?;
        return Err(ContainersIntakeError::UnsupportedCatalogPrice);
    }
    let savings = priced_savings_micros(observation.classification)?;
    let canonical_subject_key = containers_subject_key(observation.resource);
    let amount_basis = match savings {
        Some(micros) => AmountBasis::Gross { usd_micros: micros },
        None => AmountBasis::KnownZero,
    };
    let context = EvidenceContext::known(Eligibility::Eligible, &canonical_subject_key)?;
    let input = ObservationInput {
        rule_id: observation.check.rule_id(),
        rule_version: RULE_VERSION,
        subject_key: &canonical_subject_key,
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
    let replaces_current = intake.replaces_current(section_id, observation);
    let dedup = intake.log.record_observation(input)?;
    let finding = recorded_finding(&intake.log, observation, false)?;
    let section = intake.section_mut(section_id)?;
    let current = section.current.iter_mut().find(|current| {
        current.finding.rule_id() == observation.check.rule_id()
            && current.finding.rule_version() == RULE_VERSION
            && current.resource == *observation.resource
    });
    let item = CurrentFinding {
        finding,
        resource: observation.resource.clone(),
        unknown: false,
        unpriced: false,
    };
    if let Some(current) = current {
        *current = item;
    } else {
        section.current.push(item);
    }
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
    let subject_key = containers_subject_key(observation.resource);
    let input = ObservationInput {
        rule_id: observation.check.rule_id(),
        rule_version: RULE_VERSION,
        subject_key: &subject_key,
        evidence_source: observation.evidence_source,
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        context: EvidenceContext::unknown_scope(Eligibility::Unknown),
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Absent,
    };
    intake.log.record_observation(input)?;
    let finding = recorded_finding(&intake.log, observation, true)?;
    let section = intake.section_mut(section_id)?;
    let current = section.current.iter_mut().find(|current| {
        current.finding.rule_id() == observation.check.rule_id()
            && current.finding.rule_version() == RULE_VERSION
            && current.resource == *observation.resource
    });
    // An unknown observation invalidates only its own check/resource identity.
    // It must not retire an unrelated identity's current section merely because
    // both observations share a section id or a bare resource id.
    let item = CurrentFinding {
        finding,
        resource: observation.resource.clone(),
        unknown: true,
        unpriced: false,
    };
    if let Some(current) = current {
        *current = item;
    } else {
        section.current.push(item);
    }
    Ok(())
}

/// Preserve valid factual measurement when the current published pricing
/// modules have no offer for the container savings dimension. It stays scoped
/// and eligible but has no monetary claim, and must not be represented as a
/// known zero-savings counterexample.
fn record_unpriced_observation(
    intake: &mut ContainersIntake,
    observation: ContainersObservation<'_>,
    section_id: &str,
) -> Result<(), ContainersIntakeError> {
    let subject_key = containers_subject_key(observation.resource);
    let input = ObservationInput {
        rule_id: observation.check.rule_id(),
        rule_version: RULE_VERSION,
        subject_key: &subject_key,
        evidence_source: observation.evidence_source,
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        context: EvidenceContext::known(Eligibility::Eligible, &subject_key)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Absent,
    };
    intake.log.record_observation(input)?;
    let finding = recorded_finding(&intake.log, observation, false)?;
    let section = intake.section_mut(section_id)?;
    let current = section.current.iter_mut().find(|current| {
        current.finding.rule_id() == observation.check.rule_id()
            && current.finding.rule_version() == RULE_VERSION
            && current.resource == *observation.resource
    });
    let item = CurrentFinding {
        finding,
        resource: observation.resource.clone(),
        unknown: false,
        unpriced: true,
    };
    if let Some(current) = current {
        *current = item;
    } else {
        section.current.push(item);
    }
    Ok(())
}
fn recorded_finding(
    log: &FindingLog,
    observation: ContainersObservation<'_>,
    unknown: bool,
) -> Result<Finding, ContainersIntakeError> {
    let subject_key = containers_subject_key(observation.resource);
    log.entries()
        .iter()
        .find(|finding| {
            finding.rule_id() == observation.check.rule_id()
                && finding.rule_version() == RULE_VERSION
                && finding.subject_key() == subject_key.as_slice()
                && finding.period() == observation.period
                && (unknown || finding_scope_matches(finding, observation.resource))
        })
        .copied()
        .ok_or(ContainersIntakeError::MissingRecordedObservation)
}

/// The cataloged inventory kind each check's subject resource must carry, so
/// a container observation never attaches to a non-container or uncataloged
/// resource. Both values are real catalog kinds: EKS node groups for idle
/// capacity and ECS services for measured workload CPU.
fn check_subject_kind_str(check: ContainerCheck) -> &'static str {
    match check {
        ContainerCheck::IdleEksNodeGroup => "AWS::EKS::Nodegroup",
        ContainerCheck::LowRequestedCpu => "AWS::ECS::Service",
    }
}

/// The exact current finding identity a section/projection serves: one
/// container check for one subject (resource key) at one period. Sections and
/// recommendations bind to this identity, never to an arbitrary first entry,
/// so a consumer asking for a later period never receives a prior period's
/// period: a reproducible unknown later turn makes the section unavailable,
/// and no prior period's price remains projectable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainersFindingIdentity<'a> {
    pub check: ContainerCheck,
    pub resource: &'a ResourceKey,
    pub period: u64,
}

impl<'a> ContainersFindingIdentity<'a> {
    pub fn new(resource: &'a ResourceKey, check: ContainerCheck, period: u64) -> Self {
        Self {
            check,
            resource,
            period,
        }
    }

    fn matches(&self, finding: &Finding) -> bool {
        let subject_key = containers_subject_key(self.resource);
        finding.rule_id() == self.check.rule_id()
            && finding.rule_version() == RULE_VERSION
            && finding.period() == self.period
            && finding.subject_key() == subject_key.as_slice()
            && finding_scope_matches(finding, self.resource)
    }
}

/// Projection error for savings input construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ContainersProjectionError {
    #[error("current section is not published; no recommendation is current")]
    SectionNotCurrent,
    #[error("no finding is bound to this identity in the current section")]
    IdentityNotBound,
    #[error("finding carries no priced amount; no savings claim is made")]
    NoPricedAmount,
    #[error("container savings are denominated in USD")]
    InvalidCurrency,
    #[error("container savings are monthly")]
    InvalidBillingPeriod,
    #[error("savings recommendation input is invalid")]
    InvalidSavingsInput,
    #[error("savings amount text allocation failed")]
    Allocation,
}

/// Savings recommendation built ONLY from the current section snapshot, for
/// exactly one bound [`ContainersFindingIdentity`]. The section is located by
/// id and then filtered to the finding whose rule id/version, subject key,
/// period and scope all match the identity; any other entry in that section is
/// never selected. Section-level partial/unavailable status does not mask an
/// individual finding, because consumers receive a per-ID result. Returns
/// [`ContainersProjectionError::SectionNotCurrent`] when the section has never
/// been published, and [`ContainersProjectionError::IdentityNotBound`] when
/// no finding matches this identity. A matching finding still needs a priced
/// amount before a savings input can be built; absent amounts stay not-assessed. The projection never falls
/// back to a historical finding — callers must treat the error as "no current
/// claim". The amount is USD micros per month, so the consumer context must be
/// USD and monthly. `amount_buffer` receives the bounded decimal amount text;
/// the caller owns it so the returned [`SavingsRecommendationInput`] can borrow
/// it without tying that lifetime to this function. Pass a fresh buffer per call.
pub fn current_savings_recommendation<'a>(
    builder: &ViewBuilder<'a>,
    identity: &ContainersFindingIdentity<'_>,
    section_id: &str,
    amount_buffer: &'a mut String,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, ContainersProjectionError> {
    amount_buffer.clear();
    if currency != "USD" {
        return Err(ContainersProjectionError::InvalidCurrency);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(ContainersProjectionError::InvalidBillingPeriod);
    }
    let section = builder
        .section(section_id)
        .ok_or(ContainersProjectionError::SectionNotCurrent)?;
    let finding = *section
        .findings()
        .iter()
        .find(|view| view.resource() == identity.resource && identity.matches(view.finding()))
        .ok_or(ContainersProjectionError::IdentityNotBound)?;
    let amount = priced_amount_micros(finding.finding())
        .ok_or(ContainersProjectionError::NoPricedAmount)?;
    write_usd_decimal(amount_buffer, amount)?;
    SavingsRecommendationInput::new(finding, Some(amount_buffer.as_str()), currency, billing_period)
        .map_err(|_| ContainersProjectionError::InvalidSavingsInput)
}

/// Extract a priced monthly amount only from a fully assessed finding: fresh
/// coverage, no review reason, eligible, known scope, gross basis.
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

/// Render USD micros as an exact major-unit decimal for the savings CSV.
/// Integral dollars omit a fractional suffix; nonzero micros retain six-place
/// precision with insignificant trailing zeroes removed.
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
        buffer.push(char::from(b'0' + digit as u8));
        divisor /= 10;
    }
    while buffer.ends_with('0') {
        buffer.pop();
    }
    Ok(())
}

/// Bounded decimal write into a caller-owned buffer: at most 20 ASCII digits
/// for `u64`, no sign, no exponent. Reuse never leaks a previous amount.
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
        let digit = (remaining % 10) as u8;
        if let Some(slot) = reversed.get_mut(len) {
            *slot = b'0' + digit;
        }
        len += 1;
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

/// Test helpers re-exported plainly so the included intake test file can use
/// them without `super` path churn.
#[cfg(test)]
pub(crate) mod tests_plain {
    pub(crate) use super::{
        ContainerCheck, ContainersFindingIdentity, ContainersIntake, ContainersIntakeError,
        ContainersIntakeOutcome, ContainersObservation, ContainersProjectionError,
        IDLE_NODE_GROUP_RULE_ID,
        LOW_REQUESTED_CPU_RULE_ID, RULE_VERSION, containers_subject_key,
        current_savings_recommendation, priced_amount_micros, record_containers_observation,
        resource_key, write_decimal,
    };
    pub(crate) use crate::evidence::fact::{AmountBasis, CoverageClass, EvidenceReference, Eligibility};
    pub(crate) use crate::evidence::view::{SectionStatus, ViewBuilder};
    pub(crate) use crate::report::csv::savings::BillingPeriod;
    pub(crate) use crate::report::csv::savings::encode_savings_csv;
    pub(crate) use crate::report::redaction::{RedactionPolicy, share_view};
    pub(crate) use crate::waste::wcontainers01::{
        CheckId, Classification, ContainersEvidence, PriceProvenance, SubjectKind,
    };
    pub(crate) use inventory_core::inventory::{
        AccountId, Kind, Region, ResourceId, ResourceKey,
    };
}

/// Convenience for constructing a canonical [`ResourceKey`] from string parts.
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
