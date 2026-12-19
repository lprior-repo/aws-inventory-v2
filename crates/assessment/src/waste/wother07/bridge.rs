//! Production bridge: wother07 pure classifications → existing
//! `report::csv::savings` consumer.
//!
//! Every savings recommendation carries an inventory [`ResourceKey`], a real
//! finding (stable rule ID, subject path, source-supplied provenance reference
//! and observation time, and proven observation interval), plus a decimal USD
//! amount derived only from the classified monthly cost. The gross evidence
//! basis is USD micros, so this bridge accepts USD only and cannot relabel it.
//! Only `Priced` classifications can produce a recommendation; below-threshold, excluded,
//! active, and unassessed evidence is rejected. The existing savings
//! projection enforces consent-current amount visibility and finding binding.

use super::{CheckId, Classification, Exclusion, NotAssessedReason, OtherEvidence, consume};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    MAX_SUBJECT_KEY_BYTES, ReasonCode,
};
use crate::evidence::view::{AssessmentView, FindingView, ViewBuilder, ViewError};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use inventory_core::inventory::ResourceKey;

/// Why a pure classification could not become a savings recommendation.
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Debug, PartialEq, Eq)]
pub enum RecommendationError {
    #[cfg_attr(not(inventory_verus), error("evidence kind does not match the check"))]
    KindMismatch,
    #[cfg_attr(
        not(inventory_verus),
        error("inventory kind {actual} does not match the classified kind")
    )]
    InventoryKindMismatch { actual: &'static str },
    #[cfg_attr(not(inventory_verus), error("subject is not priced: {0:?}"))]
    Unpriced(NotAssessedReason),
    #[cfg_attr(
        not(inventory_verus),
        error("subject cost is below the recommendation threshold")
    )]
    BelowThreshold,
    #[cfg_attr(not(inventory_verus), error("subject is not idle: signal {0}"))]
    NotIdle(i128),
    #[cfg_attr(not(inventory_verus), error("subject is excluded: {0:?}"))]
    Excluded(Exclusion),
    #[cfg_attr(not(inventory_verus), error("subject kind is not eligible"))]
    NotEligible,
    #[cfg_attr(not(inventory_verus), error("batch exceeds the evidence bound"))]
    BatchTooLarge,
    #[cfg_attr(not(inventory_verus), error("batch allocation failed"))]
    Allocation,
    #[cfg_attr(
        not(inventory_verus),
        error("batch contains ambiguous inventory, evidence, or provenance bindings")
    )]
    AmbiguousBinding,
    #[cfg_attr(
        not(inventory_verus),
        error("subject key or provenance source exceeds the finding bound")
    )]
    SubjectKeyTooLong,
    #[cfg_attr(
        not(inventory_verus),
        error("evidence source is empty, oversized or could not be retained")
    )]
    InvalidProvenance,
    #[cfg_attr(not(inventory_verus), error("savings amount cannot be represented"))]
    AmountOverflow,
    #[cfg_attr(not(inventory_verus), error("resolved cost is denominated in USD"))]
    CurrencyMismatch,
    #[cfg_attr(not(inventory_verus), error("savings amount rejected: {0}"))]
    Amount(#[cfg_attr(not(inventory_verus), source)] SavingsInputError),
    #[cfg_attr(not(inventory_verus), error("assessment view rejected: {0}"))]
    View(#[cfg_attr(not(inventory_verus), source)] ViewError),
}

/// Caller-supplied proof provenance from the source that produced the
/// evidence. This is required because the pure classification carries no
/// observation timestamp, source identifier, or source record reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceProvenanceInput<'a> {
    pub source: &'a [u8],
    pub reference: EvidenceReference,
    pub observed_at_ms: u64,
    pub confidence_permille: u16,
}

impl<'a> EvidenceProvenanceInput<'a> {
    fn validate(&self) -> Result<(), RecommendationError> {
        if self.source.is_empty()
            || self.source.len() > crate::evidence::fact::MAX_EVIDENCE_SOURCE_BYTES
        {
            return Err(RecommendationError::InvalidProvenance);
        }
        if self.confidence_permille > 1000 {
            return Err(RecommendationError::AmountOverflow);
        }
        Ok(())
    }
}

/// One classified subject ready for the savings consumer: the real finding,
/// the resolved amount (only when the pure core priced it) and the inventory
/// key the view and CSV binding are built from.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedSubject {
    pub finding: Finding,
    pub key: ResourceKey,
    /// Source that produced the observation; it must also back the view link.
    pub evidence_source: Vec<u8>,
    /// Observation time established by the source.
    pub observed_at_ms: u64,
    /// Resolved decimal savings amount; only priced classifications are prepared.
    pub amount: String,
}

/// Format a proven positive cost in cents as a decimal amount string, e.g.
/// 4000 -> "40.00". Returns `None` for zero or negative input so a fabricated
/// amount can never be built from discarded evidence.
pub fn format_cents(cents: i128) -> Option<String> {
    if cents <= 0 {
        return None;
    }
    let dollars = cents / 100;
    let fraction = cents % 100;
    let mut text = String::new();
    std::fmt::Write::write_fmt(&mut text, format_args!("{}.{:02}", dollars, fraction)).ok()?;
    Some(text)
}

/// The rule id of the finding for `check`: the stable check ID bytes.
pub fn finding_rule_id(check: CheckId) -> &'static [u8] {
    check.as_str().as_bytes()
}

/// The inventory subject key bytes for the finding: the subject path the
/// digest and CSV account binding resolve from.
fn subject_key_bytes(key: &ResourceKey) -> Result<Vec<u8>, RecommendationError> {
    let len = 4
        + key.account.as_str().len()
        + 1
        + key.region.as_str().len()
        + 1
        + key.kind.as_str().len()
        + 1
        + key.id.as_str().len();
    if len > MAX_SUBJECT_KEY_BYTES {
        return Err(RecommendationError::SubjectKeyTooLong);
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(len)
        .map_err(|_| RecommendationError::SubjectKeyTooLong)?;
    bytes.extend_from_slice(b"aws/");
    bytes.extend_from_slice(key.account.as_str().as_bytes());
    bytes.push(b'/');
    bytes.extend_from_slice(key.region.as_str().as_bytes());
    bytes.push(b'/');
    bytes.extend_from_slice(key.kind.as_str().as_bytes());
    bytes.push(b'/');
    bytes.extend_from_slice(key.id.as_str().as_bytes());
    Ok(bytes)
}

/// Resolve an amount only from a priced classification produced by the core.
fn priced_amount(classification: Classification) -> Result<(String, i128), RecommendationError> {
    match classification {
        Classification::Priced { monthly_savings } => {
            let amount =
                format_cents(monthly_savings).ok_or(RecommendationError::AmountOverflow)?;
            Ok((amount, monthly_savings))
        }
        Classification::BelowThreshold { .. } => Err(RecommendationError::BelowThreshold),
        Classification::NotAssessed(reason) => Err(RecommendationError::Unpriced(reason)),
        Classification::NotIdle { observed_signal } => {
            Err(RecommendationError::NotIdle(observed_signal))
        }
        Classification::NotEligible => Err(RecommendationError::NotEligible),
        Classification::Excluded(blocker) => Err(RecommendationError::Excluded(blocker)),
    }
}

/// Build a finding from the core's classification, without reclassifying evidence.
fn finding_for(
    check: CheckId,
    evidence: &OtherEvidence,
    key: &ResourceKey,
    provenance: EvidenceProvenanceInput<'_>,
    classification: Classification,
) -> Result<(Finding, String), RecommendationError> {
    if evidence.kind != check.kind() {
        return Err(RecommendationError::KindMismatch);
    }
    if key.kind.as_str() != check.inventory_kind() {
        return Err(RecommendationError::InventoryKindMismatch {
            actual: key.kind.as_str(),
        });
    }
    let (amount, cents) = priced_amount(classification)?;
    let days = evidence
        .lookback_days
        .and_then(|days| u64::try_from(days).ok())
        .filter(|days| *days > 0)
        .ok_or(RecommendationError::Unpriced(
            NotAssessedReason::MissingObservation,
        ))?;
    provenance.validate()?;
    let subject = subject_key_bytes(key)?;
    let envelope = envelope_for(key, cents, provenance)?;
    let finding = Finding::new(
        finding_rule_id(check),
        super::RULE_VERSION,
        &subject,
        provenance.source,
        provenance.reference,
        days,
        envelope,
    )
    .map_err(|_| RecommendationError::InvalidProvenance)?;
    Ok((finding, amount))
}

/// The evidence envelope: known eligible scope `aws/<account>`, fresh coverage,
/// and gross basis carrying the classified monthly cost in USD micros.
fn envelope_for(
    key: &ResourceKey,
    cents: i128,
    provenance: EvidenceProvenanceInput<'_>,
) -> Result<Envelope, RecommendationError> {
    let scope_len = 4 + key.account.as_str().len();
    let mut scope = Vec::new();
    scope
        .try_reserve_exact(scope_len)
        .map_err(|_| RecommendationError::SubjectKeyTooLong)?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(key.account.as_str().as_bytes());
    let context = EvidenceContext::known(Eligibility::Eligible, &scope)
        .map_err(|_| RecommendationError::SubjectKeyTooLong)?;
    let micros = cents
        .checked_mul(10_000)
        .and_then(|value| u64::try_from(value).ok())
        .ok_or(RecommendationError::AmountOverflow)?;
    Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        provenance.observed_at_ms,
        provenance.confidence_permille,
        AmountBasis::Gross { usd_micros: micros },
    )
    .map_err(|_| RecommendationError::AmountOverflow)
}

/// Prepare a subject from an already classified core result.
fn prepare_classified(
    check: CheckId,
    evidence: &OtherEvidence,
    key: &ResourceKey,
    provenance: EvidenceProvenanceInput<'_>,
    classification: Classification,
) -> Result<PreparedSubject, RecommendationError> {
    let (finding, amount) = finding_for(check, evidence, key, provenance, classification)?;
    let mut evidence_source = Vec::new();
    evidence_source
        .try_reserve_exact(provenance.source.len())
        .map_err(|_| RecommendationError::InvalidProvenance)?;
    evidence_source.extend_from_slice(provenance.source);
    Ok(PreparedSubject {
        finding,
        key: key.clone(),
        evidence_source,
        observed_at_ms: provenance.observed_at_ms,
        amount,
    })
}

/// Prepare one classified subject for the savings consumer.
pub fn prepare_subject(
    check: CheckId,
    evidence: &OtherEvidence,
    key: &ResourceKey,
    provenance: EvidenceProvenanceInput<'_>,
) -> Result<PreparedSubject, RecommendationError> {
    let item = consume(check, *evidence);
    prepare_classified(check, evidence, key, provenance, item.classification)
}

/// Reject inconsistent bindings before any subject can be published. A full
/// inventory key has one evidence/provenance binding; numeric evidence and
/// source-record identities cannot be reused for different inventory keys.
fn validate_bindings(
    subjects: &[(OtherEvidence, ResourceKey, EvidenceProvenanceInput<'_>)],
) -> Result<(), RecommendationError> {
    for (index, (evidence, key, provenance)) in subjects.iter().enumerate() {
        for (other_evidence, other_key, other_provenance) in subjects.iter().take(index) {
            let same_key = key == other_key;
            let same_evidence_identity = evidence.subject_id == other_evidence.subject_id
                && evidence.region_id == other_evidence.region_id;
            let same_provenance_identity = provenance.source == other_provenance.source
                && provenance.reference == other_provenance.reference;
            let conflicting_key =
                same_key && (evidence != other_evidence || provenance != other_provenance);
            let conflicting_evidence = same_evidence_identity && !same_key;
            let conflicting_provenance = same_provenance_identity && !same_key;
            if conflicting_key || conflicting_evidence || conflicting_provenance {
                return Err(RecommendationError::AmbiguousBinding);
            }
        }
    }
    Ok(())
}

/// Reconcile by full inventory identity, then classify each distinct key once.
/// Exact duplicate bindings collapse; numeric IDs never merge across scopes.
pub fn batch_recommendation_inputs(
    check: CheckId,
    subjects: &[(OtherEvidence, ResourceKey, EvidenceProvenanceInput<'_>)],
) -> Result<Vec<PreparedSubject>, RecommendationError> {
    if subjects.len() > super::MAX_BATCH {
        return Err(RecommendationError::BatchTooLarge);
    }
    validate_bindings(subjects)?;
    let mut prepared = Vec::new();
    prepared
        .try_reserve_exact(subjects.len())
        .map_err(|_| RecommendationError::Allocation)?;
    for (index, (evidence, key, provenance)) in subjects.iter().enumerate() {
        if subjects
            .iter()
            .take(index)
            .any(|(_, previous_key, _)| previous_key == key)
        {
            continue;
        }
        let item = consume(check, *evidence);
        prepared.push(prepare_classified(
            check,
            evidence,
            key,
            *provenance,
            item.classification,
        )?);
    }
    Ok(prepared)
}

/// The assessment view for one prepared subject: a complete section holding
/// the real finding, with eligible resource coverage and the source link.
pub fn assessment_view<'a>(
    subject: &'a PreparedSubject,
) -> Result<AssessmentView<'a>, RecommendationError> {
    let coverage = [crate::evidence::view::ResourceCoverageEvidence::new(
        &subject.key,
        Eligibility::Eligible,
        true,
        &subject.evidence_source,
    )];
    let mut builder = ViewBuilder::new();
    builder
        .add_section(crate::evidence::view::SectionInput {
            id: super::SECTION_ID,
            status: crate::evidence::view::SectionStatus::Complete,
            findings: std::slice::from_ref(&subject.finding),
            eligible_resources: crate::evidence::view::ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: crate::evidence::view::ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: crate::evidence::view::ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: std::slice::from_ref(&(&subject.key, subject.evidence_source.as_slice())),
            scope_explanations: &[],
            observed_at_ms: subject.observed_at_ms,
        })
        .map_err(RecommendationError::View)?;
    Ok(builder.finish())
}

/// The savings recommendation for a prepared subject through its view: binds
/// the real finding (stable id, provenance, period) and carries the resolved
/// USD amount only when priced. Other currency codes are rejected because no
/// conversion rate is established by this evidence boundary.
pub fn recommendation_input<'data>(
    view: &AssessmentView<'data>,
    subject: &'data PreparedSubject,
    currency: &'data str,
) -> Result<SavingsRecommendationInput<'data>, RecommendationError> {
    let finding: FindingView<'data> = view
        .sections()
        .iter()
        .flat_map(|section| section.findings().iter().copied())
        .next()
        .ok_or(RecommendationError::NotEligible)?;
    if finding.stable_id() != subject.finding.stable_id() {
        return Err(RecommendationError::NotEligible);
    }
    if currency != "USD" {
        return Err(RecommendationError::CurrencyMismatch);
    }
    SavingsRecommendationInput::new(
        finding,
        Some(subject.amount.as_str()),
        currency,
        BillingPeriod::Monthly,
    )
    .map_err(RecommendationError::Amount)
}
