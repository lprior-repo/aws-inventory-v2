//! Public, evidence-bound consuming boundary for the RDS waste slice.
//!
//! The pure classifier remains independent of the inventory view. This module
//! joins each input to the exact current `FindingView` before deriving any
//! publication or savings projection. Duplicate rows retain the first authentic
//! observation; an invalid duplicate cannot suppress a later authentic one, so
//! recovery cannot leave a stale rejected result behind.

use super::{CheckId, Classification, ComponentCost, NotAssessedReason, RdsEvidence, rds_policy};
use crate::evidence::fact::{EvidenceReference, StableId};
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use inventory_core::inventory::ResourceKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PricingBinding {
    resource_digest: [u8; 32],
    stable_id: [u8; 32],
    evidence_reference: [u8; 32],
    period: u64,
    source_region_digest: [u8; 32],
    source_date: crate::prices::p01::PriceDate,
    rate_date: crate::prices::p01::PriceDate,
    source_sha256: [u8; 32],
    sku_digest: [u8; 32],
    usd_micros_per_month: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RdsPricingError {
    UnsupportedCheck,
    InvalidFinding,
    WrongRegion,
    WrongCurrency,
    WrongProduct,
    WrongPeriod,
    StalePrice,
    InexactMonthlyCost,
    IncompleteClusterPricingScope,
}

impl RdsEvidence {
    /// Fingerprint the measurements together with the check and deployed
    /// resource. The finding's selected evidence reference must carry this
    /// value before the measurements can participate in a decision.
    pub fn evidence_reference(self, check: CheckId, resource: &ResourceKey) -> EvidenceReference {
        let mut hash =
            blake3::Hasher::new_derive_key("aws-inventory-v2 RDS measurement observation v1");
        hash.update(&resource.digest().as_bytes()[..]);
        hash.update(&[match check {
            CheckId::OverprovisionedProxyCapacity => 0,
            CheckId::IdleAuroraCluster => 1,
        }]);
        hash.update(&[match self.kind {
            super::EligibleKind::RdsProxy => 0,
            super::EligibleKind::AuroraCluster => 1,
        }]);
        hash_option_i128(&mut hash, self.proxy_capacity_units);
        hash_option_i128(&mut hash, self.observed_needed_capacity_units);
        hash_option_i128(&mut hash, self.connection_count);
        hash_option_i128(&mut hash, self.lookback_hours);
        hash_option_i128(&mut hash, self.backup_retention_days);
        match self.deletion_protection {
            None => hash.update(&[0]),
            Some(value) => hash.update(&[1, u8::from(value)]),
        };
        EvidenceReference::from_bytes(*hash.finalize().as_bytes())
    }
}

fn hash_option_i128(hash: &mut blake3::Hasher, value: Option<i128>) {
    match value {
        None => hash.update(&[0]),
        Some(value) => {
            hash.update(&[1]);
            hash.update(&value.to_le_bytes())
        }
    };
}
impl RdsInput {
    fn observation_matches_finding(&self, finding: FindingView<'_>) -> bool {
        finding_matches_binding(self.check, &self.binding, finding)
            && self.binding.evidence_reference
                == self
                    .evidence
                    .evidence_reference(self.check, &self.binding.resource)
    }

    /// Reject a single managed-DB instance quote: it does not establish the
    /// complete monthly cost of every instance in the Aurora cluster.
    pub fn with_managed_db_price(
        mut self,
        price: crate::prices::p07::ManagedDbPrice<'_>,
        finding: FindingView<'_>,
    ) -> Result<Self, RdsPricingError> {
        if !self.observation_matches_finding(finding) {
            return Err(RdsPricingError::InvalidFinding);
        }
        self.cost = cost_from_managed_db_price(self.check, &self.binding, price, finding)?;
        Ok(self)
    }

    /// Bind the proxy's monthly per-capacity-unit cost to its current finding
    /// from an exact, resolved AWS item-price quote.
    pub fn with_proxy_item_price(
        mut self,
        price: crate::prices::quote::PricedItemRate<'_, '_>,
        finding: FindingView<'_>,
    ) -> Result<Self, RdsPricingError> {
        if !self.observation_matches_finding(finding) {
            return Err(RdsPricingError::InvalidFinding);
        }
        self.cost = cost_from_proxy_item_price(self.check, &self.binding, price, finding)?;
        Ok(self)
    }
}

fn finding_matches_binding(check: CheckId, binding: &RdsBinding, finding: FindingView<'_>) -> bool {
    finding.finding().rule_id() == check.finding_rule_id()
        && finding.resource() == &binding.resource
        && finding.finding().subject_key() == binding.resource.id.as_str().as_bytes()
        && finding.finding().evidence_source() == binding.source.as_bytes()
        && finding.stable_id() == binding.stable_id
        && finding.finding().selected_provenance().evidence_reference()
            == binding.evidence_reference
        && finding.finding().period() == binding.period
        && eligible_resource_kind(check, finding.resource().kind.as_str())
}

fn cost_from_proxy_item_price(
    check: CheckId,
    binding: &RdsBinding,
    price: crate::prices::quote::PricedItemRate<'_, '_>,
    finding: FindingView<'_>,
) -> Result<ComponentCost, RdsPricingError> {
    use crate::prices::p01::{Currency, Unit};
    if check != CheckId::OverprovisionedProxyCapacity {
        return Err(RdsPricingError::UnsupportedCheck);
    }
    if !finding_matches_binding(check, binding, finding) {
        return Err(RdsPricingError::InvalidFinding);
    }
    let source = price.source();
    let offer = price.selected().offer();
    let rate = price
        .selected()
        .rate()
        .as_rate()
        .ok_or(RdsPricingError::WrongProduct)?;
    if source.region() != &binding.resource.region {
        return Err(RdsPricingError::WrongRegion);
    }
    if source.partition() != inventory_fleet_core::Partition::Aws {
        return Err(RdsPricingError::WrongProduct);
    }
    if rate.amount().currency() != Currency::USD || rate.unit() != Unit::Hours {
        return Err(RdsPricingError::WrongCurrency);
    }
    let dimensions = offer.dimensions();
    if offer.product_family() != Some("Database Proxy")
        || !dimensions
            .iter()
            .any(|(key, value)| key == "servicecode" && value == "AmazonRDS")
        || !dimensions
            .iter()
            .any(|(key, value)| key == "regionCode" && value == binding.resource.region.as_str())
    {
        return Err(RdsPricingError::WrongProduct);
    }
    if price.priced().amount().currency() != Currency::USD
        || price.priced().unit() != Unit::Hours
        || !super::flux_core::exact_usd_micros_scale(
            price.priced().amount().scaled_units(),
        )
    {
        return Err(RdsPricingError::InexactMonthlyCost);
    }
    let monthly_hours = crate::prices::p01::UsageQuantity::new(
        Unit::Hours,
        crate::prices::p01::DecimalScaled::parse("720")
            .map_err(|_| RdsPricingError::WrongPeriod)?,
    )
    .map_err(|_| RdsPricingError::WrongPeriod)?;
    let expected_monthly = crate::prices::p01::price_quantity(*rate, monthly_hours)
        .map_err(|_| RdsPricingError::WrongPeriod)?;
    if price.priced().amount() != expected_monthly.amount()
        || price.priced().rate_date() != expected_monthly.rate_date()
    {
        return Err(RdsPricingError::WrongPeriod);
    }
    let rate_date = rate.rate_date();
    let source_date = source.source_date();
    if rate_date > source_date
        || !date_is_current_for_finding(finding, rate_date)
        || !date_is_current_for_finding(finding, source_date)
    {
        return Err(RdsPricingError::StalePrice);
    }
    let monthly_micros = super::flux_core::scaled_usd_to_micros(
        price.priced().amount().scaled_units(),
    )
    .ok_or(RdsPricingError::InexactMonthlyCost)?;
    Ok(ComponentCost {
        usd_micros_per_month: Some(monthly_micros),
        pricing_binding: Some(PricingBinding {
            resource_digest: *binding.resource.digest().as_bytes(),
            stable_id: *binding.stable_id.as_bytes(),
            evidence_reference: *binding.evidence_reference.as_bytes(),
            period: binding.period,
            source_region_digest: *blake3::hash(source.region().as_str().as_bytes()).as_bytes(),
            source_date,
            rate_date,
            source_sha256: *source.source_sha256(),
            sku_digest: *blake3::hash(offer.sku().as_bytes()).as_bytes(),
            usd_micros_per_month: monthly_micros,
        }),
    })
}

fn date_is_current_for_finding(
    finding: FindingView<'_>,
    date: crate::prices::p01::PriceDate,
) -> bool {
    let Ok(timestamp_seconds) =
        i64::try_from(finding.finding().envelope().observed_at_ms() / 1_000)
    else {
        return false;
    };
    let Ok(observed) = time::OffsetDateTime::from_unix_timestamp(timestamp_seconds) else {
        return false;
    };
    let Ok(month) = time::Month::try_from(date.month()) else {
        return false;
    };
    let Ok(effective) = time::Date::from_calendar_date(i32::from(date.year()), month, date.day())
    else {
        return false;
    };
    effective <= observed.date()
}

fn cost_from_managed_db_price(
    check: CheckId,
    binding: &RdsBinding,
    _price: crate::prices::p07::ManagedDbPrice<'_>,
    finding: FindingView<'_>,
) -> Result<ComponentCost, RdsPricingError> {
    if check != CheckId::IdleAuroraCluster {
        return Err(RdsPricingError::UnsupportedCheck);
    }
    if !finding_matches_binding(check, binding, finding) {
        return Err(RdsPricingError::InvalidFinding);
    }
    Err(RdsPricingError::IncompleteClusterPricingScope)
}

fn pricing_binding_matches(cost: ComponentCost, result: &RdsResult) -> bool {
    let Some(binding) = cost.pricing_binding else {
        return false;
    };
    binding.resource_digest == *result.binding.resource.digest().as_bytes()
        && binding.stable_id == *result.binding.stable_id.as_bytes()
        && binding.evidence_reference == *result.binding.evidence_reference.as_bytes()
        && binding.period == result.binding.period
        && binding.source_region_digest
            == *blake3::hash(result.binding.resource.region.as_str().as_bytes()).as_bytes()
        && binding.rate_date <= binding.source_date
        && binding.source_date.year() >= 1970
        && binding.source_sha256 != [0; 32]
        && binding.sku_digest != [0; 32]
        && binding.usd_micros_per_month == cost.usd_micros_per_month.unwrap_or(-1)
}

/// Deployed identity and exact observation scope for one RDS input row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

/// One bound subject/check input row. `cost` is the resolved monthly component
/// cost: per excess capacity unit for a proxy, and per whole cluster for idle
/// Aurora. `None` means pricing was not assessed, never zero savings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsInput {
    pub binding: RdsBinding,
    pub check: CheckId,
    pub evidence: RdsEvidence,
    pub cost: ComponentCost,
}

/// One assessed subject/check result. Its state is private so callers cannot
/// mint a successful result and present it as an authentic assessment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsResult {
    binding: RdsBinding,
    check: CheckId,
    evidence: RdsEvidence,
    classification: Classification,
}

impl RdsResult {
    pub fn binding(&self) -> &RdsBinding {
        &self.binding
    }

    pub fn check(&self) -> CheckId {
        self.check
    }

    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    pub fn subject_id(&self) -> &str {
        self.binding.resource.id.as_str()
    }

    pub fn evidence(&self) -> RdsEvidence {
        self.evidence
    }

    pub fn classification(&self) -> Classification {
        self.classification
    }

    pub fn policy(&self) -> &'static super::RdsPolicy {
        rds_policy(self.check)
    }

    /// Positive proven monthly savings only; all other outcomes return `None`.
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.classification {
            Classification::Priced { monthly_savings } if monthly_savings > 0 => {
                Some(monthly_savings)
            }
            _ => None,
        }
    }

    pub fn unpriced_reason(&self) -> Option<NotAssessedReason> {
        match self.classification {
            Classification::NotAssessed(reason) => Some(reason),
            _ => None,
        }
    }

    /// Cleanup guidance is exposed only for an authentic priced result.
    /// Protection, retention, missing evidence and counterexamples therefore
    /// cannot acquire cleanup guidance through this projection.
    pub fn remediation(&self) -> Option<&'static str> {
        match self.classification {
            Classification::Priced { .. } => Some(self.policy().remediation),
            _ => None,
        }
    }
}

/// Authentic assessment output. Only priced items enter `publication`; all
/// items, including explicit unpriced reasons, remain available for review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsAssessment {
    items: Vec<RdsResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<RdsResult>,
}

impl RdsAssessment {
    pub fn items(&self) -> &[RdsResult] {
        &self.items
    }

    pub fn publication(&self) -> &[RdsResult] {
        &self.publication
    }

    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }
}

fn eligible_resource_kind(check: CheckId, actual: &str) -> bool {
    let expected = match check {
        CheckId::OverprovisionedProxyCapacity => "AWS::RDS::DBProxy",
        CheckId::IdleAuroraCluster => "AWS::RDS::DBCluster",
    };
    actual.eq_ignore_ascii_case(expected)
}

fn result_identity_matches(result: &RdsResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.finding_rule_id()
        && &result.binding.resource == finding.resource()
        && result.binding.resource.id.as_str().as_bytes() == finding.finding().subject_key()
        && result.binding.source.as_bytes() == finding.finding().evidence_source()
        && result.binding.stable_id == finding.stable_id()
        && eligible_resource_kind(result.check, finding.resource().kind.as_str())
}

fn result_evidence_matches(result: &RdsResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding)
        && result.binding.evidence_reference
            == finding.finding().selected_provenance().evidence_reference()
        && result.binding.evidence_reference
            == result
                .evidence
                .evidence_reference(result.check, &result.binding.resource)
        && result.binding.period == finding.finding().period()
}

fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|historical| historical.finding() == finding.finding())
}

fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &RdsResult,
) -> Option<FindingView<'view>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_evidence_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(finding)
}

/// Evaluate each input against the authoritative current view before
/// deduplicating by subject and check. A malformed or mismatched measurement
/// fingerprint is invalid, even when identity and pricing provenance match. The
/// first authentic observation wins; an invalid duplicate cannot suppress it.
/// Conflicting current observations for one subject/check are rejected.
pub fn classify_batch(view: &AssessmentView<'_>, inputs: &[RdsInput]) -> Vec<RdsResult> {
    let mut results: Vec<RdsResult> = Vec::new();
    let mut binding_validity: Vec<bool> = Vec::new();
    let mut conflicting_observations: Vec<bool> = Vec::new();
    let mut accepted_costs: Vec<ComponentCost> = Vec::new();
    for input in inputs {
        let mut result = RdsResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: Classification::NotAssessed(NotAssessedReason::InvalidBinding),
        };
        let finding = finding_for_result(view, &result);
        let observation_valid = finding.is_some()
            && result.binding.evidence_reference
                == result
                    .evidence
                    .evidence_reference(result.check, &result.binding.resource);
        result.classification = super::classify_bound(
            input.check,
            input.evidence,
            input.cost,
            rds_policy(input.check).threshold_usd_micros_per_month,
            observation_valid,
        );
        if !observation_valid {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        } else if input.check == CheckId::OverprovisionedProxyCapacity
            && input.cost.usd_micros_per_month.is_some()
            && !pricing_binding_matches(input.cost, &result)
            && matches!(
                result.classification,
                Classification::Priced { .. } | Classification::BelowThreshold { .. }
            )
        {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        let binding_valid = observation_valid
            && (input.check != CheckId::OverprovisionedProxyCapacity
                || input.cost.usd_micros_per_month.is_none()
                || pricing_binding_matches(input.cost, &result));
        if let Some((existing, existing_valid, conflicted, existing_cost)) = results
            .iter_mut()
            .zip(binding_validity.iter_mut())
            .zip(conflicting_observations.iter_mut())
            .zip(accepted_costs.iter_mut())
            .find_map(|(((existing, valid), conflicted), cost)| {
                (existing.check == input.check
                    && existing.binding.resource == input.binding.resource)
                    .then_some((existing, valid, conflicted, cost))
            })
        {
            if *conflicted {
                continue;
            }
            if binding_valid && !*existing_valid {
                *existing = result;
                *existing_valid = true;
                *existing_cost = input.cost;
            } else if binding_valid
                && *existing_valid
                && (existing.binding.evidence_reference != result.binding.evidence_reference
                    || existing.binding.period != result.binding.period
                    || existing.evidence != result.evidence
                    || existing.classification != result.classification
                    || *existing_cost != input.cost)
            {
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::InvalidBinding);
                *existing_valid = false;
                *conflicted = true;
            }
            continue;
        }
        results.push(result);
        binding_validity.push(binding_valid);
        conflicting_observations.push(false);
        accepted_costs.push(input.cost);
    }
    results
}

/// Consuming boundary: validate deployed identity and observation scope, then
/// publish only authentic, positively priced components.
pub fn assess_rds(view: &AssessmentView<'_>, inputs: &[RdsInput]) -> RdsAssessment {
    let items = classify_batch(view, inputs);
    let mut priced_total_monthly_savings = 0_i128;
    let mut publication = Vec::new();
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            priced_total_monthly_savings =
                priced_total_monthly_savings.saturating_add(monthly_savings);
            publication.push(item.clone());
        }
    }
    RdsAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

/// A recommendation bound to the exact evidence finding for an assessed result.
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    check: CheckId,
    finding: FindingView<'view>,
    outcome: SavingsOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { monthly_savings_micros: i128 },
    NotPriced { reason: NotAssessedReason },
    NotEligible,
    BelowThreshold,
}

fn outcome_from_classification(classification: Classification) -> SavingsOutcome {
    match classification {
        Classification::Priced { monthly_savings } => SavingsOutcome::Priced {
            monthly_savings_micros: monthly_savings,
        },
        Classification::BelowThreshold { .. } => SavingsOutcome::BelowThreshold,
        Classification::NotAssessed(reason) => SavingsOutcome::NotPriced { reason },
        Classification::NotEligible => SavingsOutcome::NotEligible,
    }
}

impl<'view> SavingsRecommendation<'view> {
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    pub fn outcome(&self) -> SavingsOutcome {
        self.outcome
    }

    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced {
                monthly_savings_micros,
            } if monthly_savings_micros > 0 => Some(monthly_savings_micros),
            _ => None,
        }
    }
}

/// Join assessed results to current findings. Priced and evidence-unavailable
/// outcomes retain their ID/evidence and explicit reason. Below-threshold and
/// active counterexamples are not waste matches and produce no recommendation.
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &RdsAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter(|result| {
            matches!(
                result.classification,
                Classification::Priced { .. } | Classification::NotAssessed(_)
            )
        })
        .filter_map(|result| {
            let finding = finding_for_result(view, result)?;
            Some(SavingsRecommendation {
                check: result.check,
                finding,
                outcome: outcome_from_classification(result.classification),
            })
        })
        .collect()
}

/// Current-only alias for the existing report savings consumer.
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &RdsAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

fn format_priced_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{fraction:06}")
    }
}

fn outcome_amount_text(outcome: SavingsOutcome) -> Result<Option<String>, SavingsInputError> {
    match outcome {
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0 => Err(SavingsInputError::InvalidAmount),
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } => Ok(Some(format_priced_amount(monthly_savings_micros))),
        SavingsOutcome::NotPriced { .. }
        | SavingsOutcome::NotEligible
        | SavingsOutcome::BelowThreshold => Ok(None),
    }
}

/// Re-derive the finding, outcome and amount from the private assessment before
/// passing a row to the existing `report::csv::savings` adapter. Unpriced
/// outcomes return `Ok(None)` and can never become a zero savings row.
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &RdsAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    if matches!(
        recommendation.outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0
    ) {
        return Err(SavingsInputError::InvalidAmount);
    }
    let bound_section = view.sections().iter().find(|section| {
        section
            .findings()
            .iter()
            .any(|finding| finding == &recommendation.finding)
    });
    let Some(bound_section) = bound_section else {
        return Ok(None);
    };
    if is_historical(view, &recommendation.finding)
        || !source_link_matches(
            bound_section,
            &recommendation.finding,
            recommendation.finding.finding().evidence_source(),
        )
    {
        return Ok(None);
    }
    let mut matching_results = assessment.items().iter().filter(|result| {
        result.check == recommendation.check
            && result_evidence_matches(result, &recommendation.finding)
            && source_link_matches(
                bound_section,
                &recommendation.finding,
                result.binding.source.as_bytes(),
            )
    });
    let result = matching_results
        .next()
        .ok_or(SavingsInputError::InvalidAmount)?;
    if matching_results.next().is_some() {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_finding =
        finding_for_result(view, result).ok_or(SavingsInputError::InvalidAmount)?;
    if recommendation.finding != expected_finding {
        return Err(SavingsInputError::InvalidAmount);
    }
    let actual_outcome = outcome_from_classification(result.classification);
    if recommendation.outcome != actual_outcome {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_amount = outcome_amount_text(actual_outcome)?;
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    if expected_amount.is_none() {
        return Ok(None);
    }
    SavingsRecommendationInput::new(expected_finding, amount, currency, billing_period).map(Some)
}
