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
        clippy::let_underscore_must_use,
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]

extern crate self as cmdb_ui;

pub mod dag;
pub mod data;
pub mod explore;
pub mod frame_harness;
pub mod freshness;
pub mod investigate;
pub mod naming;
pub mod operations;
pub mod scan_status;
pub mod output;
pub mod portable;

#[path = "table/age.rs"]
pub mod age;
#[path = "dag/hierarchy.rs"]
pub mod hierarchy;
pub mod symmetry;
#[path = "templates.rs"]
pub mod templates;
