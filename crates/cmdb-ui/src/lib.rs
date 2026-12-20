extern crate self as cmdb_ui;

pub mod dag;
pub mod data;
pub mod explore;
pub mod frame_harness;
pub mod freshness;
pub mod investigate;
pub mod naming;
pub mod operations;
pub mod portable;

/// Change-age buckets and the recently-changed decision; compiled here so the
/// map builders in `dag` can use them, and shared with the binary's table.
#[path = "table/age.rs"]
pub mod age;
#[path = "dag/hierarchy.rs"]
pub mod hierarchy;
/// The shared theme tokens (`mod.tokens`). The DSL tests load it before the
/// operations and dag scripts, which read those tokens.
#[path = "templates.rs"]
pub mod templates;
