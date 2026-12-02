use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mgn/op_create_application.rs"]
mod op_create_application;
#[path = "mgn/op_create_connector.rs"]
mod op_create_connector;
#[path = "mgn/op_create_wave.rs"]
mod op_create_wave;
#[path = "mgn/op_initialize_service.rs"]
mod op_initialize_service;

fn client(context: &Context) -> Result<aws_sdk_mgn::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mgn::Client>("aws_sdk_mgn", context.max_body_bytes(), || {
        let config = aws_sdk_mgn::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mgn::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateApplication" | "create_application" | "CreateConnector" | "create_connector" | "CreateWave" | "create_wave" | "InitializeService" | "initialize_service")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_application::invoke(context, input)); future.await }
        "CreateConnector" | "create_connector" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_connector::invoke(context, input)); future.await }
        "CreateWave" | "create_wave" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_wave::invoke(context, input)); future.await }
        "InitializeService" | "initialize_service" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_initialize_service::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mgn"))),
    }
}
