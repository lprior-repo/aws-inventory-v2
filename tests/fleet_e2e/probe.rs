use std::path::PathBuf;

use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};

pub(super) struct Options {
    pub(super) roots: u16,
    pub(super) delay_ms: u16,
    pub(super) payload_bytes: u16,
    pub(super) budget: Value,
    pub(super) binary: Option<PathBuf>,
    pub(super) writer: Value,
}

impl Options {
    pub(super) fn read() -> Result<Self> {
        let roots = super::setting("INVENTORY_FLEET_PROBE_ROOTS", 32, 1..=64)?;
        let delay_ms = super::setting("INVENTORY_FLEET_PROBE_DELAY_MS", 0, 0..=250)?;
        let payload_bytes = super::setting("INVENTORY_FLEET_PROBE_PAYLOAD_BYTES", 0, 0..=2048)?;
        let mut budget = json!({});
        for (name, field, maximum) in [
            ("WORKERS", "execution_workers", 64),
            ("ACTIVE_ACCOUNTS", "active_accounts", 128),
            ("CALLS", "calls_per_account", 512),
            ("GLOBAL_CALLS", "global_calls", 1024),
            ("INITIAL_RPS", "initial_rps", 100_000),
            ("BUCKET_CONCURRENCY", "per_bucket_concurrency", 512),
            ("ACCOUNT_WORKERS", "account_execution_workers", 64),
            ("ACCOUNT_TIMEOUT_SECONDS", "account_timeout_seconds", 80),
            ("IDLE_SECONDS", "max_connection_idle_seconds", 90),
            ("IDLE_PER_HOST", "idle_connections_per_host", 64),
        ] {
            if let Some(value) = optional(name, maximum)? {
                budget
                    .as_object_mut()
                    .context("budget object")?
                    .insert(field.to_owned(), json!(value));
            }
        }
        if let Some(rate) = optional("CEILING_RPS", 100_000)? {
            budget.as_object_mut().context("budget object")?.insert(
                "max_rps_milli".to_owned(),
                json!(rate.checked_mul(1000).context("rate overflow")?),
            );
        }
        if let Some(memory) = optional("MEMORY_MIB", 1024)? {
            budget.as_object_mut().context("budget object")?.insert(
                "page_memory_bytes".to_owned(),
                json!(memory.checked_mul(1_048_576).context("memory overflow")?),
            );
        }
        let binary = std::env::var_os("INVENTORY_FLEET_PROBE_BINARY").map(PathBuf::from);
        let batch = super::setting("INVENTORY_FLEET_PROBE_BATCH", 32, 1..=256)?;
        let lanes = super::setting("INVENTORY_FLEET_PROBE_LANES", 2, 1..=4)?;
        let writer = json!({"lanes":lanes,"max_batch_pages":batch});
        Ok(Self {
            roots,
            delay_ms,
            payload_bytes,
            budget,
            binary,
            writer,
        })
    }
}

fn optional(name: &str, maximum: u32) -> Result<Option<u32>> {
    let key = format!("INVENTORY_FLEET_PROBE_{name}");
    let value = match std::env::var(&key) {
        Ok(value) => value.parse::<u32>()?,
        Err(std::env::VarError::NotPresent) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        (1..=maximum).contains(&value),
        "{key} exceeds the probe bound"
    );
    Ok(Some(value))
}
