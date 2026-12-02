use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "scheduler/op_create_schedule.rs"]
mod op_create_schedule;
#[path = "scheduler/op_create_schedule_group.rs"]
mod op_create_schedule_group;

fn client(context: &Context) -> Result<aws_sdk_scheduler::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_scheduler::Client>("aws_sdk_scheduler", context.max_body_bytes(), || {
        let config = aws_sdk_scheduler::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_scheduler::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateSchedule" | "create_schedule" | "CreateScheduleGroup" | "create_schedule_group")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSchedule" | "create_schedule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_schedule::invoke(context, input)); future.await }
        "CreateScheduleGroup" | "create_schedule_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_schedule_group::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "scheduler"))),
    }
}
