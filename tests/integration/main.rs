#![allow(
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::too_many_arguments,
    clippy::unusual_byte_groupings,
    dead_code,
    clippy::duplicate_mod,
    reason = "integration tests assert, then propagate errors with `?`"
)]

macro_rules! check {
    ($condition:expr, $($message:tt)+) => {
        if !$condition {
            Err::<(), _>(anyhow::anyhow!($($message)+))?;
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {
        check_eq!($left, $right, "{} != {}", stringify!($left), stringify!($right))
    };
    ($left:expr, $right:expr, $($message:tt)+) => {
        match (&$left, &$right) {
            (left, right) if left != right => Err::<(), _>(anyhow::anyhow!(
                "{} (left {left:?}, right {right:?})",
                format_args!($($message)+)
            ))?,
            _ => {}
        }
    };
}

fn decode_report(mut bytes: &[u8]) -> anyhow::Result<serde_json::Value> {
    let report = ciborium::from_reader(&mut bytes)?;
    anyhow::ensure!(bytes.is_empty(), "trailing bytes after CBOR report");
    Ok(report)
}

mod aix05_portable;
mod asof_sql_cli;
mod catalog_models;
mod cost_cli;
mod fleet_e2e;
mod graph_rebuild_cli;
mod mcp_cli;
mod product_is_read_only;
mod query_cli;
mod query_library_cli;
mod read_freshness;
mod read_get;
#[expect(
    dead_code,
    reason = "the CLI uses a subset of the shared PostgreSQL fixtures"
)]
#[path = "../../crates/inventory-read/tests/postgres_support/mod.rs"]
mod read_support;
mod report_cli;
#[cfg(unix)]
mod shutdown_signal;
mod snapshot_cli;
mod sql_cli;
mod sweep_ctrl_c;
mod sweep_dependencies;
mod sweep_e2e;
mod sweep_pagination_contract;
mod sweep_record_exact_bounds;
mod sweep_tag_endpoint_contract;
