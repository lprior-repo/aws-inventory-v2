pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("fleet plan exceeds the {maximum}-byte limit")]
    PlanBytes { maximum: usize },
    #[error("invalid fleet TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid fleet JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported fleet plan version {0}")]
    Version(u32),
    #[error("invalid fleet setting: {0}")]
    Setting(&'static str),
    #[error("invalid target {index}: {field}")]
    Target { index: usize, field: &'static str },
    #[error("duplicate fleet account {0}")]
    DuplicateAccount(String),
    #[error("fleet allocation failed")]
    Allocation(#[from] std::collections::TryReserveError),
    #[error("fleet arithmetic exceeds its checked bound: {0}")]
    Overflow(&'static str),
    #[error("account result does not belong to the fleet plan")]
    UnknownTarget,
    #[error("account result was already recorded")]
    DuplicateResult,
    #[error("account result belongs to a different fleet plan")]
    PlanMismatch,
}
