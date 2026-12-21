//! EC2 Savings Plan coverage scope hygiene.
//!
//! This is a pure assessment of explicit aggregate (unscoped) AWS coverage
//! evidence for a deployed EC2 instance. The hygiene finding is never itself a
//! savings claim. An observed on-demand component is emitted only when the
//! CUR2 usage quantity is scoped to this resource and coverage period and has
//! an exact on-demand price; it is labeled observed spend, not avoidable savings. Assessment is
//! pure; `publish` is the explicit FindingLog/CSV consuming path.

use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext,
    EvidenceReference, FactError, Finding, FindingLog, NextAction, ObservationKey, ReasonCode,
};
use crate::prices::p01::{Money, Unit, UsageQuantity};
use crate::report::csv::field::{FieldError, append_field};
use inventory_core::inventory::ResourceKey;
use inventory_fleet_core::Partition;
use thiserror::Error;
#[path = "wec208/decision.rs"]
mod decision;
pub use decision::{CoverageScope, NotAssessedReason};

pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
pub const LOW_COVERAGE_THRESHOLD_PERMILLE: i128 = 950;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ComputePlanUnscopedCoverage,
    Ec2InstancePlanUnscopedCoverage,
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ComputePlanUnscopedCoverage => "wec208.compute_plan_unscoped_coverage",
            Self::Ec2InstancePlanUnscopedCoverage => "wec208.ec2_instance_plan_unscoped_coverage",
        }
    }

    pub const fn finding_rule_id(self) -> &'static [u8] {
        match self {
            Self::ComputePlanUnscopedCoverage => b"wec208.compute_plan_unscoped_coverage",
            Self::Ec2InstancePlanUnscopedCoverage => b"wec208.ec2_instance_plan_unscoped_coverage",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanKind {
    Compute,
    Ec2Instance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protection,
    Retention,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwsSource {
    CostExplorerSavingsPlansCoverage,
    Cur2LineItems,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalUnit {
    CoveragePermille,
    BilledHours,
    UsdMicros,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub plan_kind: PlanKind,
    pub aws_source: [AwsSource; 2],
    pub signal_unit: SignalUnit,
    pub threshold_permille: i128,
    pub lookback_hours: i128,
    pub exclusions: &'static [Exclusion],
    pub remediation: &'static str,
}

const EXCLUSIONS: &[Exclusion] = &[Exclusion::Protection, Exclusion::Retention];
const COMPUTE_POLICY: Policy = Policy {
    id: CheckId::ComputePlanUnscopedCoverage,
    eligible_kind: "AWS::EC2::Instance",
    plan_kind: PlanKind::Compute,
    aws_source: [
        AwsSource::CostExplorerSavingsPlansCoverage,
        AwsSource::Cur2LineItems,
    ],
    signal_unit: SignalUnit::CoveragePermille,
    threshold_permille: LOW_COVERAGE_THRESHOLD_PERMILLE,
    lookback_hours: REQUIRED_LOOKBACK_HOURS,
    exclusions: EXCLUSIONS,
    remediation: "Review account and workload scope for Compute Savings Plans",
};
const EC2_INSTANCE_POLICY: Policy = Policy {
    id: CheckId::Ec2InstancePlanUnscopedCoverage,
    eligible_kind: "AWS::EC2::Instance",
    plan_kind: PlanKind::Ec2Instance,
    aws_source: [
        AwsSource::CostExplorerSavingsPlansCoverage,
        AwsSource::Cur2LineItems,
    ],
    signal_unit: SignalUnit::CoveragePermille,
    threshold_permille: LOW_COVERAGE_THRESHOLD_PERMILLE,
    lookback_hours: REQUIRED_LOOKBACK_HOURS,
    exclusions: EXCLUSIONS,
    remediation: "Review region and instance-family scope for EC2 Instance Savings Plans",
};
pub const POLICIES: [Policy; 2] = [COMPUTE_POLICY, EC2_INSTANCE_POLICY];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceEvidence<'a> {
    /// Exact price-index result, already resolved against the deployed
    /// instance's EC2 dimensions and the same billed hours.
    pub ec2: Option<crate::prices::p04::Ec2Price<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Cur2UsageEvidence<'a> {
    /// Resource identity from the actual CUR2 Usage line.
    pub resource: &'a ResourceKey,
    /// Billing period from the actual CUR2 Usage line.
    pub period: u64,
    /// Usage quantity and source unit from the actual CUR2 Usage line.
    pub hours: UsageQuantity,
}

#[derive(Clone, Copy, Debug)]
pub struct Evidence<'a> {
    pub resource: &'a ResourceKey,
    /// Stable resource identity from the deployed inventory, e.g. `i-...`.
    pub subject_key: &'a str,
    pub deployed_instance_type: &'a str,
    pub platform: crate::prices::p04::Platform,
    pub operating_system: crate::prices::p04::OperatingSystem,
    pub tenancy: crate::prices::p04::Tenancy,
    pub license_model: crate::prices::p04::LicenseModel,
    pub price_partition: Partition,
    pub price_at: crate::prices::p02::PriceInstant,
    pub currency: crate::prices::p01::Currency,
    pub plan_kind: PlanKind,
    pub coverage_scope: CoverageScope,
    /// Coverage fraction in thousandths of one percent (1000 == 100%).
    pub coverage_permille: Option<i128>,
    /// Complete Cost Explorer/CUR2 interval in hours.
    pub lookback_hours: Option<i128>,
    /// Actual CUR2 Usage evidence bound to the resource and billing period.
    pub on_demand_usage: Option<Cur2UsageEvidence<'a>>,
    /// Billing period attached to the coverage observation.
    pub coverage_period: Option<u64>,
    pub price: PriceEvidence<'a>,
    pub exclusion: Option<Exclusion>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedCost {
    Priced(Money),
    Unpriced(NotAssessedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Aggregate coverage below threshold; observed cost is a current-period
    /// cost component and must not be reported as savings.
    Flagged {
        observed_on_demand_cost: ObservedCost,
    },
    BelowThreshold,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub id: CheckId,
    pub resource: &'a ResourceKey,
    pub subject_key: &'a str,
    pub outcome: Outcome,
}

pub const fn policy(id: CheckId) -> &'static Policy {
    match id {
        CheckId::ComputePlanUnscopedCoverage => &COMPUTE_POLICY,
        CheckId::Ec2InstancePlanUnscopedCoverage => &EC2_INSTANCE_POLICY,
    }
}

/// Assess one fresh (ID, deployed subject) pair. Unknown evidence is not
/// interpreted as zero. The amount is only observed on-demand spend, never a
/// forecast of Savings Plan savings.
pub fn assess<'a>(id: CheckId, evidence: &'a Evidence<'a>) -> Assessment<'a> {
    let result = |outcome| Assessment {
        id,
        resource: evidence.resource,
        subject_key: evidence.subject_key,
        outcome,
    };
    if evidence.resource.kind.as_str() != policy(id).eligible_kind
        || evidence.subject_key != evidence.resource.id.as_str()
        || evidence.deployed_instance_type.is_empty()
        || evidence.plan_kind != policy(id).plan_kind
    {
        return result(Outcome::NotEligible);
    }
    match evidence.exclusion {
        Some(Exclusion::Protection) => {
            return result(Outcome::NotAssessed(NotAssessedReason::Protected));
        }
        Some(Exclusion::Retention) => {
            return result(Outcome::NotAssessed(NotAssessedReason::Retained));
        }
        None => {}
    }
    match decision::classify_coverage(
        evidence.coverage_scope,
        evidence.coverage_permille,
        evidence.lookback_hours,
        REQUIRED_LOOKBACK_HOURS,
        LOW_COVERAGE_THRESHOLD_PERMILLE,
    ) {
        decision::CoverageDecision::Flagged => {}
        decision::CoverageDecision::BelowThreshold => return result(Outcome::BelowThreshold),
        decision::CoverageDecision::NotEligible => return result(Outcome::NotEligible),
        decision::CoverageDecision::NotAssessed(failure) => {
            let reason = match failure {
                decision::CoverageFailure::MissingCoverageObservation => {
                    NotAssessedReason::MissingCoverageObservation
                }
                decision::CoverageFailure::MissingLookback => NotAssessedReason::MissingLookback,
                decision::CoverageFailure::InvalidQuantity => NotAssessedReason::InvalidQuantity,
                decision::CoverageFailure::IncompleteLookback => {
                    NotAssessedReason::IncompleteLookback
                }
            };
            return result(Outcome::NotAssessed(reason));
        }
    }
    let lookback = match evidence.lookback_hours {
        Some(value) => value,
        None => return result(Outcome::NotAssessed(NotAssessedReason::MissingLookback)),
    };
    let billed = evidence.on_demand_usage;
    if let Some(usage) = billed {
        if usage.resource != evidence.resource {
            return result(Outcome::NotAssessed(
                NotAssessedReason::MissingResourceBinding,
            ));
        }
    }
    let billed_period = billed.map(|usage| usage.period);
    let scaled_hours = match decision::validated_billed_hours(
        evidence.coverage_period,
        billed_period,
        billed.map(|usage| usage.hours.amount().scaled_units()),
        billed.is_some_and(|usage| usage.hours.unit() == Unit::Hours),
        lookback,
    ) {
        Ok(scaled) => scaled,
        Err(reason) => return result(Outcome::NotAssessed(reason)),
    };
    let hours = match UsageQuantity::new(
        Unit::Hours,
        crate::prices::p01::DecimalScaled::from_scaled(scaled_hours),
    ) {
        Ok(hours) => hours,
        Err(_) => return result(Outcome::NotAssessed(NotAssessedReason::InvalidQuantity)),
    };
    if evidence.currency != crate::prices::p01::Currency::USD {
        return result(Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(
                NotAssessedReason::PriceCurrencyMismatch,
            ),
        });
    }
    let Some(priced) = evidence.price.ec2 else {
        return result(Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(NotAssessedReason::MissingPrice),
        });
    };
    if priced.hours() != hours {
        return result(Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(NotAssessedReason::PriceUsageMismatch),
        });
    }
    if priced.source().partition() != evidence.price_partition {
        return result(Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(
                NotAssessedReason::PricePartitionMismatch,
            ),
        });
    }
    if priced.source().region() != &evidence.resource.region {
        return result(Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(NotAssessedReason::PriceRegionMismatch),
        });
    }
    if priced.rate().amount().currency() != crate::prices::p01::Currency::USD
        || priced.amount().currency() != crate::prices::p01::Currency::USD
    {
        return result(Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(
                NotAssessedReason::PriceCurrencyMismatch,
            ),
        });
    }
    if !priced
        .rate()
        .effective_interval()
        .contains_instant(evidence.price_at)
    {
        return result(Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(NotAssessedReason::PricePeriodMismatch),
        });
    }
    let dimensions_match =
        priced.offer().dimensions().iter().any(|(name, value)| {
            name == "instanceType" && value == evidence.deployed_instance_type
        }) && priced.offer().dimensions().iter().any(|(name, value)| {
            name == "operatingSystem"
                && value
                    == match evidence.operating_system {
                        crate::prices::p04::OperatingSystem::Linux => "Linux",
                        crate::prices::p04::OperatingSystem::Windows => "Windows",
                    }
        }) && priced.offer().dimensions().iter().any(|(name, value)| {
            name == "platform"
                && value
                    == match evidence.platform {
                        crate::prices::p04::Platform::Linux => "NA",
                        crate::prices::p04::Platform::Windows => "Windows",
                    }
        }) && priced.offer().dimensions().iter().any(|(name, value)| {
            name == "tenancy"
                && value
                    == match evidence.tenancy {
                        crate::prices::p04::Tenancy::Shared => "Shared",
                        crate::prices::p04::Tenancy::Dedicated => "Dedicated",
                        crate::prices::p04::Tenancy::Host => "Host",
                    }
        }) && priced.offer().dimensions().iter().any(|(name, value)| {
            name == "licenseModel"
                && value
                    == match evidence.license_model {
                        crate::prices::p04::LicenseModel::NoLicenseRequired => {
                            "No License required"
                        }
                        crate::prices::p04::LicenseModel::LicenseIncluded => "License included",
                        crate::prices::p04::LicenseModel::BringYourOwnLicense => {
                            "Bring your own license"
                        }
                    }
        });
    if !dimensions_match {
        return result(Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(
                NotAssessedReason::PriceDimensionMismatch,
            ),
        });
    }
    result(Outcome::Flagged {
        observed_on_demand_cost: ObservedCost::Priced(priced.amount()),
    })
}

/// Recompute independently for each stable ID; no cross-ID result reuse.
pub fn assess_all<'a>(evidence: &'a Evidence<'a>) -> [Assessment<'a>; 2] {
    [
        assess(CheckId::ComputePlanUnscopedCoverage, evidence),
        assess(CheckId::Ec2InstancePlanUnscopedCoverage, evidence),
    ]
}

#[derive(Clone, Copy, Debug)]
pub struct PublicationMetadata {
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
    pub confidence_permille: u16,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PublicationError {
    #[error(transparent)]
    Fact(#[from] FactError),
    #[error(transparent)]
    Csv(#[from] FieldError),
    #[error("observed cost is not exact non-negative USD micro-USD")]
    InvalidObservedCost,
    #[error("finding contains non-UTF-8 text")]
    InvalidFindingText,
    #[error("duplicate observation for {0:?}")]
    DuplicateObservation(ObservationKey),
    #[error("published finding disappeared for {0:?}")]
    MissingPublishedFinding(ObservationKey),
    #[error(
        "observation period {observation_period} does not match coverage period {coverage_period}"
    )]
    ObservationPeriodMismatch {
        observation_period: u64,
        coverage_period: u64,
    },
}

/// One row passed through the public EC2 waste publication boundary.
#[derive(Clone, Copy, Debug)]
pub struct PublicationRequest<'a> {
    pub id: CheckId,
    pub evidence: &'a Evidence<'a>,
    pub observation: PublicationMetadata,
}

/// Assess and publish a batch through the canonical finding log and CSV
/// encoder. Each row is evaluated independently and replaces only its own
/// (check, subject) identity. Period bindings are preflighted before any valid
/// row is published. A newer mismatched observation records a missing-period
/// result for its identity before returning the mismatch error; a stale
/// mismatch is rejected without replacing newer evidence. Earlier valid rows
/// are not partially published.
pub fn publish_batch<'a>(
    requests: &[PublicationRequest<'a>],
    log: &mut FindingLog,
) -> Result<Vec<Option<String>>, PublicationError> {
    for request in requests {
        if let Some(coverage_period) = request.evidence.coverage_period {
            if !decision::publication_period_matches(
                Some(coverage_period),
                request.observation.period,
            ) {
                invalidate_mislabeled_observation(
                    request.id,
                    request.evidence,
                    request.observation,
                    coverage_period,
                    log,
                )?;
                return Err(PublicationError::ObservationPeriodMismatch {
                    observation_period: request.observation.period,
                    coverage_period,
                });
            }
        }
    }
    let mut output = Vec::new();
    output
        .try_reserve_exact(requests.len())
        .map_err(|_| FactError::AllocationFailed)?;
    for request in requests {
        output.push(publish(
            request.id,
            request.evidence,
            request.observation,
            log,
        )?);
    }
    Ok(output)
}

/// Assess and publish one ID through the canonical finding log. A newer
/// publication period mismatch records a missing-period result for that
/// identity before returning the error, so it cannot leave previously selected
/// priced evidence active. A stale mismatched observation returns the mismatch
/// error without replacing newer evidence. A strictly newer valid observation
/// can recover an invalidated result.
pub fn publish<'a>(
    id: CheckId,
    evidence: &'a Evidence<'a>,
    observation: PublicationMetadata,
    log: &mut FindingLog,
) -> Result<Option<String>, PublicationError> {
    if let Some(coverage_period) = evidence.coverage_period {
        if !decision::publication_period_matches(Some(coverage_period), observation.period) {
            invalidate_mislabeled_observation(id, evidence, observation, coverage_period, log)?;
            return Err(PublicationError::ObservationPeriodMismatch {
                observation_period: observation.period,
                coverage_period,
            });
        }
    }
    let assessment = assess(id, evidence);
    let (coverage, reason, basis, confidence, eligibility) = match assessment.outcome {
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Priced(amount),
        } => {
            if amount.currency() != crate::prices::p01::Currency::USD {
                return Err(PublicationError::InvalidObservedCost);
            }
            let usd_micros = decision::observed_cost_micros(amount.scaled_units())
                .ok_or(PublicationError::InvalidObservedCost)?;
            (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros },
                observation.confidence_permille,
                Eligibility::Eligible,
            )
        }
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(_),
        } => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
            0,
            Eligibility::Eligible,
        ),
        Outcome::BelowThreshold => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
            observation.confidence_permille,
            Eligibility::Eligible,
        ),
        Outcome::NotEligible
        | Outcome::NotAssessed(NotAssessedReason::Protected | NotAssessedReason::Retained) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
            0,
            Eligibility::Unknown,
        ),
        Outcome::NotAssessed(_) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            0,
            Eligibility::Eligible,
        ),
    };
    let context = match evidence.coverage_scope {
        CoverageScope::Unknown => EvidenceContext::unknown_scope(eligibility)?,
        CoverageScope::Unscoped | CoverageScope::SubjectScoped => {
            EvidenceContext::known(eligibility, evidence.subject_key.as_bytes())?
        }
    };
    let envelope = Envelope::new(
        context,
        coverage,
        reason,
        observation.observed_at_ms,
        confidence,
        basis,
    )?;
    let finding = Finding::new(
        id.finding_rule_id(),
        b"1",
        assessment.subject_key.as_bytes(),
        b"wec208.cur2",
        observation.evidence_reference,
        observation.period,
        envelope,
    )?;
    match log.record(&finding)? {
        DedupOutcome::Added | DedupOutcome::Replaced { .. } => {
            let key = finding.observation_key();
            let retained = log
                .entries()
                .iter()
                .find(|entry| entry.observation_key() == key)
                .ok_or(PublicationError::MissingPublishedFinding(key))?;
            Ok(Some(encode_csv(retained, assessment.outcome)?))
        }
        DedupOutcome::Duplicate { observation_key } => {
            Err(PublicationError::DuplicateObservation(observation_key))
        }
    }
}

fn invalidate_mislabeled_observation<'a>(
    id: CheckId,
    evidence: &'a Evidence<'a>,
    mut observation: PublicationMetadata,
    coverage_period: u64,
    log: &mut FindingLog,
) -> Result<(), PublicationError> {
    let prior_observed_at = log
        .entries()
        .iter()
        .find(|finding| {
            finding.rule_id() == id.finding_rule_id()
                && finding.rule_version() == b"1"
                && finding.subject_key() == evidence.subject_key.as_bytes()
                && finding.period() == coverage_period
        })
        .map(|finding| finding.envelope().observed_at_ms());
    if prior_observed_at.is_some_and(|prior| observation.observed_at_ms <= prior) {
        return Ok(());
    }
    let mut unknown = *evidence;
    unknown.coverage_period = None;
    observation.period = coverage_period;
    match publish(id, &unknown, observation, log) {
        Ok(_)
        | Err(PublicationError::DuplicateObservation(_))
        | Err(PublicationError::Fact(FactError::RevokedObservation)) => Ok(()),
        Err(error) => Err(error),
    }
}

#[derive(Default)]
struct CsvRow {
    output: String,
    fields: usize,
}

impl CsvRow {
    fn push(&mut self, value: &str) -> Result<(), FieldError> {
        if self.fields != 0 {
            self.output.push(',');
        }
        append_field(&mut self.output, value)?;
        self.fields += 1;
        Ok(())
    }

    fn finish(mut self) -> String {
        self.output.push('\n');
        self.output
    }
}

fn finding_text(bytes: &[u8]) -> Result<&str, PublicationError> {
    std::str::from_utf8(bytes).map_err(|_| PublicationError::InvalidFindingText)
}

fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => char::from(b'0' + nibble),
        10..=15 => char::from(b'a' + (nibble - 10)),
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(hex_digit(byte >> 4));
        output.push(hex_digit(byte & 0x0f));
    }
    output
}

fn coverage_label(value: CoverageClass) -> &'static str {
    match value {
        CoverageClass::Fresh => "fresh",
        CoverageClass::Stale => "stale",
        CoverageClass::Partial => "partial",
        CoverageClass::NoCoverage => "no_coverage",
        CoverageClass::Unreadable => "unreadable",
    }
}

fn reason_label(value: ReasonCode) -> &'static str {
    match value {
        ReasonCode::FieldAbsent => "field_absent",
        ReasonCode::PartialCoverage => "partial_coverage",
        ReasonCode::StaleWindow => "stale_window",
        ReasonCode::SourceUnreadable => "source_unreadable",
        ReasonCode::RuleVersionMismatch => "rule_version_mismatch",
        ReasonCode::SuppressionExpired => "suppression_expired",
        ReasonCode::None => "none",
    }
}

fn next_action_label(value: NextAction) -> &'static str {
    match value {
        NextAction::Assess => "assess",
        NextAction::Refresh => "refresh",
        NextAction::CollectMissing => "collect_missing",
        NextAction::RestoreAccess => "restore_access",
        NextAction::ReviewRule => "review_rule",
        NextAction::ReviewSuppression => "review_suppression",
        NextAction::ReviewEligibility => "review_eligibility",
        NextAction::ResolveScope => "resolve_scope",
    }
}

fn amount_fields(value: AmountBasis) -> (&'static str, String) {
    match value {
        AmountBasis::Absent => ("absent", String::new()),
        AmountBasis::KnownZero => ("known_zero", "0".to_string()),
        AmountBasis::Gross { usd_micros } => ("gross", usd_micros.to_string()),
        AmountBasis::Incremental { usd_micros } => ("incremental", usd_micros.to_string()),
        AmountBasis::Uncertain { usd_micros } => ("uncertain", usd_micros.to_string()),
    }
}

fn outcome_fields(outcome: Outcome) -> (&'static str, &'static str) {
    match outcome {
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Priced(_),
        } => ("flagged_priced", ""),
        Outcome::Flagged {
            observed_on_demand_cost: ObservedCost::Unpriced(reason),
        } => ("flagged_unpriced", reason.as_str()),
        Outcome::NotAssessed(reason) => ("not_assessed", reason.as_str()),
        Outcome::BelowThreshold => ("below_threshold", ""),
        Outcome::NotEligible => ("not_eligible", ""),
    }
}

fn encode_csv(finding: &Finding, outcome: Outcome) -> Result<String, PublicationError> {
    const HEADER: &str = "rule_id,rule_version,subject_key,period,observed_at_ms,coverage_class,reason_code,amount_basis,amount_usd_micros,amount_semantics,outcome,not_assessed_reason,evidence_source,evidence_reference,confidence_permille,next_action,stable_id,identity_id";
    let envelope = finding.envelope();
    let provenance = finding.selected_provenance();
    let (basis, amount) = amount_fields(envelope.amount_basis());
    let semantics = match (outcome, envelope.amount_basis()) {
        (
            Outcome::Flagged {
                observed_on_demand_cost: ObservedCost::Priced(_),
            },
            AmountBasis::Gross { .. },
        ) => "observed_on_demand_cost",
        (_, AmountBasis::Absent) => "absent",
        (_, AmountBasis::KnownZero) => "known_zero",
        (_, AmountBasis::Uncertain { .. }) => "uncertain",
        (_, AmountBasis::Gross { .. }) => "gross",
        (_, AmountBasis::Incremental { .. }) => "incremental",
    };
    let (outcome, detail) = outcome_fields(outcome);
    let evidence_reference = hex(provenance.evidence_reference().as_bytes());
    let stable_id = hex(finding.stable_id().as_bytes());
    let identity_id = hex(finding.observation_key().stable_id().as_bytes());
    let mut row = CsvRow::default();
    row.push(finding_text(finding.rule_id())?)?;
    row.push(finding_text(finding.rule_version())?)?;
    row.push(finding_text(finding.subject_key())?)?;
    row.push(&finding.period().to_string())?;
    row.push(&envelope.observed_at_ms().to_string())?;
    row.push(coverage_label(envelope.coverage_class()))?;
    row.push(reason_label(envelope.reason_code()))?;
    row.push(basis)?;
    row.push(&amount)?;
    row.push(semantics)?;
    row.push(outcome)?;
    row.push(detail)?;
    row.push(finding_text(provenance.source())?)?;
    row.push(&evidence_reference)?;
    row.push(&envelope.confidence_permille().to_string())?;
    row.push(next_action_label(envelope.next_action()))?;
    row.push(&stable_id)?;
    row.push(&identity_id)?;
    Ok(format!("{HEADER}\n{}", row.finish()))
}

#[cfg(test)]
#[path = "wec208/tests.rs"]
mod tests;
