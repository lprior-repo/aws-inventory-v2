use super::micros;
use crate::waste::decimal::{Style, scaled};
#[path = "wec203_core.rs"]
pub mod core;

pub use core::{CheckId, Exclusion, Family, Generation};
use core::{
    Classification, EvidenceFacts, InstanceProfile, MONEY_SCALE, NotAssessedReason,
    ObservationWindow, PolicyConfig, Remediation,
};

use crate::evidence::fact::{EvidenceReference, ResourceScope};
use crate::evidence::view::FindingView;
use crate::finance::bill::BillReconciliation;
use crate::finance::cur2_adapter::{Cur2CostColumn, Cur2CostEvidence};
use crate::prices::p01::{Currency, Money, PricedAmount, Unit, UsageQuantity};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p04::{
    EC2_FAMILY, Ec2Query, LicenseModel, OperatingSystem, Platform, Tenancy, price_ec2_hours,
};
use inventory_core::inventory::{Observation as InventoryObservation, Region, ResourceKey};
use inventory_core::record::{FieldId, ValueRef};
use inventory_fleet_core::Partition;
use std::collections::HashMap;
use std::sync::Arc;

pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
pub const SAVINGS_THRESHOLD_SCALED: i128 = MONEY_SCALE;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreditCharge {
    pub hours: UsageQuantity,
    pub amount: PricedAmount,
}

#[derive(Clone, Debug)]
pub struct Ec2Evidence<'a> {
    pub inventory_observation: Arc<InventoryObservation>,
    pub resource: &'a ResourceKey,
    pub subject_key: &'a str,
    pub evidence_reference: EvidenceReference,
    pub evidence_period: u64,
    pub deployed_instance_type: &'a str,
    pub target_instance_type: Option<&'a str>,
    pub observation: Option<ObservationWindow>,
    pub billed_hours: Option<UsageQuantity>,
    pub legacy_pricing: Option<LegacyPricing<'a>>,
    pub credit: Option<CreditCharge>,
    pub exclusion: Option<Exclusion>,
}

impl PartialEq for Ec2Evidence<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.inventory_observation.key() == other.inventory_observation.key()
            && self.inventory_observation.record().as_bytes()
                == other.inventory_observation.record().as_bytes()
            && self.inventory_observation.hash_exclusions()
                == other.inventory_observation.hash_exclusions()
            && self.resource == other.resource
            && self.subject_key == other.subject_key
            && self.evidence_reference == other.evidence_reference
            && self.evidence_period == other.evidence_period
            && self.deployed_instance_type == other.deployed_instance_type
            && self.target_instance_type == other.target_instance_type
            && self.observation == other.observation
            && self.billed_hours == other.billed_hours
            && self.legacy_pricing == other.legacy_pricing
            && self.credit == other.credit
            && self.exclusion == other.exclusion
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct AssessmentOutcome<'a> {
        check_id: CheckId => const_value,
        resource: &'a ResourceKey => const_value,
        subject_key: &'a str => const_value,
        evidence_reference: EvidenceReference => const_value,
        evidence_period: u64 => const_value,
        currency: Option<Currency> => const_value,
        classification: Classification => const_value,
        lookback_hours: Option<i128> => const_value,
        remediation: Option<Remediation> => const_value,
        credit_evidence: Option<CreditEvidenceStatus>,
    }
}

impl<'a> AssessmentOutcome<'a> {
    #[must_use]
    pub fn credit_evidence(&self) -> Option<&CreditEvidenceStatus> {
        self.credit_evidence.as_ref()
    }

    #[must_use]
    pub fn savings_scaled(&self) -> Option<i128> {
        match self.classification {
            Classification::Priced { savings_scaled } => Some(savings_scaled),
            Classification::BelowThreshold { .. }
            | Classification::NotAssessed(_)
            | Classification::NotEligible
            | Classification::Excluded => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreditEvidenceStatus {
    Missing,
    NonQualifying,
    QualifyingUnpriced {
        reason: CreditSourceReason,
        source_checksum: [u8; 32],
        source_file_id: String,
        row_number: usize,
        cost_column: Cur2CostColumn,
        currency: Currency,
        billing_year: u16,
        billing_month: u8,
        interval_start_ms: i64,
        interval_end_ms: i64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreditSourceReason {
    ProvisionalCur2Rows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricedComponent {
    LegacyGap(Money),
    BurstablePremium(Money),
}

impl PricedComponent {
    #[must_use]
    pub const fn amount(self) -> Money {
        match self {
            Self::LegacyGap(savings) | Self::BurstablePremium(savings) => savings,
        }
    }

    #[must_use]
    pub const fn currency(self) -> Currency {
        self.amount().currency()
    }

    #[must_use]
    pub const fn unit(self) -> &'static str {
        match self {
            Self::LegacyGap(_) => "hourly-cost",
            Self::BurstablePremium(_) => "credit-charge",
        }
    }

    #[must_use]
    pub const fn source(self) -> &'static str {
        match self {
            Self::LegacyGap(_) => "inventory+price-index",
            Self::BurstablePremium(_) => "billing-ledger",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpriced {
    BelowThreshold(i128),
    NotAssessed(NotAssessedReason),
    NotEligible,
    Excluded,
}

impl AssessmentOutcome<'_> {
    #[must_use]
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

#[must_use]
pub fn profile_for(instance_type: &str) -> Option<InstanceProfile> {
    let (family_token, size) = instance_type.split_once('.')?;
    core::profile_for_parts(family_token, size)
}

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

#[must_use]
pub fn registration_entries() -> &'static [CheckSpec; 2] {
    &CHECK_TABLE
}

#[must_use]
pub fn spec_for(check: CheckId) -> &'static CheckSpec {
    match check {
        CheckId::LegacyGenerationPriceGap => &LEGACY_GENERATION_PRICE_GAP_SPEC,
        CheckId::BurstableCreditPremium => &BURSTABLE_CREDIT_PREMIUM_SPEC,
    }
}

fn rule_id_for(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::LegacyGenerationPriceGap => b"ec2.legacy_generation_price_gap",
        CheckId::BurstableCreditPremium => b"ec2.burstable_credit_premium",
    }
}

fn legacy_index_cost<'a>(
    pricing: LegacyPricing<'a>,
    resource_region: &Region,
    instance_type: &'a str,
    hours: UsageQuantity,
) -> Option<Money> {
    if pricing.region != resource_region {
        return None;
    }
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

fn invalid_hour_units(evidence: &Ec2Evidence<'_>) -> bool {
    evidence
        .billed_hours
        .is_some_and(|hours| hours.unit() != Unit::Hours)
}

fn contribution_binds<'id, 'data>(
    billing: &BillReconciliation<'id, 'data>,
    contribution: &crate::finance::bill::BillContribution<'id, 'data>,
    shard: &crate::finance::cur2_adapter::Cur2CostShardEvidence,
    row_cost: &crate::finance::cur2_adapter::Cur2CostRowEvidence,
) -> bool {
    billing
        .source_rows(contribution.source_file_index())
        .is_some_and(|(source, rows)| {
            source.content_checksum() == shard.source_checksum()
                && rows.get(contribution.source_line_index()) == Some(&row_cost.source_row_number())
        })
}

type ContributionIndex<'id> = (HashMap<(&'id str, usize), (usize, usize)>, Vec<usize>);

fn contribution_index<'id, 'data>(
    contributions: &[crate::finance::bill::BillContribution<'id, 'data>],
) -> Option<ContributionIndex<'id>> {
    let mut heads: HashMap<(&'id str, usize), (usize, usize)> = HashMap::new();
    heads.try_reserve(contributions.len()).ok()?;
    let mut next = Vec::new();
    next.try_reserve(contributions.len()).ok()?;
    for (index, contribution) in contributions.iter().enumerate() {
        next.push(usize::MAX);
        let key = (
            contribution.source_file_id(),
            contribution.source_line().row_number(),
        );
        match heads.entry(key) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert((index, index));
            }
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                let (_, tail) = entry.get_mut();
                *next.get_mut(*tail)? = index;
                *tail = index;
            }
        }
    }
    Some((heads, next))
}

fn indexed_contribution<'id, 'data, 'contributions>(
    index: &ContributionIndex<'id>,
    contributions: &'contributions [crate::finance::bill::BillContribution<'id, 'data>],
    billing: &BillReconciliation<'id, 'data>,
    shard: &crate::finance::cur2_adapter::Cur2CostShardEvidence,
    row_cost: &crate::finance::cur2_adapter::Cur2CostRowEvidence,
) -> Option<&'contributions crate::finance::bill::BillContribution<'id, 'data>> {
    let head = index
        .0
        .get(&(shard.partition(), row_cost.source_row_number()))?;
    let mut cursor = head.0;
    loop {
        let contribution = contributions.get(cursor)?;
        if contribution_binds(billing, contribution, shard, row_cost) {
            return Some(contribution);
        }
        cursor = index.1.get(cursor).copied().unwrap_or(usize::MAX);
        if cursor == usize::MAX {
            return None;
        }
    }
}

fn burst_credit_status<'id, 'data>(
    evidence: &Ec2Evidence<'_>,
    billing: &'id BillReconciliation<'id, 'data>,
    costs: &Cur2CostEvidence,
) -> CreditEvidenceStatus {
    use crate::finance::cur2_adapter::Cur2Line;
    let contributions = billing.contributions();
    let index = if contributions.is_empty()
        || costs.rows().is_empty()
        || contributions.len().saturating_mul(costs.rows().len()) <= 64
    {
        None
    } else {
        contribution_index(contributions)
    };
    for row_cost in costs.rows() {
        let Some(shard) = costs.shards().get(row_cost.shard_index()) else {
            continue;
        };
        let Some(contribution) = (match &index {
            Some(present_index) => {
                indexed_contribution(present_index, contributions, billing, shard, row_cost)
            }
            None => contributions.iter().find(|contribution| {
                contribution.source_file_id() == shard.partition()
                    && contribution.source_line().row_number() == row_cost.source_row_number()
                    && contribution_binds(billing, contribution, shard, row_cost)
            }),
        }) else {
            continue;
        };
        let line: Cur2Line<'_> = contribution.source_line();
        let normalized = line.normalized();
        if normalized.resource_id() != Some(evidence.resource.id.as_str())
            || normalized.usage_account() != Some(evidence.resource.account.as_str())
            || normalized.region() != evidence.resource.region.as_str()
            || normalized.service() != "AmazonEC2"
            || normalized.usage() != "CPUSurplusCredits"
            || line.line_item_type() != "Usage"
            || row_cost.amount().scaled_units() <= 0
            || row_cost.amount() != line.amount()
            || line.amount().scaled_units() <= 0
            || line.usage_amount().scaled_units() <= 0
        {
            continue;
        }
        let Ok(start) = crate::ops::instant::parse_utc(line.usage_interval().start()) else {
            continue;
        };
        let Ok(end) = crate::ops::instant::parse_utc(line.usage_interval().end()) else {
            continue;
        };
        let Some(window) = evidence.observation else {
            continue;
        };
        let period = normalized.billing_period();
        let period_prefix = period.as_str();
        if !line.usage_interval().start().starts_with(period_prefix)
            || line
                .usage_interval()
                .start()
                .as_bytes()
                .get(period_prefix.len())
                != Some(&b'-')
            || !line.usage_interval().end().starts_with(period_prefix)
            || line
                .usage_interval()
                .end()
                .as_bytes()
                .get(period_prefix.len())
                != Some(&b'-')
        {
            continue;
        }
        let inner_start = start.value();
        let inner_end = end.value();
        if inner_start < window.start_ms || inner_end > window.end_ms || inner_end <= inner_start {
            continue;
        }
        return CreditEvidenceStatus::QualifyingUnpriced {
            reason: CreditSourceReason::ProvisionalCur2Rows,
            source_checksum: shard.source_checksum(),
            source_file_id: contribution.source_file_id().to_owned(),
            row_number: line.row_number(),
            cost_column: row_cost.selected_cost_column(),
            currency: line.currency(),
            billing_year: period.year,
            billing_month: period.month,
            interval_start_ms: inner_start,
            interval_end_ms: inner_end,
        };
    }
    if costs.rows().is_empty() {
        CreditEvidenceStatus::Missing
    } else {
        CreditEvidenceStatus::NonQualifying
    }
}

fn legacy_config() -> PolicyConfig {
    PolicyConfig {
        required_lookback_hours: REQUIRED_LOOKBACK_HOURS,
        savings_threshold_scaled: SAVINGS_THRESHOLD_SCALED,
    }
}

pub fn assess_one<'a>(check: CheckId, evidence: &Ec2Evidence<'a>) -> AssessmentOutcome<'a> {
    let currency = outcome_currency(check, evidence);
    let source_identity = FieldId::new(13_214).ok().and_then(|id| {
        evidence
            .inventory_observation
            .record()
            .root()
            .get_field(id)
            .ok()
            .flatten()
    });
    let source_type = FieldId::new(13_296).ok().and_then(|id| {
        evidence
            .inventory_observation
            .record()
            .root()
            .get_field(id)
            .ok()
            .flatten()
    });
    let identity_matches = evidence.inventory_observation.key() == evidence.resource
        && matches!(source_identity, Some(ValueRef::Text(value)) if value == evidence.resource.id.as_str() && value == evidence.subject_key);
    let instance_type_matches = matches!(source_type, Some(ValueRef::Text(value)) if value == evidence.deployed_instance_type);
    if !identity_matches || !instance_type_matches {
        return AssessmentOutcome {
            check_id: check,
            resource: evidence.resource,
            subject_key: evidence.subject_key,
            evidence_reference: evidence.evidence_reference,
            evidence_period: evidence.evidence_period,
            currency,
            classification: Classification::NotAssessed(NotAssessedReason::InvalidObservation),
            lookback_hours: None,
            remediation: None,
            credit_evidence: None,
        };
    }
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
                credit_evidence: None,
            };
        }
    };
    if invalid_hour_units(evidence) {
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
            credit_evidence: None,
        };
    }
    let target = evidence.target_instance_type.and_then(profile_for);
    let (legacy_cost_scaled, target_cost_scaled) = match (
        evidence.legacy_pricing,
        evidence.billed_hours,
        evidence.target_instance_type,
    ) {
        (Some(pricing), Some(hours), Some(target_type)) => (
            legacy_index_cost(
                pricing,
                &evidence.resource.region,
                evidence.deployed_instance_type,
                hours,
            )
            .map(|cost| cost.scaled_units()),
            legacy_index_cost(pricing, &evidence.resource.region, target_type, hours)
                .map(|cost| cost.scaled_units()),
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
        credit_evidence: None,
    }
}

#[must_use]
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
            if existing != candidate {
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
        .flat_map(|item_evidence| assess_all(item_evidence))
        .collect())
}

#[must_use]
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

#[must_use]
pub fn total_savings_scaled(outcomes: &[AssessmentOutcome<'_>]) -> Option<i128> {
    outcomes
        .iter()
        .filter_map(|outcome| outcome.savings_scaled())
        .try_fold(0i128, |acc, amount| acc.checked_add(amount))
}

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
    NonMonthlyBillingPeriod,
    SubjectKeyMismatch,
    EvidencePeriodMismatch,
    EvidenceReferenceMismatch,
    RuleIdMismatch,
    ScopeMismatch,
    BillingPeriodMismatch,
    Report(crate::report::csv::savings::SavingsProjectionError),
}

impl std::fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for ProjectionError {}

impl From<crate::report::csv::savings::SavingsInputError> for ProjectionError {
    fn from(error: crate::report::csv::savings::SavingsInputError) -> Self {
        match error {
            crate::report::csv::savings::SavingsInputError::InvalidAmount => Self::AmountTooLarge,
            crate::report::csv::savings::SavingsInputError::InvalidCurrency => {
                Self::InvalidCurrency
            }
            crate::report::csv::savings::SavingsInputError::InvalidKnownZeroEvidence => {
                Self::TamperedProjection
            }
        }
    }
}

impl ProjectionError {
    #[must_use]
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
            Self::NonMonthlyBillingPeriod => "priced savings billing period is not Monthly",
            Self::SubjectKeyMismatch => "finding subject key does not match the deployed resource",
            Self::EvidencePeriodMismatch => "finding period does not match the evidence period",
            Self::EvidenceReferenceMismatch => {
                "finding evidence reference does not match the evidence binding"
            }
            Self::RuleIdMismatch => "finding rule does not match the assessment check",
            Self::ScopeMismatch => "finding scope does not match the EC2 account",
            Self::BillingPeriodMismatch => {
                "savings billing period does not match the measured observation window"
            }
            Self::Report(_) => "savings report encoding failed",
        }
    }
}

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

fn amount_text(savings: i128) -> Option<String> {
    if savings < 0 {
        return None;
    }
    let text = scaled(savings, Style::Fixed);
    if text.len() <= crate::report::csv::savings::MAX_SAVINGS_AMOUNT_BYTES {
        Some(text)
    } else {
        None
    }
}

pub fn recommendation_projection<'a>(
    outcome: &AssessmentOutcome<'a>,
    finding: FindingView<'a>,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsProjection<'a>, ProjectionError> {
    if outcome.subject_key != outcome.resource.id.as_str()
        || finding.finding().subject_key() != outcome.subject_key.as_bytes()
    {
        return Err(ProjectionError::SubjectKeyMismatch);
    }
    if finding.resource().account != outcome.resource.account
        || finding.resource().region != outcome.resource.region
    {
        return Err(ProjectionError::ScopeMismatch);
    }
    if finding.resource() != outcome.resource {
        return Err(ProjectionError::UnboundEvidence);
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
    let selected_context = finding.finding().selected_provenance().context();
    let expected_scope = format!("aws/{}", outcome.resource.account.as_str());
    if !matches!(selected_context.scope(), ResourceScope::Known(scope)
        if scope.as_bytes() == expected_scope.as_bytes())
    {
        return Err(ProjectionError::ScopeMismatch);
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
        Some(present_savings) => {
            Some(amount_text(present_savings).ok_or(ProjectionError::AmountTooLarge)?)
        }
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
    MixedScope,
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
            Self::MixedScope => {
                formatter.write_str("EC2 report batch spans multiple account-region scopes")
            }
            Self::Allocation => formatter.write_str("unable to allocate EC2 savings report"),
            Self::Projection(error) => write!(formatter, "EC2 savings projection failed: {error}"),
            Self::Report(error) => write!(formatter, "EC2 savings report failed: {error}"),
        }
    }
}

impl std::error::Error for AssessmentReportError {}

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
    encode_assessment_outcomes(view, safe_report, &outcomes, currency, billing_period)
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct AssessmentReportProjection<'a> {
        csv: String => borrow &str,
        outcomes: Vec<AssessmentOutcome<'a>> => borrow &[AssessmentOutcome<'a>],
    }
}

pub fn project_assessment_batch_with_cur2<'a, 'id, 'data>(
    view: &crate::evidence::view::AssessmentView<'a>,
    safe_report: &crate::report::redaction::ShareSafeReport<'a>,
    evidence: &[Ec2Evidence<'a>],
    billing: &'id BillReconciliation<'id, 'data>,
    costs: &Cur2CostEvidence,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<AssessmentReportProjection<'a>, AssessmentReportError> {
    const MAX_BATCH: usize = crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS;
    if evidence.len() > MAX_BATCH {
        return Err(AssessmentReportError::TooManyEvidence {
            actual: evidence.len(),
            max: MAX_BATCH,
        });
    }
    let mut outcomes = assess_many(evidence).map_err(AssessmentReportError::Evidence)?;
    let needs_credit_evidence = |outcome: &AssessmentOutcome<'_>| {
        outcome.check_id == CheckId::BurstableCreditPremium
            && matches!(
                outcome.classification,
                Classification::NotAssessed(NotAssessedReason::MissingCreditHours)
                    | Classification::NotAssessed(NotAssessedReason::MissingCreditCharge)
            )
    };
    let subject_index = if evidence.len().saturating_mul(outcomes.len()) <= 64
        || !outcomes.iter().any(needs_credit_evidence)
    {
        None
    } else {
        let mut index: HashMap<(&ResourceKey, &str), usize> = HashMap::new();
        if index.try_reserve(evidence.len()).is_err() {
            None
        } else {
            for (position, candidate) in evidence.iter().enumerate() {
                index
                    .entry((candidate.resource, candidate.subject_key))
                    .or_insert(position);
            }
            Some(index)
        }
    };
    for outcome in &mut outcomes {
        if !needs_credit_evidence(outcome) {
            continue;
        }
        let subject = match &subject_index {
            Some(index) => index
                .get(&(outcome.resource, outcome.subject_key))
                .and_then(|&position| evidence.get(position)),
            None => evidence.iter().find(|candidate| {
                candidate.resource == outcome.resource
                    && candidate.subject_key == outcome.subject_key
            }),
        };
        let Some(present_subject) = subject else {
            return Err(AssessmentReportError::UnboundEvidence);
        };
        outcome.credit_evidence = Some(burst_credit_status(present_subject, billing, costs));
    }
    let csv = encode_assessment_outcomes(view, safe_report, &outcomes, currency, billing_period)?;
    Ok(AssessmentReportProjection { csv, outcomes })
}

fn encode_assessment_outcomes<'a>(
    view: &crate::evidence::view::AssessmentView<'a>,
    safe_report: &crate::report::redaction::ShareSafeReport<'a>,
    outcomes: &[AssessmentOutcome<'a>],
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<String, AssessmentReportError> {
    let mut scope = None;
    for outcome in outcomes {
        let key = (
            outcome.resource.account.as_str(),
            outcome.resource.region.as_str(),
        );
        if let Some(existing) = scope {
            if existing != key {
                return Err(AssessmentReportError::MixedScope);
            }
        } else {
            scope = Some(key);
        }
    }
    let mut projections = crate::try_vec_exact(outcomes.len(), AssessmentReportError::Allocation)?;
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
                    && finding.finding().rule_id() == rule_id_for(outcome.check_id)
            })
            .ok_or(AssessmentReportError::UnboundEvidence)?;
        let projection = recommendation_projection(outcome, finding, currency, billing_period)
            .map_err(AssessmentReportError::Projection)?;
        projections.push(projection);
    }
    let mut recommendations =
        crate::try_vec_exact(projections.len(), AssessmentReportError::Allocation)?;
    for projection in &projections {
        recommendations
            .push(recommendation_input(projection).map_err(AssessmentReportError::Projection)?);
    }
    crate::report::csv::savings::encode_savings_csv(view, safe_report, &recommendations)
        .map_err(AssessmentReportError::Report)
}

fn validate_priced_currency_and_period(
    amount_scaled: Option<i128>,
    currency: Currency,
    billing_period: BillingPeriod,
) -> Result<(), ProjectionError> {
    if amount_scaled.is_some() {
        if currency != Currency::USD {
            return Err(ProjectionError::CurrencyMismatch);
        }
        if billing_period != BillingPeriod::Monthly {
            return Err(ProjectionError::NonMonthlyBillingPeriod);
        }
    }
    Ok(())
}

fn recommendation_input<'projection, 'data>(
    projection: &'projection SavingsProjection<'data>,
) -> Result<crate::report::csv::savings::SavingsRecommendationInput<'projection>, ProjectionError>
where
    'data: 'projection,
{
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
    validate_priced_currency_and_period(
        binding.amount_scaled,
        requested_currency,
        projection.billing_period,
    )?;
    if requested_currency != binding.currency {
        return Err(ProjectionError::CurrencyMismatch);
    }
    crate::report::csv::savings::SavingsRecommendationInput::new(
        projection.finding,
        projection.amount.as_deref(),
        projection.currency,
        projection.billing_period,
    )
    .map_err(ProjectionError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priced_non_usd_currency_is_rejected() {
        assert_eq!(
            validate_priced_currency_and_period(
                Some(1),
                Currency::parse("EUR").unwrap(),
                BillingPeriod::Monthly
            ),
            Err(ProjectionError::CurrencyMismatch)
        );
    }

    #[test]
    fn priced_non_monthly_period_is_rejected() {
        assert_eq!(
            validate_priced_currency_and_period(Some(1), Currency::USD, BillingPeriod::Hourly),
            Err(ProjectionError::NonMonthlyBillingPeriod)
        );
    }

    #[test]
    fn priced_currency_error_wins_over_period_error() {
        assert_eq!(
            validate_priced_currency_and_period(
                Some(1),
                Currency::parse("EUR").unwrap(),
                BillingPeriod::Hourly
            ),
            Err(ProjectionError::CurrencyMismatch)
        );
    }

    #[test]
    fn unpriced_row_with_non_usd_or_non_monthly_is_unchanged() {
        assert_eq!(
            validate_priced_currency_and_period(
                None,
                Currency::parse("EUR").unwrap(),
                BillingPeriod::Hourly
            ),
            Ok(())
        );
    }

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
