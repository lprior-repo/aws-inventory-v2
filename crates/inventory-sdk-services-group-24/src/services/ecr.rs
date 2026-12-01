use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ecr/op_describe_images.rs"]
mod op_describe_images;
#[path = "ecr/op_describe_pull_through_cache_rules.rs"]
mod op_describe_pull_through_cache_rules;
#[path = "ecr/op_describe_replication_backfill_results.rs"]
mod op_describe_replication_backfill_results;
#[path = "ecr/op_describe_repositories.rs"]
mod op_describe_repositories;
#[path = "ecr/op_describe_repository_creation_templates.rs"]
mod op_describe_repository_creation_templates;
#[path = "ecr/op_list_replication_backfills.rs"]
mod op_list_replication_backfills;

fn client(context: &Context) -> Result<aws_sdk_ecr::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ecr::Client>("aws_sdk_ecr", context.max_body_bytes(), || {
        let config = aws_sdk_ecr::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ecr::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeImages" | "describe_images" => true,
        "DescribePullThroughCacheRules" | "describe_pull_through_cache_rules" => true,
        "DescribeReplicationBackfillResults" | "describe_replication_backfill_results" => true,
        "DescribeRepositories" | "describe_repositories" => true,
        "DescribeRepositoryCreationTemplates" | "describe_repository_creation_templates" => true,
        "ListReplicationBackfills" | "list_replication_backfills" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeImages" | "describe_images" => op_describe_images::invoke(context, input).await,
        "DescribePullThroughCacheRules" | "describe_pull_through_cache_rules" => op_describe_pull_through_cache_rules::invoke(context, input).await,
        "DescribeReplicationBackfillResults" | "describe_replication_backfill_results" => op_describe_replication_backfill_results::invoke(context, input).await,
        "DescribeRepositories" | "describe_repositories" => op_describe_repositories::invoke(context, input).await,
        "DescribeRepositoryCreationTemplates" | "describe_repository_creation_templates" => op_describe_repository_creation_templates::invoke(context, input).await,
        "ListReplicationBackfills" | "list_replication_backfills" => op_list_replication_backfills::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ecr"))),
    }
}
