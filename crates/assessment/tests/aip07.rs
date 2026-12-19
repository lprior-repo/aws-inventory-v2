use inventory_assessment::ops::rds_cost::{
    RdsCostError, RdsManagedDbEvidence, SupportWindow, assess_rds_managed_cost,
    resolve_rds_managed_db,
};
use inventory_assessment::ops::rds_lifecycle::EngineId;
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p07::{
    DatabaseEngine, Deployment, HourBasis, ManagedDbPriceError, price_managed_db,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::{Map, Value, json};
use std::error::Error;

const REGION: &str = "us-east-1";
const SKU: &str = "RDS-SKU";
const CODE: &str = "RDS-SKU.TERM.hourly";
const DIMENSION_KEY: &str = "RDS-SKU.TERM.hourly";

fn bytes(deployment: &str, description: &str) -> Result<Vec<u8>, serde_json::Error> {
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
    let value = json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-02-01T00:00:00Z",
        "products": {(SKU): {"sku":SKU,"attributes":{"regionCode":REGION,"databaseEngine":"MySQL","deploymentOption":deployment}}},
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
    assert_eq!(resolved.engine, DatabaseEngine::MySql);
    assert_eq!(resolved.deployment, Deployment::Instance);
    assert_eq!(resolved.region.as_str(), REGION);
    assert_eq!(
        (resolved.support_start_seconds, resolved.support_end_seconds),
        (0, 1800)
    );
    let direct = price_managed_db(&index, resolved)?;
    assert_eq!(direct.hour_basis(), HourBasis::Instance);
    assert_eq!(direct.usage_hours_scaled(), 5_000_000_000);
    assert_eq!(direct.amount().scaled_units(), 50);
    assert_eq!(direct.source().region().as_str(), REGION);
    assert_eq!(
        (
            direct.rate_date().year(),
            direct.rate_date().month(),
            direct.rate_date().day()
        ),
        (2026, 1, 1)
    );
    let consumed = assess_rds_managed_cost(&index, evidence)?;
    assert_eq!(consumed.amount(), direct.amount());
    assert_eq!(consumed.rate().rate_code(), DIMENSION_KEY);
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
    assert!(
        assess_rds_managed_cost(
            &index,
            evidence(&valid_resource, &mysql, Some(2), Some(false), Some(support))?
        )
        .is_ok()
    );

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
    assert!(matches!(
        unsupported,
        Err(RdsCostError::Price(ManagedDbPriceError::UnsupportedTier))
    ));
    let incomplete = assess_rds_managed_cost(
        &index,
        evidence(&valid_resource, &mysql, None, Some(false), Some(support))?,
    );
    assert_eq!(incomplete.err(), Some(RdsCostError::UnverifiedEvidence));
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
    assert_eq!(resolved.engine, DatabaseEngine::MySql);
    assert_eq!(resolved.deployment, Deployment::MultiAzCluster);
    assert_eq!(resolved.region.as_str(), REGION);
    assert_eq!(resolved.cores, 4);
    let priced = assess_rds_managed_cost(&index, evidence)?;
    assert_eq!(priced.hour_basis(), HourBasis::Instance);
    assert_eq!(priced.usage_hours_scaled(), 10_000_000_000);
    assert_eq!(priced.amount().scaled_units(), 100);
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
    assert_eq!(priced.hour_basis(), HourBasis::Vcpu);
    assert_eq!(priced.usage_hours_scaled(), 10_000_000_000);
    assert_eq!(priced.amount().scaled_units(), 100);
    let instance_index = indexed("Single-AZ")?;
    let unpriced = price_managed_db(&instance_index, resolved)?;
    assert_eq!(unpriced.hour_basis(), HourBasis::Instance);
    assert_eq!(unpriced.usage_hours_scaled(), 5_000_000_000);
    assert_eq!(unpriced.amount().scaled_units(), 50);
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
    assert!(matches!(
        price_managed_db(&nameless, resolved),
        Err(ManagedDbPriceError::UnresolvedHourBasis)
    ));
    let conflicting = indexed_with("Single-AZ", "vCPU hour per instance hour")?;
    assert!(matches!(
        price_managed_db(&conflicting, resolved),
        Err(ManagedDbPriceError::UnresolvedHourBasis)
    ));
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
    assert_eq!(
        (resolved.support_start_seconds, resolved.support_end_seconds),
        (1800, 1800)
    );
    let priced = assess_rds_managed_cost(&index, evidence)?;
    assert_eq!(priced.usage_hours_scaled(), 0);
    assert_eq!(priced.amount().scaled_units(), 0);
    assert_eq!(priced.source().region().as_str(), REGION);
    Ok(())
}

#[test]
fn reversed_support_window_is_rejected() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        SupportWindow::new(3600, 1800).err(),
        Some(RdsCostError::UnverifiedEvidence)
    );
    Ok(())
}

#[test]
fn resolver_rejects_invalid_or_unknown_support_and_component_evidence() -> Result<(), Box<dyn Error>>
{
    assert!(SupportWindow::new(10, 10).is_ok());
    assert_eq!(
        SupportWindow::new(10, 9).err(),
        Some(RdsCostError::UnverifiedEvidence)
    );
    let unsupported = resource("AWS::EC2::Instance")?;
    let engine = EngineId::parse("mysql")?;
    let valid = SupportWindow::new(0, 3600)?;
    assert_eq!(
        resolve_rds_managed_db(evidence(
            &unsupported,
            &engine,
            Some(2),
            Some(false),
            Some(valid),
        )?)
        .err(),
        Some(RdsCostError::UnverifiedEvidence),
    );
    Ok(())
}
