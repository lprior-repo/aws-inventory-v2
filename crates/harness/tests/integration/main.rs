#![allow(
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::string_slice,
    clippy::panic,
    clippy::needless_borrow,
    clippy::needless_question_mark,
    clippy::needless_borrowed_reference,
    clippy::duplicate_mod,
    clippy::let_underscore_must_use,
    clippy::needless_borrows_for_generic_args,
    reason = "integration tests assert, then propagate fixture errors with `?`"
)]

mod catalog;
mod catalog_universal;
mod cli_contract;
#[cfg(unix)]
mod data_seed_contract;
mod e2e_command;
#[cfg(unix)]
mod head_to_head_native;
#[cfg(unix)]
mod head_to_head_signals;
#[cfg(unix)]
mod install;
mod inventory_seed_data;
mod inventory_seed_default;
mod inventory_seed_file;
#[cfg(unix)]
mod inventory_seed_guard;
mod inventory_seed_limits;
mod inventory_seed_scenario;
mod inventory_seed_templates;
#[cfg(all(
    feature = "native-emulator-tests",
    feature = "native-graph-integration",
    unix
))]
mod native_graph_inventory;
mod probe;
#[cfg(feature = "native-emulator-tests")]
mod probe_native;
mod provenance;
mod proxy;
#[cfg(unix)]
mod seed_draft;
#[cfg(feature = "native-emulator-tests")]
mod seed_inventory;
mod seed_recipe_isolation;
mod seed_report;
#[cfg(unix)]
mod seed_report_live;
mod seed_scenario_corpus;
#[cfg(unix)]
mod seed_validate;
#[cfg(unix)]
mod verify_cloud_control;
