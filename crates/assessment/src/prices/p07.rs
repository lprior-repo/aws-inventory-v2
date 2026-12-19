use super::p01::{Currency, Money, PriceDate, Unit};
use super::p02::{IndexedRate, PriceIndex, PriceInstant};
use super::rate::{RateQuery, ResolvedRate, resolve_rate};
use inventory_core::inventory::Region;
use thiserror::Error;

mod decision;
#[cfg(inventory_verus)]
#[path = "p07/verus_proofs.rs"]
mod verus_proofs;

pub const RDS_TERM: &str = "OnDemand";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HourBasis {
    Instance,
    Vcpu,
}

pub fn managed_db_hour_basis(rate: &IndexedRate) -> Option<HourBasis> {
    let description = rate.description();
    let vcpu_wording = description.contains("vCPU hour") || description.contains("vCPU-hour");
    let instance_wording =
        description.contains("instance hour") || description.contains("instance-hour");
    if vcpu_wording == instance_wording {
        return None;
    }
    if vcpu_wording {
        Some(HourBasis::Vcpu)
    } else {
        Some(HourBasis::Instance)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseEngine {
    AuroraMySql,
    AuroraPostgres,
    MySql,
    Postgres,
    MariaDb,
    Oracle,
    SqlServer,
}

impl DatabaseEngine {
    pub const fn indexed(self) -> &'static str {
        match self {
            Self::AuroraMySql => "Aurora MySQL",
            Self::AuroraPostgres => "Aurora PostgreSQL",
            Self::MySql => "MySQL",
            Self::Postgres => "PostgreSQL",
            Self::MariaDb => "MariaDB",
            Self::Oracle => "Oracle",
            Self::SqlServer => "SQL Server",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deployment {
    Instance,
    MultiAzInstance,
    Aurora,
    MultiAzCluster,
}

impl Deployment {
    pub const fn indexed(self) -> &'static str {
        match self {
            Self::Instance => "Single-AZ",
            Self::MultiAzInstance => "Multi-AZ",
            Self::Aurora => "Aurora",
            Self::MultiAzCluster => "Multi-AZ DB Cluster",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManagedDbQuery<'a> {
    pub engine: DatabaseEngine,
    pub deployment: Deployment,
    pub region: &'a Region,
    pub sku: &'a str,
    pub dimension_code: &'a str,
    pub cores: u32,
    pub support_start_seconds: i64,
    pub support_end_seconds: i64,
    pub currency: Currency,
    pub at: PriceInstant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ManagedDbPriceError {
    #[error("managed database SKU or rate dimension is unsupported")]
    UnsupportedTier,
    #[error("managed database request has incomplete or invalid dimensions")]
    InvalidInput,
    #[error("managed database offer does not resolve for exact region and dimensions")]
    Unpriced,
    #[error("managed database rate is not an hourly scalar")]
    UnitMismatch,
    #[error("managed database rate description does not name an hour basis")]
    UnresolvedHourBasis,
    #[error("managed database price arithmetic is not exactly representable")]
    Arithmetic,
}

#[derive(Clone, Copy, Debug)]
pub struct ManagedDbPrice<'a> {
    amount: Money,
    rate: ResolvedRate<'a>,
    basis: HourBasis,
    usage_hours_scaled: i128,
    rate_date: PriceDate,
}

impl<'a> ManagedDbPrice<'a> {
    pub const fn amount(&self) -> Money {
        self.amount
    }

    pub const fn usage_hours_scaled(&self) -> i128 {
        self.usage_hours_scaled
    }

    pub const fn hour_basis(&self) -> HourBasis {
        self.basis
    }

    pub const fn rate_date(&self) -> PriceDate {
        self.rate_date
    }

    pub const fn rate(&self) -> &super::p02::IndexedRate {
        self.rate.rate()
    }

    pub const fn source(&self) -> &'a PriceIndex {
        self.rate.source()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn price_managed_db<'a>(
    index: &'a PriceIndex,
    query: ManagedDbQuery<'_>,
) -> Result<ManagedDbPrice<'a>, ManagedDbPriceError> {
    if query.sku.is_empty()
        || query.dimension_code.is_empty()
        || query.cores == 0
        || query.support_start_seconds < 0
        || query.support_end_seconds < query.support_start_seconds
    {
        return Err(ManagedDbPriceError::InvalidInput);
    }
    if !supported_tier(query.sku, query.engine, query.deployment) {
        return Err(ManagedDbPriceError::UnsupportedTier);
    }
    let dimensions = [
        ("regionCode", query.region.as_str()),
        ("databaseEngine", query.engine.indexed()),
        ("deploymentOption", query.deployment.indexed()),
    ];
    let resolved = resolve_rate(
        index,
        RateQuery {
            region: query.region,
            sku: query.sku,
            dimensions: &dimensions,
            term_type: RDS_TERM,
            dimension_code: query.dimension_code,
            currency: query.currency,
            at: query.at,
            tier: 0,
        },
    )
    .map_err(|_| ManagedDbPriceError::Unpriced)?;
    let indexed = resolved.rate();
    let scalar = indexed.as_rate().ok_or(ManagedDbPriceError::UnitMismatch)?;
    if scalar.unit() != Unit::Hours || scalar.amount().currency() != query.currency {
        return Err(ManagedDbPriceError::UnitMismatch);
    }
    let basis = managed_db_hour_basis(indexed).ok_or(ManagedDbPriceError::UnresolvedHourBasis)?;
    let Some(elapsed_seconds) = query
        .support_end_seconds
        .checked_sub(query.support_start_seconds)
    else {
        return Err(ManagedDbPriceError::Arithmetic);
    };
    let usage_hours_scaled = decision::usage_hours_scaled(
        if basis == HourBasis::Vcpu { 1 } else { 0 },
        engine_code(query.engine),
        deployment_code(query.deployment),
        i128::from(query.cores),
        i128::from(elapsed_seconds),
    )
    .ok_or(ManagedDbPriceError::Arithmetic)?;
    let rate_units = scalar.amount().scaled_units();
    let numerator = rate_units
        .checked_mul(usage_hours_scaled)
        .ok_or(ManagedDbPriceError::Arithmetic)?;
    if numerator % 10_000_000_000 != 0 {
        return Err(ManagedDbPriceError::Arithmetic);
    }
    let amount = Money::new(numerator / 10_000_000_000, query.currency);
    Ok(ManagedDbPrice {
        amount,
        rate: resolved,
        basis,
        usage_hours_scaled,
        rate_date: scalar.rate_date(),
    })
}

const fn engine_code(engine: DatabaseEngine) -> u8 {
    match engine {
        DatabaseEngine::AuroraMySql => 1,
        DatabaseEngine::AuroraPostgres => 2,
        DatabaseEngine::MySql => 3,
        DatabaseEngine::Postgres => 4,
        DatabaseEngine::MariaDb => 5,
        DatabaseEngine::Oracle => 6,
        DatabaseEngine::SqlServer => 7,
    }
}

const fn deployment_code(deployment: Deployment) -> u8 {
    match deployment {
        Deployment::Instance => 1,
        Deployment::MultiAzInstance => 2,
        Deployment::Aurora => 3,
        Deployment::MultiAzCluster => 4,
    }
}

fn supported_tier(sku: &str, engine: DatabaseEngine, deployment: Deployment) -> bool {
    !sku.is_empty()
        && matches!(
            (engine, deployment),
            (
                DatabaseEngine::AuroraMySql | DatabaseEngine::AuroraPostgres,
                Deployment::Aurora | Deployment::MultiAzCluster
            ) | (
                DatabaseEngine::MySql | DatabaseEngine::Postgres,
                Deployment::MultiAzCluster
            ) | (_, Deployment::Instance | Deployment::MultiAzInstance)
        )
}
