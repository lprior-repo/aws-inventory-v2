//! Current-only savings projection for RDS utilization findings. Pricing is
//! resolved from a validated regional price index and every published quote is
//! bound to the exact finding, deployed resource, and metric observation in the
//! live report.
use crate::evidence::fact::ResourceScope;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::prices::p01::{Currency, PriceDate};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::rate::{RateQuery, resolve_rate};
use crate::report::compose::{ComposeError, ReportPresentation, compose_report};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_AMOUNT_BYTES, MAX_SAVINGS_CSV_OUTPUT_BYTES,
    MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::filter::{ReportFilter, ResourceMetadata};
use crate::report::redaction::{RedactionError, RedactionPolicy, ShareSafeReport, share_view};
use crate::report::template::Template;

use super::{
    CheckId, Classification, NotAssessedReason, RateBinding, SavingsRate, WorkloadEvidence,
    WorkloadKind,
};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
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
    #[error("share-safe report projection failed: {0}")]
    ShareSafe(#[from] RedactionError),
}

/// A composed, share-safe assessment report and its atomically projected RDS savings.
pub struct RdsReportOutput {
    presentation: ReportPresentation,
    savings_csv: String,
}

impl RdsReportOutput {
    pub fn presentation(&self) -> &ReportPresentation {
        &self.presentation
    }

    pub fn savings_csv(&self) -> &str {
        &self.savings_csv
    }
}

/// Exact indexed product identity used to resolve a rate; required dimensions
/// include the region and AmazonRDS service code and must match the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsRateQuery<'a> {
    pub sku: &'a str,
    pub dimension_code: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
}

/// Deployed RDS configuration and CloudWatch evidence admitted at the public
/// consumer boundary. The product dimensions are captured from the deployed
/// resource; a price query must match them exactly. Missing evidence is unknown.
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

/// One deployed finding and its observed pricing dimensions for the report boundary.
#[derive(Clone, Copy, Debug)]
pub struct RdsSavingsCandidate<'a> {
    pub check: CheckId,
    pub finding: FindingView<'a>,
    pub evidence: DeployedRdsEvidence<'a>,
    pub query: RdsRateQuery<'a>,
}

const USD_SCALE_TO_MICROS: i128 = 10_000;
const HOURS_PER_MONTH: i128 = 744;
const MAX_AMOUNT_TEXT_BYTES: usize = MAX_SAVINGS_AMOUNT_BYTES;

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
        .filter(|size| *size <= MAX_AMOUNT_TEXT_BYTES)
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

fn observed_price_instant(
    finding: FindingView<'_>,
) -> Result<PriceInstant, SavingsProjectionError> {
    let seconds = i64::try_from(finding.finding().envelope().observed_at_ms() / 1_000)
        .map_err(|_| SavingsProjectionError::Unpriced)?;
    let observed = time::OffsetDateTime::from_unix_timestamp(seconds)
        .map_err(|_| SavingsProjectionError::Unpriced)?;
    let date = PriceDate::new(
        u16::try_from(observed.year()).map_err(|_| SavingsProjectionError::Unpriced)?,
        u8::from(observed.month()),
        u8::try_from(observed.day()).map_err(|_| SavingsProjectionError::Unpriced)?,
    )
    .map_err(|_| SavingsProjectionError::Unpriced)?;
    let timestamp = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        date.year(),
        date.month(),
        date.day(),
        observed.hour(),
        observed.minute(),
        observed.second(),
    );
    PriceInstant::parse(&timestamp).map_err(|_| SavingsProjectionError::Unpriced)
}

fn check_kind(check: CheckId) -> (&'static str, WorkloadKind, &'static str) {
    let rule = super::policy_rule_for(check);
    let workload = match check {
        CheckId::OversizedServerlessMinimum => WorkloadKind::ServerlessCluster,
        CheckId::ProvisionedIopsHeadroom => WorkloadKind::ProvisionedInstance,
    };
    (rule.eligible_kind, workload, rule.units)
}

fn dimensions_match_deployed(query: RdsRateQuery<'_>, deployed: &[(&str, &str)]) -> bool {
    query.dimensions.len() == deployed.len()
        && query.dimensions.iter().all(|(name, value)| {
            deployed
                .iter()
                .filter(|(candidate, _)| candidate == name)
                .count()
                == 1
                && deployed
                    .iter()
                    .any(|(candidate, actual)| candidate == name && actual == value)
        })
        && deployed.iter().all(|(name, _)| {
            query
                .dimensions
                .iter()
                .filter(|(candidate, _)| candidate == name)
                .count()
                == 1
        })
}

fn query_is_bound_to_resource(
    query: RdsRateQuery<'_>,
    resource: &inventory_core::inventory::ResourceKey,
) -> bool {
    let mut service_count = 0usize;
    let mut region_count = 0usize;
    for &(name, value) in query.dimensions {
        match name {
            "servicecode" if value == "AmazonRDS" => service_count += 1,
            "regionCode" if value == resource.region.as_str() => region_count += 1,
            "servicecode" | "regionCode" => return false,
            _ => {}
        }
    }
    service_count == 1
        && region_count == 1
        && !query.sku.is_empty()
        && !query.dimension_code.is_empty()
}

fn resolve_unit_price(
    index: &PriceIndex,
    finding: FindingView<'_>,
    check: CheckId,
    query: RdsRateQuery<'_>,
) -> Result<(i128, RateBinding), SavingsProjectionError> {
    let (_, _, expected_unit) = check_kind(check);
    if !query_is_bound_to_resource(query, finding.resource())
        || index.region() != &finding.resource().region
        || !index
            .partition()
            .accepts_region(finding.resource().region.as_str())
    {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    }

    let at = observed_price_instant(finding)?;
    let resolved = resolve_rate(
        index,
        RateQuery {
            region: &finding.resource().region,
            sku: query.sku,
            dimensions: query.dimensions,
            term_type: "OnDemand",
            dimension_code: query.dimension_code,
            currency: Currency::USD,
            at,
            tier: 0,
        },
    )
    .map_err(|_| SavingsProjectionError::Unpriced)?;
    let rate = resolved.rate();
    let metadata = resolved.metadata();
    if rate.unit() != expected_unit
        || rate.amount().currency() != Currency::USD
        || rate.begin_range() != "0"
        || rate.end_range() != "Inf"
        || !metadata.applies_to().is_empty()
        || rate.effective_interval().starts_on() > at.date()
        || rate.effective_interval().starts_on() > index.source_date()
        || index.source_date() > at.date()
        || index.source_sha256() == &[0; 32]
    {
        return Err(SavingsProjectionError::Unpriced);
    }
    let monthly_scaled = match check {
        CheckId::OversizedServerlessMinimum => rate
            .amount()
            .scaled_units()
            .checked_mul(HOURS_PER_MONTH)
            .ok_or(SavingsProjectionError::Unpriced)?,
        CheckId::ProvisionedIopsHeadroom => rate.amount().scaled_units(),
    };
    if monthly_scaled <= 0 || monthly_scaled % USD_SCALE_TO_MICROS != 0 {
        return Err(SavingsProjectionError::Unpriced);
    }
    let unit_price = monthly_scaled / USD_SCALE_TO_MICROS;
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
        sku_digest: *blake3::hash(query.sku.as_bytes()).as_bytes(),
        dimension_digest: *blake3::hash(query.dimension_code.as_bytes()).as_bytes(),
        effective_date: rate.effective_interval().starts_on(),
        source_date: index.source_date(),
        currency: rate.amount().currency(),
        source_region_digest: *blake3::hash(index.region().as_str().as_bytes()).as_bytes(),
        source_partition: index.partition(),
        source_sha256: *index.source_sha256(),
        exact_amount_scaled: 0,
        unit_price,
    };
    Ok((unit_price, binding))
}

fn classification_rate(quote: &Result<(i128, RateBinding), SavingsProjectionError>) -> SavingsRate {
    match quote {
        Ok((unit_price, _)) => SavingsRate::unbound(Some(*unit_price)),
        Err(_) => SavingsRate::unbound(None),
    }
}

/// Admit metrics only when their observation is the exact provenance selected
/// by the current finding. The subsequent price binding to that finding thus
/// covers these metrics as well, without putting report concerns in classify.
fn observation_binding_error(
    finding: FindingView<'_>,
    evidence: &WorkloadEvidence,
) -> Option<NotAssessedReason> {
    let provenance = finding.finding().selected_provenance();
    let (Some(evidence_reference), Some(observed_at_ms)) = (
        evidence.observation_evidence_reference,
        evidence.observed_at_ms,
    ) else {
        return Some(NotAssessedReason::MissingObservationBinding);
    };
    (evidence_reference != *provenance.evidence_reference().as_bytes()
        || observed_at_ms != provenance.observation().observed_at_ms()
        || observed_at_ms != finding.finding().envelope().observed_at_ms())
    .then_some(NotAssessedReason::StaleObservationBinding)
}

/// Resolve current report and price evidence, run the production classifier,
/// and publish one savings CSV row only if both evidence bindings are exact.
fn project_savings_row(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: WorkloadEvidence,
    deployed_dimensions: &[(&str, &str)],
    index: &PriceIndex,
    query: RdsRateQuery<'_>,
) -> Result<String, SavingsProjectionError> {
    let Some(report_local_id) = current_finding_ordinal(view, finding) else {
        return Err(SavingsProjectionError::NotCurrentFinding);
    };
    let (expected_kind, expected_workload, _) = check_kind(check);
    if finding.finding().rule_id() != check.finding_rule_id()
        || finding.resource().kind.as_str() != expected_kind
        || finding.finding().subject_key() != finding.resource().id.as_str().as_bytes()
        || evidence.workload_kind != expected_workload
        || evidence.deployed_resource_digest != Some(*finding.resource().digest().as_bytes())
    {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    if let Some(reason) = observation_binding_error(finding, &evidence) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(reason),
        ));
    }
    if !dimensions_match_deployed(query, deployed_dimensions) {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    }
    let policy = super::policy_rule_for(check);
    if finding.finding().evidence_source() != policy.aws_source.as_bytes() {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingAwsSource),
        ));
    }
    if !matches!(
        finding.finding().selected_context().scope(),
        ResourceScope::Known(_)
    ) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        ));
    }
    if evidence.lookback_hours != Some(policy.lookback_hours) {
        let reason = if evidence.lookback_hours.is_none() {
            NotAssessedReason::MissingLookbackHours
        } else {
            NotAssessedReason::InvalidQuantity
        };
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(reason),
        ));
    }
    let quote = resolve_unit_price(index, finding, check, query);
    let classification = super::classify(
        check,
        evidence,
        classification_rate(&quote),
        policy.threshold,
    );
    let Classification::Priced {
        excess_units,
        monthly_savings,
    } = classification
    else {
        return Err(SavingsProjectionError::NotPriced(classification));
    };
    let rate = match quote {
        Ok((_, binding)) => SavingsRate::from_rds_binding(binding, excess_units),
        Err(_) => None,
    };
    let Some(rate) = rate else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingRateBinding),
        ));
    };
    if !rate.is_bound_to(
        check,
        finding,
        Some(excess_units),
        Some(*blake3::hash(query.sku.as_bytes()).as_bytes()),
        Some(*blake3::hash(query.dimension_code.as_bytes()).as_bytes()),
    ) || rate
        .binding
        .is_some_and(|binding| binding.exact_amount_scaled != monthly_savings)
    {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingRateBinding),
        ));
    }
    if !safe_report.finding_matches(
        report_local_id,
        finding.finding(),
        finding.resource(),
        finding.rank(),
    ) {
        return Err(SavingsProjectionError::NotCurrentFinding);
    }
    let text = amount_text(monthly_savings)?;
    let recommendation = SavingsRecommendationInput::new(
        finding,
        Some(text.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )
    .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    encode_savings_csv(view, safe_report, &[recommendation])
        .map_err(SavingsProjectionError::Projection)
}

/// Adapt deployed RDS source and scope evidence, then use the same production
/// classifier and savings encoder as every other caller.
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
    let ResourceScope::Known(scope) = finding.finding().selected_context().scope() else {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        ));
    };
    if deployed.dependency_scope != Some(scope.as_bytes()) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        ));
    }
    let Some(product_dimensions) = deployed.product_dimensions else {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    };
    project_savings_row(
        check,
        view,
        safe_report,
        finding,
        deployed.evidence,
        product_dimensions,
        index,
        query,
    )
}

fn same_row(left: &DeployedSavingsRow<'_>, right: &DeployedSavingsRow<'_>) -> bool {
    left.check == right.check
        && left.finding == right.finding
        && left.evidence == right.evidence
        && left.query == right.query
        && std::ptr::eq(left.index, right.index)
}

/// Atomically project deployed rows. Exact duplicate evidence is emitted once;
/// conflicting duplicates or any adverse row reject the whole batch.
/// Compose an actual report and atomically project its RDS savings from deployed
/// findings and the validated regional price index. Any rejected candidate
/// aborts the combined output, so callers cannot publish a partial report.
fn presentation_contains_finding(
    presentation: &ReportPresentation,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    report_local_id: u32,
) -> bool {
    presentation.sections().iter().any(|section| {
        section.findings().iter().any(|row| {
            section
                .safe_finding(row)
                .and_then(|safe| safe.get("report_local_id"))
                .and_then(serde_json::Value::as_u64)
                == Some(u64::from(report_local_id))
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
    let savings_csv = project_report_savings(view, &safe_report, index, candidates)?;
    Ok(RdsReportOutput {
        presentation,
        savings_csv,
    })
}

/// Build the RDS savings portion of a report from deployed findings and the
/// validated regional price index. Any rejected candidate aborts publication.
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
        SavingsProjectionError, compose_report_with_rds_savings, project_deployed_savings_batch,
        project_deployed_savings_row, project_savings_row,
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
    use crate::waste::wrds04::{
        CheckId, Classification, NotAssessedReason, WorkloadEvidence, WorkloadKind, policy_rule_for,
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
            b"rds",
        )];
        let source_links = [(&key, b"rds".as_slice())];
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
            lookback_hours: Some(744),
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
        _safe: &ShareSafeReport<'_>,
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
        assert!(
            output
                .presentation()
                .sections()
                .first()
                .is_some_and(|section| section.findings().len() == 1)
        );
        assert!(output.presentation().safe_json().get("sections").is_some());
        let _ = safe;
        Ok(output.savings_csv().to_owned())
    }

    pub fn live_pricing_and_recovery() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            fixture(check, 17, |view, safe, finding, index, dimensions| {
                let (priced, protected, observed, configured) = match check {
                    CheckId::OversizedServerlessMinimum => ("416.640000", true, 4, 64),
                    CheckId::ProvisionedIopsHeadroom => ("0.560000", true, 4, 64),
                };
                assert!(matches!(
                    projection(check, view, safe, finding, index, dimensions, false, observed, configured),
                    Ok(csv) if csv.contains(priced) && csv.contains("USD,monthly")
                ));
                assert!(matches!(
                    projection(check, view, safe, finding, index, dimensions, false, 4, 2),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::BelowThreshold { headroom_units: -6 }
                    ))
                ));
                assert!(matches!(
                    projection(
                        check, view, safe, finding, index, dimensions, protected, observed,
                        configured
                    ),
                    Err(SavingsProjectionError::NotPriced(Classification::Protected))
                ));
                let recovered = projection(
                    check, view, safe, finding, index, dimensions, false, observed, configured,
                )?;
                assert!(recovered.contains(priced));
                Ok(())
            })?;
        }
        Ok(())
    }

    pub fn same_day_price_cutover_uses_observation_time() -> Result<(), Box<dyn Error>> {
        let observed = OBSERVED_AT_CUTOVER_MS;
        fixture_at(
            CheckId::OversizedServerlessMinimum,
            31,
            observed,
            "2024-12-31T18:00:00Z",
            |view, safe, finding, index, dimensions| {
                assert!(matches!(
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
                    ),
                    Err(SavingsProjectionError::NotPriced(_))
                ));
                Ok(())
            },
        )?;
        fixture_at(
            CheckId::OversizedServerlessMinimum,
            32,
            observed,
            "2024-12-31T11:00:00Z",
            |view, safe, finding, index, dimensions| {
                assert!(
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
                    )?
                    .contains("416.640000")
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
                        let expected = match check {
                            CheckId::OversizedServerlessMinimum => "416.640000",
                            CheckId::ProvisionedIopsHeadroom => "0.560000",
                        };
                        assert!(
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
                            )?
                            .contains(expected)
                        );
                        assert!(
                            report_projection(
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
                            )?
                            .savings_csv()
                            .contains(expected)
                        );
                        Ok(())
                    },
                )?;
            }
        }
        Ok(())
    }

    pub fn stale_observation_cannot_price_current_counterexample() -> Result<(), Box<dyn Error>> {
        for check in [
            CheckId::OversizedServerlessMinimum,
            CheckId::ProvisionedIopsHeadroom,
        ] {
            fixture(check, 22, |view, safe, finding, index, dimensions| {
                let (priced, observed, configured) = match check {
                    CheckId::OversizedServerlessMinimum => ("416.640000", 4, 64),
                    CheckId::ProvisionedIopsHeadroom => ("0.560000", 4, 64),
                };
                let stale_success = evidence(check, finding, false, observed, configured);
                assert!(
                    projection(
                        check, view, safe, finding, index, dimensions, false, observed, configured,
                    )?
                    .contains(priced)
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
                        assert!(matches!(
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
                            ),
                            Err(SavingsProjectionError::NotPriced(
                                Classification::BelowThreshold { headroom_units: -6 }
                            ))
                        ));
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
                        assert!(recovered.contains(priced));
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
                let expected = match check {
                    CheckId::OversizedServerlessMinimum => "416.640000",
                    CheckId::ProvisionedIopsHeadroom => "0.560000",
                };
                let valid =
                    projection(check, view, safe, finding, index, dimensions, false, 4, 64)?;
                assert!(valid.contains(expected));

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
                assert!(matches!(
                    report_projection(
                        view,
                        index,
                        &[RdsSavingsCandidate {
                            check,
                            finding,
                            evidence: deployed(check, finding, missing_observation),
                            query,
                        }],
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingObservationBinding)
                    ))
                ));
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
                assert!(matches!(
                    report_projection(
                        view,
                        index,
                        &[RdsSavingsCandidate {
                            check,
                            finding,
                            evidence: deployed(check, finding, missing_lookback),
                            query,
                        }],
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                    ))
                ));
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
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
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
                assert!(matches!(
                    report_projection(
                        view,
                        index,
                        &[RdsSavingsCandidate {
                            check,
                            finding,
                            evidence: missing_scope,
                            query,
                        }],
                    ),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
                    ))
                ));

                let recovered =
                    projection(check, view, safe, finding, index, dimensions, false, 4, 64)?;
                assert!(recovered.contains(expected) && recovered.contains("USD,monthly"));
                Ok(())
            })?;
        }
        Ok(())
    }

    enum GeneratedProjection {
        Priced {
            expected_headroom: i128,
            csv_matches: bool,
            duplicate_is_single: bool,
            adverse_rejected: bool,
            adverse_is_atomic: bool,
            recovers: bool,
        },
        BelowThreshold {
            expected: i128,
            actual: i128,
        },
        UnexpectedRejection,
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 48,
            rng_seed: proptest::test_runner::RngSeed::Fixed(40804),
            ..ProptestConfig::default()
        })]

        #[test]
        fn generated_both_policy_ids_keep_atomic_report_publication(
            observed in 0i128..40,
            configured in 1i128..80,
            adverse_kind in 0u8..5,
        ) {
            for check in [
                CheckId::OversizedServerlessMinimum,
                CheckId::ProvisionedIopsHeadroom,
            ] {
                let threshold = policy_rule_for(check).threshold;
                let headroom = configured - observed * threshold;
                let mut outcome = None;
                let evidence_id = match check {
                    CheckId::OversizedServerlessMinimum => 91,
                    CheckId::ProvisionedIopsHeadroom => 92,
                };
                let fixture_result = fixture(check, evidence_id, |view, _safe, finding, index, dimensions| {
                    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
                    let template = Template::parse(&["findings"])
                        .map_err(|_| SavingsProjectionError::NotCurrentFinding)?;
                    let valid = RdsSavingsCandidate {
                        check,
                        finding,
                        evidence: deployed(check, finding, evidence(check, finding, false, observed, configured)),
                        query: RdsRateQuery { sku: "SKU", dimension_code: "SKU.TERM.RATE", dimensions },
                    };
                    let output = compose_report_with_rds_savings(
                        view, &template, ReportFilter::default(), &[], &policy, index, &[valid],
                    );
                    let expected_amount = match check {
                        CheckId::OversizedServerlessMinimum => headroom * 7_440_000,
                        CheckId::ProvisionedIopsHeadroom => headroom * 10_000,
                    };
                    let state = match output {
                        Ok(output) if headroom > 0 => {
                            let whole = expected_amount / 1_000_000;
                            let fraction = expected_amount % 1_000_000;
                            let csv_matches = output.savings_csv().contains(
                                &format!("{whole}.{fraction:06}")
                            );
                            let duplicate = compose_report_with_rds_savings(
                                view, &template, ReportFilter::default(), &[], &policy, index, &[valid, valid],
                            );
                            let duplicate_is_single = duplicate.is_ok_and(|result| {
                                result.savings_csv().lines().count() == 2
                            });
                            let mut adverse = valid;
                            match adverse_kind {
                                0 => adverse.evidence.evidence.protected_duty = true,
                                1 => adverse.evidence.evidence.lookback_hours = None,
                                2 => adverse.evidence.aws_source = None,
                                3 => adverse.evidence.dependency_scope = None,
                                _ => adverse.evidence.evidence.observed_at_ms = Some(OBSERVED_MS + 1),
                            }
                            let adverse_rejected = matches!(
                                compose_report_with_rds_savings(
                                    view, &template, ReportFilter::default(), &[], &policy, index, &[adverse],
                                ),
                                Err(SavingsProjectionError::NotPriced(_))
                            );
                            let adverse_is_atomic = compose_report_with_rds_savings(
                                view, &template, ReportFilter::default(), &[], &policy, index, &[valid, adverse],
                            ).is_err();
                            let recovers = compose_report_with_rds_savings(
                                view, &template, ReportFilter::default(), &[], &policy, index, &[valid],
                            ).is_ok();
                            GeneratedProjection::Priced {
                                expected_headroom: headroom,
                                csv_matches,
                                duplicate_is_single,
                                adverse_rejected,
                                adverse_is_atomic,
                                recovers,
                            }
                        }
                        Ok(_) => GeneratedProjection::UnexpectedRejection,
                        Err(SavingsProjectionError::NotPriced(
                            Classification::BelowThreshold { headroom_units }
                        )) => GeneratedProjection::BelowThreshold {
                            expected: headroom,
                            actual: headroom_units,
                        },
                        Err(_) => GeneratedProjection::UnexpectedRejection,
                    };
                    outcome = Some(state);
                    Ok(())
                });
                prop_assert!(fixture_result.is_ok(), "deterministic policy fixture failed");
                let Some(result) = outcome else {
                    prop_assert!(false, "fixture did not record generated projection");
                    continue;
                };
                match result {
                    GeneratedProjection::Priced {
                        expected_headroom,
                        csv_matches,
                        duplicate_is_single,
                        adverse_rejected,
                        adverse_is_atomic,
                        recovers,
                    } => {
                        prop_assert!(expected_headroom > 0);
                        prop_assert!(csv_matches, "wrong independently expected price projection");
                        prop_assert!(duplicate_is_single, "duplicate valid evidence was not de-duplicated");
                        prop_assert!(adverse_rejected, "adverse evidence was not rejected at the public boundary");
                        prop_assert!(adverse_is_atomic, "adverse evidence did not abort the full batch");
                        prop_assert!(recovers, "valid evidence did not recover after rejection");
                    }
                    GeneratedProjection::BelowThreshold { expected, actual } => {
                        prop_assert!(expected <= 0);
                        prop_assert_eq!(actual, expected);
                    }
                    GeneratedProjection::UnexpectedRejection => {
                        prop_assert!(false, "unexpected generated policy rejection")
                    }
                }
            }
        }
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
                    let (observed, configured, expected) = match check {
                        CheckId::OversizedServerlessMinimum => (4, 64, "416.640000"),
                        CheckId::ProvisionedIopsHeadroom => (4, 64, "0.560000"),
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
                    assert!(initial_success.savings_csv().contains(expected));
                    let mut adverse = candidate;
                    adverse.evidence =
                        deployed(check, finding, evidence(check, finding, false, 4, 8));
                    assert!(matches!(
                        compose_report_with_rds_savings(
                            view,
                            &template,
                            ReportFilter::default(),
                            &[],
                            &policy,
                            index,
                            &[candidate, adverse],
                        ),
                        Err(SavingsProjectionError::NotPriced(_))
                    ));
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
                        assert!(matches!(
                            compose_report_with_rds_savings(
                                view,
                                &template,
                                ReportFilter::default(),
                                &[],
                                &policy,
                                index,
                                &[candidate, rejected],
                            ),
                            Err(SavingsProjectionError::NotPriced(_))
                        ));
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
                        assert!(matches!(
                            compose_report_with_rds_savings(
                                view,
                                &template,
                                ReportFilter::default(),
                                &[],
                                &policy,
                                index,
                                &[candidate, rejected],
                            ),
                            Err(SavingsProjectionError::NotPriced(
                                Classification::NotAssessed(
                                    NotAssessedReason::StaleObservationBinding
                                )
                            ))
                        ));
                        let recovered = compose_report_with_rds_savings(
                            view,
                            &template,
                            ReportFilter::default(),
                            &[],
                            &policy,
                            index,
                            &[candidate],
                        )?;
                        assert!(recovered.savings_csv().contains(expected));
                    }
                    let mut at_threshold = candidate;
                    at_threshold.evidence =
                        deployed(check, finding, evidence(check, finding, false, 4, 8));
                    assert!(matches!(
                        compose_report_with_rds_savings(
                            view,
                            &template,
                            ReportFilter::default(),
                            &[],
                            &policy,
                            index,
                            &[at_threshold],
                        ),
                        Err(SavingsProjectionError::NotPriced(
                            Classification::BelowThreshold { headroom_units: 0 }
                        ))
                    ));
                    let protected = RdsSavingsCandidate {
                        evidence: deployed(
                            check,
                            finding,
                            evidence(check, finding, true, observed, configured),
                        ),
                        ..candidate
                    };
                    assert!(matches!(
                        compose_report_with_rds_savings(
                            view,
                            &template,
                            ReportFilter::default(),
                            &[],
                            &policy,
                            index,
                            &[protected],
                        ),
                        Err(SavingsProjectionError::NotPriced(Classification::Protected))
                    ));
                    let duplicated = compose_report_with_rds_savings(
                        view,
                        &template,
                        ReportFilter::default(),
                        &[],
                        &policy,
                        index,
                        &[candidate, candidate],
                    )?;
                    assert_eq!(duplicated.savings_csv().lines().count(), 2);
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
                    assert!(recovered.savings_csv().contains(expected));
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
                assert!(matches!(
                    projection(check, view, safe, finding, index, dimensions, false, 4, 8),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::BelowThreshold { headroom_units: 0 }
                    ))
                ));
                assert!(matches!(
                    projection(check, view, safe, finding, index, dimensions, false, 4, 7),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::BelowThreshold { headroom_units: -1 }
                    ))
                ));
                let one_unit =
                    projection(check, view, safe, finding, index, dimensions, false, 4, 9)?;
                let expected = match check {
                    CheckId::OversizedServerlessMinimum => "7.440000",
                    CheckId::ProvisionedIopsHeadroom => "0.010000",
                };
                assert!(one_unit.contains(expected));

                let row = DeployedSavingsRow {
                    check,
                    finding,
                    evidence: deployed(check, finding, evidence(check, finding, false, 4, 9)),
                    index,
                    query: RdsRateQuery {
                        sku: "SKU",
                        dimension_code: "SKU.TERM.RATE",
                        dimensions,
                    },
                };
                let candidate = RdsSavingsCandidate {
                    check,
                    finding,
                    evidence: row.evidence,
                    query: row.query,
                };
                let batch = report_projection(view, index, &[candidate, candidate])?;
                assert_eq!(batch.presentation().sections().len(), 1);
                assert_eq!(batch.savings_csv().matches("\r\n").count(), 2);
                assert_eq!(batch.savings_csv().matches(",USD,monthly,").count(), 1);
                assert!(batch.savings_csv().contains(expected));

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
                assert!(matches!(
                    report_projection(view, index, &[adverse]),
                    Err(SavingsProjectionError::NotPriced(
                        Classification::BelowThreshold { headroom_units: 0 }
                    ))
                ));
                let recovered = report_projection(view, index, &[candidate, candidate])?;
                assert_eq!(recovered.savings_csv(), batch.savings_csv());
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
                assert!(matches!(
                    project_savings_row(
                        CheckId::OversizedServerlessMinimum,
                        view,
                        safe,
                        finding,
                        wrong_kind,
                        expected_product_dimensions(CheckId::OversizedServerlessMinimum),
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
                            project_savings_row(
                                CheckId::OversizedServerlessMinimum,
                                view,
                                safe,
                                stale,
                                evidence(CheckId::OversizedServerlessMinimum, stale, false, 2, 8),
                                expected_product_dimensions(CheckId::OversizedServerlessMinimum),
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
