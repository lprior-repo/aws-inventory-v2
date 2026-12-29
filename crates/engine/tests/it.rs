#![allow(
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
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "branch_relation_authority.rs"]
mod branch_relation_authority;
#[path = "cadence.rs"]
mod cadence;
#[path = "inventory_projection_exit.rs"]
mod inventory_projection_exit;
#[path = "inventory_projection_live.rs"]
mod inventory_projection_live;
#[path = "inventory_projection_tags.rs"]
mod inventory_projection_tags;
#[path = "inventory_schema14.rs"]
mod inventory_schema14;
#[path = "inventory_schema14_postgres.rs"]
mod inventory_schema14_postgres;
#[path = "inventory_tags.rs"]
mod inventory_tags;
#[path = "limiter.rs"]
mod limiter;
#[path = "list_reference_authority.rs"]
mod list_reference_authority;
#[path = "postgres_claim_index.rs"]
mod postgres_claim_index;
#[path = "postgres_claim_probe.rs"]
mod postgres_claim_probe;
#[path = "postgres_connection.rs"]
mod postgres_connection;
#[path = "postgres_dependency.rs"]
mod postgres_dependency;
#[path = "postgres_interrupted_init.rs"]
mod postgres_interrupted_init;
#[path = "postgres_page.rs"]
mod postgres_page;
#[path = "postgres_projection_capacity.rs"]
mod postgres_projection_capacity;
#[path = "postgres_reconcile_probe.rs"]
mod postgres_reconcile_probe;
#[path = "postgres_references.rs"]
mod postgres_references;
#[path = "postgres_resource_probe.rs"]
mod postgres_resource_probe;
#[path = "postgres_schema_upgrade.rs"]
mod postgres_schema_upgrade;
#[path = "postgres_work.rs"]
mod postgres_work;
#[path = "retained_quota.rs"]
mod retained_quota;
#[path = "schema_registry_parity.rs"]
mod schema_registry_parity;
#[path = "serve_resolution.rs"]
mod serve_resolution;
#[path = "sql_policy.rs"]
mod sql_policy;
#[path = "sql_postgres.rs"]
mod sql_postgres;
#[path = "sql_security.rs"]
mod sql_security;
#[path = "work_scope_routing.rs"]
mod work_scope_routing;
