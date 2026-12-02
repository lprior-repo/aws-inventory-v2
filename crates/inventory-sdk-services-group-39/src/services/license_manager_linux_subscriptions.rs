use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "license_manager_linux_subscriptions/op_list_linux_subscription_instances.rs"]
mod op_list_linux_subscription_instances;
#[path = "license_manager_linux_subscriptions/op_list_linux_subscriptions.rs"]
mod op_list_linux_subscriptions;
#[path = "license_manager_linux_subscriptions/op_list_registered_subscription_providers.rs"]
mod op_list_registered_subscription_providers;

fn client(context: &Context) -> Result<aws_sdk_licensemanagerlinuxsubscriptions::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_licensemanagerlinuxsubscriptions::Client>("aws_sdk_licensemanagerlinuxsubscriptions", context.max_body_bytes(), || {
        let config = aws_sdk_licensemanagerlinuxsubscriptions::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_licensemanagerlinuxsubscriptions::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListLinuxSubscriptionInstances" | "list_linux_subscription_instances" | "ListLinuxSubscriptions" | "list_linux_subscriptions" | "ListRegisteredSubscriptionProviders" | "list_registered_subscription_providers")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListLinuxSubscriptionInstances" | "list_linux_subscription_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_linux_subscription_instances::invoke(context, input)); future.await }
        "ListLinuxSubscriptions" | "list_linux_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_linux_subscriptions::invoke(context, input)); future.await }
        "ListRegisteredSubscriptionProviders" | "list_registered_subscription_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_registered_subscription_providers::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "license-manager-linux-subscriptions"))),
    }
}
