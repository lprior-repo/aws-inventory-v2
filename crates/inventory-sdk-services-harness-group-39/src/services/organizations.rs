use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "organizations/op_create_organizational_unit.rs"]
mod op_create_organizational_unit;

fn client(context: &Context) -> Result<aws_sdk_organizations::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_organizations::Client>("aws_sdk_organizations", context.max_body_bytes(), || {
        let config = aws_sdk_organizations::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_organizations::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateOrganizationalUnit" | "create_organizational_unit")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateOrganizationalUnit" | "create_organizational_unit" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_organizational_unit::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "organizations"))),
    }
}
