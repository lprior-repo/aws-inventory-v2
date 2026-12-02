use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "athena/op_create_prepared_statement.rs"]
mod op_create_prepared_statement;
#[path = "athena/op_create_work_group.rs"]
mod op_create_work_group;

fn client(context: &Context) -> Result<aws_sdk_athena::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_athena::Client>("aws_sdk_athena", context.max_body_bytes(), || {
        let config = aws_sdk_athena::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_athena::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreatePreparedStatement" | "create_prepared_statement" | "CreateWorkGroup" | "create_work_group")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreatePreparedStatement" | "create_prepared_statement" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_prepared_statement::invoke(context, input)); future.await }
        "CreateWorkGroup" | "create_work_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_work_group::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "athena"))),
    }
}
