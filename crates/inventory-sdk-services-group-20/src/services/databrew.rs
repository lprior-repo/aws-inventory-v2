use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "databrew/op_list_jobs.rs"]
mod op_list_jobs;
#[path = "databrew/op_list_projects.rs"]
mod op_list_projects;
#[path = "databrew/op_list_rulesets.rs"]
mod op_list_rulesets;
#[path = "databrew/op_list_schedules.rs"]
mod op_list_schedules;

fn client(context: &Context) -> Result<aws_sdk_databrew::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_databrew::Client>("aws_sdk_databrew", context.max_body_bytes(), || {
        let config = aws_sdk_databrew::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_databrew::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListJobs" | "list_jobs" | "ListProjects" | "list_projects" | "ListRulesets" | "list_rulesets" | "ListSchedules" | "list_schedules")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListJobs" | "list_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_jobs::invoke(context, input)); future.await }
        "ListProjects" | "list_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_projects::invoke(context, input)); future.await }
        "ListRulesets" | "list_rulesets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rulesets::invoke(context, input)); future.await }
        "ListSchedules" | "list_schedules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_schedules::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "databrew"))),
    }
}
