use crate::ops::rds_lifecycle::EngineId;
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p07::{
    DatabaseEngine, Deployment, ManagedDbPrice, ManagedDbPriceError, ManagedDbQuery,
    price_managed_db,
};
use inventory_core::inventory::ResourceKey;
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportWindow {
    start_seconds: i64,
    end_seconds: i64,
}

impl SupportWindow {
    pub fn new(start_seconds: i64, end_seconds: i64) -> Result<Self, RdsCostError> {
        if start_seconds < 0 || end_seconds <= start_seconds {
            return Err(RdsCostError::UnverifiedEvidence);
        }
        Ok(Self {
            start_seconds,
            end_seconds,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RdsManagedDbEvidence<'a> {
    pub resource: &'a ResourceKey,
    pub engine: &'a EngineId,
    pub cores: Option<u32>,
    pub multi_az: Option<bool>,
    pub support: Option<SupportWindow>,
    pub sku: Option<&'a str>,
    pub dimension_code: Option<&'a str>,
    pub currency: Currency,
    pub at: PriceInstant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RdsCostError {
    #[error("RDS evidence is missing, unsupported, or cannot be verified")]
    UnverifiedEvidence,
    #[error("managed database price resolution failed: {0}")]
    Price(#[from] ManagedDbPriceError),
}

pub fn resolve_rds_managed_db(
    evidence: RdsManagedDbEvidence<'_>,
) -> Result<ManagedDbQuery<'_>, RdsCostError> {
    let engine =
        resolve_engine(evidence.engine.as_str()).ok_or(RdsCostError::UnverifiedEvidence)?;
    if !supported_resource_kind(evidence.resource.kind.as_str()) {
        return Err(RdsCostError::UnverifiedEvidence);
    }
    if !supported_inventory_tier(evidence.resource.kind.as_str(), engine) {
        return Err(RdsCostError::Price(ManagedDbPriceError::UnsupportedTier));
    }
    let deployment = resolve_deployment(evidence.resource.kind.as_str(), engine, evidence.multi_az)
        .ok_or(RdsCostError::UnverifiedEvidence)?;
    let cores = evidence.cores.ok_or(RdsCostError::UnverifiedEvidence)?;
    let support = evidence.support.ok_or(RdsCostError::UnverifiedEvidence)?;
    let sku = evidence.sku.ok_or(RdsCostError::UnverifiedEvidence)?;
    let dimension_code = evidence
        .dimension_code
        .ok_or(RdsCostError::UnverifiedEvidence)?;
    if cores == 0 || sku.is_empty() || dimension_code.is_empty() {
        return Err(RdsCostError::UnverifiedEvidence);
    }
    Ok(ManagedDbQuery {
        engine,
        deployment,
        region: &evidence.resource.region,
        sku,
        dimension_code,
        cores,
        support_start_seconds: support.start_seconds,
        support_end_seconds: support.end_seconds,
        currency: evidence.currency,
        at: evidence.at,
    })
}

pub fn assess_rds_managed_cost<'a>(
    index: &'a PriceIndex,
    evidence: RdsManagedDbEvidence<'_>,
) -> Result<ManagedDbPrice<'a>, RdsCostError> {
    let query = resolve_rds_managed_db(evidence)?;
    price_managed_db(index, query).map_err(RdsCostError::Price)
}

fn resolve_engine(engine: &str) -> Option<DatabaseEngine> {
    match engine {
        "aurora-mysql" => Some(DatabaseEngine::AuroraMySql),
        "aurora-postgresql" => Some(DatabaseEngine::AuroraPostgres),
        "mysql" => Some(DatabaseEngine::MySql),
        "postgres" | "postgresql" => Some(DatabaseEngine::Postgres),
        "mariadb" => Some(DatabaseEngine::MariaDb),
        "oracle-ee" | "oracle-se2" | "oracle-se1" => Some(DatabaseEngine::Oracle),
        "sqlserver-ee" | "sqlserver-se" | "sqlserver-ex" | "sqlserver-web" => {
            Some(DatabaseEngine::SqlServer)
        }
        _ => None,
    }
}

fn supported_resource_kind(kind: &str) -> bool {
    matches!(kind, "AWS::RDS::DBInstance" | "AWS::RDS::DBCluster")
}

fn supported_inventory_tier(kind: &str, engine: DatabaseEngine) -> bool {
    match (kind, engine) {
        ("AWS::RDS::DBInstance", DatabaseEngine::AuroraMySql | DatabaseEngine::AuroraPostgres) => {
            false
        }
        ("AWS::RDS::DBCluster", DatabaseEngine::AuroraMySql | DatabaseEngine::AuroraPostgres) => {
            true
        }
        ("AWS::RDS::DBInstance" | "AWS::RDS::DBCluster", _) => true,
        _ => false,
    }
}

fn resolve_deployment(
    kind: &str,
    engine: DatabaseEngine,
    multi_az: Option<bool>,
) -> Option<Deployment> {
    match (kind, engine) {
        ("AWS::RDS::DBInstance", DatabaseEngine::AuroraMySql | DatabaseEngine::AuroraPostgres) => {
            None
        }
        ("AWS::RDS::DBInstance", _) => match multi_az {
            Some(true) => Some(Deployment::MultiAzInstance),
            Some(false) => Some(Deployment::Instance),
            None => None,
        },
        ("AWS::RDS::DBCluster", DatabaseEngine::AuroraMySql | DatabaseEngine::AuroraPostgres) => {
            Some(Deployment::Aurora)
        }
        ("AWS::RDS::DBCluster", _) => Some(Deployment::MultiAzCluster),
        _ => None,
    }
}
