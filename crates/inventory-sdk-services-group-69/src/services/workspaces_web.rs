use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "workspaces_web/op_get_browser_settings.rs"]
mod op_get_browser_settings;
#[path = "workspaces_web/op_get_data_protection_settings.rs"]
mod op_get_data_protection_settings;
#[path = "workspaces_web/op_get_ip_access_settings.rs"]
mod op_get_ip_access_settings;
#[path = "workspaces_web/op_get_network_settings.rs"]
mod op_get_network_settings;
#[path = "workspaces_web/op_get_portal.rs"]
mod op_get_portal;
#[path = "workspaces_web/op_get_portal_service_provider_metadata.rs"]
mod op_get_portal_service_provider_metadata;
#[path = "workspaces_web/op_get_session_logger.rs"]
mod op_get_session_logger;
#[path = "workspaces_web/op_get_trust_store.rs"]
mod op_get_trust_store;
#[path = "workspaces_web/op_get_trust_store_certificate.rs"]
mod op_get_trust_store_certificate;
#[path = "workspaces_web/op_get_user_access_logging_settings.rs"]
mod op_get_user_access_logging_settings;
#[path = "workspaces_web/op_get_user_settings.rs"]
mod op_get_user_settings;
#[path = "workspaces_web/op_list_browser_settings.rs"]
mod op_list_browser_settings;
#[path = "workspaces_web/op_list_data_protection_settings.rs"]
mod op_list_data_protection_settings;
#[path = "workspaces_web/op_list_identity_providers.rs"]
mod op_list_identity_providers;
#[path = "workspaces_web/op_list_ip_access_settings.rs"]
mod op_list_ip_access_settings;
#[path = "workspaces_web/op_list_network_settings.rs"]
mod op_list_network_settings;
#[path = "workspaces_web/op_list_portals.rs"]
mod op_list_portals;
#[path = "workspaces_web/op_list_session_loggers.rs"]
mod op_list_session_loggers;
#[path = "workspaces_web/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "workspaces_web/op_list_trust_store_certificates.rs"]
mod op_list_trust_store_certificates;
#[path = "workspaces_web/op_list_trust_stores.rs"]
mod op_list_trust_stores;
#[path = "workspaces_web/op_list_user_access_logging_settings.rs"]
mod op_list_user_access_logging_settings;
#[path = "workspaces_web/op_list_user_settings.rs"]
mod op_list_user_settings;

fn client(context: &Context) -> Result<aws_sdk_workspacesweb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_workspacesweb::Client>("aws_sdk_workspacesweb", context.max_body_bytes(), || {
        let config = aws_sdk_workspacesweb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_workspacesweb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetBrowserSettings" | "get_browser_settings" | "GetDataProtectionSettings" | "get_data_protection_settings" | "GetIpAccessSettings" | "get_ip_access_settings" | "GetNetworkSettings" | "get_network_settings" | "GetPortal" | "get_portal" | "GetPortalServiceProviderMetadata" | "get_portal_service_provider_metadata" | "GetSessionLogger" | "get_session_logger" | "GetTrustStore" | "get_trust_store" | "GetTrustStoreCertificate" | "get_trust_store_certificate" | "GetUserAccessLoggingSettings" | "get_user_access_logging_settings" | "GetUserSettings" | "get_user_settings" | "ListBrowserSettings" | "list_browser_settings" | "ListDataProtectionSettings" | "list_data_protection_settings" | "ListIdentityProviders" | "list_identity_providers" | "ListIpAccessSettings" | "list_ip_access_settings" | "ListNetworkSettings" | "list_network_settings" | "ListPortals" | "list_portals" | "ListSessionLoggers" | "list_session_loggers" | "ListTagsForResource" | "list_tags_for_resource" | "ListTrustStoreCertificates" | "list_trust_store_certificates" | "ListTrustStores" | "list_trust_stores" | "ListUserAccessLoggingSettings" | "list_user_access_logging_settings" | "ListUserSettings" | "list_user_settings")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetBrowserSettings" | "get_browser_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_browser_settings::invoke(context, input)); future.await }
        "GetDataProtectionSettings" | "get_data_protection_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_data_protection_settings::invoke(context, input)); future.await }
        "GetIpAccessSettings" | "get_ip_access_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_ip_access_settings::invoke(context, input)); future.await }
        "GetNetworkSettings" | "get_network_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_network_settings::invoke(context, input)); future.await }
        "GetPortal" | "get_portal" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_portal::invoke(context, input)); future.await }
        "GetPortalServiceProviderMetadata" | "get_portal_service_provider_metadata" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_portal_service_provider_metadata::invoke(context, input)); future.await }
        "GetSessionLogger" | "get_session_logger" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_session_logger::invoke(context, input)); future.await }
        "GetTrustStore" | "get_trust_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_trust_store::invoke(context, input)); future.await }
        "GetTrustStoreCertificate" | "get_trust_store_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_trust_store_certificate::invoke(context, input)); future.await }
        "GetUserAccessLoggingSettings" | "get_user_access_logging_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_user_access_logging_settings::invoke(context, input)); future.await }
        "GetUserSettings" | "get_user_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_user_settings::invoke(context, input)); future.await }
        "ListBrowserSettings" | "list_browser_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_browser_settings::invoke(context, input)); future.await }
        "ListDataProtectionSettings" | "list_data_protection_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_protection_settings::invoke(context, input)); future.await }
        "ListIdentityProviders" | "list_identity_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_identity_providers::invoke(context, input)); future.await }
        "ListIpAccessSettings" | "list_ip_access_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ip_access_settings::invoke(context, input)); future.await }
        "ListNetworkSettings" | "list_network_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_network_settings::invoke(context, input)); future.await }
        "ListPortals" | "list_portals" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_portals::invoke(context, input)); future.await }
        "ListSessionLoggers" | "list_session_loggers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_session_loggers::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTrustStoreCertificates" | "list_trust_store_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_trust_store_certificates::invoke(context, input)); future.await }
        "ListTrustStores" | "list_trust_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_trust_stores::invoke(context, input)); future.await }
        "ListUserAccessLoggingSettings" | "list_user_access_logging_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_user_access_logging_settings::invoke(context, input)); future.await }
        "ListUserSettings" | "list_user_settings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_user_settings::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workspaces-web"))),
    }
}
