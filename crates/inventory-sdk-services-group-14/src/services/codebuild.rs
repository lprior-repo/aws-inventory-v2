use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "codebuild/op_list_build_batches.rs"]
mod op_list_build_batches;
#[path = "codebuild/op_list_builds.rs"]
mod op_list_builds;
#[path = "codebuild/op_list_fleets.rs"]
mod op_list_fleets;
#[path = "codebuild/op_list_projects.rs"]
mod op_list_projects;
#[path = "codebuild/op_list_report_groups.rs"]
mod op_list_report_groups;
#[path = "codebuild/op_list_reports.rs"]
mod op_list_reports;
#[path = "codebuild/op_list_sandboxes.rs"]
mod op_list_sandboxes;
#[path = "codebuild/op_list_source_credentials.rs"]
mod op_list_source_credentials;

fn client(context: &Context) -> Result<aws_sdk_codebuild::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codebuild::Client>("aws_sdk_codebuild", context.max_body_bytes(), || {
        let config = aws_sdk_codebuild::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codebuild::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListBuildBatches" | "list_build_batches" => true,
        "ListBuilds" | "list_builds" => true,
        "ListFleets" | "list_fleets" => true,
        "ListProjects" | "list_projects" => true,
        "ListReportGroups" | "list_report_groups" => true,
        "ListReports" | "list_reports" => true,
        "ListSandboxes" | "list_sandboxes" => true,
        "ListSourceCredentials" | "list_source_credentials" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBuildBatches" | "list_build_batches" => op_list_build_batches::invoke(context, input).await,
        "ListBuilds" | "list_builds" => op_list_builds::invoke(context, input).await,
        "ListFleets" | "list_fleets" => op_list_fleets::invoke(context, input).await,
        "ListProjects" | "list_projects" => op_list_projects::invoke(context, input).await,
        "ListReportGroups" | "list_report_groups" => op_list_report_groups::invoke(context, input).await,
        "ListReports" | "list_reports" => op_list_reports::invoke(context, input).await,
        "ListSandboxes" | "list_sandboxes" => op_list_sandboxes::invoke(context, input).await,
        "ListSourceCredentials" | "list_source_credentials" => op_list_source_credentials::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codebuild"))),
    }
}
