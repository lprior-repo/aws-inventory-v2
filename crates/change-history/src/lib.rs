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
#![forbid(unsafe_code)]
#![deny(unused_must_use)]

pub mod diff;
pub mod fixtures;
pub mod model;
pub mod panel;
pub mod query;

pub use diff::{diff_snapshots, diff_two};
pub use model::{
    ChangeCursor, ChangeFilter, ChangePage, ChangeReport, FieldChange, Observation, ResourceChange,
    ResourceTag, SnapshotSet,
};
pub use panel::{render_json, render_panel};
pub use query::{ChangeHistoryQuery, HistoryError, HistoryStore};
