mod bounds;
mod policy;
mod reader;
mod run;
mod value;

#[cfg(test)]
mod test_peer;

pub use bounds::{Bounds, BoundsError, Budget};
pub use policy::{PolicyError, validate};
pub use reader::ReaderUrl;
pub use reader::policy::ReaderPolicyError;
pub use run::{SqlResult, run, run_until_cancelled};
pub use value::SqlValue;
pub use value::binary::BinaryError;

pub const MAX_SQL_BYTES: usize = 65_536;

#[derive(Debug, thiserror::Error)]
pub enum SqlError {
    #[error(transparent)]
    Policy(#[from] policy::PolicyError),
    #[error(transparent)]
    Bounds(#[from] bounds::BoundsError),
    #[error(transparent)]
    ReaderPolicy(#[from] reader::policy::ReaderPolicyError),
    #[error(transparent)]
    Binary(#[from] value::binary::BinaryError),
    #[error("the SQL reader requires PostgreSQL 18 or newer")]
    UnsupportedServerVersion,
    #[error("SQL query cancelled")]
    Cancelled,
    #[error("SQL connection or transaction step exceeded time bound")]
    Timeout,
    #[error("SQL query exceeded time bound")]
    StatementTimeout,
    #[error("SQL result allocation failed")]
    Allocation,
    #[error("PostgreSQL query failed: {0}")]
    Database(#[from] sqlx::Error),
}
