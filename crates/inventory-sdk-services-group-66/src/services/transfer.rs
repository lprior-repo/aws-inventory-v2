use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeAccess" | "describe_access" | "DescribeAgreement" | "describe_agreement" | "DescribeCertificate" | "describe_certificate" | "DescribeConnector" | "describe_connector" | "DescribeHostKey" | "describe_host_key" | "DescribeProfile" | "describe_profile" | "DescribeServer" | "describe_server" | "DescribeUser" | "describe_user" | "DescribeWebApp" | "describe_web_app" | "DescribeWorkflow" | "describe_workflow" | "ListAccesses" | "list_accesses" | "ListAgreements" | "list_agreements" | "ListCertificates" | "list_certificates" | "ListConnectors" | "list_connectors" | "ListHostKeys" | "list_host_keys" | "ListProfiles" | "list_profiles" | "ListServers" | "list_servers" | "ListTagsForResource" | "list_tags_for_resource" | "ListUsers" | "list_users" | "ListWebApps" | "list_web_apps" | "ListWorkflows" | "list_workflows")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccess" | "describe_access" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_access::invoke(context, input)); future.await }
        "DescribeAgreement" | "describe_agreement" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_agreement::invoke(context, input)); future.await }
        "DescribeCertificate" | "describe_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_certificate::invoke(context, input)); future.await }
        "DescribeConnector" | "describe_connector" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_connector::invoke(context, input)); future.await }
        "DescribeHostKey" | "describe_host_key" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_host_key::invoke(context, input)); future.await }
        "DescribeProfile" | "describe_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_profile::invoke(context, input)); future.await }
        "DescribeServer" | "describe_server" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_server::invoke(context, input)); future.await }
        "DescribeUser" | "describe_user" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_user::invoke(context, input)); future.await }
        "DescribeWebApp" | "describe_web_app" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_web_app::invoke(context, input)); future.await }
        "DescribeWorkflow" | "describe_workflow" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_workflow::invoke(context, input)); future.await }
        "ListAccesses" | "list_accesses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_accesses::invoke(context, input)); future.await }
        "ListAgreements" | "list_agreements" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_agreements::invoke(context, input)); future.await }
        "ListCertificates" | "list_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_certificates::invoke(context, input)); future.await }
        "ListConnectors" | "list_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connectors::invoke(context, input)); future.await }
        "ListHostKeys" | "list_host_keys" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_host_keys::invoke(context, input)); future.await }
        "ListProfiles" | "list_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_profiles::invoke(context, input)); future.await }
        "ListServers" | "list_servers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_servers::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListUsers" | "list_users" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_users::invoke(context, input)); future.await }
        "ListWebApps" | "list_web_apps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_web_apps::invoke(context, input)); future.await }
        "ListWorkflows" | "list_workflows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workflows::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "transfer"))),
    }
}
