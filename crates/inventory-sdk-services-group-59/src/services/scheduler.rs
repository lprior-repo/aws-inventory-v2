use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "scheduler/op_list_schedule_groups.rs"]
mod op_list_schedule_groups;
#[path = "scheduler/op_list_schedules.rs"]
mod op_list_schedules;
#[path = "scheduler/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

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
    matches!(operation, "ListScheduleGroups" | "list_schedule_groups" | "ListSchedules" | "list_schedules" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListScheduleGroups" | "list_schedule_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_schedule_groups::invoke(context, input)); future.await }
        "ListSchedules" | "list_schedules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_schedules::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "scheduler"))),
    }
}
