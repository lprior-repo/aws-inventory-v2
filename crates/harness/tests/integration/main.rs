mod catalog;
mod catalog_universal;
mod cli_contract;
mod data_seed_contract;
mod e2e_command;
mod head_to_head_native;
mod head_to_head_signals;
mod install;
mod inventory_seed_data;
mod inventory_seed_default;
mod inventory_seed_file;
mod inventory_seed_guard;
mod inventory_seed_limits;
mod inventory_seed_scenario;
mod inventory_seed_templates;
#[cfg(all(
    feature = "native-emulator-tests",
    feature = "native-graph-integration"
))]
mod native_graph_inventory;
mod probe;
#[cfg(feature = "native-emulator-tests")]
mod probe_native;
mod provenance;
mod proxy;
mod seed_draft;
#[cfg(feature = "native-emulator-tests")]
mod seed_inventory;
mod seed_recipe_isolation;
mod seed_report;
mod seed_report_live;
mod seed_scenario_corpus;
mod seed_validate;
mod verify_cloud_control;
