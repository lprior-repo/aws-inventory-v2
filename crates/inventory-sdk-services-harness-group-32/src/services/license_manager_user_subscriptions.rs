use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "license_manager_user_subscriptions/op_create_license_server_endpoint.rs"]
mod op_create_license_server_endpoint;
#[path = "license_manager_user_subscriptions/op_register_identity_provider.rs"]
mod op_register_identity_provider;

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
        "CreateLicenseServerEndpoint" | "create_license_server_endpoint" => true,
        "RegisterIdentityProvider" | "register_identity_provider" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateLicenseServerEndpoint" | "create_license_server_endpoint" => op_create_license_server_endpoint::invoke(context, input).await,
        "RegisterIdentityProvider" | "register_identity_provider" => op_register_identity_provider::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "license-manager-user-subscriptions"))),
    }
}
