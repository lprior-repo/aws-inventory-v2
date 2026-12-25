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
    CheckId, Classification, CleanupGuards, DbEvidence, Rates, check_from_finding_rule,
    monthly_rate_micros,
};

#[path = "consumer/binding.rs"]
mod binding;
use binding::evidence_binding_matches;
const RDS_SERVICE_CODE: &str = "AmazonRDS";

fn observation_reference(
    resource: &ResourceKey,
    check: CheckId,
    period: u64,
    evidence: DbEvidence,
) -> EvidenceReference {
    use sha2::{Digest, Sha256};

    let mut hash = Sha256::new();
    hash.update(b"aws-inventory:wrds05:rds-observation:v3");
    hash.update(resource.digest().as_bytes());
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
    hash.update(encode_optional_quantity(evidence.observed_max_used_gib));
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DbObservation {
    evidence: DbEvidence,
    deployed_resource_digest: [u8; 32],
    period: u64,
    check: CheckId,
    reference: EvidenceReference,
}

impl DbObservation {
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
        let reference = finding.finding().selected_provenance().evidence_reference();
        if observation_reference(
            finding.resource(),
            check,
            finding.finding().period(),
            evidence,
        ) != reference
        {
            return Err(SavingsProjectionError::ObservationReferenceMismatch);
        }
        Ok(Self {
            evidence,
            deployed_resource_digest: *finding.resource().digest().as_bytes(),
            period: finding.finding().period(),
            check,
            reference,
        })
    }

    pub fn for_deployed_resource(
        resource: &ResourceKey,
        check: CheckId,
        period: u64,
        evidence: DbEvidence,
    ) -> Self {
        Self {
            evidence,
            deployed_resource_digest: *resource.digest().as_bytes(),
            period,
            check,
            reference: observation_reference(resource, check, period, evidence),
        }
    }

    pub const fn evidence_reference(&self) -> EvidenceReference {
        self.reference
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateAuthority {
    check: CheckId,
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
    fn matches_finding(self, finding: FindingView<'_>, check: CheckId) -> bool {
        if self.check != check || self.sku_sha256 == [0; 32] || self.dimension_sha256 == [0; 32] {
            return false;
        }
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

#[derive(Clone, Copy, Debug)]
pub struct RateSpecification<'a> {
    pub region: &'a inventory_core::inventory::Region,
    pub sku: &'a str,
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
    if !scoped_service || !scoped_region || spec.dimensions.len() != 2 {
        return None;
    }
    let (check, component_suffix) = match expected_unit {
        Unit::MonthlyThroughput => (CheckId::ExcessThroughput, "mb"),
        Unit::GBMonth => (CheckId::UnderusedStorage, "gb"),
        _ => return None,
    };
    if spec.dimension_code.rsplit('.').next() != Some(component_suffix) {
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
        check,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundDbEvidence {
    evidence: DbEvidence,
    deployed_resource_digest: [u8; 32],
    evidence_reference: EvidenceReference,
}

impl BoundDbEvidence {
    fn from_observation(observation: DbObservation) -> Self {
        Self {
            evidence: observation.evidence,
            deployed_resource_digest: observation.deployed_resource_digest,
            evidence_reference: observation.reference,
        }
    }

    #[cfg(test)]
    fn with_measurements(self, evidence: DbEvidence) -> Self {
        Self { evidence, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavingsRow<'view> {
    pub finding: FindingView<'view>,
    evidence: BoundDbEvidence,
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
    let expected_reference = observation_reference(
        finding.resource(),
        check,
        finding.finding().period(),
        evidence.evidence,
    );
    if evidence.evidence_reference != finding_reference || expected_reference != finding_reference {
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
    let unit = match check {
        CheckId::ExcessThroughput => Unit::MonthlyThroughput,
        CheckId::UnderusedStorage => Unit::GBMonth,
    };
    let authorized_rate = row.rates.authority(check).and_then(|authority| {
        if authority.currency() == Currency::USD
            && authority.unit() == unit
            && authority.matches_finding(row.finding, check)
        {
            row.rates.rate(check)
        } else {
            None
        }
    });
    let classification = if row.cleanup_guards.blocks_cleanup() {
        Classification::NotEligible
    } else {
        let rates = match check {
            CheckId::ExcessThroughput => Rates {
                throughput_per_mbps_month: authorized_rate,
                ..Rates::unresolved()
            },
            CheckId::UnderusedStorage => Rates {
                storage_per_gib_month: authorized_rate,
                ..Rates::unresolved()
            },
        };
        super::classify(check, row.evidence.evidence, rates, row.savings_threshold)
    };
    let Classification::Priced { monthly_savings } = classification else {
        return Err(SavingsProjectionError::NotPriced(classification));
    };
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
        BillingPeriod, BoundDbEvidence, SavingsProjectionError, SavingsRecommendationInput,
        SavingsRow, project_savings_batch, project_savings_observation, project_savings_row,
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
    use crate::report::csv::savings::rows as savings_rows;
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    use super::super::{
        CheckId, Classification, CleanupGuards, DbEvidence, DbKind, NotAssessedReason,
        REQUIRED_LOOKBACK_HOURS, Rates,
    };
    use super::{DbObservation, RateAuthority, RateSpecification, sha256};
    use crate::prices::p02::PriceIndex;

    const RDS_KIND: &str = "AWS::RDS::DBInstance";

    fn case_at(index: usize) -> Result<Case, Box<dyn Error>> {
        CASES
            .get(index)
            .copied()
            .ok_or_else(|| "missing RDS case".into())
    }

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
                provisioned_throughput_mbps: Some(1000),
                observed_peak_throughput_mbps: Some(250),
                observed_max_used_gib: None,
                dependency_scope_proven: true,
                lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
            },
            monthly_micros: 1_500_000_000,
            unit_rate_micros: 2_000_000,
            amount: "1500.000000,USD,monthly,",
        },
        Case {
            check: CheckId::UnderusedStorage,
            evidence: DbEvidence {
                db_kind: DbKind::GeneralPurpose,
                allocated_gib: 1000,
                provisioned_throughput_mbps: None,
                observed_peak_throughput_mbps: None,
                observed_max_used_gib: Some(200),
                dependency_scope_proven: true,
                lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
            },
            monthly_micros: 780_000_000,
            unit_rate_micros: 1_000_000,
            amount: "780.000000,USD,monthly,",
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
        let observation =
            DbObservation::for_deployed_resource(resource, case.check, period, case.evidence);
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
        "products":{"RDS-PROVISIONED-THROUGHPUT":{"sku":"RDS-PROVISIONED-THROUGHPUT","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}},
                     "RDS-GP3-STORAGE":{"sku":"RDS-GP3-STORAGE","attributes":{"servicecode":"AmazonRDS","regionCode":"us-east-1"}}},
        "terms":{"OnDemand":{
            "RDS-PROVISIONED-THROUGHPUT":{"RDS-PROVISIONED-THROUGHPUT.OD":{"sku":"RDS-PROVISIONED-THROUGHPUT","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"RDS-PROVISIONED-THROUGHPUT.OD.mb":{"rateCode":"RDS-PROVISIONED-THROUGHPUT.OD.mb","description":"provisioned throughput","unit":"MBps-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"2.0000000000"}}}}},
            "RDS-GP3-STORAGE":{"RDS-GP3-STORAGE.OD":{"sku":"RDS-GP3-STORAGE","offerTermCode":"OD","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"RDS-GP3-STORAGE.OD.gb":{"rateCode":"RDS-GP3-STORAGE.OD.gb","description":"gp3 storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0000000000"}}}}}
        }}
    }"#;

    fn published_index(region: &Region) -> Result<PriceIndex, Box<dyn Error>> {
        Ok(ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region.clone(),
            RDS_PRICE_DOCUMENT,
        )?)
    }

    fn published_rates() -> Result<Rates, Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let index = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region.clone(),
            RDS_PRICE_DOCUMENT,
        )?;
        let rates = Rates::from_price_index(
            &index,
            Some(RateSpecification {
                region: &region,
                sku: "RDS-PROVISIONED-THROUGHPUT",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "RDS-PROVISIONED-THROUGHPUT.OD.mb",
                at: PriceDate::parse("2026-01-15")?,
            }),
            Some(RateSpecification {
                region: &region,
                sku: "RDS-GP3-STORAGE",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "RDS-GP3-STORAGE.OD.gb",
                at: PriceDate::parse("2026-01-15")?,
            }),
        );
        assert_eq!(
            rates
                .authority(CheckId::ExcessThroughput)
                .ok_or("throughput authority missing")?
                .sku_sha256,
            sha256(b"RDS-PROVISIONED-THROUGHPUT")
        );
        assert_eq!(
            rates
                .authority(CheckId::UnderusedStorage)
                .ok_or("storage authority missing")?
                .sku_sha256,
            sha256(b"RDS-GP3-STORAGE")
        );
        Ok(rates)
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
            region.clone(),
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
        let unrelated = RateSpecification {
            sku: "RDS-UNLISTED-THROUGHPUT",
            dimension_code: "RDS-UNLISTED-THROUGHPUT.OD.mb",
            ..spec
        };
        let unrelated_rates =
            Rates::from_price_index(&published_index(&region)?, Some(unrelated), None);
        assert!(
            unrelated_rates
                .authority(CheckId::ExcessThroughput)
                .is_none()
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
            region.clone(),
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
            region.clone(),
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
                sku: "RDS-PROVISIONED-THROUGHPUT",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "RDS-PROVISIONED-THROUGHPUT.OD.mb",
                at,
            },
            CheckId::UnderusedStorage => RateSpecification {
                region,
                sku: "RDS-GP3-STORAGE",
                dimensions: &RDS_DIMENSIONS,
                dimension_code: "RDS-GP3-STORAGE.OD.gb",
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
            DbObservation::from_finding(finding, case.evidence)?,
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
        with_live_report_at(cost_consent, cases, 11, &db_key("us-east-1")?, run)
    }

    fn with_live_report_at<T>(
        cost_consent: bool,
        cases: &[Case],
        period: u64,
        key: &ResourceKey,
        run: impl FnOnce(
            &AssessmentView<'_>,
            &ShareSafeReport<'_>,
            &[FindingView<'_>],
        ) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        let account = AccountId::parse("123456789012")?;
        let source = b"cloudwatch://lookback";
        let findings = cases
            .iter()
            .map(|case| finding(*case, key, period))
            .collect::<Result<Vec<_>, _>>()?;
        let coverage = [ResourceCoverageEvidence::new(
            key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let mut builder = ViewBuilder::new();
        let finding_refs: Vec<&Finding> = findings.iter().collect();
        let source_links = [(key, source.as_slice())];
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
        for byte in 0..32 {
            let differs_at = |digest: [u8; 32]| {
                let mut digest = digest;
                for (index, value) in digest.iter_mut().enumerate() {
                    if index == byte {
                        *value ^= 1;
                    }
                }
                digest
            };
            assert!(
                !evidence_binding_matches(resource, differs_at(resource), reference, reference),
                "resource byte {byte}"
            );
            assert!(
                !evidence_binding_matches(resource, resource, reference, differs_at(reference)),
                "reference byte {byte}"
            );
        }
    }

    #[test]
    fn evidence_of_another_account_or_region_never_prices_a_finding() -> Result<(), Box<dyn Error>>
    {
        for case in CASES {
            with_live_report(true, &[case], |view, safe, findings| {
                let finding = finding_for(findings, case.check)?;
                let foreign_account = ResourceKey {
                    account: AccountId::parse("210987654321")?,
                    ..db_key("us-east-1")?
                };
                for foreign in [foreign_account, db_key("us-west-2")?] {
                    let observation = DbObservation::for_deployed_resource(
                        &foreign,
                        case.check,
                        11,
                        case.evidence,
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
                        Err(SavingsProjectionError::DeployedIdentityMismatch)
                    ));
                }
                project_savings_row(view, safe, &row(finding, case)?)?;
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn a_current_finding_with_insufficient_evidence_is_never_priced() -> Result<(), Box<dyn Error>>
    {
        for case in CASES {
            let unscoped = DbEvidence {
                dependency_scope_proven: false,
                ..case.evidence
            };
            let short = DbEvidence {
                lookback_hours: Some(REQUIRED_LOOKBACK_HOURS - 1),
                ..case.evidence
            };
            let unprovisioned = DbEvidence {
                provisioned_throughput_mbps: None,
                ..case.evidence
            };
            let mut insufficient = vec![
                (unscoped, NotAssessedReason::MissingDependencyScope),
                (short, NotAssessedReason::InsufficientLookback),
            ];
            if case.check == CheckId::ExcessThroughput {
                insufficient.push((
                    unprovisioned,
                    NotAssessedReason::MissingProvisionedThroughput,
                ));
            }
            for (evidence, reason) in insufficient {
                let case = Case { evidence, ..case };
                with_live_report(true, &[case], |view, safe, findings| {
                    let row = row(finding_for(findings, case.check)?, case)?;
                    let Err(SavingsProjectionError::NotPriced(Classification::NotAssessed(found))) =
                        project_savings_row(view, safe, &row)
                    else {
                        return Err("insufficient evidence was priced".into());
                    };
                    assert_eq!(found, reason);
                    Ok(())
                })?;
            }
        }
        Ok(())
    }

    #[test]
    fn a_resource_that_is_not_a_database_instance_is_never_priced() -> Result<(), Box<dyn Error>> {
        let cluster = ResourceKey {
            kind: Kind::parse("AWS::RDS::DBCluster")?,
            ..db_key("us-east-1")?
        };
        for case in CASES {
            with_live_report_at(true, &[case], 11, &cluster, |view, safe, findings| {
                let row = row(finding_for(findings, case.check)?, case)?;
                assert!(matches!(
                    project_savings_row(view, safe, &row),
                    Err(SavingsProjectionError::NotCurrentFinding)
                ));
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn pricing_requires_external_sku_authority() -> Result<(), Box<dyn Error>> {
        let resolved = published_rates()?;
        for case in CASES {
            let authority = resolved
                .authority(case.check)
                .ok_or("resolved published authority missing")?;
            assert_eq!(authority.currency(), Currency::USD);
            assert_eq!(
                authority.unit(),
                match case.check {
                    CheckId::ExcessThroughput => crate::prices::p01::Unit::MonthlyThroughput,
                    CheckId::UnderusedStorage => crate::prices::p01::Unit::GBMonth,
                }
            );
            assert_eq!(resolved.rate(case.check), Some(case.unit_rate_micros));
            with_live_report(true, &[case], |view, safe, findings| {
                let finding = finding_for(findings, case.check)?;
                let observation = DbObservation::from_finding(finding, case.evidence)?;
                let valid = SavingsRow::from_observation(
                    finding,
                    observation,
                    resolved,
                    100,
                    CleanupGuards::default(),
                )?;
                let resource_id = finding.resource().id.as_str();
                let projected = project_savings_row(view, safe, &valid)?;
                assert!(projected.ends_with(match case.check {
                    CheckId::ExcessThroughput => ",1500.000000,USD,monthly,known\r\n",
                    CheckId::UnderusedStorage => ",780.000000,USD,monthly,known\r\n",
                }));
                assert_eq!(project_savings_row(view, safe, &valid)?, projected);
                assert_eq!(finding.finding().rule_id(), case.check.finding_rule_id());
                assert_eq!(finding.finding().subject_key(), resource_id.as_bytes());
                assert_eq!(
                    finding.finding().selected_provenance().evidence_reference(),
                    observation.reference
                );
                let missing = DbEvidence {
                    dependency_scope_proven: false,
                    ..case.evidence
                };
                let missing_row = SavingsRow {
                    evidence: valid.evidence.with_measurements(missing),
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &missing_row),
                    Err(SavingsProjectionError::ObservationReferenceMismatch)
                ));
                let active = match case.check {
                    CheckId::ExcessThroughput => DbEvidence {
                        observed_peak_throughput_mbps: Some(251),
                        ..case.evidence
                    },
                    CheckId::UnderusedStorage => DbEvidence {
                        observed_max_used_gib: Some(201),
                        ..case.evidence
                    },
                };
                let active_row = SavingsRow {
                    evidence: valid.evidence.with_measurements(active),
                    ..valid
                };
                assert!(matches!(
                    project_savings_row(view, safe, &active_row),
                    Err(SavingsProjectionError::ObservationReferenceMismatch)
                ));
                assert_eq!(project_savings_row(view, safe, &valid)?, projected);
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    pub fn fixture_price_resolution_fails_closed_and_recovers() -> Result<(), Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let index = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region.clone(),
            RDS_PRICE_DOCUMENT,
        )?;
        let future_source_document = std::str::from_utf8(RDS_PRICE_DOCUMENT)?
            .replace("2026-02-01T00:00:00Z", "2026-03-01T00:00:00Z");
        let future_source = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region.clone(),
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
            with_live_report(true, &[case], |view, safe, findings| {
                let future = SavingsRow {
                    rates: future_rates,
                    ..row(finding_for(findings, case.check)?, case)?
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
                &[case],
                11,
                &db_key("us-west-2")?,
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
                        ..row(finding_for(findings, case.check)?, case)?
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
        let throughput_case = case_at(0)?;
        with_live_report(true, &[throughput_case], |view, safe, findings| {
            let missing = SavingsRow {
                rates: Rates::from_price_index(&index, None, None),
                ..row(
                    finding_for(findings, CheckId::ExcessThroughput)?,
                    throughput_case,
                )?
            };
            assert!(matches!(
                project_savings_row(view, safe, &missing),
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingThroughputRate)
                ))
            ));
            let finding = finding_for(findings, CheckId::ExcessThroughput)?;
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
            let observation = DbObservation::from_finding(finding, throughput_case.evidence)?;
            let valid = SavingsRow::from_observation(
                finding,
                observation,
                recovered.rates,
                100,
                CleanupGuards::default(),
            )?;
            let recommendation = [SavingsRecommendationInput::new(
                finding,
                None,
                "USD",
                BillingPeriod::Monthly,
            )?];
            let typed_rows = savings_rows(view, safe, &recommendation)?.collect::<Vec<_>>();
            let [typed_row] = typed_rows.as_slice() else {
                return Err("missing throughput typed result".into());
            };
            assert_eq!(
                finding.finding().rule_id(),
                CheckId::ExcessThroughput.finding_rule_id()
            );
            assert_eq!(
                finding.finding().subject_key(),
                finding.resource().id.as_str().as_bytes()
            );
            assert_eq!(
                observation.deployed_resource_digest,
                *finding.resource().digest().as_bytes()
            );
            assert_eq!(typed_row.finding_id(), finding.stable_id());
            assert_eq!(
                typed_row.evidence_reference(),
                finding.finding().selected_provenance().evidence_reference()
            );
            assert_eq!(typed_row.evidence_period(), finding.finding().period());
            assert_eq!(typed_row.amount().map(|amount| amount.as_str()), None);
            assert!(
                project_savings_row(view, safe, &valid)?
                    .ends_with(",1500.000000,USD,monthly,known\r\n")
            );
            Ok(())
        })?;
        let storage_case = case_at(1)?;
        with_live_report(true, &[storage_case], |view, safe, findings| {
            let missing = SavingsRow {
                rates: Rates::from_price_index(&index, None, None),
                ..row(
                    finding_for(findings, CheckId::UnderusedStorage)?,
                    storage_case,
                )?
            };
            assert!(matches!(
                project_savings_row(view, safe, &missing),
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
                ))
            ));
            let finding = finding_for(findings, CheckId::UnderusedStorage)?;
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
            let observation = DbObservation::from_finding(finding, storage_case.evidence)?;
            let valid = SavingsRow::from_observation(
                finding,
                observation,
                recovered.rates,
                100,
                CleanupGuards::default(),
            )?;
            let recommendation = [SavingsRecommendationInput::new(
                finding,
                None,
                "USD",
                BillingPeriod::Monthly,
            )?];
            let typed_rows = savings_rows(view, safe, &recommendation)?.collect::<Vec<_>>();
            let [typed_row] = typed_rows.as_slice() else {
                return Err("missing storage typed result".into());
            };
            assert_eq!(
                finding.finding().rule_id(),
                CheckId::UnderusedStorage.finding_rule_id()
            );
            assert_eq!(
                finding.finding().subject_key(),
                finding.resource().id.as_str().as_bytes()
            );
            assert_eq!(
                observation.deployed_resource_digest,
                *finding.resource().digest().as_bytes()
            );
            assert_eq!(typed_row.finding_id(), finding.stable_id());
            assert_eq!(
                typed_row.evidence_reference(),
                finding.finding().selected_provenance().evidence_reference()
            );
            assert_eq!(typed_row.evidence_period(), finding.finding().period());
            assert_eq!(typed_row.amount().map(|amount| amount.as_str()), None);
            assert!(
                project_savings_row(view, safe, &valid)?
                    .ends_with(",780.000000,USD,monthly,known\r\n")
            );
            Ok(())
        })?;
        Ok(())
    }

    #[test]
    pub fn future_dated_or_foreign_region_rates_are_not_claimed() -> Result<(), Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let index = ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            region.clone(),
            RDS_PRICE_DOCUMENT,
        )?;
        for case in CASES {
            with_live_report(true, &[case], |view, safe, findings| {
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
                    ..row(finding_for(findings, case.check)?, case)?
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
                    &db_key("us-east-1")?,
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

    #[test]
    pub(crate) fn public_observation_missing_evidence_rejects_then_recovers()
    -> Result<(), Box<dyn Error>> {
        for case in CASES {
            let missing_case = Case {
                evidence: DbEvidence {
                    lookback_hours: None,
                    ..case.evidence
                },
                ..case
            };
            with_live_report(true, &[missing_case], |view, safe, findings| {
                let finding = finding_for(findings, case.check)?;
                let observation = DbObservation::from_finding(finding, missing_case.evidence)?;
                let missing_result = project_savings_observation(
                    view,
                    safe,
                    finding,
                    observation,
                    rates()?,
                    100,
                    CleanupGuards::default(),
                );
                assert!(matches!(
                    missing_result,
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingLookback)
                    ))
                ));
                Ok(())
            })?;
            with_live_report(true, &[case], |view, safe, findings| {
                let finding = finding_for(findings, case.check)?;
                let observation = DbObservation::from_finding(finding, case.evidence)?;
                let recovered = project_savings_observation(
                    view,
                    safe,
                    finding,
                    observation,
                    rates()?,
                    100,
                    CleanupGuards::default(),
                )?;
                assert!(recovered.ends_with(match case.check {
                    CheckId::ExcessThroughput => ",1500.000000,USD,monthly,known\r\n",
                    CheckId::UnderusedStorage => ",780.000000,USD,monthly,known\r\n",
                }));
                Ok(())
            })?;
        }
        Ok(())
    }
    #[test]
    fn observation_fixture_rejects_then_recovers() -> Result<(), Box<dyn Error>> {
        let Some(case) = CASES.first().copied() else {
            return Err("missing observation fixture".into());
        };
        with_live_report(true, &[case], |view, safe, findings| {
            let finding = finding_for(findings, case.check)?;
            let valid = DbObservation::from_finding(finding, case.evidence)?;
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

            let recovery_case = Case {
                evidence: recovery,
                ..case
            };
            with_live_report(true, &[recovery_case], |view, safe, findings| {
                let finding = finding_for(findings, recovery_case.check)?;
                let observation = DbObservation::from_finding(finding, recovery)?;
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

    pub fn redaction_withholds_account_but_retains_amount() -> Result<(), Box<dyn Error>> {
        for case in CASES {
            let withheld = with_live_report(false, &[case], |view, safe, findings| {
                let valid = row(finding_for(findings, case.check)?, case)?;
                Ok(project_savings_row(view, safe, &valid)?)
            })?;
            let digits = case.amount.split(',').next().unwrap_or("");
            assert!(withheld.contains("123456789012,,USD,monthly,"));
            assert!(!withheld.contains(digits));
            let consented = with_live_report(true, &[case], |view, safe, findings| {
                let valid = row(finding_for(findings, case.check)?, case)?;
                Ok(project_savings_row(view, safe, &valid)?)
            })?;
            assert!(consented.contains(&format!(",{}", case.amount)));
            assert!(!consented.contains("123456789012"));
        }
        Ok(())
    }

    pub fn duplicate_binding_and_missing_price_reject_batch() -> Result<(), Box<dyn Error>> {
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
            assert!(batch.contains("1500.000000,USD,monthly,known\r\n"));
            assert!(batch.contains("780.000000,USD,monthly,known\r\n"));

            let first = *rows.get(0).ok_or("missing throughput result row")?;
            let second = *rows.get(1).ok_or("missing storage result row")?;
            let missing_price = SavingsRow {
                rates: Rates::unresolved(),
                ..second
            };
            assert!(matches!(
                project_savings_batch(view, safe, &[missing_price, first]),
                Err(SavingsProjectionError::NotPriced(
                    Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
                ))
            ));
            assert_eq!(project_savings_batch(view, safe, &rows)?, batch);
            Ok(())
        })
    }
}
