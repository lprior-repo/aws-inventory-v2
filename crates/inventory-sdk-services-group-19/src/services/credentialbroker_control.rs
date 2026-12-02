use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "credentialbroker_control/op_list_credential_provider_pools.rs"]
mod op_list_credential_provider_pools;

fn client(context: &Context) -> Result<aws_sdk_credentialbrokercontrol::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_credentialbrokercontrol::Client>("aws_sdk_credentialbrokercontrol", context.max_body_bytes(), || {
        let config = aws_sdk_credentialbrokercontrol::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_credentialbrokercontrol::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListCredentialProviderPools" | "list_credential_provider_pools")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCredentialProviderPools" | "list_credential_provider_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_credential_provider_pools::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "credentialbroker-control"))),
    }
}
