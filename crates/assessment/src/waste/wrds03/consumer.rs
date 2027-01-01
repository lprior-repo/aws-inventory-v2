use super::{CheckId, Classification, ComponentCost, NotAssessedReason, RdsEvidence, rds_policy};
use crate::evidence::fact::{EvidenceReference, StableId};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use crate::waste::live_consumer::{self, format_priced_amount};
use inventory_core::inventory::ResourceKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PricingBinding {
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
    scaled_units_per_month: i128,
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
    #[must_use]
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
        hash_option_i128(&mut hash, self.proxy_capacity_units.as_ref());
        hash_option_i128(&mut hash, self.observed_needed_capacity_units.as_ref());
        hash_option_i128(&mut hash, self.proxy_p95_connections.as_ref());
        hash_option_i128(&mut hash, self.connection_count.as_ref());
        hash_option_i128(&mut hash, self.query_count_per_day.as_ref());
        match self.cluster_running {
            None => hash.update(&[0]),
            Some(running) => hash.update(&[1, u8::from(running)]),
        };
        match self.standby_present {
            None => hash.update(&[0]),
            Some(standby) => hash.update(&[1, u8::from(standby)]),
        };
        hash_option_i128(&mut hash, self.lookback_hours.as_ref());
        hash_option_i128(&mut hash, self.backup_retention_days.as_ref());
        match self.deletion_protection {
            None => hash.update(&[0]),
            Some(value) => hash.update(&[1, u8::from(value)]),
        };
        EvidenceReference::from_bytes(*hash.finalize().as_bytes())
    }
}

fn hash_option_i128(hash: &mut blake3::Hasher, value: Option<&i128>) {
    match value {
        None => hash.update(&[0]),
        Some(present_value) => {
            hash.update(&[1]);
            hash.update(&present_value.to_le_bytes())
        }
    };
}
impl RdsInput {
    fn observation_matches_finding(&self, finding: &FindingView<'_>) -> bool {
        finding_matches_binding(self.check, &self.binding, finding)
            && self.binding.evidence_reference
                == self
                    .evidence
                    .evidence_reference(self.check, &self.binding.resource)
    }

    pub fn with_managed_db_price(
        mut self,
        price: crate::prices::p07::ManagedDbPrice<'_>,
        finding: FindingView<'_>,
    ) -> Result<Self, RdsPricingError> {
        if !self.observation_matches_finding(&finding) {
            return Err(RdsPricingError::InvalidFinding);
        }
        self.cost = cost_from_managed_db_price(self.check, &self.binding, &price, &finding)?;
        Ok(self)
    }

    pub fn with_proxy_item_price(
        mut self,
        price: crate::prices::quote::PricedItemRate<'_, '_>,
        finding: FindingView<'_>,
    ) -> Result<Self, RdsPricingError> {
        if !self.observation_matches_finding(&finding) {
            return Err(RdsPricingError::InvalidFinding);
        }
        self.cost = cost_from_proxy_item_price(self.check, &self.binding, &price, &finding)?;
        Ok(self)
    }
}

fn finding_matches_binding(
    check: CheckId,
    binding: &RdsBinding,
    finding: &FindingView<'_>,
) -> bool {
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
    price: &crate::prices::quote::PricedItemRate<'_, '_>,
    finding: &FindingView<'_>,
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
        || !super::flux_core::exact_usd_micros_scale(price.priced().amount().scaled_units())
    {
        return Err(RdsPricingError::InexactMonthlyCost);
    }
    let monthly_hours = crate::prices::p01::UsageQuantity::new(
        Unit::Hours,
        crate::prices::p01::DecimalScaled::parse("720")
            .map_err(|_| RdsPricingError::WrongPeriod)?,
    )
    .map_err(|_| RdsPricingError::WrongPeriod)?;
    let expected_monthly = crate::prices::p01::price_quantity(rate, monthly_hours)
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
    let scaled_units = price.priced().amount().scaled_units();
    let monthly_micros = super::flux_core::scaled_usd_to_micros(scaled_units)
        .ok_or(RdsPricingError::InexactMonthlyCost)?;
    Ok(ComponentCost {
        usd_micros_per_month: Some(monthly_micros),
        scaled_units_per_month: Some(scaled_units),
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
            scaled_units_per_month: scaled_units,
        }),
    })
}

fn date_is_current_for_finding(
    finding: &FindingView<'_>,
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
    _price: &crate::prices::p07::ManagedDbPrice<'_>,
    finding: &FindingView<'_>,
) -> Result<ComponentCost, RdsPricingError> {
    if check != CheckId::IdleAuroraCluster {
        return Err(RdsPricingError::UnsupportedCheck);
    }
    if !finding_matches_binding(check, binding, finding) {
        return Err(RdsPricingError::InvalidFinding);
    }
    Err(RdsPricingError::IncompleteClusterPricingScope)
}

fn pricing_binding_matches(cost: &ComponentCost, result: &RdsResult) -> bool {
    let Some(binding) = &cost.pricing_binding else {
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
        && binding.scaled_units_per_month == cost.scaled_units_per_month.unwrap_or(-1)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsInput {
    pub binding: RdsBinding,
    pub check: CheckId,
    pub evidence: RdsEvidence,
    pub cost: ComponentCost,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsResult {
    binding: RdsBinding,
    check: CheckId,
    evidence: RdsEvidence,
    classification: Classification,
}

impl RdsResult {
    read_fields! {
        borrow binding: &RdsBinding;
        value check: CheckId;
    }

    #[must_use]
    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    #[must_use]
    pub fn subject_id(&self) -> &str {
        self.binding.resource.id.as_str()
    }

    read_fields! {
        value evidence: RdsEvidence;
        value classification: Classification;
    }

    #[must_use]
    pub fn policy(&self) -> &'static super::RdsPolicy {
        rds_policy(self.check)
    }

    #[must_use]
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.classification {
            Classification::Priced { monthly_savings } if monthly_savings > 0 => {
                Some(monthly_savings)
            }
            Classification::Priced { .. }
            | Classification::BelowThreshold { .. }
            | Classification::NotAssessed(_)
            | Classification::NotEligible => None,
        }
    }

    #[must_use]
    pub fn unpriced_reason(&self) -> Option<NotAssessedReason> {
        match self.classification {
            Classification::NotAssessed(reason) => Some(reason),
            Classification::Priced { .. }
            | Classification::BelowThreshold { .. }
            | Classification::NotEligible => None,
        }
    }

    #[must_use]
    pub fn remediation(&self) -> Option<&'static str> {
        match self.classification {
            Classification::Priced { .. } => Some(self.policy().remediation),
            Classification::BelowThreshold { .. }
            | Classification::NotAssessed(_)
            | Classification::NotEligible => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsAssessment {
    items: Vec<RdsResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<RdsResult>,
}

impl RdsAssessment {
    read_fields! {
        borrow items: &[RdsResult];
        borrow publication: &[RdsResult];
        value priced_total_monthly_savings: i128;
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

fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &RdsResult,
) -> Option<FindingView<'view>> {
    live_consumer::unique_current_finding(
        view,
        result.binding.source.as_bytes(),
        |section, finding| {
            section.status() == crate::evidence::view::SectionStatus::Complete
                && section.coverage_complete()
                && section.resource_coverage().iter().any(|coverage| {
                    coverage.resource() == finding.resource()
                        && coverage.eligibility() == crate::evidence::fact::Eligibility::Eligible
                        && coverage.observed()
                        && coverage.evidence_source() == result.binding.source.as_bytes()
                })
                && result_evidence_matches(result, finding)
        },
    )
}

enum BindingState<'a> {
    Unbound(&'a RdsInput),
    Accepted(&'a RdsInput),
    Conflicted,
}

fn merge_observation<'a>(
    existing: &mut RdsResult,
    state: &mut BindingState<'a>,
    next: RdsResult,
    incoming: BindingState<'a>,
) {
    let input = match incoming {
        BindingState::Unbound(_) => return,
        BindingState::Accepted(input) => input,
        BindingState::Conflicted => return,
    };
    match state {
        BindingState::Unbound(_) => {
            *existing = next;
            *state = BindingState::Accepted(input);
        }
        BindingState::Accepted(previous)
            if existing.binding.evidence_reference != next.binding.evidence_reference
                || existing.binding.period != next.binding.period
                || existing.evidence != next.evidence
                || existing.classification != next.classification
                || previous.cost != input.cost =>
        {
            existing.classification =
                Classification::NotAssessed(NotAssessedReason::InvalidBinding);
            *state = BindingState::Conflicted;
        }
        BindingState::Accepted(_) | BindingState::Conflicted => {}
    }
}

fn classify_observation<'a>(
    view: &AssessmentView<'_>,
    input: &'a RdsInput,
) -> (RdsResult, BindingState<'a>) {
    let mut result = RdsResult {
        binding: input.binding.clone(),
        check: input.check,
        evidence: input.evidence,
        classification: Classification::NotAssessed(NotAssessedReason::InvalidBinding),
    };
    if finding_for_result(view, &result).is_none() {
        return (result, BindingState::Unbound(input));
    }
    result.classification = super::classify_bound(input.check, input.evidence, input.cost, true);
    if input.check == CheckId::OverprovisionedProxyCapacity
        && input.cost.scaled_units_per_month.is_some()
        && !pricing_binding_matches(&input.cost, &result)
    {
        if matches!(
            result.classification,
            Classification::Priced { .. } | Classification::BelowThreshold { .. }
        ) {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        return (result, BindingState::Unbound(input));
    }
    (result, BindingState::Accepted(input))
}

#[must_use]
pub fn classify_batch(view: &AssessmentView<'_>, inputs: &[RdsInput]) -> Vec<RdsResult> {
    crate::waste::bindings::fold_bindings(
        inputs,
        |input| (&input.binding.resource, input.check.as_str()),
        |input| classify_observation(view, input),
        |existing, state, input| {
            if matches!(state, BindingState::Conflicted)
                || matches!(state, BindingState::Unbound(previous) | BindingState::Accepted(previous) if *previous == input)
            {
                return;
            }
            let (next, incoming) = classify_observation(view, input);
            merge_observation(existing, state, next, incoming);
        },
    )
}

#[must_use]
pub fn assess_rds(view: &AssessmentView<'_>, inputs: &[RdsInput]) -> RdsAssessment {
    let mut items = classify_batch(view, inputs);
    let mut priced_total_monthly_savings = 0_i128;
    let mut publication = Vec::new();
    let mut overflowed = false;
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            match priced_total_monthly_savings.checked_add(monthly_savings) {
                Some(total) if !overflowed => {
                    priced_total_monthly_savings = total;
                    publication.push(item.clone());
                }
                _ => overflowed = true,
            }
        }
    }
    if overflowed {
        priced_total_monthly_savings = 0;
        publication.clear();
        for item in &mut items {
            if matches!(item.classification, Classification::Priced { .. }) {
                item.classification =
                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            }
        }
    }
    RdsAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    check: CheckId,
    finding: FindingView<'view>,
    outcome: SavingsOutcome,
}

pub type SavingsOutcome = live_consumer::SavingsOutcome<NotAssessedReason>;

live_consumer::impl_outcome_from_classification!(Classification, SavingsOutcome);

live_consumer::impl_savings_recommendation_accessors!(SavingsRecommendation);

impl<'view> SavingsRecommendation<'view> {
    #[must_use]
    pub fn outcome(&self) -> SavingsOutcome {
        self.outcome
    }

    #[must_use]
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        live_consumer::priced_micros(&self.outcome)
    }
}

#[must_use]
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

#[must_use]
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

live_consumer::impl_savings_input!(RdsAssessment);
