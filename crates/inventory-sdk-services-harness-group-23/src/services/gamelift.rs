use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "gamelift/op_create_alias.rs"]
mod op_create_alias;
#[path = "gamelift/op_create_fleet.rs"]
mod op_create_fleet;
#[path = "gamelift/op_create_location.rs"]
mod op_create_location;
#[path = "gamelift/op_create_matchmaking_rule_set.rs"]
mod op_create_matchmaking_rule_set;

fn client(context: &Context) -> Result<aws_sdk_gamelift::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_gamelift::Client>("aws_sdk_gamelift", context.max_body_bytes(), || {
        let config = aws_sdk_gamelift::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_gamelift::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAlias" | "create_alias" | "CreateFleet" | "create_fleet" | "CreateLocation" | "create_location" | "CreateMatchmakingRuleSet" | "create_matchmaking_rule_set")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAlias" | "create_alias" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_alias::invoke(context, input)); future.await }
        "CreateFleet" | "create_fleet" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_fleet::invoke(context, input)); future.await }
        "CreateLocation" | "create_location" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_location::invoke(context, input)); future.await }
        "CreateMatchmakingRuleSet" | "create_matchmaking_rule_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_matchmaking_rule_set::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "gamelift"))),
    }
}
