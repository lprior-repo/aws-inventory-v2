use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetBrowserSettings" | "get_browser_settings" => true,
        "GetDataProtectionSettings" | "get_data_protection_settings" => true,
        "GetIpAccessSettings" | "get_ip_access_settings" => true,
        "GetNetworkSettings" | "get_network_settings" => true,
        "GetPortal" | "get_portal" => true,
        "GetPortalServiceProviderMetadata" | "get_portal_service_provider_metadata" => true,
        "GetSessionLogger" | "get_session_logger" => true,
        "GetTrustStore" | "get_trust_store" => true,
        "GetTrustStoreCertificate" | "get_trust_store_certificate" => true,
        "GetUserAccessLoggingSettings" | "get_user_access_logging_settings" => true,
        "GetUserSettings" | "get_user_settings" => true,
        "ListBrowserSettings" | "list_browser_settings" => true,
        "ListDataProtectionSettings" | "list_data_protection_settings" => true,
        "ListIdentityProviders" | "list_identity_providers" => true,
        "ListIpAccessSettings" | "list_ip_access_settings" => true,
        "ListNetworkSettings" | "list_network_settings" => true,
        "ListPortals" | "list_portals" => true,
        "ListSessionLoggers" | "list_session_loggers" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTrustStoreCertificates" | "list_trust_store_certificates" => true,
        "ListTrustStores" | "list_trust_stores" => true,
        "ListUserAccessLoggingSettings" | "list_user_access_logging_settings" => true,
        "ListUserSettings" | "list_user_settings" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetBrowserSettings" | "get_browser_settings" => op_get_browser_settings::invoke(context, input).await,
        "GetDataProtectionSettings" | "get_data_protection_settings" => op_get_data_protection_settings::invoke(context, input).await,
        "GetIpAccessSettings" | "get_ip_access_settings" => op_get_ip_access_settings::invoke(context, input).await,
        "GetNetworkSettings" | "get_network_settings" => op_get_network_settings::invoke(context, input).await,
        "GetPortal" | "get_portal" => op_get_portal::invoke(context, input).await,
        "GetPortalServiceProviderMetadata" | "get_portal_service_provider_metadata" => op_get_portal_service_provider_metadata::invoke(context, input).await,
        "GetSessionLogger" | "get_session_logger" => op_get_session_logger::invoke(context, input).await,
        "GetTrustStore" | "get_trust_store" => op_get_trust_store::invoke(context, input).await,
        "GetTrustStoreCertificate" | "get_trust_store_certificate" => op_get_trust_store_certificate::invoke(context, input).await,
        "GetUserAccessLoggingSettings" | "get_user_access_logging_settings" => op_get_user_access_logging_settings::invoke(context, input).await,
        "GetUserSettings" | "get_user_settings" => op_get_user_settings::invoke(context, input).await,
        "ListBrowserSettings" | "list_browser_settings" => op_list_browser_settings::invoke(context, input).await,
        "ListDataProtectionSettings" | "list_data_protection_settings" => op_list_data_protection_settings::invoke(context, input).await,
        "ListIdentityProviders" | "list_identity_providers" => op_list_identity_providers::invoke(context, input).await,
        "ListIpAccessSettings" | "list_ip_access_settings" => op_list_ip_access_settings::invoke(context, input).await,
        "ListNetworkSettings" | "list_network_settings" => op_list_network_settings::invoke(context, input).await,
        "ListPortals" | "list_portals" => op_list_portals::invoke(context, input).await,
        "ListSessionLoggers" | "list_session_loggers" => op_list_session_loggers::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTrustStoreCertificates" | "list_trust_store_certificates" => op_list_trust_store_certificates::invoke(context, input).await,
        "ListTrustStores" | "list_trust_stores" => op_list_trust_stores::invoke(context, input).await,
        "ListUserAccessLoggingSettings" | "list_user_access_logging_settings" => op_list_user_access_logging_settings::invoke(context, input).await,
        "ListUserSettings" | "list_user_settings" => op_list_user_settings::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "workspaces-web"))),
    }
}
