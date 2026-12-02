use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListBuildBatches" | "list_build_batches" | "ListBuilds" | "list_builds" | "ListFleets" | "list_fleets" | "ListProjects" | "list_projects" | "ListReportGroups" | "list_report_groups" | "ListReports" | "list_reports" | "ListSandboxes" | "list_sandboxes" | "ListSourceCredentials" | "list_source_credentials")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBuildBatches" | "list_build_batches" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_build_batches::invoke(context, input)); future.await }
        "ListBuilds" | "list_builds" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_builds::invoke(context, input)); future.await }
        "ListFleets" | "list_fleets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_fleets::invoke(context, input)); future.await }
        "ListProjects" | "list_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_projects::invoke(context, input)); future.await }
        "ListReportGroups" | "list_report_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_report_groups::invoke(context, input)); future.await }
        "ListReports" | "list_reports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_reports::invoke(context, input)); future.await }
        "ListSandboxes" | "list_sandboxes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sandboxes::invoke(context, input)); future.await }
        "ListSourceCredentials" | "list_source_credentials" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_source_credentials::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codebuild"))),
    }
}
