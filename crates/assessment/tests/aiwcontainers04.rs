#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::{Currency, Money};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate, resolve_item_rate};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput, UNKNOWN_SAVINGS_COVERAGE,
    encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wcontainers04::{
    AssessmentItem, CheckId, Classification, ContainerEvidence, ContainerPolicy, ContainerRates,
    ContainerResourceIdentity, NotAssessedReason, Observation, ObservedBool, ObservedI128,
    ObservedInterval, ResourceKind, assess, assess_with_price_index,
};
use inventory_assessment::waste::wcontainers04::{BoundObservation, assess_to_report};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;

const OBSERVED_AT_MS: u64 = 1_735_689_600_000_u64;
const PERIOD: u64 = 202603;
const SOURCE: &[u8] = b"containers://wcontainers04";
const CURRENCY: &str = "USD";
const REGION: &str = "us-east-1";
const CLUSTER_SKU: &str = "M7977BSVFGDUJZ67";
const CLUSTER_TERM: &str = "M7977BSVFGDUJZ67.JRTCKXETXF";
const CLUSTER_DIM: &str = "M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7";
const TERM_ATTRIBUTES: [(&str, &str); 0] = [];
const APPLICABLE_TO: [&str; 0] = [];

fn assert_condition(condition: bool, message: String) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn assert_equal<T: PartialEq + std::fmt::Debug>(left: &T, right: &T) -> Result<(), Box<dyn Error>> {
    if left == right {
        Ok(())
    } else {
        Err(format!("assertion failed: left={left:?}, right={right:?}").into())
    }
}

fn assert_not_equal<T: PartialEq + std::fmt::Debug>(
    left: &T,
    right: &T,
) -> Result<(), Box<dyn Error>> {
    if left != right {
        Ok(())
    } else {
        Err(format!("assertion failed: both values are {left:?}").into())
    }
}

macro_rules! ensure {
    ($condition:expr, $message:expr $(,)?) => {
        assert_condition($condition, format!("{}", $message))?
    };
    ($condition:expr $(,)?) => {
        assert_condition(
            $condition,
            format!("assertion failed: {}", stringify!($condition)),
        )?
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {
        assert_equal(&$left, &$right)?
    };
}

macro_rules! ensure_ne {
    ($left:expr, $right:expr $(,)?) => {
        assert_not_equal(&$left, &$right)?
    };
}

fn fixture_price_index() -> Result<(PriceIndex, Vec<u8>), Box<dyn Error>> {
    fixture_price_index_missing(false)
}

fn fixture_price_index_for_region(
    region: &str,
    location: &str,
    usage_type: &str,
) -> Result<(PriceIndex, Vec<u8>), Box<dyn Error>> {
    let (_, bytes) = fixture_price_index()?;
    let mut document: serde_json::Value = serde_json::from_slice(&bytes)?;
    let product = document
        .get_mut("products")
        .and_then(|products| products.get_mut(CLUSTER_SKU))
        .ok_or("fixture EKS product missing")?;
    let attributes = product
        .get_mut("attributes")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("fixture EKS product attributes missing")?;
    attributes.insert(
        "location".to_owned(),
        serde_json::Value::String(location.to_owned()),
    );
    attributes.insert(
        "regionCode".to_owned(),
        serde_json::Value::String(region.to_owned()),
    );
    attributes.insert(
        "usagetype".to_owned(),
        serde_json::Value::String(usage_type.to_owned()),
    );
    let resolved_bytes = serde_json::to_vec(&document)?;
    let index = ingest_offer_file(Partition::Aws, Region::parse(region)?, &resolved_bytes)?;
    Ok((index, resolved_bytes))
}

fn fixture_price_index_override(
    check: CheckId,
    unit: Option<&str>,
    currency: Option<&str>,
    rate: Option<&str>,
) -> Result<(PriceIndex, Vec<u8>), Box<dyn Error>> {
    let (_, bytes) = fixture_price_index()?;
    let mut document: serde_json::Value = serde_json::from_slice(&bytes)?;
    if check != CheckId::ExtendedSupportPremium {
        return Err("only EKS premium pricing is resolved".into());
    }
    let (sku, dimension) = (CLUSTER_SKU, CLUSTER_DIM);
    let offer = document
        .get_mut("terms")
        .and_then(|terms| terms.get_mut("OnDemand"))
        .and_then(|offers| offers.get_mut(sku))
        .and_then(|offer| offer.get_mut(CLUSTER_TERM))
        .and_then(|term| term.get_mut("priceDimensions"))
        .and_then(|dimensions| dimensions.get_mut(dimension))
        .ok_or("fixture offer dimension missing")?;
    let offer_object = offer
        .as_object_mut()
        .ok_or("fixture offer dimension is not an object")?;
    if let Some(present_unit) = unit {
        offer_object.insert(
            "unit".to_owned(),
            serde_json::Value::String(present_unit.to_owned()),
        );
    }
    if let Some(present_currency) = currency {
        let amount = offer_object
            .get("pricePerUnit")
            .and_then(|prices| prices.get("USD"))
            .cloned()
            .ok_or("fixture USD amount missing")?;
        offer_object.insert(
            "pricePerUnit".to_owned(),
            serde_json::json!({(present_currency): amount}),
        );
    }
    if let Some(present_rate) = rate {
        let prices = offer_object
            .get_mut("pricePerUnit")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or("fixture USD amount missing")?;
        prices.insert(
            "USD".to_owned(),
            serde_json::Value::String(present_rate.to_owned()),
        );
    }
    let resolved_bytes = serde_json::to_vec(&document)?;
    let index = ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &resolved_bytes)?;
    Ok((index, resolved_bytes))
}

fn fixture_price_index_missing(
    missing_eks_premium: bool,
) -> Result<(PriceIndex, Vec<u8>), Box<dyn Error>> {
    use serde_json::json;
    let product = |sku: &str| {
        json!({
            "sku": sku,
            "attributes": {
                "location": "US East (N. Virginia)",
                "locationType": "AWS Region",
                "operation": "ExtendedSupport",
                "regionCode": REGION,
                "servicecode": "AmazonEKS",
                "servicename": "Amazon Elastic Container Service for Kubernetes",
                "tiertype": "HAExtended",
                "usagetype": "USE1-AmazonEKS-Hours:extendedSupport"
            }
        })
    };
    let term = |sku: &str, dimension: &str, unit: &str, description: &str| {
        json!({
            "sku": sku,
            "offerTermCode": "JRTCKXETXF",
            "effectiveDate": "2026-01-01T00:00:00Z",
            "termAttributes": {},
            "priceDimensions": {(dimension): {
                "rateCode": dimension,
                "description": description,
                "unit": unit,
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {"USD": "0.50"}
            }}
        })
    };
    let mut offers = serde_json::Map::new();
    let mut products = serde_json::Map::new();
    if missing_eks_premium {
        let unrelated_sku = "UNRELATED";
        let unrelated_dimension = "UNRELATED.hourly.amount";
        products.insert(unrelated_sku.to_owned(), product(unrelated_sku));
        offers.insert(
            unrelated_sku.to_owned(),
            json!({(format!("{unrelated_sku}.hourly")): {
                "sku": unrelated_sku,
                "offerTermCode": "hourly",
                "effectiveDate": "2026-01-01T00:00:00Z",
                "termAttributes": {},
                "priceDimensions": {(unrelated_dimension): {
                    "rateCode": unrelated_dimension,
                    "description": "unrelated hourly offer",
                    "unit": "Hrs",
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": "0.50"}
                }}
            }}),
        );
    } else {
        products.insert(CLUSTER_SKU.to_owned(), product(CLUSTER_SKU));
        offers.insert(
            CLUSTER_SKU.to_owned(),
            json!({(CLUSTER_TERM): term(CLUSTER_SKU, CLUSTER_DIM, "Hrs", "EKS extended support premium")}),
        );
    }
    let document = json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": products,
        "terms": {"OnDemand": offers}
    });
    let bytes = serde_json::to_vec(&document)?;
    let index = ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &bytes)?;
    Ok((index, bytes))
}

fn candidate() -> RateCandidate<'static> {
    RateCandidate {
        sku: CLUSTER_SKU,
        dimension_code: CLUSTER_DIM,
    }
}

struct QueryFixture<'a> {
    region: Region,
    cluster_candidate: [RateCandidate<'static>; 1],
    cluster_dimensions: [(&'static str, &'a str); 8],
}

impl QueryFixture<'static> {
    fn new() -> Result<Self, Box<dyn Error>> {
        Self::for_region(
            REGION,
            "US East (N. Virginia)",
            "USE1-AmazonEKS-Hours:extendedSupport",
        )
    }
}

impl<'a> QueryFixture<'a> {
    fn for_region(
        region: &'a str,
        location: &'a str,
        usage_type: &'a str,
    ) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            region: Region::parse(region)?,
            cluster_candidate: [candidate()],
            cluster_dimensions: [
                ("location", location),
                ("locationType", "AWS Region"),
                ("operation", "ExtendedSupport"),
                ("regionCode", region),
                ("servicecode", "AmazonEKS"),
                (
                    "servicename",
                    "Amazon Elastic Container Service for Kubernetes",
                ),
                ("tiertype", "HAExtended"),
                ("usagetype", usage_type),
            ],
        })
    }

    fn extended_support_query(&self, at: PriceInstant) -> ItemRateQuery<'_> {
        ItemRateQuery {
            partition: Partition::Aws,
            region: &self.region,
            service_code: "AmazonEKS",
            dimensions: &self.cluster_dimensions,
            candidates: &self.cluster_candidate,
            term_attributes: &TERM_ATTRIBUTES,
            applicable_to: &APPLICABLE_TO,
            term_type: "OnDemand",
            currency: Currency::USD,
            at,
            tier: 0,
        }
    }
}

fn query_fixture_for_region(region: &str) -> Result<QueryFixture<'_>, Box<dyn Error>> {
    match region {
        "us-east-1" => QueryFixture::new(),
        "us-west-2" => QueryFixture::for_region(
            region,
            "US West (Oregon)",
            "USW2-AmazonEKS-Hours:extendedSupport",
        ),
        _ => Err(format!("no EKS pricing fixture for region {region}").into()),
    }
}

fn indexed_rates_for_region(
    index: &PriceIndex,
    fixture: &QueryFixture<'_>,
    at: PriceInstant,
) -> ContainerRates {
    let cluster_query = ItemRateQuery {
        partition: Partition::Aws,
        region: &fixture.region,
        service_code: "AmazonEKS",
        dimensions: &fixture.cluster_dimensions,
        candidates: &fixture.cluster_candidate,
        term_attributes: &TERM_ATTRIBUTES,
        applicable_to: &APPLICABLE_TO,
        term_type: "OnDemand",
        currency: Currency::USD,
        at,
        tier: 0,
    };
    ContainerRates::from_price_index(index, cluster_query)
}

fn indexed_rates(index: &PriceIndex, at: PriceInstant) -> Result<ContainerRates, Box<dyn Error>> {
    let fixture = query_fixture_for_region(index.region().as_str())?;
    Ok(indexed_rates_for_region(index, &fixture, at))
}

fn actual_usd_amount(
    item: &AssessmentItem,
    index: &PriceIndex,
    at: PriceInstant,
) -> Result<(Money, String, u64), Box<dyn Error>> {
    let expected_scaled = match item.classification {
        Classification::Priced {
            monthly_savings_usd_scaled,
        } => monthly_savings_usd_scaled,
        Classification::BelowThreshold {
            monthly_cost_usd_scaled,
        } => monthly_cost_usd_scaled,
        _ => return Err("non-priced assessment item cannot produce a USD quote".into()),
    };
    actual_usd_amount_for_scaled(item, index, at, expected_scaled)
}

fn actual_usd_amount_for_scaled(
    item: &AssessmentItem,
    index: &PriceIndex,
    at: PriceInstant,
    expected_scaled: i128,
) -> Result<(Money, String, u64), Box<dyn Error>> {
    let quantity = match item.check {
        CheckId::ExtendedSupportPremium => item.evidence.extended_support_hours,
        CheckId::IdleFargateProfile => {
            return Err("idle-profile hygiene has no price quantity".into());
        }
    }
    .as_option()
    .ok_or("priced assessment item has no source quantity")?;
    if item.check != CheckId::ExtendedSupportPremium {
        return Err("idle-profile hygiene has no price quote".into());
    }
    let fixture = query_fixture_for_region(&item.identity.region)?;
    let query = fixture.extended_support_query(at);
    let selected = resolve_item_rate(index, query)?;
    let rate = selected.rate();
    if rate.amount().currency() != Currency::USD || rate.amount().scaled_units() < 0 {
        return Err("indexed rate cannot be represented as non-negative USD".into());
    }
    let amount = Money::new(
        rate.amount()
            .scaled_units()
            .checked_mul(quantity)
            .ok_or("indexed assessment amount overflow")?,
        Currency::USD,
    );
    if amount.currency() != Currency::USD || amount.scaled_units() != expected_scaled {
        return Err("price index quote differs from the production assessment".into());
    }
    if amount.scaled_units() % 10_000 != 0 {
        return Err("USD amount exceeds micro-dollar report precision".into());
    }
    let usd_micros = u64::try_from(amount.scaled_units() / 10_000)
        .map_err(|_| "USD amount exceeds report basis")?;
    let next_usd_micros = usd_micros
        .checked_add(1)
        .ok_or("USD amount exceeds report basis")?;
    let rounded_cents = amount
        .scaled_units()
        .checked_add(50_000_000)
        .ok_or("USD display rounding overflow")?
        / 100_000_000;
    let text = format!("{}.{:02}", rounded_cents / 100, rounded_cents % 100);
    if i128::from(usd_micros)
        .checked_mul(10_000)
        .ok_or("USD precision check overflow")?
        > amount.scaled_units()
        || amount.scaled_units()
            >= i128::from(next_usd_micros)
                .checked_mul(10_000)
                .ok_or("USD precision check overflow")?
    {
        return Err("USD report basis loses precision".into());
    }
    Ok((amount, text, usd_micros))
}

fn assess_checked(
    observations: &[Observation],
) -> Result<inventory_assessment::waste::wcontainers04::AssessmentReport, Box<dyn Error>> {
    let (index, _) = fixture_price_index()?;
    assess_index_checked(observations, &index)
}

fn assess_index_checked(
    observations: &[Observation],
    index: &PriceIndex,
) -> Result<inventory_assessment::waste::wcontainers04::AssessmentReport, Box<dyn Error>> {
    let query_fixture = QueryFixture::new()?;
    assess_with_price_index(
        observations,
        index,
        query_fixture.extended_support_query(PriceInstant::parse("2026-03-15T00:00:00Z")?),
    )
    .map_err(|reason| format!("assessment failed: {reason:?}").into())
}

fn resource_key(item: &AssessmentItem) -> Result<ResourceKey, Box<dyn Error>> {
    let kind = match item.check {
        CheckId::ExtendedSupportPremium => "AWS::EKS::Cluster",
        CheckId::IdleFargateProfile => "AWS::EKS::FargateProfile",
    };
    let subject = item.identity.resource_id.as_str();
    Ok(ResourceKey {
        account: AccountId::parse(std::str::from_utf8(&item.identity.account_id)?)?,
        region: Region::parse(&item.identity.region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(subject)?,
    })
}

#[test]
fn check_ids_and_consumer_rule_ids_are_stable() -> Result<(), Box<dyn Error>> {
    ensure_eq!(
        CheckId::ExtendedSupportPremium.as_str(),
        "containers.extended_support_premium"
    );
    ensure_eq!(
        CheckId::IdleFargateProfile.as_str(),
        "containers.idle_fargate_profile"
    );
    let (index, _) = fixture_price_index()?;
    let cluster_report = assess_checked(&[cluster_observation(Some(200), *b"123456789012")])?;
    let cluster_item = cluster_report.items.first().ok_or("cluster item missing")?;
    let (cluster_finding, _) = current_finding(cluster_item, &index)?;
    ensure_eq!(
        CheckId::ExtendedSupportPremium.as_str(),
        "containers.extended_support_premium"
    );
    ensure_eq!(
        cluster_finding.rule_id(),
        b"containers.extended_support_premium".as_slice()
    );
    let profile_report = assess_checked(&[profile_observation(*b"123456789012")])?;
    let profile_item = profile_report.items.first().ok_or("profile item missing")?;
    let (profile_finding, _) = current_finding(profile_item, &index)?;
    ensure_eq!(
        CheckId::IdleFargateProfile.as_str(),
        "containers.idle_fargate_profile"
    );
    ensure_eq!(
        profile_finding.rule_id(),
        b"containers.idle_fargate_profile".as_slice()
    );
    Ok(())
}

fn current_finding(
    item: &AssessmentItem,
    index: &PriceIndex,
) -> Result<(Finding, Option<String>), Box<dyn Error>> {
    let resource_id = item.identity.resource_id.clone();
    let account = std::str::from_utf8(&item.identity.account_id)?;
    let subject = resource_id.clone();
    let rule_version = format!("1-{account}");
    let (coverage_class, reason_code, amount_basis, amount) = match item.classification {
        Classification::HygieneOnly => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
            None,
        ),
        Classification::Priced { .. } => {
            let (_money, amount, usd_micros) =
                actual_usd_amount(item, index, PriceInstant::parse("2026-03-15T00:00:00Z")?)?;
            (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros },
                Some(amount),
            )
        }
        Classification::BelowThreshold { .. } => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
            None,
        ),
        Classification::NotAssessed(
            NotAssessedReason::MissingObservation
            | NotAssessedReason::MissingQuantity
            | NotAssessedReason::MissingRate,
        ) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
            None,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
            None,
        ),
        Classification::NotEligible => {
            return Err("ineligible assessment items do not have report findings".into());
        }
        other => {
            return Err(
                format!("unsupported classification for report projection: {other:?}").into(),
            );
        }
    };
    let mut scope = [0; 16];
    scope[..4].copy_from_slice(b"aws/");
    scope[4..].copy_from_slice(&item.identity.account_id);
    let context = if item.classification
        == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    {
        EvidenceContext::unknown_scope(Eligibility::Eligible)
    } else {
        EvidenceContext::known(Eligibility::Eligible, &scope)?
    };
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class,
        reason_code,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis,
    })?;
    ensure_eq!(
        CheckId::ExtendedSupportPremium.as_str(),
        "containers.extended_support_premium"
    );
    ensure_eq!(
        CheckId::IdleFargateProfile.as_str(),
        "containers.idle_fargate_profile"
    );
    ensure_eq!(
        item.check.as_str().as_bytes(),
        match item.check {
            CheckId::ExtendedSupportPremium => b"containers.extended_support_premium".as_slice(),
            CheckId::IdleFargateProfile => b"containers.idle_fargate_profile".as_slice(),
        }
    );
    let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: item.check.as_str().as_bytes(),
        rule_version: rule_version.as_bytes(),
        subject_key: subject.as_bytes(),
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes(*index.source_sha256()),
        period: PERIOD,
        envelope,
    })?;
    Ok((finding, amount))
}

fn current_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "containers-waste",
            status: if matches!(finding.envelope().amount_basis(), AmountBasis::Gross { .. }) {
                SectionStatus::Complete
            } else {
                SectionStatus::Partial
            },
            findings: &[finding],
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
            source_links: &[(key, SOURCE)],
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &[inventory_assessment::evidence::view::FindingResourceBinding::new(finding, key)],
    )?;
    Ok(builder.finish())
}

fn historical_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let prior = SectionInput {
        id: "containers-waste",
        status: SectionStatus::Partial,
        findings: &[finding],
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
        source_links: &[(key, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    };
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        prior,
        &[inventory_assessment::evidence::view::FindingResourceBinding::new(finding, key)],
    )?;
    let superseded = SectionInput {
        id: "containers-waste",
        status: SectionStatus::Complete,
        findings: &[],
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
        source_links: &[(key, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    };
    builder.replace_section(superseded)?;
    Ok(builder.finish())
}

fn safe_report<'data>(
    view: &AssessmentView<'data>,
    cost_consent: bool,
) -> Result<inventory_assessment::report::redaction::ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let inner_policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    Ok(share_view(view, &inner_policy)?)
}

fn recommendation_for<'a>(
    view: &AssessmentView<'a>,
    item: &AssessmentItem,
    amount: Option<&'a str>,
) -> Result<SavingsRecommendationInput<'a>, Box<dyn Error>> {
    let expected_resource = resource_key(item)?;
    let finding = view
        .findings()
        .find(|finding| finding.resource() == &expected_resource)
        .or_else(|| {
            view.historical_sections()
                .iter()
                .flat_map(|section| section.findings().iter().copied())
                .find(|finding| finding.resource() == &expected_resource)
        })
        .ok_or("view has no finding for assessment resource")?;
    let inner_amount = match item.classification {
        Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
            Some(amount.ok_or("known-price item has no projected amount")?)
        }
        _ => None,
    };
    Ok(SavingsRecommendationInput::new(
        finding,
        inner_amount,
        CURRENCY,
        BillingPeriod::Monthly,
    )?)
}

fn current_csv(item: &AssessmentItem, index: &PriceIndex) -> Result<String, Box<dyn Error>> {
    let key = resource_key(item)?;
    let (finding, _) = current_finding(item, index)?;
    let view = current_view(&finding, &key)?;
    let safe = safe_report(&view, true)?;
    let observation = Observation {
        check: item.check,
        identity: item.identity.clone(),
        evidence: item.evidence,
        rates: indexed_rates(index, PriceInstant::parse("2026-03-15T00:00:00Z")?)?,
        policy: ContainerPolicy::default_policy(),
    };
    let resolved_finding = view.findings().next().ok_or("projected finding missing")?;
    let bound = BoundObservation {
        observation: observation.clone(),
        finding: resolved_finding,
    };
    let queries = QueryFixture::new()?;
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let projection = assess_to_report(&view, &[bound], index, queries.extended_support_query(at))?;
    let inputs = projection.savings_inputs(BillingPeriod::Monthly)?;
    Ok(encode_savings_csv(&view, &safe, &inputs)?)
}

fn cluster_observation(hours: Option<i128>, account_id: [u8; 12]) -> Observation {
    Observation {
        check: CheckId::ExtendedSupportPremium,

        identity: ContainerResourceIdentity {
            account_id,
            region: REGION.to_owned(),
            resource_id: "production-cluster".to_owned(),
        },
        evidence: ContainerEvidence {
            resource_kind: ResourceKind::EksCluster,
            account_id,
            subject_id: 1,
            standard_support_ended_days_ago: ObservedI128::Present(45),
            extended_support_hours: ObservedI128::from_option(hours),
            last_task_days_ago: ObservedI128::Missing,
            running_tasks: ObservedI128::Missing,
            declared_standby_role: ObservedBool::Missing,
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(
                inventory_assessment::waste::wcontainers04::ObservationInterval {
                    start_days_ago: hours.map_or(365, |value| {
                        if value > 0 {
                            value
                                .checked_sub(1i128)
                                .and_then(|item_hours| item_hours.checked_div(24i128))
                                .and_then(|days| days.checked_add(1i128))
                                .unwrap_or(365)
                                .max(365)
                        } else {
                            365
                        }
                    }),
                    end_days_ago: 0,
                    complete: true,
                },
            ),
        },
        policy: ContainerPolicy::default_policy(),
        rates: ContainerRates {
            extended_support_premium_usd_scaled_per_hour: None,
        },
    }
}

fn cluster_without_rate(hours: Option<i128>, account_id: [u8; 12]) -> Observation {
    Observation {
        rates: ContainerRates {
            extended_support_premium_usd_scaled_per_hour: None,
        },
        ..cluster_observation(hours, account_id)
    }
}

fn profile_observation(account_id: [u8; 12]) -> Observation {
    profile_observation_at_idle_days(account_id, 200)
}

fn profile_observation_at_idle_days(account_id: [u8; 12], idle_days: i128) -> Observation {
    profile_observation_at_idle_days_with_standby(
        account_id,
        idle_days,
        ObservedBool::Present(false),
    )
}

fn profile_observation_at_idle_days_with_standby(
    account_id: [u8; 12],
    idle_days: i128,
    standby: ObservedBool,
) -> Observation {
    Observation {
        check: CheckId::IdleFargateProfile,
        identity: ContainerResourceIdentity {
            account_id,
            region: REGION.to_owned(),
            resource_id: format!(
                "arn:aws:eks:{REGION}:{}:fargateprofile/production-cluster/profile-a/0d5e4b10-1234-5678-9abc-def012345678",
                String::from_utf8_lossy(&account_id)
            ),
        },
        evidence: ContainerEvidence {
            resource_kind: ResourceKind::FargateProfile,
            account_id,
            subject_id: 2,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(idle_days),
            running_tasks: ObservedI128::Present(0),
            declared_standby_role: standby,
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(
                inventory_assessment::waste::wcontainers04::ObservationInterval {
                    start_days_ago: 365,
                    end_days_ago: 0,
                    complete: true,
                },
            ),
        },
        policy: ContainerPolicy::default_policy(),
        rates: ContainerRates {
            extended_support_premium_usd_scaled_per_hour: None,
        },
    }
}

fn profile_without_scope(account_id: [u8; 12]) -> Observation {
    Observation {
        evidence: ContainerEvidence {
            dependency_scope_complete: false,
            ..profile_observation(account_id).evidence
        },
        ..profile_observation(account_id)
    }
}

fn assert_valid_rejected_recovery(
    valid: Observation,
    rejected: Observation,
    check: CheckId,
    subject_id: u64,
    rejected_reason: NotAssessedReason,
) -> Result<(), Box<dyn Error>> {
    if check != CheckId::ExtendedSupportPremium {
        return Err("billing recovery helper is only for extended-support premiums".into());
    }
    let (index, _) = fixture_price_index()?;
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let resolved_rates = indexed_rates(&index, at)?;
    let missing_index = if rejected_reason == NotAssessedReason::MissingRate {
        Some(fixture_price_index_missing(true)?.0)
    } else {
        None
    };
    let rejected_rates = if let Some(present_missing_index) = missing_index.as_ref() {
        ContainerRates::from_price_index(
            present_missing_index,
            QueryFixture::new()?.extended_support_query(at),
        )
    } else {
        resolved_rates
    };
    let inner_rejected = Observation {
        rates: rejected_rates,
        ..rejected
    };
    let inner_valid = Observation {
        rates: resolved_rates,
        ..valid
    };
    ensure_eq!(inner_valid.evidence.subject_id, subject_id);
    ensure_eq!(inner_rejected.evidence.subject_id, subject_id);
    let valid_report = assess_checked(std::slice::from_ref(&inner_valid))?;
    ensure_eq!(valid_report.items.len(), 1);
    let valid_item = valid_report
        .items
        .first()
        .ok_or("valid report item missing")?;
    ensure_eq!(valid_item.check, check);
    ensure_eq!(valid_item.evidence.subject_id, subject_id);
    ensure_eq!(
        valid_item.identity.resource_id,
        inner_valid.identity.resource_id
    );
    ensure_eq!(
        valid_item.classification,
        Classification::Priced {
            monthly_savings_usd_scaled: 1_000_000_000_000
        }
    );
    ensure_eq!(valid_report.total_savings, 1_000_000_000_000);
    ensure_eq!(
        current_csv(valid_item, &index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,100.00,USD,monthly,known\r\n")
    );
    let (_finding, report_amount) = current_finding(valid_item, &index)?;
    ensure_eq!(report_amount.as_deref(), Some("100.00"));
    let (priced_amount, _, report_micros) = actual_usd_amount(valid_item, &index, at)?;
    ensure_eq!(priced_amount.currency(), Currency::USD);
    ensure_eq!(priced_amount.scaled_units(), 1_000_000_000_000);
    ensure_eq!(report_micros, 100_000_000);
    ensure_eq!(
        resource_key(valid_item)?.account,
        AccountId::parse("123456789012")?
    );

    let rejected_report = if let Some(present_missing_index) = missing_index.as_ref() {
        assess_index_checked(std::slice::from_ref(&inner_rejected), present_missing_index)?
    } else {
        assess_checked(std::slice::from_ref(&inner_rejected))?
    };
    ensure_eq!(rejected_report.items.len(), 1);
    let rejected_item = rejected_report
        .items
        .first()
        .ok_or("rejected report item missing")?;
    ensure_eq!(rejected_item.check, check);
    ensure_eq!(rejected_item.evidence.subject_id, subject_id);
    ensure_eq!(
        rejected_item.identity.resource_id,
        inner_rejected.identity.resource_id
    );
    ensure_eq!(
        rejected_item.classification,
        Classification::NotAssessed(rejected_reason)
    );
    ensure_eq!(rejected_report.total_savings, 0);
    let rejected_index = missing_index.as_ref().unwrap_or(&index);
    let (rejected_finding, rejected_amount) = current_finding(rejected_item, rejected_index)?;
    ensure!(rejected_amount.is_none());
    let rejected_key = resource_key(rejected_item)?;
    let rejected_view = current_view(&rejected_finding, &rejected_key)?;
    let rejected_recommendation = recommendation_for(&rejected_view, rejected_item, None)?;
    ensure_eq!(
        rejected_recommendation.evidence_reference(),
        EvidenceReference::from_bytes(*rejected_index.source_sha256())
    );
    ensure_eq!(
        current_csv(rejected_item, rejected_index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let recovery_report = assess_checked(std::slice::from_ref(&inner_valid))?;
    ensure_eq!(recovery_report.items.len(), 1);
    let recovery_item = recovery_report
        .items
        .first()
        .ok_or("recovery report item missing")?;
    ensure_eq!(recovery_item.check, check);
    ensure_eq!(recovery_item.evidence.subject_id, subject_id);
    ensure_eq!(
        recovery_item.identity.resource_id,
        inner_valid.identity.resource_id
    );
    ensure_eq!(
        recovery_item.classification,
        Classification::Priced {
            monthly_savings_usd_scaled: 1_000_000_000_000
        }
    );
    ensure_eq!(recovery_report.total_savings, 1_000_000_000_000);
    ensure_eq!(
        current_csv(recovery_item, &index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,100.00,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn zero_support_hours_remains_unpriced_through_public_report_boundary() -> Result<(), Box<dyn Error>>
{
    let (index, _) = fixture_price_index()?;
    let observation = cluster_observation(Some(0), *b"123456789012");
    let report = assess_checked(std::slice::from_ref(&observation))?;
    let item = report.items.first().ok_or("zero-hour assessment missing")?;
    ensure_eq!(
        item.classification,
        Classification::BelowThreshold {
            monthly_cost_usd_scaled: 0
        }
    );
    ensure_eq!(report.total_savings, 0);
    let (finding, amount) = current_finding(item, &index)?;
    ensure!(amount.is_none());
    ensure_eq!(
        finding.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    ensure_eq!(finding.envelope().coverage_class(), CoverageClass::Fresh);
    ensure_eq!(
        current_csv(item, &index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn negative_support_hours_remain_an_invalid_quantity() -> Result<(), Box<dyn Error>> {
    let observation = cluster_observation(Some(-1), *b"123456789012");
    let report = assess_checked(std::slice::from_ref(&observation))?;
    let item = report
        .items
        .first()
        .ok_or("negative-hour assessment missing")?;
    ensure_eq!(
        item.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    ensure_eq!(report.total_savings, 0);
    Ok(())
}

#[test]
fn cluster_valid_rejected_recovery_through_report_boundary() -> Result<(), Box<dyn Error>> {
    assert_valid_rejected_recovery(
        cluster_observation(Some(200), *b"123456789012"),
        cluster_observation(None, *b"123456789012"),
        CheckId::ExtendedSupportPremium,
        1,
        NotAssessedReason::MissingQuantity,
    )
}

#[test]
fn cluster_missing_or_stale_interval_is_unknown_then_recovers_through_report_boundary()
-> Result<(), Box<dyn Error>> {
    let valid = cluster_observation(Some(200), *b"123456789012");
    for rejected in [
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Missing,
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 199,
                        end_days_ago: 1,
                        complete: true,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 365,
                        end_days_ago: 0,
                        complete: false,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 8,
                        end_days_ago: 0,
                        complete: true,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 0,
                        end_days_ago: 1,
                        complete: true,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 0,
                        end_days_ago: 0,
                        complete: true,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
    ] {
        assert_valid_rejected_recovery(
            valid.clone(),
            rejected,
            CheckId::ExtendedSupportPremium,
            1,
            NotAssessedReason::MissingObservation,
        )?;
    }
    let invalid_quantity = assess_checked(&[cluster_observation(Some(-1), *b"123456789012")])?;
    ensure_eq!(invalid_quantity.items.len(), 1);
    ensure_eq!(
        invalid_quantity
            .items
            .first()
            .ok_or("invalid quantity item missing")?
            .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    Ok(())
}

#[test]
fn cluster_missing_price_is_unknown_then_recovers_through_report_boundary()
-> Result<(), Box<dyn Error>> {
    assert_valid_rejected_recovery(
        cluster_observation(Some(200), *b"123456789012"),
        cluster_without_rate(Some(100), *b"123456789012"),
        CheckId::ExtendedSupportPremium,
        1,
        NotAssessedReason::MissingRate,
    )
}

#[test]
fn profile_cleanup_requires_complete_idle_history_and_recovers() -> Result<(), Box<dyn Error>> {
    let valid = profile_observation_at_idle_days(*b"123456789012", 31);
    let invalid = [
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 30,
                        end_days_ago: 0,
                        complete: true,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Missing,
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 365,
                        end_days_ago: 1,
                        complete: true,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 365,
                        end_days_ago: 0,
                        complete: false,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 0,
                        end_days_ago: 1,
                        complete: true,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
        Observation {
            evidence: ContainerEvidence {
                observation_interval: ObservedInterval::Present(
                    inventory_assessment::waste::wcontainers04::ObservationInterval {
                        start_days_ago: 0,
                        end_days_ago: 0,
                        complete: true,
                    },
                ),
                ..valid.evidence
            },
            ..valid.clone()
        },
    ];
    let (index, _) = fixture_price_index()?;
    for current_invalid in invalid {
        let recovered = assess_checked(std::slice::from_ref(&valid))?;
        ensure_eq!(recovered.items.len(), 1);
        let recovered_item = recovered
            .items
            .first()
            .ok_or("recovered interval item missing")?;
        ensure_eq!(recovered_item.classification, Classification::HygieneOnly);
        ensure_eq!(recovered.total_savings, 0);

        let unknown = assess_checked(std::slice::from_ref(&current_invalid))?;
        ensure_eq!(unknown.items.len(), 1);
        let unknown_item = unknown
            .items
            .first()
            .ok_or("unknown interval item missing")?;
        ensure_eq!(
            unknown_item.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        ensure_eq!(
            unknown_item.remediation,
            "unknown: required workload, price, or observation evidence is incomplete"
        );
        ensure_eq!(unknown.total_savings, 0);
        let (finding, amount) = current_finding(unknown_item, &index)?;
        ensure!(amount.is_none());
        let key = resource_key(unknown_item)?;
        let view = current_view(&finding, &key)?;
        ensure_eq!(
            view.findings()
                .next()
                .ok_or("interval finding missing")?
                .amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );
        ensure_eq!(
            current_csv(unknown_item, &index)?,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );

        let final_valid = assess_checked(std::slice::from_ref(&valid))?;
        let final_valid_item = final_valid
            .items
            .first()
            .ok_or("final interval item missing")?;
        ensure_eq!(final_valid_item.classification, Classification::HygieneOnly);
        ensure_eq!(final_valid.total_savings, 0);
    }
    Ok(())
}

#[test]
fn idle_profile_hygiene_never_requires_or_uses_a_billing_rate() -> Result<(), Box<dyn Error>> {
    let (index, _) = fixture_price_index_missing(true)?;
    let profile = profile_observation(*b"123456789012");
    let report = assess_index_checked(std::slice::from_ref(&profile), &index)?;
    ensure_eq!(report.items.len(), 1);
    let item = report
        .items
        .first()
        .ok_or("profile assessment item missing")?;
    ensure_eq!(item.classification, Classification::HygieneOnly);
    ensure_eq!(report.total_savings, 0);
    ensure_eq!(
        current_csv(item, &index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let finding = current_finding(item, &index)?.0;
    let key = resource_key(item)?;
    let view = current_view(&finding, &key)?;
    let safe = safe_report(&view, true)?;
    let bound = BoundObservation {
        observation: profile.clone(),
        finding: view.findings().next().ok_or("hygiene finding missing")?,
    };
    let projection = assess_to_report(
        &view,
        std::slice::from_ref(&bound),
        &index,
        QueryFixture::new()?.extended_support_query(PriceInstant::parse("2026-03-15T00:00:00Z")?),
    )?;
    let inputs = projection.savings_inputs(BillingPeriod::Monthly)?;
    ensure_eq!(inputs.len(), 1);
    ensure_eq!(
        inputs
            .first()
            .ok_or("hygiene savings input missing")?
            .amount(),
        None
    );
    ensure_eq!(
        encode_savings_csv(&view, &safe, &inputs)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn idle_profile_lookback_boundary_and_duplicate_evidence_through_report_boundary()
-> Result<(), Box<dyn Error>> {
    let (index, _) = fixture_price_index()?;
    let account = *b"123456789012";
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let queries = QueryFixture::new()?;
    let valid_seed = assess_checked(&[profile_observation_at_idle_days(account, 31)])?;
    let seed_item = valid_seed
        .items
        .first()
        .ok_or("seed profile item missing")?;
    let (seed_finding, _) = current_finding(seed_item, &index)?;
    let seed_key = resource_key(seed_item)?;
    let seed_view = current_view(&seed_finding, &seed_key)?;
    let seed_safe = safe_report(&seed_view, true)?;

    for (idle_days, expected) in [
        (29, Classification::NotEligible),
        (30, Classification::NotEligible),
        (31, Classification::HygieneOnly),
    ] {
        let observation = profile_observation_at_idle_days(account, idle_days);
        let observations = [observation.clone(), observation.clone()];
        let report = assess_checked(&observations)?;
        if expected == Classification::NotEligible {
            ensure!(report.items.is_empty());
            ensure_eq!(report.total_savings, 0);
            let bound = BoundObservation {
                observation: observation.clone(),
                finding: seed_view
                    .findings()
                    .next()
                    .ok_or("seed hygiene finding missing")?,
            };
            let projection = assess_to_report(
                &seed_view,
                std::slice::from_ref(&bound),
                &index,
                queries.extended_support_query(at),
            )?;
            ensure!(projection.assessment.items.is_empty());
            let inputs = projection.savings_inputs(BillingPeriod::Monthly)?;
            ensure!(inputs.is_empty());
            ensure_eq!(
                encode_savings_csv(&seed_view, &seed_safe, &inputs)?.as_str(),
                SAVINGS_CSV_HEADER
            );
            continue;
        }

        ensure_eq!(report.items.len(), 1);
        let item = report.items.first().ok_or("idle profile item missing")?;
        ensure_eq!(item.check, CheckId::IdleFargateProfile);
        ensure_eq!(item.identity.resource_id, observation.identity.resource_id);
        ensure_eq!(item.identity.account_id, account);
        ensure_eq!(item.evidence, observation.evidence);
        ensure_eq!(item.classification, Classification::HygieneOnly);
        ensure_eq!(report.total_savings, 0);
        let (finding, amount) = current_finding(item, &index)?;
        ensure!(amount.is_none());
        let key = resource_key(item)?;
        let view = current_view(&finding, &key)?;
        let safe = safe_report(&view, true)?;
        let bound = BoundObservation {
            observation: observation.clone(),
            finding: view.findings().next().ok_or("hygiene finding missing")?,
        };
        let duplicate_bounds = [bound.clone(), bound];
        let projection = assess_to_report(
            &view,
            &duplicate_bounds,
            &index,
            queries.extended_support_query(at),
        )?;
        ensure_eq!(projection.assessment.items.len(), 1);
        ensure_eq!(
            projection
                .assessment
                .items
                .first()
                .ok_or("projected item missing")?
                .evidence,
            observation.evidence
        );
        ensure_eq!(
            projection
                .assessment
                .items
                .first()
                .ok_or("projected item missing")?
                .classification,
            Classification::HygieneOnly
        );
        ensure_eq!(projection.assessment.total_savings, 0);
        let inputs = projection.savings_inputs(BillingPeriod::Monthly)?;
        ensure_eq!(inputs.len(), 1);
        ensure_eq!(
            inputs
                .first()
                .ok_or("hygiene savings input missing")?
                .amount(),
            None
        );
        ensure_eq!(
            encode_savings_csv(&view, &safe, &inputs)?,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
    }
    Ok(())
}

#[test]
fn idle_profile_requires_known_non_standby_role_through_report_boundary()
-> Result<(), Box<dyn Error>> {
    let valid = profile_observation(*b"123456789012");
    let missing = Observation {
        evidence: ContainerEvidence {
            declared_standby_role: ObservedBool::Missing,
            ..valid.evidence
        },
        ..valid.clone()
    };
    let standby = Observation {
        evidence: ContainerEvidence {
            declared_standby_role: ObservedBool::Present(true),
            ..valid.evidence
        },
        ..valid.clone()
    };
    let missing_running_tasks = Observation {
        evidence: ContainerEvidence {
            running_tasks: ObservedI128::Missing,
            ..valid.evidence
        },
        ..valid.clone()
    };

    let valid_report = assess_checked(std::slice::from_ref(&valid))?;
    ensure_eq!(valid_report.items.len(), 1);
    ensure_eq!(
        valid_report
            .items
            .first()
            .ok_or("valid profile item missing")?
            .classification,
        Classification::HygieneOnly
    );

    let missing_report = assess_checked(std::slice::from_ref(&missing))?;
    ensure_eq!(missing_report.items.len(), 1);
    ensure_eq!(
        missing_report
            .items
            .first()
            .ok_or("missing-role item missing")?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    ensure!(missing_report.items[0].remediation.starts_with("unknown:"));
    ensure!(!missing_report.items[0].remediation.contains("delete"));
    ensure_eq!(missing_report.total_savings, 0);

    let standby_report = assess_checked(std::slice::from_ref(&standby))?;
    ensure!(standby_report.items.is_empty());
    ensure_eq!(standby_report.total_savings, 0);

    let missing_tasks_report = assess_checked(std::slice::from_ref(&missing_running_tasks))?;
    ensure_eq!(missing_tasks_report.items.len(), 1);
    ensure_eq!(
        missing_tasks_report.items[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    ensure!(
        missing_tasks_report.items[0]
            .remediation
            .starts_with("unknown:")
    );
    ensure!(!missing_tasks_report.items[0].remediation.contains("delete"));
    ensure_eq!(missing_tasks_report.total_savings, 0);
    Ok(())
}

#[test]
fn idle_profile_missing_dependency_scope_is_unknown_then_recovers_through_report_boundary()
-> Result<(), Box<dyn Error>> {
    let (index, _) = fixture_price_index()?;
    let valid = profile_observation(*b"123456789012");
    let incomplete = profile_without_scope(*b"123456789012");
    let valid_report = assess_checked(std::slice::from_ref(&valid))?;
    let hygiene = valid_report.items.first().ok_or("hygiene item missing")?;
    ensure_eq!(hygiene.classification, Classification::HygieneOnly);
    ensure_eq!(valid_report.total_savings, 0);
    let (hygiene_finding, amount) = current_finding(hygiene, &index)?;
    ensure!(amount.is_none());
    let hygiene_key = resource_key(hygiene)?;
    let hygiene_view = current_view(&hygiene_finding, &hygiene_key)?;
    ensure_eq!(
        hygiene_view
            .findings()
            .next()
            .ok_or("hygiene finding missing")?
            .amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    ensure_eq!(
        current_csv(hygiene, &index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let rejected_report = assess_checked(std::slice::from_ref(&incomplete))?;
    let rejected = rejected_report
        .items
        .first()
        .ok_or("rejected item missing")?;
    ensure_eq!(
        rejected.classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    ensure_eq!(rejected_report.total_savings, 0);
    ensure!(rejected.remediation.starts_with("unknown:"));
    let (finding, resolved_amount) = current_finding(rejected, &index)?;
    ensure!(resolved_amount.is_none());
    let rejected_key = resource_key(rejected)?;
    let view = current_view(&finding, &rejected_key)?;
    let rejected_finding = view.findings().next().ok_or("scope finding missing")?;
    ensure_eq!(
        rejected_finding.amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    ensure_eq!(
        rejected_finding.finding().envelope().context().scope(),
        inventory_assessment::evidence::fact::ResourceScope::Unknown
    );
    ensure_eq!(
        rejected_finding.finding().envelope().next_action(),
        inventory_assessment::evidence::fact::NextAction::ResolveScope
    );
    let recommendation = recommendation_for(&view, rejected, None)?;
    ensure_eq!(
        recommendation.evidence_reference(),
        EvidenceReference::from_bytes(*index.source_sha256())
    );
    ensure_eq!(
        current_csv(rejected, &index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    let rejected_safe = safe_report(&view, true)?;
    let rejected_observation = Observation {
        check: rejected.check,
        identity: rejected.identity.clone(),
        evidence: rejected.evidence,
        rates: indexed_rates(&index, PriceInstant::parse("2026-03-15T00:00:00Z")?)?,
        policy: ContainerPolicy::default_policy(),
    };
    let rejected_bound = BoundObservation {
        observation: rejected_observation,
        finding: view.findings().next().ok_or("scope finding missing")?,
    };
    let rejected_projection = assess_to_report(
        &view,
        std::slice::from_ref(&rejected_bound),
        &index,
        QueryFixture::new()?.extended_support_query(PriceInstant::parse("2026-03-15T00:00:00Z")?),
    )?;
    let scope_recovery = assess_to_report(
        &hygiene_view,
        &[BoundObservation {
            observation: incomplete.clone(),
            finding: hygiene_view
                .findings()
                .next()
                .ok_or("hygiene finding missing")?,
        }],
        &index,
        QueryFixture::new()?.extended_support_query(PriceInstant::parse("2026-03-15T00:00:00Z")?),
    )?;
    ensure_eq!(
        scope_recovery.assessment.items[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    ensure_eq!(scope_recovery.assessment.total_savings, 0);
    let rejected_inputs = rejected_projection.savings_inputs(BillingPeriod::Monthly)?;
    ensure_eq!(rejected_inputs.len(), 1);
    ensure_eq!(
        rejected_inputs
            .first()
            .ok_or("rejected savings input missing")?
            .amount(),
        None
    );
    ensure_eq!(
        encode_savings_csv(&view, &rejected_safe, &rejected_inputs)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let recovered_report = assess_checked(std::slice::from_ref(&valid))?;
    let recovered = recovered_report
        .items
        .first()
        .ok_or("recovered item missing")?;
    ensure_eq!(recovered.classification, Classification::HygieneOnly);
    ensure_eq!(recovered_report.total_savings, 0);
    ensure_eq!(
        current_csv(recovered, &index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn fractional_hourly_price_is_preserved_through_report_and_csv() -> Result<(), Box<dyn Error>> {
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let (index, _) =
        fixture_price_index_override(CheckId::ExtendedSupportPremium, None, None, Some("0.50"))?;
    let queries = QueryFixture::new()?;
    let query = queries.extended_support_query(at);
    ensure_eq!(
        indexed_rates(&index, at)?.extended_support_premium_usd_scaled_per_hour,
        Some(5_000_000_000)
    );
    let observation = cluster_observation(Some(200), *b"123456789012");
    let report = assess_with_price_index(std::slice::from_ref(&observation), &index, query)
        .map_err(|reason| format!("fractional-rate assessment failed: {reason:?}"))?;
    let item = report.items.first().ok_or("fractional-rate item missing")?;
    ensure_eq!(report.total_savings, 1_000_000_000_000);
    ensure_eq!(
        item.classification,
        Classification::Priced {
            monthly_savings_usd_scaled: 1_000_000_000_000
        }
    );
    ensure_eq!(
        current_csv(item, &index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,100.00,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn non_east_region_quote_prices_and_projects_only_for_its_matching_region()
-> Result<(), Box<dyn Error>> {
    let region = "us-west-2";
    let (index, _) = fixture_price_index_for_region(
        region,
        "US West (Oregon)",
        "USW2-AmazonEKS-Hours:extendedSupport",
    )?;
    let fixture = QueryFixture::for_region(
        region,
        "US West (Oregon)",
        "USW2-AmazonEKS-Hours:extendedSupport",
    )?;
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let mut observation = cluster_observation(Some(200), *b"123456789012");
    observation.identity.region = region.to_owned();
    let rates = indexed_rates_for_region(&index, &fixture, at);
    ensure_eq!(
        rates.extended_support_premium_usd_scaled_per_hour,
        Some(5_000_000_000)
    );
    observation.rates = rates;

    let wrong_region_query = QueryFixture::new()?;
    ensure_eq!(index.region().as_str(), region);
    ensure!(matches!(
        assess_with_price_index(
            std::slice::from_ref(&observation),
            &index,
            wrong_region_query.extended_support_query(at),
        ),
        Err(NotAssessedReason::MissingRate)
    ));

    let report = assess_with_price_index(
        std::slice::from_ref(&observation),
        &index,
        fixture.extended_support_query(at),
    )
    .map_err(|reason| format!("west-region assessment failed: {reason:?}"))?;
    ensure_eq!(report.items.len(), 1);
    ensure_eq!(report.total_savings, 1_000_000_000_000);
    let item = report
        .items
        .first()
        .ok_or("west-region priced item missing")?;
    ensure_eq!(item.identity.region.as_str(), region);
    ensure_eq!(
        item.classification,
        Classification::Priced {
            monthly_savings_usd_scaled: 1_000_000_000_000
        }
    );

    let (finding, amount) = current_finding(item, &index)?;
    ensure_eq!(amount.as_deref(), Some("100.00"));
    let key = resource_key(item)?;
    ensure_eq!(key.region.as_str(), region);
    let view = current_view(&finding, &key)?;
    let bound = BoundObservation {
        observation: observation.clone(),
        finding: view
            .findings()
            .next()
            .ok_or("west-region finding missing")?,
    };
    let projection = assess_to_report(
        &view,
        std::slice::from_ref(&bound),
        &index,
        fixture.extended_support_query(at),
    )?;
    ensure_eq!(
        projection
            .savings_inputs(BillingPeriod::Monthly)?
            .first()
            .and_then(|input| input.amount())
            .map(|value| value.as_str()),
        Some("100.00")
    );
    let safe = safe_report(&view, true)?;
    ensure_eq!(
        encode_savings_csv(
            &view,
            &safe,
            &projection.savings_inputs(BillingPeriod::Monthly)?
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,100.00,USD,monthly,known\r\n")
    );

    let mut wrong_region_observation = observation;
    wrong_region_observation.identity.region = REGION.to_owned();
    let mismatch = assess_with_price_index(
        std::slice::from_ref(&wrong_region_observation),
        &index,
        fixture.extended_support_query(at),
    )
    .map_err(|reason| format!("wrong-resource-region assessment failed: {reason:?}"))?;
    ensure_eq!(mismatch.total_savings, 0);
    ensure_eq!(
        mismatch
            .items
            .first()
            .ok_or("wrong-region item missing")?
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}

#[test]
fn indexed_premium_rate_is_bound_to_each_observation_region() -> Result<(), Box<dyn Error>> {
    let (index, _) = fixture_price_index()?;
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let query = QueryFixture::new()?;
    let mut west = cluster_observation(Some(200), *b"123456789012");
    west.identity.region = "us-west-2".to_owned();

    let rejected = assess_with_price_index(
        std::slice::from_ref(&west),
        &index,
        query.extended_support_query(at),
    )
    .map_err(|reason| format!("regional mismatch assessment failed: {reason:?}"))?;
    ensure_eq!(rejected.items.len(), 1);
    let rejected_item = rejected.items.first().ok_or("west-region item missing")?;
    ensure_eq!(rejected_item.identity.region.as_str(), "us-west-2");
    ensure_eq!(
        rejected_item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(rejected.total_savings, 0);

    let mut east = cluster_observation(Some(200), *b"123456789012");
    east.identity.resource_id = "production-cluster-east".to_owned();
    let mut west_mixed = west.clone();
    west_mixed.identity.resource_id = "production-cluster-west".to_owned();
    let mixed = assess_with_price_index(
        &[east, west_mixed],
        &index,
        query.extended_support_query(at),
    )
    .map_err(|reason| format!("mixed-region assessment failed: {reason:?}"))?;
    ensure_eq!(mixed.items.len(), 2);
    let east_item = mixed.items.first().ok_or("east-region item missing")?;
    let west_item = mixed.items.get(1).ok_or("west-region item missing")?;
    ensure_eq!(east_item.identity.region.as_str(), REGION);
    ensure_eq!(west_item.identity.region.as_str(), "us-west-2");
    ensure_eq!(
        east_item.classification,
        Classification::Priced {
            monthly_savings_usd_scaled: 1_000_000_000_000
        }
    );
    ensure_eq!(
        west_item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(mixed.total_savings, 1_000_000_000_000);

    let recovered =
        assess_index_checked(&[cluster_observation(Some(200), *b"123456789012")], &index)?;
    ensure_eq!(recovered.items.len(), 1);
    let recovered_item = recovered.items.first().ok_or("recovered item missing")?;
    ensure_eq!(recovered_item.identity.region.as_str(), REGION);
    ensure_eq!(
        recovered_item.classification,
        Classification::Priced {
            monthly_savings_usd_scaled: 1_000_000_000_000
        }
    );
    ensure_eq!(recovered.total_savings, 1_000_000_000_000);
    Ok(())
}

#[test]
fn invalid_indexed_units_and_currency_never_produce_savings() -> Result<(), Box<dyn Error>> {
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let fixture = QueryFixture::new()?;
    for (unit, currency) in [(Some("Seconds"), None), (None, Some("EUR"))] {
        let index =
            fixture_price_index_override(CheckId::ExtendedSupportPremium, unit, currency, None)?.0;
        let observation = cluster_observation(Some(200), *b"123456789012");
        let report = assess_with_price_index(
            std::slice::from_ref(&observation),
            &index,
            fixture.extended_support_query(at),
        )
        .map_err(|reason| format!("{reason:?}"))?;
        ensure_eq!(report.items.len(), 1);
        let item = report.items.first().ok_or("missing-rate item missing")?;
        ensure_eq!(
            item.classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        ensure_eq!(report.total_savings, 0);
        ensure_eq!(
            current_csv(item, &index)?,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
    }
    Ok(())
}

#[test]
fn below_threshold_positive_cost_is_never_published_as_savings() -> Result<(), Box<dyn Error>> {
    let (index, _) = fixture_price_index()?;
    let observation = cluster_observation(Some(199), *b"123456789012");
    let report = assess_checked(std::slice::from_ref(&observation))?;
    let item = report.items.first().ok_or("below-threshold item missing")?;
    ensure_eq!(
        item.classification,
        Classification::BelowThreshold {
            monthly_cost_usd_scaled: 995_000_000_000
        }
    );
    ensure_eq!(report.total_savings, 0);
    let (finding, amount) = current_finding(item, &index)?;
    ensure!(amount.is_none());
    ensure_eq!(
        finding.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    ensure_eq!(finding.envelope().coverage_class(), CoverageClass::Fresh);
    ensure_eq!(
        current_csv(item, &index)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn report_bridge_rejects_wrong_currency_queries_and_foreign_finding_evidence()
-> Result<(), Box<dyn Error>> {
    let (index, index_bytes) = fixture_price_index()?;
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let report = assess_with_price_index(
        &[cluster_observation(Some(200), *b"123456789012")],
        &index,
        QueryFixture::new()?.extended_support_query(at),
    )
    .map_err(|reason| std::io::Error::other(format!("indexed assessment failed: {reason:?}")))?;
    ensure_eq!(
        indexed_rates(&index, at)?.extended_support_premium_usd_scaled_per_hour,
        Some(5_000_000_000)
    );
    ensure_eq!(report.items.len(), 1);
    ensure_eq!(report.total_savings, 1_000_000_000_000);
    let item = report
        .items
        .first()
        .ok_or("priced assessment item missing")?;
    ensure_eq!(
        item.classification,
        Classification::Priced {
            monthly_savings_usd_scaled: 1_000_000_000_000
        }
    );
    let (finding, amount) = current_finding(item, &index)?;
    ensure_eq!(amount.as_deref(), Some("100.00"));
    let key = resource_key(item)?;
    let view = current_view(&finding, &key)?;
    let resolved_finding = view.findings().next().ok_or("projected finding missing")?;
    let observation = Observation {
        check: item.check,
        identity: item.identity.clone(),
        evidence: item.evidence,
        rates: indexed_rates(&index, PriceInstant::parse("2026-03-15T00:00:00Z")?)?,
        policy: ContainerPolicy::default_policy(),
    };
    let bound = BoundObservation {
        observation: observation.clone(),
        finding: resolved_finding,
    };
    let queries = QueryFixture::new()?;
    let control = assess_to_report(
        &view,
        std::slice::from_ref(&bound),
        &index,
        queries.extended_support_query(at),
    )?;
    let control_inputs = control.savings_inputs(BillingPeriod::Monthly)?;
    ensure_eq!(
        control_inputs
            .first()
            .and_then(|input| input.amount())
            .map(|item_amount| item_amount.as_str()),
        Some("100.00")
    );
    let mut wrong_currency_assessment = queries.extended_support_query(at);
    wrong_currency_assessment.currency = Currency::EUR;
    ensure!(matches!(
        assess_with_price_index(
            &[cluster_observation(Some(200), *b"123456789012")],
            &index,
            wrong_currency_assessment,
        ),
        Err(NotAssessedReason::MissingRate)
    ));
    let mut wrong_currency_bridge = queries.extended_support_query(at);
    wrong_currency_bridge.currency = Currency::EUR;
    ensure!(matches!(
        assess_to_report(
            &view,
            std::slice::from_ref(&bound),
            &index,
            wrong_currency_bridge
        ),
        Err(inventory_assessment::waste::wcontainers04::ReportProjectionError::InvalidPriceQuery)
    ));

    let stale_query = queries.extended_support_query(PriceInstant::parse("2026-02-28T23:59:59Z")?);
    ensure!(matches!(
        assess_to_report(&view, std::slice::from_ref(&bound), &index, stale_query),
        Err(inventory_assessment::waste::wcontainers04::ReportProjectionError::FindingBinding)
    ));

    let wrong_period_finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: item.check.as_str().as_bytes(),
        rule_version: b"1-123456789012",
        subject_key: item.identity.resource_id.as_bytes(),
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes(*index.source_sha256()),
        period: 202602,
        envelope: Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: OBSERVED_AT_MS,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross {
                usd_micros: 200_000_000,
            },
        })?,
    })?;
    let wrong_period_view = current_view(&wrong_period_finding, &key)?;
    let wrong_period_bound = BoundObservation {
        observation: observation.clone(),
        finding: wrong_period_view
            .findings()
            .next()
            .ok_or("wrong-period finding missing")?,
    };
    ensure!(matches!(
        assess_to_report(
            &wrong_period_view,
            std::slice::from_ref(&wrong_period_bound),
            &index,
            queries.extended_support_query(at),
        ),
        Err(inventory_assessment::waste::wcontainers04::ReportProjectionError::FindingBinding)
    ));
    let mut foreign_bytes = index_bytes;
    foreign_bytes.push(b' ');
    let foreign_index = ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &foreign_bytes)?;
    ensure_ne!(index.source_sha256(), foreign_index.source_sha256());
    ensure_eq!(
        indexed_rates(&foreign_index, at)?.extended_support_premium_usd_scaled_per_hour,
        Some(5_000_000_000)
    );
    let (foreign, _) = current_finding(item, &foreign_index)?;
    ensure_ne!(
        foreign.selected_provenance().evidence_reference(),
        EvidenceReference::from_bytes(*index.source_sha256())
    );
    let foreign_view = current_view(&foreign, &key)?;
    let foreign_finding = foreign_view
        .findings()
        .next()
        .ok_or("foreign finding missing")?;
    ensure!(matches!(
        assess_to_report(
            &foreign_view,
            &[BoundObservation {
                observation: observation.clone(),
                finding: foreign_finding
            }],
            &index,
            queries.extended_support_query(at),
        ),
        Err(inventory_assessment::waste::wcontainers04::ReportProjectionError::FindingBinding)
    ));
    Ok(())
}

#[test]
fn active_fargate_profile_never_publishes_hygiene_savings() -> Result<(), Box<dyn Error>> {
    let (index, _) = fixture_price_index()?;
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let rates = indexed_rates(&index, at)?;
    let active = Observation {
        evidence: ContainerEvidence {
            running_tasks: ObservedI128::Present(1),
            declared_standby_role: ObservedBool::Present(false),
            ..profile_observation(*b"123456789012").evidence
        },
        rates,
        ..profile_observation(*b"123456789012")
    };
    let report = assess_checked(std::slice::from_ref(&active))?;
    ensure!(report.items.is_empty());
    ensure_eq!(report.total_savings, 0);

    let valid_profile = profile_observation(*b"123456789012");
    let valid_item = assess_checked(std::slice::from_ref(&valid_profile))?;
    let valid_report_item = valid_item
        .items
        .first()
        .ok_or("valid assessment item missing")?;
    let key = resource_key(valid_report_item)?;
    let (finding, _) = current_finding(valid_report_item, &index)?;
    let view = current_view(&finding, &key)?;
    let safe = safe_report(&view, true)?;
    let bound = BoundObservation {
        observation: active.clone(),
        finding: view.findings().next().ok_or("profile finding missing")?,
    };
    let projection = assess_to_report(
        &view,
        std::slice::from_ref(&bound),
        &index,
        QueryFixture::new()?.extended_support_query(at),
    )?;
    ensure!(projection.assessment.items.is_empty());
    ensure_eq!(projection.assessment.total_savings, 0);
    let inputs = projection.savings_inputs(BillingPeriod::Monthly)?;
    ensure!(inputs.is_empty());
    ensure_eq!(
        encode_savings_csv(&view, &safe, &inputs)?.as_str(),
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xC04_2026),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_batch_preserves_policy_results_and_deduplicates_each_check_id(
        cases in prop::collection::vec((0_u16..=400, 0_u8..=64), 1..=8),
    ) {
        let account = *b"123456789012";
        let observation_capacity = cases.len().checked_mul(4)
            .ok_or_else(|| TestCaseError::fail("observation capacity overflow"))?;
        let expected_capacity = cases.len().checked_mul(2)
            .ok_or_else(|| TestCaseError::fail("expected capacity overflow"))?;
        let mut observations = Vec::with_capacity(observation_capacity);
        let mut expected = Vec::with_capacity(expected_capacity);
        let mut expected_total = 0_i128;

        for (position, (hours, idle_days)) in cases.iter().copied().enumerate() {
            let cluster_id = u64::try_from(position)
                .map_err(|_| TestCaseError::fail("cluster position exceeds u64"))?
                .checked_add(1)
                .ok_or_else(|| TestCaseError::fail("cluster ID overflow"))?;
            let cluster_cost = i128::from(hours)
                .checked_mul(5_000_000_000)
                .ok_or_else(|| TestCaseError::fail("cluster cost overflow"))?;
            let cluster_classification = if cluster_cost >= 1_000_000_000_000 {
                expected_total = expected_total.checked_add(cluster_cost)
                    .ok_or_else(|| TestCaseError::fail("expected total overflow"))?;
                Classification::Priced {
                    monthly_savings_usd_scaled: cluster_cost,
                }
            } else {
                Classification::BelowThreshold {
                    monthly_cost_usd_scaled: cluster_cost,
                }
            };
            let mut cluster = cluster_observation(Some(i128::from(hours)), account);
            cluster.identity.resource_id = format!("production-cluster-{cluster_id}");
            cluster.evidence.subject_id = cluster_id;
            cluster.rates = ContainerRates {
                extended_support_premium_usd_scaled_per_hour: Some(5_000_000_000),
            };
            observations.extend([cluster.clone(), cluster.clone()]);
            expected.push((
                CheckId::ExtendedSupportPremium,
                cluster_id,
                cluster.evidence,
                cluster_classification,
            ));

            let mut profile = profile_observation_at_idle_days(account, i128::from(idle_days));
            profile.identity.resource_id = format!(
                "arn:aws:eks:{REGION}:{}:fargateprofile/production-cluster/profile-{cluster_id}/0d5e4b10-1234-5678-9abc-def012345678",
                std::str::from_utf8(&account).map_err(|error| TestCaseError::fail(error.to_string()))?
            );
            profile.evidence.subject_id = cluster_id;
            observations.extend([profile.clone(), profile.clone()]);
            if idle_days > 30 {
                expected.push((
                    CheckId::IdleFargateProfile,
                    profile.evidence.subject_id,
                    profile.evidence,
                    Classification::HygieneOnly,
                ));
            }
        }

        let report = assess(&observations)
            .map_err(|error| TestCaseError::fail(format!("public assessment failed: {error:?}")))?;
        prop_assert_eq!(report.items.len(), expected.len());
        prop_assert_eq!(report.total_savings, expected_total);
        for (actual, (check, subject_id, evidence, classification)) in
            report.items.iter().zip(&expected)
        {
            prop_assert_eq!(actual.check, *check);
            prop_assert_eq!(actual.evidence.subject_id, *subject_id);
            prop_assert_eq!(actual.identity.account_id, account);
            prop_assert_eq!(actual.evidence, *evidence);
            prop_assert_eq!(actual.classification, *classification);
            if *check == CheckId::IdleFargateProfile {
                prop_assert_eq!(
                    actual.remediation,
                    "review Fargate profile selectors and consider consolidation with the owner"
                );
            }
        }
    }
}

#[test]
fn report_boundary_preserves_same_numeric_id_across_accounts() -> Result<(), Box<dyn Error>> {
    let (index, _) = fixture_price_index()?;
    let at = PriceInstant::parse("2026-03-15T00:00:00Z")?;
    let rates = indexed_rates(&index, at)?;
    let first_account = Observation {
        rates,
        ..cluster_observation(Some(200), *b"123456789012")
    };
    let second_account = Observation {
        evidence: ContainerEvidence {
            account_id: *b"999999999999",
            ..cluster_observation(Some(200), *b"123456789012").evidence
        },
        rates,
        ..cluster_observation(Some(200), *b"999999999999")
    };
    let observations = [
        first_account.clone(),
        first_account.clone(),
        second_account.clone(),
    ];
    let report = assess_checked(&observations)?;
    ensure_eq!(report.items.len(), 2);
    let first_item = report.items.first().ok_or("first account item missing")?;
    let second_item = report.items.get(1).ok_or("second account item missing")?;
    ensure_eq!(first_item.evidence, first_account.evidence);
    ensure_eq!(second_item.evidence, second_account.evidence);
    ensure_eq!(report.total_savings, 2_000_000_000_000);
    ensure_ne!(resource_key(first_item)?, resource_key(second_item)?);
    ensure_eq!(
        first_item.evidence.subject_id,
        second_item.evidence.subject_id
    );
    ensure_eq!(first_item.identity.account_id, *b"123456789012");
    ensure_eq!(second_item.identity.account_id, *b"999999999999");
    let (first_finding, _) = current_finding(first_item, &index)?;
    let (second_finding, _) = current_finding(second_item, &index)?;
    ensure_ne!(first_finding.stable_id(), second_finding.stable_id());
    for item in &report.items {
        let account = String::from_utf8_lossy(&item.identity.account_id);
        let (finding, _) = current_finding(item, &index)?;
        ensure_eq!(finding.rule_version(), format!("1-{account}").as_bytes());
        let key = resource_key(item)?;
        ensure_eq!(key.account.as_str(), &*account);
        ensure_eq!(
            current_csv(item, &index)?,
            format!("{SAVINGS_CSV_HEADER}{account},100.00,USD,monthly,known\r\n")
        );
    }
    Ok(())
}

#[test]
fn historical_finding_is_never_priced() -> Result<(), Box<dyn Error>> {
    let (index, _) = fixture_price_index()?;
    let report = assess_checked(&[Observation {
        rates: indexed_rates(&index, PriceInstant::parse("2026-03-15T00:00:00Z")?)?,
        ..cluster_observation(Some(200), *b"123456789012")
    }])?;
    let item = report
        .items
        .first()
        .ok_or("historical assessment item missing")?;
    let key = resource_key(item)?;
    let (finding, amount) = current_finding(item, &index)?;
    let mut historical_scope = [0; 16];
    historical_scope[..4].copy_from_slice(b"aws/");
    historical_scope[4..].copy_from_slice(&item.identity.account_id);
    let historical_envelope =
        Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, &historical_scope)?,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: OBSERVED_AT_MS,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross {
                usd_micros: 200_000_000,
            },
        })?;
    let historical_finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: item.check.as_str().as_bytes(),
        rule_version: finding.rule_version(),
        subject_key: finding.subject_key(),
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes(*index.source_sha256()),
        period: 202602,
        envelope: historical_envelope,
    })?;
    let view = historical_view(&historical_finding, &key)?;
    let safe = safe_report(&view, true)?;
    ensure_eq!(amount.as_deref(), Some("100.00"));
    let next_historical_finding = view
        .historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter().copied())
        .next()
        .ok_or("historical view has no finding")?;
    let historical_observation = Observation {
        check: item.check,
        identity: item.identity.clone(),
        evidence: item.evidence,
        rates: indexed_rates(&index, PriceInstant::parse("2026-03-15T00:00:00Z")?)?,
        policy: ContainerPolicy::default_policy(),
    };
    ensure!(matches!(
        assess_to_report(
            &view,
            &[BoundObservation {
                observation: historical_observation,
                finding: next_historical_finding,
            }],
            &index,
            QueryFixture::new()?
                .extended_support_query(PriceInstant::parse("2026-03-15T00:00:00Z")?),
        ),
        Err(inventory_assessment::waste::wcontainers04::ReportProjectionError::FindingBinding)
    ));
    let recommendation = SavingsRecommendationInput::new(
        next_historical_finding,
        amount.as_deref(),
        CURRENCY,
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        recommendation.amount().map(|value| value.as_str()),
        Some("100.00")
    );
    ensure_eq!(
        recommendation.evidence_reference(),
        EvidenceReference::from_bytes(*index.source_sha256())
    );
    ensure_eq!(
        view.historical_sections()
            .iter()
            .flat_map(|section| section.findings().iter().copied())
            .next()
            .ok_or("historical view has no finding")?
            .amount_basis(),
        AmountBasis::Gross {
            usd_micros: 200_000_000
        },
    );
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;

    ensure_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn invalid_currency_is_rejected_for_index_priced_finding() -> Result<(), Box<dyn Error>> {
    let (index, _) = fixture_price_index()?;
    let report = assess_checked(&[Observation {
        rates: indexed_rates(&index, PriceInstant::parse("2026-03-15T00:00:00Z")?)?,
        ..cluster_observation(Some(200), *b"123456789012")
    }])?;
    let item = report
        .items
        .first()
        .ok_or("priced assessment item missing")?;
    let key = resource_key(item)?;
    let (finding, amount) = current_finding(item, &index)?;
    let view = current_view(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let result = SavingsRecommendationInput::new(
        finding_view,
        amount.as_deref(),
        "US",
        BillingPeriod::Monthly,
    );
    ensure!(result.is_err(), "an invalid currency code must be rejected");
    Ok(())
}
