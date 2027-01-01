use super::CallablePlan;
#[cfg(test)]
use super::admission_timing;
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
pub(super) async fn queue(
    schedule: &mut crate::call::Schedule,
    executor: &inventory_engine::limiter::ApiExecutor,
    plan: &CallablePlan<'_>,
    region: &inventory_core::inventory::Region,
) -> Result<(), inventory_engine::limiter::ApiError> {
    let started = tracing::enabled!(target: "inventory_sched", tracing::Level::TRACE)
        .then(std::time::Instant::now);
    let result = schedule.queue(executor).await;
    if let Some(present_started) = started {
        record(wait(
            "schedule_queue",
            plan,
            region,
            present_started.elapsed(),
            result.is_ok(),
        ));
    }
    result
}

pub(super) async fn admit<'gate>(
    gate: &'gate inventory_sdk_runtime::dispatch::Gate,
    plan: &CallablePlan<'_>,
    region: &inventory_core::inventory::Region,
    lane: inventory_sdk_runtime::dispatch::Lane,
) -> inventory_sdk_runtime::dispatch::Ticket<'gate> {
    let started = tracing::enabled!(target: "inventory_sched", tracing::Level::TRACE)
        .then(std::time::Instant::now);
    let ticket = gate
        .admit(
            inventory_sdk_runtime::dispatch::family(plan.service_name(), plan.operation_name()),
            inventory_sdk_runtime::dispatch::region(region.as_str()),
            lane,
        )
        .await;
    if let Some(present_started) = started {
        record(wait(
            "page_admission",
            plan,
            region,
            present_started.elapsed(),
            true,
        ));
    }
    ticket
}

#[cfg(test)]
mod tests;
