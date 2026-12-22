use super::decision::{
    CheckId, CurrencyCode, Decision, Evidence, PriceEvidence, PriceObservation, Provenance, Source,
    Unit, UnknownReason, UnpricedReason, classify, price_instant_error,
};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::maps::vpc::{RouteCollection, RouteFactStatus, RouteTableFields};
use crate::ops::networking_cost::{
    NetworkingCostError, NetworkingEvidence, resolve_networking_price,
};
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p06::{ComponentCharge, NetworkingComponent};
use crate::prices::quote::UnpricedReason as IndexedUnpricedReason;
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use crate::snapshot::s18::CompleteInventory;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{Kind, ResourceKey};
use thiserror::Error;

pub const MAX_BATCH_INPUTS: usize = 1_024;

#[derive(Debug, Error)]
pub enum NetworkReportError {
    #[error(transparent)]
    Assessment(#[from] NetworkConsumerError),
    #[error("priced network result has no exact current finding in the report")]
    MissingCurrentFinding,
    #[error("priced network result has multiple matching current findings")]
    AmbiguousCurrentFinding,
    #[error("network savings amount cannot be represented in the CSV contract")]
    AmountNotRepresentable,
    #[error(transparent)]
    Input(#[from] SavingsInputError),
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

#[derive(Debug)]
pub struct NetworkSavingsReport {
    decisions: Vec<Decision>,
    savings_csv: String,
}

impl NetworkSavingsReport {
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }

    pub fn savings_csv(&self) -> &str {
        &self.savings_csv
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DeployedNetwork<'a> {
    pub check: CheckId,
    pub subject_id: u64,
    pub subject_resource: &'a ResourceKey,
    pub evidence: Evidence,
    pub networking: NetworkingEvidence<'a>,
    pub price_source: Option<Source>,
    pub price_provenance: Option<Provenance>,
}

#[derive(Debug, Error)]
pub enum NetworkConsumerError {
    #[error("networking price resolution failed: {0}")]
    Pricing(#[from] NetworkingCostError),
    #[error("the real pricing boundary returned no charge for the requested component")]
    MissingCharge,
    #[error("conflicting evidence for subject {subject} and check {check:?}")]
    ConflictingEvidence { subject: u64, check: CheckId },
    #[error("network waste batch exceeds {MAX_BATCH_INPUTS} inputs")]
    TooManyInputs,
    #[error("network waste batch allocation failed")]
    Allocation,
}

fn instant_epoch_millis(instant: PriceInstant) -> Option<i64> {
    let date = instant.date();
    if instant.second_of_day() >= 86_400 {
        return None;
    }
    let midnight = time::Date::from_calendar_date(
        i32::from(date.year()),
        time::Month::try_from(date.month()).ok()?,
        date.day(),
    )
    .ok()?
    .midnight()
    .assume_utc()
    .unix_timestamp();
    let second = i64::from(instant.second_of_day());
    midnight
        .checked_mul(1_000)?
        .checked_add(second.checked_mul(1_000)?)
}

pub fn stable_resource_subject_id(resource: &ResourceKey) -> u64 {
    resource
        .digest()
        .as_bytes()
        .iter()
        .take(8)
        .fold(0u64, |value, byte| (value << 8) | u64::from(*byte))
}

fn component_for(check: CheckId) -> NetworkingComponent {
    match check {
        CheckId::UnassociatedElasticIp => NetworkingComponent::PublicIpv4,
        CheckId::NatWithoutRouteReferences => NetworkingComponent::NatGateway,
    }
}

fn map_unpriced(reason: IndexedUnpricedReason) -> UnpricedReason {
    [
        (IndexedUnpricedReason::SkuAbsent, UnpricedReason::SkuAbsent),
        (
            IndexedUnpricedReason::UnknownDimension,
            UnpricedReason::UnknownDimension,
        ),
        (
            IndexedUnpricedReason::TermAbsent,
            UnpricedReason::TermAbsent,
        ),
        (
            IndexedUnpricedReason::CurrencyAbsent,
            UnpricedReason::CurrencyAbsent,
        ),
        (
            IndexedUnpricedReason::EffectiveDateAbsent,
            UnpricedReason::EffectiveDateAbsent,
        ),
        (
            IndexedUnpricedReason::TierAbsent,
            UnpricedReason::TierAbsent,
        ),
        (
            IndexedUnpricedReason::NoMatchingRate,
            UnpricedReason::NoMatchingRate,
        ),
        (
            IndexedUnpricedReason::AmbiguousSku,
            UnpricedReason::AmbiguousSku,
        ),
        (
            IndexedUnpricedReason::AmbiguousDimension,
            UnpricedReason::AmbiguousDimension,
        ),
        (
            IndexedUnpricedReason::AmbiguousRate,
            UnpricedReason::AmbiguousRate,
        ),
        (
            IndexedUnpricedReason::UnmatchedDimensions,
            UnpricedReason::UnmatchedDimensions,
        ),
    ]
    .into_iter()
    .find_map(|(known, mapped)| (known == reason).then_some(mapped))
    .unwrap_or(UnpricedReason::UnrecognizedPriceReason)
}

pub fn assess_deployed(
    index: &PriceIndex,
    input: DeployedNetwork<'_>,
) -> Result<Decision, NetworkConsumerError> {
    assess_deployed_inner(index, input, false)
}

pub fn assess_deployed_with_inventory(
    index: &PriceIndex,
    catalog: &RuntimeCatalog<'_>,
    inventory: &CompleteInventory<'_>,
    input: DeployedNetwork<'_>,
) -> Result<Decision, NetworkConsumerError> {
    if input.check != CheckId::NatWithoutRouteReferences {
        return assess_deployed_inner(index, input, false);
    }
    let Some(route_references) =
        complete_nat_route_references(catalog, inventory, input.networking.resource)
    else {
        let evidence = Evidence {
            dependency_scope: Some(super::decision::DependencyScope::Partial),
            ..input.evidence
        };
        return Ok(classify(input.check, evidence, PriceEvidence::Missing));
    };
    let input = DeployedNetwork {
        evidence: Evidence {
            route_references: Some(route_references),
            dependency_scope: Some(super::decision::DependencyScope::Complete),
            ..input.evidence
        },
        ..input
    };
    assess_deployed_inner(index, input, true)
}

fn complete_nat_route_references(
    catalog: &RuntimeCatalog<'_>,
    inventory: &CompleteInventory<'_>,
    nat: &ResourceKey,
) -> Option<u64> {
    if !inventory.catalog_matches(catalog) || inventory.live_observation(nat).is_none() {
        return None;
    }
    let route_table_kind = Kind::parse("AWS::EC2::RouteTable").ok()?;
    if !inventory.has_complete_enumeration(&nat.account, &nat.region, &route_table_kind) {
        return None;
    }
    let fields = RouteTableFields::resolve(catalog.catalog()).ok()?;
    let mut row_budget = crate::maps::vpc::MAX_ROUTE_ROWS;
    let mut references = 0u64;
    for observation in inventory.live_observations().filter(|observation| {
        observation.key().kind == route_table_kind
            && observation.key().account == nat.account
            && observation.key().region == nat.region
    }) {
        let vpc_id = fields.route_table_vpc_id(observation).ok()??;
        let (_, routes, status) = fields.parse(observation, vpc_id, &mut row_budget);
        if routes != RouteCollection::Present {
            return None;
        }
        let RouteFactStatus::Observed { routes, .. } = status else {
            return None;
        };
        for route in routes.iter() {
            if route.target_kind == "nat-gateway" && route.target_id == nat.id.as_str() {
                references = references.checked_add(1)?;
            }
        }
    }
    Some(references)
}

fn assess_deployed_inner(
    index: &PriceIndex,
    input: DeployedNetwork<'_>,
    inventory_bound: bool,
) -> Result<Decision, NetworkConsumerError> {
    if input.evidence.subject.is_none() {
        return Ok(Decision::Unknown {
            check: input.check,
            reason: UnknownReason::MissingSubject,
        });
    }
    let resource_identity = input.networking.resource.digest();
    if input.subject_id != stable_resource_subject_id(input.networking.resource)
        || input.evidence.subject != Some(input.subject_id)
        || input.subject_resource != input.networking.resource
        || input.evidence.resource_identity != Some(*resource_identity.as_bytes())
    {
        return Ok(Decision::Unknown {
            check: input.check,
            reason: UnknownReason::SubjectMismatch,
        });
    }
    let preflight = classify(input.check, input.evidence, PriceEvidence::Missing);
    match preflight {
        Decision::Unknown { .. } | Decision::NoMatch | Decision::Protected { .. } => {
            return Ok(preflight);
        }
        Decision::NotAssessed { .. }
        | Decision::BelowThreshold { .. }
        | Decision::Priced { .. } => {}
    }
    if input.check == CheckId::NatWithoutRouteReferences && !inventory_bound {
        return Ok(Decision::Unknown {
            check: input.check,
            reason: UnknownReason::MissingDependencyScope,
        });
    }
    if let Some(decision) = price_instant_error(
        input.check,
        input.evidence.interval,
        input.evidence.observed_at_ms,
        instant_epoch_millis(input.networking.at),
    ) {
        return Ok(decision);
    }
    let component = component_for(input.check);
    let price = resolve_networking_price(index, input.networking)?;
    let charge = price
        .charges()
        .iter()
        .find(|charge| charge.component() == component)
        .copied()
        .ok_or(NetworkConsumerError::MissingCharge)?;
    let evidence = match charge {
        ComponentCharge::Priced(priced) => PriceEvidence::Priced(PriceObservation {
            check: input.check,
            subject: input.evidence.subject,
            interval: input.evidence.interval,
            quantity: Some(priced.billed_hours().scaled_units()),
            unit: Some(Unit::Hours),
            source: input.price_source,
            provenance: input.price_provenance,
            currency: if priced.amount().currency() == Currency::USD {
                CurrencyCode::Usd
            } else {
                CurrencyCode::Other
            },
            amount: priced.amount().scaled_units(),
        }),
        ComponentCharge::Unpriced { reason, .. } => PriceEvidence::Unpriced(map_unpriced(reason)),
    };
    Ok(classify(input.check, input.evidence, evidence))
}

fn amount_text(amount: i128) -> Result<String, NetworkReportError> {
    if amount <= 0 {
        return Err(NetworkReportError::AmountNotRepresentable);
    }
    let whole = amount / 10_000_000_000;
    let fraction = u64::try_from(amount % 10_000_000_000)
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    let mut digits = 1usize;
    let mut rest = whole / 10;
    while rest > 0 {
        digits = digits
            .checked_add(1)
            .ok_or(NetworkReportError::AmountNotRepresentable)?;
        rest /= 10;
    }
    let capacity = digits
        .checked_add(11)
        .ok_or(NetworkReportError::AmountNotRepresentable)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    use std::fmt::Write;
    write!(text, "{whole}.{fraction:010}")
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    crate::report::csv::savings::SavingsAmount::new(&text)
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    Ok(text)
}

fn current_finding_for<'view, 'data: 'view>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    check: CheckId,
    interval: super::Interval,
    resource: &ResourceKey,
) -> Result<FindingView<'view>, NetworkReportError> {
    let observed_at_ms =
        u64::try_from(interval.end_ms).map_err(|_| NetworkReportError::MissingCurrentFinding)?;
    let mut matched = None;
    for (ordinal, finding) in view.findings().enumerate() {
        if finding.resource() != resource
            || finding.finding().rule_id() != super::stable_id(check).as_bytes()
            || finding.finding().subject_key() != resource.id.as_str().as_bytes()
            || finding.finding().envelope().observed_at_ms() != observed_at_ms
        {
            continue;
        }
        let report_local_id =
            u32::try_from(ordinal).map_err(|_| NetworkReportError::MissingCurrentFinding)?;
        if !safe_report.finding_matches(
            report_local_id,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        ) {
            continue;
        }
        if matched.is_some() {
            return Err(NetworkReportError::AmbiguousCurrentFinding);
        }
        matched = Some(finding);
    }
    matched.ok_or(NetworkReportError::MissingCurrentFinding)
}

fn encode_prepared<'a, 'data: 'a>(
    inputs: &'a [DeployedNetwork<'_>],
    view: &'a AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    prepared: &'a [(CheckId, u64, super::Interval, String)],
) -> Result<String, NetworkReportError> {
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(prepared.len())
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    for (check, subject, interval, amount) in prepared {
        let input = inputs
            .iter()
            .find(|input| input.check == *check && input.subject_id == *subject)
            .ok_or(NetworkReportError::MissingCurrentFinding)?;
        let finding = current_finding_for(
            view,
            safe_report,
            *check,
            *interval,
            input.networking.resource,
        )?;
        recommendations.push(SavingsRecommendationInput::new(
            finding,
            Some(amount),
            "USD",
            BillingPeriod::Hourly,
        )?);
    }
    encode_savings_csv(view, safe_report, &recommendations).map_err(Into::into)
}

pub fn assess_report_batch<'view, 'data: 'view>(
    index: &PriceIndex,
    inputs: &[DeployedNetwork<'_>],
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
) -> Result<NetworkSavingsReport, NetworkReportError> {
    assess_report_batch_from_decisions(inputs, view, safe_report, assess_batch(index, inputs)?)
}

pub fn assess_report_batch_with_inventory<'view, 'data: 'view>(
    index: &PriceIndex,
    catalog: &RuntimeCatalog<'_>,
    inventory: &CompleteInventory<'_>,
    inputs: &[DeployedNetwork<'_>],
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
) -> Result<NetworkSavingsReport, NetworkReportError> {
    assess_report_batch_from_decisions(
        inputs,
        view,
        safe_report,
        assess_batch_with_inventory(index, catalog, inventory, inputs)?,
    )
}

fn assess_report_batch_from_decisions<'view, 'data: 'view>(
    inputs: &[DeployedNetwork<'_>],
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    decisions: Vec<Decision>,
) -> Result<NetworkSavingsReport, NetworkReportError> {
    let mut prepared: Vec<(CheckId, u64, super::Interval, String)> = Vec::new();
    prepared
        .try_reserve_exact(decisions.len())
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    for decision in &decisions {
        let Decision::Priced {
            evidence,
            component,
        } = decision
        else {
            continue;
        };
        prepared.push((
            evidence.check,
            evidence.subject,
            evidence.interval,
            amount_text(component.amount)?,
        ));
    }
    let savings_csv = encode_prepared(inputs, view, safe_report, &prepared)?;
    Ok(NetworkSavingsReport {
        decisions,
        savings_csv,
    })
}

fn check_rank(check: CheckId) -> u8 {
    match check {
        CheckId::UnassociatedElasticIp => 0,
        CheckId::NatWithoutRouteReferences => 1,
    }
}

pub fn assess_batch(
    index: &PriceIndex,
    inputs: &[DeployedNetwork<'_>],
) -> Result<Vec<Decision>, NetworkConsumerError> {
    assess_batch_inner(inputs, |input| assess_deployed(index, input))
}

pub fn assess_batch_with_inventory(
    index: &PriceIndex,
    catalog: &RuntimeCatalog<'_>,
    inventory: &CompleteInventory<'_>,
    inputs: &[DeployedNetwork<'_>],
) -> Result<Vec<Decision>, NetworkConsumerError> {
    assess_batch_inner(inputs, |input| {
        assess_deployed_with_inventory(index, catalog, inventory, input)
    })
}

fn assess_batch_inner(
    inputs: &[DeployedNetwork<'_>],
    mut assess: impl FnMut(DeployedNetwork<'_>) -> Result<Decision, NetworkConsumerError>,
) -> Result<Vec<Decision>, NetworkConsumerError> {
    if inputs.len() > MAX_BATCH_INPUTS {
        return Err(NetworkConsumerError::TooManyInputs);
    }
    let mut keyed: Vec<(u64, CheckId, Decision)> = Vec::new();
    keyed
        .try_reserve_exact(inputs.len())
        .map_err(|_| NetworkConsumerError::Allocation)?;
    for input in inputs {
        let decision = assess(*input)?;
        let key = (input.subject_id, input.check);
        if let Some(existing) = keyed
            .iter_mut()
            .find(|(subject, check, _)| (*subject, *check) == key)
        {
            if existing.2 != decision {
                return Err(NetworkConsumerError::ConflictingEvidence {
                    subject: key.0,
                    check: key.1,
                });
            }
            continue;
        }
        keyed.push((key.0, key.1, decision));
    }
    keyed.sort_by_key(|(subject, check, _)| (*subject, check_rank(*check)));
    Ok(keyed
        .into_iter()
        .filter(|(_, _, decision)| !matches!(decision, Decision::NoMatch))
        .map(|(_, _, decision)| decision)
        .collect())
}
