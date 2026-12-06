//! fastsweep: inventory one AWS account across all enabled regions and load
//! every resource into PostgreSQL in one transaction.
//!
//! Request encoding, SigV4 signing, HTTP/1.1 and PGCOPY tuples come from the
//! `fastpath` crate. This crate adds credentials, endpoints, the scheduler,
//! retries and the PostgreSQL sink.

pub mod chain;
pub mod config;
pub mod creds;
pub mod endpoints;
pub mod lane;
pub mod limits;
pub mod pg;
pub mod pool;
pub mod report;
pub mod retry;
pub mod schedule;
pub mod shard;
pub mod sweep;
pub mod verify;

/// Errors a sweep reports to the user. Messages never include credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Bad command line or configuration value.
    Usage(String),
    /// No usable credentials, or a credential source failed.
    Credentials(String),
    /// Endpoint or region could not be resolved.
    Endpoint(String),
    /// PostgreSQL failed; the sweep is rolled back.
    Database(String),
    /// The sweep itself failed (for example region discovery).
    Sweep(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Usage(m) => write!(f, "usage: {m}"),
            Error::Credentials(m) => write!(f, "credentials: {m}"),
            Error::Endpoint(m) => write!(f, "endpoint: {m}"),
            Error::Database(m) => write!(f, "database: {m}"),
            Error::Sweep(m) => write!(f, "sweep: {m}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
