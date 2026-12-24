//! webs01 shared intake — evidence-to-savings adapter for the EBS waste
//! checks.
//!
//! Sole common path from EC2 volume observations to publishable savings
//! recommendations, mirroring the `wbackup02` shared-intake contract:
//! observations enter through the canonical ledger [`FindingLog::record_`]
//! `observation`] keyed on a canonical [`ResourceKey`] subject and evidence
//! source, then one section is built with [`ViewBuilder`] (add on first
//! publish, replace afterwards). The projection reads only the CURRENT
//! published section for a bound [`Webs01FindingIdentity`] — never a
//! historical finding — and emits an owned [`Webs01SavingsRecommendation`] carrying the
//! finding's own stable id, provenance, period and exact USD amount. Its
//! [`Webs01SavingsRecommendation::input`] borrows the amount for report encoding while the
//! owner remains alive.
//!
//! The adapter invokes the deterministic classifier on each supplied volume
//! observation and rates. Priced monthly savings are checked into USD micros;
//! known no-waste outcomes use a known-zero basis, while insufficient evidence
//! uses absent basis and no coverage. An invalid record invalidates its subject's
//! current finding before returning, preventing an earlier price from staying current.
//!
//! Stable IDs: `ebs.unattached_volume`, `ebs.detached_stale_provisioned_iops` —
//! these are the stable check IDs emitted by this module's classifier.

use inventory_core::inventory::{AccountId, InventoryError, Kind, Region, ResourceId, ResourceKey};

use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ObservationInput, ReasonCode, ResourceScope,
};
use crate::evidence::view::{
    FindingResourceBinding, FindingView, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{
    BillingPeriod, CurrencyCode, SavingsAmount, SavingsRecommendationInput,
};
use crate::waste::webs01::{
    CheckId, Classification, DependencyScope, NotAssessedReason, ResolvedRates, VolumeEvidence,
    classify,
};

/// The subject key required by the inventory findings contract.
pub fn volume_subject_key(resource: &ResourceKey) -> Vec<u8> {
    resource.id.as_str().as_bytes().to_vec()
}

/// Stable check IDs served by this adapter, in [`CHECK_RULES`] order.
pub const UNATTACHED_RULE_ID: &[u8] = b"ebs.unattached_volume";
pub const STALE_IOPS_RULE_ID: &[u8] = b"ebs.detached_stale_provisioned_iops";
pub const RULE_VERSION: &[u8] = b"1";
pub const CANONICAL_VOLUME_EVIDENCE_SOURCE: &[u8] = b"ec2:DescribeVolumes";
pub const UNATTACHED_SECTION_ID: &str = "ebs.unattached_volume.current";
pub const STALE_IOPS_SECTION_ID: &str = "ebs.detached_stale_provisioned_iops.current";

/// One rule entry of the adapter: the stable rule id and the classifier
/// check it projects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckRule {
    pub check: CheckId,
    pub rule_id: &'static [u8],
}

/// The adapter's rules, one per webs01 stable ID.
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

/// Evidence for one volume at one period and check. The adapter always derives
/// the resulting classification and savings from these inputs itself.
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

/// Errors surfaced by the shared intake adapter. It owns the originating view
/// error, so callers can inspect the first failed section publication.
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

/// A classification that must never be priced and can never be recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ClassificationInvalid {
    #[error("a priced classification carries a non-positive savings amount")]
    NonPositivePricedAmount,
    #[error("a priced classification exceeds the evidence ledger's USD-micros range")]
    AmountOutOfRange,
}

/// Outcome of one intake turn for one subject/check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Webs01IntakeOutcome {
    /// First observation for this subject/check/period; section published.
    Published,
    /// Identical re-observation; never republishes or rebuilds a view. A new
    /// valid observation is required to recover after denial or view loss.
    Duplicate,
    /// Newer observation superseded the prior one; section replaced and the
    /// previous one retired to history as unavailable.
    Replaced,
}

/// Section work deferred until all observations have been appended to the ledger.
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

/// Classify and record one volume. The returned publication is applied only
/// after every ledger mutation is complete, so the view never keeps the ledger
/// mutably borrowed between observations.
pub fn record_volume_observation<'a>(
    log: &mut FindingLog,
    observation: Webs01Observation<'a>,
) -> (
    Webs01Publication<'a>,
    Result<Webs01IntakeOutcome, Webs01IntakeError>,
) {
    let (action, result) = record_volume_observation_inner(log, observation);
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
    observation: Webs01Observation<'_>,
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
    let (coverage_class, reason_code, amount_basis) = match classification_evidence(classification)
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
    let context_result = match observation.volume.scope {
        DependencyScope::Ec2DescribeVolumes => {
            let account = observation.resource.account.as_str();
            let region = observation.resource.region.as_str();
            let scope_id = account
                .len()
                .checked_add(1)
                .and_then(|capacity| capacity.checked_add(region.len()))
                .ok_or(FactError::AllocationFailed)
                .and_then(|capacity| {
                    let mut scope_id = Vec::new();
                    scope_id
                        .try_reserve_exact(capacity)
                        .map_err(|_| FactError::AllocationFailed)?;
                    scope_id.extend_from_slice(account.as_bytes());
                    scope_id.push(b'/');
                    scope_id.extend_from_slice(region.as_bytes());
                    Ok(scope_id)
                });
            scope_id.and_then(|scope_id| EvidenceContext::known(Eligibility::Eligible, &scope_id))
        }
        DependencyScope::Unknown => Ok(EvidenceContext::unknown_scope(Eligibility::Unknown)),
    };
    let context = match context_result {
        Ok(context) => context,
        Err(error) => {
            return (
                PublicationAction::Invalidate,
                Err(Webs01IntakeError::Fact(error)),
            );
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

/// Publish the collected ledger updates once all recording is complete.
pub fn publish_volume_sections<'a>(
    log: &'a FindingLog,
    builder: &mut ViewBuilder<'a>,
    publications: &[Webs01Publication<'a>],
) -> Result<(), Webs01IntakeError> {
    if let Some(first) = publications.first() {
        if publications.iter().skip(1).any(|item| {
            item.observation.resource.account != first.observation.resource.account
                || item.observation.resource.region != first.observation.resource.region
        }) {
            return Err(Webs01IntakeError::MixedResourceScope);
        }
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
            && !final_updates
                .iter()
                .any(|latest: &Webs01Publication<'a>| {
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
                update.observation,
                update.observation.resource.id.as_str().as_bytes(),
            )
        })
    };
    let mut findings = Vec::new();
    let mut bindings = Vec::new();
    let mut resource_coverage = Vec::new();
    let mut source_links = Vec::new();
    if let Some(section) = builder.section(section_id) {
        let finding_capacity = section
            .findings()
            .len()
            .checked_add(final_updates.len())
            .ok_or(ViewError::Allocation)?;
        let coverage_capacity = section
            .resource_coverage()
            .len()
            .checked_add(final_updates.len())
            .ok_or(ViewError::Allocation)?;
        let source_capacity = section
            .source_links()
            .len()
            .checked_add(final_updates.len())
            .ok_or(ViewError::Allocation)?;
        findings
            .try_reserve(finding_capacity)
            .map_err(|_| ViewError::Allocation)?;
        bindings
            .try_reserve(finding_capacity)
            .map_err(|_| ViewError::Allocation)?;
        resource_coverage
            .try_reserve(coverage_capacity)
            .map_err(|_| ViewError::Allocation)?;
        source_links
            .try_reserve(source_capacity)
            .map_err(|_| ViewError::Allocation)?;
        for view in section.findings() {
            let finding = view.finding();
            if changed(finding) {
                continue;
            }
            findings.push(finding);
            bindings.push(FindingResourceBinding::new(finding, view.resource()));
            source_links.push((view.resource(), finding.evidence_source()));
        }
        resource_coverage.extend(
            section
                .resource_coverage()
                .iter()
                .copied()
                .filter(|coverage| {
                    !final_updates
                        .iter()
                        .any(|update| update.observation.resource == coverage.resource())
                }),
        );
    } else {
        let capacity = final_updates.len();
        findings
            .try_reserve(capacity)
            .map_err(|_| ViewError::Allocation)?;
        bindings
            .try_reserve(capacity)
            .map_err(|_| ViewError::Allocation)?;
        resource_coverage
            .try_reserve(capacity)
            .map_err(|_| ViewError::Allocation)?;
        source_links
            .try_reserve(capacity)
            .map_err(|_| ViewError::Allocation)?;
    }
    let mut observed_at_ms = 0;
    for update in &final_updates {
        let observation = update.observation;
        if update.action == PublicationAction::Invalidate {
            resource_coverage.push(ResourceCoverageEvidence::new(
                observation.resource,
                Eligibility::Unknown,
                false,
                CANONICAL_VOLUME_EVIDENCE_SOURCE,
            ));
            source_links.push((observation.resource, CANONICAL_VOLUME_EVIDENCE_SOURCE));
            observed_at_ms = observed_at_ms.max(observation.observed_at_ms);
            continue;
        }
        let subject_key = observation.resource.id.as_str().as_bytes();
        let finding = log
            .entries()
            .iter()
            .filter(|finding| finding_matches_subject(finding, observation, subject_key))
            .max_by_key(|finding| (finding.period(), finding.envelope().observed_at_ms()));
        if finding.is_none() {
            let (eligibility, observed) = match observation.volume.scope {
                DependencyScope::Ec2DescribeVolumes => (Eligibility::Eligible, true),
                DependencyScope::Unknown => (Eligibility::Unknown, false),
            };
            resource_coverage.push(ResourceCoverageEvidence::new(
                observation.resource,
                eligibility,
                observed,
                observation.evidence_source,
            ));
            source_links.push((observation.resource, observation.evidence_source));
            observed_at_ms = observed_at_ms.max(observation.observed_at_ms);
            continue;
        }
        if let Some(finding) = finding {
            findings.push(finding);
            bindings.push(FindingResourceBinding::new(finding, observation.resource));
            source_links.push((observation.resource, finding.evidence_source()));
            let context = finding.selected_context();
            resource_coverage.push(ResourceCoverageEvidence::new(
                observation.resource,
                context.eligibility(),
                !matches!(context.scope(), ResourceScope::Unknown),
                finding.evidence_source(),
            ));
            observed_at_ms = observed_at_ms.max(finding.envelope().observed_at_ms());
        }
    }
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
    let status = if resource_coverage.is_empty()
        || (findings.is_empty()
            && resource_coverage.iter().all(|coverage| {
                coverage.eligibility() == Eligibility::Unknown && !coverage.observed()
            })) {
        SectionStatus::Unavailable
    } else {
        status
    };
    let input = SectionInput {
        id: section_id,
        status,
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
    match builder.replace_section_with_finding_resources(input, &bindings) {
        Ok(()) => Ok(()),
        Err(ViewError::SectionNotFound) => {
            let input = SectionInput {
                id: section_id,
                status,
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
            builder.add_section_with_finding_resources(input, &bindings)?;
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

/// Convert a completed classifier result into ledger semantics. Insufficient
/// evidence uses absent basis with no coverage; zero is reserved for a
/// positive assessment that establishes no savings.
fn classification_evidence(
    classification: Classification,
) -> Result<(CoverageClass, ReasonCode, AmountBasis), ClassificationInvalid> {
    match classification {
        Classification::Priced {
            monthly_savings, ..
        } if monthly_savings > 0 => {
            let usd_micros = u64::try_from(monthly_savings)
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
        Classification::NotEligible => Ok((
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
        .flat_map(|section| section.findings())
        .any(|finding| {
            finding.resource().account != resource.account
                || finding.resource().region != resource.region
        })
}

fn invalidate_after_rejection<'a>(
    builder: &mut ViewBuilder<'a>,
    observation: Webs01Observation<'a>,
    section_id: &'a str,
    cause: Webs01IntakeError,
) -> Result<Webs01IntakeOutcome, Webs01IntakeError> {
    match invalidate_subject_section(builder, observation, section_id) {
        Ok(()) => Err(cause),
        Err(error) => Err(error),
    }
}

fn invalidate_subject_section<'a>(
    builder: &mut ViewBuilder<'a>,
    observation: Webs01Observation<'a>,
    section_id: &'a str,
) -> Result<(), Webs01IntakeError> {
    replace_section_preserving_other_subjects(builder, observation, section_id, &[], false)
}

fn finding_matches_subject(
    finding: &Finding,
    observation: Webs01Observation<'_>,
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

/// Retire superseded findings for the observation's subject, retaining other
/// subjects' findings and their evidence. Rejection retires the rejected subject only.
fn replace_section_preserving_other_subjects<'a>(
    builder: &mut ViewBuilder<'a>,
    observation: Webs01Observation<'a>,
    section_id: &'a str,
    current_findings: &[&'a Finding],
    publish_current: bool,
) -> Result<(), Webs01IntakeError> {
    let subject_key = observation.resource.id.as_str().as_bytes();
    let mut findings = Vec::new();
    let mut bindings = Vec::new();
    let mut resource_coverage = Vec::new();
    let mut source_links = Vec::new();
    let published = if publish_current {
        current_findings.first().copied()
    } else {
        None
    };

    if let Some(section) = builder.section(section_id) {
        for view in section.findings() {
            let finding = view.finding();
            if finding_matches_subject(finding, observation, subject_key) {
                continue;
            }
            findings.push(finding);
            bindings.push(FindingResourceBinding::new(finding, view.resource()));
            source_links.push((view.resource(), finding.evidence_source()));
        }
        resource_coverage.extend(
            section
                .resource_coverage()
                .iter()
                .filter(|coverage| coverage.resource() != observation.resource)
                .copied(),
        );
    }

    if publish_current {
        for finding in current_findings {
            findings.push(*finding);
            bindings.push(FindingResourceBinding::new(finding, observation.resource));
            source_links.push((observation.resource, finding.evidence_source()));
        }
        if let Some(finding) = published {
            let context = finding.selected_context();
            resource_coverage.push(ResourceCoverageEvidence::new(
                observation.resource,
                context.eligibility(),
                !matches!(context.scope(), ResourceScope::Unknown),
                finding.evidence_source(),
            ));
        }
    } else {
        resource_coverage.push(ResourceCoverageEvidence::new(
            observation.resource,
            Eligibility::Unknown,
            false,
            CANONICAL_VOLUME_EVIDENCE_SOURCE,
        ));
    }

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
    let (eligible_resources, default_resources, expected_scopes) = if unknown_coverage {
        (
            ResourceDenominator::Unknown,
            ResourceDenominator::Unknown,
            ScopeDenominator::Unknown,
        )
    } else {
        let eligible = resource_coverage
            .iter()
            .filter(|coverage| coverage.eligibility() == Eligibility::Eligible)
            .count();
        let observed = resource_coverage
            .iter()
            .filter(|coverage| {
                coverage.eligibility() == Eligibility::Eligible && coverage.observed()
            })
            .count();
        let defaults = resource_coverage
            .iter()
            .filter(|coverage| coverage.eligibility() == Eligibility::DefaultResource)
            .count();
        let observed_defaults = resource_coverage
            .iter()
            .filter(|coverage| {
                coverage.eligibility() == Eligibility::DefaultResource && coverage.observed()
            })
            .count();
        (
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
        )
    };
    let input = SectionInput {
        id: section_id,
        status,
        findings: &findings,
        eligible_resources,
        default_resources,
        resource_coverage: &resource_coverage,
        expected_scopes,
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: published.map_or(observation.observed_at_ms, |finding| {
            finding.envelope().observed_at_ms()
        }),
    };
    match builder.replace_section_with_finding_resources(input, &bindings) {
        Ok(()) => Ok(()),
        Err(ViewError::SectionNotFound) => {
            let input = SectionInput {
                id: section_id,
                status,
                findings: &findings,
                eligible_resources,
                default_resources,
                resource_coverage: &resource_coverage,
                expected_scopes,
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms: published.map_or(observation.observed_at_ms, |finding| {
                    finding.envelope().observed_at_ms()
                }),
            };
            builder.add_section_with_finding_resources(input, &bindings)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

/// Publish the latest ledger snapshot for the subject without erasing other
/// current subjects from the fixed section.
fn publish_section<'a>(
    log: &'a FindingLog,
    builder: &mut ViewBuilder<'a>,
    observation: Webs01Observation<'a>,
    section_id: &'a str,
) -> Result<(), Webs01IntakeError> {
    let subject_key = observation.resource.id.as_str().as_bytes();
    let latest = log
        .entries()
        .iter()
        .filter(|finding| finding_matches_subject(finding, observation, subject_key))
        .max_by_key(|finding| (finding.period(), finding.envelope().observed_at_ms()));
    let findings: Vec<&Finding> = latest.into_iter().collect();
    replace_section_preserving_other_subjects(builder, observation, section_id, &findings, true)
}

/// Projection error for savings input construction.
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

/// The exact current finding identity a section/projection serves: one rule
/// (id + version) for one subject (resource key) at one period. Sections and
/// recommendations bind to this identity, never to an arbitrary first entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Webs01FindingIdentity<'a> {
    pub rule_id: &'a [u8],
    pub rule_version: &'a [u8],
    pub resource: &'a ResourceKey,
    pub period: u64,
}

impl Webs01FindingIdentity<'_> {
    /// The ledger's stable digest for exactly this rule/subject/source triple.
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

/// Extract a priced monthly amount only from a fully assessed finding: fresh
/// coverage, no review reason, eligible, known scope, gross basis.
fn priced_amount_micros(finding: &Finding) -> Option<u64> {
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

/// Owned savings recommendation projected from one current and exactly bound
/// finding. Call [`Self::input`] to borrow the report input while this owner
/// remains alive. The formatted amount is kept here because the generic report
/// input borrows its amount text.
#[derive(Debug, PartialEq)]
pub struct Webs01SavingsRecommendation<'finding> {
    finding: FindingView<'finding>,
    amount: String,
    currency: CurrencyCode<'static>,
    billing_period: BillingPeriod,
}

impl<'owner, 'finding> Webs01SavingsRecommendation<'finding> {
    /// Borrow a report recommendation backed by this value's formatted amount.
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

    pub fn amount(&self) -> Option<SavingsAmount<'_>> {
        SavingsAmount::new(&self.amount).ok()
    }

    pub fn currency(&self) -> CurrencyCode<'static> {
        self.currency
    }

    pub fn billing_period(&self) -> BillingPeriod {
        self.billing_period
    }

    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    pub fn finding_id(&self) -> crate::evidence::fact::StableId {
        self.finding.stable_id()
    }
}

/// Savings recommendation built ONLY from the current published section for
/// exactly one bound [`Webs01FindingIdentity`]. The section is filtered to the
/// matching rule id/version, subject, period and known-eligible scope. Only
/// USD/monthly can be projected. This never falls back to a historical finding.
pub fn current_savings_recommendation<'a>(
    builder: &ViewBuilder<'a>,
    identity: &Webs01FindingIdentity<'_>,
    section_id: &str,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<Webs01SavingsRecommendation<'a>, Webs01ProjectionError> {
    if currency != "USD" {
        return Err(Webs01ProjectionError::UnsupportedCurrency);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(Webs01ProjectionError::UnsupportedBillingPeriod);
    }
    let section = builder
        .section(section_id)
        .filter(|section| section.status() == SectionStatus::Complete)
        .ok_or(Webs01ProjectionError::SectionNotCurrent)?;
    recommendation_from_findings(section.findings(), identity, billing_period)
}

fn recommendation_from_findings<'a>(
    findings: &[FindingView<'a>],
    identity: &Webs01FindingIdentity<'_>,
    billing_period: BillingPeriod,
) -> Result<Webs01SavingsRecommendation<'a>, Webs01ProjectionError> {
    let finding = *findings
        .iter()
        .find(|finding| identity.matches(finding.finding()))
        .ok_or(Webs01ProjectionError::IdentityNotBound)?;
    let amount =
        priced_amount_micros(finding.finding()).ok_or(Webs01ProjectionError::NoPricedAmount)?;
    let amount = decimal_string(amount)?;
    let currency =
        CurrencyCode::new("USD").map_err(|_| Webs01ProjectionError::UnsupportedCurrency)?;
    Ok(Webs01SavingsRecommendation {
        finding,
        amount,
        currency,
        billing_period,
    })
}

/// Bounded decimal rendering of non-negative USD micros as USD, without
/// floating-point arithmetic. Whole-dollar values retain two fractional zeroes;
/// other values preserve all six micro-dollar digits.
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
    use std::fmt::Write as _;

    const MICRODOLLARS_PER_DOLLAR: u64 = 1_000_000;
    const MAX_USD_TEXT_BYTES: usize = 21;
    let whole = value / MICRODOLLARS_PER_DOLLAR;
    let fraction = value % MICRODOLLARS_PER_DOLLAR;
    let mut text = String::new();
    text.try_reserve_exact(MAX_USD_TEXT_BYTES)
        .map_err(|_| Webs01ProjectionError::Allocation)?;
    let formatted = if fraction == 0 {
        write!(&mut text, "{whole}.00")
    } else {
        write!(&mut text, "{whole}.{fraction:06}")
    };
    formatted.map_err(|_| Webs01ProjectionError::Allocation)?;
    Ok(text)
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
