use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "migrationhubstrategy/op_list_analyzable_servers.rs"]
mod op_list_analyzable_servers;
#[path = "migrationhubstrategy/op_list_application_components.rs"]
mod op_list_application_components;
#[path = "migrationhubstrategy/op_list_collectors.rs"]
mod op_list_collectors;
#[path = "migrationhubstrategy/op_list_import_file_task.rs"]
mod op_list_import_file_task;
#[path = "migrationhubstrategy/op_list_servers.rs"]
mod op_list_servers;

fn client(context: &Context) -> Result<aws_sdk_migrationhubstrategy::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_migrationhubstrategy::Client>("aws_sdk_migrationhubstrategy", context.max_body_bytes(), || {
        let config = aws_sdk_migrationhubstrategy::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_migrationhubstrategy::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListAnalyzableServers" | "list_analyzable_servers" => true,
        "ListApplicationComponents" | "list_application_components" => true,
        "ListCollectors" | "list_collectors" => true,
        "ListImportFileTask" | "list_import_file_task" => true,
        "ListServers" | "list_servers" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAnalyzableServers" | "list_analyzable_servers" => op_list_analyzable_servers::invoke(context, input).await,
        "ListApplicationComponents" | "list_application_components" => op_list_application_components::invoke(context, input).await,
        "ListCollectors" | "list_collectors" => op_list_collectors::invoke(context, input).await,
        "ListImportFileTask" | "list_import_file_task" => op_list_import_file_task::invoke(context, input).await,
        "ListServers" | "list_servers" => op_list_servers::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migrationhubstrategy"))),
    }
}
