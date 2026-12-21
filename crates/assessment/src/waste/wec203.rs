//! EC2 waste slice: `legacy_generation_price_gap` and
//! `burstable_credit_premium`.
//!
//! The policy decision lives in [`core`]; this module only binds AWS-typed
//! evidence to it and projects the outcome. Legacy gaps are priced with the
//! current price index over the exact proven billed hours. Burstable-credit
//! premiums remain unpriced until an authoritative surplus-credit billing
//! record can be bound to the deployed subject and evidence period; an ordinary
//! price quote is not credit evidence. Unknown stays `NotAssessed` — never
//! recast as zero, a loss, or an estimate. Each subject matches at most one ID.

#[path = "wec203_core.rs"]
pub mod core;

pub use core::{CheckId, Exclusion, Family, Generation};
use core::{
    Classification, EvidenceFacts, InstanceProfile, MONEY_SCALE, NotAssessedReason,
    ObservationWindow, PolicyConfig, Remediation,
};

use crate::evidence::fact::EvidenceReference;
use crate::evidence::view::FindingView;
use crate::prices::p01::{Currency, Money, PricedAmount, Unit, UsageQuantity};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p04::{
    EC2_FAMILY, Ec2Query, LicenseModel, OperatingSystem, Platform, Tenancy, price_ec2_hours,
};
use inventory_core::inventory::{Region, ResourceKey};
use inventory_fleet_core::Partition;

/// Minimum metered window before either check may price a subject: one 30-day
/// billing period.
pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
/// Minimum priced delta for a `Priced` outcome: one currency unit.
pub const SAVINGS_THRESHOLD_SCALED: i128 = MONEY_SCALE;

/// Billing scope the price join must prove. `platform`, operating system,
/// tenancy, license model, instant, and currency must all match the source
/// evidence exactly; the price index must cover the deployed region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegacyPricing<'a> {
    pub index: &'a PriceIndex,
    pub region: &'a Region,
    pub partition: Partition,
    pub platform: Platform,
    pub operating_system: OperatingSystem,
    pub tenancy: Tenancy,
    pub license_model: LicenseModel,
    pub currency: Currency,
    pub at: PriceInstant,
}

/// Unverified credit-shaped values accepted for compatibility with existing
/// callers. This policy has no authoritative surplus-credit source binding,
/// so these values are never used to classify or publish a credit premium.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreditCharge {
    pub hours: UsageQuantity,
    pub amount: PricedAmount,
}

/// Proven per-subject evidence. Absent fields mean unknown, never zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ec2Evidence<'a> {
    /// Deployed resource and its exact stable subject identity.
    pub resource: &'a ResourceKey,
    pub subject_key: &'a str,
    /// Evidence reference backing this assessment.
    pub evidence_reference: EvidenceReference,
    /// Billing period the evidence covers.
    pub evidence_period: u64,
    /// Deployed instance type, e.g. `m3.large` or `t3.small`.
    pub deployed_instance_type: &'a str,
    /// Same-size current-generation replacement for the legacy gap; `None`
    /// when the deployed instance is burstable or no target is resolved.
    pub target_instance_type: Option<&'a str>,
    /// Exact metered window; `None` when the window is not proven.
    pub observation: Option<ObservationWindow>,
    /// Proven billed instance hours for the legacy gap; `None` when unknown.
    pub billed_hours: Option<UsageQuantity>,
    /// Proven pricing scope for the legacy gap; `None` when unresolved.
    pub legacy_pricing: Option<LegacyPricing<'a>>,
    /// Unverified caller-supplied credit-shaped values. No authoritative
    /// subject- and period-bound CUR record is currently accepted here.
    pub credit: Option<CreditCharge>,
    pub exclusion: Option<Exclusion>,
}

/// The one assessment outcome for a subject under one check ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentOutcome<'a> {
    pub check_id: CheckId,
    pub resource: &'a ResourceKey,
    pub subject_key: &'a str,
    pub evidence_reference: EvidenceReference,
    pub evidence_period: u64,
    /// Currency proven by this check's pricing evidence, when available.
    pub currency: Option<Currency>,
    pub classification: Classification,
    pub lookback_hours: Option<i128>,
    pub remediation: Option<Remediation>,
}

impl<'a> AssessmentOutcome<'a> {
    /// The priced savings, when and only when the classification is priced.
    pub fn savings_scaled(&self) -> Option<i128> {
        self.classification.savings_scaled()
    }
}

/// One priced component for a projection, expressed in the proven pricing
/// currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricedComponent {
    /// The same-size current-generation replacement is cheaper for the
    /// proven billed window.
    LegacyGap(Money),
    /// The billed surplus-credit charge is the premium itself.
    BurstablePremium(Money),
}

impl PricedComponent {
    pub const fn amount(self) -> Money {
        match self {
            Self::LegacyGap(savings) | Self::BurstablePremium(savings) => savings,
        }
    }

    pub const fn currency(self) -> Currency {
        self.amount().currency()
    }

    pub const fn unit(self) -> &'static str {
        match self {
            Self::LegacyGap(_) => "hourly-cost",
            Self::BurstablePremium(_) => "credit-charge",
        }
    }

    pub const fn source(self) -> &'static str {
        match self {
            Self::LegacyGap(_) => "inventory+price-index",
            Self::BurstablePremium(_) => "billing-ledger",
        }
    }
}

/// Why no priced component exists for this assessment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpriced {
    BelowThreshold(i128),
    NotAssessed(NotAssessedReason),
    NotEligible,
    Excluded,
}

impl AssessmentOutcome<'_> {
    pub fn unpriced(&self) -> Option<Unpriced> {
        match self.classification {
            Classification::Priced { .. } => None,
            Classification::BelowThreshold { delta_scaled } => {
                Some(Unpriced::BelowThreshold(delta_scaled))
            }
            Classification::NotAssessed(reason) => Some(Unpriced::NotAssessed(reason)),
            Classification::NotEligible => Some(Unpriced::NotEligible),
            Classification::Excluded => Some(Unpriced::Excluded),
        }
    }
}

/// Parse the same stable AWS tokens used by the ID-specific proof.
pub fn profile_for(instance_type: &str) -> Option<InstanceProfile> {
    let (family_token, size) = instance_type.split_once('.')?;
    core::profile_for_parts(family_token, size)
}

/// The exact stable check-table row backing each ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub check_id: CheckId,
    pub source: &'static str,
    pub unit: &'static str,
    pub signal: &'static str,
    pub default_threshold_scaled: i128,
    pub default_lookback_hours: i128,
    pub exclusions_blocked: &'static str,
    pub remediation: &'static str,
}

const LEGACY_GENERATION_PRICE_GAP_SPEC: CheckSpec = CheckSpec {
    check_id: CheckId::LegacyGenerationPriceGap,
    source: "inventory+price-index",
    unit: "hourly-cost",
    signal: "legacy-generation hourly rate above the same-size current-generation rate",
    default_threshold_scaled: SAVINGS_THRESHOLD_SCALED,
    default_lookback_hours: REQUIRED_LOOKBACK_HOURS,
    exclusions_blocked: "protection|retention",
    remediation: core::Remediation::UpgradeLegacyInstance.guidance(),
};

const BURSTABLE_CREDIT_PREMIUM_SPEC: CheckSpec = CheckSpec {
    check_id: CheckId::BurstableCreditPremium,
    source: "billing-ledger",
    unit: "credit-charge",
    signal: "billed surplus (unbanked) CPU credits over the proven window",
    default_threshold_scaled: SAVINGS_THRESHOLD_SCALED,
    default_lookback_hours: REQUIRED_LOOKBACK_HOURS,
    exclusions_blocked: "protection|retention",
    remediation: core::Remediation::ReclaimBurstableCredit.guidance(),
};

pub const CHECK_TABLE: [CheckSpec; 2] = [
    LEGACY_GENERATION_PRICE_GAP_SPEC,
    BURSTABLE_CREDIT_PREMIUM_SPEC,
];

/// Registration rows for the assessment module, in registration order.
pub fn registration_entries() -> &'static [CheckSpec; 2] {
    &CHECK_TABLE
}

pub fn spec_for(check: CheckId) -> &'static CheckSpec {
    match check {
        CheckId::LegacyGenerationPriceGap => &LEGACY_GENERATION_PRICE_GAP_SPEC,
        CheckId::BurstableCreditPremium => &BURSTABLE_CREDIT_PREMIUM_SPEC,
    }
}

fn rule_id_for(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::LegacyGenerationPriceGap => b"aws.ec2.legacy_generation_price_gap",
        CheckId::BurstableCreditPremium => b"aws.ec2.burstable_credit_premium",
    }
}

fn legacy_index_cost<'a>(
    pricing: LegacyPricing<'a>,
    instance_type: &'a str,
    hours: UsageQuantity,
) -> Option<Money> {
    let index = pricing.index;
    let region = pricing.region;
    let query = Ec2Query {
        partition: pricing.partition,
        family: EC2_FAMILY,
        instance_type,
        platform: pricing.platform,
        region,
        operating_system: pricing.operating_system,
        tenancy: pricing.tenancy,
        license_model: pricing.license_model,
        hours,
        currency: pricing.currency,
        at: pricing.at,
    };
    price_ec2_hours(index, query)
        .ok()
        .map(|price| price.amount())
}

fn outcome_currency(check: CheckId, evidence: &Ec2Evidence<'_>) -> Option<Currency> {
    match check {
        CheckId::LegacyGenerationPriceGap => {
            evidence.legacy_pricing.map(|pricing| pricing.currency)
        }
        CheckId::BurstableCreditPremium => None,
    }
}

fn invalid_hour_units(check: CheckId, evidence: &Ec2Evidence<'_>) -> bool {
    match check {
        CheckId::LegacyGenerationPriceGap => evidence
            .billed_hours
            .is_some_and(|hours| hours.unit() != Unit::Hours),
        CheckId::BurstableCreditPremium => false,
    }
}

fn legacy_config() -> PolicyConfig {
    PolicyConfig {
        required_lookback_hours: REQUIRED_LOOKBACK_HOURS,
        savings_threshold_scaled: SAVINGS_THRESHOLD_SCALED,
    }
}

/// Classify one subject for one check ID without touching pricing; the
/// outcome carries the exact binding so callers can link it to a finding.
pub fn assess_one<'a>(check: CheckId, evidence: &Ec2Evidence<'a>) -> AssessmentOutcome<'a> {
    let currency = outcome_currency(check, evidence);
    let deployed = match profile_for(evidence.deployed_instance_type) {
        Some(profile) => profile,
        None => {
            return AssessmentOutcome {
                check_id: check,
                resource: evidence.resource,
                subject_key: evidence.subject_key,
                evidence_reference: evidence.evidence_reference,
                evidence_period: evidence.evidence_period,
                currency,
                classification: Classification::NotEligible,
                lookback_hours: None,
                remediation: None,
            };
        }
    };
    if invalid_hour_units(check, evidence) {
        return AssessmentOutcome {
            check_id: check,
            resource: evidence.resource,
            subject_key: evidence.subject_key,
            evidence_reference: evidence.evidence_reference,
            evidence_period: evidence.evidence_period,
            currency,
            classification: Classification::NotAssessed(NotAssessedReason::InvalidUnit),
            lookback_hours: None,
            remediation: None,
        };
    }
    let target = evidence.target_instance_type.and_then(profile_for);
    let (legacy_cost_scaled, target_cost_scaled) = match (
        evidence.legacy_pricing,
        evidence.billed_hours,
        evidence.target_instance_type,
    ) {
        (Some(pricing), Some(hours), Some(target_type)) => (
            legacy_index_cost(pricing, evidence.deployed_instance_type, hours)
                .map(|cost| cost.scaled_units()),
            legacy_index_cost(pricing, target_type, hours).map(|cost| cost.scaled_units()),
        ),
        _ => (None, None),
    };
    let facts = EvidenceFacts {
        observation: evidence.observation,
        billed_hours_scaled: evidence
            .billed_hours
            .map(|hours| hours.amount().scaled_units()),
        legacy_cost_scaled,
        target_cost_scaled,
        // No authority type in this policy proves surplus-credit billing,
        // quantity, deployed subject, or billing-period scope. Never pass a
        // caller-supplied amount into the classifier as a credit charge.
        credit_hours_scaled: None,
        credit_cost_scaled: None,
        exclusion: evidence.exclusion,
    };
    let assessment = core::classify(check, deployed, target, facts, legacy_config());
    AssessmentOutcome {
        check_id: assessment.check_id,
        resource: evidence.resource,
        subject_key: evidence.subject_key,
        evidence_reference: evidence.evidence_reference,
        evidence_period: evidence.evidence_period,
        currency,
        classification: assessment.classification,
        lookback_hours: assessment.lookback_hours,
        remediation: assessment.remediation,
    }
}

/// The check table's eligible kinds are disjoint, so a subject is assessed by
/// at most one ID; the other ID yields `NotEligible` and no savings claim.
pub fn assess_all<'a>(evidence: &Ec2Evidence<'a>) -> Vec<AssessmentOutcome<'a>> {
    CHECK_TABLE
        .iter()
        .map(|spec| assess_one(spec.check_id, evidence))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceBatchError {
    ConflictingDuplicateEvidence,
}

impl std::fmt::Display for EvidenceBatchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ConflictingDuplicateEvidence => {
                formatter.write_str("conflicting duplicate evidence for one EC2 subject")
            }
        }
    }
}

impl std::error::Error for EvidenceBatchError {}

fn same_subject(left: &Ec2Evidence<'_>, right: &Ec2Evidence<'_>) -> bool {
    left.resource == right.resource && left.subject_key == right.subject_key
}

/// Duplicate identity includes the deployed inputs, not just derived outcomes.
/// Equal-duration windows at different times and different deployed instance
/// types therefore remain conflicting evidence for one subject.
fn duplicate_evidence_matches(left: &Ec2Evidence<'_>, right: &Ec2Evidence<'_>) -> bool {
    left == right
}

/// Assess a batch with exact duplicate observations collapsed by subject.
/// Conflicting observations for one subject are rejected before any outcome is
/// returned, so a valid observation cannot mask a later adverse one.
pub fn assess_many<'a>(
    evidence: &[Ec2Evidence<'a>],
) -> Result<Vec<AssessmentOutcome<'a>>, EvidenceBatchError> {
    let mut unique: Vec<&Ec2Evidence<'a>> = Vec::new();
    for candidate in evidence {
        let mut duplicate = false;
        for existing in unique.iter().copied() {
            if !same_subject(existing, candidate) {
                continue;
            }
            if !duplicate_evidence_matches(existing, candidate) {
                return Err(EvidenceBatchError::ConflictingDuplicateEvidence);
            }
            duplicate = true;
            break;
        }
        if !duplicate {
            unique.push(candidate);
        }
    }
    Ok(unique
        .into_iter()
        .flat_map(|evidence| assess_all(evidence))
        .collect())
}

/// The priced component for this assessment, if any. `None` means no billing
/// claim exists for the subject; it never means zero.
pub fn priced_component(check: CheckId, evidence: &Ec2Evidence<'_>) -> Option<PricedComponent> {
    let outcome = assess_one(check, evidence);
    let savings = outcome.savings_scaled()?;
    let currency = outcome.currency?;
    Some(match check {
        CheckId::LegacyGenerationPriceGap => {
            PricedComponent::LegacyGap(Money::new(savings, currency))
        }
        CheckId::BurstableCreditPremium => {
            PricedComponent::BurstablePremium(Money::new(savings, currency))
        }
    })
}

/// Aggregate priced savings across priced outcomes; `None` on overflow rather
/// than a silent wrap. Unpriced outcomes contribute no amount, never a fake
/// zero savings claim.
pub fn total_savings_scaled(outcomes: &[AssessmentOutcome<'_>]) -> Option<i128> {
    outcomes
        .iter()
        .filter_map(|outcome| outcome.savings_scaled())
        .try_fold(0i128, |acc, amount| acc.checked_add(amount))
}

/// The billing period a projection is emitted under.
pub type BillingPeriod = crate::report::csv::savings::BillingPeriod;

#[derive(Clone, Debug, PartialEq)]
struct ProjectionBinding<'a> {
    check_id: CheckId,
    resource: &'a ResourceKey,
    subject_key: &'a str,
    evidence_reference: EvidenceReference,
    evidence_period: u64,
    finding: FindingView<'a>,
    amount_scaled: Option<i128>,
    currency: Currency,
    billing_period: BillingPeriod,
}

/// The projection a consumer needs to emit a savings recommendation. Amount
/// is present exactly when the assessment is priced, in the proven currency.
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsProjection<'a> {
    pub check_id: CheckId,
    pub resource: &'a ResourceKey,
    pub subject_key: &'a str,
    pub evidence_reference: EvidenceReference,
    pub evidence_period: u64,
    pub finding: FindingView<'a>,
    pub amount: Option<String>,
    pub currency: &'a str,
    pub billing_period: BillingPeriod,
    // Private snapshot: encoding rejects changes to every validated field.
    binding: ProjectionBinding<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionError {
    UnboundEvidence,
    InvalidCurrency,
    MissingCurrency,
    CurrencyMismatch,
    TamperedProjection,
    AmountTooLarge,
    SubjectKeyMismatch,
    EvidencePeriodMismatch,
    EvidenceReferenceMismatch,
    RuleIdMismatch,
    BillingPeriodMismatch,
    Report(crate::report::csv::savings::SavingsProjectionError),
}

impl std::fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for ProjectionError {}

impl ProjectionError {
    pub fn message(self) -> &'static str {
        match self {
            Self::UnboundEvidence => {
                "savings projection has no exact evidence binding for this finding"
            }
            Self::InvalidCurrency => {
                "savings projection currency is not a three-letter uppercase code"
            }
            Self::MissingCurrency => "savings outcome has no proven pricing currency",
            Self::CurrencyMismatch => {
                "savings projection currency differs from the proven pricing currency"
            }
            Self::TamperedProjection => {
                "savings projection amount or identity changed after validation"
            }
            Self::AmountTooLarge => "savings amount exceeds the report bound",
            Self::SubjectKeyMismatch => "finding subject key does not match the deployed resource",
            Self::EvidencePeriodMismatch => "finding period does not match the evidence period",
            Self::EvidenceReferenceMismatch => {
                "finding evidence reference does not match the evidence binding"
            }
            Self::RuleIdMismatch => "finding rule does not match the assessment check",
            Self::BillingPeriodMismatch => {
                "savings billing period does not match the measured observation window"
            }
            Self::Report(_) => "savings report encoding failed",
        }
    }
}

/// `BillingPeriod` has calendar semantics, but this evidence contains only a
/// fixed-hour lookback. It proves the configured 30-day (720-hour) monthly
/// window, not exact hourly, weekly, quarterly, or annual boundaries.
fn period_matches_proven_window(period: BillingPeriod, lookback_hours: Option<i128>) -> bool {
    let policy_period = match period {
        BillingPeriod::Hourly => core::ReportPeriod::Hourly,
        BillingPeriod::Daily => core::ReportPeriod::Daily,
        BillingPeriod::Weekly => core::ReportPeriod::Weekly,
        BillingPeriod::Monthly => core::ReportPeriod::Monthly,
        BillingPeriod::Quarterly => core::ReportPeriod::Quarterly,
        BillingPeriod::Annual => core::ReportPeriod::Annual,
    };
    core::report_period_matches_window(policy_period, lookback_hours)
}

/// Exact decimal text for a non-negative scaled amount: ten fractional
/// digits, trailing zeros kept so the value round-trips at the money scale.
/// `None` only when the digits themselves would overflow the format bound.
fn amount_text(savings: i128) -> Option<String> {
    if savings < 0 {
        return None;
    }
    let units = savings / MONEY_SCALE;
    let fraction = savings % MONEY_SCALE;
    let text = if fraction == 0 {
        format!("{units}.0000000000")
    } else {
        format!("{units}.{fraction:010}")
    };
    if text.len() <= crate::report::csv::savings::MAX_SAVINGS_AMOUNT_BYTES {
        Some(text)
    } else {
        None
    }
}

/// The existing report input for this projection, ready for
/// `SavingsRecommendationInput::new`. Requires exact subject, period, and
/// evidence-reference binding on the finding; unpriced outcomes yield `None`
/// rather than an invented zero.
pub fn recommendation_projection<'a>(
    outcome: &AssessmentOutcome<'a>,
    finding: FindingView<'a>,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsProjection<'a>, ProjectionError> {
    if finding.resource() != outcome.resource {
        return Err(ProjectionError::UnboundEvidence);
    }
    if finding.finding().subject_key() != outcome.subject_key.as_bytes() {
        return Err(ProjectionError::SubjectKeyMismatch);
    }
    if finding.finding().period() != outcome.evidence_period {
        return Err(ProjectionError::EvidencePeriodMismatch);
    }
    if finding.finding().selected_provenance().evidence_reference() != outcome.evidence_reference {
        return Err(ProjectionError::EvidenceReferenceMismatch);
    }
    if finding.finding().rule_id() != rule_id_for(outcome.check_id) {
        return Err(ProjectionError::RuleIdMismatch);
    }
    let requested_currency =
        Currency::parse(currency).map_err(|_| ProjectionError::InvalidCurrency)?;
    let savings = outcome.savings_scaled();
    if savings.is_some() && !period_matches_proven_window(billing_period, outcome.lookback_hours) {
        return Err(ProjectionError::BillingPeriodMismatch);
    }
    match (outcome.currency, savings) {
        (Some(proven_currency), _) if requested_currency != proven_currency => {
            return Err(ProjectionError::CurrencyMismatch);
        }
        (None, Some(_)) => return Err(ProjectionError::MissingCurrency),
        _ => {}
    }
    let amount = match savings {
        Some(savings) => Some(amount_text(savings).ok_or(ProjectionError::AmountTooLarge)?),
        None => None,
    };
    Ok(SavingsProjection {
        check_id: outcome.check_id,
        resource: outcome.resource,
        subject_key: outcome.subject_key,
        evidence_reference: outcome.evidence_reference,
        evidence_period: outcome.evidence_period,
        finding,
        amount,
        currency,
        billing_period,
        binding: ProjectionBinding {
            check_id: outcome.check_id,
            resource: outcome.resource,
            subject_key: outcome.subject_key,
            evidence_reference: outcome.evidence_reference,
            evidence_period: outcome.evidence_period,
            finding,
            amount_scaled: savings,
            currency: requested_currency,
            billing_period,
        },
    })
}

/// Encode one validated projection through the existing share-safe CSV path.
pub fn encode_savings_projection(
    view: &crate::evidence::view::AssessmentView<'_>,
    safe_report: &crate::report::redaction::ShareSafeReport<'_>,
    projection: &SavingsProjection<'_>,
) -> Result<String, ProjectionError> {
    let input = recommendation_input(projection)?;
    crate::report::csv::savings::encode_savings_csv(view, safe_report, &[input])
        .map_err(ProjectionError::Report)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssessmentReportError {
    TooManyEvidence { actual: usize, max: usize },
    Evidence(EvidenceBatchError),
    UnboundEvidence,
    Allocation,
    Projection(ProjectionError),
    Report(crate::report::csv::savings::SavingsProjectionError),
}

impl std::fmt::Display for AssessmentReportError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyEvidence { actual, max } => {
                write!(
                    formatter,
                    "EC2 evidence batch has {actual} entries, max {max}"
                )
            }
            Self::Evidence(error) => write!(formatter, "EC2 evidence batch failed: {error}"),
            Self::UnboundEvidence => formatter
                .write_str("assessment outcome has no exact finding in the requested report"),
            Self::Allocation => formatter.write_str("unable to allocate EC2 savings report"),
            Self::Projection(error) => write!(formatter, "EC2 savings projection failed: {error}"),
            Self::Report(error) => write!(formatter, "EC2 savings report failed: {error}"),
        }
    }
}

impl std::error::Error for AssessmentReportError {}

/// Assess unique subject evidence and build one share-safe savings CSV. Exact
/// duplicates collapse; any conflict rejects the whole batch before output.
pub fn encode_assessment_batch<'a>(
    view: &crate::evidence::view::AssessmentView<'a>,
    safe_report: &crate::report::redaction::ShareSafeReport<'a>,
    evidence: &[Ec2Evidence<'a>],
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<String, AssessmentReportError> {
    const MAX_BATCH: usize = crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS;
    if evidence.len() > MAX_BATCH {
        return Err(AssessmentReportError::TooManyEvidence {
            actual: evidence.len(),
            max: MAX_BATCH,
        });
    }
    let outcomes = assess_many(evidence).map_err(AssessmentReportError::Evidence)?;
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(outcomes.len())
        .map_err(|_| AssessmentReportError::Allocation)?;
    for outcome in outcomes
        .iter()
        .filter(|outcome| outcome.classification != Classification::NotEligible)
    {
        let finding = view
            .findings()
            .find(|finding| {
                finding.resource() == outcome.resource
                    && finding.finding().subject_key() == outcome.subject_key.as_bytes()
                    && finding.finding().period() == outcome.evidence_period
                    && finding.finding().selected_provenance().evidence_reference()
                        == outcome.evidence_reference
                    && finding.finding().rule_id() == spec_for(outcome.check_id).rule_id
            })
            .ok_or(AssessmentReportError::UnboundEvidence)?;
        let projection = recommendation_projection(&outcome, finding, currency, billing_period)
            .map_err(AssessmentReportError::Projection)?;
        let input = recommendation_input(&projection).map_err(AssessmentReportError::Projection)?;
        recommendations.push(input);
    }
    crate::report::csv::savings::encode_savings_csv(view, safe_report, &recommendations)
        .map_err(AssessmentReportError::Report)
}

fn recommendation_input<'a>(
    projection: &SavingsProjection<'a>,
) -> Result<crate::report::csv::savings::SavingsRecommendationInput<'a>, ProjectionError> {
    let binding = &projection.binding;
    if projection.check_id != binding.check_id
        || projection.resource != binding.resource
        || projection.subject_key != binding.subject_key
        || projection.evidence_reference != binding.evidence_reference
        || projection.evidence_period != binding.evidence_period
        || projection.finding != binding.finding
        || projection.billing_period != binding.billing_period
    {
        return Err(ProjectionError::TamperedProjection);
    }
    let expected_amount = match binding.amount_scaled {
        Some(savings) => Some(amount_text(savings).ok_or(ProjectionError::AmountTooLarge)?),
        None => None,
    };
    if projection.amount.as_deref() != expected_amount.as_deref() {
        return Err(ProjectionError::TamperedProjection);
    }
    let requested_currency =
        Currency::parse(projection.currency).map_err(|_| ProjectionError::InvalidCurrency)?;
    if requested_currency != binding.currency {
        return Err(ProjectionError::CurrencyMismatch);
    }
    crate::report::csv::savings::SavingsRecommendationInput::new(
        projection.finding,
        projection.amount.as_deref(),
        projection.currency,
        projection.billing_period,
    )
    .map_err(|error| match error {
        crate::report::csv::savings::SavingsInputError::InvalidAmount => {
            ProjectionError::AmountTooLarge
        }
        crate::report::csv::savings::SavingsInputError::InvalidCurrency => {
            ProjectionError::InvalidCurrency
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn burstable_profile_preserves_the_exact_small_size() -> Result<(), &'static str> {
        let profile =
            profile_for("t3.small").ok_or("expected t3.small to be a supported EC2 type")?;
        assert_eq!(profile.family, Family::Burstable);
        assert_eq!(profile.generation, Generation::Current);
        assert_eq!(profile.size_code, core::SizeCode::Small);
        Ok(())
    }
}
