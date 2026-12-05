mod catalog_models;
mod fleet_e2e;
mod graph_rebuild_cli;
mod product_is_read_only;
mod read_freshness;
mod read_get;
#[path = "../../crates/inventory-read/tests/postgres_support/mod.rs"]
mod read_support;
mod sql_cli;
mod sweep_ctrl_c;
mod sweep_dependencies;
mod sweep_e2e;
mod sweep_pagination_contract;
mod sweep_record_exact_bounds;
mod sweep_tag_endpoint_contract;
