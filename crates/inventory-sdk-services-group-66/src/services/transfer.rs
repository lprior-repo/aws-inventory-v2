use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "transfer/op_describe_access.rs"]
mod op_describe_access;
#[path = "transfer/op_describe_agreement.rs"]
mod op_describe_agreement;
#[path = "transfer/op_describe_certificate.rs"]
mod op_describe_certificate;
#[path = "transfer/op_describe_connector.rs"]
mod op_describe_connector;
#[path = "transfer/op_describe_host_key.rs"]
mod op_describe_host_key;
#[path = "transfer/op_describe_profile.rs"]
mod op_describe_profile;
#[path = "transfer/op_describe_server.rs"]
mod op_describe_server;
#[path = "transfer/op_describe_user.rs"]
mod op_describe_user;
#[path = "transfer/op_describe_web_app.rs"]
mod op_describe_web_app;
#[path = "transfer/op_describe_workflow.rs"]
mod op_describe_workflow;
#[path = "transfer/op_list_accesses.rs"]
mod op_list_accesses;
#[path = "transfer/op_list_agreements.rs"]
mod op_list_agreements;
#[path = "transfer/op_list_certificates.rs"]
mod op_list_certificates;
#[path = "transfer/op_list_connectors.rs"]
mod op_list_connectors;
#[path = "transfer/op_list_host_keys.rs"]
mod op_list_host_keys;
#[path = "transfer/op_list_profiles.rs"]
mod op_list_profiles;
#[path = "transfer/op_list_servers.rs"]
mod op_list_servers;
#[path = "transfer/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "transfer/op_list_users.rs"]
mod op_list_users;
#[path = "transfer/op_list_web_apps.rs"]
mod op_list_web_apps;
#[path = "transfer/op_list_workflows.rs"]
mod op_list_workflows;

fn client(context: &Context) -> Result<aws_sdk_transfer::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_transfer::Client>("aws_sdk_transfer", context.max_body_bytes(), || {
        let config = aws_sdk_transfer::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_transfer::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeAccess" | "describe_access" => true,
        "DescribeAgreement" | "describe_agreement" => true,
        "DescribeCertificate" | "describe_certificate" => true,
        "DescribeConnector" | "describe_connector" => true,
        "DescribeHostKey" | "describe_host_key" => true,
        "DescribeProfile" | "describe_profile" => true,
        "DescribeServer" | "describe_server" => true,
        "DescribeUser" | "describe_user" => true,
        "DescribeWebApp" | "describe_web_app" => true,
        "DescribeWorkflow" | "describe_workflow" => true,
        "ListAccesses" | "list_accesses" => true,
        "ListAgreements" | "list_agreements" => true,
        "ListCertificates" | "list_certificates" => true,
        "ListConnectors" | "list_connectors" => true,
        "ListHostKeys" | "list_host_keys" => true,
        "ListProfiles" | "list_profiles" => true,
        "ListServers" | "list_servers" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListUsers" | "list_users" => true,
        "ListWebApps" | "list_web_apps" => true,
        "ListWorkflows" | "list_workflows" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccess" | "describe_access" => op_describe_access::invoke(context, input).await,
        "DescribeAgreement" | "describe_agreement" => op_describe_agreement::invoke(context, input).await,
        "DescribeCertificate" | "describe_certificate" => op_describe_certificate::invoke(context, input).await,
        "DescribeConnector" | "describe_connector" => op_describe_connector::invoke(context, input).await,
        "DescribeHostKey" | "describe_host_key" => op_describe_host_key::invoke(context, input).await,
        "DescribeProfile" | "describe_profile" => op_describe_profile::invoke(context, input).await,
        "DescribeServer" | "describe_server" => op_describe_server::invoke(context, input).await,
        "DescribeUser" | "describe_user" => op_describe_user::invoke(context, input).await,
        "DescribeWebApp" | "describe_web_app" => op_describe_web_app::invoke(context, input).await,
        "DescribeWorkflow" | "describe_workflow" => op_describe_workflow::invoke(context, input).await,
        "ListAccesses" | "list_accesses" => op_list_accesses::invoke(context, input).await,
        "ListAgreements" | "list_agreements" => op_list_agreements::invoke(context, input).await,
        "ListCertificates" | "list_certificates" => op_list_certificates::invoke(context, input).await,
        "ListConnectors" | "list_connectors" => op_list_connectors::invoke(context, input).await,
        "ListHostKeys" | "list_host_keys" => op_list_host_keys::invoke(context, input).await,
        "ListProfiles" | "list_profiles" => op_list_profiles::invoke(context, input).await,
        "ListServers" | "list_servers" => op_list_servers::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListUsers" | "list_users" => op_list_users::invoke(context, input).await,
        "ListWebApps" | "list_web_apps" => op_list_web_apps::invoke(context, input).await,
        "ListWorkflows" | "list_workflows" => op_list_workflows::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "transfer"))),
    }
}
