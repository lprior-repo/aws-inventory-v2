#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wdynamodb02/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExcessReadUnits,
    ExcessWriteUnits,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExcessReadUnits => "wdynamodb02.excess_read_units",
            CheckId::ExcessWriteUnits => "wdynamodb02.excess_write_units",
        }
    }

    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::ExcessReadUnits => ("cloudwatch:GetMetricStatistics", "RCU-hour"),
            CheckId::ExcessWriteUnits => ("cloudwatch:GetMetricStatistics", "WCU-hour"),
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::ExcessReadUnits => b"wdynamodb02.excess_read_units",
            CheckId::ExcessWriteUnits => b"wdynamodb02.excess_write_units",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityDimension {
    Read,
    Write,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbEvidence {
    pub dimension: CapacityDimension,
    pub provisioned_units: Option<i128>,
    pub consumed_units: Option<i128>,
    pub observation_hours: Option<i128>,
    pub lookback_hours: Option<i128>,
    pub on_demand_billing: bool,
    pub deployed_resource_digest: Option<[u8; 32]>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamoDbRates {
    pub usd_micros_per_rcu_hour: Option<i128>,
    pub usd_micros_per_wcu_hour: Option<i128>,
}

#[cfg(any(test, kani))]
impl DynamoDbRates {
    pub const fn resolved(usd_micros_per_unit_hour: i128) -> Self {
        Self::resolved_dimensions(usd_micros_per_unit_hour, usd_micros_per_unit_hour)
    }

    pub const fn resolved_dimensions(read: i128, write: i128) -> Self {
        Self {
            usd_micros_per_rcu_hour: Some(read),
            usd_micros_per_wcu_hour: Some(write),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingProvisionedUnits,
    MissingConsumedUnits,
    MissingObservationHours,
    MissingLookbackHours,
    InvalidQuantity,
    InvalidRate,
    MissingRate,
    MissingDeployedIdentity,
    InvalidBinding,
    ConflictingDuplicate,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
        match value {
            Some(v) => v >= 0,
            None => true,
        }
    }

    pub open spec fn quantities_valid_spec(e: DynamoDbEvidence) -> bool {
        opt_nonneg_spec(e.provisioned_units)
            && opt_nonneg_spec(e.consumed_units)
            && opt_nonneg_spec(e.observation_hours)
            && opt_nonneg_spec(e.lookback_hours)
            && match (e.consumed_units, e.provisioned_units) {
                (Some(consumed), Some(provisioned)) => consumed <= provisioned,
                _ => true,
            }
    }

    pub open spec fn resolved_rate_spec(
        dimension: CapacityDimension,
        rates: DynamoDbRates,
    ) -> Option<i128> {
        let rate = match dimension {
            CapacityDimension::Read => rates.usd_micros_per_rcu_hour,
            CapacityDimension::Write => rates.usd_micros_per_wcu_hour,
        };
        rate
    }

    pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced {
                monthly_savings: cost,
            }
        } else {
            Classification::BelowThreshold { monthly_cost: cost }
        }
    }

    pub open spec fn excess_units_spec(
        provisioned: i128,
        consumed: i128,
    ) -> Option<i128> {
        provisioned.checked_sub(consumed)
    }

    pub open spec fn monthly_excess_unit_hours_spec(excess_units: i128) -> Option<i128> {
        excess_units.checked_mul(730)
    }

    pub open spec fn minimum_lookback_valid_spec(e: DynamoDbEvidence) -> bool {
        match (e.observation_hours, e.lookback_hours) {
            (Some(observed), Some(minimum)) => observed > 0 && minimum > 0 && observed >= minimum,
            _ => true,
        }
    }

    pub open spec fn priced_cost_spec(
        excess_unit_hours: i128,
        rate: i128,
    ) -> Option<i128> {
        excess_unit_hours.checked_mul(rate)
    }

    pub open spec fn classify_dimension_spec(
        e: DynamoDbEvidence,
        rates: DynamoDbRates,
        threshold: i128,
    ) -> Classification {
        if e.on_demand_billing {
            Classification::NotEligible
        } else {
            match e.provisioned_units {
                None => Classification::NotAssessed(
                    NotAssessedReason::MissingProvisionedUnits),
                Some(provisioned) => match e.consumed_units {
                    None => Classification::NotAssessed(
                        NotAssessedReason::MissingConsumedUnits),
                    Some(consumed) => match e.observation_hours {
                        None => Classification::NotAssessed(
                            NotAssessedReason::MissingObservationHours),
                        Some(observation_hours) if observation_hours == 0 =>
                            Classification::NotAssessed(
                                NotAssessedReason::MissingObservationHours),
                        Some(observation_hours) => match e.lookback_hours {
                            None => Classification::NotAssessed(
                                NotAssessedReason::MissingLookbackHours),
                            Some(lookback) if lookback == 0 => Classification::NotAssessed(
                                NotAssessedReason::MissingLookbackHours),
                            Some(lookback) => {
                                if !quantities_valid_spec(e) {
                                    Classification::NotAssessed(
                                        NotAssessedReason::InvalidQuantity)
                                } else if !minimum_lookback_valid_spec(e) {
                                    Classification::NotAssessed(
                                        NotAssessedReason::MissingObservationHours)
                                } else {
                                    match match e.dimension {
                                        CapacityDimension::Read => rates.usd_micros_per_rcu_hour,
                                        CapacityDimension::Write => rates.usd_micros_per_wcu_hour,
                                    } {
                                        None => Classification::NotAssessed(
                                            NotAssessedReason::MissingRate),
                                        Some(rate) if rate < 0 => Classification::NotAssessed(
                                            NotAssessedReason::InvalidRate),
                                        Some(rate) => {
                                            match excess_units_spec(provisioned, consumed) {
                                                None => Classification::NotAssessed(
                                                    NotAssessedReason::ArithmeticOverflow),
                                                Some(excess_units) => {
                                                    match monthly_excess_unit_hours_spec(excess_units)
                                                    {
                                                        None => Classification::NotAssessed(
                                                            NotAssessedReason::ArithmeticOverflow),
                                                        Some(excess_unit_hours) => {
                                                            match priced_cost_spec(
                                                                excess_unit_hours, rate)
                                                            {
                                                                None => Classification::NotAssessed(
                                                                    NotAssessedReason::ArithmeticOverflow),
                                                                Some(cost) => {
                                                                    threshold_classification_spec(
                                                                        cost, threshold)
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        },
                    },
                },
            }
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        e: DynamoDbEvidence,
        rates: DynamoDbRates,
        threshold: i128,
    ) -> Classification {
        if e.deployed_resource_digest.is_none() {
            Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
        } else if dimension_for_check_spec(check) != e.dimension {
            Classification::NotEligible
        } else {
            classify_dimension_spec(e, rates, threshold)
        }
    }

    pub open spec fn dimension_for_check_spec(check: CheckId) -> CapacityDimension {
        match check {
            CheckId::ExcessReadUnits => CapacityDimension::Read,
            CheckId::ExcessWriteUnits => CapacityDimension::Write,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
fn supported_dynamodb_table(resource: &ResourceKey) -> bool {
    resource.kind.as_str() == "AWS::DynamoDB::Table"
}

#[cfg(not(inventory_verus))]
impl DynamoDbBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        supported_dynamodb_table(&self.resource)
            && supported_dynamodb_table(finding.resource())
            && &self.resource == finding.resource()
            && self.resource.id.as_str().as_bytes() == finding.finding().subject_key()
            && self.source.as_bytes() == finding.finding().evidence_source()
            && self.stable_id == finding.stable_id()
    }

    fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
        self.evidence_reference == finding.finding().selected_provenance().evidence_reference()
            && self.period == finding.finding().period()
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbInput {
    pub binding: DynamoDbBinding,
    pub check: CheckId,
    pub evidence: DynamoDbEvidence,
    pub deletion_protected: bool,
    pub point_in_time_recovery_enabled: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbResult {
    pub binding: DynamoDbBinding,
    pub check: CheckId,
    pub evidence: DynamoDbEvidence,
    pub deletion_protected: bool,
    pub point_in_time_recovery_enabled: bool,
    pub classification: Classification,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbRequest {
    pub inputs: Vec<DynamoDbInput>,
    pub rates: DynamoDbRates,
    pub threshold: i128,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbAssessment {
    items: Vec<DynamoDbResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<DynamoDbResult>,
}

#[cfg(not(inventory_verus))]
impl DynamoDbAssessment {
    pub fn items(&self) -> &[DynamoDbResult] {
        &self.items
    }

    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    pub fn publication(&self) -> &[DynamoDbResult] {
        &self.publication
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { monthly_savings_micros: i128 },
    NotPriced { reason: NotAssessedReason },
    NotEligible,
    BelowThreshold,
}

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
impl SavingsRecommendation<'_> {
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced {
                monthly_savings_micros,
            } if monthly_savings_micros > 0 => Some(monthly_savings_micros),
            _ => None,
        }
    }
}

#[cfg(not(inventory_verus))]
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter_map(|result| {
            if matches!(result.classification, Classification::NotEligible) {
                return None;
            }
            let finding = finding_for_result(view, result)?;
            let outcome = if finding_scope_is_known(&finding) {
                outcome_from_classification(result.classification)
            } else {
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::InvalidBinding,
                }
            };
            Some(SavingsRecommendation {
                check: result.check,
                finding,
                outcome,
            })
        })
        .collect()
}

#[cfg(not(inventory_verus))]
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    let micros = recommendation.priced_monthly_savings_micros()?;
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    Some(if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{:06}", fraction)
    })
}

#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &DynamoDbAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    let result = assessment
        .items
        .iter()
        .find(|result| {
            result.check == recommendation.check
                && result_evidence_matches(result, &recommendation.finding)
        })
        .ok_or(SavingsInputError::InvalidAmount)?;
    let expected = outcome_from_classification(result.classification);
    if expected != recommendation.outcome
        || !finding_scope_is_known(&recommendation.finding)
        || finding_for_result(view, result) != Some(recommendation.finding)
    {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_amount = match expected {
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros > 0 => priced_amount_text(recommendation),
        SavingsOutcome::Priced { .. } => return Err(SavingsInputError::InvalidAmount),
        _ => None,
    };
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    if expected_amount.is_none() {
        return Ok(None);
    }
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(SavingsInputError::InvalidAmount);
    }
    SavingsRecommendationInput::new(recommendation.finding, amount, currency, billing_period)
        .map(Some)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
    (cost == 0 && threshold == 0) ==> result == (Classification::BelowThreshold { monthly_cost: 0 }),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let result = if flux_core::cost_meets_threshold(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(cost, threshold)) by {
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, rates, threshold),
))]
pub fn classify(
    check: CheckId,
    e: DynamoDbEvidence,
    rates: DynamoDbRates,
    threshold: i128,
) -> Classification {
    let result = if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if !flux_core::check_dimension_matches(
        matches!(check, CheckId::ExcessReadUnits),
        matches!(e.dimension, CapacityDimension::Read),
    ) {
        Classification::NotEligible
    } else {
        classify_dimension(e, rates, threshold)
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, e, rates, threshold)) by {
            reveal(classify_spec);
            reveal(classify_dimension_spec);
            reveal(dimension_for_check_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: DynamoDbEvidence) -> bool {
    matches!(e.provisioned_units, Some(units) if units < 0)
        || matches!(e.consumed_units, Some(units) if units < 0)
        || matches!(e.observation_hours, Some(hours) if hours < 0)
        || matches!(e.lookback_hours, Some(hours) if hours < 0)
        || matches!(
            (e.consumed_units, e.provisioned_units),
            (Some(consumed), Some(provisioned)) if consumed > provisioned
        )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resolved_rate_spec(dimension, rates),
))]
fn resolved_rate(dimension: CapacityDimension, rates: DynamoDbRates) -> Option<i128> {
    match dimension {
        CapacityDimension::Read => rates.usd_micros_per_rcu_hour,
        CapacityDimension::Write => rates.usd_micros_per_wcu_hour,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_dimension_spec(e, rates, threshold),
))]
fn classify_dimension(
    e: DynamoDbEvidence,
    rates: DynamoDbRates,
    threshold: i128,
) -> Classification {
    let result = if e.on_demand_billing {
        Classification::NotEligible
    } else {
        match e.provisioned_units {
            None => Classification::NotAssessed(NotAssessedReason::MissingProvisionedUnits),
            Some(provisioned) => match e.consumed_units {
                None => Classification::NotAssessed(NotAssessedReason::MissingConsumedUnits),
                Some(consumed) => match e.observation_hours {
                    None => Classification::NotAssessed(NotAssessedReason::MissingObservationHours),
                    Some(0) => {
                        Classification::NotAssessed(NotAssessedReason::MissingObservationHours)
                    }
                    Some(observation_hours) => match e.lookback_hours {
                        None => {
                            Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                        }
                        Some(0) => {
                            Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                        }
                        Some(lookback) => {
                            if quantities_are_invalid(e) {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else if observation_hours < lookback {
                                Classification::NotAssessed(
                                    NotAssessedReason::MissingObservationHours,
                                )
                            } else {
                                match resolved_rate(e.dimension, rates) {
                                    None => {
                                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                                    }
                                    Some(rate) if !flux_core::rate_is_nonnegative(rate) => {
                                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                    }
                                    Some(rate) => match flux_core::checked_monthly_cost(
                                        provisioned,
                                        consumed,
                                        rate,
                                    ) {
                                        None => Classification::NotAssessed(
                                            NotAssessedReason::ArithmeticOverflow,
                                        ),
                                        Some(cost) => threshold_classification(cost, threshold),
                                    },
                                }
                            }
                        }
                    },
                },
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_dimension_spec(e, rates, threshold)) by {
            reveal(classify_dimension_spec);
            reveal(threshold_classification_spec);
            reveal(quantities_valid_spec);
            reveal(minimum_lookback_valid_spec);
            reveal(resolved_rate_spec);
        }
    }
    result
}

#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: Option<&AssessmentView<'_>>,
    inputs: &[DynamoDbInput],
    rates: DynamoDbRates,
    threshold: i128,
) -> Vec<DynamoDbResult> {
    let mut results: Vec<DynamoDbResult> = Vec::new();
    for input in inputs {
        let supported_kind = supported_dynamodb_table(&input.binding.resource);
        let mut classification = if supported_kind {
            classify(input.check, input.evidence, rates, threshold)
        } else {
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        };
        if (input.deletion_protected || input.point_in_time_recovery_enabled)
            && matches!(
                classification,
                Classification::Priced { .. } | Classification::BelowThreshold { .. }
            )
        {
            classification = Classification::NotEligible;
        }
        let mut result = DynamoDbResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            deletion_protected: input.deletion_protected,
            point_in_time_recovery_enabled: input.point_in_time_recovery_enabled,
            classification,
        };
        let binding_valid = supported_kind
            && result.evidence.deployed_resource_digest
                == Some(*result.binding.resource.digest().as_bytes())
            && view.is_some()
            && view
                .map(|view| {
                    finding_for_result(view, &result)
                        .is_some_and(|finding| finding_scope_is_known(&finding))
                })
                .unwrap_or(true);
        if !binding_valid
            && matches!(
                result.classification,
                Classification::Priced { .. } | Classification::BelowThreshold { .. }
            )
        {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some(existing) = results.iter_mut().find(|existing| {
            existing.check == input.check && existing.binding.resource == input.binding.resource
        }) {
            if existing.binding != input.binding
                || existing.evidence != input.evidence
                || existing.deletion_protected != input.deletion_protected
                || existing.point_in_time_recovery_enabled != input.point_in_time_recovery_enabled
            {
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate);
            }
            continue;
        }
        results.push(result);
    }
    results
}

#[cfg(not(inventory_verus))]
pub fn assess_dynamodb(view: &AssessmentView<'_>, request: &DynamoDbRequest) -> DynamoDbAssessment {
    let mut items = classify_batch(
        Some(view),
        &request.inputs,
        request.rates,
        request.threshold,
    );
    let mut priced_total_monthly_savings: i128 = 0;
    let mut total_overflow = false;
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            match priced_total_monthly_savings.checked_add(monthly_savings) {
                Some(total) => priced_total_monthly_savings = total,
                None => {
                    total_overflow = true;
                    break;
                }
            }
        }
    }
    let mut publication: Vec<DynamoDbResult> = Vec::new();
    if total_overflow {
        for item in &mut items {
            if matches!(item.classification, Classification::Priced { .. }) {
                item.classification =
                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            }
        }
        priced_total_monthly_savings = 0;
    } else {
        publication.extend(
            items
                .iter()
                .filter(|item| matches!(item.classification, Classification::Priced { .. }))
                .cloned(),
        );
    }
    DynamoDbAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &DynamoDbResult, finding: &FindingView<'_>) -> bool {
    supported_dynamodb_table(&result.binding.resource)
        && supported_dynamodb_table(finding.resource())
        && finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &DynamoDbResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding) && result.binding.matches_observation(finding)
}

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &DynamoDbResult,
) -> Option<FindingView<'view>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_identity_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
        })
    });
    let finding = matches.next()?;
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

#[cfg(not(inventory_verus))]
fn finding_scope_is_known(finding: &FindingView<'_>) -> bool {
    let context = finding.finding().selected_provenance().context();
    context.eligibility() == crate::evidence::fact::Eligibility::Eligible
        && matches!(context.scope(), ResourceScope::Known(_))
}

#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, ResourceScope, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(test)]
mod tests {
    include!("wdynamodb02/tests.rs");
}
