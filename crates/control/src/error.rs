#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid control value: {0}")]
    Invalid(&'static str),
    #[error("control database operation failed")]
    Database(#[from] sqlx::Error),
    #[error("control database connection failed")]
    Connect,
    #[error("control I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("control JSON is invalid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("control CBOR is invalid: {0}")]
    Cbor(String),
    #[error("control allocation failed")]
    Allocation(#[from] std::collections::TryReserveError),
    #[error("service is already leased by a worker")]
    Busy,
    #[error("service lease was lost or expired")]
    LeaseLost,
    #[error("service name is bound to a different plan, catalog, or shard")]
    ContractMismatch,
    #[error("service admission is closed")]
    Draining,
    #[error("bounded job queue is full")]
    QueueFull,
    #[error("job is not present in this service")]
    NotFound,
    #[error("job has no published report")]
    ReportUnavailable,
    #[error("job report exceeds its byte bound")]
    ReportLimit,
    #[error("control operation exceeded its deadline")]
    Deadline,
    #[error("control operation cancelled")]
    Cancelled,
    #[error("control protocol violation: {0}")]
    Protocol(&'static str),
    #[error("worker task failed")]
    Task,
    #[error("remote control error: {0}")]
    Remote(String),
    #[error("local control authentication failed")]
    Unauthorized,
}

impl Error {
    /// Stable public code. SQL errors and credentials never cross the socket.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) | Self::Json(_) | Self::Cbor(_) => "invalid_request",
            Self::Database(_) | Self::Connect => "database",
            Self::Io(_) => "io",
            Self::Allocation(_) => "capacity",
            Self::Busy => "busy",
            Self::LeaseLost => "lease_lost",
            Self::ContractMismatch => "contract_mismatch",
            Self::Draining => "draining",
            Self::QueueFull => "queue_full",
            Self::NotFound => "not_found",
            Self::ReportUnavailable => "report_unavailable",
            Self::ReportLimit => "report_limit",
            Self::Deadline => "deadline",
            Self::Cancelled => "cancelled",
            Self::Protocol(_) => "protocol",
            Self::Task => "task",
            Self::Remote(_) => "remote",
            Self::Unauthorized => "unauthorized",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
