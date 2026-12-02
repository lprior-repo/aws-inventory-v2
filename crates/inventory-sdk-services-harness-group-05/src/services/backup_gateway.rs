use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "backup_gateway/op_import_hypervisor_configuration.rs"]
mod op_import_hypervisor_configuration;

fn client(context: &Context) -> Result<aws_sdk_backupgateway::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_backupgateway::Client>("aws_sdk_backupgateway", context.max_body_bytes(), || {
        let config = aws_sdk_backupgateway::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_backupgateway::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ImportHypervisorConfiguration" | "import_hypervisor_configuration")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ImportHypervisorConfiguration" | "import_hypervisor_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_import_hypervisor_configuration::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "backup-gateway"))),
    }
}
