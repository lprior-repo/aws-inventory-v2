//! One integration-test binary for the targets that link the full sweep/SDK graph.
//! Separate binaries each re-linked that graph (multi-GB per link). `#[path]` keeps every
//! module resolving its own sub-modules relative to this directory, as before.
#[path = "fleet_e2e.rs"]
mod fleet_e2e;
#[path = "graph_rebuild_cli.rs"]
mod graph_rebuild_cli;
#[path = "sweep_ctrl_c.rs"]
mod sweep_ctrl_c;
#[path = "sweep_e2e.rs"]
mod sweep_e2e;
#[path = "sweep_pagination_contract.rs"]
mod sweep_pagination_contract;
#[path = "sweep_record_exact_bounds.rs"]
mod sweep_record_exact_bounds;
#[path = "sweep_tag_endpoint_contract.rs"]
mod sweep_tag_endpoint_contract;
