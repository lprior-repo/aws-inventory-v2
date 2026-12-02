use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "license_manager/op_create_license_configuration.rs"]
mod op_create_license_configuration;

fn client(context: &Context) -> Result<aws_sdk_licensemanager::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_licensemanager::Client>("aws_sdk_licensemanager", context.max_body_bytes(), || {
        let config = aws_sdk_licensemanager::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_licensemanager::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateLicenseConfiguration" | "create_license_configuration")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateLicenseConfiguration" | "create_license_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_license_configuration::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "license-manager"))),
    }
}
