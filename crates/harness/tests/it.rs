//! Single integration-test binary for this crate. Each former `tests/*.rs` target re-linked the
//! crate's full dependency graph (multi-GB for the sweep/SDK graph); `#[path]` keeps every module
//! resolving its own sub-modules exactly as it did as a crate root.
#[path = "catalog.rs"]
mod catalog;
#[path = "catalog_universal.rs"]
mod catalog_universal;
#[path = "cli_contract.rs"]
mod cli_contract;
#[path = "data_seed_contract.rs"]
mod data_seed_contract;
#[path = "e2e_command.rs"]
mod e2e_command;
#[path = "head_to_head_native.rs"]
mod head_to_head_native;
#[path = "head_to_head_signals.rs"]
mod head_to_head_signals;
#[path = "install.rs"]
mod install;
#[path = "inventory_seed_data.rs"]
mod inventory_seed_data;
#[path = "inventory_seed_default.rs"]
mod inventory_seed_default;
#[path = "inventory_seed_file.rs"]
mod inventory_seed_file;
#[path = "inventory_seed_guard.rs"]
mod inventory_seed_guard;
#[path = "inventory_seed_limits.rs"]
mod inventory_seed_limits;
#[path = "inventory_seed_scenario.rs"]
mod inventory_seed_scenario;
#[path = "inventory_seed_templates.rs"]
mod inventory_seed_templates;
#[path = "probe.rs"]
mod probe;
#[path = "provenance.rs"]
mod provenance;
#[path = "proxy.rs"]
mod proxy;
#[path = "seed_draft.rs"]
mod seed_draft;
#[path = "seed_recipe_isolation.rs"]
mod seed_recipe_isolation;
#[path = "seed_report.rs"]
mod seed_report;
#[path = "seed_report_live.rs"]
mod seed_report_live;
#[path = "seed_validate.rs"]
mod seed_validate;
#[path = "verify_cloud_control.rs"]
mod verify_cloud_control;
