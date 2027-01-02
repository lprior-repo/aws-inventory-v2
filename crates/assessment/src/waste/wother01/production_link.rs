use super::{
    BoundClassification, CacheInput, CheckId, Classification, Evidence, RedshiftInput,
    UnpricedReason, classify_cache, classify_redshift, valid_region_id, window_end,
};

// =====================================================================
use crate::evidence::fact::FindingLog;
use crate::evidence::view::SectionInput;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

// =====================================================================
// Production link: idle findings -> shared fact intake.
//
// An idle classification becomes one `evidence::fact::ObservationInput`
// bound to the cluster's resource id, with a fresh, verified-zero envelope
// scoped to the owning account. Savings are never priced here: the
// observation carries `AmountBasis::KnownZero` for the utilization basis
// only, while the savings recommendation (report::csv::savings) is built
// with no amount, so coverage renders "unknown".
// =====================================================================

/// Rule version for every idle observation this module emits.
pub const IDLE_RULE_VERSION: &[u8] = b"v1";

/// Confidence attached to complete all-zero-window evidence.
pub const IDLE_CONFIDENCE_PERMILLE: u16 = 900;

/// Byte length of an `aws/<12-digit-account>` scope id.
const SCOPE_BYTES: usize = 16;

/// Typed inputs for one idle observation at the shared fact intake.
///
/// Account, region, cluster, and period must match the classification's
/// telemetry scope; `observed_at_ms` must be at or after the completed window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdleObservation<'a> {
    pub check: CheckId,
    pub cluster_id: &'a str,
    pub account_id: &'a str,
    pub region_id: &'a str,
    pub evidence_source: &'a [u8],
    pub evidence_reference: [u8; crate::evidence::fact::STABLE_ID_BYTES],
    pub period: u64,
    pub observed_at_ms: u64,
}

impl Classification {
    fn check(&self) -> CheckId {
        match self {
            Self::Idle { finding } => finding.check,
            Self::NotAssessed { check, .. }
            | Self::NotEligible { check, .. }
            | Self::NoFinding { check } => *check,
        }
    }
}

impl CheckId {
    /// Inventory kind string for the classified resource.
    #[must_use]
    pub const fn kind_str(self) -> &'static str {
        match self {
            Self::IdleElastiCacheCluster => "AWS::ElastiCache::CacheCluster",
            Self::IdleRedshiftCluster => "AWS::Redshift::Cluster",
        }
    }
}

fn scope_bytes(account_id: &str) -> Option<[u8; SCOPE_BYTES]> {
    if !super::valid_account_id(account_id) {
        return None;
    }
    let mut scope = [0_u8; SCOPE_BYTES];
    let prefix = b"aws/";
    for (cursor, byte) in prefix.iter().copied().chain(account_id.bytes()).enumerate() {
        *scope.get_mut(cursor)? = byte;
    }
    Some(scope)
}

fn observation_period(window_start_ms: i64) -> Option<u64> {
    u64::try_from(window_start_ms).ok()
}

fn observation_window_end(window_start_ms: i64, lookback_days: u16) -> Option<u64> {
    window_end(window_start_ms, lookback_days)
        .ok()
        .and_then(|end| u64::try_from(end).ok())
}

#[must_use]
pub fn classify_cache_bound(input: &CacheInput) -> BoundClassification {
    BoundClassification {
        resource_id: input.cluster_id.clone(),
        account_id: input.account_id.clone(),
        period: observation_period(input.window_start_ms),
        window_end_ms: observation_window_end(input.window_start_ms, input.lookback_days),
        region_id: input.region_id.clone(),
        classification: classify_cache(input),
    }
}

#[must_use]
pub fn classify_redshift_bound(input: &RedshiftInput) -> BoundClassification {
    BoundClassification {
        resource_id: input.cluster_id.clone(),
        account_id: input.account_id.clone(),
        period: observation_period(input.window_start_ms),
        window_end_ms: observation_window_end(input.window_start_ms, input.lookback_days),
        region_id: input.region_id.clone(),
        classification: classify_redshift(input),
    }
}

fn idle_observation_input<'a>(
    observation: IdleObservation<'a>,
    scope: &'a [u8; SCOPE_BYTES],
) -> Result<crate::evidence::fact::ObservationInput<'a>, crate::evidence::fact::FactError> {
    Ok(crate::evidence::fact::ObservationInput {
        rule_id: observation.check.as_str().as_bytes(),
        rule_version: IDLE_RULE_VERSION,
        subject_key: observation.cluster_id.as_bytes(),
        evidence_source: observation.evidence_source,
        evidence_reference: crate::evidence::fact::EvidenceReference::from_bytes(
            observation.evidence_reference,
        ),
        period: observation.period,
        context: crate::evidence::fact::EvidenceContext::known(
            crate::evidence::fact::Eligibility::Eligible,
            scope,
        )?,
        coverage_class: crate::evidence::fact::CoverageClass::Fresh,
        reason_code: crate::evidence::fact::ReasonCode::None,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: IDLE_CONFIDENCE_PERMILLE,
        amount_basis: crate::evidence::fact::AmountBasis::KnownZero,
    })
}

fn unknown_observation_input<'a>(
    observation: IdleObservation<'a>,
    scope: &'a [u8; SCOPE_BYTES],
) -> Result<crate::evidence::fact::ObservationInput<'a>, crate::evidence::fact::FactError> {
    Ok(crate::evidence::fact::ObservationInput {
        rule_id: observation.check.as_str().as_bytes(),
        rule_version: IDLE_RULE_VERSION,
        subject_key: observation.cluster_id.as_bytes(),
        evidence_source: observation.evidence_source,
        evidence_reference: crate::evidence::fact::EvidenceReference::from_bytes(
            observation.evidence_reference,
        ),
        period: observation.period,
        context: crate::evidence::fact::EvidenceContext::known(
            crate::evidence::fact::Eligibility::Unknown,
            scope,
        )?,
        coverage_class: crate::evidence::fact::CoverageClass::NoCoverage,
        reason_code: crate::evidence::fact::ReasonCode::FieldAbsent,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: IDLE_CONFIDENCE_PERMILLE,
        amount_basis: crate::evidence::fact::AmountBasis::Absent,
    })
}

/// Record a resource-bound classification at the shared fact intake.
///
/// A current adverse classification replaces a prior success with unknown,
/// partial evidence with no amount; mismatched subjects are rejected.
pub fn record_idle_observation(
    classification: &BoundClassification,
    observation: IdleObservation<'_>,
    log: &mut crate::evidence::fact::FindingLog,
) -> Result<crate::evidence::fact::DedupOutcome, RecordError> {
    let bound = classification;
    if bound.classification.check() != observation.check {
        return Err(RecordError::CheckMismatch);
    }
    let scope = scope_bytes(observation.account_id).ok_or(RecordError::InvalidAccount)?;
    if classification.resource_id() != observation.cluster_id {
        return Err(RecordError::ResourceMismatch);
    }
    if !valid_region_id(observation.region_id) {
        return Err(RecordError::InvalidRegion);
    }
    if bound.account_id != observation.account_id {
        return Err(RecordError::AccountMismatch);
    }
    if bound.region_id != observation.region_id {
        return Err(RecordError::RegionMismatch);
    }
    match bound.period {
        Some(period) if period != observation.period => {
            return Err(RecordError::PeriodMismatch);
        }
        Some(_) => {}
        None if matches!(bound.classification(), Classification::Idle { .. }) => {
            return Err(RecordError::InvalidWindow);
        }
        None => {}
    }
    if let Classification::Idle { finding } = &bound.classification {
        let Some(window_end) = bound.window_end_ms else {
            return Err(RecordError::InvalidWindow);
        };
        if observation.observed_at_ms < window_end {
            return Err(RecordError::StaleObservation);
        }
        if finding.resource_id != observation.cluster_id {
            return Err(RecordError::ResourceMismatch);
        }
        return log
            .record_observation(idle_observation_input(observation, &scope)?)
            .map_err(RecordError::from);
    }
    log.record_observation(unknown_observation_input(observation, &scope)?)?;
    Err(RecordError::NotIdle)
}

/// Why an idle observation was not recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordError {
    /// The classification was not [`Classification::Idle`].
    NotIdle,
    /// The classification belongs to a different check.
    CheckMismatch,
    /// The observation subject differs from the classified resource.
    ResourceMismatch,
    /// `account_id` is not a 12-digit AWS account.
    InvalidAccount,
    /// The observation account differs from the account bound to telemetry.
    AccountMismatch,
    /// The observation region differs from the region bound to telemetry.
    RegionMismatch,
    /// `region_id` is not a valid AWS region identifier.
    InvalidRegion,
    /// The observation period differs from the telemetry window start.
    PeriodMismatch,
    /// The observation predates completion of its telemetry lookback window.
    StaleObservation,
    /// The classification has no valid complete telemetry window to bind.
    InvalidWindow,
    /// The shared fact intake rejected the observation.
    Fact(crate::evidence::fact::FactError),
}

impl From<crate::evidence::fact::FactError> for RecordError {
    fn from(error: crate::evidence::fact::FactError) -> Self {
        Self::Fact(error)
    }
}

/// Savings terms for one idle finding: no amount, USD, monthly.
///
/// Zero utilization is proven, but no billable quantity is, so the
/// recommendation carries no amount and `report::csv::savings` renders
/// coverage `unknown` with an empty amount cell.
pub const IDLE_CURRENCY: &str = "USD";
pub const IDLE_BILLING_PERIOD: crate::report::csv::savings::BillingPeriod =
    crate::report::csv::savings::BillingPeriod::Monthly;

/// Why a finding cannot be projected as an idle-resource recommendation.
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleRecommendationError {
    #[cfg_attr(
        not(inventory_verus),
        error("finding is not a verified idle ElastiCache or Redshift result")
    )]
    NotIdleFinding,
    #[cfg_attr(
        not(inventory_verus),
        error("idle evidence does not prove billable quantity")
    )]
    PricedIdleFinding,
    #[cfg_attr(not(inventory_verus), error("invalid idle recommendation terms: {0}"))]
    InvalidTerms(crate::report::csv::savings::SavingsInputError),
}

/// Build the policy-owned recommendation for a verified idle fact.
///
/// Idle checks prove utilization only. This policy boundary rejects supplied
/// amounts because the finding establishes no billable quantity; successful
/// recommendations always remain unpriced.
pub fn idle_savings_recommendation<'a>(
    finding: crate::evidence::view::FindingView<'a>,
    amount: Option<&'a str>,
) -> Result<crate::report::csv::savings::SavingsRecommendationInput<'a>, IdleRecommendationError> {
    use crate::evidence::fact::{AmountBasis, CoverageClass, Eligibility, ResourceScope};

    let fact = finding.finding();
    let check = if fact.rule_id() == CheckId::IdleElastiCacheCluster.as_str().as_bytes() {
        CheckId::IdleElastiCacheCluster
    } else if fact.rule_id() == CheckId::IdleRedshiftCluster.as_str().as_bytes() {
        CheckId::IdleRedshiftCluster
    } else {
        return Err(IdleRecommendationError::NotIdleFinding);
    };
    let account_scope_matches = match fact.selected_context().scope() {
        ResourceScope::Known(scope) => {
            let expected = scope_bytes(finding.resource().account.as_str());
            expected.is_some_and(|item_expected| scope.as_bytes() == item_expected.as_slice())
        }
        ResourceScope::Unknown => false,
    };
    if fact.subject_key() != finding.resource().id.as_str().as_bytes()
        || finding.resource().kind.as_str() != check.kind_str()
        || finding.amount_basis() != AmountBasis::KnownZero
        || finding.coverage_class() != CoverageClass::Fresh
        || fact.selected_context().eligibility() != Eligibility::Eligible
        || !account_scope_matches
    {
        return Err(IdleRecommendationError::NotIdleFinding);
    }

    if amount.is_some() {
        return Err(IdleRecommendationError::PricedIdleFinding);
    }
    crate::report::csv::savings::SavingsRecommendationInput::new(
        finding,
        None,
        IDLE_CURRENCY,
        IDLE_BILLING_PERIOD,
    )
    .map_err(IdleRecommendationError::InvalidTerms)
}

/// Errors while projecting a validated idle finding into savings CSV.
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleSavingsProjectionError {
    #[cfg_attr(not(inventory_verus), error("idle recommendation rejected: {0}"))]
    Recommendation(IdleRecommendationError),
    #[cfg_attr(not(inventory_verus), error("idle savings projection rejected: {0}"))]
    Projection(crate::report::csv::savings::SavingsProjectionError),
}

/// Project one policy-validated idle finding through the shared savings
/// consumer. The policy owns the no-amount rule; the shared encoder still
/// enforces view binding, redaction consent, and output limits.
pub fn encode_idle_savings_csv<'view, 'data: 'view>(
    view: &'view crate::evidence::view::AssessmentView<'data>,
    safe_report: &crate::report::redaction::ShareSafeReport,
    finding: crate::evidence::view::FindingView<'data>,
) -> Result<String, IdleSavingsProjectionError> {
    let recommendation = idle_savings_recommendation(finding, None)
        .map_err(IdleSavingsProjectionError::Recommendation)?;
    crate::report::csv::savings::encode_savings_csv(view, safe_report, &[recommendation])
        .map_err(IdleSavingsProjectionError::Projection)
}

/// The real evidence locator and completed-observation clock supplied by an adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleEvidenceBinding<'a> {
    pub source: &'a [u8],
    pub reference: [u8; crate::evidence::fact::STABLE_ID_BYTES],
    pub observed_at_ms: u64,
}

/// Explicit reason an idle fact is not priced by this policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdleUnpricedFinding {
    pub check: CheckId,
    pub resource_id: String,
    pub evidence: Evidence,
    pub reason: UnpricedReason,
}

/// Owned outputs from one real assessment batch, built through public report consumers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdleAssessmentReport {
    pub assessment_json: String,
    pub savings_csv: String,
    pub unpriced_findings: Vec<IdleUnpricedFinding>,
}

/// Failures while classifying, recording, or publishing an idle assessment batch.
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Debug)]
pub enum IdleAssessmentError {
    #[cfg_attr(
        not(inventory_verus),
        error("idle telemetry and evidence binding counts differ")
    )]
    EvidenceCountMismatch,
    #[cfg_attr(
        not(inventory_verus),
        error("idle assessment batch exceeds the finding log limit")
    )]
    TooManySubjects,
    #[cfg_attr(
        not(inventory_verus),
        error("one fact identity maps to conflicting resource keys")
    )]
    DuplicateSubject,
    #[cfg_attr(not(inventory_verus), error("idle observation rejected: {0:?}"))]
    Record(RecordError),
    #[cfg_attr(
        not(inventory_verus),
        error("idle subject has invalid typed resource identity")
    )]
    ResourceIdentity,
    #[cfg_attr(not(inventory_verus), error("idle report view rejected: {0}"))]
    View(crate::evidence::view::ViewError),
    #[cfg_attr(not(inventory_verus), error("idle report encoding rejected: {0:?}"))]
    Json(crate::report::json::JsonError),
    #[cfg_attr(not(inventory_verus), error("idle report redaction rejected: {0}"))]
    Redaction(crate::report::redaction::RedactionError),
    #[cfg_attr(not(inventory_verus), error("idle savings projection rejected: {0}"))]
    Savings(crate::report::csv::savings::SavingsProjectionError),
    #[cfg_attr(not(inventory_verus), error("idle assessment allocation failed"))]
    Allocation,
}

#[derive(Clone, Debug)]
struct PeriodlessObservation<'a> {
    check: CheckId,
    account_id: String,
    region_id: String,
    resource_id: String,
    evidence_source: &'a [u8],
    observed_at_ms: u64,
}

pub fn assess_idle_batch(
    caches: &[CacheInput],
    cache_evidence: &[IdleEvidenceBinding<'_>],
    redshift: &[RedshiftInput],
    redshift_evidence: &[IdleEvidenceBinding<'_>],
) -> Result<IdleAssessmentReport, IdleAssessmentError> {
    if caches.len() != cache_evidence.len() || redshift.len() != redshift_evidence.len() {
        return Err(IdleAssessmentError::EvidenceCountMismatch);
    }
    let subject_count = caches
        .len()
        .checked_add(redshift.len())
        .filter(|count| *count <= crate::evidence::fact::MAX_LOG_ENTRIES)
        .ok_or(IdleAssessmentError::TooManySubjects)?;
    let mut log = crate::evidence::fact::FindingLog::new();
    let mut keys = Vec::new();
    keys.try_reserve_exact(subject_count)
        .map_err(|_| IdleAssessmentError::Allocation)?;
    let mut unpriced_findings = Vec::new();
    unpriced_findings
        .try_reserve_exact(subject_count)
        .map_err(|_| IdleAssessmentError::Allocation)?;
    let mut periodless = Vec::new();
    periodless
        .try_reserve_exact(subject_count)
        .map_err(|_| IdleAssessmentError::Allocation)?;
    let mut cache_classifications = Vec::new();
    cache_classifications
        .try_reserve_exact(caches.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;
    for input in caches {
        let classification = classify_cache_bound(input);
        push_resource_key(&classification, CheckId::IdleElastiCacheCluster, &mut keys)?;
        cache_classifications.push(classification);
    }
    let mut redshift_classifications = Vec::new();
    redshift_classifications
        .try_reserve_exact(redshift.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;
    for input in redshift {
        let classification = classify_redshift_bound(input);
        push_resource_key(&classification, CheckId::IdleRedshiftCluster, &mut keys)?;
        redshift_classifications.push(classification);
    }
    // Record verified successes first so same-batch adverse evidence supersedes
    // them regardless of caller ordering.
    let mut context = BatchRecordContext {
        log: &mut log,
        unpriced_findings: &mut unpriced_findings,
        periodless: &mut periodless,
        cache_classifications: &cache_classifications,
        redshift_classifications: &redshift_classifications,
    };
    for idle_pass in [true, false] {
        record_cache_pass(
            idle_pass,
            &cache_classifications,
            cache_evidence,
            &mut context,
        )?;
        record_redshift_pass(
            idle_pass,
            &redshift_classifications,
            redshift_evidence,
            &mut context,
        )?;
    }
    publish_idle_batch(log, subject_count, &keys, unpriced_findings, &periodless)
}

struct BatchRecordContext<'a, 'b> {
    log: &'a mut crate::evidence::fact::FindingLog,
    unpriced_findings: &'a mut Vec<IdleUnpricedFinding>,
    periodless: &'a mut Vec<PeriodlessObservation<'b>>,
    cache_classifications: &'a [BoundClassification],
    redshift_classifications: &'a [BoundClassification],
}

fn record_cache_pass<'a>(
    idle_pass: bool,
    classifications: &[BoundClassification],
    evidence: &[IdleEvidenceBinding<'a>],
    context: &mut BatchRecordContext<'_, 'a>,
) -> Result<(), IdleAssessmentError> {
    for (classification, evidence) in classifications.iter().zip(evidence) {
        if matches!(classification.classification(), Classification::Idle { .. }) != idle_pass {
            continue;
        }
        let period_hint = find_batch_period(
            classification,
            CheckId::IdleElastiCacheCluster,
            context.cache_classifications,
            context.redshift_classifications,
        );
        record_batch_outcome(
            classification,
            evidence,
            CheckId::IdleElastiCacheCluster,
            period_hint,
            context,
        )?;
    }
    Ok(())
}

fn record_redshift_pass<'a>(
    idle_pass: bool,
    classifications: &[BoundClassification],
    evidence: &[IdleEvidenceBinding<'a>],
    context: &mut BatchRecordContext<'_, 'a>,
) -> Result<(), IdleAssessmentError> {
    for (classification, evidence) in classifications.iter().zip(evidence) {
        if matches!(classification.classification(), Classification::Idle { .. }) != idle_pass {
            continue;
        }
        let period_hint = find_batch_period(
            classification,
            CheckId::IdleRedshiftCluster,
            context.cache_classifications,
            context.redshift_classifications,
        );
        record_batch_outcome(
            classification,
            evidence,
            CheckId::IdleRedshiftCluster,
            period_hint,
            context,
        )?;
    }
    Ok(())
}

fn find_batch_period(
    classification: &BoundClassification,
    check: CheckId,
    caches: &[BoundClassification],
    redshifts: &[BoundClassification],
) -> Option<u64> {
    classification.period().or_else(|| {
        caches
            .iter()
            .chain(redshifts)
            .find(|candidate| {
                candidate.resource_id() == classification.resource_id()
                    && candidate.account_id() == classification.account_id()
                    && candidate.region_id() == classification.region_id()
                    && candidate.classification().check() == check
                    && candidate.period().is_some()
            })
            .and_then(BoundClassification::period)
    })
}

fn record_batch_outcome<'a>(
    classification: &BoundClassification,
    evidence: &IdleEvidenceBinding<'a>,
    check: CheckId,
    period_hint: Option<u64>,
    context: &mut BatchRecordContext<'_, 'a>,
) -> Result<(), IdleAssessmentError> {
    let log = &mut *context.log;
    let unpriced_findings = &mut *context.unpriced_findings;
    let periodless = &mut *context.periodless;
    // Keep invalid-window outcomes pending until their subject period is known from
    // another same-batch observation, or the existing fact log.
    let period = period_hint.or_else(|| {
        log.entries()
            .iter()
            .find(|finding| {
                finding.rule_id() == check.as_str().as_bytes()
                    && finding.subject_key() == classification.resource_id().as_bytes()
            })
            .map(|finding| finding.period())
    });
    let Some(present_period) = period else {
        periodless.push(PeriodlessObservation {
            check,
            account_id: classification.account_id().to_owned(),
            region_id: classification.region_id().to_owned(),
            resource_id: classification.resource_id().to_owned(),
            evidence_source: evidence.source,
            observed_at_ms: evidence.observed_at_ms,
        });
        return Ok(());
    };
    let observation = IdleObservation {
        check,
        cluster_id: classification.resource_id(),
        account_id: classification.account_id(),
        region_id: classification.region_id(),
        evidence_source: evidence.source,
        evidence_reference: evidence.reference,
        period: present_period,
        observed_at_ms: evidence.observed_at_ms,
    };
    unpriced_findings
        .retain(|item| item.check != check || item.resource_id != classification.resource_id());
    match record_idle_observation(classification, observation, log) {
        Ok(_) => {
            if let Classification::Idle { finding } = classification.classification()
                && log.entries().iter().any(|recorded| {
                    recorded.rule_id() == check.as_str().as_bytes()
                        && recorded.subject_key() == finding.resource_id.as_bytes()
                        && recorded.period() == present_period
                        && recorded.envelope().amount_basis()
                            == crate::evidence::fact::AmountBasis::KnownZero
                })
                && !unpriced_findings
                    .iter()
                    .any(|item| item.check == check && item.resource_id == finding.resource_id)
            {
                unpriced_findings.push(IdleUnpricedFinding {
                    check,
                    resource_id: finding.resource_id.clone(),
                    evidence: finding.evidence,
                    reason: finding.unpriced_reason,
                });
            }
            Ok(())
        }
        Err(RecordError::NotIdle) => Ok(()),
        Err(error) => Err(IdleAssessmentError::Record(error)),
    }
}

fn push_resource_key(
    classification: &BoundClassification,
    check: CheckId,
    keys: &mut Vec<ResourceKey>,
) -> Result<(), IdleAssessmentError> {
    let key = ResourceKey {
        account: AccountId::parse(classification.account_id())
            .map_err(|_| IdleAssessmentError::ResourceIdentity)?,
        region: Region::parse(classification.region_id())
            .map_err(|_| IdleAssessmentError::ResourceIdentity)?,
        kind: Kind::parse(check.kind_str()).map_err(|_| IdleAssessmentError::ResourceIdentity)?,
        id: ResourceId::parse(classification.resource_id())
            .map_err(|_| IdleAssessmentError::ResourceIdentity)?,
    };
    if let Some(existing) = keys
        .iter()
        .find(|existing| existing.kind == key.kind && existing.id == key.id)
    {
        if existing != &key {
            return Err(IdleAssessmentError::DuplicateSubject);
        }
    } else {
        keys.push(key);
    }
    Ok(())
}

fn publish_idle_batch(
    log: FindingLog,
    subject_count: usize,
    keys: &[ResourceKey],
    unpriced_findings: Vec<IdleUnpricedFinding>,
    periodless: &[PeriodlessObservation<'_>],
) -> Result<IdleAssessmentReport, IdleAssessmentError> {
    use crate::evidence::fact::{AmountBasis, Eligibility, ResourceScope};
    use crate::evidence::view::{
        FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
        SectionStatus, ViewBuilder,
    };

    let entries = log.entries();
    let mut finding_refs = Vec::new();
    finding_refs
        .try_reserve_exact(entries.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;
    let coverage_capacity = entries
        .len()
        .checked_add(periodless.len())
        .ok_or(IdleAssessmentError::TooManySubjects)?;
    let mut coverage: Vec<ResourceCoverageEvidence<'_>> = Vec::new();
    coverage
        .try_reserve_exact(coverage_capacity)
        .map_err(|_| IdleAssessmentError::Allocation)?;
    let mut source_links = Vec::new();
    source_links
        .try_reserve_exact(coverage_capacity)
        .map_err(|_| IdleAssessmentError::Allocation)?;
    let mut bindings = Vec::new();
    bindings
        .try_reserve_exact(entries.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;

    for pending in periodless {
        let key = keys
            .iter()
            .find(|key| {
                key.kind.as_str() == pending.check.kind_str()
                    && key.id.as_str() == pending.resource_id
                    && key.account.as_str() == pending.account_id
                    && key.region.as_str() == pending.region_id
            })
            .ok_or(IdleAssessmentError::ResourceIdentity)?;
        if coverage.iter().any(|row| row.resource() == key) {
            continue;
        }
        coverage.push(ResourceCoverageEvidence::new(
            key,
            Eligibility::Unknown,
            true,
            pending.evidence_source,
        ));
        source_links.push((key, pending.evidence_source));
    }
    for finding in entries {
        let check =
            check_from_rule(finding.rule_id()).ok_or(IdleAssessmentError::ResourceIdentity)?;
        let scope = match finding.selected_context().scope() {
            ResourceScope::Known(scope) => scope,
            ResourceScope::Unknown => return Err(IdleAssessmentError::ResourceIdentity),
        };
        let key = keys
            .iter()
            .find(|key| {
                key.kind.as_str() == check.kind_str()
                    && key.id.as_str().as_bytes() == finding.subject_key()
                    && scope_bytes(key.account.as_str())
                        .is_some_and(|expected| scope.as_bytes() == expected.as_slice())
            })
            .ok_or(IdleAssessmentError::ResourceIdentity)?;
        let source = finding.evidence_source();
        finding_refs.push(finding);
        coverage.push(ResourceCoverageEvidence::new(
            key,
            finding.selected_context().eligibility(),
            true,
            source,
        ));
        source_links.push((key, source));
        bindings.push(FindingResourceBinding::new(finding, key));
    }

    let eligible = u32::try_from(
        entries
            .iter()
            .filter(|finding| finding.selected_context().eligibility() == Eligibility::Eligible)
            .count(),
    )
    .map_err(|_| IdleAssessmentError::TooManySubjects)?;
    let observed =
        u32::try_from(entries.len()).map_err(|_| IdleAssessmentError::TooManySubjects)?;
    let (eligible_resources, default_resources) = if periodless.is_empty() {
        (
            ResourceDenominator::Known { eligible, observed },
            ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
        )
    } else {
        (ResourceDenominator::Unknown, ResourceDenominator::Unknown)
    };
    let observed_at_ms = entries
        .iter()
        .map(|finding| finding.envelope().observed_at_ms())
        .chain(periodless.iter().map(|pending| pending.observed_at_ms))
        .max()
        .unwrap_or(0);
    let mut builder = ViewBuilder::new();
    builder
        .add_section_with_finding_resources(
            SectionInput {
                id: "other-waste",
                status: SectionStatus::Partial,
                findings: &finding_refs,
                eligible_resources,
                default_resources,
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Unknown,
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms,
            },
            &bindings,
        )
        .map_err(IdleAssessmentError::View)?;
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let safe = crate::report::redaction::share_view(
        &view,
        &crate::report::redaction::RedactionPolicy::new(&accounts, &resources, &contacts),
    )
    .map_err(IdleAssessmentError::Redaction)?;
    let assessment_json = safe.json().to_owned();
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(unpriced_findings.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;
    for finding in view.findings() {
        if unpriced_findings.iter().any(|item| {
            item.resource_id.as_bytes() == finding.finding().subject_key()
                && item.check.as_str().as_bytes() == finding.finding().rule_id()
                && finding.amount_basis() == AmountBasis::KnownZero
        }) {
            recommendations.push(
                idle_savings_recommendation(finding, None)
                    .map_err(|_| IdleAssessmentError::ResourceIdentity)?,
            );
        }
    }
    let savings_csv =
        crate::report::csv::savings::encode_savings_csv(&view, &safe, &recommendations)
            .map_err(IdleAssessmentError::Savings)?;
    if entries.len() > subject_count {
        return Err(IdleAssessmentError::TooManySubjects);
    }
    Ok(IdleAssessmentReport {
        assessment_json,
        savings_csv,
        unpriced_findings,
    })
}

fn check_from_rule(rule_id: &[u8]) -> Option<CheckId> {
    if rule_id == CheckId::IdleElastiCacheCluster.as_str().as_bytes() {
        Some(CheckId::IdleElastiCacheCluster)
    } else if rule_id == CheckId::IdleRedshiftCluster.as_str().as_bytes() {
        Some(CheckId::IdleRedshiftCluster)
    } else {
        None
    }
}
