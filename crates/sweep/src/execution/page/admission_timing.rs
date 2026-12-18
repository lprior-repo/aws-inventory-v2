use super::*;
use std::time::Duration;

pub(super) struct Wait<'a> {
    pub(super) kind: &'static str,
    pub(super) service: &'a str,
    pub(super) operation: &'a str,
    pub(super) region: &'a str,
    pub(super) wait_us: u128,
    pub(super) succeeded: bool,
}

pub(super) fn wait<'a>(
    kind: &'static str,
    plan: &'a CallablePlan<'_>,
    region: &'a inventory_core::inventory::Region,
    duration: Duration,
    succeeded: bool,
) -> Wait<'a> {
    Wait {
        kind,
        service: plan.service_name(),
        operation: plan.operation_name(),
        region: region.as_str(),
        wait_us: duration.as_micros(),
        succeeded,
    }
}

pub(super) fn record(wait: Wait<'_>) {
    tracing::trace!(target: "inventory_sched", kind = wait.kind,
        service = wait.service, operation = wait.operation,
        region = wait.region, wait_us = wait.wait_us, ok = wait.succeeded);
}

#[cfg(test)]
mod tests;
