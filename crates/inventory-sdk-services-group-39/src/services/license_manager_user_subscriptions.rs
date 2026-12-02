use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "license_manager_user_subscriptions/op_list_identity_providers.rs"]
mod op_list_identity_providers;
#[path = "license_manager_user_subscriptions/op_list_instances.rs"]
mod op_list_instances;
#[path = "license_manager_user_subscriptions/op_list_license_server_endpoints.rs"]
mod op_list_license_server_endpoints;

fn client(context: &Context) -> Result<aws_sdk_licensemanagerusersubscriptions::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_licensemanagerusersubscriptions::Client>("aws_sdk_licensemanagerusersubscriptions", context.max_body_bytes(), || {
        let config = aws_sdk_licensemanagerusersubscriptions::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_licensemanagerusersubscriptions::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListIdentityProviders" | "list_identity_providers" | "ListInstances" | "list_instances" | "ListLicenseServerEndpoints" | "list_license_server_endpoints")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListIdentityProviders" | "list_identity_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_identity_providers::invoke(context, input)); future.await }
        "ListInstances" | "list_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_instances::invoke(context, input)); future.await }
        "ListLicenseServerEndpoints" | "list_license_server_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_license_server_endpoints::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "license-manager-user-subscriptions"))),
    }
}
