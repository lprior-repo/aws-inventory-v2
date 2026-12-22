use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ReasonCode, StableId,
};
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::prices::p01::{
    Currency, DecimalScaled, PriceDate as ProductionPriceDate, Rate, Unit as ProductionUnit,
    UsageQuantity, price_quantity,
};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p04::{
    EC2_FAMILY, Ec2Query, LicenseModel, OperatingSystem, Platform, Tenancy, price_ec2_hours,
};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::{RedactionError, RedactionPolicy, share_view};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region as InventoryRegion, ResourceId, ResourceKey, ScopeKey,
    ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_EVIDENCE_AGE_MS: u64 = LOOKBACK_MS;

pub(super) fn current_epoch_ms() -> Option<u64> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(elapsed.as_millis()).ok()
}

fn interval_is_recent(interval: Interval, now_ms: u64) -> bool {
    interval_fresh(interval.start_ms, interval.end_ms, now_ms)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceIdentity {
    pub check: CheckId,
    pub subject: Subject,
    pub scope: u64,
    pub source: AwsSource,
    pub unit: Unit,
    pub region: u64,
    pub interval: Interval,
    pub provenance: Provenance,
    pub evidence_reference: [u8; 32],
    pub instance_type: Option<InstanceType>,
    pub platform: Option<InstancePlatform>,
    pub tenancy: Option<InstanceTenancy>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProductionPrice {
    identity: PriceIdentity,
    quantity: i128,
    rate: Rate,
    source_sha256: [u8; 32],
}
fn source_authority(digest: [u8; 32]) -> u64 {
    digest
        .iter()
        .take(8)
        .fold(0_u64, |authority, byte| (authority << 8) | u64::from(*byte))
        .max(1)
}

pub fn resolve_price(
    request: Request,
    index: &PriceIndex,
    sku: &str,
    region: &str,
    at: ProductionPriceDate,
) -> Result<ProductionPrice, UnpricedReason> {
    let validated = match validate(request) {
        Ok(validated) => validated,
        Err(_) => return Err(UnpricedReason::PriceEvidenceMismatch),
    };
    let Some(now_ms) = current_epoch_ms() else {
        return Err(UnpricedReason::PriceEvidenceMismatch);
    };
    if !interval_is_recent(validated.interval, now_ms) {
        return Err(UnpricedReason::PriceEvidenceMismatch);
    }
    if index.partition() != Partition::Aws || region_id(region) != validated.subject.region {
        return Err(UnpricedReason::PriceRegionMismatch);
    }
    if index.region().as_str() != region {
        return Err(UnpricedReason::PriceSkuRegionMismatch);
    }
    if at > index.source_date() {
        return Err(UnpricedReason::PriceDateMismatch);
    }
    if let Some(signal @ Signal::CapacityReservation { .. }) = request.evidence.signal {
        return resolve_capacity_price(request, validated, index, sku, at, signal);
    }
    let (expected_service, expected_usage_suffix) = match validated.request.check {
        CheckId::UnattachedTargetGroup => ("AWSELB", "TargetGroup-Hours"),
        CheckId::UnusedCapacityReservation => ("AmazonEC2", "Reservation-Hours"),
    };
    let offer = index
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
                && offer.dimensions().iter().any(|(key, value)| {
                    key == "usagetype" && value.ends_with(expected_usage_suffix)
                })
        })
        .ok_or(UnpricedReason::WrongSku)?;
    let mut dated_rate = None;
    let mut saw_dated_rate = false;
    let mut saw_on_demand = false;
    let mut saw_unit = false;
    let mut saw_currency = false;
    for indexed in offer.rates_at(at) {
        saw_dated_rate = true;
        if indexed.term_type() != "OnDemand" {
            continue;
        }
        saw_on_demand = true;
        let Some(rate) = indexed.as_rate() else {
            continue;
        };
        if rate.unit() != ProductionUnit::Hours {
            continue;
        }
        saw_unit = true;
        if rate.amount().currency() != Currency::USD {
            continue;
        }
        saw_currency = true;
        if dated_rate.replace(rate).is_some() {
            return Err(UnpricedReason::PriceRejected);
        }
    }
    let rate = dated_rate.ok_or(if !saw_dated_rate {
        UnpricedReason::PriceDateMismatch
    } else if !saw_on_demand {
        UnpricedReason::PriceRejected
    } else if !saw_unit {
        UnpricedReason::PriceUnitMismatch
    } else if !saw_currency {
        UnpricedReason::PriceCurrencyMismatch
    } else {
        UnpricedReason::PriceRejected
    })?;
    Ok(ProductionPrice {
        identity: PriceIdentity {
            check: request.check,
            subject: validated.subject,
            scope: validated.subject.scope,
            source: validated.source,
            unit: validated.unit,
            region: validated.subject.region,
            interval: validated.interval,
            provenance: validated.provenance,
            evidence_reference: validated.evidence_reference,
            instance_type: None,
            platform: None,
            tenancy: None,
        },
        quantity: validated.quantity,
        rate,
        source_sha256: *index.source_sha256(),
    })
}

fn resolve_capacity_price(
    request: Request,
    validated: Validated,
    index: &PriceIndex,
    sku: &str,
    at: ProductionPriceDate,
    signal: Signal,
) -> Result<ProductionPrice, UnpricedReason> {
    let Signal::CapacityReservation {
        instance_type: Some(instance_type),
        platform: Some(platform),
        tenancy: Some(tenancy),
        ..
    } = signal
    else {
        return Err(UnpricedReason::PriceEvidenceMismatch);
    };
    let platform_query = match platform {
        InstancePlatform::Linux => Platform::Linux,
        InstancePlatform::Windows => Platform::Windows,
    };
    let ec2_price = price_ec2_hours(
        index,
        Ec2Query {
            partition: Partition::Aws,
            family: EC2_FAMILY,
            instance_type: instance_type.as_str(),
            platform: platform_query,
            region: index.region(),
            operating_system: match platform {
                InstancePlatform::Linux => OperatingSystem::Linux,
                InstancePlatform::Windows => OperatingSystem::Windows,
            },
            tenancy: match tenancy {
                InstanceTenancy::Shared => Tenancy::Shared,
                InstanceTenancy::Dedicated => Tenancy::Dedicated,
                InstanceTenancy::Host => Tenancy::Host,
            },
            license_model: match platform {
                InstancePlatform::Linux => LicenseModel::NoLicenseRequired,
                InstancePlatform::Windows => LicenseModel::LicenseIncluded,
            },
            hours: UsageQuantity::new(
                ProductionUnit::Hours,
                DecimalScaled::from_scaled(validated.quantity),
            )
            .map_err(|_| UnpricedReason::PriceUnitMismatch)?,
            currency: Currency::USD,
            at: PriceInstant::midnight(at),
        },
    )
    .map_err(|_| UnpricedReason::PriceRejected)?;
    if ec2_price.offer().sku() != sku {
        return Err(UnpricedReason::WrongSku);
    }
    let rate = ec2_price
        .rate()
        .as_rate()
        .ok_or(UnpricedReason::PriceRejected)?;
    Ok(ProductionPrice {
        identity: PriceIdentity {
            check: request.check,
            subject: validated.subject,
            scope: validated.subject.scope,
            source: validated.source,
            unit: validated.unit,
            region: validated.subject.region,
            interval: validated.interval,
            provenance: validated.provenance,
            evidence_reference: validated.evidence_reference,
            instance_type: Some(instance_type),
            platform: Some(platform),
            tenancy: Some(tenancy),
        },
        quantity: validated.quantity,
        rate,
        source_sha256: *index.source_sha256(),
    })
}
fn identity_hash(identity: &str) -> u64 {
    identity
        .as_bytes()
        .iter()
        .fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
}

pub fn account_identity(account: &str) -> u64 {
    identity_hash(account)
}

pub fn resource_identity(resource_id: &str) -> u64 {
    identity_hash(resource_id)
}

pub fn region_id(region: &str) -> u64 {
    identity_hash(region)
}

pub fn consume(request: Request, price: Option<ProductionPrice>) -> Assessment {
    let validated = match validate(request) {
        Ok(validated) => validated,
        Err(assessment) => return assessment,
    };
    let Some(now_ms) = current_epoch_ms() else {
        return unknown(request, UnknownReason::StaleInterval);
    };
    let freshness = decide_at(validated, None, now_ms);
    if freshness.decision == Decision::Unknown(UnknownReason::StaleInterval) {
        return freshness;
    }
    let Some(price) = price else {
        return freshness;
    };
    if price.source_sha256 == [0; 32] {
        return unpriced(&validated, UnpricedReason::MissingPriceProvenance);
    }
    if validated.request.evidence.protection != Protection::None {
        return unpriced(&validated, UnpricedReason::ProtectionActive);
    }
    let (instance_type, platform, tenancy) = match validated.request.evidence.signal {
        Some(Signal::CapacityReservation {
            instance_type,
            platform,
            tenancy,
            ..
        }) => (instance_type, platform, tenancy),
        _ => (None, None, None),
    };
    let identity = PriceIdentity {
        check: validated.request.check,
        subject: validated.subject,
        scope: validated.subject.scope,
        source: validated.source,
        unit: validated.unit,
        region: validated.subject.region,
        interval: validated.interval,
        provenance: validated.provenance,
        evidence_reference: validated.evidence_reference,
        instance_type,
        platform,
        tenancy,
    };
    if price.identity != identity || price.quantity != validated.quantity {
        return unpriced(&validated, UnpricedReason::PriceEvidenceMismatch);
    }
    let quantity = match UsageQuantity::new(
        ProductionUnit::Hours,
        DecimalScaled::from_scaled(validated.quantity),
    ) {
        Ok(quantity) => quantity,
        Err(_) => return unpriced(&validated, UnpricedReason::PriceRejected),
    };
    if price.rate.amount().currency() != Currency::USD {
        return unpriced(&validated, UnpricedReason::PriceRejected);
    }
    let priced = match price_quantity(price.rate, quantity) {
        Ok(priced) => priced,
        Err(_) => return unpriced(&validated, UnpricedReason::PriceRejected),
    };
    let quote = Quote {
        subject: validated.subject,
        interval: validated.interval,
        source: validated.source,
        unit: validated.unit,
        provenance: validated.provenance,
        evidence_reference: validated.evidence_reference,
        instance_type,
        platform,
        tenancy,
        price_provenance: Provenance::AwsPrice(source_authority(price.source_sha256)),
        quantity: validated.quantity,
        amount_minor: priced.amount().scaled_units(),
        currency: priced.amount().currency().code(),
        rate_date: PriceDate {
            year: priced.rate_date().year(),
            month: priced.rate_date().month(),
            day: priced.rate_date().day(),
        },
    };
    decide_at(validated, Some(quote), now_ms)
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
        AwsSource::Elbv2DescribeTargetGroups => Some((
            "inventory://elbv2/DescribeTargetGroups",
            "elasticloadbalancing",
            "DescribeTargetGroups",
        )),
        AwsSource::Ec2DescribeCapacityReservations => Some((
            "inventory://ec2/DescribeCapacityReservations",
            "ec2",
            "DescribeCapacityReservations",
        )),
        AwsSource::Other => None,
    }
}

fn kind_name(kind: ResourceKind) -> Option<&'static str> {
    match kind {
        ResourceKind::TargetGroup => Some("AWS::ElasticLoadBalancingV2::TargetGroup"),
        ResourceKind::CapacityReservation => Some("AWS::EC2::CapacityReservation"),
        ResourceKind::Other => None,
    }
}

fn usd_amount_text(usd_micros: u64) -> String {
    let fraction = format!("{:06}", usd_micros % 1_000_000);
    let significant = fraction.trim_end_matches('0').len().max(2);
    let fraction = fraction.chars().take(significant).collect::<String>();
    format!("{}.{}", usd_micros / 1_000_000, fraction)
}

fn unit_name(unit: Unit) -> Option<&'static str> {
    match unit {
        Unit::TargetGroupHours => Some("target-group-hours"),
        Unit::InstanceHours => Some("instance-hours"),
        Unit::Other => None,
    }
}

fn publish(
    assessment: Assessment,
    account: &str,
    region: &str,
    resource_id: &str,
    evidence_reference: EvidenceReference,
) -> Result<SavingsPublication, PublicationError> {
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
    if account_identity(account) != subject.account {
        return Err(PublicationError::AccountMismatch);
    }
    if resource_identity(resource_id) != subject.resource {
        return Err(PublicationError::ResourceMismatch);
    }
    if region_id(region) != subject.region {
        return Err(PublicationError::RegionMismatch);
    }
    if EvidenceReference::from_bytes(assessment.evidence_reference) != evidence_reference {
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
    let amount_text = usd_amount_text(usd_micros);
    let account_id = AccountId::parse(account).map_err(|_| PublicationError::InvalidIdentity)?;
    let inventory_region =
        InventoryRegion::parse(region).map_err(|_| PublicationError::InvalidIdentity)?;
    let kind = kind_name(subject.kind).ok_or(PublicationError::InvalidIdentity)?;
    if !ResourceId::is_valid(resource_id) {
        return Err(PublicationError::InvalidIdentity);
    }
    let subject_key = format!("{account}|{region}|{kind}|{resource_id}");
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
    let period = interval.end_ms;
    let scope_id = format!("aws/{account}");
    let context = EvidenceContext::known(Eligibility::Eligible, scope_id.as_bytes())?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        period,
        1000,
        AmountBasis::Gross { usd_micros },
    )?;
    let rule_version = format!(
        "1:{}:{}:{}",
        subject.scope,
        unit_name(unit).ok_or(PublicationError::InvalidIdentity)?,
        region
    );
    let finding = Finding::new(
        assessment.id.as_str().as_bytes(),
        rule_version.as_bytes(),
        subject_key.as_bytes(),
        evidence_source.as_bytes(),
        evidence_reference,
        period,
        envelope,
    )?;
    let mut findings = FindingLog::new();
    findings.record(&finding)?;
    let recorded = findings
        .entries()
        .first()
        .ok_or(PublicationError::UnboundEvidence)?;

    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        evidence_source.as_bytes(),
    )];
    let scopes = [ScopeOutcomeEvidence::new(
        &scope,
        ScopeOutcome::Complete,
        evidence_source.as_bytes(),
    )];
    let projected = [recorded];
    let links = [(&resource, evidence_source.as_bytes())];
    let bindings = [FindingResourceBinding::new(recorded, &resource)];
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
            observed_at_ms: period,
        },
        &bindings,
    )?;
    let view = builder.finish();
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
        BillingPeriod::Weekly,
    )?;
    let finding_id = recommendation.finding_id();
    if finding_id != finding.stable_id()
        || recommendation.evidence_reference() != evidence_reference
    {
        return Err(PublicationError::UnboundEvidence);
    }
    let csv = encode_savings_csv(&view, &safe_report, &[recommendation])?;
    Ok(SavingsPublication {
        finding_id,
        resource,
        usd_micros,
        csv,
    })
}

pub fn consume_and_publish(
    request: Request,
    price: Option<ProductionPrice>,
    account: &str,
    region: &str,
    resource_id: &str,
    evidence_reference: EvidenceReference,
) -> Result<SavingsPublication, PublicationError> {
    publish(
        consume(request, price),
        account,
        region,
        resource_id,
        evidence_reference,
    )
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

pub fn consume_batch_and_publish(
    requests: &[Request],
    prices: &[Option<ProductionPrice>],
    contexts: &[PublicationContext<'_>],
) -> Result<BatchPublication, BatchPublicationError> {
    if requests.len() != contexts.len() {
        return Err(BatchPublicationError::ContextCountMismatch);
    }
    let assessments = consume_batch(requests, prices)?;
    let mut publications = Vec::new();
    publications
        .try_reserve_exact(assessments.len())
        .map_err(|_| BatchPublicationError::AllocationFailed)?;
    for assessment in &assessments {
        let mut context = None;
        for ((request, price), candidate) in requests.iter().zip(prices).zip(contexts) {
            if consume(*request, *price) != *assessment {
                continue;
            }
            if context.is_some_and(|previous: PublicationContext<'_>| previous != *candidate) {
                return Err(BatchPublicationError::ConflictingContext);
            }
            context = Some(*candidate);
        }
        let Some(context) = context else {
            return Err(BatchPublicationError::ContextCountMismatch);
        };
        if matches!(assessment.decision, Decision::Priced(_)) {
            let publication = publish(
                *assessment,
                context.account,
                context.region,
                context.resource_id,
                context.evidence_reference,
            )?;
            if publications
                .iter()
                .any(|previous: &SavingsPublication| previous.finding_id == publication.finding_id)
            {
                return Err(BatchPublicationError::ConflictingFindingIdentity);
            }
            publications.push(publication);
        }
    }
    Ok(BatchPublication {
        assessments,
        publications,
    })
}
