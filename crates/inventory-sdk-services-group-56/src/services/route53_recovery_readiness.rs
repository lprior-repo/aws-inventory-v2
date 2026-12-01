use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "route53_recovery_readiness/op_get_cell.rs"]
mod op_get_cell;
#[path = "route53_recovery_readiness/op_get_readiness_check.rs"]
mod op_get_readiness_check;
#[path = "route53_recovery_readiness/op_get_recovery_group.rs"]
mod op_get_recovery_group;
#[path = "route53_recovery_readiness/op_get_resource_set.rs"]
mod op_get_resource_set;
#[path = "route53_recovery_readiness/op_list_cells.rs"]
mod op_list_cells;
#[path = "route53_recovery_readiness/op_list_readiness_checks.rs"]
mod op_list_readiness_checks;
#[path = "route53_recovery_readiness/op_list_recovery_groups.rs"]
mod op_list_recovery_groups;
#[path = "route53_recovery_readiness/op_list_resource_sets.rs"]
mod op_list_resource_sets;
#[path = "route53_recovery_readiness/op_list_tags_for_resources.rs"]
mod op_list_tags_for_resources;

fn client(context: &Context) -> Result<aws_sdk_route53recoveryreadiness::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_route53recoveryreadiness::Client>("aws_sdk_route53recoveryreadiness", context.max_body_bytes(), || {
        let config = aws_sdk_route53recoveryreadiness::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_route53recoveryreadiness::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetCell" | "get_cell" => true,
        "GetReadinessCheck" | "get_readiness_check" => true,
        "GetRecoveryGroup" | "get_recovery_group" => true,
        "GetResourceSet" | "get_resource_set" => true,
        "ListCells" | "list_cells" => true,
        "ListReadinessChecks" | "list_readiness_checks" => true,
        "ListRecoveryGroups" | "list_recovery_groups" => true,
        "ListResourceSets" | "list_resource_sets" => true,
        "ListTagsForResources" | "list_tags_for_resources" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetCell" | "get_cell" => op_get_cell::invoke(context, input).await,
        "GetReadinessCheck" | "get_readiness_check" => op_get_readiness_check::invoke(context, input).await,
        "GetRecoveryGroup" | "get_recovery_group" => op_get_recovery_group::invoke(context, input).await,
        "GetResourceSet" | "get_resource_set" => op_get_resource_set::invoke(context, input).await,
        "ListCells" | "list_cells" => op_list_cells::invoke(context, input).await,
        "ListReadinessChecks" | "list_readiness_checks" => op_list_readiness_checks::invoke(context, input).await,
        "ListRecoveryGroups" | "list_recovery_groups" => op_list_recovery_groups::invoke(context, input).await,
        "ListResourceSets" | "list_resource_sets" => op_list_resource_sets::invoke(context, input).await,
        "ListTagsForResources" | "list_tags_for_resources" => op_list_tags_for_resources::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53-recovery-readiness"))),
    }
}
