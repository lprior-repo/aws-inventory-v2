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

use inventory_assessment::ops::rds_cost::{
    RdsCostError, RdsManagedDbEvidence, SupportWindow, assess_rds_managed_cost,
    resolve_rds_managed_db,
};
use inventory_assessment::ops::rds_lifecycle::EngineId;
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p07::{
    DatabaseEngine, Deployment, HourBasis, ManagedDbPriceError, ManagedDbQuery, price_managed_db,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fmt::Debug;

const REGION: &str = "us-east-1";
const SKU: &str = "RDS-SKU";
const CODE: &str = "RDS-SKU.TERM.hourly";
const DIMENSION_KEY: &str = "RDS-SKU.TERM.hourly";

fn ensure(condition: bool, message: impl std::fmt::Display) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.to_string().into())
    }
}

fn ensure_equal<T: Debug + PartialEq>(
    actual: T,
    expected: T,
    expression: impl std::fmt::Display,
) -> Result<(), Box<dyn Error>> {
    ensure(
        actual == expected,
        format!("{expression}: {actual:?} != {expected:?}"),
    )
}

macro_rules! ensure_eq {
    ($actual:expr, $expected:expr, $message:expr $(,)?) => {
        ensure_equal($actual, $expected, $message)
    };
    ($actual:expr, $expected:expr $(,)?) => {
        ensure_equal($actual, $expected, stringify!($actual == $expected))
    };
}

fn ensure_matches<T: Debug>(
    actual: T,
    matches: impl FnOnce(&T) -> bool,
    message: &str,
) -> Result<(), Box<dyn Error>> {
    ensure(matches(&actual), format!("{message}: {actual:?}"))
}

fn bytes(deployment: &str, description: &str) -> Result<Vec<u8>, serde_json::Error> {
    bytes_with_service_code(deployment, description, Some("AmazonRDS"))
}

fn bytes_with_service_code(
    deployment: &str,
    description: &str,
    service_code: Option<&str>,
) -> Result<Vec<u8>, serde_json::Error> {
    bytes_with_engine_and_service_code("MySQL", deployment, description, service_code)
}

fn bytes_with_engine_and_service_code(
    engine: &str,
    deployment: &str,
    description: &str,
    service_code: Option<&str>,
) -> Result<Vec<u8>, serde_json::Error> {
    let mut dimensions = Map::new();
    dimensions.insert(
        DIMENSION_KEY.into(),
        json!({"rateCode":DIMENSION_KEY,"description":description,"unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000000100"}}),
    );
    let term = json!({
        "sku": SKU,
        "offerTermCode": "TERM",
        "effectiveDate": "2026-01-01",
        "termAttributes": {},
        "priceDimensions": Value::Object(dimensions),
    });
    let mut sku_terms = Map::new();
    sku_terms.insert("RDS-SKU.TERM".into(), term);
    let mut by_sku = Map::new();
    by_sku.insert(SKU.into(), Value::Object(sku_terms));
    let mut attributes = Map::new();
    attributes.insert("regionCode".into(), json!(REGION));
    attributes.insert("databaseEngine".into(), json!(engine));
    attributes.insert("deploymentOption".into(), json!(deployment));
    if let Some(present_service_code) = service_code {
        attributes.insert("servicecode".into(), json!(present_service_code));
    }
    let value = json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-02-01T00:00:00Z",
        "products": {(SKU): {"sku":SKU,"attributes":Value::Object(attributes)}},
        "terms": {"OnDemand": Value::Object(by_sku)},
    });
    serde_json::to_vec(&value)
}

fn indexed(deployment: &str) -> Result<PriceIndex, Box<dyn Error>> {
    indexed_with(deployment, "Database instance hour")
}

fn indexed_with(deployment: &str, description: &str) -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &bytes(deployment, description)?,
    )?)
}

fn indexed_with_engine(engine: &str, deployment: &str) -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &bytes_with_engine_and_service_code(
            engine,
            deployment,
            "Database instance hour",
            Some("AmazonRDS"),
        )?,
    )?)
}

fn indexed_with_service_code(
    deployment: &str,
    description: &str,
    service_code: Option<&str>,
) -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &bytes_with_service_code(deployment, description, service_code)?,
    )?)
}

fn direct_query<'a>(
    region: &'a Region,
    engine: DatabaseEngine,
    deployment: Deployment,
    at: PriceInstant,
) -> ManagedDbQuery<'a> {
    ManagedDbQuery {
        engine,
        deployment,
        region,
        sku: SKU,
        dimension_code: CODE,
        cores: 2,
        support_start_seconds: 0,
        support_end_seconds: 3600,
        currency: Currency::USD,
        at,
    }
}

fn resource(kind: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse(REGION)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse("db-prod")?,
    })
}

fn evidence<'a>(
    resource: &'a ResourceKey,
    engine: &'a EngineId,
    cores: Option<u32>,
    multi_az: Option<bool>,
    support: Option<SupportWindow>,
) -> Result<RdsManagedDbEvidence<'a>, Box<dyn Error>> {
    Ok(RdsManagedDbEvidence {
        resource,
        engine,
        cores,
        multi_az,
        support,
        sku: Some(SKU),
        dimension_code: Some(CODE),
        currency: Currency::USD,
        at: PriceInstant::parse("2026-02-01T00:00:00Z")?,
    })
}

#[test]
fn public_api_and_inventory_boundary_price_partial_support_hours() -> Result<(), Box<dyn Error>> {
    let index = indexed("Single-AZ")?;
    let resource = resource("AWS::RDS::DBInstance")?;
    let engine = EngineId::parse("mysql")?;
    let support = SupportWindow::new(0, 1800)?;
    let evidence = evidence(&resource, &engine, Some(2), Some(false), Some(support))?;
    let resolved = resolve_rds_managed_db(evidence)?;
    ensure_eq!(resolved.engine, DatabaseEngine::MySql, "engine")?;
    ensure_eq!(resolved.deployment, Deployment::Instance, "deployment")?;
    ensure_eq!(resolved.region.as_str(), REGION, "region")?;
    ensure_eq!(
        (resolved.support_start_seconds, resolved.support_end_seconds),
        (0, 1800),
        "support interval",
    )?;
    let direct = price_managed_db(&index, resolved)?;
    ensure_eq!(direct.hour_basis(), HourBasis::Instance, "basis")?;
    ensure_eq!(direct.usage_hours_scaled(), 5_000_000_000, "usage")?;
    ensure_eq!(direct.amount().scaled_units(), 50, "amount")?;
    ensure_eq!(direct.source().region().as_str(), REGION, "region")?;
    ensure_eq!(
        (
            direct.rate_date().year(),
            direct.rate_date().month(),
            direct.rate_date().day(),
        ),
        (2026, 1, 1),
        "rate date",
    )?;
    let consumed = assess_rds_managed_cost(&index, evidence)?;
    ensure_eq!(consumed.amount(), direct.amount(), "consumed amount")?;
    ensure_eq!(consumed.rate().rate_code(), DIMENSION_KEY, "rate code")?;
    Ok(())
}

#[test]
fn direct_public_api_valid_then_adverse_tiers_fail_closed() -> Result<(), Box<dyn Error>> {
    let region = Region::parse(REGION)?;
    let at = PriceInstant::parse("2026-02-01T00:00:00Z")?;
    let valid_index = indexed("Single-AZ")?;
    let valid = price_managed_db(
        &valid_index,
        direct_query(&region, DatabaseEngine::MySql, Deployment::Instance, at),
    )?;
    ensure_eq!(valid.amount().scaled_units(), 100, "valid direct amount")?;

    for engine in [DatabaseEngine::AuroraMySql, DatabaseEngine::AuroraPostgres] {
        for deployment in [Deployment::Instance, Deployment::MultiAzInstance] {
            let adverse_index = indexed_with_engine(engine.indexed(), deployment.indexed())?;
            let adverse = price_managed_db(
                &adverse_index,
                direct_query(&region, engine, deployment, at),
            );
            ensure_eq!(
                adverse.err(),
                Some(ManagedDbPriceError::UnsupportedTier),
                "adverse direct tier",
            )?;
        }
    }
    Ok(())
}

#[test]
fn public_boundary_requires_amazon_rds_service_identity() -> Result<(), Box<dyn Error>> {
    let resource = resource("AWS::RDS::DBInstance")?;
    let engine = EngineId::parse("mysql")?;
    let support = SupportWindow::new(0, 3600)?;
    let evidence = evidence(&resource, &engine, Some(2), Some(false), Some(support))?;
    let valid_index = indexed("Single-AZ")?;
    let valid = assess_rds_managed_cost(&valid_index, evidence)?;
    ensure_eq!(valid.amount().scaled_units(), 100, "valid amount")?;

    for service_code in [Some("AmazonEC2"), None] {
        let index = indexed_with_service_code("Single-AZ", "Database instance hour", service_code)?;
        ensure_eq!(
            assess_rds_managed_cost(&index, evidence).err(),
            Some(RdsCostError::Price(ManagedDbPriceError::Unpriced)),
            "service identity",
        )?;
    }
    Ok(())
}

#[test]
fn unsupported_tier_after_success_is_unverified_without_stale_publication()
-> Result<(), Box<dyn Error>> {
    let index = indexed("Single-AZ")?;
    let unsupported_component = resource("AWS::RDS::DBInstance")?;
    let unsupported_engine = EngineId::parse("aurora-mysql")?;
    let support = SupportWindow::new(0, 3600)?;
    let valid_resource = resource("AWS::RDS::DBInstance")?;
    let mysql = EngineId::parse("mysql")?;
    ensure(
        assess_rds_managed_cost(
            &index,
            evidence(&valid_resource, &mysql, Some(2), Some(false), Some(support))?,
        )
        .is_ok(),
        "valid evidence",
    )?;

    let unsupported = assess_rds_managed_cost(
        &index,
        evidence(
            &unsupported_component,
            &unsupported_engine,
            Some(2),
            Some(false),
            Some(support),
        )?,
    );
    ensure_matches(
        unsupported,
        |result| {
            matches!(
                result,
                Err(RdsCostError::Price(ManagedDbPriceError::UnsupportedTier))
            )
        },
        "unsupported tier",
    )?;
    let incomplete = assess_rds_managed_cost(
        &index,
        evidence(&valid_resource, &mysql, None, Some(false), Some(support))?,
    );
    ensure_eq!(
        incomplete.err(),
        Some(RdsCostError::UnverifiedEvidence),
        "incomplete",
    )?;
    Ok(())
}

#[test]
fn cluster_component_resolves_engine_region_cores_and_prices() -> Result<(), Box<dyn Error>> {
    let index = indexed("Multi-AZ DB Cluster")?;
    let cluster = resource("AWS::RDS::DBCluster")?;
    let engine = EngineId::parse("mysql")?;
    let support = SupportWindow::new(0, 3600)?;
    let evidence = evidence(&cluster, &engine, Some(4), None, Some(support))?;
    let resolved = resolve_rds_managed_db(evidence)?;
    ensure_eq!(resolved.engine, DatabaseEngine::MySql, "engine")?;
    ensure_eq!(
        resolved.deployment,
        Deployment::MultiAzCluster,
        "deployment",
    )?;
    ensure_eq!(resolved.region.as_str(), REGION, "region")?;
    ensure_eq!(resolved.cores, 4, "cores")?;
    let priced = assess_rds_managed_cost(&index, evidence)?;
    ensure_eq!(priced.hour_basis(), HourBasis::Instance, "basis")?;
    ensure_eq!(priced.usage_hours_scaled(), 10_000_000_000, "usage")?;
    ensure_eq!(priced.amount().scaled_units(), 100, "amount")?;
    Ok(())
}

#[test]
fn vcpu_wording_scales_by_cores_and_instance_wording_does_not() -> Result<(), Box<dyn Error>> {
    let vcpu_index = indexed_with("Single-AZ", "Database vCPU hour on demand")?;
    let resource = resource("AWS::RDS::DBInstance")?;
    let engine = EngineId::parse("mysql")?;
    let support = SupportWindow::new(0, 1800)?;
    let evidence = evidence(&resource, &engine, Some(2), Some(false), Some(support))?;
    let resolved = resolve_rds_managed_db(evidence)?;
    let priced = price_managed_db(&vcpu_index, resolved)?;
    ensure_eq!(priced.hour_basis(), HourBasis::Vcpu, "basis")?;
    ensure_eq!(priced.usage_hours_scaled(), 10_000_000_000, "usage")?;
    ensure_eq!(priced.amount().scaled_units(), 100, "amount")?;
    let instance_index = indexed("Single-AZ")?;
    let unpriced = price_managed_db(&instance_index, resolved)?;
    ensure_eq!(unpriced.hour_basis(), HourBasis::Instance, "basis")?;
    ensure_eq!(unpriced.usage_hours_scaled(), 5_000_000_000, "usage")?;
    ensure_eq!(unpriced.amount().scaled_units(), 50, "amount")?;
    Ok(())
}

#[test]
fn ambiguous_or_unnamed_hour_basis_wording_is_rejected() -> Result<(), Box<dyn Error>> {
    let nameless = indexed_with("Single-AZ", "Data processing charge")?;
    let resource = resource("AWS::RDS::DBInstance")?;
    let engine = EngineId::parse("mysql")?;
    let support = SupportWindow::new(0, 1800)?;
    let evidence = evidence(&resource, &engine, Some(2), Some(false), Some(support))?;
    let resolved = resolve_rds_managed_db(evidence)?;
    ensure_matches(
        price_managed_db(&nameless, resolved),
        |result| matches!(result, Err(ManagedDbPriceError::UnresolvedHourBasis)),
        "nameless basis",
    )?;
    let conflicting = indexed_with("Single-AZ", "vCPU hour per instance hour")?;
    ensure_matches(
        price_managed_db(&conflicting, resolved),
        |result| matches!(result, Err(ManagedDbPriceError::UnresolvedHourBasis)),
        "conflicting basis",
    )?;
    Ok(())
}

#[test]
fn zero_hour_support_prices_as_free_of_charge() -> Result<(), Box<dyn Error>> {
    let index = indexed("Single-AZ")?;
    let resource = resource("AWS::RDS::DBInstance")?;
    let engine = EngineId::parse("mysql")?;
    let zero_window = SupportWindow::new(1800, 1800)?;
    let evidence = evidence(&resource, &engine, Some(2), Some(false), Some(zero_window))?;
    let resolved = resolve_rds_managed_db(evidence)?;
    ensure_eq!(
        (resolved.support_start_seconds, resolved.support_end_seconds),
        (1800, 1800),
        "support interval",
    )?;
    let priced = assess_rds_managed_cost(&index, evidence)?;
    ensure_eq!(priced.usage_hours_scaled(), 0, "usage")?;
    ensure_eq!(priced.amount().scaled_units(), 0, "amount")?;
    ensure_eq!(priced.source().region().as_str(), REGION, "region")?;
    Ok(())
}

#[test]
fn reversed_support_window_is_rejected() -> Result<(), Box<dyn Error>> {
    ensure_eq!(
        SupportWindow::new(3600, 1800).err(),
        Some(RdsCostError::UnverifiedEvidence),
        "reversed interval",
    )?;
    Ok(())
}

#[test]
fn adverse_tier_fails_first_then_fresh_two_core_recovery_succeeds() -> Result<(), Box<dyn Error>> {
    let index = indexed("Single-AZ")?;
    let resource = resource("AWS::RDS::DBInstance")?;
    let support = SupportWindow::new(0, 1800)?;
    let aurora = EngineId::parse("aurora-mysql")?;
    let adverse = evidence(&resource, &aurora, Some(2), Some(false), Some(support))?;
    ensure_eq!(
        assess_rds_managed_cost(&index, adverse).err(),
        Some(RdsCostError::Price(ManagedDbPriceError::UnsupportedTier)),
        "unsupported tier",
    )?;
    let mysql = EngineId::parse("mysql")?;
    let recovery = evidence(&resource, &mysql, Some(2), Some(false), Some(support))?;
    let priced = assess_rds_managed_cost(&index, recovery)?;
    ensure_eq!(priced.hour_basis(), HourBasis::Instance, "basis")?;
    ensure_eq!(priced.usage_hours_scaled(), 5_000_000_000, "usage")?;
    ensure_eq!(priced.amount().scaled_units(), 50, "amount")?;
    Ok(())
}

#[derive(Clone, Copy)]
struct ExpectedPrice {
    usage: Option<i128>,
    amount: Option<i128>,
}

impl ExpectedPrice {
    const fn exact(usage: i128, amount: i128) -> Self {
        Self {
            usage: Some(usage),
            amount: Some(amount),
        }
    }

    const fn unrepresentable() -> Self {
        Self {
            usage: None,
            amount: None,
        }
    }
}

#[derive(Clone, Copy)]
struct ProrationCase {
    seconds: i64,
    instance: ExpectedPrice,
    vcpu: ExpectedPrice,
}

#[test]
fn exact_proration_holds_and_unrepresentable_durations_fail_closed() -> Result<(), Box<dyn Error>> {
    let resource = resource("AWS::RDS::DBInstance")?;
    let engine = EngineId::parse("mysql")?;
    let cases = [
        ProrationCase {
            seconds: 0,
            instance: ExpectedPrice::exact(0, 0),
            vcpu: ExpectedPrice::exact(0, 0),
        },
        ProrationCase {
            seconds: 1,
            instance: ExpectedPrice::unrepresentable(),
            vcpu: ExpectedPrice::unrepresentable(),
        },
        ProrationCase {
            seconds: 1799,
            instance: ExpectedPrice::unrepresentable(),
            vcpu: ExpectedPrice::unrepresentable(),
        },
        ProrationCase {
            seconds: 1800,
            instance: ExpectedPrice::exact(5_000_000_000, 50),
            vcpu: ExpectedPrice::exact(10_000_000_000, 100),
        },
        ProrationCase {
            seconds: 3598,
            instance: ExpectedPrice::unrepresentable(),
            vcpu: ExpectedPrice::unrepresentable(),
        },
        ProrationCase {
            seconds: 3599,
            instance: ExpectedPrice::unrepresentable(),
            vcpu: ExpectedPrice::unrepresentable(),
        },
        ProrationCase {
            seconds: 3600,
            instance: ExpectedPrice::exact(10_000_000_000, 100),
            vcpu: ExpectedPrice::exact(20_000_000_000, 200),
        },
        ProrationCase {
            seconds: 5400,
            instance: ExpectedPrice::exact(15_000_000_000, 150),
            vcpu: ExpectedPrice::exact(30_000_000_000, 300),
        },
    ];
    for case in cases {
        let seconds = case.seconds;
        let ExpectedPrice {
            usage: instance_usage,
            amount: instance_amount,
        } = case.instance;
        let ExpectedPrice {
            usage: vcpu_usage,
            amount: vcpu_amount,
        } = case.vcpu;
        let support = SupportWindow::new(0, seconds)?;
        let resolved = resolve_rds_managed_db(evidence(
            &resource,
            &engine,
            Some(2),
            Some(false),
            Some(support),
        )?)?;
        let instance_index = indexed("Single-AZ")?;
        let instance = price_managed_db(&instance_index, resolved);
        match (instance_usage, instance_amount) {
            (Some(usage), Some(expected_amount)) => {
                let priced = instance?;
                ensure_eq!(
                    priced.amount().scaled_units(),
                    expected_amount,
                    "instance amount",
                )?;
                ensure_eq!(priced.usage_hours_scaled(), usage, "instance usage")?;
            }
            (None, None) => ensure_eq!(
                instance.err(),
                Some(ManagedDbPriceError::Arithmetic),
                format!("instance basis seconds={seconds}"),
            )?,
            _ => return Err("instance usage and amount expectations must agree".into()),
        }
        let next_resolved = resolve_rds_managed_db(evidence(
            &resource,
            &engine,
            Some(2),
            Some(false),
            Some(support),
        )?)?;
        let vcpu_index = indexed_with("Single-AZ", "Database vCPU hour on demand")?;
        let vcpu = price_managed_db(&vcpu_index, next_resolved);
        match (vcpu_usage, vcpu_amount) {
            (Some(usage), Some(expected_amount)) => {
                let priced = vcpu?;
                ensure_eq!(priced.hour_basis(), HourBasis::Vcpu, "vcpu basis")?;
                ensure_eq!(
                    priced.amount().scaled_units(),
                    expected_amount,
                    "vcpu amount",
                )?;
                ensure_eq!(priced.usage_hours_scaled(), usage, "vcpu usage")?;
            }
            (None, None) => ensure_eq!(
                vcpu.err(),
                Some(ManagedDbPriceError::Arithmetic),
                format!("vcpu basis seconds={seconds}"),
            )?,
            _ => return Err("vcpu usage and amount expectations must agree".into()),
        }
    }
    Ok(())
}

#[test]
fn resolver_rejects_invalid_or_unknown_support_and_component_evidence() -> Result<(), Box<dyn Error>>
{
    ensure(
        SupportWindow::new(10, 10).is_ok(),
        "equal endpoints are valid",
    )?;
    ensure_eq!(
        SupportWindow::new(10, 9).err(),
        Some(RdsCostError::UnverifiedEvidence),
        "reversed support window",
    )?;
    let unsupported = resource("AWS::EC2::Instance")?;
    let engine = EngineId::parse("mysql")?;
    let valid = SupportWindow::new(0, 3600)?;
    ensure_eq!(
        resolve_rds_managed_db(evidence(
            &unsupported,
            &engine,
            Some(2),
            Some(false),
            Some(valid),
        )?)
        .err(),
        Some(RdsCostError::UnverifiedEvidence),
        "unsupported resource kind",
    )?;
    Ok(())
}

#[test]
fn direct_price_preserves_representable_scaled_limit() -> Result<(), Box<dyn Error>> {
    let bytes = String::from_utf8(bytes("Single-AZ", "Database instance hour")?)?;
    let inner_bytes = bytes.replace(
        "\"0.0000000100\"",
        "\"17014118346046923173168730371.5884105727\"",
    );
    let region = Region::parse(REGION)?;
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        inner_bytes.as_bytes(),
    )?;
    let at = PriceInstant::parse("2026-02-01T00:00:00Z")?;
    let query = direct_query(&region, DatabaseEngine::MySql, Deployment::Instance, at);
    let priced = price_managed_db(&index, query)?;
    ensure_eq!(
        priced.usage_hours_scaled(),
        10_000_000_000,
        "one-hour usage"
    )?;
    ensure_eq!(
        priced.amount().scaled_units(),
        i128::MAX,
        "exact maximum amount"
    )?;
    ensure_eq!(
        price_managed_db(
            &index,
            ManagedDbQuery {
                support_end_seconds: 7200,
                ..query
            }
        )
        .err(),
        Some(ManagedDbPriceError::Arithmetic),
        "true overflow"
    )?;
    ensure_eq!(
        price_managed_db(
            &index,
            ManagedDbQuery {
                support_end_seconds: 1800,
                ..query
            }
        )
        .err(),
        Some(ManagedDbPriceError::Arithmetic),
        "half-maximum is inexact"
    )?;
    Ok(())
}
