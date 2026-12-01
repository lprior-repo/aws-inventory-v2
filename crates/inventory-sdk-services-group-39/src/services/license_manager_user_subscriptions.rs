use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListIdentityProviders" | "list_identity_providers" => true,
        "ListInstances" | "list_instances" => true,
        "ListLicenseServerEndpoints" | "list_license_server_endpoints" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListIdentityProviders" | "list_identity_providers" => op_list_identity_providers::invoke(context, input).await,
        "ListInstances" | "list_instances" => op_list_instances::invoke(context, input).await,
        "ListLicenseServerEndpoints" | "list_license_server_endpoints" => op_list_license_server_endpoints::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "license-manager-user-subscriptions"))),
    }
}
