use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListJobs" | "list_jobs" => true,
        "ListProjects" | "list_projects" => true,
        "ListRulesets" | "list_rulesets" => true,
        "ListSchedules" | "list_schedules" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListJobs" | "list_jobs" => op_list_jobs::invoke(context, input).await,
        "ListProjects" | "list_projects" => op_list_projects::invoke(context, input).await,
        "ListRulesets" | "list_rulesets" => op_list_rulesets::invoke(context, input).await,
        "ListSchedules" | "list_schedules" => op_list_schedules::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "databrew"))),
    }
}
