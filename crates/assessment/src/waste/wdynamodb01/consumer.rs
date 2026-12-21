//! Consumer projection for wdynamodb01: pure assessment -> real view
//! findings -> recommendations -> `report::csv::savings` input.
//!
//! Mirrors the wcontainers03 pattern: each assessed result carries a binding
//! (resource key, evidence source, stable identity, evidence reference and
//! period) plus the check and proven evidence. `assess_dynamodb` validates
//! every binding against the current view and rejects duplicate (check,
//! resource, source, stable identity) rows; `recommendations` joins each
//! priced, not-assessed or below-threshold result to its exact current
//! finding; `savings_input` re-derives the outcome from the assessment itself
//! and rejects a forged recommendation. Unpriced outcomes and below-threshold
//! results project no amount; the existing consumer keeps coverage behind
//! cost consent.

use super::{
    CheckId, Classification, DynamoDbEvidence, DynamoDbPolicy, DynamoDbRates, NotAssessedReason,
};
use crate::evidence::fact::{EvidenceReference, ResourceScope, ScopeId, StableId};
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use inventory_core::inventory::ResourceKey;

impl DynamoDbRates {
    /// Resolve each observed provisioned-capacity component against its own
    /// AWS price dimension. Missing components are not inferred from the other
    /// unit, and every returned rate is tied to its exact SKU and dimension.
    pub(crate) fn from_quote(
        index: &crate::prices::p02::PriceIndex,
        selector: &DynamoDbQuoteSelector,
        input: &DynamoDbInput,
        finding: FindingView<'_>,
    ) -> Result<Self, crate::prices::quote::ItemPricingError> {
        use super::{QuoteCurrency, QuoteUnit, RateAuthority, RateComponentAuthority};
        use crate::prices::p01::Currency;
        use crate::prices::p02::PriceInstant;
        use crate::prices::quote::{ItemPricingError, ItemRateError};

        let region = &finding.resource().region;
        if index.region() != region {
            return Err(ItemPricingError::Selection(ItemRateError::RegionAbsent));
        }
        if selector.check != input.check
            || selector.stable_id != input.binding.stable_id
            || selector.read.is_some() != input.evidence.read_capacity_unit_hours.is_some()
            || selector.write.is_some() != input.evidence.write_capacity_unit_hours.is_some()
            || input.evidence.deployed_resource_digest
                != Some(*finding.resource().digest().as_bytes())
            || input.binding.resource != *finding.resource()
            || input.binding.stable_id != finding.stable_id()
            || input.binding.evidence_reference
                != finding.finding().selected_provenance().evidence_reference()
            || input.binding.period != finding.finding().period()
            || finding.finding().rule_id() != input.check.as_str().as_bytes()
            || DynamoDbInput::from_finding(input.check, input.evidence, finding)
                .is_none_or(|rebound| rebound.binding != input.binding)
            || input
                .evidence
                .read_capacity_unit_hours
                .is_some_and(|quantity| quantity < 0)
            || input
                .evidence
                .write_capacity_unit_hours
                .is_some_and(|quantity| quantity < 0)
            || input.evidence.read_capacity_unit_hours.is_none() && selector.read.is_some()
            || input.evidence.write_capacity_unit_hours.is_none() && selector.write.is_some()
        {
            return Err(ItemPricingError::UnsupportedRate);
        }
        let timestamp = i64::try_from(finding.finding().envelope().observed_at_ms() / 1_000)
            .map_err(|_| {
                ItemPricingError::Calculation(crate::prices::p01::PriceError::InvalidDate)
            })?;
        let observed = time::OffsetDateTime::from_unix_timestamp(timestamp).map_err(|_| {
            ItemPricingError::Calculation(crate::prices::p01::PriceError::InvalidDate)
        })?;
        let date = crate::prices::p01::PriceDate::new(
            u16::try_from(observed.year()).map_err(|_| {
                ItemPricingError::Calculation(crate::prices::p01::PriceError::InvalidDate)
            })?,
            u8::from(observed.month()),
            u8::try_from(observed.day()).map_err(|_| {
                ItemPricingError::Calculation(crate::prices::p01::PriceError::InvalidDate)
            })?,
        )
        .map_err(ItemPricingError::Calculation)?;
        let at = PriceInstant::midnight(date);

        fn resolve_component(
            index: &crate::prices::p02::PriceIndex,
            selector: &DynamoDbCapacityQuoteSelector,
            region: &inventory_core::inventory::Region,
            date: crate::prices::p01::PriceDate,
            expected_unit: &str,
            expected_group: &str,
            quote_unit: QuoteUnit,
        ) -> Result<(i128, RateComponentAuthority), crate::prices::quote::ItemPricingError>
        {
            use crate::prices::p01::Currency;
            use crate::prices::quote::{ItemPricingError, ItemRateError};

            let offer = index
                .products()
                .iter()
                .find(|offer| offer.sku() == selector.sku)
                .ok_or(ItemPricingError::UnsupportedRate)?;
            let dimensions_match = [
                ("servicecode", "AmazonDynamoDB"),
                ("regionCode", region.as_str()),
                ("group", expected_group),
            ]
            .iter()
            .all(|(expected_name, expected_value)| {
                let mut values = offer
                    .dimensions()
                    .iter()
                    .filter(|(name, _)| name == expected_name);
                values
                    .next()
                    .is_some_and(|(_, value)| value == expected_value)
                    && values.next().is_none()
            });
            let mut dimension_codes = offer
                .rate_positions_at(date)
                .filter(|(_, rate)| rate.dimension_code() == selector.dimension_code);
            if dimension_codes.next().is_none() || dimension_codes.next().is_some() {
                return Err(ItemPricingError::UnsupportedRate);
            }
            if !dimensions_match {
                return Err(ItemPricingError::UnsupportedRate);
            }
            let mut matching = offer
                .rate_positions_at(date)
                .filter(|(_, rate)| rate.dimension_code() == selector.dimension_code)
                .filter(|(_, rate)| {
                    rate.unit() == expected_unit
                        && rate.term_type() == "OnDemand"
                        && rate.amount().currency() == Currency::USD
                        && rate.begin_range().bytes().all(|byte| byte == b'0')
                        && rate.end_range() == "Inf"
                });
            let (position, rate) = matching.next().ok_or(ItemPricingError::UnsupportedRate)?;
            if matching.next().is_some()
                || !offer
                    .rate_metadata(position)
                    .is_some_and(|metadata| metadata.applies_to().is_empty())
            {
                return Err(ItemPricingError::UnsupportedRate);
            }
            let scaled = rate.amount().scaled_units();
            if scaled < 0 || scaled % 10_000 != 0 {
                return Err(ItemPricingError::Calculation(
                    crate::prices::p01::PriceError::InexactAmount,
                ));
            }
            let effective_date = rate.effective_interval().starts_on();
            Ok((
                scaled / 10_000,
                RateComponentAuthority {
                    unit: quote_unit,
                    sku_digest: *blake3::hash(selector.sku.as_bytes()).as_bytes(),
                    dimension_digest: *blake3::hash(selector.dimension_code.as_bytes()).as_bytes(),
                    effective_date: (
                        effective_date.year(),
                        effective_date.month(),
                        effective_date.day(),
                    ),
                },
            ))
        }

        let read = input
            .evidence
            .read_capacity_unit_hours
            .map(|_| {
                let selector = selector
                    .read
                    .as_ref()
                    .ok_or(ItemPricingError::UnsupportedRate)?;
                resolve_component(
                    index,
                    selector,
                    region,
                    date,
                    "ReadCapacityUnit-Hrs",
                    "Provisioned read capacity",
                    QuoteUnit::ReadCapacityUnitHours,
                )
            })
            .transpose()?;
        let write = input
            .evidence
            .write_capacity_unit_hours
            .map(|_| {
                let selector = selector
                    .write
                    .as_ref()
                    .ok_or(ItemPricingError::UnsupportedRate)?;
                resolve_component(
                    index,
                    selector,
                    region,
                    date,
                    "WriteCapacityUnit-Hrs",
                    "Provisioned write capacity",
                    QuoteUnit::WriteCapacityUnitHours,
                )
            })
            .transpose()?;
        let source_date = index.source_date();
        let authority = RateAuthority {
            region_digest: *blake3::hash(region.as_str().as_bytes()).as_bytes(),
            read: read.map(|(_, authority)| authority),
            write: write.map(|(_, authority)| authority),
            currency: QuoteCurrency::Usd,
            effective_date: (date.year(), date.month(), date.day()),
            source_date: (source_date.year(), source_date.month(), source_date.day()),
            source_partition: index.partition(),
            source_sha256: *index.source_sha256(),
            resource_digest: *finding.resource().digest().as_bytes(),
            stable_id: *finding.stable_id().as_bytes(),
            evidence_reference: *finding
                .finding()
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            period: finding.finding().period(),
            check: input.check,
        };
        Ok(Self::from_resolved_quote(
            read.map(|(rate, _)| rate),
            write.map(|(rate, _)| rate),
            authority,
        ))
    }
}

/// A stable finding identity for one (check, subject, source, observation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbBinding {
    /// The deployed resource this finding is about.
    pub resource: ResourceKey,
    /// Evidence source link, e.g. `dynamodb://cloudwatch/lookback`.
    pub source: String,
    /// Deployed account/scope represented by the finding provenance.
    pub scope: Vec<u8>,
    /// Exact stable identity of the finding this binding claims.
    pub stable_id: StableId,
    /// Evidence reference of the finding this binding claims.
    pub evidence_reference: EvidenceReference,
    /// Exact observation period of the finding this binding claims.
    pub period: u64,
    /// Parent-table-scoped digest of the specific secondary index.
    pub index_identity: Option<[u8; 32]>,
}

impl DynamoDbInput {
    /// Construct a request row only from a current finding whose provenance
    /// commits to these exact DynamoDB metrics and billable quantities.
    pub fn from_finding(
        check: CheckId,
        evidence: DynamoDbEvidence,
        finding: FindingView<'_>,
    ) -> Option<Self> {
        if finding.finding().rule_id() != check.as_str().as_bytes() {
            return None;
        }
        let resource = finding.resource().clone();
        let subject = finding.finding().subject_key();
        if resource.id.as_str().as_bytes() != subject
            || (evidence.resource_kind == super::ResourceKind::Table
                && evidence.index_identity.is_some())
            || (evidence.resource_kind == super::ResourceKind::SecondaryIndex
                && evidence.index_identity.is_none())
        {
            return None;
        }
        let source = std::str::from_utf8(finding.finding().evidence_source())
            .ok()?
            .to_owned();
        let period = finding.finding().period();
        let scope = finding_scope(&finding)?;
        if !scope_matches_resource(scope.as_bytes(), &resource)
            || !finding_source_matches_check(check, &source)
        {
            return None;
        }
        let evidence_reference = evidence_reference(
            &evidence,
            &resource,
            scope.as_bytes(),
            source.as_bytes(),
            period,
        )?;
        if evidence_reference != finding.finding().selected_provenance().evidence_reference() {
            return None;
        }
        Some(Self {
            binding: DynamoDbBinding {
                resource,
                source,
                scope: scope.as_bytes().to_vec(),
                stable_id: finding.stable_id(),
                evidence_reference,
                period,
                index_identity: evidence.index_identity,
            },
            check,
            evidence,
        })
    }
}

impl DynamoDbBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        let subject = finding.finding().subject_key();
        &self.resource == finding.resource()
            && self.resource.id.as_str().as_bytes() == subject
            && self.source.as_bytes() == finding.finding().evidence_source()
            && self.stable_id == finding.stable_id()
            && self.period == finding.finding().period()
            && self.evidence_reference
                == finding.finding().selected_provenance().evidence_reference()
    }

    fn matches_observation(&self, finding: &FindingView<'_>, evidence: DynamoDbEvidence) -> bool {
        self.period == finding.finding().period()
            && evidence.index_identity == self.index_identity
            && finding_scope(finding).is_some_and(|scope| scope.as_bytes() == self.scope)
            && evidence_reference(
                &evidence,
                &self.resource,
                &self.scope,
                &self.source,
                self.period,
            ) == Some(self.evidence_reference)
            && self.evidence_reference
                == finding.finding().selected_provenance().evidence_reference()
    }
}

/// Canonical content commitment for one DynamoDB observation.
///
/// Findings used by this slice must carry this reference, not an unrelated
/// evidence digest. It binds the resource scope, source, period and every
/// signal/billable metric without accepting a caller's opaque identity claim.
pub fn evidence_reference(
    evidence: &DynamoDbEvidence,
    resource: &ResourceKey,
    scope: &[u8],
    source: &[u8],
    period: u64,
) -> Option<EvidenceReference> {
    let deployed = evidence.deployed_resource_digest?;
    let resource_digest = *resource.digest().as_bytes();
    if deployed != resource_digest {
        return None;
    }
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/wdynamodb01/evidence/v1\0");
    hasher.update(&resource_digest);
    hasher.update(&u64::try_from(scope.len()).ok()?.to_le_bytes());
    hasher.update(scope);
    hasher.update(&u64::try_from(source.len()).ok()?.to_le_bytes());
    hasher.update(source);
    hasher.update(&period.to_le_bytes());
    match evidence.index_identity {
        Some(identity) => {
            hasher.update(&[1]);
            hasher.update(&identity);
        }
        None => {
            hasher.update(&[0]);
        }
    }
    hasher.update(&[match evidence.resource_kind {
        super::ResourceKind::Table => 0,
        super::ResourceKind::SecondaryIndex => 1,
    }]);
    hasher.update(&[match evidence.billing_mode {
        super::BillingMode::ProvisionedOnly => 0,
        super::BillingMode::OnDemand => 1,
    }]);
    hasher.update(&[u8::from(evidence.observations_available)]);
    hash_option_i128(&mut hasher, evidence.lookback_hours);
    hash_option_i128(&mut hasher, evidence.observed_read_units);
    hash_option_i128(&mut hasher, evidence.table_read_units);
    hasher.update(&evidence.age_days.to_le_bytes());
    hash_option_i128(&mut hasher, evidence.read_capacity_unit_hours);
    hash_option_i128(&mut hasher, evidence.write_capacity_unit_hours);
    Some(EvidenceReference::from_bytes(*hasher.finalize().as_bytes()))
}

fn hash_option_i128(hasher: &mut blake3::Hasher, value: Option<i128>) {
    match value {
        Some(value) => {
            hasher.update(&[1]);
            hasher.update(&value.to_le_bytes());
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

/// One bound subject/check input row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbInput {
    pub binding: DynamoDbBinding,
    pub check: CheckId,
    pub evidence: DynamoDbEvidence,
}

/// One bound subject/check result carrying its evidence and outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbResult {
    pub binding: DynamoDbBinding,
    pub check: CheckId,
    pub evidence: DynamoDbEvidence,
    pub classification: Classification,
}

/// Policy plus rates for a DynamoDB assessment run.
#[derive(Clone, Debug)]
pub struct DynamoDbRequest {
    pub inputs: Vec<DynamoDbInput>,
    pub rates: DynamoDbRates,
    pub policy: DynamoDbPolicy,
}

/// An assessed DynamoDB slice: private results plus the published priced list.
/// Its state is private: consumers read it through accessors and must obtain
/// it from [`assess_dynamodb`], so a projection cannot mint a priced result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbAssessment {
    items: Vec<DynamoDbResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<DynamoDbResult>,
}

impl DynamoDbAssessment {
    /// All assessed results, in deduplicated input order.
    pub fn items(&self) -> &[DynamoDbResult] {
        &self.items
    }

    /// Sum of priced monthly savings across all results.
    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    /// The published (priced) results.
    pub fn publication(&self) -> &[DynamoDbResult] {
        &self.publication
    }
}

/// Classify each input against the current view. A priced, below-threshold or
/// rate-unresolved result whose identity or observation does not exactly match
/// the view is invalid-binding and never reaches publication. Duplicate
/// (check, resource, source, stable identity) rows collapse: the first valid
/// binding wins, and a later authentic duplicate cannot suppress it. Without
/// an authentic observation, the first invalid result is retained.
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[DynamoDbInput],
    policy: DynamoDbPolicy,
    rates: DynamoDbRates,
) -> Vec<DynamoDbResult> {
    classify_batch_with_resolver(view, inputs, policy, |_, _| rates)
}

fn classify_batch_with_resolver<'view>(
    view: &AssessmentView<'view>,
    inputs: &[DynamoDbInput],
    policy: DynamoDbPolicy,
    mut resolve_rates: impl FnMut(&DynamoDbInput, Option<FindingView<'view>>) -> DynamoDbRates,
) -> Vec<DynamoDbResult> {
    let mut results: Vec<DynamoDbResult> = Vec::new();
    let mut binding_validity: Vec<bool> = Vec::new();
    for input in inputs {
        let mut result = DynamoDbResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: Classification::NotAssessed(NotAssessedReason::MissingRate),
        };
        let finding = finding_for_result(view, &result);
        let rates = resolve_rates(input, finding);
        result.classification = super::classify(input.check, input.evidence, policy, rates);
        let quote_bound = match (finding, rates.authority) {
            (Some(finding), Some(authority)) => authority.matches(input, &finding),
            _ => false,
        };
        if matches!(result.classification, Classification::Priced { .. }) && !quote_bound {
            result.classification = Classification::NotAssessed(NotAssessedReason::MissingRate);
        }
        let binding_valid = finding.is_some();
        if !binding_valid {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some((existing, existing_valid)) = results
            .iter_mut()
            .zip(binding_validity.iter_mut())
            .find(|(existing, _)| {
                existing.check == input.check
                    && existing.binding.resource == input.binding.resource
                    && existing.binding.source == input.binding.source
                    && existing.binding.index_identity == input.binding.index_identity
                    && existing.binding.stable_id == input.binding.stable_id
            })
        {
            if binding_valid && !*existing_valid {
                *existing = result;
                *existing_valid = true;
            }
            continue;
        }
        results.push(result);
        binding_validity.push(binding_valid);
    }
    results
}

/// Resolve each input against the supplied AWS price index and the exact
/// finding selected from the current view. Only a matching check/stable-ID
/// selector and a quote passing the full quote-authority checks can price an
/// item. Missing, ambiguous or invalid selectors remain explicit unpriced
/// outcomes; the request's scalar rate is not used as pricing authority.
pub fn assess_dynamodb_with_quotes(
    view: &AssessmentView<'_>,
    request: &DynamoDbRequest,
    index: &crate::prices::p02::PriceIndex,
    selectors: &[DynamoDbQuoteSelector],
) -> DynamoDbAssessment {
    let items =
        classify_batch_with_resolver(view, &request.inputs, request.policy, |input, finding| {
            let Some(finding) = finding else {
                return DynamoDbRates::unpriced();
            };
            let mut matching = selectors.iter().filter(|selector| {
                selector.check == input.check && selector.stable_id == input.binding.stable_id
            });
            let Some(selector) = matching.next() else {
                return DynamoDbRates::unpriced();
            };
            if matching.next().is_some() {
                return DynamoDbRates::unpriced();
            }
            DynamoDbRates::from_quote(index, selector, input, finding)
                .unwrap_or_else(|_| DynamoDbRates::unpriced())
        });
    assessment_from_items(items)
}

/// Exact price-index entry selector for a single DynamoDB check/evidence pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbQuoteSelector {
    pub check: CheckId,
    pub stable_id: StableId,
    pub read: Option<DynamoDbCapacityQuoteSelector>,
    pub write: Option<DynamoDbCapacityQuoteSelector>,
}

/// Exact provisioned capacity SKU and dimension for one read/write unit type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbCapacityQuoteSelector {
    pub sku: String,
    pub dimension_code: String,
}

/// Consuming boundary: validates every input against the current view before
/// evaluating publication and publishes only authentic priced items.
pub fn assess_dynamodb(view: &AssessmentView<'_>, request: &DynamoDbRequest) -> DynamoDbAssessment {
    let items = classify_batch(view, &request.inputs, request.policy, request.rates);
    assessment_from_items(items)
}

fn assessment_from_items(items: Vec<DynamoDbResult>) -> DynamoDbAssessment {
    let mut priced_total_monthly_savings: i128 = 0;
    let mut publication: Vec<DynamoDbResult> = Vec::new();
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            priced_total_monthly_savings =
                priced_total_monthly_savings.saturating_add(monthly_savings);
            publication.push(item.clone());
        }
    }
    DynamoDbAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

/// The public projected pricing outcome. Authentic `Priced` values carry a
/// proven, strictly positive monthly savings figure.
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

/// A DynamoDB projection bound to an evidence finding.
///
/// Authentic values come from [`recommendations`] and an assessment returned
/// by [`assess_dynamodb`]; forged projections are rejected by [`savings_input`].
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

impl<'view> SavingsRecommendation<'view> {
    /// The resource ID from the bound finding, never a separate projection claim.
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    /// Stable check registration key, matching the finding's rule.
    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    /// The selected provenance's exact evidence reference.
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    /// The exact period the finding was observed in.
    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    /// The exact rule ID bytes the finding carries for this check.
    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

    /// The positive priced component, present only for priced outcomes. Zero
    /// and negative public projections return `None`.
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced {
                monthly_savings_micros,
            } if monthly_savings_micros > 0 => Some(monthly_savings_micros),
            SavingsOutcome::Priced { .. }
            | SavingsOutcome::NotPriced { .. }
            | SavingsOutcome::NotEligible
            | SavingsOutcome::BelowThreshold => None,
        }
    }
}

#[cfg(not(inventory_verus))]
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        // Rank is section-local and can change when a finding is copied into
        // another current section. The underlying observation is the stable
        // historical identity; comparing the whole view would let that old
        // observation back in solely because its rank changed.
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &DynamoDbResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &DynamoDbResult, finding: &FindingView<'_>) -> bool {
    scope_matches_resource(&result.binding.scope, &result.binding.resource)
        && finding_scope(finding).is_some_and(|scope| scope.as_bytes() == result.binding.scope)
        && finding_source_matches_check(result.check, &result.binding.source)
        && result.binding.matches_observation(finding, result.evidence)
        && result_identity_matches(result, finding)
}

#[cfg(not(inventory_verus))]
fn finding_source_matches_check(check: CheckId, source: &str) -> bool {
    match check {
        CheckId::IdleProvisionedTable | CheckId::UnusedSecondaryIndex => source == "cur://dynamodb",
    }
}

#[cfg(not(inventory_verus))]
fn finding_scope(finding: &FindingView<'_>) -> Option<ScopeId> {
    match finding.finding().selected_provenance().context().scope() {
        ResourceScope::Known(scope) => Some(scope),
        ResourceScope::Unknown => None,
    }
}

#[cfg(not(inventory_verus))]
fn scope_matches_resource(scope: &[u8], resource: &ResourceKey) -> bool {
    scope
        .strip_prefix(b"aws/")
        .is_some_and(|account| account == resource.account.as_str().as_bytes())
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
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    // One current observation per full identity/source/stable ID is required;
    // its exact evidence reference and period must also match the result.
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

/// Join each assessed DynamoDB result to its exact current-view finding.
/// Active counterexamples (`NotEligible`) produce no recommendation. Priced
/// results carry their proven component; not-assessed and below-threshold
/// results retain an explicit unpriced outcome. A subject with no matching
/// current finding is skipped, never priced at a guess.
#[cfg(not(inventory_verus))]
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter(|result| !matches!(result.classification, Classification::NotEligible))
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

/// Current-only recommendations for the existing report::csv::savings consumer.
/// Exact historical findings are excluded individually; a new observation with
/// the same stable subject ID remains eligible after replacing an older one.
#[cfg(not(inventory_verus))]
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

/// Render the priced monthly savings as a bounded decimal string in USD
/// micros. `None` when the check did not price the subject or the public
/// projection carries a nonpositive forged outcome.
#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

#[cfg(not(inventory_verus))]
fn format_priced_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{fraction:06}")
    }
}

#[cfg(not(inventory_verus))]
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

/// Build a report::csv::savings recommendation from an authentic DynamoDB
/// assessment and its current finding. `amount` must be the current proven
/// amount so the borrowed text outlives the input.
///
/// The assessment must come from [`assess_dynamodb`]; its private results are
/// the sole source of the expected outcome and amount. The public
/// recommendation is only a projection claim: its finding, subject, check and
/// outcome must all match that assessment, and nonpositive priced outcomes are
/// rejected. A finding in any historical section is rejected even if an
/// identical finding also remains current. Unpriced outcomes are never
/// projected.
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
