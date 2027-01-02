use std::collections::BTreeMap;

use inventory_core::inventory::ResourceKey;
use thiserror::Error;

use super::consumer::{Conflict, Consumer};
use super::{
    Decision, EvidenceSource, NetworkKind, POLICIES, PolicyId, Protection, Publication, Request,
    Savings, Unit, rule_for,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ReasonCode, StableId,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, FindingView, ResourceCoverageEvidence,
    ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::{RedactionError, RedactionPolicy, share_view};
use crate::waste::decimal::{Style, micros};

const SCALED_TO_MICROS: i128 = 10_000;
const HOURS_PER_MONTH: i128 = 730;

#[derive(Debug, Error)]
pub enum ReportError {
    #[error(transparent)]
    Fact(#[from] FactError),
    #[error(transparent)]
    View(#[from] ViewError),
    #[error(transparent)]
    Redaction(#[from] RedactionError),
    #[error(transparent)]
    SavingsInput(#[from] SavingsInputError),
    #[error(transparent)]
    SavingsProjection(#[from] SavingsProjectionError),
    #[error("conflicting request for the same policy and subject: {0:?}")]
    Conflict(#[from] Conflict),
    #[error("report resource is not registered for this publication")]
    MissingResource,
    #[error("report resource kind does not match the policy")]
    KindMismatch,
    #[error("request subject or evidence scope does not match the report resource")]
    ScopeMismatch,
    #[error("derived price cannot be represented exactly as USD micros")]
    InvalidPrice,
    #[error("price currency is not valid UTF-8")]
    InvalidCurrency,
    #[error("too many findings for the report denominator")]
    TooManyFindings,
    #[error("priced savings amount must be positive")]
    NonPositiveAmount,
    #[error("priced savings currency must be USD")]
    NonUsdCurrency,
}

#[derive(Clone, Debug)]
pub struct ReportRequest {
    pub request: Request,
    pub resource: ResourceKey,
}
impl ReportRequest {
    pub fn new(request: Request, resource: ResourceKey) -> Result<Self, ReportError> {
        if !request_matches_resource(&request, &resource) {
            return Err(ReportError::ScopeMismatch);
        }
        Ok(Self { request, resource })
    }
}

#[derive(Default)]
pub struct ReportConsumer {
    consumer: Consumer,
    resources: BTreeMap<(PolicyId, Option<u64>), ResourceKey>,
}
impl ReportConsumer {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply(&mut self, requests: &[ReportRequest]) -> Result<Vec<Publication>, ReportError> {
        let mut staged = self.resources.clone();
        let mut batch = BTreeMap::new();
        for item in requests {
            let policy = item.request.observation.policy;
            let details = POLICIES
                .iter()
                .find(|details| details.id == policy.as_str());
            if details.is_none_or(|item_details| {
                item_details.eligible_kind != item.resource.kind.as_str()
            }) {
                return Err(ReportError::KindMismatch);
            }
            if !request_matches_resource(&item.request, &item.resource) {
                return Err(ReportError::ScopeMismatch);
            }
            let key = (policy, Some(subject_for(&item.resource)));
            if staged
                .get(&key)
                .is_some_and(|prior| prior != &item.resource)
                || batch
                    .get(&key)
                    .is_some_and(|prior: &&ResourceKey| *prior != &item.resource)
            {
                return Err(ReportError::Conflict(Conflict {
                    policy,
                    subject: key.1,
                }));
            }
            batch.insert(key, &item.resource);
            staged.insert(key, item.resource.clone());
        }
        let output = self
            .consumer
            .apply_routed(
                requests
                    .iter()
                    .map(|item| (item.request, Some(subject_for(&item.resource)))),
            )
            .map_err(ReportError::Conflict)?;
        self.resources = staged;
        Ok(output)
    }

    pub fn findings(&self) -> impl Iterator<Item = &Publication> {
        self.consumer.findings()
    }

    pub fn finding_ids(&self) -> Result<Vec<(PolicyId, StableId)>, ReportError> {
        let findings = self.finding_records()?;
        Ok(self
            .consumer
            .requests()
            .zip(findings.iter())
            .map(|((request, _), finding)| (request.observation.policy, finding.stable_id()))
            .collect())
    }

    pub fn savings_csv(&self, policy: &RedactionPolicy<'_>) -> Result<String, ReportError> {
        let findings = self.finding_records()?;
        let entries = findings.as_slice();
        let mut finding_refs = Vec::with_capacity(entries.len());
        let mut finding_resources = Vec::with_capacity(entries.len());
        let mut coverage = Vec::with_capacity(entries.len());
        let mut source_links = Vec::with_capacity(entries.len());
        let mut amounts = Vec::with_capacity(entries.len());
        let mut currencies = Vec::with_capacity(entries.len());
        let mut observed_at_ms = 0u64;
        let mut observed_resources = 0usize;
        let mut all_priced = !entries.is_empty();
        for (((current_policy, subject), (request, publication)), finding) in
            self.consumer.requests_routed().zip(entries.iter())
        {
            let key = (current_policy, subject);
            let resource = self
                .resources
                .get(&key)
                .ok_or(ReportError::MissingResource)?;
            let source = rule_for(request.observation.policy).source;
            let inner_source = source.as_str().as_bytes();
            let observed = !matches!(publication.decision, Decision::Unknown(_));
            if observed {
                observed_resources = observed_resources.saturating_add(1);
            }
            finding_refs.push(finding);
            finding_resources.push(FindingResourceBinding::new(finding, resource));
            coverage.push(ResourceCoverageEvidence::new(
                resource,
                Eligibility::Eligible,
                observed,
                inner_source,
            ));
            source_links.push((resource, inner_source));
            let price = priced_micros(publication, interval_hours(request))?
                .filter(|(_, currency)| currency == b"USD");
            all_priced &= price.is_some();
            let positive_price = price.filter(|(amount, _)| *amount != 0);
            amounts
                .push(positive_price.map(|(amount, _)| micros(i128::from(amount), Style::Compact)));
            currencies.push(price.map_or(*b"USD", |(_, currency)| currency));
            observed_at_ms = observed_at_ms.max(finding_period(request));
        }
        let count = u32::try_from(entries.len()).map_err(|_| ReportError::TooManyFindings)?;
        let observed_count =
            u32::try_from(observed_resources).map_err(|_| ReportError::TooManyFindings)?;
        let status = if all_priced {
            SectionStatus::Complete
        } else {
            SectionStatus::Partial
        };
        let mut builder = ViewBuilder::new();
        builder.add_section_with_finding_resources(
            SectionInput {
                id: "savings",
                status,
                findings: &finding_refs,
                eligible_resources: ResourceDenominator::Known {
                    eligible: count,
                    observed: observed_count,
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
                observed_at_ms,
            },
            &finding_resources,
        )?;
        let view = builder.finish();
        let rows = SavingsRows {
            entries,
            source_links: &source_links,
            amounts: &amounts,
            currencies: &currencies,
        };
        encode_savings_recommendations(&view, &rows, policy)
    }
}

struct SavingsRows<'a> {
    entries: &'a [Finding],
    source_links: &'a [(&'a ResourceKey, &'a [u8])],
    amounts: &'a [Option<String>],
    currencies: &'a [[u8; 3]],
}

fn validate_priced(amount: Option<&str>, currency: &str) -> Result<(), ReportError> {
    let Some(amount) = amount else {
        return Ok(());
    };
    let numeric = amount
        .parse::<f64>()
        .map_err(|_| ReportError::NonPositiveAmount)?;
    if numeric.is_nan() || numeric <= 0.0 {
        return Err(ReportError::NonPositiveAmount);
    }
    crate::report::csv::savings::SavingsAmount::new(amount).map_err(ReportError::SavingsInput)?;
    crate::report::csv::savings::CurrencyCode::new(currency).map_err(ReportError::SavingsInput)?;
    if currency != "USD" {
        return Err(ReportError::NonUsdCurrency);
    }
    Ok(())
}

fn encode_priced_recommendation<'a>(
    finding: FindingView<'a>,
    amount: Option<&'a str>,
    currency: &'a str,
) -> Result<SavingsRecommendationInput<'a>, ReportError> {
    if amount.is_none() && finding.amount_basis() == AmountBasis::KnownZero {
        return SavingsRecommendationInput::known_zero(finding, currency, BillingPeriod::Monthly)
            .map_err(ReportError::SavingsInput);
    }
    validate_priced(amount, currency)?;
    SavingsRecommendationInput::new(finding, amount, currency, BillingPeriod::Monthly)
        .map_err(ReportError::SavingsInput)
}

fn encode_savings_recommendations(
    view: &AssessmentView<'_>,
    rows: &SavingsRows<'_>,
    policy: &RedactionPolicy<'_>,
) -> Result<String, ReportError> {
    let amounts_by_finding: BTreeMap<(StableId, &ResourceKey), &Option<String>> = rows
        .entries
        .iter()
        .zip(rows.source_links.iter())
        .zip(rows.amounts.iter())
        .map(|((finding, (resource, _)), amount)| ((finding.stable_id(), *resource), amount))
        .collect();
    let currencies_by_finding: BTreeMap<(StableId, &ResourceKey), &[u8; 3]> = rows
        .entries
        .iter()
        .zip(rows.source_links.iter())
        .zip(rows.currencies.iter())
        .map(|((finding, (resource, _)), currency)| ((finding.stable_id(), *resource), currency))
        .collect();
    let safe = share_view(view, policy)?;
    let mut recommendations = Vec::with_capacity(rows.amounts.len());
    for finding in view.findings() {
        let key = (finding.stable_id(), finding.resource());
        let amount = amounts_by_finding
            .get(&key)
            .ok_or(ReportError::MissingResource)?;
        let currency = std::str::from_utf8(
            currencies_by_finding
                .get(&key)
                .copied()
                .ok_or(ReportError::MissingResource)?,
        )
        .map_err(|_| ReportError::InvalidCurrency)?;
        recommendations.push(encode_priced_recommendation(
            finding,
            amount.as_deref(),
            currency,
        )?);
    }
    Ok(encode_savings_csv(view, &safe, &recommendations)?)
}

impl ReportConsumer {
    pub(super) fn finding_records(&self) -> Result<Vec<Finding>, ReportError> {
        let mut logs: BTreeMap<(String, String), FindingLog> = BTreeMap::new();
        let mut findings = Vec::with_capacity(self.resources.len());
        for ((policy, subject), (request, publication)) in self.consumer.requests_routed() {
            let key = (policy, subject);
            let resource = self
                .resources
                .get(&key)
                .ok_or(ReportError::MissingResource)?;
            let finding = build_finding(request, publication, resource)?;
            logs.entry((
                resource.account.as_str().to_owned(),
                resource.region.as_str().to_owned(),
            ))
            .or_default()
            .record(&finding)?;
            findings.push(finding);
        }
        Ok(findings)
    }
}

pub(super) fn scope_for(resource: &ResourceKey) -> super::DependencyScope {
    let digest = blake3::hash(resource.region.as_str().as_bytes());
    let region = digest
        .as_bytes()
        .iter()
        .take(4)
        .fold(0u32, |region, byte| (region << 8) | u32::from(*byte));
    let account = resource
        .account
        .as_str()
        .bytes()
        .fold(0u64, |account, digit| {
            account
                .saturating_mul(10)
                .saturating_add(u64::from(digit.saturating_sub(b'0')))
        });
    super::DependencyScope { account, region }
}

fn request_matches_resource(request: &Request, resource: &ResourceKey) -> bool {
    let scope = scope_for(resource);
    request
        .observation
        .subject
        .is_none_or(|subject| subject == subject_for(resource))
        && request
            .observation
            .subject_scope
            .is_none_or(|observed| observed == scope)
        && request
            .observation
            .dependency_scope
            .is_none_or(|observed| observed == scope)
        && request.observation.quantity.is_none_or(|quantity| {
            quantity.scope == scope
                && quantity.partition.policy == request.observation.policy
                && (request.observation.subject.is_none()
                    || Some(quantity.partition.subject) == request.observation.subject)
                && request
                    .observation
                    .interval
                    .is_none_or(|interval| quantity.partition.interval == interval)
                && quantity.partition.scope == scope
        })
        && request.rate.is_none_or(|rate| rate.scope() == scope)
}

pub(super) fn subject_for(resource: &ResourceKey) -> u64 {
    let digest = resource.digest();
    let mut bytes = [0u8; 8];
    for (target, source) in bytes.iter_mut().zip(digest.as_bytes().iter()) {
        *target = *source;
    }
    u64::from_be_bytes(bytes)
}

fn build_finding(
    request: &Request,
    publication: &Publication,
    resource: &ResourceKey,
) -> Result<Finding, ReportError> {
    let observed_at_ms = finding_period(request);
    let scope = resource.digest();
    let subject_key = resource.id.as_str().as_bytes();
    let context = EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?;
    let (coverage, reason, basis) = match publication.decision {
        Decision::Unknown(_) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
        Decision::NoMatch => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        Decision::Match => match priced_micros(publication, interval_hours(request))? {
            Some((0, currency)) if currency == *b"USD" => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::KnownZero,
            ),
            Some((usd_micros, currency)) if currency == *b"USD" => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros },
            ),
            Some(_) => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Uncertain { usd_micros: 0 },
            ),
            None => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Uncertain { usd_micros: 0 },
            ),
        },
    };
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms,
        confidence_permille: 1000,
        amount_basis: basis,
    })?;
    let source = rule_for(publication.policy).source;
    Ok(Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: publication.policy.as_str().as_bytes(),
        rule_version: b"1",
        subject_key,
        evidence_source: source.as_str().as_bytes(),
        evidence_reference: evidence_reference(request),
        period: observed_at_ms,
        envelope,
    })?)
}

fn finding_period(request: &Request) -> u64 {
    request
        .observation
        .interval
        .map_or(0, |interval| u64::try_from(interval.end_ms).unwrap_or(0))
}

fn interval_hours(request: &Request) -> Option<i128> {
    let interval = request.observation.interval?;
    let duration = i128::from(interval.end_ms).checked_sub(i128::from(interval.start_ms))?;
    (duration > 0 && duration.checked_rem(3_600_000) == Some(0)).then_some(())?;
    duration.checked_div(3_600_000)
}

fn monthly_micros(minor: i128, hours: i128) -> Result<Option<u64>, ReportError> {
    let monthly_minor = minor
        .checked_mul(HOURS_PER_MONTH)
        .and_then(|total| total.checked_div(hours))
        .ok_or(ReportError::InvalidPrice)?;
    let micros =
        u64::try_from(monthly_minor / SCALED_TO_MICROS).map_err(|_| ReportError::InvalidPrice)?;
    if micros == 0 && minor > 0 {
        return Ok(None);
    }
    Ok(Some(micros))
}

fn priced_micros(
    publication: &Publication,
    interval_hours: Option<i128>,
) -> Result<Option<(u64, [u8; 3])>, ReportError> {
    let Savings::Priced(amount) = publication.savings else {
        return Ok(None);
    };
    if amount.unit() != Unit::Hours || amount.minor() < 0 {
        return Err(ReportError::InvalidPrice);
    }
    let Some(hours) = interval_hours.filter(|hours| *hours > 0) else {
        return Ok(None);
    };
    let Some(micros) = monthly_micros(amount.minor(), hours)? else {
        return Ok(None);
    };
    Ok(Some((micros, amount.currency())))
}

pub(super) fn evidence_reference(request: &Request) -> EvidenceReference {
    let observation = &request.observation;
    let mut hash = blake3::Hasher::new();
    hash.update(observation.policy.as_str().as_bytes());
    hash.update(&observation.subject.unwrap_or(u64::MAX).to_be_bytes());
    hash.update(&[kind_code(observation.kind)]);
    hash.update(&[source_code(observation.source)]);
    hash.update(&[unit_code(observation.unit)]);
    hash.update(&[provenance_code(observation.provenance)]);
    hash.update(&[protection_code(observation.protection)]);
    hash.update(&observation.attachments.unwrap_or(u32::MAX).to_be_bytes());
    hash.update(&observation.routes.unwrap_or(u32::MAX).to_be_bytes());
    hash.update(&observation.bytes.unwrap_or(i128::MIN).to_be_bytes());
    if let Some(series) = observation.series {
        for sample in series.samples {
            hash.update(&sample.day_offset.to_be_bytes());
            hash.update(&sample.tunnels_up.to_be_bytes());
            hash.update(&sample.traffic_bytes.to_be_bytes());
        }
        for present in series.present {
            hash.update(&[u8::from(present)]);
        }
    }
    if let Some(interval) = observation.interval {
        hash.update(&interval.start_ms.to_be_bytes());
        hash.update(&interval.end_ms.to_be_bytes());
    }
    for scope in [observation.subject_scope, observation.dependency_scope] {
        hash.update(&[u8::from(scope.is_some())]);
        if let Some(present_scope) = scope {
            hash.update(&present_scope.account.to_be_bytes());
            hash.update(&present_scope.region.to_be_bytes());
        }
    }
    if let Some(quantity) = observation.quantity {
        hash.update(&quantity.amount_scaled.to_be_bytes());
        hash.update(&[unit_code(Some(quantity.unit))]);
        hash.update(&[source_code(Some(quantity.source))]);
        hash.update(&[provenance_code(Some(quantity.provenance))]);
        hash.update(&quantity.scope.account.to_be_bytes());
        hash.update(&quantity.scope.region.to_be_bytes());
        hash.update(quantity.partition.policy.as_str().as_bytes());
        hash.update(&quantity.partition.subject.to_be_bytes());
        hash.update(&quantity.partition.interval.start_ms.to_be_bytes());
        hash.update(&quantity.partition.interval.end_ms.to_be_bytes());
        hash.update(&quantity.partition.scope.account.to_be_bytes());
        hash.update(&quantity.partition.scope.region.to_be_bytes());
    }
    if let Some(rate) = request.rate {
        hash.update(&rate.amount_scaled().to_be_bytes());
        hash.update(&rate.currency());
        hash.update(&rate.rate_year().to_be_bytes());
        hash.update(&[rate.rate_month(), rate.rate_day()]);
        hash.update(&[unit_code(Some(rate.unit()))]);
        hash.update(&[source_code(Some(rate.source()))]);
        hash.update(&[provenance_code(Some(rate.provenance()))]);
        hash.update(&rate.scope().account.to_be_bytes());
        hash.update(&rate.scope().region.to_be_bytes());
    }
    EvidenceReference::from_bytes(*hash.finalize().as_bytes())
}

fn kind_code(kind: Option<NetworkKind>) -> u8 {
    match kind {
        None => 0,
        Some(NetworkKind::TransitGateway) => 1,
        Some(NetworkKind::VpnConnection) => 2,
        Some(NetworkKind::Other) => 3,
    }
}
fn source_code(source: Option<EvidenceSource>) -> u8 {
    match source {
        None => 0,
        Some(EvidenceSource::Ec2TransitGatewayAttachments) => 1,
        Some(EvidenceSource::CloudWatchVpnTunnelMetrics) => 2,
        Some(EvidenceSource::BillingHoursLedger) => 3,
    }
}
fn unit_code(unit: Option<Unit>) -> u8 {
    match unit {
        None => 0,
        Some(Unit::Attachments) => 1,
        Some(Unit::Bytes) => 2,
        Some(Unit::Hours) => 3,
    }
}
fn provenance_code(provenance: Option<super::Provenance>) -> u8 {
    match provenance {
        None => 0,
        Some(super::Provenance::AwsEc2Api) => 1,
        Some(super::Provenance::AwsCloudWatch) => 2,
        Some(super::Provenance::AwsBilling) => 3,
    }
}
fn protection_code(protection: Option<Protection>) -> u8 {
    match protection {
        None => 0,
        Some(Protection::Unprotected) => 1,
        Some(Protection::Protected) => 2,
        Some(Protection::RetentionLocked) => 3,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_priced_accepts_no_amount_with_usd() {
        assert!(validate_priced(None, "USD").is_ok());
    }

    #[test]
    fn validate_priced_rejects_zero_amount() {
        assert!(matches!(
            validate_priced(Some("0"), "USD"),
            Err(ReportError::NonPositiveAmount)
        ));
    }

    #[test]
    fn validate_priced_rejects_negative_amount() {
        assert!(matches!(
            validate_priced(Some("-1.5"), "USD"),
            Err(ReportError::NonPositiveAmount)
        ));
    }

    #[test]
    fn validate_priced_rejects_non_usd_currency() {
        assert!(matches!(
            validate_priced(Some("1.5"), "EUR"),
            Err(ReportError::NonUsdCurrency)
        ));
    }

    #[test]
    fn monthly_micros_24h_and_720h_same_rate_give_same_monthly() {
        let rate_5_usd_per_hour = 5 * 10_000_000_000;
        assert_eq!(
            monthly_micros(rate_5_usd_per_hour * 24, 24).unwrap(),
            Some(3_650_000_000)
        );
        assert_eq!(
            monthly_micros(rate_5_usd_per_hour * 720, 720).unwrap(),
            Some(3_650_000_000)
        );
    }

    #[test]
    fn monthly_micros_rounds_down_when_the_hours_do_not_divide_evenly() {
        assert_eq!(
            monthly_micros(10_000_000_000, 7).unwrap(),
            Some(104_285_714)
        );
    }

    #[test]
    fn monthly_micros_distinguishes_exact_zero_from_submicro_positive() {
        assert_eq!(monthly_micros(0, 720).unwrap(), Some(0));
        assert_eq!(monthly_micros(1, 720).unwrap(), None);
        assert_eq!(monthly_micros(1, 731).unwrap(), None);
    }

    #[test]
    fn monthly_micros_two_attachments_double() {
        let rate_5_usd_per_hour = 5 * 10_000_000_000;
        assert_eq!(
            monthly_micros(rate_5_usd_per_hour * 1440, 720).unwrap(),
            Some(7_300_000_000)
        );
    }

    #[test]
    fn validate_priced_amount_error_wins_over_currency() {
        assert!(matches!(
            validate_priced(Some("0"), "EUR"),
            Err(ReportError::NonPositiveAmount)
        ));
    }
}
