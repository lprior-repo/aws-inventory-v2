#[cfg(test)]
extern crate self as inventory_harness;
pub mod catalog;
pub mod e2e;
pub mod emulator;
mod files;
pub mod head_to_head;
pub mod install;
pub mod inventory_seed;
pub mod json;
pub mod package;
pub mod postgres;
pub mod probe;
pub mod provenance;
pub mod proxy;
pub mod seed;
pub mod verify;

#[derive(Debug, thiserror::Error)]
pub enum HarnessError {
    #[error("{0}")]
    Invalid(String),

    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Json(#[from] serde_json::Error),

    #[error("{0}")]
    Sqlx(#[from] sqlx::Error),

    #[error(transparent)]
    CloudControl(#[from] verify::cloud_control::CloudControlError),
}

impl HarnessError {
    pub fn invalid(reason: impl Into<String>) -> Self {
        Self::Invalid(reason.into())
    }
}
