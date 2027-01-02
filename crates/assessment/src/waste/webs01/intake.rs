use inventory_core::inventory::{AccountId, InventoryError, Kind, Region, ResourceId, ResourceKey};

use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ObservationInput, ReasonCode, ResourceScope,
};
use crate::evidence::view::{
    FindingResourceBinding, FindingView, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, SectionView, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{
    BillingPeriod, CurrencyCode, SavingsAmount, SavingsRecommendationInput,
};
use crate::waste::priced_consumer::priced_amount_micros;
use crate::waste::webs01::{
    CheckId, Classification, DependencyScope, NotAssessedReason, ResolvedRates, VolumeEvidence,
    classify,
};

#[must_use]
pub fn volume_subject_key(resource: &ResourceKey) -> Vec<u8> {
    resource.id.as_str().as_bytes().to_vec()
}

pub const UNATTACHED_RULE_ID: &[u8] = b"ebs.unattached_volume";
pub const STALE_IOPS_RULE_ID: &[u8] = b"ebs.detached_stale_provisioned_iops";
pub const RULE_VERSION: &[u8] = b"1";
pub const CANONICAL_VOLUME_EVIDENCE_SOURCE: &[u8] = b"ec2:DescribeVolumes";
pub const UNATTACHED_SECTION_ID: &str = "ebs.unattached_volume.current";
pub const STALE_IOPS_SECTION_ID: &str = "ebs.detached_stale_provisioned_iops.current";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckRule {
    pub check: CheckId,
    pub rule_id: &'static [u8],
}

pub const CHECK_RULES: [CheckRule; 2] = [
    CheckRule {
        check: CheckId::UnattachedVolume,
        rule_id: UNATTACHED_RULE_ID,
    },
    CheckRule {
        check: CheckId::DetachedStaleIops,
        rule_id: STALE_IOPS_RULE_ID,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Webs01Observation<'a> {
    pub check: CheckId,
    pub resource: &'a ResourceKey,
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
    pub volume: VolumeEvidence,
    pub rates: ResolvedRates,
}

impl Webs01Observation<'_> {
    fn rule_id(&self) -> &'static [u8] {
        match self.check {
            CheckId::UnattachedVolume => UNATTACHED_RULE_ID,
            CheckId::DetachedStaleIops => STALE_IOPS_RULE_ID,
        }
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Webs01IntakeError {
    #[error("classification is invalid; no claim can be recorded: {0}")]
    InvalidClassification(ClassificationInvalid),
    #[error("EBS observations require an AWS::EC2::Volume resource key")]
    UnsupportedResourceKind,
    #[error("EBS observations require canonical ec2:DescribeVolumes evidence")]
    UnsupportedEvidenceSource,
    #[error("one FindingLog intake cannot mix account or region scopes")]
    MixedResourceScope,
    #[error("observation rejected by finding log: {0}")]
    Fact(#[from] FactError),
    #[error("section rejected by view builder: {0}")]
    View(#[from] ViewError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ClassificationInvalid {
    #[error("a priced classification carries a non-positive savings amount")]
    NonPositivePricedAmount,
    #[error("a priced classification exceeds the evidence ledger's USD-micros range")]
    AmountOutOfRange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Webs01IntakeOutcome {
    Published,
    Duplicate,
    Replaced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Webs01Publication<'a> {
    observation: Webs01Observation<'a>,
    action: PublicationAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PublicationAction {
    Publish,
    Invalidate,
    Skip,
}

pub fn record_volume_observation<'a>(
    log: &mut FindingLog,
    observation: Webs01Observation<'a>,
) -> (
    Webs01Publication<'a>,
    Result<Webs01IntakeOutcome, Webs01IntakeError>,
) {
    let (action, result) = record_volume_observation_inner(log, &observation);
    (
        Webs01Publication {
            observation,
            action,
        },
        result,
    )
}

fn record_volume_observation_inner(
    log: &mut FindingLog,
    observation: &Webs01Observation<'_>,
) -> (
    PublicationAction,
    Result<Webs01IntakeOutcome, Webs01IntakeError>,
) {
    if observation.resource.kind.as_str() != "AWS::EC2::Volume" {
        return (
            PublicationAction::Skip,
            Err(Webs01IntakeError::UnsupportedResourceKind),
        );
    }
    if observation.evidence_source != CANONICAL_VOLUME_EVIDENCE_SOURCE {
        return (
            PublicationAction::Invalidate,
            Err(Webs01IntakeError::UnsupportedEvidenceSource),
        );
    }
    let previous_period = log
        .entries()
        .iter()
        .filter(|finding| {
            finding.rule_id() == observation.rule_id()
                && finding_matches_subject(
                    finding,
                    observation,
                    observation.resource.id.as_str().as_bytes(),
                )
        })
        .map(Finding::period)
        .max();
    let classification = classify(observation.check, observation.volume, observation.rates);
    let (coverage_class, reason_code, amount_basis) = match classification_evidence(&classification)
    {
        Ok(evidence) => evidence,
        Err(error) => {
            return (
                PublicationAction::Invalidate,
                Err(Webs01IntakeError::InvalidClassification(error)),
            );
        }
    };
    let subject_key = observation.resource.id.as_str().as_bytes();
    let context = match observation_context(observation) {
        Ok(context) => context,
        Err(error) => {
            return (PublicationAction::Invalidate, Err(error));
        }
    };

    let input = ObservationInput {
        rule_id: observation.rule_id(),
        rule_version: RULE_VERSION,
        subject_key,
        evidence_source: observation.evidence_source,
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        context,
        coverage_class,
        reason_code,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis,
    };
    let dedup = match log.record_observation(input) {
        Ok(dedup) => dedup,
        Err(error) => {
            return (
                PublicationAction::Invalidate,
                Err(Webs01IntakeError::Fact(error)),
            );
        }
    };
    match dedup {
        DedupOutcome::Added => {
            let outcome = if previous_period.is_some_and(|period| period < observation.period) {
                Webs01IntakeOutcome::Replaced
            } else {
                Webs01IntakeOutcome::Published
            };
            (PublicationAction::Publish, Ok(outcome))
        }
        DedupOutcome::Duplicate { .. } => {
            (PublicationAction::Skip, Ok(Webs01IntakeOutcome::Duplicate))
        }
        DedupOutcome::Replaced { .. } => (
            PublicationAction::Publish,
            Ok(Webs01IntakeOutcome::Replaced),
        ),
    }
}

fn observation_context(
    observation: &Webs01Observation<'_>,
) -> Result<EvidenceContext, Webs01IntakeError> {
    match observation.volume.scope {
        DependencyScope::Ec2DescribeVolumes => {
            let account = observation.resource.account.as_str();
            let region = observation.resource.region.as_str();
            let capacity = account
                .len()
                .checked_add(1)
                .and_then(|capacity| capacity.checked_add(region.len()))
                .ok_or(FactError::AllocationFailed)?;
            let mut scope_id = Vec::new();
            scope_id
                .try_reserve_exact(capacity)
                .map_err(|_| FactError::AllocationFailed)?;
            scope_id.extend_from_slice(account.as_bytes());
            scope_id.push(b'/');
            scope_id.extend_from_slice(region.as_bytes());
            EvidenceContext::known(Eligibility::Eligible, &scope_id)
                .map_err(Webs01IntakeError::Fact)
        }
        DependencyScope::Unknown => Ok(EvidenceContext::unknown_scope(Eligibility::Unknown)),
    }
}

pub fn publish_volume_sections<'a>(
    log: &'a FindingLog,
    builder: &mut ViewBuilder<'a>,
    publications: &[Webs01Publication<'a>],
) -> Result<(), Webs01IntakeError> {
    if let Some(first) = publications.first()
        && publications.iter().skip(1).any(|item| {
            item.observation.resource.account != first.observation.resource.account
                || item.observation.resource.region != first.observation.resource.region
        })
    {
        return Err(Webs01IntakeError::MixedResourceScope);
    }
    if publications
        .iter()
        .any(|item| has_mixed_resource_scope(builder, item.observation.resource))
    {
        return Err(Webs01IntakeError::MixedResourceScope);
    }
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let relevant: Vec<_> = publications
            .iter()
            .filter(|item| item.observation.check == check)
            .copied()
            .collect();
        if relevant.is_empty() {
            continue;
        }
        let section_id = match check {
            CheckId::UnattachedVolume => UNATTACHED_SECTION_ID,
            CheckId::DetachedStaleIops => STALE_IOPS_SECTION_ID,
        };
        publish_recorded_section(log, builder, section_id, &relevant)?;
    }
    Ok(())
}

fn publish_recorded_section<'a>(
    log: &'a FindingLog,
    builder: &mut ViewBuilder<'a>,
    section_id: &'a str,
    updates: &[Webs01Publication<'a>],
) -> Result<(), Webs01IntakeError> {
    let mut final_updates = Vec::new();
    final_updates
        .try_reserve(updates.len())
        .map_err(|_| ViewError::Allocation)?;
    for update in updates.iter().rev() {
        if update.action != PublicationAction::Skip
            && !final_updates.iter().any(|latest: &Webs01Publication<'a>| {
                latest.observation.resource == update.observation.resource
            })
        {
            final_updates.push(*update);
        }
    }
    final_updates.reverse();
    if final_updates.len() > crate::evidence::view::MAX_FINDINGS {
        return Err(ViewError::TooManyFindings.into());
    }
    if final_updates.is_empty() {
        return Ok(());
    }
    let changed = |finding: &Finding| {
        final_updates.iter().any(|update| {
            finding_matches_subject(
                finding,
                &update.observation,
                update.observation.resource.id.as_str().as_bytes(),
            )
        })
    };
    let mut updated_resources = Vec::new();
    updated_resources
        .try_reserve_exact(final_updates.len())
        .map_err(|_| ViewError::Allocation)?;
    updated_resources.extend(
        final_updates
            .iter()
            .map(|update| update.observation.resource),
    );
    updated_resources.sort_unstable();
    let unchanged = |resource: &ResourceKey| updated_resources.binary_search(&resource).is_err();
    let mut retained_observed_at_ms = 0;
    let mut accumulated = SectionAccumulator::default();
    if let Some(section) = builder.section(section_id) {
        retained_observed_at_ms = section.observed_at_ms();
        retain_section(
            &mut accumulated,
            section,
            final_updates.len(),
            &changed,
            &unchanged,
        )?;
    } else {
        accumulated
            .reserve(final_updates.len())
            .map_err(|_| ViewError::Allocation)?;
    }
    let mut observed_at_ms = 0;
    let mut fallback_observed_at_ms = 0;
    for update in &final_updates {
        let times = publish_update(log, &mut accumulated, update);
        observed_at_ms = observed_at_ms.max(times.finding);
        fallback_observed_at_ms = fallback_observed_at_ms.max(times.fallback);
    }
    if observed_at_ms == 0 {
        observed_at_ms = fallback_observed_at_ms;
    }
    observed_at_ms = observed_at_ms.max(retained_observed_at_ms);
    finish_section(builder, section_id, accumulated, observed_at_ms)
}

#[derive(Default)]
struct SectionAccumulator<'a> {
    findings: Vec<&'a Finding>,
    bindings: Vec<FindingResourceBinding<'a>>,
    resource_coverage: Vec<ResourceCoverageEvidence<'a>>,
    source_links: Vec<(&'a ResourceKey, &'a [u8])>,
}

impl<'a> SectionAccumulator<'a> {
    fn reserve(&mut self, capacity: usize) -> Result<(), std::collections::TryReserveError> {
        self.findings.try_reserve(capacity)?;
        self.bindings.try_reserve(capacity)?;
        self.resource_coverage.try_reserve(capacity)?;
        self.source_links.try_reserve(capacity)?;
        Ok(())
    }
}

fn retain_section<'a>(
    accumulated: &mut SectionAccumulator<'a>,
    section: &SectionView<'a>,
    update_count: usize,
    changed: &dyn Fn(&Finding) -> bool,
    unchanged: &dyn Fn(&ResourceKey) -> bool,
) -> Result<(), ViewError> {
    let finding_capacity = section
        .findings()
        .len()
        .checked_add(update_count)
        .ok_or(ViewError::Allocation)?;
    let coverage_capacity = section
        .resource_coverage()
        .len()
        .checked_add(update_count)
        .ok_or(ViewError::Allocation)?;
    let source_capacity = section
        .source_links()
        .len()
        .checked_add(update_count)
        .ok_or(ViewError::Allocation)?;
    accumulated
        .findings
        .try_reserve(finding_capacity)
        .map_err(|_| ViewError::Allocation)?;
    accumulated
        .bindings
        .try_reserve(finding_capacity)
        .map_err(|_| ViewError::Allocation)?;
    accumulated
        .resource_coverage
        .try_reserve(coverage_capacity)
        .map_err(|_| ViewError::Allocation)?;
    accumulated
        .source_links
        .try_reserve(source_capacity)
        .map_err(|_| ViewError::Allocation)?;
    for view in section.findings() {
        let finding = view.finding();
        if changed(finding) {
            continue;
        }
        accumulated.findings.push(finding);
        accumulated
            .bindings
            .push(FindingResourceBinding::new(finding, view.resource()));
    }
    accumulated.source_links.extend(
        section
            .source_links()
            .iter()
            .filter(|link| unchanged(link.resource()))
            .map(|link| (link.resource(), link.evidence_source())),
    );
    accumulated.resource_coverage.extend(
        section
            .resource_coverage()
            .iter()
            .copied()
            .filter(|coverage| unchanged(coverage.resource())),
    );
    Ok(())
}

#[derive(Clone, Copy, Default)]
struct ObservedTimes {
    finding: u64,
    fallback: u64,
}

fn publish_update<'a>(
    log: &'a FindingLog,
    accumulated: &mut SectionAccumulator<'a>,
    update: &Webs01Publication<'a>,
) -> ObservedTimes {
    let observation = update.observation;
    if update.action == PublicationAction::Invalidate {
        accumulated
            .resource_coverage
            .push(ResourceCoverageEvidence::new(
                observation.resource,
                Eligibility::Unknown,
                false,
                CANONICAL_VOLUME_EVIDENCE_SOURCE,
            ));
        accumulated
            .source_links
            .push((observation.resource, CANONICAL_VOLUME_EVIDENCE_SOURCE));
        return ObservedTimes {
            finding: 0,
            fallback: observation.observed_at_ms,
        };
    }
    let subject_key = observation.resource.id.as_str().as_bytes();
    let finding = log
        .entries()
        .iter()
        .filter(|finding| finding_matches_subject(finding, &observation, subject_key))
        .max_by_key(|finding| (finding.period(), finding.envelope().observed_at_ms()));
    let Some(present_finding) = finding else {
        let (eligibility, observed) = match observation.volume.scope {
            DependencyScope::Ec2DescribeVolumes => (Eligibility::Eligible, true),
            DependencyScope::Unknown => (Eligibility::Unknown, false),
        };
        accumulated
            .resource_coverage
            .push(ResourceCoverageEvidence::new(
                observation.resource,
                eligibility,
                observed,
                observation.evidence_source,
            ));
        accumulated
            .source_links
            .push((observation.resource, observation.evidence_source));
        return ObservedTimes {
            finding: 0,
            fallback: observation.observed_at_ms,
        };
    };
    accumulated.findings.push(present_finding);
    accumulated.bindings.push(FindingResourceBinding::new(
        present_finding,
        observation.resource,
    ));
    accumulated
        .source_links
        .push((observation.resource, present_finding.evidence_source()));
    let context = present_finding.selected_context();
    accumulated
        .resource_coverage
        .push(ResourceCoverageEvidence::new(
            observation.resource,
            context.eligibility(),
            !matches!(context.scope(), ResourceScope::Unknown),
            present_finding.evidence_source(),
        ));
    ObservedTimes {
        finding: present_finding.envelope().observed_at_ms(),
        fallback: 0,
    }
}

fn finish_section<'a>(
    builder: &mut ViewBuilder<'a>,
    section_id: &'a str,
    accumulated: SectionAccumulator<'a>,
    observed_at_ms: u64,
) -> Result<(), Webs01IntakeError> {
    let SectionAccumulator {
        findings,
        bindings,
        resource_coverage,
        source_links,
    } = accumulated;
    let unknown_coverage = resource_coverage
        .iter()
        .any(|coverage| coverage.eligibility() == Eligibility::Unknown);
    let evidence_complete = !resource_coverage.is_empty()
        && findings
            .iter()
            .all(|finding| finding.envelope().coverage_class() == CoverageClass::Fresh)
        && resource_coverage
            .iter()
            .all(|coverage| coverage.observed() && coverage.eligibility() != Eligibility::Unknown);
    let status = if resource_coverage.is_empty() {
        SectionStatus::Unavailable
    } else if evidence_complete {
        SectionStatus::Complete
    } else {
        SectionStatus::Partial
    };
    let (eligible_resources, default_resources, expected_scopes) =
        section_denominators(&resource_coverage, unknown_coverage)?;
    let inner_status = if resource_coverage.is_empty()
        || (findings.is_empty()
            && resource_coverage.iter().all(|coverage| {
                coverage.eligibility() == Eligibility::Unknown && !coverage.observed()
            })) {
        SectionStatus::Unavailable
    } else {
        status
    };
    let build_input = || SectionInput {
        id: section_id,
        status: inner_status,
        findings: &findings,
        eligible_resources,
        default_resources,
        resource_coverage: &resource_coverage,
        expected_scopes,
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms,
    };
    match builder.replace_section_with_finding_resources(build_input(), &bindings) {
        Ok(()) => Ok(()),
        Err(ViewError::SectionNotFound) => {
            builder.add_section_with_finding_resources(build_input(), &bindings)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

fn section_denominators(
    coverage: &[ResourceCoverageEvidence<'_>],
    unknown: bool,
) -> Result<(ResourceDenominator, ResourceDenominator, ScopeDenominator), ViewError> {
    if unknown {
        return Ok((
            ResourceDenominator::Unknown,
            ResourceDenominator::Unknown,
            ScopeDenominator::Unknown,
        ));
    }
    let eligible = coverage
        .iter()
        .filter(|item| item.eligibility() == Eligibility::Eligible)
        .count();
    let observed = coverage
        .iter()
        .filter(|item| item.eligibility() == Eligibility::Eligible && item.observed())
        .count();
    let defaults = coverage
        .iter()
        .filter(|item| item.eligibility() == Eligibility::DefaultResource)
        .count();
    let observed_defaults = coverage
        .iter()
        .filter(|item| item.eligibility() == Eligibility::DefaultResource && item.observed())
        .count();
    Ok((
        ResourceDenominator::Known {
            eligible: u32::try_from(eligible).map_err(|_| ViewError::InvalidDenominator)?,
            observed: u32::try_from(observed).map_err(|_| ViewError::InvalidDenominator)?,
        },
        ResourceDenominator::Known {
            eligible: u32::try_from(defaults).map_err(|_| ViewError::InvalidDenominator)?,
            observed: u32::try_from(observed_defaults)
                .map_err(|_| ViewError::InvalidDenominator)?,
        },
        ScopeDenominator::Known { expected: 0 },
    ))
}

fn classification_evidence(
    classification: &Classification,
) -> Result<(CoverageClass, ReasonCode, AmountBasis), ClassificationInvalid> {
    match classification {
        Classification::Priced {
            monthly_savings, ..
        } if *monthly_savings > 0 => {
            let usd_micros = u64::try_from(*monthly_savings)
                .map_err(|_| ClassificationInvalid::AmountOutOfRange)?;
            Ok((
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros },
            ))
        }
        Classification::Priced { .. } => Err(ClassificationInvalid::NonPositivePricedAmount),
        Classification::BelowThreshold { .. } => Ok((
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        )),
        Classification::NotEligible | Classification::Protected => Ok((
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        )),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope) => Ok((
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Incremental { usd_micros: 0 },
        )),
        Classification::NotAssessed(
            NotAssessedReason::StateUnknown | NotAssessedReason::ConflictingEvidence,
        ) => Ok((
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Uncertain { usd_micros: 0 },
        )),
        Classification::NotAssessed(
            NotAssessedReason::MissingObservationInterval
            | NotAssessedReason::InvalidQuantity
            | NotAssessedReason::MissingStorageRate
            | NotAssessedReason::MissingIopsRate
            | NotAssessedReason::MissingProvisionedIops
            | NotAssessedReason::MissingVolumeType
            | NotAssessedReason::InvalidRate
            | NotAssessedReason::ArithmeticOverflow,
        ) => Ok((
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        )),
    }
}

fn has_mixed_resource_scope(builder: &ViewBuilder<'_>, resource: &ResourceKey) -> bool {
    [UNATTACHED_SECTION_ID, STALE_IOPS_SECTION_ID]
        .into_iter()
        .filter_map(|section_id| builder.section(section_id))
        .flat_map(|section| {
            section
                .findings()
                .iter()
                .map(|finding| finding.resource())
                .chain(
                    section
                        .resource_coverage()
                        .iter()
                        .map(|item| item.resource()),
                )
        })
        .any(|existing| existing.account != resource.account || existing.region != resource.region)
}

fn finding_matches_subject(
    finding: &Finding,
    observation: &Webs01Observation<'_>,
    subject_key: &[u8],
) -> bool {
    finding.subject_key() == subject_key
        && finding.rule_id() == observation.rule_id()
        && finding.rule_version() == RULE_VERSION
        && match finding.envelope().context().scope() {
            ResourceScope::Known(scope) => {
                let account = observation.resource.account.as_str().as_bytes();
                let region = observation.resource.region.as_str().as_bytes();
                scope
                    .as_bytes()
                    .strip_prefix(account)
                    .and_then(|remaining| remaining.strip_prefix(b"/"))
                    == Some(region)
            }
            ResourceScope::Unknown => true,
        }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Webs01ProjectionError {
    #[error("current section is not published; no recommendation is current")]
    SectionNotCurrent,
    #[error("current section carries no finding for the bound rule/subject identity")]
    IdentityNotBound,
    #[error("finding carries no priced amount; no savings claim is made")]
    NoPricedAmount,
    #[error("EBS savings are represented in USD micros; only USD can be projected")]
    UnsupportedCurrency,
    #[error("EBS classifier amounts are monthly; only monthly savings can be projected")]
    UnsupportedBillingPeriod,
    #[error("savings amount text allocation failed")]
    Allocation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Webs01FindingIdentity<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub resource: &'a ResourceKey,
    pub period: u64,
}

impl Webs01FindingIdentity<'_> {
    pub fn stable_digest_of(
        &self,
        evidence_source: &[u8],
    ) -> Result<[u8; crate::evidence::fact::STABLE_ID_BYTES], FactError> {
        crate::evidence::fact::stable_digest(
            self.rule_id,
            self.rule_version,
            self.resource.id.as_str().as_bytes(),
            evidence_source,
        )
    }

    fn matches(&self, finding: &Finding) -> bool {
        finding.rule_id() == self.rule_id
            && finding.rule_version() == self.rule_version
            && finding.period() == self.period
            && finding.subject_key() == self.resource.id.as_str().as_bytes()
            && matches!(
                finding.envelope().context().scope(),
                ResourceScope::Known(_)
            )
            && finding.envelope().context().eligibility() == Eligibility::Eligible
    }
}

#[derive(Debug, PartialEq)]
pub struct Webs01SavingsRecommendation<'finding> {
    finding: FindingView<'finding>,
    amount: String,
    currency: CurrencyCode<'static>,
    billing_period: BillingPeriod,
}

impl<'owner, 'finding> Webs01SavingsRecommendation<'finding> {
    pub fn input(&'owner self) -> Result<SavingsRecommendationInput<'owner>, Webs01ProjectionError>
    where
        'finding: 'owner,
    {
        SavingsRecommendationInput::new(
            self.finding,
            Some(&self.amount),
            self.currency.as_str(),
            self.billing_period,
        )
        .map_err(|_| Webs01ProjectionError::NoPricedAmount)
    }

    #[must_use]
    pub fn amount(&self) -> Option<SavingsAmount<'_>> {
        SavingsAmount::new(&self.amount).ok()
    }

    #[must_use]
    pub fn currency(&self) -> CurrencyCode<'static> {
        self.currency
    }

    #[must_use]
    pub fn billing_period(&self) -> BillingPeriod {
        self.billing_period
    }

    #[must_use]
    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    #[must_use]
    pub fn finding_id(&self) -> crate::evidence::fact::StableId {
        self.finding.stable_id()
    }
}

pub fn current_savings_recommendation<'a>(
    builder: &ViewBuilder<'a>,
    identity: &Webs01FindingIdentity<'_>,
    section_id: &str,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<Webs01SavingsRecommendation<'a>, Webs01ProjectionError> {
    let section = builder
        .section(section_id)
        .filter(|section| section.status() != SectionStatus::Unavailable)
        .ok_or(Webs01ProjectionError::SectionNotCurrent)?;
    if section.status() != SectionStatus::Complete
        && section.findings().iter().any(|finding| {
            finding.resource() == identity.resource
                && finding.finding().envelope().coverage_class() != CoverageClass::Fresh
        })
    {
        return Err(Webs01ProjectionError::SectionNotCurrent);
    }
    recommendation_from_findings(section.findings(), identity, currency, billing_period)
}

fn recommendation_from_findings<'a>(
    findings: &[FindingView<'a>],
    identity: &Webs01FindingIdentity<'_>,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<Webs01SavingsRecommendation<'a>, Webs01ProjectionError> {
    let finding = *findings
        .iter()
        .find(|finding| {
            finding.resource() == identity.resource && identity.matches(finding.finding())
        })
        .ok_or(Webs01ProjectionError::IdentityNotBound)?;
    let amount =
        priced_amount_micros(finding.finding()).ok_or(Webs01ProjectionError::NoPricedAmount)?;
    if currency != "USD" {
        return Err(Webs01ProjectionError::UnsupportedCurrency);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(Webs01ProjectionError::UnsupportedBillingPeriod);
    }
    let resolved_amount = decimal_string(amount)?;
    let currency =
        CurrencyCode::new("USD").map_err(|_| Webs01ProjectionError::UnsupportedCurrency)?;
    Ok(Webs01SavingsRecommendation {
        finding,
        amount: resolved_amount,
        currency,
        billing_period,
    })
}

#[cfg(test)]
mod amount_tests {
    use super::decimal_string;

    #[test]
    fn usd_micros_render_as_exact_decimal_usd_without_float_rounding() {
        assert_eq!(decimal_string(0).unwrap(), "0.00");
        assert_eq!(decimal_string(1).unwrap(), "0.000001");
        assert_eq!(decimal_string(100_001).unwrap(), "0.100001");
        assert_eq!(decimal_string(1_000_000).unwrap(), "1.00");
        assert_eq!(decimal_string(u64::MAX).unwrap(), "18446744073709.551615");
    }
}

fn decimal_string(value: u64) -> Result<String, Webs01ProjectionError> {
    use crate::waste::decimal::{Style, write_micros};

    const MAX_USD_TEXT_BYTES: usize = 21;
    let mut text = String::new();
    text.try_reserve_exact(MAX_USD_TEXT_BYTES)
        .map_err(|_| Webs01ProjectionError::Allocation)?;
    write_micros(&mut text, i128::from(value), Style::WholeCents)
        .map_err(|_| Webs01ProjectionError::Allocation)?;
    Ok(text)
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
