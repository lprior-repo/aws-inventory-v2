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

#[path = "table/age.rs"]
pub mod age;
#[path = "dag/hierarchy.rs"]
pub mod hierarchy;
#[path = "templates.rs"]
pub mod templates;
