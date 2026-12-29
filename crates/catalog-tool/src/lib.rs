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

mod hash;
pub(crate) mod model_source;
pub use model_source::Error as ModelSourceError;
pub(crate) mod report;
pub use report::{ReportError, ReportMode};
pub mod availability;
pub mod classes;
pub mod coverage;
pub mod endpoints;
pub mod iam_policy;
pub mod kind_map;
pub mod manifest;
pub mod names;
pub mod overlay;
pub mod package;
pub mod parent;
pub mod plans;
pub mod relations;
pub mod runtime_catalog;
pub mod smithy;
