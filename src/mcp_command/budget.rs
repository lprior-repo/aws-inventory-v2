use super::McpError;
use crate::cli::ReadConnectionArgs;
use inventory_assessment::query::{q03, q09};
use inventory_read::{PageBudget, native::NativeReadOptions};
use serde_json::Value;
use std::time::Duration;

pub(super) fn remaining_deadline_ms(deadline_ms: u64, elapsed: Duration) -> u64 {
    let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
    deadline_ms.saturating_sub(elapsed_ms).max(1)
}

pub(super) fn reader_options(
    connection: &ReadConnectionArgs,
    budget: q09::ToolBudget,
) -> NativeReadOptions {
    let deadline = Duration::from_millis(budget.deadline_ms);
    NativeReadOptions {
        max_connections: connection.connections,
        acquire_timeout: Duration::from_millis(connection.acquire_timeout_ms).min(deadline),
        statement_timeout: Duration::from_millis(connection.statement_timeout_ms).min(deadline),
        max_snapshot_age: Duration::from_millis(connection.snapshot_max_age_ms).min(deadline),
    }
}

pub(super) fn query_budget(budget: q09::ToolBudget, elapsed_ms: u64) -> q03::QueryBudget {
    q03::QueryBudget {
        max_rows: budget.max_rows,
        max_bytes: budget.max_bytes,
        elapsed_ms,
        ..q03::QueryBudget::default()
    }
}

pub(super) fn search_page_budget(
    budget: q09::ToolBudget,
) -> Result<PageBudget, std::num::TryFromIntError> {
    Ok(PageBudget {
        max_rows: u16::try_from(budget.max_rows)?,
        max_bytes: budget.max_bytes,
    })
}

pub(super) fn topology_deadline(budget: q09::ToolBudget) -> Duration {
    Duration::from_millis(budget.deadline_ms)
}

pub(super) fn fits_result_bytes(value: &Value, maximum: usize) -> Result<bool, serde_json::Error> {
    let mut counter = BoundedSize {
        bytes: br#"{"content":[{"type":"text","text":""}]}"#.len(),
        maximum,
        exceeded: false,
    };
    match serde_json::to_writer(&mut counter, value) {
        Ok(()) => Ok(true),
        Err(_) if counter.exceeded => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) fn enforce_result_bytes(value: Value, maximum: usize) -> Result<Value, McpError> {
    match fits_result_bytes(&value, maximum) {
        Ok(true) => Ok(value),
        Ok(false) => Err(McpError::ResultTooLarge),
        Err(error) => Err(error.into()),
    }
}

struct BoundedSize {
    bytes: usize,
    maximum: usize,
    exceeded: bool,
}

impl std::io::Write for BoundedSize {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let escaped = bytes
            .iter()
            .filter(|&&byte| matches!(byte, b'"' | b'\\'))
            .count();
        let Some(total) = self
            .bytes
            .checked_add(bytes.len())
            .and_then(|n| n.checked_add(escaped))
        else {
            self.exceeded = true;
            return Err(std::io::Error::other("result byte count overflow"));
        };
        if total > self.maximum {
            self.exceeded = true;
            return Err(std::io::Error::other("result exceeds its byte budget"));
        }
        self.bytes = total;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
