use super::subject_key;
use super::{
    Assessment, AwsSource, BatchError, CheckId, Decision, Interval, PriceDate, Provenance, Quote,
    Request, ResourceKind, SCALE, Subject, Unit, UnpricedReason, Validated, consume_batch,
    evaluate_at, policy, validate,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ReasonCode, StableId,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::prices::p01::Money;
use crate::prices::p01::{
    Currency, DecimalScaled, PriceDate as ProductionPriceDate, Unit as ProductionUnit,
    UsageQuantity, price_quantity,
};
use crate::prices::p02::PriceIndex;
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::{RedactionError, RedactionPolicy, share_view};
use crate::waste::decimal::{Style, micros};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region as InventoryRegion, ResourceId, ResourceKey, ScopeKey,
    ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn current_epoch_ms() -> Option<u64> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(elapsed.as_millis()).ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceIdentity {
    pub check: CheckId,
    pub subject: Subject,
    pub source: AwsSource,
    pub unit: Unit,
    pub interval: Interval,
    pub provenance: Provenance,
    pub evidence_reference: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProductionPrice {
    identity: PriceIdentity,
    quantity: i128,
    amount: Money,
    rate_date: ProductionPriceDate,
    source_sha256: [u8; 32],
}

fn matching_offer<'a>(
    index: &'a PriceIndex,
    sku: &str,
    region: &str,
    expected_service: &str,
) -> Result<&'a crate::prices::p02::SkuOffer, UnpricedReason> {
    index
        .products()
        .binary_search_by(|offer| offer.sku().cmp(sku))
        .ok()
        .and_then(|position| index.products().get(position))
        .filter(|offer| {
            offer
                .dimensions()
                .iter()
                .any(|(key, value)| key == "regionCode" && value == region)
                && offer
                    .dimensions()
                    .iter()
                    .any(|(key, value)| key == "servicecode" && value == expected_service)
                && offer
                    .dimensions()
                    .iter()
                    .any(|(key, value)| key == "usagetype" && value.ends_with("LoadBalancerUsage"))
        })
        .ok_or(UnpricedReason::WrongSku)
}

fn validate_price_request(
    request: &Request,
    index: &PriceIndex,
    region: &str,
    at: ProductionPriceDate,
) -> Result<(Validated, &'static str), UnpricedReason> {
    let validated = validate(request).map_err(|_| UnpricedReason::PriceEvidenceMismatch)?;
    if index.partition() != Partition::Aws || region_id(region) != validated.subject.region {
        return Err(UnpricedReason::PriceRegionMismatch);
    }
    if index.region().as_str() != region {
        return Err(UnpricedReason::PriceSkuRegionMismatch);
    }
    if at > index.source_date() {
        return Err(UnpricedReason::PriceDateMismatch);
    }
    let expected_service = match validated.request.check {
        CheckId::UnattachedTargetGroup => return Err(UnpricedReason::FreeResource),
        CheckId::UnusedCapacityReservation => "AWSELB",
    };
    Ok((validated, expected_service))
}

fn production_price(
    request: &Request,
    validated: &Validated,
    index: &PriceIndex,
    quantity: i128,
    rate: crate::prices::p01::Rate,
) -> Result<ProductionPrice, UnpricedReason> {
    let priced = price_quantity(
        rate,
        UsageQuantity::new(ProductionUnit::Hours, DecimalScaled::from_scaled(quantity))
            .map_err(|_| UnpricedReason::PriceUnitMismatch)?,
    )
    .map_err(|_| UnpricedReason::PriceRejected)?;
    Ok(ProductionPrice {
        identity: PriceIdentity {
            check: request.check,
            subject: validated.subject,
            source: validated.source,
            unit: validated.unit,
            interval: validated.interval,
            provenance: validated.provenance,
            evidence_reference: validated.evidence_reference,
        },
        quantity,
        amount: priced.amount(),
        rate_date: rate.rate_date(),
        source_sha256: *index.source_sha256(),
    })
}

pub fn resolve_price(
    request: Request,
    index: &PriceIndex,
    sku: &str,
    region: &str,
    at: ProductionPriceDate,
) -> Result<ProductionPrice, UnpricedReason> {
    let (validated, expected_service) = validate_price_request(&request, index, region, at)?;
    let quantity = validated
        .quantity
        .ok_or(UnpricedReason::PriceEvidenceMismatch)?;
    let offer = matching_offer(index, sku, region, expected_service)?;
    let scan = scan_dated_rates(offer, at)?;
    let rate = scan.selected.ok_or(scan.missing_reason())?;
    production_price(&request, &validated, index, quantity, rate)
}

#[derive(Default)]
struct DatedRateScan {
    selected: Option<crate::prices::p01::Rate>,
    saw_dated_rate: bool,
    saw_on_demand: bool,
    saw_unit: bool,
    saw_currency: bool,
}

impl DatedRateScan {
    fn missing_reason(&self) -> UnpricedReason {
        if !self.saw_dated_rate {
            return UnpricedReason::PriceDateMismatch;
        }
        if !self.saw_on_demand {
            return UnpricedReason::PriceRejected;
        }
        if !self.saw_unit {
            return UnpricedReason::PriceUnitMismatch;
        }
        if !self.saw_currency {
            return UnpricedReason::PriceCurrencyMismatch;
        }
        UnpricedReason::PriceRejected
    }

    fn observe(&mut self, indexed: &crate::prices::p02::IndexedRate) -> Result<(), UnpricedReason> {
        self.saw_dated_rate = true;
        if indexed.term_type() != "OnDemand" {
            return Ok(());
        }
        self.saw_on_demand = true;
        let Some(rate) = indexed.as_rate() else {
            return Ok(());
        };
        if rate.unit() != ProductionUnit::Hours {
            return Ok(());
        }
        self.saw_unit = true;
        if rate.amount().currency() != Currency::USD {
            return Ok(());
        }
        self.saw_currency = true;
        if self.selected.replace(rate).is_some() {
            return Err(UnpricedReason::PriceRejected);
        }
        Ok(())
    }
}

fn scan_dated_rates(
    offer: &crate::prices::p02::SkuOffer,
    at: ProductionPriceDate,
) -> Result<DatedRateScan, UnpricedReason> {
    let mut scan = DatedRateScan::default();
    for indexed in offer.rates_at(at) {
        scan.observe(indexed)?;
    }
    Ok(scan)
}

fn identity_hash(identity: &str) -> u64 {
    identity
        .as_bytes()
        .iter()
        .fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
}

#[must_use]
pub fn account_identity(account: &str) -> u64 {
    identity_hash(account)
}

#[must_use]
pub fn resource_identity(resource_id: &str) -> u64 {
    identity_hash(resource_id)
}

#[must_use]
pub fn region_id(region: &str) -> u64 {
    identity_hash(region)
}

fn price_provenance(source_sha256: &[u8; 32]) -> Provenance {
    let head = source_sha256
        .first_chunk::<8>()
        .map_or(0, |bytes| u64::from_le_bytes(*bytes));
    Provenance::AwsPrice(head | 1)
}

fn quote_of(price: &ProductionPrice) -> Quote {
    Quote {
        check: price.identity.check,
        subject: price.identity.subject,
        interval: price.identity.interval,
        source: price.identity.source,
        unit: price.identity.unit,
        provenance: price.identity.provenance,
        evidence_reference: price.identity.evidence_reference,
        price_provenance: price_provenance(&price.source_sha256),
        quantity: price.quantity,
        amount_minor: price.amount.scaled_units(),
        currency: price.amount.currency().code(),
        rate_date: PriceDate {
            year: price.rate_date.year(),
            month: price.rate_date.month(),
            day: price.rate_date.day(),
        },
    }
}

#[must_use]
pub fn consume(request: Request, price: Result<ProductionPrice, UnpricedReason>) -> Assessment {
    evaluate_at(
        &request,
        &price.map(|price| quote_of(&price)),
        current_epoch_ms(),
    )
}

#[derive(Debug, PartialEq, Eq)]
pub struct SavingsPublication {
    pub finding_id: StableId,
    pub resource: ResourceKey,
    pub usd_micros: u64,
    pub csv: String,
}

#[derive(Debug, thiserror::Error)]
pub enum PublicationError {
    #[error("only a priced production assessment can be published")]
    NotPriced,
    #[error("publication account does not match the priced subject")]
    AccountMismatch,
    #[error("publication resource does not match the priced subject")]
    ResourceMismatch,
    #[error("publication region does not match the priced subject")]
    RegionMismatch,
    #[error("publication evidence reference does not match assessed evidence")]
    EvidenceReferenceMismatch,
    #[error("only USD savings can be published")]
    UnsupportedCurrency,
    #[error("savings amount exceeds the shared finding representation")]
    AmountOverflow,
    #[error("scaled savings amount is not an exact micro-USD unit")]
    AmountPrecision,
    #[error("publication identity is invalid for the shared inventory APIs")]
    InvalidIdentity,
    #[error("priced finding is absent from the assessment view")]
    UnboundEvidence,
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
}

fn source_details(source: AwsSource) -> Option<(&'static str, &'static str, &'static str)> {
    match source {
        AwsSource::Elbv2DescribeLoadBalancers => Some((
            "inventory://elbv2/DescribeLoadBalancers",
            "elasticloadbalancing",
            "DescribeLoadBalancers",
        )),
        AwsSource::Elbv2DescribeTargetGroups | AwsSource::Other => None,
    }
}

fn kind_name(kind: ResourceKind) -> Option<&'static str> {
    match kind {
        ResourceKind::LoadBalancer => Some("AWS::ElasticLoadBalancingV2::LoadBalancer"),
        ResourceKind::TargetGroup | ResourceKind::Other => None,
    }
}

fn usd_amount_text(usd_micros: u64) -> String {
    micros(i128::from(usd_micros), Style::Cents)
}

fn unit_name(unit: Unit) -> Option<&'static str> {
    match unit {
        Unit::LoadBalancerHours => Some("load-balancer-hours"),
        Unit::TargetGroupHours | Unit::Other => None,
    }
}

struct PricedDetails {
    subject: Subject,
    interval: Interval,
    source: AwsSource,
    unit: Unit,
    usd_micros: u64,
}

struct PublicationIdentity {
    resource: ResourceKey,
    scope: ScopeKey,
    evidence_source: &'static str,
}

fn priced_details(
    assessment: &Assessment,
    context: &PublicationContext<'_>,
) -> Result<PricedDetails, PublicationError> {
    let Decision::Priced(component) = assessment.decision else {
        return Err(PublicationError::NotPriced);
    };
    let (Some(subject), Some(interval), Some(source), Some(unit)) = (
        assessment.subject,
        assessment.interval,
        assessment.source,
        assessment.unit,
    ) else {
        return Err(PublicationError::NotPriced);
    };
    if account_identity(context.account) != subject.account {
        return Err(PublicationError::AccountMismatch);
    }
    if resource_identity(context.resource_id) != subject.resource {
        return Err(PublicationError::ResourceMismatch);
    }
    if region_id(context.region) != subject.region {
        return Err(PublicationError::RegionMismatch);
    }
    if EvidenceReference::from_bytes(assessment.evidence_reference) != context.evidence_reference {
        return Err(PublicationError::EvidenceReferenceMismatch);
    }
    if component.currency != *b"USD" {
        return Err(PublicationError::UnsupportedCurrency);
    }
    if !matches!(component.price_provenance, Provenance::AwsPrice(id) if id > 0) {
        return Err(PublicationError::NotPriced);
    }
    let scaled_usd =
        u64::try_from(component.amount_minor).map_err(|_| PublicationError::AmountOverflow)?;
    let scale = u64::try_from(SCALE).map_err(|_| PublicationError::AmountOverflow)?;
    let scaled_per_micro = scale
        .checked_div(1_000_000)
        .ok_or(PublicationError::AmountOverflow)?;
    if scaled_usd.checked_rem(scaled_per_micro) != Some(0) {
        return Err(PublicationError::AmountPrecision);
    }
    let usd_micros = scaled_usd
        .checked_div(scaled_per_micro)
        .ok_or(PublicationError::AmountOverflow)?;
    Ok(PricedDetails {
        subject,
        interval,
        source,
        unit,
        usd_micros,
    })
}

fn publication_identity(
    subject: &Subject,
    source: AwsSource,
    account: &str,
    region: &str,
    resource_id: &str,
) -> Result<PublicationIdentity, PublicationError> {
    let account_id = AccountId::parse(account).map_err(|_| PublicationError::InvalidIdentity)?;
    let inventory_region =
        InventoryRegion::parse(region).map_err(|_| PublicationError::InvalidIdentity)?;
    let kind = kind_name(subject.kind).ok_or(PublicationError::InvalidIdentity)?;
    if !ResourceId::is_valid(resource_id) {
        return Err(PublicationError::InvalidIdentity);
    }
    let resource = ResourceKey {
        account: account_id.clone(),
        region: inventory_region.clone(),
        kind: Kind::parse(kind).map_err(|_| PublicationError::InvalidIdentity)?,
        id: ResourceId::parse(resource_id).map_err(|_| PublicationError::InvalidIdentity)?,
    };
    let (evidence_source, service, operation) =
        source_details(source).ok_or(PublicationError::InvalidIdentity)?;
    let scope = ScopeKey::new(
        account_id,
        inventory_region,
        ServiceId::parse(service).map_err(|_| PublicationError::InvalidIdentity)?,
        OperationId::parse(operation).map_err(|_| PublicationError::InvalidIdentity)?,
        None,
    )
    .map_err(|_| PublicationError::InvalidIdentity)?;
    Ok(PublicationIdentity {
        resource,
        scope,
        evidence_source,
    })
}

fn publication_view<'a>(
    resource: &'a ResourceKey,
    scope: &'a ScopeKey,
    recorded: &'a Finding,
    evidence_source: &'a str,
    observed_at_ms: u64,
) -> Result<AssessmentView<'a>, PublicationError> {
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        evidence_source.as_bytes(),
    )];
    let scopes = [ScopeOutcomeEvidence::new(
        scope,
        ScopeOutcome::Complete,
        evidence_source.as_bytes(),
    )];
    let projected = [recorded];
    let links = [(resource, evidence_source.as_bytes())];
    let bindings = [FindingResourceBinding::new(recorded, resource)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "aiwbalancing03",
            status: SectionStatus::Complete,
            findings: &projected,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &scopes,
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms,
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn record_finding(
    assessment: &Assessment,
    details: &PricedDetails,
    identity: &PublicationIdentity,
    context: &PublicationContext<'_>,
) -> Result<(FindingLog, Finding), PublicationError> {
    let observed_at_ms = details.interval.end_ms;
    let scope_id = format!("aws/{}", context.account);
    let evidence_context = EvidenceContext::known(Eligibility::Eligible, scope_id.as_bytes())?;
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: evidence_context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: details.usd_micros,
        },
    })?;
    let rule_version = format!(
        "1:{}:{}:{}",
        details.subject.scope,
        unit_name(details.unit).ok_or(PublicationError::InvalidIdentity)?,
        context.region
    );
    let finding = Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: assessment.id.as_str().as_bytes(),
        rule_version: rule_version.as_bytes(),
        subject_key: context.resource_id.as_bytes(),
        evidence_source: identity.evidence_source.as_bytes(),
        evidence_reference: context.evidence_reference,
        period: policy(assessment.id).lookback_ms,
        envelope,
    })?;
    let mut findings = FindingLog::new();
    findings.record(&finding)?;
    Ok((findings, finding))
}

fn publish(
    assessment: &Assessment,
    context: &PublicationContext<'_>,
) -> Result<SavingsPublication, PublicationError> {
    let details = priced_details(assessment, context)?;
    let amount_text = usd_amount_text(details.usd_micros);
    let identity = publication_identity(
        &details.subject,
        details.source,
        context.account,
        context.region,
        context.resource_id,
    )?;
    let (findings, finding) = record_finding(assessment, &details, &identity, context)?;
    let recorded = findings
        .entries()
        .first()
        .ok_or(PublicationError::UnboundEvidence)?;
    let view = publication_view(
        &identity.resource,
        &identity.scope,
        recorded,
        identity.evidence_source,
        details.interval.end_ms,
    )?;
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe_report = share_view(&view, &policy)?;
    let finding_view = view
        .findings()
        .next()
        .ok_or(PublicationError::UnboundEvidence)?;
    let recommendation = SavingsRecommendationInput::new(
        finding_view,
        Some(amount_text.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )?;
    let finding_id = recommendation.finding_id();
    if finding_id != finding.stable_id()
        || recommendation.evidence_reference() != context.evidence_reference
    {
        return Err(PublicationError::UnboundEvidence);
    }
    let csv = encode_savings_csv(&view, &safe_report, &[recommendation])?;
    Ok(SavingsPublication {
        finding_id,
        resource: identity.resource,
        usd_micros: details.usd_micros,
        csv,
    })
}

pub fn consume_and_publish(
    request: Request,
    price: Result<ProductionPrice, UnpricedReason>,
    context: &PublicationContext<'_>,
) -> Result<SavingsPublication, PublicationError> {
    publish(&consume(request, price), context)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublicationContext<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub resource_id: &'a str,
    pub evidence_reference: EvidenceReference,
}

#[derive(Debug, thiserror::Error)]
pub enum BatchPublicationError {
    #[error(transparent)]
    Batch(#[from] BatchError),
    #[error(transparent)]
    Publication(#[from] PublicationError),
    #[error("request and publication-context counts differ")]
    ContextCountMismatch,
    #[error("duplicate assessment has conflicting publication contexts")]
    ConflictingContext,
    #[error("distinct assessments resolve to the same finding identity")]
    ConflictingFindingIdentity,
    #[error("batch publication allocation failed")]
    AllocationFailed,
}

#[derive(Debug, PartialEq, Eq)]
pub struct BatchPublication {
    pub assessments: Vec<Assessment>,
    pub publications: Vec<SavingsPublication>,
}

fn validate_duplicate_contexts<'d>(
    input_order: &[(&Request, &PublicationContext<'d>)],
    input_index: &mut usize,
    assessment: &Assessment,
    context: &PublicationContext<'d>,
) -> Result<(), BatchPublicationError> {
    while let Some(&(duplicate, duplicate_context)) = input_order.get(*input_index) {
        let key = (
            duplicate.check,
            subject_key(duplicate.evidence.subject.as_ref()),
        );
        let row = (assessment.id, subject_key(assessment.subject.as_ref()));
        if key != row {
            break;
        }
        if duplicate_context != context {
            return Err(BatchPublicationError::ConflictingContext);
        }
        *input_index = input_index.saturating_add(1);
    }
    Ok(())
}

fn publish_assessment<'d>(
    assessment: &Assessment,
    context: &PublicationContext<'d>,
    publications: &mut Vec<SavingsPublication>,
) -> Result<(), BatchPublicationError> {
    if !matches!(assessment.decision, Decision::Priced(_)) {
        return Ok(());
    }
    let publication = publish(assessment, context)?;
    if publications
        .iter()
        .any(|previous: &SavingsPublication| previous.finding_id == publication.finding_id)
    {
        return Err(BatchPublicationError::ConflictingFindingIdentity);
    }
    publications.push(publication);
    Ok(())
}

pub fn consume_batch_and_publish(
    requests: &[Request],
    prices: &[Result<ProductionPrice, UnpricedReason>],
    contexts: &[PublicationContext<'_>],
) -> Result<BatchPublication, BatchPublicationError> {
    if requests.len() != contexts.len() {
        return Err(BatchPublicationError::ContextCountMismatch);
    }
    let assessments = consume_batch(requests, prices)?;
    let mut publications =
        crate::try_vec_exact(assessments.len(), BatchPublicationError::AllocationFailed)?;
    let mut input_order = requests.iter().zip(contexts).collect::<Vec<_>>();
    input_order.sort_by_key(|(request, _)| {
        (
            request.check,
            subject_key(request.evidence.subject.as_ref()),
        )
    });
    let mut input_index = 0;
    for assessment in &assessments {
        let Some(&(_, context)) = input_order.get(input_index) else {
            return Err(BatchPublicationError::ContextCountMismatch);
        };
        input_index = input_index.saturating_add(1);
        validate_duplicate_contexts(&input_order, &mut input_index, assessment, context)?;
        publish_assessment(assessment, context, &mut publications)?;
    }
    Ok(BatchPublication {
        assessments,
        publications,
    })
}
