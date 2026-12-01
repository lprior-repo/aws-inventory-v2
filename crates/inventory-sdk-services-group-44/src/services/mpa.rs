use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "mpa/op_list_approval_teams.rs"]
mod op_list_approval_teams;
#[path = "mpa/op_list_identity_sources.rs"]
mod op_list_identity_sources;

fn client(context: &Context) -> Result<aws_sdk_mpa::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mpa::Client>("aws_sdk_mpa", context.max_body_bytes(), || {
        let config = aws_sdk_mpa::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mpa::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListApprovalTeams" | "list_approval_teams" => true,
        "ListIdentitySources" | "list_identity_sources" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApprovalTeams" | "list_approval_teams" => op_list_approval_teams::invoke(context, input).await,
        "ListIdentitySources" | "list_identity_sources" => op_list_identity_sources::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mpa"))),
    }
}
