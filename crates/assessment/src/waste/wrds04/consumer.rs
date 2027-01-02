use crate::evidence::fact::ResourceScope;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::prices::p01::{Currency, PriceDate};
use crate::prices::p02::{IndexedRate, PriceIndex, PriceInstant, SkuOffer};
use crate::report::compose::{ComposeError, ReportPresentation, compose_report};
use crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS;
use crate::report::filter::{ReportFilter, ResourceMetadata};
use crate::report::redaction::{RedactionError, RedactionPolicy, ShareSafeReport, share_view};
use crate::report::template::{Template, TemplateError};
use crate::waste::priced_consumer::{EncodeError, current_finding_ordinal, encode_monthly_usd};
use inventory_core::inventory::ResourceKey;

use super::{
    CheckId, Classification, NotAssessedReason, RateBinding, RateBindingRequirements, SavingsRate,
    WorkloadEvidence, WorkloadKind,
};

#[derive(Debug, thiserror::Error)]
pub enum SavingsProjectionError {
    #[error("finding is not bound to the current assessment")]
    NotCurrentFinding,
    #[error("finding rule or deployed resource kind does not match the selected check")]
    FindingRuleMismatch,
    #[error("classification cannot be projected as savings: {0:?}")]
    NotPriced(Classification),
    #[error("price query does not identify the current regional RDS offer")]
    InvalidPriceQuery,
    #[error("price is not a current, exact USD rate for the check's usage unit")]
    Unpriced,
    #[error("savings amount cannot be represented")]
    AmountNotRepresentable,
    #[error("duplicate savings binding with conflicting evidence")]
    DuplicateBinding,
    #[error("batch exceeds the savings recommendation limit")]
    TooManyRows,
    #[error("batch exceeds the savings CSV output limit")]
    OutputTooLarge,
    #[error("batch allocation failed")]
    Allocation,
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
    #[error("report composition failed: {0}")]
    ReportComposition(#[from] ComposeError),
    #[error("report template failed: {0}")]
    Template(#[from] TemplateError),
    #[error("share-safe report projection failed: {0}")]
    ShareSafe(#[from] RedactionError),
}

pub struct RdsReportOutput {
    presentation: ReportPresentation,
    savings_csv: String,
    priced_findings: Vec<PricedRdsFinding>,
    unpriced_findings: Vec<UnpricedRdsFinding>,
    no_economic_claims: Vec<RdsNoEconomicClaim>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    MissingPriceQuote,
    NoVerifiedOpportunity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsNoEconomicClaim {
    check: CheckId,
    finding_id: crate::evidence::fact::StableId,
    evidence_reference: crate::evidence::fact::EvidenceReference,
    period: u64,
    reason: NoEconomicClaimReason,
}

impl RdsNoEconomicClaim {
    read_fields! {
        const_value check: CheckId;
        const_value finding_id: crate::evidence::fact::StableId;
        const_value evidence_reference: crate::evidence::fact::EvidenceReference;
        const_value period: u64;
        const_value reason: NoEconomicClaimReason;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PricedRdsFinding {
    check: CheckId,
    finding_id: crate::evidence::fact::StableId,
    evidence_reference: crate::evidence::fact::EvidenceReference,
    period: u64,
    resource_digest: [u8; 32],
}

impl PricedRdsFinding {
    read_fields! {
        const_value check: CheckId;
        const_value finding_id: crate::evidence::fact::StableId;
        const_value evidence_reference: crate::evidence::fact::EvidenceReference;
        const_value period: u64;
        const_borrow resource_digest: &[u8; 32];
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnpricedRdsFinding {
    check: CheckId,
    finding_id: crate::evidence::fact::StableId,
    evidence_reference: crate::evidence::fact::EvidenceReference,
    period: u64,
    reason: NotAssessedReason,
}

impl UnpricedRdsFinding {
    read_fields! {
        const_value check: CheckId;
        const_value finding_id: crate::evidence::fact::StableId;
        const_value evidence_reference: crate::evidence::fact::EvidenceReference;
        const_value period: u64;
        const_value reason: NotAssessedReason;
    }
}

impl RdsReportOutput {
    read_fields! {
        borrow presentation: &ReportPresentation;
        borrow savings_csv: &str;
        borrow priced_findings: &[PricedRdsFinding];
        borrow unpriced_findings: &[UnpricedRdsFinding];
        borrow no_economic_claims: &[RdsNoEconomicClaim];
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsRateQuery<'a> {
    pub sku: &'a str,
    pub dimension_code: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeployedRdsEvidence<'a> {
    pub evidence: WorkloadEvidence,
    pub aws_source: Option<&'a [u8]>,
    pub dependency_scope: Option<&'a [u8]>,
    pub product_dimensions: Option<&'a [(&'a str, &'a str)]>,
}

#[derive(Clone, Copy, Debug)]
pub struct DeployedSavingsRow<'a> {
    pub check: CheckId,
    pub finding: FindingView<'a>,
    pub evidence: DeployedRdsEvidence<'a>,
    pub index: &'a PriceIndex,
    pub query: RdsRateQuery<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct RdsSavingsCandidate<'a> {
    pub check: CheckId,
    pub finding: FindingView<'a>,
    pub evidence: DeployedRdsEvidence<'a>,
    pub query: RdsRateQuery<'a>,
}

fn observation_binding_error(
    check: CheckId,
    finding: &FindingView<'_>,
    evidence: &WorkloadEvidence,
) -> Option<NotAssessedReason> {
    let provenance = finding.finding().selected_provenance();
    let binding_error = super::decision::observation_binding_error(
        *provenance.evidence_reference().as_bytes(),
        evidence.observation_evidence_reference,
        provenance.observation().observed_at_ms(),
        finding.finding().envelope().observed_at_ms(),
        evidence.observed_at_ms,
    );
    if binding_error.is_some() {
        return binding_error;
    }
    super::decision::observation_window_error(
        check,
        evidence.lookback_hours,
        evidence.observation_interval_start_ms,
        evidence.observation_interval_end_ms,
        evidence.observed_at_ms,
        evidence.observation_aggregation,
    )
}

fn deployed_scope_matches(finding: &FindingView<'_>, deployed: &DeployedRdsEvidence<'_>) -> bool {
    let Some(expected) = deployed.dependency_scope else {
        return false;
    };
    matches!(
        finding.finding().selected_provenance().context().scope(),
        ResourceScope::Known(scope) if scope.as_bytes() == expected
    )
}

fn dimensions_match_deployed(query: &RdsRateQuery<'_>, deployed: &[(&str, &str)]) -> bool {
    query.dimensions.len() == deployed.len()
        && query.dimensions.iter().all(|(key, value)| {
            deployed
                .iter()
                .filter(|(deployed_key, _)| deployed_key == key)
                .map(|(_, deployed_value)| deployed_value)
                .eq(std::iter::once(value))
        })
}

fn query_is_bound_to_resource(query: &RdsRateQuery<'_>, resource: &ResourceKey) -> bool {
    query
        .dimensions
        .iter()
        .filter(|(key, _)| *key == "regionCode")
        .count()
        == 1
        && query
            .dimensions
            .iter()
            .any(|(key, value)| *key == "regionCode" && *value == resource.region.as_str())
        && query
            .dimensions
            .iter()
            .filter(|(key, _)| *key == "servicecode")
            .count()
            == 1
        && query
            .dimensions
            .iter()
            .any(|(key, value)| *key == "servicecode" && *value == "AmazonRDS")
}

fn check_kind(check: CheckId) -> (&'static str, WorkloadKind, &'static str, &'static str) {
    match check {
        CheckId::OversizedServerlessMinimum => (
            "AWS::RDS::DBCluster",
            WorkloadKind::ServerlessCluster,
            "ACU-Hr",
            "ACU-Hr",
        ),
        CheckId::ProvisionedIopsHeadroom => (
            "AWS::RDS::DBInstance",
            WorkloadKind::ProvisionedInstance,
            "IOPS-Mo",
            "IOPS-Mo",
        ),
    }
}

fn exact_rds_rate<'a>(
    offer: &'a SkuOffer,
    dimension_code: &str,
    at: PriceInstant,
    expected_unit: &str,
) -> Option<&'a IndexedRate> {
    let mut selected = None;
    for (position, rate) in offer.rates().iter().enumerate() {
        if rate.term_type() != "OnDemand"
            || rate.dimension_code() != dimension_code
            || rate.amount().currency() != Currency::USD
            || rate.unit() != expected_unit
            || !rate.is_untiered()
            || !rate.effective_interval().contains_instant(at)
        {
            continue;
        }
        let metadata = offer.rate_metadata(position)?;
        if !metadata.term_attributes().is_empty() || !metadata.applies_to().is_empty() {
            continue;
        }
        if selected.replace(rate).is_some() {
            return None;
        }
    }
    selected
}

fn digest_dimensions(dimensions: &[(String, String)]) -> Result<[u8; 32], SavingsProjectionError> {
    let mut digest = blake3::Hasher::new();
    for (key, value) in dimensions {
        let key_len =
            u64::try_from(key.len()).map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        digest.update(&key_len.to_be_bytes());
        digest.update(key.as_bytes());
        let value_len = u64::try_from(value.len())
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        digest.update(&value_len.to_be_bytes());
        digest.update(value.as_bytes());
    }
    Ok(*digest.finalize().as_bytes())
}

fn exact_monthly_unit_price(check: CheckId, rate: &IndexedRate) -> Option<i128> {
    super::decision::monthly_micros_unit_price(
        rate.amount().scaled_units(),
        check == CheckId::OversizedServerlessMinimum,
    )
}

fn monthly_amount_text(amount: i128) -> Result<String, SavingsProjectionError> {
    if amount <= 0 {
        return Err(SavingsProjectionError::AmountNotRepresentable);
    }
    let mut text = String::new();
    text.try_reserve(64)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    crate::waste::decimal::write_micros(&mut text, amount, crate::waste::decimal::Style::Compact)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    Ok(text)
}

fn current_price_instant(finding: &FindingView<'_>) -> Option<(PriceDate, PriceInstant)> {
    let seconds = i64::try_from(finding.finding().envelope().observed_at_ms() / 1_000).ok()?;
    let observed = time::OffsetDateTime::from_unix_timestamp(seconds).ok()?;
    let date = PriceDate::new(
        u16::try_from(observed.year()).ok()?,
        u8::from(observed.month()),
        observed.day(),
    )
    .ok()?;
    let mut timestamp = [b'0'; 20];
    let fields: [(usize, u32, usize); 6] = [
        (0, u32::from(date.year()), 4),
        (5, u32::from(date.month()), 2),
        (8, u32::from(date.day()), 2),
        (11, u32::from(observed.hour()), 2),
        (14, u32::from(observed.minute()), 2),
        (17, u32::from(observed.second()), 2),
    ];
    timestamp[4] = b'-';
    timestamp[7] = b'-';
    timestamp[10] = b'T';
    timestamp[13] = b':';
    timestamp[16] = b':';
    timestamp[19] = b'Z';
    for (start, mut value, width) in fields {
        for offset in (0..width).rev() {
            let position = start.checked_add(offset)?;
            let slot = timestamp.get_mut(position)?;
            *slot = b'0'.checked_add(u8::try_from(value % 10).ok()?)?;
            value /= 10;
        }
    }
    let at = PriceInstant::parse(core::str::from_utf8(&timestamp).ok()?).ok()?;
    Some((date, at))
}

impl From<EncodeError> for SavingsProjectionError {
    fn from(error: EncodeError) -> Self {
        match error {
            EncodeError::Amount => Self::AmountNotRepresentable,
            EncodeError::TooLarge => Self::OutputTooLarge,
            EncodeError::Projection(projection_error) => Self::Projection(projection_error),
        }
    }
}

pub fn project_deployed_savings_row(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    candidate: RdsSavingsCandidate<'_>,
    index: &PriceIndex,
) -> Result<String, SavingsProjectionError> {
    let RdsSavingsCandidate {
        check,
        finding,
        evidence,
        query,
    } = candidate;
    let amount = priced_amount(
        view,
        safe_report,
        &DeployedSavingsRow {
            check,
            finding,
            evidence,
            index,
            query,
        },
    )?;
    Ok(encode_monthly_usd(
        view,
        safe_report,
        &[(finding, Some(amount))],
    )?)
}

fn verify_deployment(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    row: &DeployedSavingsRow<'_>,
) -> Result<(), SavingsProjectionError> {
    let check = row.check;
    let finding = &row.finding;
    let deployed = &row.evidence;
    let policy = super::policy_rule_for(check);
    if deployed.aws_source != Some(policy.aws_source.as_bytes())
        || finding.finding().evidence_source() != policy.aws_source.as_bytes()
    {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingAwsSource),
        ));
    }
    if !deployed_scope_matches(finding, deployed) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        ));
    }
    let Some(report_local_id) = current_finding_ordinal(view, *finding) else {
        return Err(SavingsProjectionError::NotCurrentFinding);
    };
    if !safe_report.finding_matches(
        report_local_id,
        finding.finding(),
        finding.resource(),
        finding.rank(),
    ) {
        return Err(SavingsProjectionError::NotCurrentFinding);
    }
    let (expected_kind, expected_workload, _, _) = check_kind(check);
    if finding.finding().rule_id() != check.finding_rule_id()
        || finding.resource().kind.as_str() != expected_kind
        || finding.finding().subject_key() != finding.resource().id.as_str().as_bytes()
        || deployed.evidence.workload_kind != expected_workload
        || deployed.evidence.deployed_resource_digest
            != Some(*finding.resource().digest().as_bytes())
    {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    Ok(())
}

fn verified_excess(row: &DeployedSavingsRow<'_>) -> Result<i128, SavingsProjectionError> {
    let check = row.check;
    let finding = &row.finding;
    let deployed = &row.evidence;
    let policy = super::policy_rule_for(check);
    let (Some(observed), Some(configured)) = (
        deployed.evidence.observed_utilization,
        deployed.evidence.configured_capacity,
    ) else {
        let reason = if deployed.evidence.observed_utilization.is_none() {
            NotAssessedReason::MissingUtilization
        } else {
            NotAssessedReason::MissingConfiguredCapacity
        };
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(reason),
        ));
    };
    if deployed.evidence.lookback_hours != Some(policy.lookback_hours) {
        let reason = if deployed.evidence.lookback_hours.is_none() {
            NotAssessedReason::MissingLookbackHours
        } else {
            NotAssessedReason::InvalidQuantity
        };
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(reason),
        ));
    }
    if let Some(reason) = observation_binding_error(check, finding, &deployed.evidence) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(reason),
        ));
    }
    let Some(excess_units) =
        super::decision::checked_excess(check, observed, configured, policy.threshold)
    else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        ));
    };
    if excess_units <= 0 {
        return Err(SavingsProjectionError::NotPriced(
            Classification::BelowThreshold {
                headroom_units: excess_units,
            },
        ));
    }
    Ok(excess_units)
}

fn verified_price_instant(
    row: &DeployedSavingsRow<'_>,
) -> Result<(PriceDate, PriceInstant), SavingsProjectionError> {
    let finding = &row.finding;
    let deployed = &row.evidence;
    let query = &row.query;
    let index = row.index;
    let Some(product_dimensions) = deployed.product_dimensions else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    };
    if !dimensions_match_deployed(query, product_dimensions) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    }
    if !query_is_bound_to_resource(query, finding.resource())
        || index.region() != &finding.resource().region
        || !index
            .partition()
            .accepts_region(finding.resource().region.as_str())
    {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    }
    let Some((observed_date, at)) = current_price_instant(finding) else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    };
    let Ok(publication_at) = PriceInstant::parse(index.publication_timestamp()) else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    };
    if index.region() != &finding.resource().region
        || !index
            .partition()
            .accepts_region(finding.resource().region.as_str())
        || index.source_date() > observed_date
        || publication_at > at
    {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    }
    Ok((observed_date, at))
}

fn resolve_binding(row: &DeployedSavingsRow<'_>) -> Result<RateBinding, SavingsProjectionError> {
    let check = row.check;
    let finding = &row.finding;
    let query = &row.query;
    let index = row.index;
    let (_, _, _, expected_unit) = check_kind(check);
    let (observed_date, at) = verified_price_instant(row)?;
    let Some(offer) = index.sku(query.sku, query.dimensions) else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    };
    if offer.product_family() != Some("Database Instance") {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    }
    let Some(rate) = exact_rds_rate(offer, query.dimension_code, at, expected_unit) else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    };
    if !rate.effective_interval().contains_instant(at) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    }
    let Some(unit_price) = exact_monthly_unit_price(check, rate) else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    };
    let rate_date = rate.effective_interval().starts_on();
    if rate_date > observed_date
        || !crate::waste::priced_consumer::date_is_current_for_finding(*finding, rate_date)
    {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    }
    let sku_digest = *blake3::hash(offer.sku().as_bytes()).as_bytes();
    let dimension_digest = digest_dimensions(offer.dimensions())?;
    Ok(RateBinding {
        check,
        resource_digest: *finding.resource().digest().as_bytes(),
        stable_id: *finding.stable_id().as_bytes(),
        evidence_reference: *finding
            .finding()
            .selected_provenance()
            .evidence_reference()
            .as_bytes(),
        period: finding.finding().period(),
        region_digest: *blake3::hash(finding.resource().region.as_str().as_bytes()).as_bytes(),
        sku_digest,
        dimension_digest,
        effective_date: rate_date,
        source_date: index.source_date(),
        currency: Currency::USD,
        source_region_digest: *blake3::hash(index.region().as_str().as_bytes()).as_bytes(),
        source_partition: index.partition(),
        source_sha256: *index.source_sha256(),
        exact_amount_scaled: 0,
        unit_price,
    })
}

fn priced_amount(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    row: &DeployedSavingsRow<'_>,
) -> Result<String, SavingsProjectionError> {
    let check = row.check;
    let finding = &row.finding;
    let deployed = &row.evidence;
    verify_deployment(view, safe_report, row)?;
    let excess_units = verified_excess(row)?;
    let binding = resolve_binding(row)?;
    let sku_digest = binding.sku_digest;
    let dimension_digest = binding.dimension_digest;
    let Some(present_rate) = SavingsRate::from_rds_binding(binding, excess_units) else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::UnboundWorkloadEvidence),
        ));
    };
    let provenance = finding.finding().selected_provenance();
    let classification = super::decision::classify_with_observation(
        check,
        deployed.evidence,
        present_rate,
        super::decision::ObservationBinding {
            expected_reference: *provenance.evidence_reference().as_bytes(),
            evidence_reference: deployed.evidence.observation_evidence_reference,
            provenance_observed_at_ms: provenance.observation().observed_at_ms(),
            envelope_observed_at_ms: finding.finding().envelope().observed_at_ms(),
            evidence_observed_at_ms: deployed.evidence.observed_at_ms,
            start_ms: deployed.evidence.observation_interval_start_ms,
            end_ms: deployed.evidence.observation_interval_end_ms,
            aggregation: deployed.evidence.observation_aggregation,
        },
    );
    let Classification::Priced {
        excess_units: next_excess_units,
        monthly_savings,
    } = classification
    else {
        return Err(SavingsProjectionError::NotPriced(classification));
    };
    if !present_rate.is_bound_to(
        check,
        *finding,
        RateBindingRequirements {
            required_excess_units: Some(next_excess_units),
            sku_digest: Some(sku_digest),
            dimension_digest: Some(dimension_digest),
        },
    ) || monthly_savings <= 0
    {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingRateBinding),
        ));
    }
    monthly_amount_text(monthly_savings)
}

fn same_row(left: &DeployedSavingsRow<'_>, right: &DeployedSavingsRow<'_>) -> bool {
    left.check == right.check
        && left.finding == right.finding
        && left.evidence == right.evidence
        && left.query == right.query
        && std::ptr::eq(left.index, right.index)
}

fn presentation_contains_finding(
    presentation: &ReportPresentation,
    safe_report: &ShareSafeReport<'_>,
    finding: &FindingView<'_>,
    report_local_id: u32,
) -> bool {
    presentation.sections().iter().any(|section| {
        section.findings().iter().any(|row| {
            let Some(safe) = section.safe_finding(row) else {
                return false;
            };
            let has_local_id = safe
                .get("report_local_id")
                .and_then(serde_json::Value::as_u64)
                == Some(u64::from(report_local_id));
            let has_stable_id = safe
                .get("stable_id")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|bytes| {
                    bytes.len() == finding.stable_id().as_bytes().len()
                        && bytes
                            .iter()
                            .zip(finding.stable_id().as_bytes())
                            .all(|(value, byte)| value.as_u64() == Some(u64::from(*byte)))
                });
            (has_local_id || has_stable_id)
                && safe_report.finding_matches(
                    report_local_id,
                    finding.finding(),
                    finding.resource(),
                    finding.rank(),
                )
        })
    })
}

struct CandidateResults<'a> {
    priced_findings: Vec<PricedRdsFinding>,
    unpriced_findings: Vec<UnpricedRdsFinding>,
    priced_candidates: Vec<RdsSavingsCandidate<'a>>,
    no_economic_claims: Vec<RdsNoEconomicClaim>,
}

impl<'a> CandidateResults<'a> {
    fn record(
        &mut self,
        candidate: &RdsSavingsCandidate<'a>,
        amount: Result<String, SavingsProjectionError>,
    ) -> Result<(), SavingsProjectionError> {
        let finding_id = candidate.finding.stable_id();
        let entry = candidate.finding.finding();
        let evidence_reference = entry.selected_provenance().evidence_reference();
        let period = entry.period();
        match amount {
            Ok(_) => {
                self.priced_candidates.push(*candidate);
                self.priced_findings.push(PricedRdsFinding {
                    check: candidate.check,
                    finding_id,
                    evidence_reference,
                    period,
                    resource_digest: *candidate.finding.resource().digest().as_bytes(),
                });
            }
            Err(SavingsProjectionError::NotPriced(Classification::BelowThreshold { .. }))
            | Err(SavingsProjectionError::NotPriced(Classification::Protected)) => {
                self.no_economic_claims.push(RdsNoEconomicClaim {
                    check: candidate.check,
                    finding_id,
                    evidence_reference,
                    period,
                    reason: NoEconomicClaimReason::NoVerifiedOpportunity,
                });
            }
            Err(SavingsProjectionError::NotPriced(Classification::NotAssessed(reason))) => {
                self.no_economic_claims.push(RdsNoEconomicClaim {
                    check: candidate.check,
                    finding_id,
                    evidence_reference,
                    period,
                    reason: if reason == NotAssessedReason::MissingSavingsRate {
                        NoEconomicClaimReason::MissingPriceQuote
                    } else {
                        NoEconomicClaimReason::NoVerifiedOpportunity
                    },
                });
                self.unpriced_findings.push(UnpricedRdsFinding {
                    check: candidate.check,
                    finding_id,
                    evidence_reference,
                    period,
                    reason,
                });
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }

    fn allocate(count: usize) -> Result<Self, SavingsProjectionError> {
        let priced_findings = crate::try_vec_exact(count, SavingsProjectionError::Allocation)?;
        let unpriced_findings = crate::try_vec_exact(count, SavingsProjectionError::Allocation)?;
        let priced_candidates = crate::try_vec_exact(count, SavingsProjectionError::Allocation)?;
        let no_economic_claims = crate::try_vec_exact(count, SavingsProjectionError::Allocation)?;
        Ok(CandidateResults {
            priced_findings,
            unpriced_findings,
            priced_candidates,
            no_economic_claims,
        })
    }
}

fn same_candidate(left: &RdsSavingsCandidate<'_>, right: &RdsSavingsCandidate<'_>) -> bool {
    left.check == right.check
        && left.finding == right.finding
        && left.evidence == right.evidence
        && left.query == right.query
}

fn price_candidates<'a>(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    index: &PriceIndex,
    candidates: &[RdsSavingsCandidate<'a>],
) -> Result<CandidateResults<'a>, SavingsProjectionError> {
    let mut results = CandidateResults::allocate(candidates.len())?;
    let mut seen = crate::waste::live_consumer::FirstSeen::try_new(
        candidates.len(),
        SavingsProjectionError::Allocation,
    )?;
    for candidate in candidates {
        let identity = (
            candidate.check.as_str(),
            *candidate.finding.resource().digest().as_bytes(),
        );
        let previous = seen.get(&identity);
        if previous.is_some_and(|previous| same_candidate(candidate, previous)) {
            continue;
        }
        if previous.is_some() {
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        seen.prior(identity, candidate);
        let row = DeployedSavingsRow {
            check: candidate.check,
            finding: candidate.finding,
            evidence: candidate.evidence,
            index,
            query: candidate.query,
        };
        results.record(candidate, priced_amount(view, safe_report, &row))?;
    }
    Ok(results)
}

pub struct RdsReportInput<'input, 'filter, 'policy_data, 'candidate_data, 'data> {
    pub view: &'input AssessmentView<'data>,
    pub template: &'input Template,
    pub filter: ReportFilter<'filter>,
    pub metadata: &'input [ResourceMetadata<'data>],
    pub policy: &'input RedactionPolicy<'policy_data>,
    pub index: &'input PriceIndex,
    pub candidates: &'input [RdsSavingsCandidate<'candidate_data>],
}

pub fn compose_report_with_rds_savings(
    input: RdsReportInput<'_, '_, '_, '_, '_>,
) -> Result<RdsReportOutput, SavingsProjectionError> {
    let RdsReportInput {
        view,
        template,
        filter,
        metadata,
        policy,
        index,
        candidates,
    } = input;
    let presentation = compose_report(view, template, filter, metadata, policy)?;
    if candidates.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows);
    }
    let safe_report = share_view(view, policy)?;
    for candidate in candidates {
        let Some(report_local_id) = current_finding_ordinal(view, candidate.finding) else {
            return Err(SavingsProjectionError::NotCurrentFinding);
        };
        if !presentation_contains_finding(
            &presentation,
            &safe_report,
            &candidate.finding,
            report_local_id,
        ) {
            return Err(SavingsProjectionError::NotCurrentFinding);
        }
    }
    let CandidateResults {
        priced_findings,
        unpriced_findings,
        priced_candidates,
        no_economic_claims,
    } = price_candidates(view, &safe_report, index, candidates)?;
    let savings_csv = project_report_savings(view, &safe_report, index, &priced_candidates)?;
    Ok(RdsReportOutput {
        presentation,
        savings_csv,
        priced_findings,
        unpriced_findings,
        no_economic_claims,
    })
}

pub fn project_report_savings(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    index: &PriceIndex,
    candidates: &[RdsSavingsCandidate<'_>],
) -> Result<String, SavingsProjectionError> {
    if candidates.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows);
    }
    let mut rows = crate::try_vec_exact(candidates.len(), SavingsProjectionError::Allocation)?;
    rows.extend(candidates.iter().map(|candidate| DeployedSavingsRow {
        check: candidate.check,
        finding: candidate.finding,
        evidence: candidate.evidence,
        index,
        query: candidate.query,
    }));
    project_deployed_savings_batch(view, safe_report, &rows)
}

pub fn project_deployed_savings_batch(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[DeployedSavingsRow<'_>],
) -> Result<String, SavingsProjectionError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows);
    }
    let mut seen = crate::waste::live_consumer::FirstSeen::try_new(
        rows.len(),
        SavingsProjectionError::AmountNotRepresentable,
    )?;
    let mut priced =
        crate::try_vec_exact(rows.len(), SavingsProjectionError::AmountNotRepresentable)?;
    for row in rows {
        let identity = (
            row.check.as_str(),
            *row.finding.resource().digest().as_bytes(),
        );
        let previous_row = seen.get(&identity);
        if previous_row.is_some_and(|previous_row| same_row(row, previous_row)) {
            continue;
        }
        if previous_row.is_some() {
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        seen.prior(identity, row);
        let amount = priced_amount(view, safe_report, row)?;
        priced.push((row.finding, Some(amount)));
    }
    Ok(encode_monthly_usd(view, safe_report, &priced)?)
}
#[cfg(test)]
pub(crate) mod consumer_tests {
    use std::error::Error;

    use crate::report::csv::savings::SAVINGS_CSV_HEADER;

    use super::{
        DeployedRdsEvidence, RdsRateQuery, RdsSavingsCandidate, SavingsProjectionError,
        compose_report_with_rds_savings,
    };
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    };
    use crate::evidence::view::{
        AssessmentView, FindingView, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
    };
    use crate::prices::p02::ingest_offer_file;
    use crate::report::filter::ReportFilter;
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use crate::report::template::Template;
    use crate::waste::wrds04::consumer::NoEconomicClaimReason;
    use crate::waste::wrds04::{
        CheckId, NotAssessedReason, ObservationAggregation, WorkloadEvidence, WorkloadKind,
        policy_rule_for,
    };
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    use inventory_fleet_core::Partition;
    use proptest::prelude::*;

    const OBSERVED_MS: u64 = 1_735_689_600_000;

    fn check_kind(check: CheckId) -> (&'static str, WorkloadKind, &'static str, &'static str) {
        match check {
            CheckId::OversizedServerlessMinimum => (
                "AWS::RDS::DBCluster",
                WorkloadKind::ServerlessCluster,
                "ACU-Hr",
                "Aurora PostgreSQL",
            ),
            CheckId::ProvisionedIopsHeadroom => (
                "AWS::RDS::DBInstance",
                WorkloadKind::ProvisionedInstance,
                "IOPS-Mo",
                "MySQL",
            ),
        }
    }

    fn offer(
        check: CheckId,
        rate: &str,
        effective_at: &str,
        product_family: &str,
    ) -> (String, Vec<(&'static str, &'static str)>) {
        let (kind, _, unit, engine) = check_kind(check);
        let deployment = if kind == "AWS::RDS::DBCluster" {
            "Aurora"
        } else {
            "Single-AZ"
        };
        let dimensions = vec![
            ("databaseEngine", engine),
            ("deploymentOption", deployment),
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonRDS"),
        ];
        let json = format!(
            r#"{{"formatVersion":"v1.0","publicationDate":"2024-12-31T00:00:00Z","products":{{"SKU":{{"sku":"SKU","productFamily":"{product_family}","attributes":{{"databaseEngine":"{engine}","deploymentOption":"{deployment}","regionCode":"us-east-1","servicecode":"AmazonRDS"}}}}}},"terms":{{"OnDemand":{{"SKU":{{"SKU.TERM":{{"sku":"SKU","offerTermCode":"TERM","effectiveDate":"{effective_at}","termAttributes":{{}},"priceDimensions":{{"SKU.TERM.RATE":{{"rateCode":"SKU.TERM.RATE","description":"monthly RDS usage","unit":"{unit}","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{{"USD":"{rate}"}}}}}}}}}}}}}}}}"#
        );
        (json, dimensions)
    }

    fn expected_product_dimensions(check: CheckId) -> &'static [(&'static str, &'static str)] {
        const SERVERLESS: &[(&str, &str)] = &[
            ("databaseEngine", "Aurora PostgreSQL"),
            ("deploymentOption", "Aurora"),
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonRDS"),
        ];
        const PROVISIONED: &[(&str, &str)] = &[
            ("databaseEngine", "MySQL"),
            ("deploymentOption", "Single-AZ"),
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonRDS"),
        ];
        match check {
            CheckId::OversizedServerlessMinimum => SERVERLESS,
            CheckId::ProvisionedIopsHeadroom => PROVISIONED,
        }
    }

    struct Fixture<'a> {
        check: CheckId,
        evidence_id: u8,
        observed_ms: u64,
        effective_at: &'a str,
        product_family: &'a str,
    }

    fn fixture(
        check: CheckId,
        evidence_id: u8,
        run: impl FnOnce(
            &AssessmentView<'_>,
            &ShareSafeReport<'_>,
            FindingView<'_>,
            &crate::prices::p02::PriceIndex,
            &[(&str, &str)],
        ) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        fixture_at(check, evidence_id, OBSERVED_MS, "2024-01-01", run)
    }

    fn fixture_at(
        check: CheckId,
        evidence_id: u8,
        observed_ms: u64,
        effective_at: &str,
        run: impl FnOnce(
            &AssessmentView<'_>,
            &ShareSafeReport<'_>,
            FindingView<'_>,
            &crate::prices::p02::PriceIndex,
            &[(&str, &str)],
        ) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        fixture_with_product(
            Fixture {
                check,
                evidence_id,
                observed_ms,
                effective_at,
                product_family: "Database Instance",
            },
            run,
        )
    }

    fn fixture_key(kind: &str) -> Result<ResourceKey, Box<dyn Error>> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse(if kind == "AWS::RDS::DBCluster" {
                "cluster-test"
            } else {
                "db-test"
            })?,
        })
    }

    fn fixture_with_product(
        fixture: Fixture<'_>,
        run: impl FnOnce(
            &AssessmentView<'_>,
            &ShareSafeReport<'_>,
            FindingView<'_>,
            &crate::prices::p02::PriceIndex,
            &[(&str, &str)],
        ) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        let Fixture {
            check,
            evidence_id,
            observed_ms,
            effective_at,
            product_family,
        } = fixture;
        let (kind, _, _, _) = check_kind(check);
        let key = fixture_key(kind)?;
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: observed_ms,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        })?;
        let finding = Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: check.finding_rule_id(),
            rule_version: b"1",
            subject_key: key.id.as_str().as_bytes(),
            evidence_source: policy_rule_for(check).aws_source.as_bytes(),
            evidence_reference: EvidenceReference::from_bytes([evidence_id; 32]),
            period: 202412,
            envelope,
        })?;
        let findings = [&finding];
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            policy_rule_for(check).aws_source.as_bytes(),
        )];
        let source_links = [(&key, policy_rule_for(check).aws_source.as_bytes())];
        let mut builder = ViewBuilder::new();
        builder.add_section(SectionInput {
            id: "findings",
            status: SectionStatus::Partial,
            findings: &findings,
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
            observed_at_ms: observed_ms,
        })?;
        let view = builder.finish();
        let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
        let safe = share_view(&view, &policy)?;
        let current = view.findings().next().ok_or("fixture finding missing")?;
        let (json, dimensions) = offer(check, "0.0100000000", effective_at, product_family);
        let index =
            ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, json.as_bytes())?;
        run(&view, &safe, current, &index, &dimensions)
    }

    fn evidence(
        check: CheckId,
        finding: FindingView<'_>,
        protected: bool,
        observed: i128,
        configured: i128,
    ) -> WorkloadEvidence {
        let (_, workload_kind, _, _) = check_kind(check);
        WorkloadEvidence {
            workload_kind,
            observed_utilization: Some(observed),
            lookback_hours: Some(720),
            configured_capacity: Some(configured),
            protected_duty: protected,
            deployed_resource_digest: Some(*finding.resource().digest().as_bytes()),
            observation_evidence_reference: Some(
                *finding
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
                    .as_bytes(),
            ),
            observed_at_ms: Some(
                finding
                    .finding()
                    .selected_provenance()
                    .observation()
                    .observed_at_ms(),
            ),
            observation_interval_start_ms: finding
                .finding()
                .selected_provenance()
                .observation()
                .observed_at_ms()
                .checked_sub(720 * 3_600_000),
            observation_interval_end_ms: Some(
                finding
                    .finding()
                    .selected_provenance()
                    .observation()
                    .observed_at_ms(),
            ),
            observation_aggregation: Some(match check {
                CheckId::OversizedServerlessMinimum => ObservationAggregation::Peak,
                CheckId::ProvisionedIopsHeadroom => ObservationAggregation::Peak,
            }),
        }
    }

    fn deployed(
        check: CheckId,
        _finding: FindingView<'_>,
        evidence: WorkloadEvidence,
    ) -> DeployedRdsEvidence<'static> {
        DeployedRdsEvidence {
            evidence,
            aws_source: Some(policy_rule_for(check).aws_source.as_bytes()),
            dependency_scope: Some(b"aws/123456789012"),
            product_dimensions: Some(expected_product_dimensions(check)),
        }
    }

    fn report_projection(
        view: &AssessmentView<'_>,
        index: &crate::prices::p02::PriceIndex,
        candidates: &[RdsSavingsCandidate<'_>],
    ) -> Result<super::RdsReportOutput, SavingsProjectionError> {
        let template = Template::parse(&["findings"])?;
        let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
        compose_report_with_rds_savings(super::RdsReportInput {
            view,
            template: &template,
            filter: ReportFilter::default(),
            metadata: &[],
            policy: &policy,
            index,
            candidates,
        })
    }

    fn priced_values(check: CheckId) -> (i128, i128) {
        match check {
            CheckId::OversizedServerlessMinimum => (40, 16),
            CheckId::ProvisionedIopsHeadroom => (2_500, 10_000),
        }
    }

    fn below_values(check: CheckId) -> (i128, i128) {
        match check {
            CheckId::OversizedServerlessMinimum => (128, 16),
            CheckId::ProvisionedIopsHeadroom => (8_000, 10_000),
        }
    }

    fn priced_csv(check: CheckId) -> &'static str {
        match check {
            CheckId::OversizedServerlessMinimum => concat!(
                "account,amount,currency,period,coverage\r\n",
                "123456789012,79.2,USD,monthly,known\r\n"
            ),
            CheckId::ProvisionedIopsHeadroom => concat!(
                "account,amount,currency,period,coverage\r\n",
                "123456789012,68.75,USD,monthly,known\r\n"
            ),
        }
    }

    fn priced_evidence(
        check: CheckId,
        finding: FindingView<'_>,
        protected: bool,
    ) -> WorkloadEvidence {
        let (observed, configured) = priced_values(check);
        evidence(check, finding, protected, observed, configured)
    }

    fn below_evidence(check: CheckId, finding: FindingView<'_>) -> WorkloadEvidence {
        let (observed, configured) = below_values(check);
        evidence(check, finding, false, observed, configured)
    }

    fn unbound_priced_evidence(check: CheckId, finding: FindingView<'_>) -> WorkloadEvidence {
        let mut workload = priced_evidence(check, finding, false);
        workload.observation_evidence_reference = None;
        workload
    }

    #[test]
    fn caller_supplied_workload_is_reported_unpriced() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            fixture(check, 17, |view, _safe, finding, index, dimensions| {
                let candidate = |workload: WorkloadEvidence| RdsSavingsCandidate {
                    check,
                    finding,
                    evidence: deployed(check, finding, workload),
                    query: RdsRateQuery {
                        sku: "SKU",
                        dimension_code: "SKU.TERM.RATE",
                        dimensions,
                    },
                };
                let (priced_observed, _) = priced_values(check);
                let output = report_projection(
                    view,
                    index,
                    &[candidate(unbound_priced_evidence(check, finding))],
                )?;
                assert_eq!(output.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(output.unpriced_findings().len(), 1);
                let unpriced = output.unpriced_findings()[0];
                assert_eq!(unpriced.check(), check);
                assert_eq!(unpriced.finding_id(), finding.stable_id());
                assert_eq!(
                    unpriced.evidence_reference(),
                    finding.finding().selected_provenance().evidence_reference()
                );
                assert_eq!(unpriced.period(), finding.finding().period());
                assert_eq!(
                    unpriced.reason(),
                    NotAssessedReason::MissingObservationBinding
                );

                let mut changed_workload = unbound_priced_evidence(check, finding);
                changed_workload.observed_utilization = Some(priced_observed + 1);
                let changed = report_projection(view, index, &[candidate(changed_workload)])?;
                assert_eq!(changed.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(changed.unpriced_findings().len(), 1);
                assert_eq!(changed.savings_csv(), output.savings_csv());
                assert_eq!(changed.unpriced_findings()[0], unpriced);

                let mut stale_workload = priced_evidence(check, finding, false);
                stale_workload.observed_at_ms = Some(OBSERVED_MS + 1);
                let stale = report_projection(view, index, &[candidate(stale_workload)])?;
                assert_eq!(stale.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(stale.unpriced_findings().len(), 1);
                assert_eq!(
                    stale.unpriced_findings()[0].reason(),
                    NotAssessedReason::StaleObservationBinding
                );
                assert_eq!(stale.unpriced_findings()[0].check(), check);
                assert_eq!(
                    stale.unpriced_findings()[0].finding_id(),
                    finding.stable_id()
                );
                assert_eq!(
                    stale.unpriced_findings()[0].period(),
                    finding.finding().period()
                );

                let recovered = report_projection(
                    view,
                    index,
                    &[candidate(priced_evidence(check, finding, false))],
                )?;
                assert_eq!(recovered.savings_csv(), priced_csv(check));
                assert_eq!(recovered.priced_findings().len(), 1);
                assert!(recovered.unpriced_findings().is_empty());

                let protected = report_projection(
                    view,
                    index,
                    &[candidate(priced_evidence(check, finding, true))],
                )?;
                assert_eq!(protected.savings_csv(), SAVINGS_CSV_HEADER);
                assert!(protected.unpriced_findings().is_empty());

                let below_threshold =
                    report_projection(view, index, &[candidate(below_evidence(check, finding))])?;
                assert_eq!(below_threshold.savings_csv(), SAVINGS_CSV_HEADER);
                assert!(below_threshold.unpriced_findings().is_empty());
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn non_database_instance_offer_is_a_row_level_missing_quote() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            let evidence_id = match check {
                CheckId::OversizedServerlessMinimum => 71,
                CheckId::ProvisionedIopsHeadroom => 72,
            };
            fixture_with_product(
                Fixture {
                    check,
                    evidence_id,
                    observed_ms: OBSERVED_MS,
                    effective_at: "2024-01-01",
                    product_family: "Other",
                },
                |view, _safe, finding, index, dimensions| {
                    let candidate = RdsSavingsCandidate {
                        check,
                        finding,
                        evidence: deployed(check, finding, priced_evidence(check, finding, false)),
                        query: RdsRateQuery {
                            sku: "SKU",
                            dimension_code: "SKU.TERM.RATE",
                            dimensions,
                        },
                    };
                    let output = report_projection(view, index, &[candidate])?;
                    assert_eq!(output.savings_csv(), SAVINGS_CSV_HEADER);
                    assert!(output.priced_findings().is_empty());
                    assert_eq!(output.unpriced_findings().len(), 1);
                    assert_eq!(
                        output.unpriced_findings()[0].reason(),
                        NotAssessedReason::MissingSavingsRate
                    );
                    assert_eq!(output.no_economic_claims().len(), 1);
                    assert_eq!(
                        output.no_economic_claims()[0].reason(),
                        NoEconomicClaimReason::MissingPriceQuote
                    );
                    Ok(())
                },
            )?;
        }
        Ok(())
    }

    #[test]
    fn mismatched_query_dimensions_are_a_row_level_missing_quote() -> Result<(), Box<dyn Error>> {
        fixture(
            CheckId::OversizedServerlessMinimum,
            73,
            |view, _safe, finding, index, dimensions| {
                let mismatched: Vec<(&str, &str)> = dimensions
                    .iter()
                    .map(|&(key, value)| {
                        if key == "databaseEngine" {
                            (key, "MySQL")
                        } else {
                            (key, value)
                        }
                    })
                    .collect();
                let candidate = RdsSavingsCandidate {
                    check: CheckId::OversizedServerlessMinimum,
                    finding,
                    evidence: deployed(
                        CheckId::OversizedServerlessMinimum,
                        finding,
                        priced_evidence(CheckId::OversizedServerlessMinimum, finding, false),
                    ),
                    query: RdsRateQuery {
                        sku: "SKU",
                        dimension_code: "SKU.TERM.RATE",
                        dimensions: &mismatched,
                    },
                };
                let output = report_projection(view, index, &[candidate])?;
                assert_eq!(output.savings_csv(), SAVINGS_CSV_HEADER);
                assert!(output.priced_findings().is_empty());
                assert_eq!(output.unpriced_findings().len(), 1);
                assert_eq!(
                    output.unpriced_findings()[0].reason(),
                    NotAssessedReason::MissingSavingsRate
                );
                assert_eq!(output.no_economic_claims().len(), 1);
                assert_eq!(
                    output.no_economic_claims()[0].reason(),
                    NoEconomicClaimReason::MissingPriceQuote
                );
                Ok(())
            },
        )?;
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 48,
            rng_seed: proptest::test_runner::RngSeed::Fixed(40804),
            ..ProptestConfig::default()
        })]

        #[test]
        fn generated_168_hour_caller_claim_never_prices_for_either_policy(
            observed in 0i128..40,
            configured in 1i128..80,
        ) {
            for check in [
                CheckId::OversizedServerlessMinimum,
                CheckId::ProvisionedIopsHeadroom,
            ] {
                let evidence_id = match check {
                    CheckId::OversizedServerlessMinimum => 91,
                    CheckId::ProvisionedIopsHeadroom => 92,
                };
                let mut remained_unpriced = false;
                let fixture_result = fixture(check, evidence_id, |view, _safe, finding, index, dimensions| {
                    let mut workload = evidence(check, finding, false, observed, configured);
                    workload.lookback_hours = Some(168);
                    workload.observation_interval_start_ms = workload
                        .observed_at_ms
                        .and_then(|end| end.checked_sub(168 * 3_600_000));
                    let candidate = RdsSavingsCandidate {
                        check,
                        finding,
                        evidence: deployed(check, finding, workload),
                        query: RdsRateQuery {
                            sku: "SKU",
                            dimension_code: "SKU.TERM.RATE",
                            dimensions,
                        },
                    };
                    remained_unpriced = report_projection(view, index, &[candidate]).is_ok_and(|output| {
                        output.savings_csv() == SAVINGS_CSV_HEADER
                            && output.priced_findings().is_empty()
                            && output.unpriced_findings().len() == 1
                            && output.unpriced_findings()[0].reason()
                                == NotAssessedReason::InvalidQuantity
                    });
                    Ok(())
                });
                prop_assert!(fixture_result.is_ok(), "fixture setup failed: {:?}", fixture_result.err());
                prop_assert!(remained_unpriced);
            }
        }
    }

    pub fn both_rds_checks_project_live_priced_evidence_and_recover() -> Result<(), Box<dyn Error>>
    {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            let evidence_id = match check {
                CheckId::OversizedServerlessMinimum => 101,
                CheckId::ProvisionedIopsHeadroom => 102,
            };
            fixture(
                check,
                evidence_id,
                |view, _safe, finding, index, dimensions| {
                    let valid = RdsSavingsCandidate {
                        check,
                        finding,
                        evidence: deployed(
                            check,
                            finding,
                            match check {
                                CheckId::OversizedServerlessMinimum => {
                                    evidence(check, finding, false, 40, 16)
                                }
                                CheckId::ProvisionedIopsHeadroom => {
                                    evidence(check, finding, false, 2_500, 10_000)
                                }
                            },
                        ),
                        query: RdsRateQuery {
                            sku: "SKU",
                            dimension_code: "SKU.TERM.RATE",
                            dimensions,
                        },
                    };
                    let output = report_projection(view, index, &[valid])?;
                    assert_eq!(output.unpriced_findings().len(), 0);
                    assert_eq!(output.priced_findings().len(), 1);
                    assert_eq!(output.priced_findings()[0].check(), check);
                    assert_eq!(
                        output.priced_findings()[0].finding_id(),
                        finding.stable_id()
                    );
                    assert_eq!(
                        output.priced_findings()[0].evidence_reference(),
                        finding.finding().selected_provenance().evidence_reference()
                    );
                    assert_eq!(
                        output.priced_findings()[0].period(),
                        finding.finding().period()
                    );
                    assert_eq!(
                        output.savings_csv(),
                        match check {
                            CheckId::OversizedServerlessMinimum => concat!(
                                "account,amount,currency,period,coverage\r\n",
                                "123456789012,79.2,USD,monthly,known\r\n"
                            ),
                            CheckId::ProvisionedIopsHeadroom => concat!(
                                "account,amount,currency,period,coverage\r\n",
                                "123456789012,68.75,USD,monthly,known\r\n"
                            ),
                        }
                    );
                    let mut missing_interval = valid;
                    missing_interval.evidence.evidence.lookback_hours = None;
                    let adverse = report_projection(view, index, &[missing_interval])?;
                    assert_eq!(adverse.savings_csv(), SAVINGS_CSV_HEADER);
                    assert!(adverse.priced_findings().is_empty());
                    assert_eq!(adverse.unpriced_findings().len(), 1);
                    assert_eq!(adverse.unpriced_findings()[0].check(), check);
                    assert_eq!(
                        adverse.unpriced_findings()[0].finding_id(),
                        finding.stable_id()
                    );
                    assert_eq!(
                        adverse.unpriced_findings()[0].reason(),
                        NotAssessedReason::MissingLookbackHours
                    );
                    let recovered = report_projection(view, index, &[valid])?;
                    assert_eq!(recovered.savings_csv(), output.savings_csv());
                    assert_eq!(recovered.priced_findings(), output.priced_findings());
                    assert!(recovered.unpriced_findings().is_empty());
                    Ok(())
                },
            )?;
        }
        Ok(())
    }
}
