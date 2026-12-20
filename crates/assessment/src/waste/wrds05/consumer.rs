//! wrds05 — local consuming boundary from deployed resource and current
//! evidence to the existing recommendations and savings output. Findings,
//! identities, provenance and periods are supplied by the live report; this
//! module does not synthesize report or AWS evidence.
use crate::evidence::fact::EvidenceReference;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_AMOUNT_BYTES, MAX_SAVINGS_CSV_OUTPUT_BYTES,
    MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER, SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use crate::prices::p01::{Currency, PriceDate, Unit};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::rate::{RateQuery, resolve_rate};
use inventory_core::inventory::ResourceKey;

use super::{
    AssessmentInput, CheckId, Classification, CleanupGuards, DbEvidence, DbKind, NotAssessedReason,
    Rates, assess_batch, check_from_finding_rule,
};

const RDS_SERVICE_CODE: &str = "AmazonRDS";
const PRICE_SCALE_TO_MICROS: i128 = 10_000;

/// A producer observation committed to the deployed identity and the finding's
/// exact policy and period. Private measurements cannot be swapped after its
/// commitment is placed in a finding's evidence reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DbObservation {
    evidence: DbEvidence,
    resource_digest: [u8; 32],
    check: CheckId,
    period: u64,
    evidence_reference: EvidenceReference,
}

impl DbObservation {
    pub fn new(
        finding: FindingView<'_>,
        evidence: DbEvidence,
    ) -> Result<Self, SavingsProjectionError> {
        let Some(check) = check_from_finding_rule(finding.finding().rule_id()) else {
            return Err(SavingsProjectionError::FindingRuleMismatch);
        };
        let resource_digest = *finding.resource().digest().as_bytes();
        let period = finding.finding().period();
        let evidence_reference = observation_reference(resource_digest, check, period, evidence);
        if finding.finding().selected_provenance().evidence_reference() != evidence_reference {
            return Err(SavingsProjectionError::ObservationReferenceMismatch);
        }
        Ok(Self { evidence, resource_digest, check, period, evidence_reference })
    }

    pub const fn evidence_reference(self) -> EvidenceReference { self.evidence_reference }
}

/// Canonical source-reference commitment for a producer's measured RDS observation.
/// Use the same typed resource, check, period, and exact quantities passed to
/// `DbObservation::new`; changing a committed value invalidates the finding
/// reference. This binds evidence bytes but does not attest AWS origin.
pub fn evidence_reference_for_observation(
    resource: &ResourceKey,
    check: CheckId,
    period: u64,
    evidence: DbEvidence,
) -> EvidenceReference {
    observation_reference(*resource.digest().as_bytes(), check, period, evidence)
}

fn observation_reference(
    resource_digest: [u8; 32],
    check: CheckId,
    period: u64,
    evidence: DbEvidence,
) -> EvidenceReference {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(b"aws-inventory:wrds05:rds-observation:v1");
    hash.update(resource_digest);
    hash.update([match check { CheckId::ExcessThroughput => 1, CheckId::UnderusedStorage => 2 }]);
    hash.update(period.to_be_bytes());
    hash.update([match evidence.db_kind { DbKind::ProvisionedThroughput => 1, DbKind::GeneralPurpose => 2 }]);
    hash.update(evidence.allocated_gib.to_be_bytes());
    hash.update(encode_optional_quantity(evidence.provisioned_throughput_mbps));
    hash.update(encode_optional_quantity(evidence.observed_peak_throughput_mbps));
    hash.update(encode_optional_quantity(evidence.observed_peak_utilization_percent));
    hash.update([u8::from(evidence.dependency_scope_proven)]);
    hash.update(encode_optional_quantity(evidence.lookback_hours));
    EvidenceReference::from_bytes(hash.finalize().into())
}

fn encode_optional_quantity(quantity: Option<i128>) -> [u8; 17] {
    let mut encoded = [0; 17];
    if let Some(quantity) = quantity {
        encoded[0] = 1;
        encoded[1..].copy_from_slice(&quantity.to_be_bytes());
    }
    encoded
}

/// Exact published-price lineage for one component rate, retaining source,
/// offer identity, effective interval anchor, currency and unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateAuthority {
    source_sha256: [u8; 32],
    source_date: PriceDate,
    rate_date: PriceDate,
    queried_at: PriceDate,
    region_sha256: [u8; 32],
    sku_sha256: [u8; 32],
    dimension_sha256: [u8; 32],
    offer_term_sha256: [u8; 32],
    rate_identity_sha256: [u8; 32],
    monthly_micros: i128,
    effective_start: PriceDate,
    effective_end: Option<PriceDate>,
    currency: Currency,
    unit: Unit,
}

impl RateAuthority {
    pub const fn source_sha256(self) -> [u8; 32] { self.source_sha256 }
    pub const fn source_date(self) -> PriceDate { self.source_date }
    pub const fn rate_date(self) -> PriceDate { self.rate_date }
    pub const fn queried_at(self) -> PriceDate { self.queried_at }
    pub const fn region_sha256(self) -> [u8; 32] { self.region_sha256 }
    pub const fn sku_sha256(self) -> [u8; 32] { self.sku_sha256 }
    pub const fn dimension_sha256(self) -> [u8; 32] { self.dimension_sha256 }
    pub const fn offer_term_sha256(self) -> [u8; 32] { self.offer_term_sha256 }
    pub const fn rate_identity_sha256(self) -> [u8; 32] { self.rate_identity_sha256 }
    pub const fn monthly_micros(self) -> i128 { self.monthly_micros }
    pub const fn effective_start(self) -> PriceDate { self.effective_start }
    pub const fn effective_end(self) -> Option<PriceDate> { self.effective_end }
    pub const fn currency(self) -> Currency { self.currency }
    pub const fn unit(self) -> Unit { self.unit }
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
    {
        return None;
    }
    if spec.sku.is_empty()
        || spec.dimension_code.is_empty()
        || spec.dimension_code.split('.').next() != Some(spec.sku)
    {
        return None;
    }
    let scoped_service = spec.dimensions.iter().any(|(key, value)| {
        *key == "servicecode" && *value == RDS_SERVICE_CODE
    });
    let scoped_region = spec.dimensions.iter().any(|(key, value)| {
        *key == "regionCode" && *value == spec.region.as_str()
    });
    if !scoped_service || !scoped_region {
        return None;
    }
    let resolved = resolve_rate(index, RateQuery {
        region: spec.region,
        sku: spec.sku,
        dimensions: spec.dimensions,
        term_type: "OnDemand",
        dimension_code: spec.dimension_code,
        currency: Currency::USD,
        at: PriceInstant::midnight(spec.at),
        tier: 0,
    }).ok()?;
    let indexed = resolved.rate();
    let rate = indexed.as_rate()?;
    if rate.unit() != expected_unit || rate.amount().currency() != Currency::USD {
        return None;
    }
    let scaled = rate.amount().scaled_units();
    if scaled < 0 || scaled % PRICE_SCALE_TO_MICROS != 0 {
        return None;
    }
    let monthly_micros = scaled.checked_div(PRICE_SCALE_TO_MICROS)?;
    if monthly_micros < 0 {
        return None;
    }
    let authority = RateAuthority {
        source_sha256: *index.source_sha256(),
        source_date: index.source_date(),
        rate_date: rate.rate_date(),
        queried_at: spec.at,
        region_sha256: sha256(spec.region.as_str().as_bytes()),
        sku_sha256: sha256(spec.sku.as_bytes()),
        dimension_sha256: sha256(spec.dimension_code.as_bytes()),
        offer_term_sha256: sha256(indexed.offer_term_code().as_bytes()),
        rate_identity_sha256: sha256(indexed.identity().as_bytes()),
        monthly_micros,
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
        let throughput = throughput.and_then(|spec| {
            resolve_component_rate(index, spec, Unit::MonthlyThroughput)
        });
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
    #[error("observation does not match the finding's committed evidence")]
    ObservationReferenceMismatch,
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
            && candidate.finding().selected_provenance().evidence_reference()
                == requested.finding().selected_provenance().evidence_reference()
    })?;
    u32::try_from(ordinal).ok()
}

/// One bound row: the opaque observation, current finding and resolved rates.
/// Measurements and identity cannot be replaced independently of commitment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsRow<'view> {
    pub finding: FindingView<'view>,
    observation: DbObservation,
    pub rates: Rates,
    pub savings_threshold: i128,
    pub cleanup_guards: CleanupGuards,
}

impl<'view> SavingsRow<'view> {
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
            || observation.resource_digest != *finding.resource().digest().as_bytes()
            || observation.check != check
            || observation.period != finding.finding().period()
        {
            return Err(SavingsProjectionError::DeployedIdentityMismatch);
        }
        if finding.finding().selected_provenance().evidence_reference()
            != observation.evidence_reference
        {
            return Err(SavingsProjectionError::ObservationReferenceMismatch);
        }
        Ok(Self { finding, observation, rates, savings_threshold, cleanup_guards })
    }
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
    let expected_reference = observation_reference(
        *row.finding.resource().digest().as_bytes(),
        check,
        row.finding.finding().period(),
        row.observation.evidence,
    );
    if row.observation.resource_digest != *row.finding.resource().digest().as_bytes() {
        return Err(SavingsProjectionError::DeployedIdentityMismatch);
    }
    if row.observation.check != check
        || row.observation.period != row.finding.finding().period()
        || row.observation.evidence_reference != expected_reference
        || row.finding.finding().selected_provenance().evidence_reference() != expected_reference
    {
        return Err(SavingsProjectionError::ObservationReferenceMismatch);
    }
    let findings = [AssessmentInput {
        subject: row.observation.resource_digest,
        check,
        evidence: row.observation.evidence,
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
    if !matches!(rate_authority, Some(authority) if {
        authority.monthly_micros() == row.rates.rate(check).unwrap_or(-1)
            && authority.currency() == Currency::USD
            && authority.unit() == unit
            && authority.queried_at() >= authority.effective_start()
            && authority.queried_at() <= authority.source_date()
            && authority.effective_start() <= authority.rate_date()
            && authority.rate_date() <= authority.queried_at()
            && authority.effective_end().map_or(true, |end| authority.queried_at() < end)
            && authority.region_sha256()
                == sha256(row.finding.resource().region.as_str().as_bytes())
    }) {
        let reason = match check {
            CheckId::ExcessThroughput => NotAssessedReason::MissingThroughputRate,
            CheckId::UnderusedStorage => NotAssessedReason::MissingStorageRate,
        };
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(reason),
        ));
    }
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
        let binding = (check, row.observation.resource_digest);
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

/// Production observation-to-result entry point. A finding's selected
/// provenance must commit to the exact typed resource, check, period and
/// measurements before the observation is classified or priced.
pub fn project_savings_observation(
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
    project_one(view, safe_report, &row)
}

#[cfg(test)]
pub(crate) mod consumer_tests {
    use std::error::Error;

    use super::{
        DbObservation, SavingsProjectionError, SavingsRow, project_savings_batch,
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
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use crate::prices::p01::{Currency, PriceDate};
    use crate::prices::p02::ingest_offer_file;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    use super::super::{
        CheckId, Classification, CleanupGuards, DbEvidence, DbKind, NotAssessedReason, Rates,
        REQUIRED_LOOKBACK_HOURS,
    };
    use super::{RateAuthority, RateSpecification};

    const RDS_KIND: &str = "AWS::RDS::DBInstance";

    #[derive(Clone, Copy)]
    struct Case {
        check: CheckId,
        evidence: DbEvidence,
        monthly_micros: i128,
        unit_rate_micros: i128,
        amount: &'static str,
    }

    const CASES: [Case; 2] = [
        Case {
            check: CheckId::ExcessThroughput,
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

    fn db_key() -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse(RDS_KIND)?,
            id: ResourceId::parse("db-0abc1234")?,
        })
    }

    fn finding(case: Case, _evidence_id: u8, period: u64) -> Result<Finding, Box<dyn Error>> {
        let resource = db_key()?;
        let evidence_reference = super::evidence_reference_for_observation(
            &resource, case.check, period, case.evidence,
        );
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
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
            b"db-0abc1234",
            b"cloudwatch://lookback",
            evidence_reference,
            period,
            envelope,
        )?)
    }

    const RDS_PRICE_DOCUMENT: &[u8] = br#"{
        "formatVersion":"v1.0","publicationDate":"2026-02-01T00:00:00Z",
        "products":{"THROUGHPUT-SKU":{"sku":"THROUGHPUT-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}},
                     "STORAGE-SKU":{"sku":"STORAGE-SKU","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}}},
        "terms":{"OnDemand":{
            "THROUGHPUT-SKU":{"THROUGHPUT-SKU.OD":{"sku":"THROUGHPUT-SKU","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"THROUGHPUT-SKU.OD.mb":{"rateCode":"THROUGHPUT-SKU.OD.mb","description":"monthly throughput","unit":"MBps-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.0000000000"}}}}},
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

    fn published_rates() -> Rates {
        let region = Region::parse("us-east-1").expect("valid region");
        let index = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            RDS_PRICE_DOCUMENT,
        ).expect("valid published price document");
        Rates::from_price_index(
            &index,
            Some(RateSpecification {
                region: &region,
                sku: "THROUGHPUT-SKU",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "THROUGHPUT-SKU.OD.mb",
                at: PriceDate::parse("2026-01-15").expect("valid date"),
            }),
            Some(RateSpecification {
                region: &region,
                sku: "STORAGE-SKU",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "STORAGE-SKU.OD.gb",
                at: PriceDate::parse("2026-01-15").expect("valid date"),
            }),
        )
    }

    fn rates() -> Rates {
        published_rates()
    }

    #[test]
    fn resolution_rejects_currency_unit_scope_date_and_dimension_mismatches() -> Result<(), Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let outdated = one_spec(&region, CheckId::ExcessThroughput, PriceDate::parse("2025-12-31")?);
        assert!(Rates::from_price_index(&published_index(&region)?, Some(outdated), None)
            .authority(CheckId::ExcessThroughput).is_none());
        let wrong_source_document = RDS_PRICE_DOCUMENT
            .windows(b"2026-01-01".len())
            .position(|window| window == b"2026-01-01")
            .map(|offset| {
                let mut document = RDS_PRICE_DOCUMENT.to_vec();
                document[offset..offset + b"2026-01-01".len()].copy_from_slice(b"2027-01-01");
                document
            })
            .expect("effective date fixture");
        let wrong_source = ingest_offer_file(
            inventory_fleet_core::Partition::Aws, region, &wrong_source_document,
        )?;
        let wrong_service_document = RDS_PRICE_DOCUMENT
            .windows(b"AmazonRDS".len())
            .position(|window| window == b"AmazonRDS")
            .map(|offset| {
                let mut document = RDS_PRICE_DOCUMENT.to_vec();
                document[offset..offset + b"AmazonRDS".len()].copy_from_slice(b"AmazonEC2");
                document
            })
            .expect("servicecode fixture");
        let wrong_service = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            &wrong_service_document,
        )?;
        assert!(Rates::from_price_index(
            &wrong_service,
            Some(one_spec(&region, CheckId::ExcessThroughput, PriceDate::parse("2026-01-15")?)),
            None,
        ).authority(CheckId::ExcessThroughput).is_none());
        let wrong_attributes = [("servicecode", "AmazonEC2"), ("regionCode", "us-east-1")];
        let wrong_scope = RateSpecification { dimensions: &wrong_attributes, ..one_spec(&region, CheckId::ExcessThroughput, PriceDate::parse("2026-01-15")?) };
        assert!(Rates::from_price_index(&wrong_service, Some(wrong_scope), None)
            .authority(CheckId::ExcessThroughput).is_none());
        let spec = one_spec(&region, CheckId::ExcessThroughput, PriceDate::parse("2026-01-15")?);

        let wrong_unit_document = RDS_PRICE_DOCUMENT
            .windows(b"MBps-Mo".len())
            .position(|window| window == b"MBps-Mo")
            .map(|offset| {
                let mut document = RDS_PRICE_DOCUMENT.to_vec();
                document[offset..offset + b"MBps-Mo".len()].copy_from_slice(b"GB-Mo  ");
                document
            })
            .expect("unit fixture");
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
                document[offset..offset + b"\"USD\":\"2.0000000000\"".len()]
                    .copy_from_slice(b"\"EUR\":\"2.0000000000\"");
                document
            })
            .expect("currency fixture");
        let wrong_currency = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            &wrong_currency_document,
        )?;
        assert!(Rates::from_price_index(&wrong_currency, Some(spec), None)
            .authority(CheckId::ExcessThroughput).is_none());
        Ok(())
    }

    const RDS_DIMENSIONS: [(&str, &str); 2] = [
        ("servicecode", "AmazonRDS"),
        ("regionCode", "us-east-1"),
    ];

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

    fn row<'view>(finding: FindingView<'view>, case: Case) -> SavingsRow<'view> {
        SavingsRow::from_observation(
            finding,
            DbObservation::new(finding, case.evidence)
                .expect("fixture finding commits to its observation"),
            rates(),
            100,
            CleanupGuards::default(),
        )
        .expect("fixture finding commits to its observation")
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
        with_live_report_at(cost_consent, cases, 11, 0, run)
    }

    fn with_live_report_at<T>(
        cost_consent: bool,
        cases: &[Case],
        period: u64,
        evidence_salt: u8,
        run: impl FnOnce(
            &AssessmentView<'_>,
            &ShareSafeReport<'_>,
            &[FindingView<'_>],
        ) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        let account = AccountId::parse("123456789012")?;
        let key = db_key()?;
        let source = b"cloudwatch://lookback";
        let findings = cases
            .iter()
            .enumerate()
            .map(|(index, case)| finding(*case, evidence_salt + 17 + index as u8, period))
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
            observed_at_ms: 1_735_689_600_000,
        })?;
        let view = builder.finish();
        let accounts = if cost_consent { vec![account] } else { Vec::new() };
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

    pub fn priced_projection_and_adverse_recovery() -> Result<(), Box<dyn Error>> {
        let resolved = published_rates();
        for case in CASES {
            let authority = resolved.authority(case.check).expect("resolved published authority");
            assert_eq!(authority.currency(), Currency::USD);
            assert_eq!(authority.rate_date(), PriceDate::parse("2026-01-01")?);
            assert_eq!(authority.queried_at(), PriceDate::parse("2026-01-15")?);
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
            assert_eq!(authority.monthly_micros(), case.unit_rate_micros);
            with_live_report(true, &[case], |view, safe, findings| {
                let finding = finding_for(findings, case.check)?;
                let valid = row(finding, case);
                let priced = project_savings_row(view, safe, &valid)?;
                assert!(priced.contains(case.amount));

                let exact = SavingsRow {
                    savings_threshold: case.monthly_micros,
                    ..valid
                };
                assert_eq!(project_savings_row(view, safe, &exact)?, priced);
                let above = SavingsRow {
                    savings_threshold: case.monthly_micros + 1,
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
                        Err(SavingsProjectionError::NotPriced(Classification::NotEligible))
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
                for (evidence, reason) in [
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
                    let rejected_finding = finding_for(findings, case.check)?;
                    assert!(matches!(
                        DbObservation::new(rejected_finding, evidence),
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
                let counterexample_finding = finding_for(findings, case.check)?;
                let nonmatching_finding = finding(Case { evidence: counterexample, ..case }, 0, 11)?;
                let nonmatching_ref = nonmatching_finding.selected_provenance().evidence_reference();
                assert_ne!(
                    nonmatching_ref,
                    counterexample_finding.finding().selected_provenance().evidence_reference(),
                );
                assert!(matches!(
                    DbObservation::new(counterexample_finding, counterexample),
                    Err(SavingsProjectionError::ObservationReferenceMismatch)
                ));
                assert_eq!(project_savings_row(view, safe, &valid)?, priced);
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn production_price_resolution_fails_closed_and_recovers() -> Result<(), Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let index = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region,
            RDS_PRICE_DOCUMENT,
        )?;
        let wrong_source_document = RDS_PRICE_DOCUMENT
            .windows(b"AmazonRDS".len())
            .position(|window| window == b"AmazonRDS")
            .map(|offset| {
                let mut document = RDS_PRICE_DOCUMENT.to_vec();
                document[offset..offset + b"AmazonRDS".len()].copy_from_slice(b"AmazonEC2");
                document
            })
            .expect("servicecode fixture");
        let wrong_source = ingest_offer_file(
            inventory_fleet_core::Partition::Aws, region, &wrong_source_document,
        )?;
        for case in CASES {
            let spec = one_spec(&region, case.check, PriceDate::parse("2026-01-15")?);
            let wrong_attributes = [
                ("servicecode", "AmazonEC2"),
                ("regionCode", "us-east-1"),
            ];
            let wrong_scope = RateSpecification { dimensions: &wrong_attributes, ..spec };
            let valid = match case.check {
                CheckId::ExcessThroughput => Rates::from_price_index(&index, Some(spec), None),
                CheckId::UnderusedStorage => Rates::from_price_index(&index, None, Some(spec)),
            };
            let authority = valid.authority(case.check).unwrap();
            assert_eq!(authority.unit(), match case.check {
                CheckId::ExcessThroughput => crate::prices::p01::Unit::MonthlyThroughput,
                CheckId::UnderusedStorage => crate::prices::p01::Unit::GBMonth,
            });
            assert_eq!(authority.currency(), crate::prices::p01::Currency::USD);
            assert_eq!(authority.source_sha256(), *index.source_sha256());
            assert_eq!(authority.source_date(), PriceDate::parse("2026-02-01")?);
            assert_ne!(authority.region_sha256(), [0; 32]);
            assert_ne!(authority.sku_sha256(), [0; 32]);
            assert_ne!(authority.dimension_sha256(), [0; 32]);
            assert_ne!(authority.offer_term_sha256(), [0; 32]);
            assert_ne!(authority.rate_identity_sha256(), [0; 32]);
            assert_eq!(authority.rate_date(), PriceDate::parse("2026-01-15")?);
            assert_eq!(authority.effective_start(), PriceDate::parse("2026-01-01")?);
            assert_eq!(authority.effective_end(), None);
            assert_eq!(valid.rate(case.check), Some(case.unit_rate_micros));
            let expired = match case.check {
                CheckId::ExcessThroughput => Rates::from_price_index(
                    &index, Some(one_spec(&region, case.check, PriceDate::parse("2025-12-31")?)), None,
                ),
                CheckId::UnderusedStorage => Rates::from_price_index(
                    &index, None, Some(one_spec(&region, case.check, PriceDate::parse("2025-12-31")?)),
                ),
            };
            assert!(expired.authority(case.check).is_none());
            assert!(expired.rate(case.check).is_none());
            let wrong_sku = RateSpecification { sku: "UNKNOWN-SKU", ..spec };
            let wrong_dimension = RateSpecification { dimension_code: "unknown", ..spec };
            let wrong_region = Region::parse("us-west-2")?;
            let wrong_region_spec = RateSpecification { region: &wrong_region, ..spec };
            for unresolved in [
                match case.check {
                    CheckId::ExcessThroughput => Rates::from_price_index(&wrong_source, Some(spec), None),
                    CheckId::UnderusedStorage => Rates::from_price_index(&wrong_source, None, Some(spec)),
                },
                match case.check {
                    CheckId::ExcessThroughput => Rates::from_price_index(&index, Some(wrong_sku), None),
                    CheckId::UnderusedStorage => Rates::from_price_index(&index, None, Some(wrong_sku)),
                },
                match case.check {
                    CheckId::ExcessThroughput => Rates::from_price_index(&index, Some(wrong_dimension), None),
                    CheckId::UnderusedStorage => Rates::from_price_index(&index, None, Some(wrong_dimension)),
                },
                match case.check {
                    CheckId::ExcessThroughput => Rates::from_price_index(&index, Some(wrong_region_spec), None),
                    CheckId::UnderusedStorage => Rates::from_price_index(&index, None, Some(wrong_region_spec)),
                },
                match case.check {
                    CheckId::ExcessThroughput => Rates::from_price_index(&index, Some(wrong_scope), None),
                    CheckId::UnderusedStorage => Rates::from_price_index(&index, None, Some(wrong_scope)),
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
        with_live_report(true, &[CASES[0]], |view, safe, findings| {
            let missing = SavingsRow { rates: Rates::from_price_index(&index, None, None), ..row(finding_for(findings, CheckId::ExcessThroughput)?, CASES[0]) };
            assert!(matches!(project_savings_row(view, safe, &missing), Err(SavingsProjectionError::NotPriced(Classification::NotAssessed(NotAssessedReason::MissingThroughputRate)))));
            let recovered = SavingsRow { rates: Rates::from_price_index(&index, Some(one_spec(&region, CheckId::ExcessThroughput, PriceDate::parse("2026-01-15")?)), None), ..missing };
            assert!(project_savings_row(view, safe, &recovered)?.contains(CASES[0].amount));
            Ok(())
        })?;
        with_live_report(true, &[CASES[1]], |view, safe, findings| {
            let missing = SavingsRow { rates: Rates::from_price_index(&index, None, None), ..row(finding_for(findings, CheckId::UnderusedStorage)?, CASES[1]) };
            assert!(matches!(project_savings_row(view, safe, &missing), Err(SavingsProjectionError::NotPriced(Classification::NotAssessed(NotAssessedReason::MissingStorageRate)))));
            let recovered = SavingsRow { rates: Rates::from_price_index(&index, None, Some(one_spec(&region, CheckId::UnderusedStorage, PriceDate::parse("2026-01-15")?))), ..missing };
            assert!(project_savings_row(view, safe, &recovered)?.contains(CASES[1].amount));
            Ok(())
        })?;
        Ok(())
    }

    pub fn production_observation_checks_each_committed_signal_then_recovers() -> Result<(), Box<dyn Error>> {
        let resolved_rates = published_rates();
        for case in CASES {
            let missing_signal = match case.check {
                CheckId::ExcessThroughput => DbEvidence {
                    observed_peak_throughput_mbps: None,
                    ..case.evidence
                },
                CheckId::UnderusedStorage => DbEvidence {
                    observed_peak_utilization_percent: None,
                    ..case.evidence
                },
            };
            let missing_reason = match case.check {
                CheckId::ExcessThroughput => NotAssessedReason::MissingThroughputObservation,
                CheckId::UnderusedStorage => NotAssessedReason::MissingObservation,
            };
            let missing_required_quantity = match case.check {
                CheckId::ExcessThroughput => DbEvidence {
                    provisioned_throughput_mbps: None,
                    ..case.evidence
                },
                CheckId::UnderusedStorage => DbEvidence {
                    lookback_hours: None,
                    ..case.evidence
                },
            };
            let missing_reason_for_quantity = match case.check {
                CheckId::ExcessThroughput => NotAssessedReason::MissingProvisionedThroughput,
                CheckId::UnderusedStorage => NotAssessedReason::MissingLookback,
            };
            for (evidence, reason) in [
                (missing_signal, missing_reason),
                (missing_required_quantity, missing_reason_for_quantity),
                (
                    DbEvidence { lookback_hours: None, ..case.evidence },
                    NotAssessedReason::MissingLookback,
                ),
                (
                    DbEvidence { lookback_hours: Some(719), ..case.evidence },
                    NotAssessedReason::InsufficientLookback,
                ),
                (
                    DbEvidence { dependency_scope_proven: false, ..case.evidence },
                    NotAssessedReason::MissingDependencyScope,
                ),
            ] {
                let adverse = Case { evidence, ..case };
                with_live_report(true, &[adverse], |view, safe, findings| {
                    let finding = finding_for(findings, case.check)?;
                    let observation = DbObservation::new(finding, evidence)?;
                    assert!(matches!(
                        project_savings_observation(
                            view, safe, finding, observation, resolved_rates, 100,
                            CleanupGuards::default(),
                        ),
                        Err(SavingsProjectionError::NotPriced(
                            Classification::NotAssessed(actual)
                        )) if actual == reason
                    ));
                    Ok(())
                })?;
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
            with_live_report(true, &[Case { evidence: counterexample, ..case }], |view, safe, findings| {
                let finding = finding_for(findings, case.check)?;
                let observation = DbObservation::new(finding, counterexample)?;
                assert!(matches!(
                    project_savings_observation(
                        view, safe, finding, observation, resolved_rates, 100,
                        CleanupGuards::default(),
                    ),
                    Err(SavingsProjectionError::NotPriced(Classification::NotEligible))
                ));
                Ok(())
            })?;
            with_live_report(true, &[case], |view, safe, findings| {
                let finding = finding_for(findings, case.check)?;
                let observation = DbObservation::new(finding, case.evidence)?;
                let csv = project_savings_observation(
                    view, safe, finding, observation, resolved_rates, 100, CleanupGuards::default(),
                )?;
                assert!(csv.contains(case.amount));
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn stale_finding_and_foreign_identity_are_rejected() -> Result<(), Box<dyn Error>> {
        for case in CASES {
            with_live_report(true, &[case], |view, safe, findings| {
                let valid = row(finding_for(findings, case.check)?, case);
                let stale_result = with_live_report_at(
                    true,
                    &[case],
                    12,
                    1,
                    |_, _, stale_findings| {
                        let stale = row(finding_for(stale_findings, case.check)?, case);
                        Ok(project_savings_row(view, safe, &stale))
                    },
                )?;
                assert!(matches!(
                    stale_result,
                    Err(SavingsProjectionError::NotCurrentFinding)
                ));
                let foreign_observation = DbObservation {
                    resource_digest: [9; 32],
                    ..DbObservation::new(valid.finding, case.evidence)?
                };
                let foreign = SavingsRow::from_observation(
                    valid.finding,
                    foreign_observation,
                    valid.rates,
                    valid.savings_threshold,
                    valid.cleanup_guards,
                );
                assert!(matches!(foreign, Err(SavingsProjectionError::DeployedIdentityMismatch)));
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn redaction_withholds_account_but_retains_amount() -> Result<(), Box<dyn Error>> {
        for case in CASES {
            let withheld = with_live_report(false, &[case], |view, safe, findings| {
                let valid = row(finding_for(findings, case.check)?, case);
                Ok(project_savings_row(view, safe, &valid)?)
            })?;
            assert!(withheld.contains(&format!(",,{}", case.amount)));
            let consented = with_live_report(true, &[case], |view, safe, findings| {
                let valid = row(finding_for(findings, case.check)?, case);
                Ok(project_savings_row(view, safe, &valid)?)
            })?;
            assert!(consented.contains(&format!("123456789012,{}", case.amount)));
        }
        Ok(())
    }

    pub fn duplicate_binding_fails_but_batch_projects_distinct() -> Result<(), Box<dyn Error>> {
        with_live_report(true, &CASES, |view, safe, findings| {
            let rows = CASES
                .iter()
                .map(|case| Ok(row(finding_for(findings, case.check)?, *case)))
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

            let rejected_finding = rows[1].finding;
            assert!(matches!(
                DbObservation::new(
                    rejected_finding,
                    DbEvidence { lookback_hours: None, ..CASES[1].evidence },
                ),
                Err(SavingsProjectionError::ObservationReferenceMismatch)
            ));
            assert_eq!(project_savings_batch(view, safe, &rows)?, batch);
            Ok(())
        })
    }
}
