#![cfg_attr(
    test,
    allow(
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
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]

#[cfg(test)]
extern crate self as inventory_harness;
pub mod catalog;
#[cfg(all(feature = "runtime-core", unix))]
pub mod e2e;
#[cfg(all(feature = "runtime-core", unix))]
pub mod emulator;
#[cfg(feature = "runtime-core")]
mod files;
#[cfg(all(feature = "runtime", unix))]
pub mod head_to_head;
#[cfg(all(feature = "runtime", unix))]
pub mod install;
#[cfg(feature = "runtime-core")]
pub mod inventory_seed;
pub mod json;
#[cfg(feature = "runtime")]
pub mod package;
#[cfg(feature = "postgres")]
pub mod postgres;
#[cfg(feature = "runtime")]
pub mod probe;
pub mod provenance;
#[cfg(feature = "runtime")]
pub mod proxy;
#[cfg(feature = "runtime")]
pub mod seed;
#[cfg(feature = "runtime-core")]
pub mod verify;

#[derive(Debug, thiserror::Error)]
pub enum HarnessError {
    #[error("{0}")]
    Invalid(String),

    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Json(#[from] serde_json::Error),

    #[cfg(feature = "postgres")]
    #[error("{0}")]
    Sqlx(#[from] sqlx::Error),

    #[cfg(feature = "runtime-core")]
    #[error(transparent)]
    CloudControl(#[from] verify::cloud_control::CloudControlError),
}

impl HarnessError {
    pub fn invalid(reason: impl Into<String>) -> Self {
        Self::Invalid(reason.into())
    }
}
