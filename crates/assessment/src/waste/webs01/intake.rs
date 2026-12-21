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
//! Stable IDs: `webs01.unattached_volume`, `webs01.detached_stale_iops` —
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

/// Canonical subject key: the volume's resource key, byte-encoded with NUL
/// field separators. Bounded by the underlying key field limits; the ledger
/// rejects longer keys fail-closed.
pub fn volume_subject_key(resource: &ResourceKey) -> Vec<u8> {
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

/// Stable check IDs served by this adapter, in [`CHECK_RULES`] order.
pub const UNATTACHED_RULE_ID: &[u8] = b"webs01.unattached_volume";
pub const STALE_IOPS_RULE_ID: &[u8] = b"webs01.detached_stale_iops";
pub const RULE_VERSION: &[u8] = b"1";
pub const CANONICAL_VOLUME_EVIDENCE_SOURCE: &[u8] = b"ec2:DescribeVolumes";
pub const UNATTACHED_SECTION_ID: &str = "webs01.unattached.current";
pub const STALE_IOPS_SECTION_ID: &str = "webs01.detached_stale_iops.current";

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
        CHECK_RULES
            .iter()
            .find(|rule| rule.check == self.check)
            .map(|rule| rule.rule_id)
            .unwrap_or(UNATTACHED_RULE_ID)
    }
}

/// Errors surfaced by the shared intake adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Webs01IntakeError {
    #[error("classification is invalid; no claim can be recorded: {0}")]
    InvalidClassification(ClassificationInvalid),
    #[error("EBS observations require an AWS::EC2::Volume resource key")]
    UnsupportedResourceKind,
    #[error("EBS observations require canonical ec2:DescribeVolumes evidence")]
    UnsupportedEvidenceSource,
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

/// Classify and record one volume, then publish or replace the current section.
/// Rejected evidence retires only that subject's current assessment before
/// the original error is returned, preventing stale prices without erasing others.
pub fn record_volume_observation(
    log: &mut FindingLog,
    builder: &mut ViewBuilder<'_>,
    observation: Webs01Observation<'_>,
) -> Result<Webs01IntakeOutcome, Webs01IntakeError> {
    let section_id = match observation.check {
        CheckId::UnattachedVolume => UNATTACHED_SECTION_ID,
        CheckId::DetachedStaleIops => STALE_IOPS_SECTION_ID,
    };
    if observation.resource.kind.as_str() != "AWS::EC2::Volume" {
        return invalidate_after_rejection(
            builder,
            observation,
            section_id,
            Webs01IntakeError::UnsupportedResourceKind,
        );
    }
    if observation.evidence_source != CANONICAL_VOLUME_EVIDENCE_SOURCE {
        return invalidate_after_rejection(
            builder,
            observation,
            section_id,
            Webs01IntakeError::UnsupportedEvidenceSource,
        );
    }
    let classification = classify(observation.check, observation.volume, observation.rates);
    let (coverage_class, reason_code, amount_basis) = match classification_evidence(classification)
    {
        Ok(evidence) => evidence,
        Err(error) => {
            return invalidate_after_rejection(
                builder,
                observation,
                section_id,
                Webs01IntakeError::InvalidClassification(error),
            );
        }
    };
    let subject_key = volume_subject_key(observation.resource);
    let context_result = match observation.volume.scope {
        DependencyScope::Ec2DescribeVolumes => {
            EvidenceContext::known(Eligibility::Eligible, &subject_key)
        }
        DependencyScope::Unknown => Ok(EvidenceContext::unknown_scope(Eligibility::Unknown)),
    };
    let context = match context_result {
        Ok(context) => context,
        Err(error) => {
            return invalidate_after_rejection(
                builder,
                observation,
                section_id,
                Webs01IntakeError::Fact(error),
            );
        }
    };
    let input = ObservationInput {
        rule_id: observation.rule_id(),
        rule_version: RULE_VERSION,
        subject_key: &subject_key,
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
            return invalidate_after_rejection(
                builder,
                observation,
                section_id,
                Webs01IntakeError::Fact(error),
            );
        }
    };
    let outcome = match dedup {
        DedupOutcome::Added => Webs01IntakeOutcome::Published,
        DedupOutcome::Duplicate { .. } => return Ok(Webs01IntakeOutcome::Duplicate),
        DedupOutcome::Replaced { .. } => Webs01IntakeOutcome::Replaced,
    };
    if let Err(error) = publish_section(log, builder, observation, section_id) {
        return invalidate_after_rejection(builder, observation, section_id, error);
    }
    Ok(outcome)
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
        Classification::BelowThreshold { .. } | Classification::NotEligible => Ok((
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        )),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope) => Ok((
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Absent,
        )),
        Classification::NotAssessed(
            NotAssessedReason::StateUnknown
            | NotAssessedReason::MissingObservationInterval
            | NotAssessedReason::ConflictingEvidence
            | NotAssessedReason::InvalidQuantity
            | NotAssessedReason::MissingStorageRate
            | NotAssessedReason::MissingIopsRate
            | NotAssessedReason::MissingProvisionedIops
            | NotAssessedReason::InvalidRate
            | NotAssessedReason::ArithmeticOverflow,
        ) => Ok((
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        )),
    }
}

fn invalidate_after_rejection(
    builder: &mut ViewBuilder<'_>,
    observation: Webs01Observation<'_>,
    section_id: &str,
    cause: Webs01IntakeError,
) -> Result<Webs01IntakeOutcome, Webs01IntakeError> {
    match invalidate_subject_section(builder, observation, section_id) {
        Ok(()) => Err(cause),
        Err(error) => Err(error),
    }
}

fn invalidate_subject_section(
    builder: &mut ViewBuilder<'_>,
    observation: Webs01Observation<'_>,
    section_id: &str,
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
}

/// Retire superseded findings for the observation's subject, retaining other
/// subjects' findings and their evidence. Rejection retires the rejected subject only.
fn replace_section_preserving_other_subjects(
    builder: &mut ViewBuilder<'_>,
    observation: Webs01Observation<'_>,
    section_id: &str,
    current_findings: &[&Finding],
    publish_current: bool,
) -> Result<(), Webs01IntakeError> {
    let subject_key = volume_subject_key(observation.resource);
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
            if finding_matches_subject(finding, observation, &subject_key) {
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
    }

    if findings.is_empty() {
        resource_coverage.clear();
        source_links.clear();
    }
    let unknown_coverage = resource_coverage
        .iter()
        .any(|coverage| coverage.eligibility() == Eligibility::Unknown);
    let evidence_complete = !findings.is_empty()
        && findings
            .iter()
            .all(|finding| finding.envelope().coverage_class() == CoverageClass::Fresh)
        && resource_coverage
            .iter()
            .all(|coverage| coverage.observed() && coverage.eligibility() != Eligibility::Unknown);
    let status = if findings.is_empty() {
        SectionStatus::Unavailable
    } else if evidence_complete {
        SectionStatus::Complete
    } else {
        SectionStatus::Partial
    };
    let (eligible_resources, default_resources, expected_scopes) =
        if findings.is_empty() || unknown_coverage {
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
    match builder.replace_section_with_finding_resources(&input, &bindings) {
        Ok(()) => Ok(()),
        Err(ViewError::SectionNotFound) => {
            builder.add_section_with_finding_resources(&input, &bindings)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

/// Publish the latest ledger snapshot for the subject without erasing other
/// current subjects from the fixed section.
fn publish_section(
    log: &FindingLog,
    builder: &mut ViewBuilder<'_>,
    observation: Webs01Observation<'_>,
    section_id: &str,
) -> Result<(), Webs01IntakeError> {
    let subject_key = volume_subject_key(observation.resource);
    let latest = log
        .entries()
        .iter()
        .filter(|finding| finding_matches_subject(finding, observation, &subject_key))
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
            &volume_subject_key(self.resource),
            evidence_source,
        )
    }

    fn matches(&self, finding: &Finding) -> bool {
        finding.rule_id() == self.rule_id
            && finding.rule_version() == self.rule_version
            && finding.period() == self.period
            && finding.subject_key() == volume_subject_key(self.resource).as_slice()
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
    pub fn input(
        &'owner self,
    ) -> Result<SavingsRecommendationInput<'owner>, Webs01ProjectionError>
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
    let finding: FindingView<'a> = *section
        .findings()
        .iter()
        .find(|finding| identity.matches(finding.finding()))
        .ok_or(Webs01ProjectionError::IdentityNotBound)?;
    let amount =
        priced_amount_micros(finding.finding()).ok_or(Webs01ProjectionError::NoPricedAmount)?;
    let amount = decimal_string(amount)?;
    let currency = CurrencyCode::new("USD")
        .map_err(|_| Webs01ProjectionError::UnsupportedCurrency)?;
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
        assert_eq!(
            decimal_string(u64::MAX).unwrap(),
            "18446744073709.551615"
        );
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
