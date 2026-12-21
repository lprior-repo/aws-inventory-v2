//! wrds05 — local consuming boundary from deployed resource and current
//! evidence to the existing recommendations and savings output. Findings,
//! identities, provenance and periods are supplied by the live report; this
//! module does not synthesize report or AWS evidence. A finding-bound observation
//! can be constructed publicly without a deployed-SKU assertion, but pricing stays
//! unavailable until trusted inventory exposes the deployed RDS SKU; accepting a
//! caller-selected `RateSpecification.sku` as deployed identity would be unsound.
use crate::evidence::fact::EvidenceReference;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::prices::p01::{Currency, PriceDate, Unit};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::rate::{RateQuery, resolve_rate};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_AMOUNT_BYTES, MAX_SAVINGS_CSV_OUTPUT_BYTES,
    MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use inventory_core::inventory::ResourceKey;

use super::{
    AssessmentInput, CheckId, Classification, CleanupGuards, DbEvidence, NotAssessedReason, Rates,
    assess_batch, check_from_finding_rule, monthly_rate_micros,
};

#[path = "consumer/binding.rs"]
mod binding;
use binding::evidence_binding_matches;
const RDS_SERVICE_CODE: &str = "AmazonRDS";

fn observation_reference_with_sku_hash(
    resource: &ResourceKey,
    check: CheckId,
    period: u64,
    evidence: DbEvidence,
    deployed_sku_sha256: [u8; 32],
) -> EvidenceReference {
    use sha2::{Digest, Sha256};

    let mut hash = Sha256::new();
    hash.update(b"aws-inventory:wrds05:rds-observation:v2");
    hash.update(resource.digest().as_bytes());
    hash.update(deployed_sku_sha256);
    hash.update([match check {
        CheckId::ExcessThroughput => 1,
        CheckId::UnderusedStorage => 2,
    }]);
    hash.update(period.to_be_bytes());
    hash.update([match evidence.db_kind {
        super::DbKind::ProvisionedThroughput => 1,
        super::DbKind::GeneralPurpose => 2,
    }]);
    hash.update(evidence.allocated_gib.to_be_bytes());
    hash.update(encode_optional_quantity(
        evidence.provisioned_throughput_mbps,
    ));
    hash.update(encode_optional_quantity(
        evidence.observed_peak_throughput_mbps,
    ));
    hash.update(encode_optional_quantity(
        evidence.observed_peak_utilization_percent,
    ));
    hash.update([u8::from(evidence.dependency_scope_proven)]);
    hash.update(encode_optional_quantity(evidence.lookback_hours));
    EvidenceReference::from_bytes(hash.finalize().into())
}

fn encode_optional_quantity(quantity: Option<i128>) -> [u8; 17] {
    let mut encoded = [0; 17];
    if let Some(quantity) = quantity {
        if let Some(tag) = encoded.first_mut() {
            *tag = 1;
        }
        for (target, source) in encoded.iter_mut().skip(1).zip(quantity.to_be_bytes()) {
            *target = source;
        }
    }
    encoded
}

/// One RDS observation bound to a finding's selected public evidence. A
/// production observation has no deployed-SKU attribution until trusted
/// inventory supplies it; quote acquisition alone cannot establish that link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DbObservation {
    evidence: DbEvidence,
    deployed_resource_digest: [u8; 32],
    deployed_sku_sha256: Option<[u8; 32]>,
    period: u64,
    check: CheckId,
    reference: EvidenceReference,
}

impl DbObservation {
    /// Bind measurements to the finding's selected public evidence reference.
    /// No SKU is inferred from a quote or caller input; without authoritative
    /// inventory attribution this observation remains explicitly unpriced.
    pub fn from_finding(
        finding: FindingView<'_>,
        evidence: DbEvidence,
    ) -> Result<Self, SavingsProjectionError> {
        let Some(check) = check_from_finding_rule(finding.finding().rule_id()) else {
            return Err(SavingsProjectionError::FindingRuleMismatch);
        };
        if finding.finding().subject_key() != finding.resource().id.as_str().as_bytes() {
            return Err(SavingsProjectionError::DeployedIdentityMismatch);
        }
        Ok(Self {
            evidence,
            deployed_resource_digest: *finding.resource().digest().as_bytes(),
            deployed_sku_sha256: None,
            period: finding.finding().period(),
            check,
            reference: finding.finding().selected_provenance().evidence_reference(),
        })
    }
}

#[cfg(test)]
impl DbObservation {
    /// Test fixture constructor for an observation with an explicit SKU
    /// commitment. Production callers use `from_finding` instead.
    fn new(
        resource: &ResourceKey,
        check: CheckId,
        period: u64,
        evidence: DbEvidence,
        deployed_sku: &str,
    ) -> Self {
        let deployed_sku_sha256 = sha256(deployed_sku.as_bytes());
        Self {
            evidence,
            deployed_resource_digest: *resource.digest().as_bytes(),
            deployed_sku_sha256: Some(deployed_sku_sha256),
            period,
            check,
            reference: observation_reference_with_sku_hash(
                resource,
                check,
                period,
                evidence,
                deployed_sku_sha256,
            ),
        }
    }

    pub const fn evidence_reference(&self) -> EvidenceReference {
        self.reference
    }
}

/// Exact published-price lineage for one component rate, retaining source,
/// offer identity, effective interval anchor, currency and unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateAuthority {
    source_sha256: [u8; 32],
    source_date: PriceDate,
    rate_date: PriceDate,
    quoted_at: PriceDate,
    region_sha256: [u8; 32],
    sku_sha256: [u8; 32],
    dimension_sha256: [u8; 32],
    offer_term_sha256: [u8; 32],
    rate_identity_sha256: [u8; 32],
    effective_start: PriceDate,
    effective_end: Option<PriceDate>,
    currency: Currency,
    unit: Unit,
}

impl RateAuthority {
    fn matches_finding(self, finding: FindingView<'_>) -> bool {
        let observed_at = finding.finding().envelope().observed_at_ms() / 1_000;
        let Ok(timestamp_seconds) = i64::try_from(observed_at) else {
            return false;
        };
        let Ok(observed) = time::OffsetDateTime::from_unix_timestamp(timestamp_seconds) else {
            return false;
        };
        let Ok(month) = time::Month::try_from(self.rate_date.month()) else {
            return false;
        };
        let Ok(rate_date) = time::Date::from_calendar_date(
            i32::from(self.rate_date.year()),
            month,
            self.rate_date.day(),
        ) else {
            return false;
        };
        let Ok(source_month) = time::Month::try_from(self.source_date.month()) else {
            return false;
        };
        let Ok(source_date) = time::Date::from_calendar_date(
            i32::from(self.source_date.year()),
            source_month,
            self.source_date.day(),
        ) else {
            return false;
        };
        let region_matches =
            self.region_sha256 == sha256(finding.resource().region.as_str().as_bytes());
        let quote_month = time::Month::try_from(self.quoted_at.month());
        let Ok(quote_month) = quote_month else {
            return false;
        };
        let Ok(quoted_at) = time::Date::from_calendar_date(
            i32::from(self.quoted_at.year()),
            quote_month,
            self.quoted_at.day(),
        ) else {
            return false;
        };
        let rate_precedes_source = rate_date <= source_date;
        let effective_interval_matches = self.effective_start <= self.quoted_at
            && self.effective_end.is_none_or(|end| self.quoted_at < end);
        region_matches
            && self.source_sha256 != [0; 32]
            && self.rate_date <= self.source_date
            && rate_precedes_source
            && source_date <= observed.date()
            && rate_date <= observed.date()
            && quoted_at <= observed.date()
            && effective_interval_matches
    }

    pub const fn source_sha256(self) -> [u8; 32] {
        self.source_sha256
    }
    pub const fn source_date(self) -> PriceDate {
        self.source_date
    }
    pub const fn rate_date(self) -> PriceDate {
        self.rate_date
    }
    pub const fn quoted_at(self) -> PriceDate {
        self.quoted_at
    }
    pub const fn region_sha256(self) -> [u8; 32] {
        self.region_sha256
    }
    pub const fn sku_sha256(self) -> [u8; 32] {
        self.sku_sha256
    }
    pub const fn dimension_sha256(self) -> [u8; 32] {
        self.dimension_sha256
    }
    pub const fn offer_term_sha256(self) -> [u8; 32] {
        self.offer_term_sha256
    }
    pub const fn rate_identity_sha256(self) -> [u8; 32] {
        self.rate_identity_sha256
    }
    pub const fn effective_start(self) -> PriceDate {
        self.effective_start
    }
    pub const fn effective_end(self) -> Option<PriceDate> {
        self.effective_end
    }
    pub const fn currency(self) -> Currency {
        self.currency
    }
    pub const fn unit(self) -> Unit {
        self.unit
    }
}

/// Query for one exact RDS rate dimension. The resolver requires the RDS
/// service and region dimensions, USD, the named SKU and dimension, and the
/// exact effective price date.
#[derive(Clone, Copy, Debug)]
pub struct RateSpecification<'a> {
    pub region: &'a inventory_core::inventory::Region,
    pub sku: &'a str,
    /// Complete published product attributes for this SKU, including service
    /// and region. Required because AWS product offers have service-specific
    /// dimensions beyond region.
    pub dimensions: &'a [(&'a str, &'a str)],
    pub dimension_code: &'a str,
    pub at: PriceDate,
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).into()
}

fn resolve_component_rate(
    index: &PriceIndex,
    spec: RateSpecification<'_>,
    expected_unit: Unit,
) -> Option<(i128, RateAuthority)> {
    if index.partition() != inventory_fleet_core::Partition::Aws
        || index.region() != spec.region
        || spec.at > index.source_date()
    {
        return None;
    }
    if spec.sku.is_empty()
        || spec.dimension_code.is_empty()
        || spec.dimension_code.split('.').next() != Some(spec.sku)
        || spec.dimensions.iter().enumerate().any(|(index, (key, _))| {
            spec.dimensions
                .iter()
                .take(index)
                .any(|(prior, _)| prior == key)
        })
    {
        return None;
    }
    let scoped_service = spec
        .dimensions
        .iter()
        .any(|(key, value)| *key == "servicecode" && *value == RDS_SERVICE_CODE);
    let scoped_region = spec
        .dimensions
        .iter()
        .any(|(key, value)| *key == "regionCode" && *value == spec.region.as_str());
    if !scoped_service || !scoped_region {
        return None;
    }
    let resolved = resolve_rate(
        index,
        RateQuery {
            region: spec.region,
            sku: spec.sku,
            dimensions: spec.dimensions,
            term_type: "OnDemand",
            dimension_code: spec.dimension_code,
            currency: Currency::USD,
            at: PriceInstant::midnight(spec.at),
            tier: 0,
        },
    )
    .ok()?;
    let indexed = resolved.rate();
    let rate = indexed.as_rate()?;
    if rate.unit() != expected_unit || rate.amount().currency() != Currency::USD {
        return None;
    }
    let monthly_micros = monthly_rate_micros(rate.amount().scaled_units())?;
    let authority = RateAuthority {
        source_sha256: *index.source_sha256(),
        source_date: index.source_date(),
        rate_date: rate.rate_date(),
        quoted_at: spec.at,
        region_sha256: sha256(spec.region.as_str().as_bytes()),
        sku_sha256: sha256(spec.sku.as_bytes()),
        dimension_sha256: sha256(spec.dimension_code.as_bytes()),
        offer_term_sha256: sha256(indexed.offer_term_code().as_bytes()),
        rate_identity_sha256: sha256(indexed.identity().as_bytes()),
        effective_start: indexed.effective_interval().starts_on(),
        effective_end: indexed.effective_interval().ends_before(),
        currency: rate.amount().currency(),
        unit: rate.unit(),
    };
    Some((monthly_micros, authority))
}

impl Rates {
    /// Resolve exact component rates from the scoped published index. Missing,
    /// ambiguous, wrongly dated, non-USD, or wrong-unit rates remain absent.
    pub fn from_price_index(
        index: &PriceIndex,
        throughput: Option<RateSpecification<'_>>,
        storage: Option<RateSpecification<'_>>,
    ) -> Self {
        let throughput = throughput
            .and_then(|spec| resolve_component_rate(index, spec, Unit::MonthlyThroughput));
        let storage = storage.and_then(|spec| resolve_component_rate(index, spec, Unit::GBMonth));
        Self {
            throughput_per_mbps_month: throughput.map(|(amount, _)| amount),
            storage_per_gib_month: storage.map(|(amount, _)| amount),
            throughput_authority: throughput.map(|(_, authority)| authority),
            storage_authority: storage.map(|(_, authority)| authority),
        }
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SavingsProjectionError {
    #[error("selected evidence reference does not commit to the supplied RDS observation")]
    ObservationReferenceMismatch,
    #[error("classification cannot be projected as savings: {0:?}")]
    NotPriced(Classification),
    #[error("savings amount cannot be represented")]
    AmountNotRepresentable,
    #[error("finding is not bound to the current assessment")]
    NotCurrentFinding,
    #[error("finding rule does not match the selected waste check")]
    FindingRuleMismatch,
    #[error("duplicate savings binding in batch")]
    DuplicateBinding,
    #[error("evidence quantity is not bound to the deployed resource digest")]
    DeployedIdentityMismatch,
    #[error("evidence quantity is not bound to the finding's selected evidence reference")]
    EvidenceReferenceMismatch,
    #[error("batch exceeds the savings recommendation limit")]
    TooManyRows,
    #[error("batch exceeds the savings CSV output limit")]
    OutputTooLarge,
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

fn amount_text(monthly_savings: i128) -> Result<String, SavingsProjectionError> {
    if monthly_savings <= 0 {
        return Err(SavingsProjectionError::AmountNotRepresentable);
    }
    let whole = monthly_savings / 1_000_000;
    let fraction = u64::try_from(monthly_savings % 1_000_000)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut digits = 1usize;
    let mut rest = whole / 10;
    while rest > 0 {
        digits = digits
            .checked_add(1)
            .ok_or(SavingsProjectionError::AmountNotRepresentable)?;
        rest /= 10;
    }
    let capacity = digits
        .checked_add(7)
        .filter(|size| *size <= MAX_SAVINGS_AMOUNT_BYTES)
        .ok_or(SavingsProjectionError::AmountNotRepresentable)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    use std::fmt::Write;
    write!(text, "{whole}.{fraction:06}")
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    Ok(text)
}

fn current_finding_ordinal(view: &AssessmentView<'_>, requested: FindingView<'_>) -> Option<u32> {
    let ordinal = view.findings().position(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
            && candidate.finding().period() == requested.finding().period()
            && candidate
                .finding()
                .selected_provenance()
                .evidence_reference()
                == requested
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
    })?;
    u32::try_from(ordinal).ok()
}

/// Opaque measurements bound to a finding before they enter classification.
/// Callers cannot supply or override resource, deployed SKU, or evidence-
/// reference assertions; absent SKU attribution remains explicitly unpriced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundDbEvidence {
    evidence: DbEvidence,
    deployed_resource_digest: [u8; 32],
    deployed_sku_sha256: Option<[u8; 32]>,
    evidence_reference: EvidenceReference,
}

impl BoundDbEvidence {
    fn from_observation(observation: DbObservation) -> Self {
        Self {
            evidence: observation.evidence,
            deployed_resource_digest: observation.deployed_resource_digest,
            deployed_sku_sha256: observation.deployed_sku_sha256,
            evidence_reference: observation.reference,
        }
    }

    #[cfg(test)]
    fn with_measurements(self, evidence: DbEvidence) -> Self {
        Self { evidence, ..self }
    }
}

/// One bound row: current finding, deployed-resource evidence and resolved
/// rates. The check is derived from the finding's rule ID so callers cannot
/// accidentally reuse a finding for another policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsRow<'view> {
    pub finding: FindingView<'view>,
    evidence: BoundDbEvidence,
    pub rates: Rates,
    pub savings_threshold: i128,
    pub cleanup_guards: CleanupGuards,
}

impl<'view> SavingsRow<'view> {
    /// Create a row from one current finding and its supplied observation.
    /// The deployed resource digest and source reference cannot be provided by
    /// the caller and are taken from the current finding.
    pub fn from_observation(
        finding: FindingView<'view>,
        observation: DbObservation,
        rates: Rates,
        savings_threshold: i128,
        cleanup_guards: CleanupGuards,
    ) -> Result<Self, SavingsProjectionError> {
        let Some(check) = check_from_finding_rule(finding.finding().rule_id()) else {
            return Err(SavingsProjectionError::FindingRuleMismatch);
        };
        if finding.finding().subject_key() != finding.resource().id.as_str().as_bytes()
            || observation.deployed_resource_digest != *finding.resource().digest().as_bytes()
            || observation.period != finding.finding().period()
            || observation.check != check
        {
            return Err(SavingsProjectionError::DeployedIdentityMismatch);
        }
        Ok(Self {
            finding,
            evidence: BoundDbEvidence::from_observation(observation),
            rates,
            savings_threshold,
            cleanup_guards,
        })
    }
}

fn validate_observation_binding(
    finding: FindingView<'_>,
    check: CheckId,
    evidence: BoundDbEvidence,
) -> Result<(), SavingsProjectionError> {
    if finding.finding().subject_key() != finding.resource().id.as_str().as_bytes()
        || evidence.deployed_resource_digest != *finding.resource().digest().as_bytes()
    {
        return Err(SavingsProjectionError::DeployedIdentityMismatch);
    }
    let finding_reference = finding.finding().selected_provenance().evidence_reference();
    let expected_reference = evidence.deployed_sku_sha256.map(|sku_sha256| {
        observation_reference_with_sku_hash(
            finding.resource(),
            check,
            finding.finding().period(),
            evidence.evidence,
            sku_sha256,
        )
    });
    if evidence.evidence_reference != finding_reference
        || expected_reference.is_some_and(|expected| expected != finding_reference)
    {
        return Err(SavingsProjectionError::ObservationReferenceMismatch);
    }
    if !evidence_binding_matches(
        *finding.resource().digest().as_bytes(),
        evidence.deployed_resource_digest,
        *finding_reference.as_bytes(),
        *evidence.evidence_reference.as_bytes(),
    ) {
        return Err(SavingsProjectionError::EvidenceReferenceMismatch);
    }
    Ok(())
}

fn project_one(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    row: &SavingsRow<'_>,
) -> Result<String, SavingsProjectionError> {
    let Some(report_local_id) = current_finding_ordinal(view, row.finding) else {
        return Err(SavingsProjectionError::NotCurrentFinding);
    };
    let Some(check) = check_from_finding_rule(row.finding.finding().rule_id()) else {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    };
    validate_observation_binding(row.finding, check, row.evidence)?;
    if row.finding.resource().kind.as_str() != "AWS::RDS::DBInstance"
        || !safe_report.finding_matches(
            report_local_id,
            row.finding.finding(),
            row.finding.resource(),
            row.finding.rank(),
        )
    {
        return Err(SavingsProjectionError::NotCurrentFinding);
    }
    let findings = [AssessmentInput {
        subject: row.evidence.deployed_resource_digest,
        check,
        evidence: row.evidence.evidence,
        rates: row.rates,
        savings_threshold: row.savings_threshold,
        cleanup_guards: row.cleanup_guards,
    }];
    let rows = assess_batch(&findings);
    let classification = rows
        .first()
        .map(|r| r.classification())
        .unwrap_or(Classification::NotEligible);
    let Classification::Priced { monthly_savings } = classification else {
        return Err(SavingsProjectionError::NotPriced(classification));
    };
    let unit = match check {
        CheckId::ExcessThroughput => Unit::MonthlyThroughput,
        CheckId::UnderusedStorage => Unit::GBMonth,
    };
    let rate_authority = row.rates.authority(check);
    if rate_authority.is_none_or(|authority| {
        authority.currency() != Currency::USD
            || authority.unit() != unit
            || Some(authority.sku_sha256()) != row.evidence.deployed_sku_sha256
            || !authority.matches_finding(row.finding)
    }) {
        let reason = match check {
            CheckId::ExcessThroughput => NotAssessedReason::MissingThroughputRate,
            CheckId::UnderusedStorage => NotAssessedReason::MissingStorageRate,
        };
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(reason),
        ));
    }
    let text = amount_text(monthly_savings)?;
    let recommendation = SavingsRecommendationInput::new(
        row.finding,
        Some(text.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )
    .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    encode_savings_csv(view, safe_report, &[recommendation])
        .map_err(SavingsProjectionError::Projection)
}

/// Project a batch from the same live report. Only exact current finding
/// bindings are eligible; duplicate (check, deployed resource) bindings fail
/// closed, while distinct check IDs remain isolated.
pub fn project_savings_batch(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[SavingsRow<'_>],
) -> Result<String, SavingsProjectionError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows);
    }
    let mut seen: Vec<(CheckId, [u8; 32])> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for row in rows {
        if current_finding_ordinal(view, row.finding).is_none() {
            return Err(SavingsProjectionError::NotCurrentFinding);
        }
        let Some(check) = check_from_finding_rule(row.finding.finding().rule_id()) else {
            return Err(SavingsProjectionError::FindingRuleMismatch);
        };
        validate_observation_binding(row.finding, check, row.evidence)?;
        let binding = (check, row.evidence.deployed_resource_digest);
        if seen.contains(&binding) {
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        seen.try_reserve(1)
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        let document = project_one(view, safe_report, row)?;
        let body = document
            .strip_prefix(SAVINGS_CSV_HEADER)
            .ok_or(SavingsProjectionError::NotCurrentFinding)?;
        let next_len = csv
            .len()
            .checked_add(body.len())
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        let additional = next_len
            .checked_sub(csv.len())
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        csv.try_reserve(additional)
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        csv.push_str(body);
        seen.push(binding);
    }
    Ok(csv)
}

/// Current-only single-row projection. The check is derived from the finding's
/// rule ID so callers cannot accidentally reuse a finding for another policy.
pub fn project_savings_row(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    row: &SavingsRow<'_>,
) -> Result<String, SavingsProjectionError> {
    project_one(view, safe_report, row)
}

#[cfg(test)]
fn project_savings_observation(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    observation: DbObservation,
    rates: Rates,
    savings_threshold: i128,
    cleanup_guards: CleanupGuards,
) -> Result<String, SavingsProjectionError> {
    let row = SavingsRow::from_observation(
        finding,
        observation,
        rates,
        savings_threshold,
        cleanup_guards,
    )?;
    project_savings_row(view, safe_report, &row)
}

#[cfg(test)]
pub(crate) mod consumer_tests {
    use std::error::Error;

    use super::binding::evidence_binding_matches;
    use super::{
        BoundDbEvidence, SavingsProjectionError, SavingsRow, project_savings_batch,
        project_savings_observation, project_savings_row,
    };
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    };
    use crate::evidence::view::{
        AssessmentView, FindingView, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
    };
    use crate::prices::p01::{Currency, PriceDate};
    use crate::prices::p02::ingest_offer_file;
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    use super::super::{
        CheckId, Classification, CleanupGuards, DbEvidence, DbKind, NotAssessedReason,
        REQUIRED_LOOKBACK_HOURS, Rates,
    };
    use super::{RateAuthority, RateSpecification};

    const RDS_KIND: &str = "AWS::RDS::DBInstance";

    fn case_at(index: usize) -> Option<Case> {
        CASES.get(index).copied()
    }

    #[derive(Clone, Copy)]
    struct Case {
        check: CheckId,
        deployed_sku: &'static str,
        evidence: DbEvidence,
        monthly_micros: i128,
        unit_rate_micros: i128,
        amount: &'static str,
    }

    const CASES: [Case; 2] = [
        Case {
            check: CheckId::ExcessThroughput,
            deployed_sku: "THROUGHPUT-SKU",
            evidence: DbEvidence {
                db_kind: DbKind::ProvisionedThroughput,
                allocated_gib: 1000,
                provisioned_throughput_mbps: Some(500),
                observed_peak_throughput_mbps: Some(0),
                observed_peak_utilization_percent: None,
                dependency_scope_proven: true,
                lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
            },
            monthly_micros: 984_000_000,
            unit_rate_micros: 2_000_000,
            amount: "984.000000,USD,monthly,",
        },
        Case {
            check: CheckId::UnderusedStorage,
            deployed_sku: "STORAGE-SKU",
            evidence: DbEvidence {
                db_kind: DbKind::GeneralPurpose,
                allocated_gib: 400,
                provisioned_throughput_mbps: None,
                observed_peak_throughput_mbps: None,
                observed_peak_utilization_percent: Some(5),
                dependency_scope_proven: true,
                lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
            },
            monthly_micros: 300_000_000,
            unit_rate_micros: 1_000_000,
            amount: "300.000000,USD,monthly,",
        },
    ];

    fn db_key(region: &str) -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse(region)?,
            kind: Kind::parse(RDS_KIND)?,
            id: ResourceId::parse("db-0abc1234")?,
        })
    }

    fn finding(case: Case, resource: &ResourceKey, period: u64) -> Result<Finding, Box<dyn Error>> {
        let observation = DbObservation::new(
            resource,
            case.check,
            period,
            case.evidence,
            case.deployed_sku,
        );
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_770_000_000_000,
            1000,
            AmountBasis::Gross { usd_micros: 1 },
        )?;
        let version: &[u8] = match case.check {
            CheckId::ExcessThroughput => b"2",
            CheckId::UnderusedStorage => b"3",
        };
        Ok(Finding::new(
            case.check.finding_rule_id(),
            version,
            resource.id.as_str().as_bytes(),
            b"cloudwatch://lookback",
            observation.evidence_reference(),
            period,
            envelope,
        )?)
    }

    const RDS_PRICE_DOCUMENT: &[u8] = br#"{
        "formatVersion":"v1.0","publicationDate":"2026-02-01T00:00:00Z",
        "products":{"THROUGHPUT-SKU":{"sku":"THROUGHPUT-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}},
                     "UNRELATED-THROUGHPUT-SKU":{"sku":"UNRELATED-THROUGHPUT-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}},
                     "STORAGE-SKU":{"sku":"STORAGE-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}}},
        "terms":{"OnDemand":{
            "THROUGHPUT-SKU":{"THROUGHPUT-SKU.OD":{"sku":"THROUGHPUT-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"THROUGHPUT-SKU.OD.mb":{"rateCode":"THROUGHPUT-SKU.OD.mb","description":"monthly throughput","unit":"MBps-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.0000000000"}}}}},
            "UNRELATED-THROUGHPUT-SKU":{"UNRELATED-THROUGHPUT-SKU.OD":{"sku":"UNRELATED-THROUGHPUT-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"UNRELATED-THROUGHPUT-SKU.OD.mb":{"rateCode":"UNRELATED-THROUGHPUT-SKU.OD.mb","description":"same-unit unrelated throughput offer","unit":"MBps-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.0000000000"}}}}},
            "STORAGE-SKU":{"STORAGE-SKU.OD":{"sku":"STORAGE-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"STORAGE-SKU.OD.gb":{"rateCode":"STORAGE-SKU.OD.gb","description":"storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0000000000"}}}}}
        }}
    }"#;

    fn published_index(region: &Region) -> Result<PriceIndex, Box<dyn Error>> {
        Ok(ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            *region,
            RDS_PRICE_DOCUMENT,
        )?)
    }

    fn published_rates() -> Result<Rates, Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let index = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            RDS_PRICE_DOCUMENT,
        )?;
        Ok(Rates::from_price_index(
            &index,
            Some(RateSpecification {
                region: &region,
                sku: "THROUGHPUT-SKU",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "THROUGHPUT-SKU.OD.mb",
                at: PriceDate::parse("2026-01-15")?,
            }),
            Some(RateSpecification {
                region: &region,
                sku: "STORAGE-SKU",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "STORAGE-SKU.OD.gb",
                at: PriceDate::parse("2026-01-15")?,
            }),
        ))
    }

    fn rates() -> Result<Rates, Box<dyn Error>> {
        published_rates()
    }

    #[test]
    fn resolution_rejects_currency_unit_scope_date_and_dimension_mismatches()
    -> Result<(), Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let outdated = one_spec(
            &region,
            CheckId::ExcessThroughput,
            PriceDate::parse("2025-12-31")?,
        );
        assert!(
            Rates::from_price_index(&published_index(&region)?, Some(outdated), None)
                .authority(CheckId::ExcessThroughput)
                .is_none()
        );
        let wrong_service_document = RDS_PRICE_DOCUMENT
            .windows(b"AmazonRDS".len())
            .position(|window| window == b"AmazonRDS")
            .map(|offset| {
                let mut document = RDS_PRICE_DOCUMENT.to_vec();
                let end = offset
                    .checked_add(b"AmazonRDS".len())
                    .ok_or("servicecode fixture offset overflow")?;
                document
                    .get_mut(offset..end)
                    .ok_or("servicecode fixture range absent")?
                    .copy_from_slice(b"AmazonEC2");
                Ok::<_, Box<dyn Error>>(document)
            })
            .ok_or("servicecode fixture missing")??;
        let wrong_service = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            &wrong_service_document,
        )?;
        assert!(
            Rates::from_price_index(
                &wrong_service,
                Some(one_spec(
                    &region,
                    CheckId::ExcessThroughput,
                    PriceDate::parse("2026-01-15")?
                )),
                None,
            )
            .authority(CheckId::ExcessThroughput)
            .is_none()
        );
        let wrong_attributes = [("servicecode", "AmazonEC2"), ("regionCode", "us-east-1")];
        let wrong_scope = RateSpecification {
            dimensions: &wrong_attributes,
            ..one_spec(
                &region,
                CheckId::ExcessThroughput,
                PriceDate::parse("2026-01-15")?,
            )
        };
        assert!(
            Rates::from_price_index(&wrong_service, Some(wrong_scope), None)
                .authority(CheckId::ExcessThroughput)
                .is_none()
        );
        let spec = one_spec(
            &region,
            CheckId::ExcessThroughput,
            PriceDate::parse("2026-01-15")?,
        );

        let wrong_unit_document = RDS_PRICE_DOCUMENT
            .windows(b"MBps-Mo".len())
            .position(|window| window == b"MBps-Mo")
            .map(|offset| {
                let mut document = RDS_PRICE_DOCUMENT.to_vec();
                let end = offset
                    .checked_add(b"MBps-Mo".len())
                    .ok_or("unit fixture offset overflow")?;
                document
                    .get_mut(offset..end)
                    .ok_or("unit fixture range absent")?
                    .copy_from_slice(b"GB-Mo  ");
                Ok::<_, Box<dyn Error>>(document)
            })
            .ok_or("unit fixture missing")??;
        let wrong_unit = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            &wrong_unit_document,
        )?;
        let rates = Rates::from_price_index(&wrong_unit, Some(spec), None);
        assert!(rates.authority(CheckId::ExcessThroughput).is_none());

        let wrong_currency_document = RDS_PRICE_DOCUMENT
            .windows(b"\"USD\":\"2.0000000000\"".len())
            .position(|window| window == b"\"USD\":\"2.0000000000\"")
            .map(|offset| {
                let mut document = RDS_PRICE_DOCUMENT.to_vec();
                let marker = b"\"USD\":\"2.0000000000\"";
                let end = offset
                    .checked_add(marker.len())
                    .ok_or("currency fixture offset overflow")?;
                document
                    .get_mut(offset..end)
                    .ok_or("currency fixture range absent")?
                    .copy_from_slice(b"\"EUR\":\"2.0000000000\"");
                Ok::<_, Box<dyn Error>>(document)
            })
            .ok_or("currency fixture missing")??;
        let wrong_currency = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            &wrong_currency_document,
        )?;
        assert!(
            Rates::from_price_index(&wrong_currency, Some(spec), None)
                .authority(CheckId::ExcessThroughput)
                .is_none()
        );
        Ok(())
    }

    const RDS_DIMENSIONS: [(&str, &str); 2] =
        [("servicecode", "AmazonRDS"), ("regionCode", "us-east-1")];

    fn one_spec<'a>(region: &'a Region, check: CheckId, at: PriceDate) -> RateSpecification<'a> {
        match check {
            CheckId::ExcessThroughput => RateSpecification {
                region,
                sku: "THROUGHPUT-SKU",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "THROUGHPUT-SKU.OD.mb",
                at,
            },
            CheckId::UnderusedStorage => RateSpecification {
                region,
                sku: "STORAGE-SKU",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "STORAGE-SKU.OD.gb",
                at,
            },
        }
    }

    fn row<'view>(
        finding: FindingView<'view>,
        case: Case,
    ) -> Result<SavingsRow<'view>, Box<dyn Error>> {
        Ok(SavingsRow::from_observation(
            finding,
            DbObservation::new(
                finding.resource(),
                case.check,
                finding.finding().period(),
                case.evidence,
                case.deployed_sku,
            ),
            rates()?,
            100,
            CleanupGuards::default(),
        )?)
    }

    fn finding_for<'view>(
        findings: &[FindingView<'view>],
        check: CheckId,
    ) -> Result<FindingView<'view>, Box<dyn Error>> {
        findings
            .iter()
            .copied()
            .find(|finding| finding.finding().rule_id() == check.finding_rule_id())
            .ok_or_else(|| "missing view finding".into())
    }

    fn with_live_report<T>(
        cost_consent: bool,
        cases: &[Case],
        run: impl FnOnce(
            &AssessmentView<'_>,
            &ShareSafeReport<'_>,
            &[FindingView<'_>],
        ) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        with_live_report_at(cost_consent, cases, 11, 0, "us-east-1", run)
    }

    fn with_live_report_at<T>(
        cost_consent: bool,
        cases: &[Case],
        period: u64,
        _evidence_salt: u8,
        region: &str,
        run: impl FnOnce(
            &AssessmentView<'_>,
            &ShareSafeReport<'_>,
            &[FindingView<'_>],
        ) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        let account = AccountId::parse("123456789012")?;
        let key = db_key(region)?;
        let source = b"cloudwatch://lookback";
        let findings = cases
            .iter()
            .map(|case| finding(*case, &key, period))
            .collect::<Result<Vec<_>, _>>()?;
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let mut builder = ViewBuilder::new();
        let finding_refs: Vec<&Finding> = findings.iter().collect();
        let source_links = [(&key, source.as_slice())];
        builder.add_section(SectionInput {
            id: "savings",
            status: SectionStatus::Partial,
            findings: &finding_refs,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1_770_000_000_000,
        })?;
        let view = builder.finish();
        let accounts = if cost_consent {
            vec![account]
        } else {
            Vec::new()
        };
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
        let policy = if cost_consent {
            policy.with_cost_consent()
        } else {
            policy
        };
        let safe = share_view(&view, &policy)?;
        let view_findings: Vec<FindingView> = view.findings().collect();
        run(&view, &safe, &view_findings)
    }

    #[test]
    fn fixture_binding_rejects_foreign_resource_and_evidence_reference() {
        let resource = [1; 32];
        let reference = [2; 32];
        assert!(evidence_binding_matches(
            resource, resource, reference, reference
        ));
        assert!(!evidence_binding_matches(
            resource, [3; 32], reference, reference
        ));
        assert!(!evidence_binding_matches(
            resource, resource, reference, [4; 32]
        ));
    }

    pub fn priced_projection_and_adverse_recovery() -> Result<(), Box<dyn Error>> {
        let resolved = published_rates()?;
        for case in CASES {
            let authority = resolved
                .authority(case.check)
                .ok_or("resolved published authority missing")?;
            assert_eq!(authority.currency(), Currency::USD);
            assert_eq!(authority.rate_date(), PriceDate::parse("2026-01-01")?);
            assert_eq!(authority.quoted_at(), PriceDate::parse("2026-01-15")?);
            assert_eq!(authority.effective_start(), PriceDate::parse("2026-01-01")?);
            assert_eq!(authority.effective_end(), None);
            assert_ne!(authority.source_sha256(), [0; 32]);
            assert_ne!(authority.region_sha256(), [0; 32]);
            assert_ne!(authority.sku_sha256(), [0; 32]);
            assert_ne!(authority.dimension_sha256(), [0; 32]);
            assert_ne!(authority.offer_term_sha256(), [0; 32]);
            assert_ne!(authority.rate_identity_sha256(), [0; 32]);
            let expected_unit = match case.check {
                CheckId::ExcessThroughput => crate::prices::p01::Unit::MonthlyThroughput,
                CheckId::UnderusedStorage => crate::prices::p01::Unit::GBMonth,
            };
            assert_eq!(authority.unit(), expected_unit);
            assert_eq!(resolved.rate(case.check), Some(case.unit_rate_micros));
            with_live_report(true, &[case], |view, safe, findings| {
                let valid = row(finding_for(findings, case.check)?, case)?;
                let priced = project_savings_row(view, safe, &valid)?;
                assert!(priced.contains(case.amount));

                let exact = SavingsRow {
                    savings_threshold: case.monthly_micros,
                    ..valid
                };
                assert_eq!(project_savings_row(view, safe, &exact)?, priced);
                let above = SavingsRow {
                    savings_threshold: case
                        .monthly_micros
                        .checked_add(1)
                        .ok_or("test threshold overflow")?,
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &above),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::BelowThreshold { delta }
                    )) if delta == case.monthly_micros
                ));
                assert_eq!(project_savings_row(view, safe, &valid)?, priced);

                for guards in [
                    CleanupGuards {
                        deletion_protection: true,
                        retention_locked: false,
                    },
                    CleanupGuards {
                        deletion_protection: false,
                        retention_locked: true,
                    },
                ] {
                    let blocked = SavingsRow {
                        cleanup_guards: guards,
                        ..valid
                    };
                    assert!(matches!(
                        project_savings_row(view, safe, &blocked),
                        Err(SavingsProjectionError::NotPriced(
                            Classification::NotEligible
                        ))
                    ));
                    assert_eq!(project_savings_row(view, safe, &valid)?, priced);
                }

                let (missing_observation, observation_reason) = match case.check {
                    CheckId::ExcessThroughput => (
                        DbEvidence {
                            observed_peak_throughput_mbps: None,
                            ..case.evidence
                        },
                        NotAssessedReason::MissingThroughputObservation,
                    ),
                    CheckId::UnderusedStorage => (
                        DbEvidence {
                            observed_peak_utilization_percent: None,
                            ..case.evidence
                        },
                        NotAssessedReason::MissingObservation,
                    ),
                };
                for (evidence, _reason) in [
                    (missing_observation, observation_reason),
                    (
                        DbEvidence {
                            lookback_hours: None,
                            ..case.evidence
                        },
                        NotAssessedReason::MissingLookback,
                    ),
                    (
                        DbEvidence {
                            dependency_scope_proven: false,
                            ..case.evidence
                        },
                        NotAssessedReason::MissingDependencyScope,
                    ),
                ] {
                    let rejected = SavingsRow {
                        evidence: valid.evidence.with_measurements(evidence),
                        ..valid
                    };
                    assert!(matches!(
                        project_savings_row(view, safe, &rejected),
                        Err(SavingsProjectionError::ObservationReferenceMismatch)
                    ));
                    assert_eq!(project_savings_row(view, safe, &valid)?, priced);
                }

                let counterexample = match case.check {
                    CheckId::ExcessThroughput => DbEvidence {
                        observed_peak_throughput_mbps: Some(600),
                        ..case.evidence
                    },
                    CheckId::UnderusedStorage => DbEvidence {
                        observed_peak_utilization_percent: Some(10),
                        ..case.evidence
                    },
                };
                let rejected = SavingsRow {
                    evidence: valid.evidence.with_measurements(counterexample),
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &rejected),
                    Err(SavingsProjectionError::ObservationReferenceMismatch)
                ));
                assert_eq!(project_savings_row(view, safe, &valid)?, priced);
                let foreign_digest = SavingsRow {
                    evidence: BoundDbEvidence {
                        deployed_resource_digest: [9; 32],
                        ..valid.evidence
                    },
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &foreign_digest),
                    Err(SavingsProjectionError::DeployedIdentityMismatch)
                ));
                let other_subject = SavingsRow {
                    finding: finding_for(
                        findings,
                        match case.check {
                            CheckId::ExcessThroughput => CheckId::UnderusedStorage,
                            CheckId::UnderusedStorage => CheckId::ExcessThroughput,
                        },
                    )?,
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &other_subject),
                    Err(SavingsProjectionError::FindingRuleMismatch)
                ));
                let foreign_reference = SavingsRow {
                    evidence: BoundDbEvidence {
                        evidence: case.evidence,
                        deployed_resource_digest: valid.evidence.deployed_resource_digest,
                        deployed_sku_sha256: valid.evidence.deployed_sku_sha256,
                        evidence_reference: EvidenceReference::from_bytes([99; 32]),
                    },
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &foreign_reference),
                    Err(SavingsProjectionError::EvidenceReferenceMismatch)
                ));
                let foreign_resource = SavingsRow {
                    evidence: BoundDbEvidence {
                        evidence: case.evidence,
                        deployed_resource_digest: [99; 32],
                        deployed_sku_sha256: valid.evidence.deployed_sku_sha256,
                        evidence_reference: valid.evidence.evidence_reference,
                    },
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &foreign_resource),
                    Err(SavingsProjectionError::DeployedIdentityMismatch)
                ));
                let database_b_observation = SavingsRow {
                    evidence: BoundDbEvidence {
                        evidence: case.evidence,
                        deployed_resource_digest: [42; 32],
                        deployed_sku_sha256: valid.evidence.deployed_sku_sha256,
                        evidence_reference: EvidenceReference::from_bytes([43; 32]),
                    },
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &database_b_observation),
                    Err(SavingsProjectionError::DeployedIdentityMismatch)
                ));
                assert_eq!(project_savings_row(view, safe, &valid)?, priced);
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn fixture_price_resolution_fails_closed_and_recovers() -> Result<(), Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let index = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            RDS_PRICE_DOCUMENT,
        )?;
        let future_source_document = std::str::from_utf8(RDS_PRICE_DOCUMENT)?
            .replace("2026-02-01T00:00:00Z", "2026-03-01T00:00:00Z");
        let future_source = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            future_source_document.as_bytes(),
        )?;
        for case in CASES {
            let spec = one_spec(&region, case.check, PriceDate::parse("2026-01-15")?);
            let wrong_attributes = [("servicecode", "AmazonEC2"), ("regionCode", "us-east-1")];
            let wrong_scope = RateSpecification {
                dimensions: &wrong_attributes,
                ..spec
            };
            let duplicate_dimensions = [
                ("servicecode", "AmazonRDS"),
                ("servicecode", "AmazonRDS"),
                ("regionCode", "us-east-1"),
            ];
            let duplicate_scope = RateSpecification {
                dimensions: &duplicate_dimensions,
                ..spec
            };
            let valid = match case.check {
                CheckId::ExcessThroughput => Rates::from_price_index(&index, Some(spec), None),
                CheckId::UnderusedStorage => Rates::from_price_index(&index, None, Some(spec)),
            };
            let authority = valid
                .authority(case.check)
                .ok_or("missing valid test price authority")?;
            assert_eq!(
                authority.unit(),
                match case.check {
                    CheckId::ExcessThroughput => crate::prices::p01::Unit::MonthlyThroughput,
                    CheckId::UnderusedStorage => crate::prices::p01::Unit::GBMonth,
                }
            );
            assert_eq!(authority.currency(), crate::prices::p01::Currency::USD);
            assert_eq!(authority.source_sha256(), *index.source_sha256());
            assert_eq!(authority.source_date(), PriceDate::parse("2026-02-01")?);
            assert_eq!(authority.quoted_at(), PriceDate::parse("2026-01-15")?);
            assert_ne!(authority.region_sha256(), [0; 32]);
            assert_ne!(authority.sku_sha256(), [0; 32]);
            assert_ne!(authority.dimension_sha256(), [0; 32]);
            assert_ne!(authority.offer_term_sha256(), [0; 32]);
            assert_ne!(authority.rate_identity_sha256(), [0; 32]);
            assert_eq!(authority.rate_date(), PriceDate::parse("2026-01-01")?);
            assert_eq!(authority.quoted_at(), PriceDate::parse("2026-01-15")?);
            assert_eq!(authority.effective_start(), PriceDate::parse("2026-01-01")?);
            assert_eq!(authority.effective_end(), None);
            assert_eq!(valid.rate(case.check), Some(case.unit_rate_micros));
            let expired = match case.check {
                CheckId::ExcessThroughput => Rates::from_price_index(
                    &index,
                    Some(one_spec(
                        &region,
                        case.check,
                        PriceDate::parse("2025-12-31")?,
                    )),
                    None,
                ),
                CheckId::UnderusedStorage => Rates::from_price_index(
                    &index,
                    None,
                    Some(one_spec(
                        &region,
                        case.check,
                        PriceDate::parse("2025-12-31")?,
                    )),
                ),
            };
            assert!(expired.authority(case.check).is_none());
            assert!(expired.rate(case.check).is_none());
            let wrong_sku = RateSpecification {
                sku: "UNKNOWN-SKU",
                ..spec
            };
            let wrong_dimension = RateSpecification {
                dimension_code: "unknown",
                ..spec
            };
            let wrong_region = Region::parse("us-west-2")?;
            let wrong_region_spec = RateSpecification {
                region: &wrong_region,
                ..spec
            };
            for unresolved in [
                match case.check {
                    CheckId::ExcessThroughput => {
                        Rates::from_price_index(&index, Some(wrong_sku), None)
                    }
                    CheckId::UnderusedStorage => {
                        Rates::from_price_index(&index, None, Some(wrong_sku))
                    }
                },
                match case.check {
                    CheckId::ExcessThroughput => {
                        Rates::from_price_index(&index, Some(wrong_dimension), None)
                    }
                    CheckId::UnderusedStorage => {
                        Rates::from_price_index(&index, None, Some(wrong_dimension))
                    }
                },
                match case.check {
                    CheckId::ExcessThroughput => {
                        Rates::from_price_index(&index, Some(wrong_region_spec), None)
                    }
                    CheckId::UnderusedStorage => {
                        Rates::from_price_index(&index, None, Some(wrong_region_spec))
                    }
                },
                match case.check {
                    CheckId::ExcessThroughput => {
                        Rates::from_price_index(&index, Some(wrong_scope), None)
                    }
                    CheckId::UnderusedStorage => {
                        Rates::from_price_index(&index, None, Some(wrong_scope))
                    }
                },
                match case.check {
                    CheckId::ExcessThroughput => {
                        Rates::from_price_index(&index, Some(duplicate_scope), None)
                    }
                    CheckId::UnderusedStorage => {
                        Rates::from_price_index(&index, None, Some(duplicate_scope))
                    }
                },
                match case.check {
                    CheckId::ExcessThroughput => Rates::from_price_index(&index, None, None),
                    CheckId::UnderusedStorage => Rates::from_price_index(&index, None, None),
                },
            ] {
                assert!(unresolved.authority(case.check).is_none());
                assert!(unresolved.rate(case.check).is_none());
            }
        }
        for case in CASES {
            let future_rates = match case.check {
                CheckId::ExcessThroughput => Rates::from_price_index(
                    &future_source,
                    Some(one_spec(
                        &region,
                        case.check,
                        PriceDate::parse("2026-01-15")?,
                    )),
                    None,
                ),
                CheckId::UnderusedStorage => Rates::from_price_index(
                    &future_source,
                    None,
                    Some(one_spec(
                        &region,
                        case.check,
                        PriceDate::parse("2026-01-15")?,
                    )),
                ),
            };
            assert!(future_rates.rate(case.check).is_some());
            assert!(future_rates.authority(case.check).is_some());
            assert_eq!(
                future_rates
                    .authority(case.check)
                    .ok_or("missing future test price authority")?
                    .source_date(),
                PriceDate::parse("2026-03-01")?
            );
            with_live_report(true, &[*case], |view, safe, findings| {
                let future = SavingsRow {
                    rates: future_rates,
                    ..row(finding_for(findings, case.check)?, *case)?
                };
                assert!(future.rates.rate(case.check).is_some());
                assert!(future.rates.authority(case.check).is_some());
                assert_eq!(
                    future
                        .rates
                        .authority(case.check)
                        .ok_or("missing future row price authority")?
                        .source_date(),
                    PriceDate::parse("2026-03-01")?
                );
                let reason = match case.check {
                    CheckId::ExcessThroughput => NotAssessedReason::MissingThroughputRate,
                    CheckId::UnderusedStorage => NotAssessedReason::MissingStorageRate,
                };
                assert!(matches!(
                    project_savings_row(view, safe, &future),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(actual)
                    )) if actual == reason
                ));
                Ok(())
            })?;
            with_live_report_at(
                true,
                &[*case],
                11,
                0,
                "us-west-2",
                |view, safe, findings| {
                    let foreign_region = SavingsRow {
                        rates: match case.check {
                            CheckId::ExcessThroughput => Rates::from_price_index(
                                &index,
                                Some(one_spec(
                                    &region,
                                    case.check,
                                    PriceDate::parse("2026-01-15")?,
                                )),
                                None,
                            ),
                            CheckId::UnderusedStorage => Rates::from_price_index(
                                &index,
                                None,
                                Some(one_spec(
                                    &region,
                                    case.check,
                                    PriceDate::parse("2026-01-15")?,
                                )),
                            ),
                        },
                        ..row(finding_for(findings, case.check)?, *case)?
                    };
                    let reason = match case.check {
                        CheckId::ExcessThroughput => NotAssessedReason::MissingThroughputRate,
                        CheckId::UnderusedStorage => NotAssessedReason::MissingStorageRate,
                    };
                    assert!(matches!(
                        project_savings_row(view, safe, &foreign_region),
                        Err(SavingsProjectionError::NotPriced(
                            Classification::NotAssessed(actual)
                        )) if actual == reason
                    ));
                    Ok(())
                },
            )?;
        }
        with_live_report(true, &[case_at(0)], |view, safe, findings| {
            let missing = SavingsRow {
                rates: Rates::from_price_index(&index, None, None),
                ..row(
                    finding_for(findings, CheckId::ExcessThroughput)?,
                    case_at(0),
                )?
            };
            assert!(matches!(
                project_savings_row(view, safe, &missing),
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingThroughputRate)
                ))
            ));
            let recovered = SavingsRow {
                rates: Rates::from_price_index(
                    &index,
                    Some(one_spec(
                        &region,
                        CheckId::ExcessThroughput,
                        PriceDate::parse("2026-01-15")?,
                    )),
                    None,
                ),
                ..missing
            };
            assert!(project_savings_row(view, safe, &recovered)?.contains(case_at(0).amount));
            Ok(())
        })?;
        with_live_report(true, &[case_at(1)], |view, safe, findings| {
            let missing = SavingsRow {
                rates: Rates::from_price_index(&index, None, None),
                ..row(
                    finding_for(findings, CheckId::UnderusedStorage)?,
                    case_at(1),
                )?
            };
            assert!(matches!(
                project_savings_row(view, safe, &missing),
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
                ))
            ));
            let recovered = SavingsRow {
                rates: Rates::from_price_index(
                    &index,
                    None,
                    Some(one_spec(
                        &region,
                        CheckId::UnderusedStorage,
                        PriceDate::parse("2026-01-15")?,
                    )),
                ),
                ..missing
            };
            assert!(project_savings_row(view, safe, &recovered)?.contains(case_at(1).amount));
            Ok(())
        })?;
        Ok(())
    }

    #[test]
    fn future_dated_or_foreign_region_rates_are_not_claimed() -> Result<(), Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let index = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            RDS_PRICE_DOCUMENT,
        )?;
        for case in CASES {
            with_live_report(true, &[*case], |view, safe, findings| {
                let future_date_rates = match case.check {
                    CheckId::ExcessThroughput => Rates::from_price_index(
                        &index,
                        Some(one_spec(
                            &region,
                            case.check,
                            PriceDate::parse("2026-03-15")?,
                        )),
                        None,
                    ),
                    CheckId::UnderusedStorage => Rates::from_price_index(
                        &index,
                        None,
                        Some(one_spec(
                            &region,
                            case.check,
                            PriceDate::parse("2026-03-15")?,
                        )),
                    ),
                };
                let row = SavingsRow {
                    rates: future_date_rates,
                    ..row(finding_for(findings, case.check)?, *case)?
                };
                assert!(row.rates.rate(case.check).is_none());
                assert!(row.rates.authority(case.check).is_none());
                let reason = match case.check {
                    CheckId::ExcessThroughput => NotAssessedReason::MissingThroughputRate,
                    CheckId::UnderusedStorage => NotAssessedReason::MissingStorageRate,
                };
                assert!(matches!(
                    project_savings_row(view, safe, &row),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(actual)
                    )) if actual == reason
                ));
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn stale_finding_and_foreign_identity_are_rejected() -> Result<(), Box<dyn Error>> {
        for case in CASES {
            with_live_report(true, &[case], |view, safe, findings| {
                let valid = row(finding_for(findings, case.check)?, case)?;
                let stale_result = with_live_report_at(
                    true,
                    &[case],
                    12,
                    1,
                    "us-east-1",
                    |_, _, stale_findings| {
                        let stale = row(finding_for(stale_findings, case.check)?, case)?;
                        Ok(project_savings_row(view, safe, &stale))
                    },
                )?;
                assert!(matches!(
                    stale_result,
                    Err(SavingsProjectionError::NotCurrentFinding)
                ));
                let foreign = SavingsRow {
                    evidence: BoundDbEvidence {
                        evidence: case.evidence,
                        deployed_resource_digest: [9; 32],
                        deployed_sku_sha256: valid.evidence.deployed_sku_sha256,
                        evidence_reference: valid.evidence.evidence_reference,
                    },
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &foreign),
                    Err(SavingsProjectionError::DeployedIdentityMismatch)
                ));
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn redaction_withholds_account_but_retains_amount() -> Result<(), Box<dyn Error>> {
        for case in CASES {
            let withheld = with_live_report(false, &[case], |view, safe, findings| {
                let valid = row(finding_for(findings, case.check)?, case)?;
                Ok(project_savings_row(view, safe, &valid)?)
            })?;
            assert!(withheld.contains(&format!(",,{}", case.amount)));
            let consented = with_live_report(true, &[case], |view, safe, findings| {
                let valid = row(finding_for(findings, case.check)?, case)?;
                Ok(project_savings_row(view, safe, &valid)?)
            })?;
            assert!(consented.contains(&format!("123456789012,{}", case.amount)));
        }
        Ok(())
    }

    #[test]
    fn projection_fixture_rejects_same_unit_unrelated_sku_then_recovers()
    -> Result<(), Box<dyn Error>> {
        let Some(case) = CASES.first().copied() else {
            return Err("missing throughput fixture".into());
        };
        let region = Region::parse("us-east-1")?;
        let index = published_index(&region)?;
        let unrelated = Rates::from_price_index(
            &index,
            Some(RateSpecification {
                region: &region,
                sku: "UNRELATED-THROUGHPUT-SKU",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "UNRELATED-THROUGHPUT-SKU.OD.mb",
                at: PriceDate::parse("2026-01-15")?,
            }),
            None,
        );
        assert_eq!(unrelated.rate(case.check), Some(case.unit_rate_micros));
        assert_eq!(
            unrelated
                .authority(case.check)
                .ok_or("missing unrelated test authority")?
                .unit(),
            crate::prices::p01::Unit::MonthlyThroughput
        );
        with_live_report(true, &[case], |view, safe, findings| {
            let finding = finding_for(findings, case.check)?;
            let wrong_sku_observation = DbObservation::new(
                finding.resource(),
                case.check,
                finding.finding().period(),
                case.evidence,
                "UNRELATED-THROUGHPUT-SKU",
            );
            assert!(matches!(
                project_savings_observation(
                    view,
                    safe,
                    finding,
                    wrong_sku_observation,
                    published_rates()?,
                    100,
                    CleanupGuards::default(),
                ),
                Err(SavingsProjectionError::ObservationReferenceMismatch)
            ));
            let observation = DbObservation::new(
                finding.resource(),
                case.check,
                finding.finding().period(),
                case.evidence,
                case.deployed_sku,
            );
            assert!(matches!(
                project_savings_observation(
                    view,
                    safe,
                    finding,
                    observation,
                    unrelated,
                    100,
                    CleanupGuards::default(),
                ),
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingThroughputRate)
                ))
            ));
            let recovered = project_savings_observation(
                view,
                safe,
                finding,
                observation,
                published_rates(),
                100,
                CleanupGuards::default(),
            )?;
            assert!(recovered.contains(case.amount));
            Ok(())
        })?;
        Ok(())
    }

    #[test]
    fn observation_fixture_rejects_then_recovers() -> Result<(), Box<dyn Error>> {
        let Some(case) = CASES.first().copied() else {
            return Err("missing observation fixture".into());
        };
        with_live_report(true, &[case], |view, safe, findings| {
            let finding = finding_for(findings, case.check)?;
            let valid = DbObservation::new(
                finding.resource(),
                case.check,
                finding.finding().period(),
                case.evidence,
                case.deployed_sku,
            );
            let recovery = DbEvidence {
                lookback_hours: None,
                ..case.evidence
            };
            let stale_commitment = DbObservation {
                evidence: recovery,
                ..valid
            };
            assert!(matches!(
                project_savings_observation(
                    view,
                    safe,
                    finding,
                    stale_commitment,
                    rates()?,
                    100,
                    CleanupGuards::default(),
                ),
                Err(SavingsProjectionError::ObservationReferenceMismatch)
            ));
            let recovered = project_savings_observation(
                view,
                safe,
                finding,
                valid,
                rates()?,
                100,
                CleanupGuards::default(),
            )?;
            assert!(recovered.contains(case.amount));

            let recovery_case = Case {
                evidence: recovery,
                ..case
            };
            with_live_report(true, &[recovery_case], |view, safe, findings| {
                let finding = finding_for(findings, recovery_case.check)?;
                let observation = DbObservation::new(
                    finding.resource(),
                    recovery_case.check,
                    finding.finding().period(),
                    recovery,
                    recovery_case.deployed_sku,
                );
                assert!(matches!(
                    project_savings_observation(
                        view,
                        safe,
                        finding,
                        observation,
                        rates()?,
                        100,
                        CleanupGuards::default(),
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingLookback)
                    ))
                ));
                Ok(())
            })?;
            Ok(())
        })
    }

    pub fn duplicate_binding_fails_but_batch_projects_distinct() -> Result<(), Box<dyn Error>> {
        with_live_report(true, &CASES, |view, safe, findings| {
            let rows = CASES
                .iter()
                .map(|case| row(finding_for(findings, case.check)?, *case))
                .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
            for valid in &rows {
                assert!(matches!(
                    project_savings_batch(view, safe, &[*valid, *valid]),
                    Err(SavingsProjectionError::DuplicateBinding)
                ));
            }
            let batch = project_savings_batch(view, safe, &rows)?;
            assert_eq!(batch.matches("\r\n").count(), 3);
            for case in CASES {
                assert!(batch.contains(case.amount));
            }

            let rejected = SavingsRow {
                evidence: item_at(&rows, 1).evidence.with_measurements(DbEvidence {
                    lookback_hours: None,
                    ..item_at(&rows, 1).evidence.evidence
                }),
                ..*item_at(&rows, 1)
            };
            assert!(matches!(
                project_savings_batch(view, safe, &[*item_at(&rows, 0), rejected]),
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingLookback)
                ))
            ));
            assert_eq!(project_savings_batch(view, safe, &rows)?, batch);
            Ok(())
        })
    }
}
