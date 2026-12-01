use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateAlias" | "create_alias" => true,
        "CreateFleet" | "create_fleet" => true,
        "CreateLocation" | "create_location" => true,
        "CreateMatchmakingRuleSet" | "create_matchmaking_rule_set" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAlias" | "create_alias" => op_create_alias::invoke(context, input).await,
        "CreateFleet" | "create_fleet" => op_create_fleet::invoke(context, input).await,
        "CreateLocation" | "create_location" => op_create_location::invoke(context, input).await,
        "CreateMatchmakingRuleSet" | "create_matchmaking_rule_set" => op_create_matchmaking_rule_set::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "gamelift"))),
    }
}
