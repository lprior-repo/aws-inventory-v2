use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "pca_connector_ad/op_create_connector.rs"]
mod op_create_connector;
#[path = "pca_connector_ad/op_create_directory_registration.rs"]
mod op_create_directory_registration;
#[path = "pca_connector_ad/op_create_template.rs"]
mod op_create_template;

fn client(context: &Context) -> Result<aws_sdk_pcaconnectorad::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pcaconnectorad::Client>("aws_sdk_pcaconnectorad", context.max_body_bytes(), || {
        let config = aws_sdk_pcaconnectorad::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pcaconnectorad::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateConnector" | "create_connector" | "CreateDirectoryRegistration" | "create_directory_registration" | "CreateTemplate" | "create_template")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateConnector" | "create_connector" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_connector::invoke(context, input)); future.await }
        "CreateDirectoryRegistration" | "create_directory_registration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_directory_registration::invoke(context, input)); future.await }
        "CreateTemplate" | "create_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_template::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pca-connector-ad"))),
    }
}
