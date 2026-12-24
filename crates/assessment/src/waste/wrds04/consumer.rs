use crate::evidence::fact::ResourceScope;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::prices::p01::{Currency, PriceDate};
use crate::prices::p02::{IndexedRate, PriceIndex, PriceInstant, SkuOffer};
use crate::report::compose::{ComposeError, ReportPresentation, compose_report};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_CSV_OUTPUT_BYTES, MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER,
    SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::filter::{ReportFilter, ResourceMetadata};
use crate::report::redaction::{RedactionError, RedactionPolicy, ShareSafeReport, share_view};
use crate::report::template::{Template, TemplateError};
use inventory_core::inventory::ResourceKey;
use std::fmt::Write;

use super::{
    CheckId, Classification, NotAssessedReason, RateBinding, SavingsRate, WorkloadEvidence,
    WorkloadKind,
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
    pub const fn check(&self) -> CheckId {
        self.check
    }

    pub const fn finding_id(&self) -> crate::evidence::fact::StableId {
        self.finding_id
    }

    pub const fn evidence_reference(&self) -> crate::evidence::fact::EvidenceReference {
        self.evidence_reference
    }

    pub const fn period(&self) -> u64 {
        self.period
    }

    pub const fn reason(&self) -> NoEconomicClaimReason {
        self.reason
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
    pub const fn check(&self) -> CheckId {
        self.check
    }

    pub const fn finding_id(&self) -> crate::evidence::fact::StableId {
        self.finding_id
    }

    pub const fn evidence_reference(&self) -> crate::evidence::fact::EvidenceReference {
        self.evidence_reference
    }

    pub const fn period(&self) -> u64 {
        self.period
    }

    pub const fn resource_digest(&self) -> &[u8; 32] {
        &self.resource_digest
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
    pub const fn check(&self) -> CheckId {
        self.check
    }

    pub const fn finding_id(&self) -> crate::evidence::fact::StableId {
        self.finding_id
    }

    pub const fn evidence_reference(&self) -> crate::evidence::fact::EvidenceReference {
        self.evidence_reference
    }

    pub const fn period(&self) -> u64 {
        self.period
    }

    pub const fn reason(&self) -> NotAssessedReason {
        self.reason
    }
}

impl RdsReportOutput {
    pub fn presentation(&self) -> &ReportPresentation {
        &self.presentation
    }

    pub fn savings_csv(&self) -> &str {
        &self.savings_csv
    }

    pub fn priced_findings(&self) -> &[PricedRdsFinding] {
        &self.priced_findings
    }

    pub fn unpriced_findings(&self) -> &[UnpricedRdsFinding] {
        &self.unpriced_findings
    }

    pub fn no_economic_claims(&self) -> &[RdsNoEconomicClaim] {
        &self.no_economic_claims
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

fn observation_binding_error(
    check: CheckId,
    finding: FindingView<'_>,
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

fn deployed_scope_matches(finding: FindingView<'_>, deployed: &DeployedRdsEvidence<'_>) -> bool {
    let Some(expected) = deployed.dependency_scope else {
        return false;
    };
    matches!(
        finding.finding().selected_provenance().context().scope(),
        ResourceScope::Known(scope) if scope.as_bytes() == expected
    )
}

fn dimensions_match_deployed(query: RdsRateQuery<'_>, deployed: &[(&str, &str)]) -> bool {
    query.dimensions.len() == deployed.len()
        && query.dimensions.iter().all(|(key, value)| {
            deployed
                .iter()
                .filter(|(deployed_key, _)| deployed_key == key)
                .map(|(_, deployed_value)| deployed_value)
                .eq(std::iter::once(value))
        })
}

fn query_is_bound_to_resource(query: RdsRateQuery<'_>, resource: &ResourceKey) -> bool {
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

fn offer_dimensions_match(offer: &SkuOffer, dimensions: &[(&str, &str)]) -> bool {
    let indexed = offer.dimensions();
    indexed.len() == dimensions.len()
        && dimensions.iter().all(|(key, value)| {
            indexed
                .iter()
                .filter(|(indexed_key, _)| indexed_key == key)
                .map(|(_, indexed_value)| indexed_value.as_str())
                .eq(std::iter::once(*value))
        })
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
            || !rate.begin_range().bytes().all(|byte| byte == b'0')
            || rate.end_range() != "Inf"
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
    let whole = amount / 1_000_000;
    let fraction = amount % 1_000_000;
    if fraction == 0 {
        write!(text, "{whole}").map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    } else {
        write!(text, "{whole}.{fraction:06}")
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        let trimmed = text.trim_end_matches('0').len();
        text.truncate(trimmed);
    }
    Ok(text)
}

fn current_price_instant(finding: FindingView<'_>) -> Option<(PriceDate, PriceInstant)> {
    let seconds = i64::try_from(finding.finding().envelope().observed_at_ms() / 1_000).ok()?;
    let observed = time::OffsetDateTime::from_unix_timestamp(seconds).ok()?;
    let date = PriceDate::new(
        u16::try_from(observed.year()).ok()?,
        u8::from(observed.month()),
        u8::try_from(observed.day()).ok()?,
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
            timestamp[position] = b'0'.checked_add(u8::try_from(value % 10).ok()?)?;
            value /= 10;
        }
    }
    let at = PriceInstant::parse(core::str::from_utf8(&timestamp).ok()?).ok()?;
    Some((date, at))
}

pub fn project_deployed_savings_row(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    deployed: DeployedRdsEvidence<'_>,
    index: &PriceIndex,
    query: RdsRateQuery<'_>,
) -> Result<String, SavingsProjectionError> {
    let policy = super::policy_rule_for(check);
    if deployed.aws_source != Some(policy.aws_source.as_bytes())
        || finding.finding().evidence_source() != policy.aws_source.as_bytes()
    {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingAwsSource),
        ));
    }
    if !deployed_scope_matches(finding, &deployed) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        ));
    }
    let Some(report_local_id) = current_finding_ordinal(view, finding) else {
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
    let (expected_kind, expected_workload, _, expected_unit) = check_kind(check);
    if finding.finding().rule_id() != check.finding_rule_id()
        || finding.resource().kind.as_str() != expected_kind
        || finding.finding().subject_key() != finding.resource().id.as_str().as_bytes()
        || deployed.evidence.workload_kind != expected_workload
        || deployed.evidence.deployed_resource_digest
            != Some(*finding.resource().digest().as_bytes())
    {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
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
    if let Some(reason) = super::decision::observation_window_error(
        check,
        deployed.evidence.lookback_hours,
        deployed.evidence.observation_interval_start_ms,
        deployed.evidence.observation_interval_end_ms,
        deployed.evidence.observed_at_ms,
        deployed.evidence.observation_aggregation,
    ) {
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
    let Some(product_dimensions) = deployed.product_dimensions else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    };
    if !dimensions_match_deployed(query, product_dimensions)
        || !query_is_bound_to_resource(query, finding.resource())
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
    let Some(offer) = index.sku(query.sku, query.dimensions) else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    };
    if offer.product_family() != Some("Database Instance")
        || !offer_dimensions_match(offer, query.dimensions)
    {
        return Err(SavingsProjectionError::InvalidPriceQuery);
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
    if rate_date > observed_date || !super::date_is_current_for_finding(finding, rate_date) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
        ));
    }
    let sku_digest = *blake3::hash(offer.sku().as_bytes()).as_bytes();
    let dimension_digest = digest_dimensions(offer.dimensions())?;
    let binding = RateBinding {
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
    };
    let Some(rate) = SavingsRate::from_rds_binding(binding, excess_units) else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::UnboundWorkloadEvidence),
        ));
    };
    let provenance = finding.finding().selected_provenance();
    let classification = super::decision::classify_with_observation(
        check,
        deployed.evidence,
        rate,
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
        excess_units,
        monthly_savings,
    } = classification
    else {
        return Err(SavingsProjectionError::NotPriced(classification));
    };
    if !rate.is_bound_to(
        check,
        finding,
        Some(excess_units),
        Some(sku_digest),
        Some(dimension_digest),
    ) || monthly_savings <= 0
    {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingRateBinding),
        ));
    }
    let amount = monthly_amount_text(monthly_savings)?;
    let recommendation =
        SavingsRecommendationInput::new(finding, Some(&amount), "USD", BillingPeriod::Monthly)
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    encode_savings_csv(view, safe_report, &[recommendation])
        .map_err(SavingsProjectionError::Projection)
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
    finding: FindingView<'_>,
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

pub fn compose_report_with_rds_savings<'data>(
    view: &AssessmentView<'data>,
    template: &Template,
    filter: ReportFilter<'_>,
    metadata: &[ResourceMetadata<'data>],
    policy: &RedactionPolicy<'_>,
    index: &PriceIndex,
    candidates: &[RdsSavingsCandidate<'_>],
) -> Result<RdsReportOutput, SavingsProjectionError> {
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
            candidate.finding,
            report_local_id,
        ) {
            return Err(SavingsProjectionError::NotCurrentFinding);
        }
    }
    let mut priced_findings = Vec::new();
    priced_findings
        .try_reserve_exact(candidates.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    let mut unpriced_findings = Vec::new();
    unpriced_findings
        .try_reserve_exact(candidates.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    let mut priced_candidates = Vec::new();
    priced_candidates
        .try_reserve_exact(candidates.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    let mut no_economic_claims = Vec::new();
    no_economic_claims
        .try_reserve_exact(candidates.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    let mut seen: Vec<(CheckId, [u8; 32], usize)> = Vec::new();
    seen.try_reserve_exact(candidates.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for (ordinal, candidate) in candidates.iter().enumerate() {
        let identity = (
            candidate.check,
            *candidate.finding.resource().digest().as_bytes(),
        );
        if let Some((_, _, previous)) = seen
            .iter()
            .find(|(check, digest, _)| (*check, *digest) == identity)
        {
            let Some(previous) = candidates.get(*previous) else {
                return Err(SavingsProjectionError::DuplicateBinding);
            };
            if same_row(
                &DeployedSavingsRow {
                    check: candidate.check,
                    finding: candidate.finding,
                    evidence: candidate.evidence,
                    index,
                    query: candidate.query,
                },
                &DeployedSavingsRow {
                    check: previous.check,
                    finding: previous.finding,
                    evidence: previous.evidence,
                    index,
                    query: previous.query,
                },
            ) {
                continue;
            }
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        seen.push((identity.0, identity.1, ordinal));
        match project_deployed_savings_row(
            candidate.check,
            view,
            &safe_report,
            candidate.finding,
            candidate.evidence,
            index,
            candidate.query,
        ) {
            Ok(_) => {
                priced_candidates.push(*candidate);
                priced_findings.push(PricedRdsFinding {
                    check: candidate.check,
                    finding_id: candidate.finding.stable_id(),
                    evidence_reference: candidate
                        .finding
                        .finding()
                        .selected_provenance()
                        .evidence_reference(),
                    period: candidate.finding.finding().period(),
                    resource_digest: *candidate.finding.resource().digest().as_bytes(),
                });
            }
            Err(SavingsProjectionError::NotPriced(Classification::BelowThreshold { .. }))
            | Err(SavingsProjectionError::NotPriced(Classification::Protected)) => {
                no_economic_claims.push(RdsNoEconomicClaim {
                    check: candidate.check,
                    finding_id: candidate.finding.stable_id(),
                    evidence_reference: candidate
                        .finding
                        .finding()
                        .selected_provenance()
                        .evidence_reference(),
                    period: candidate.finding.finding().period(),
                    reason: NoEconomicClaimReason::NoVerifiedOpportunity,
                });
            }
            Err(SavingsProjectionError::NotPriced(Classification::NotAssessed(reason))) => {
                no_economic_claims.push(RdsNoEconomicClaim {
                    check: candidate.check,
                    finding_id: candidate.finding.stable_id(),
                    evidence_reference: candidate
                        .finding
                        .finding()
                        .selected_provenance()
                        .evidence_reference(),
                    period: candidate.finding.finding().period(),
                    reason: if reason == NotAssessedReason::MissingSavingsRate {
                        NoEconomicClaimReason::MissingPriceQuote
                    } else {
                        NoEconomicClaimReason::NoVerifiedOpportunity
                    },
                });
                unpriced_findings.push(UnpricedRdsFinding {
                    check: candidate.check,
                    finding_id: candidate.finding.stable_id(),
                    evidence_reference: candidate
                        .finding
                        .finding()
                        .selected_provenance()
                        .evidence_reference(),
                    period: candidate.finding.finding().period(),
                    reason,
                });
            }
            Err(error) => return Err(error),
        }
    }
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
    let mut rows = Vec::new();
    rows.try_reserve_exact(candidates.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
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
    let mut seen: Vec<(CheckId, [u8; 32], usize)> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for (ordinal, row) in rows.iter().enumerate() {
        let identity = (row.check, *row.finding.resource().digest().as_bytes());
        if let Some((_, _, previous)) = seen
            .iter()
            .find(|(check, digest, _)| (*check, *digest) == identity)
        {
            let previous_row = rows
                .get(*previous)
                .ok_or(SavingsProjectionError::DuplicateBinding)?;
            if same_row(row, previous_row) {
                continue;
            }
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        let document = project_deployed_savings_row(
            row.check,
            view,
            safe_report,
            row.finding,
            row.evidence,
            row.index,
            row.query,
        )?;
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
        seen.push((identity.0, identity.1, ordinal));
    }
    Ok(csv)
}

#[cfg(test)]
pub(crate) mod consumer_tests {
    use std::error::Error;

    use super::{
        DeployedRdsEvidence, DeployedSavingsRow, RdsRateQuery, RdsSavingsCandidate,
        SAVINGS_CSV_HEADER, SavingsProjectionError, compose_report_with_rds_savings,
        project_deployed_savings_batch, project_deployed_savings_row,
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
        CheckId, Classification, NotAssessedReason, ObservationAggregation, WorkloadEvidence,
        WorkloadKind, policy_rule_for,
    };
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    use inventory_fleet_core::Partition;
    use proptest::prelude::*;

    const OBSERVED_MS: u64 = 1_735_689_600_000;
    const OBSERVED_AT_CUTOVER_MS: u64 = 1_735_646_400_000;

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

    fn offer<'a>(
        check: CheckId,
        rate: &str,
        effective_at: &str,
        dimensions_override: Option<(&'a str, &'a str)>,
    ) -> (String, Vec<(&'a str, &'a str)>) {
        let (kind, _, unit, actual_engine) = check_kind(check);
        let actual_deployment = if kind == "AWS::RDS::DBCluster" {
            "Aurora"
        } else {
            "Single-AZ"
        };
        let (engine, deployment) =
            dimensions_override.unwrap_or((actual_engine, actual_deployment));
        let dimensions = vec![
            ("databaseEngine", engine),
            ("deploymentOption", deployment),
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonRDS"),
        ];
        let json = format!(
            r#"{{"formatVersion":"v1.0","publicationDate":"2024-12-31T00:00:00Z","products":{{"SKU":{{"sku":"SKU","productFamily":"Database Instance","attributes":{{"databaseEngine":"{engine}","deploymentOption":"{deployment}","regionCode":"us-east-1","servicecode":"AmazonRDS"}}}}}},"terms":{{"OnDemand":{{"SKU":{{"SKU.TERM":{{"sku":"SKU","offerTermCode":"TERM","effectiveDate":"{effective_at}","termAttributes":{{}},"priceDimensions":{{"SKU.TERM.RATE":{{"rateCode":"SKU.TERM.RATE","description":"monthly RDS usage","unit":"{unit}","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{{"USD":"{rate}"}}}}}}}}}}}}}}}}"#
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
        fixture_with_product(check, evidence_id, observed_ms, effective_at, None, run)
    }

    fn fixture_with_product(
        check: CheckId,
        evidence_id: u8,
        observed_ms: u64,
        effective_at: &str,
        dimensions_override: Option<(&str, &str)>,
        run: impl FnOnce(
            &AssessmentView<'_>,
            &ShareSafeReport<'_>,
            FindingView<'_>,
            &crate::prices::p02::PriceIndex,
            &[(&str, &str)],
        ) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        let (kind, _, _, _) = check_kind(check);
        let account = AccountId::parse("123456789012")?;
        let key = ResourceKey {
            account,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse(if kind == "AWS::RDS::DBCluster" {
                "cluster-test"
            } else {
                "db-test"
            })?,
        };
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            observed_ms,
            1000,
            AmountBasis::Gross { usd_micros: 1 },
        )?;
        let finding = Finding::new(
            check.finding_rule_id(),
            b"1",
            key.id.as_str().as_bytes(),
            policy_rule_for(check).aws_source.as_bytes(),
            EvidenceReference::from_bytes([evidence_id; 32]),
            202412,
            envelope,
        )?;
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
        let (json, dimensions) = offer(check, "0.0100000000", effective_at, dimensions_override);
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
        compose_report_with_rds_savings(
            view,
            &template,
            ReportFilter::default(),
            &[],
            &policy,
            index,
            candidates,
        )
    }

    fn projection(
        check: CheckId,
        view: &AssessmentView<'_>,
        safe: &ShareSafeReport<'_>,
        finding: FindingView<'_>,
        index: &crate::prices::p02::PriceIndex,
        dimensions: &[(&str, &str)],
        protected: bool,
        observed: i128,
        configured: i128,
    ) -> Result<String, SavingsProjectionError> {
        let output = report_projection(
            view,
            index,
            &[RdsSavingsCandidate {
                check,
                finding,
                evidence: deployed(
                    check,
                    finding,
                    evidence(check, finding, protected, observed, configured),
                ),
                query: RdsRateQuery {
                    sku: "SKU",
                    dimension_code: "SKU.TERM.RATE",
                    dimensions,
                },
            }],
        )?;
        assert_eq!(output.presentation().sections().len(), 1);
        assert!(
            output
                .presentation()
                .sections()
                .first()
                .is_some_and(|section| section.findings().len() == 1)
        );
        assert!(output.presentation().safe_json().get("sections").is_some());
        assert!(safe.safe_view().get("sections").is_some());
        Ok(output.savings_csv().to_owned())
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

    fn priced_evidence(check: CheckId, finding: FindingView<'_>, protected: bool) -> WorkloadEvidence {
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

    fn priced_projection(
        check: CheckId,
        view: &AssessmentView<'_>,
        safe: &ShareSafeReport<'_>,
        finding: FindingView<'_>,
        index: &crate::prices::p02::PriceIndex,
        dimensions: &[(&str, &str)],
    ) -> Result<String, SavingsProjectionError> {
        let (observed, configured) = priced_values(check);
        projection(
            check,
            view,
            safe,
            finding,
            index,
            dimensions,
            false,
            observed,
            configured,
        )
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

    pub fn same_day_price_cutover_requires_observation_time_and_interval()
    -> Result<(), Box<dyn Error>> {
        let observed = OBSERVED_AT_CUTOVER_MS;
        fixture_at(
            CheckId::OversizedServerlessMinimum,
            31,
            observed,
            "2024-12-31T18:00:00Z",
            |view, safe, finding, index, dimensions| {
                assert_eq!(
                    projection(
                        CheckId::OversizedServerlessMinimum,
                        view,
                        safe,
                        finding,
                        index,
                        dimensions,
                        false,
                        4,
                        64,
                    )?,
                    SAVINGS_CSV_HEADER
                );
                Ok(())
            },
        )?;
        fixture_at(
            CheckId::OversizedServerlessMinimum,
            32,
            observed,
            "2024-12-31T11:00:00Z",
            |view, safe, finding, index, dimensions| {
                assert_eq!(
                    projection(
                        CheckId::OversizedServerlessMinimum,
                        view,
                        safe,
                        finding,
                        index,
                        dimensions,
                        false,
                        4,
                        64,
                    )?,
                    SAVINGS_CSV_HEADER
                );
                Ok(())
            },
        )?;
        Ok(())
    }

    pub fn mismatched_product_dimensions_cannot_price_deployed_resource()
    -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            let mismatches = match check {
                CheckId::OversizedServerlessMinimum => {
                    [("MySQL", "Aurora"), ("Aurora PostgreSQL", "Single-AZ")]
                }
                CheckId::ProvisionedIopsHeadroom => {
                    [("Aurora PostgreSQL", "Single-AZ"), ("MySQL", "Multi-AZ")]
                }
            };
            for (offset, (wrong_engine, wrong_deployment)) in mismatches.into_iter().enumerate() {
                fixture_with_product(
                    check,
                    40 + u8::try_from(offset).map_err(|_| "fixture index overflow")?
                        + match check {
                            CheckId::OversizedServerlessMinimum => 0,
                            CheckId::ProvisionedIopsHeadroom => 2,
                        },
                    OBSERVED_MS,
                    "2024-01-01",
                    Some((wrong_engine, wrong_deployment)),
                    |view, safe, finding, index, offer_dimensions| {
                        let wrong_query = RdsRateQuery {
                            sku: "SKU",
                            dimension_code: "SKU.TERM.RATE",
                            dimensions: offer_dimensions,
                        };
                        let mut wrong_deployed =
                            deployed(check, finding, evidence(check, finding, false, 4, 64));
                        wrong_deployed.product_dimensions =
                            Some(expected_product_dimensions(check));
                        assert!(matches!(
                            project_deployed_savings_row(
                                check,
                                view,
                                safe,
                                finding,
                                wrong_deployed,
                                index,
                                wrong_query,
                            ),
                            Err(SavingsProjectionError::InvalidPriceQuery)
                        ));
                        assert!(matches!(
                            report_projection(
                                view,
                                index,
                                &[RdsSavingsCandidate {
                                    check,
                                    finding,
                                    evidence: wrong_deployed,
                                    query: wrong_query,
                                }],
                            ),
                            Err(SavingsProjectionError::InvalidPriceQuery)
                        ));
                        let (valid_json, valid_dimensions) =
                            offer(check, "0.0100000000", "2024-01-01", None);
                        let valid_index = ingest_offer_file(
                            Partition::Aws,
                            Region::parse("us-east-1")?,
                            valid_json.as_bytes(),
                        )?;
                        assert_eq!(
                            projection(
                                check,
                                view,
                                safe,
                                finding,
                                &valid_index,
                                &valid_dimensions,
                                false,
                                4,
                                64,
                            )?,
                            SAVINGS_CSV_HEADER
                        );
                        let unavailable = report_projection(
                            view,
                            &valid_index,
                            &[RdsSavingsCandidate {
                                check,
                                finding,
                                evidence: deployed(
                                    check,
                                    finding,
                                    evidence(check, finding, false, 4, 64),
                                ),
                                query: RdsRateQuery {
                                    sku: "SKU",
                                    dimension_code: "SKU.TERM.RATE",
                                    dimensions: &valid_dimensions,
                                },
                            }],
                        )?;
                        assert_eq!(unavailable.savings_csv(), SAVINGS_CSV_HEADER);
                        assert_eq!(unavailable.unpriced_findings().len(), 1);
                        Ok(())
                    },
                )?;
            }
        }
        Ok(())
    }

    pub fn missing_lookback_is_reported_unpriced() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            fixture(check, 25, |view, safe, finding, index, dimensions| {
                let mut missing = evidence(check, finding, false, 4, 64);
                missing.lookback_hours = None;
                let query = RdsRateQuery {
                    sku: "SKU",
                    dimension_code: "SKU.TERM.RATE",
                    dimensions,
                };
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        deployed(check, finding, missing),
                        index,
                        query,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                    ))
                ));
                assert_eq!(
                    projection(check, view, safe, finding, index, dimensions, false, 4, 64)?,
                    SAVINGS_CSV_HEADER
                );
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn wrong_lookback_is_reported_unpriced() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            fixture(check, 24, |view, safe, finding, index, dimensions| {
                let mut wrong_lookback = evidence(check, finding, false, 4, 64);
                wrong_lookback.lookback_hours = Some(1);
                let query = RdsRateQuery {
                    sku: "SKU",
                    dimension_code: "SKU.TERM.RATE",
                    dimensions,
                };
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        deployed(check, finding, wrong_lookback),
                        index,
                        query,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::StaleObservationBinding)
                    ))
                ));
                let wrong_report = report_projection(
                    view,
                    index,
                    &[RdsSavingsCandidate {
                        check,
                        finding,
                        evidence: deployed(check, finding, wrong_lookback),
                        query,
                    }],
                )?;
                assert_eq!(wrong_report.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(wrong_report.unpriced_findings().len(), 1);
                assert_eq!(
                    projection(check, view, safe, finding, index, dimensions, false, 4, 64)?,
                    SAVINGS_CSV_HEADER
                );
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn stale_observation_binding_is_rejected_and_recovery_is_reported()
    -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            fixture(check, 22, |view, safe, finding, index, dimensions| {
                let (observed, configured) = match check {
                    CheckId::OversizedServerlessMinimum => (4, 64),
                    CheckId::ProvisionedIopsHeadroom => (4, 64),
                };
                let stale_success = evidence(check, finding, false, observed, configured);
                assert_eq!(
                    projection(
                        check, view, safe, finding, index, dimensions, false, observed, configured,
                    )?,
                    SAVINGS_CSV_HEADER
                );

                fixture(
                    check,
                    23,
                    |current_view, current_safe, current, current_index, current_dimensions| {
                        let query = RdsRateQuery {
                            sku: "SKU",
                            dimension_code: "SKU.TERM.RATE",
                            dimensions: current_dimensions,
                        };
                        assert!(matches!(
                            project_deployed_savings_row(
                                check,
                                current_view,
                                current_safe,
                                current,
                                deployed(check, current, stale_success),
                                current_index,
                                query,
                            ),
                            Err(SavingsProjectionError::NotPriced(
                                Classification::NotAssessed(
                                    NotAssessedReason::StaleObservationBinding
                                )
                            ))
                        ));
                        assert_eq!(
                            projection(
                                check,
                                current_view,
                                current_safe,
                                current,
                                current_index,
                                current_dimensions,
                                false,
                                4,
                                2,
                            )?,
                            SAVINGS_CSV_HEADER
                        );
                        let recovered = projection(
                            check,
                            current_view,
                            current_safe,
                            current,
                            current_index,
                            current_dimensions,
                            false,
                            observed,
                            configured,
                        )?;
                        assert_eq!(recovered, SAVINGS_CSV_HEADER);
                        Ok(())
                    },
                )?;
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn unavailable_and_protected_are_rejected() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            fixture(check, 18, |view, safe, finding, index, dimensions| {
                let query = RdsRateQuery {
                    sku: "SKU",
                    dimension_code: "SKU.TERM.RATE",
                    dimensions,
                };
                let mut missing_observation = evidence(check, finding, false, 4, 64);
                missing_observation.observation_evidence_reference = None;
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        deployed(check, finding, missing_observation),
                        index,
                        RdsRateQuery {
                            sku: "SKU",
                            dimension_code: "SKU.TERM.RATE",
                            dimensions
                        },
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingObservationBinding)
                    ))
                ));
                let missing_observation_report = report_projection(
                    view,
                    index,
                    &[RdsSavingsCandidate {
                        check,
                        finding,
                        evidence: deployed(check, finding, missing_observation),
                        query,
                    }],
                )?;
                assert_eq!(missing_observation_report.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(missing_observation_report.unpriced_findings().len(), 1);
                assert_eq!(missing_observation_report.no_economic_claims().len(), 1);
                assert_eq!(
                    missing_observation_report.no_economic_claims()[0].reason(),
                    NoEconomicClaimReason::NoVerifiedOpportunity
                );
                let mut missing_time = evidence(check, finding, false, 4, 64);
                missing_time.observed_at_ms = None;
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        deployed(check, finding, missing_time),
                        index,
                        query,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingObservationBinding)
                    ))
                ));
                let mut stale_time = evidence(check, finding, false, 4, 64);
                stale_time.observed_at_ms = Some(OBSERVED_MS + 1);
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        deployed(check, finding, stale_time),
                        index,
                        query,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::StaleObservationBinding)
                    ))
                ));

                let absent_rate = RdsRateQuery {
                    sku: "ABSENT",
                    dimension_code: "absent",
                    dimensions,
                };
                let absent_quote_report = report_projection(
                    view,
                    index,
                    &[RdsSavingsCandidate {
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
                        query: absent_rate,
                    }],
                )?;
                assert!(absent_quote_report.priced_findings().is_empty());
                assert_eq!(absent_quote_report.unpriced_findings().len(), 1);
                assert_eq!(absent_quote_report.no_economic_claims().len(), 1);
                assert_eq!(
                    absent_quote_report.no_economic_claims()[0].reason(),
                    NoEconomicClaimReason::MissingPriceQuote
                );
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        deployed(check, finding, evidence(check, finding, false, 4, 64)),
                        index,
                        absent_rate,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingSavingsRate)
                    ))
                ));

                let mut missing_field = evidence(check, finding, false, 4, 64);
                missing_field.configured_capacity = None;
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        deployed(check, finding, missing_field),
                        index,
                        query,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity)
                    ))
                ));

                let mut missing_lookback = evidence(check, finding, false, 4, 64);
                missing_lookback.lookback_hours = None;
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        deployed(check, finding, missing_lookback),
                        index,
                        query,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                    ))
                ));
                let missing_lookback_report = report_projection(
                    view,
                    index,
                    &[RdsSavingsCandidate {
                        check,
                        finding,
                        evidence: deployed(check, finding, missing_lookback),
                        query,
                    }],
                )?;
                assert_eq!(missing_lookback_report.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(missing_lookback_report.unpriced_findings().len(), 1);
                let mut wrong_lookback = evidence(check, finding, false, 4, 64);
                wrong_lookback.lookback_hours = Some(743);
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        deployed(check, finding, wrong_lookback),
                        index,
                        query,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::StaleObservationBinding)
                    ))
                ));

                let mut missing_source =
                    deployed(check, finding, evidence(check, finding, false, 4, 64));
                missing_source.aws_source = None;
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        missing_source,
                        index,
                        query,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingAwsSource)
                    ))
                ));
                let mut missing_scope =
                    deployed(check, finding, evidence(check, finding, false, 4, 64));
                missing_scope.dependency_scope = None;
                assert!(matches!(
                    project_deployed_savings_row(
                        check,
                        view,
                        safe,
                        finding,
                        missing_scope,
                        index,
                        query,
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
                    ))
                ));
                let missing_scope_report = report_projection(
                    view,
                    index,
                    &[RdsSavingsCandidate {
                        check,
                        finding,
                        evidence: missing_scope,
                        query,
                    }],
                )?;
                assert_eq!(missing_scope_report.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(missing_scope_report.unpriced_findings().len(), 1);

                assert_eq!(
                    projection(check, view, safe, finding, index, dimensions, false, 4, 64)?,
                    SAVINGS_CSV_HEADER
                );
                Ok(())
            })?;
        }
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

    pub fn current_report_rejection_is_atomic_and_recovers() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            let evidence_id = match check {
                CheckId::OversizedServerlessMinimum => 61,
                CheckId::ProvisionedIopsHeadroom => 62,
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
                    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
                    let template = Template::parse(&["findings"])?;
                    let success = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[valid],
                    )?;
                    assert_eq!(success.savings_csv(), SAVINGS_CSV_HEADER);
                    assert_eq!(success.unpriced_findings().len(), 1);
                    fixture(
                        check,
                        evidence_id + 1,
                        |_, _, absent_finding, _, absent_dimensions| {
                            let absent = RdsSavingsCandidate {
                                check,
                                finding: absent_finding,
                                evidence: deployed(
                                    check,
                                    absent_finding,
                                    evidence(check, absent_finding, false, 4, 64),
                                ),
                                query: RdsRateQuery {
                                    sku: "SKU",
                                    dimension_code: "SKU.TERM.RATE",
                                    dimensions: absent_dimensions,
                                },
                            };
                            assert!(matches!(
                                report_projection(view, index, &[absent]),
                                Err(SavingsProjectionError::NotCurrentFinding)
                            ));
                            let recovered = report_projection(view, index, &[valid])?;
                            assert_eq!(recovered.savings_csv(), success.savings_csv());
                            Ok(())
                        },
                    )?;
                    let excluded_template = Template::parse(&["inventory"])?;
                    assert!(matches!(
                        compose_report_with_rds_savings(
                            view,
                            &excluded_template,
                            ReportFilter::default(),
                            &[],
                            &policy,
                            index,
                            &[valid],
                        ),
                        Err(SavingsProjectionError::NotCurrentFinding)
                    ));
                    let recovered = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[valid],
                    )?;
                    assert_eq!(recovered.savings_csv(), success.savings_csv());
                    Ok(())
                },
            )?;
        }
        Ok(())
    }

    pub fn composed_report_boundary_is_atomic_and_selection_bound() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            let evidence_id = match check {
                CheckId::OversizedServerlessMinimum => 55,
                CheckId::ProvisionedIopsHeadroom => 56,
            };
            fixture(
                check,
                evidence_id,
                |view, _safe, finding, index, dimensions| {
                    let (observed, configured) = match check {
                        CheckId::OversizedServerlessMinimum => (4, 64),
                        CheckId::ProvisionedIopsHeadroom => (4, 64),
                    };
                    let candidate = RdsSavingsCandidate {
                        check,
                        finding,
                        evidence: deployed(
                            check,
                            finding,
                            evidence(check, finding, false, observed, configured),
                        ),
                        query: RdsRateQuery {
                            sku: "SKU",
                            dimension_code: "SKU.TERM.RATE",
                            dimensions,
                        },
                    };
                    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
                    let excluded_template = Template::parse(&["inventory"])
                        .map_err(|_| SavingsProjectionError::NotCurrentFinding)?;
                    assert!(matches!(
                        compose_report_with_rds_savings(
                            view,
                            &excluded_template,
                            ReportFilter::default(),
                            &[],
                            &policy,
                            index,
                            &[candidate],
                        ),
                        Err(SavingsProjectionError::NotCurrentFinding)
                    ));

                    let template = Template::parse(&["findings"])
                        .map_err(|_| SavingsProjectionError::NotCurrentFinding)?;
                    let initial_success = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[candidate],
                    )?;
                    assert_eq!(initial_success.savings_csv(), SAVINGS_CSV_HEADER);
                    assert_eq!(initial_success.unpriced_findings().len(), 1);
                    let mut adverse = candidate;
                    let excluded_after_success = compose_report_with_rds_savings(
                        view,
                        &excluded_template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[candidate],
                    );
                    assert!(matches!(
                        excluded_after_success,
                        Err(SavingsProjectionError::NotCurrentFinding)
                    ));
                    let recovered_after_exclusion = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[candidate],
                    )?;
                    assert_eq!(
                        recovered_after_exclusion.savings_csv(),
                        initial_success.savings_csv()
                    );
                    adverse.evidence =
                        deployed(check, finding, evidence(check, finding, false, 4, 8));
                    let adverse_output = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[candidate, adverse],
                    )?;
                    assert_eq!(adverse_output.savings_csv(), SAVINGS_CSV_HEADER);
                    assert!(adverse_output.priced_findings().is_empty());
                    assert_eq!(adverse_output.unpriced_findings().len(), 1);
                    for (reason, mut rejected) in [
                        (NotAssessedReason::MissingAwsSource, candidate),
                        (NotAssessedReason::MissingDependencyScope, candidate),
                        (NotAssessedReason::MissingLookbackHours, candidate),
                        (NotAssessedReason::MissingObservationBinding, candidate),
                    ] {
                        match reason {
                            NotAssessedReason::MissingAwsSource => {
                                rejected.evidence.aws_source = None
                            }
                            NotAssessedReason::MissingDependencyScope => {
                                rejected.evidence.dependency_scope = None
                            }
                            NotAssessedReason::MissingLookbackHours => {
                                rejected.evidence.evidence.lookback_hours = None
                            }
                            NotAssessedReason::MissingObservationBinding => {
                                rejected.evidence.evidence.observed_at_ms = None
                            }
                            _ => unreachable!("only missing-binding failures are enumerated"),
                        }
                        let output = compose_report_with_rds_savings(
                            view,
                            &template,
                            ReportFilter::default(),
                            &[],
                            &policy,
                            index,
                            &[rejected],
                        )?;
                        assert_eq!(output.savings_csv(), SAVINGS_CSV_HEADER);
                        assert!(output.priced_findings().is_empty());
                        assert_eq!(output.unpriced_findings().len(), 1);
                    }
                    let mut stale_reference = candidate;
                    let mut reference = stale_reference
                        .evidence
                        .evidence
                        .observation_evidence_reference
                        .ok_or("fixture observation reference missing")?;
                    let Some(first_byte) = reference.first_mut() else {
                        return Err("fixture observation reference is empty".into());
                    };
                    *first_byte ^= 1;
                    stale_reference
                        .evidence
                        .evidence
                        .observation_evidence_reference = Some(reference);
                    let mut stale_timestamp = candidate;
                    stale_timestamp.evidence.evidence.observed_at_ms = Some(OBSERVED_MS + 1);
                    for rejected in [stale_reference, stale_timestamp] {
                        let stale_output = compose_report_with_rds_savings(
                            view,
                            &template,
                            ReportFilter::default(),
                            &[],
                            &policy,
                            index,
                            &[rejected],
                        )?;
                        assert_eq!(stale_output.savings_csv(), SAVINGS_CSV_HEADER);
                        assert_eq!(stale_output.unpriced_findings().len(), 1);
                        assert_eq!(
                            stale_output.unpriced_findings()[0].reason(),
                            NotAssessedReason::StaleObservationBinding
                        );
                        let recovered = compose_report_with_rds_savings(
                            view,
                            &template,
                            ReportFilter::default(),
                            &[],
                            &policy,
                            index,
                            &[candidate],
                        )?;
                        assert_eq!(recovered.savings_csv(), SAVINGS_CSV_HEADER);
                        assert_eq!(recovered.unpriced_findings().len(), 1);
                    }
                    let mut at_threshold = candidate;
                    at_threshold.evidence =
                        deployed(check, finding, evidence(check, finding, false, 4, 8));
                    let threshold_output = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[at_threshold],
                    )?;
                    assert_eq!(threshold_output.savings_csv(), SAVINGS_CSV_HEADER);
                    assert!(threshold_output.unpriced_findings().is_empty());
                    let protected = RdsSavingsCandidate {
                        evidence: deployed(
                            check,
                            finding,
                            evidence(check, finding, true, observed, configured),
                        ),
                        ..candidate
                    };
                    let protected_output = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[protected],
                    )?;
                    assert_eq!(protected_output.savings_csv(), SAVINGS_CSV_HEADER);
                    assert!(protected_output.unpriced_findings().is_empty());
                    let duplicated = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[candidate, candidate],
                    )?;
                    assert_eq!(duplicated.savings_csv(), SAVINGS_CSV_HEADER);
                    assert_eq!(duplicated.unpriced_findings().len(), 1);
                    let recovered = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[candidate],
                    )?;
                    assert_eq!(recovered.presentation().sections().len(), 1);
                    assert_eq!(recovered.savings_csv(), SAVINGS_CSV_HEADER);
                    assert_eq!(recovered.unpriced_findings().len(), 1);
                    Ok(())
                },
            )?;
        }
        Ok(())
    }

    pub fn threshold_and_duplicate_evidence_are_bounded() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            fixture(check, 21, |view, safe, finding, index, dimensions| {
                assert_eq!(
                    projection(check, view, safe, finding, index, dimensions, false, 4, 8)?,
                    SAVINGS_CSV_HEADER
                );
                assert_eq!(
                    projection(check, view, safe, finding, index, dimensions, false, 4, 7)?,
                    SAVINGS_CSV_HEADER
                );
                assert_eq!(
                    projection(check, view, safe, finding, index, dimensions, false, 4, 9)?,
                    SAVINGS_CSV_HEADER
                );

                let candidate = RdsSavingsCandidate {
                    check,
                    finding,
                    evidence: deployed(check, finding, evidence(check, finding, false, 4, 9)),
                    query: RdsRateQuery {
                        sku: "SKU",
                        dimension_code: "SKU.TERM.RATE",
                        dimensions,
                    },
                };
                let batch = report_projection(view, index, &[candidate, candidate])?;
                assert_eq!(batch.presentation().sections().len(), 1);
                assert_eq!(batch.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(batch.unpriced_findings().len(), 1);
                assert_eq!(
                    batch.unpriced_findings()[0].reason(),
                    NotAssessedReason::MissingObservationBinding
                );

                let conflicting = RdsSavingsCandidate {
                    evidence: deployed(check, finding, evidence(check, finding, false, 4, 10)),
                    ..candidate
                };
                assert!(matches!(
                    report_projection(view, index, &[candidate, conflicting]),
                    Err(SavingsProjectionError::DuplicateBinding)
                ));
                let adverse = RdsSavingsCandidate {
                    evidence: deployed(check, finding, evidence(check, finding, false, 4, 8)),
                    ..candidate
                };
                let adverse_report = report_projection(view, index, &[adverse])?;
                assert_eq!(adverse_report.savings_csv(), SAVINGS_CSV_HEADER);
                assert!(adverse_report.priced_findings().is_empty());
                assert!(adverse_report.unpriced_findings().is_empty());
                let recovered = report_projection(view, index, &[candidate, candidate])?;
                assert_eq!(recovered.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(recovered.unpriced_findings().len(), 1);
                assert_eq!(recovered.unpriced_findings(), batch.unpriced_findings());
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn foreign_findings_are_rejected() -> Result<(), Box<dyn Error>> {
        fixture(
            CheckId::OversizedServerlessMinimum,
            19,
            |view, safe, finding, index, dimensions| {
                let mut wrong_kind =
                    evidence(CheckId::OversizedServerlessMinimum, finding, false, 2, 4);
                wrong_kind.workload_kind = WorkloadKind::ProvisionedInstance;
                let current_candidate = RdsSavingsCandidate {
                    check: CheckId::OversizedServerlessMinimum,
                    finding,
                    evidence: deployed(
                        CheckId::OversizedServerlessMinimum,
                        finding,
                        evidence(CheckId::OversizedServerlessMinimum, finding, false, 4, 64),
                    ),
                    query: RdsRateQuery {
                        sku: "SKU",
                        dimension_code: "SKU.TERM.RATE",
                        dimensions,
                    },
                };
                let success = report_projection(view, index, &[current_candidate])?;
                assert_eq!(success.savings_csv(), SAVINGS_CSV_HEADER);
                assert_eq!(success.unpriced_findings().len(), 1);
                assert!(matches!(
                    project_deployed_savings_row(
                        CheckId::OversizedServerlessMinimum,
                        view,
                        safe,
                        finding,
                        deployed(CheckId::OversizedServerlessMinimum, finding, wrong_kind,),
                        index,
                        RdsRateQuery {
                            sku: "SKU",
                            dimension_code: "SKU.TERM.RATE",
                            dimensions
                        }
                    ),
                    Err(SavingsProjectionError::FindingRuleMismatch)
                ));
                fixture(
                    CheckId::OversizedServerlessMinimum,
                    20,
                    |_, _, stale, stale_index, stale_dimensions| {
                        assert!(matches!(
                            project_deployed_savings_row(
                                CheckId::OversizedServerlessMinimum,
                                view,
                                safe,
                                stale,
                                deployed(
                                    CheckId::OversizedServerlessMinimum,
                                    stale,
                                    evidence(
                                        CheckId::OversizedServerlessMinimum,
                                        stale,
                                        false,
                                        2,
                                        8
                                    ),
                                ),
                                stale_index,
                                RdsRateQuery {
                                    sku: "SKU",
                                    dimension_code: "SKU.TERM.RATE",
                                    dimensions: stale_dimensions
                                },
                            ),
                            Err(SavingsProjectionError::NotCurrentFinding)
                        ));
                        Ok(())
                    },
                )?;
                Ok(())
            },
        )?;
        Ok(())
    }
}
