use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeImages" | "describe_images" | "DescribePullThroughCacheRules" | "describe_pull_through_cache_rules" | "DescribeReplicationBackfillResults" | "describe_replication_backfill_results" | "DescribeRepositories" | "describe_repositories" | "DescribeRepositoryCreationTemplates" | "describe_repository_creation_templates" | "ListReplicationBackfills" | "list_replication_backfills")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeImages" | "describe_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_images::invoke(context, input)); future.await }
        "DescribePullThroughCacheRules" | "describe_pull_through_cache_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_pull_through_cache_rules::invoke(context, input)); future.await }
        "DescribeReplicationBackfillResults" | "describe_replication_backfill_results" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_replication_backfill_results::invoke(context, input)); future.await }
        "DescribeRepositories" | "describe_repositories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_repositories::invoke(context, input)); future.await }
        "DescribeRepositoryCreationTemplates" | "describe_repository_creation_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_repository_creation_templates::invoke(context, input)); future.await }
        "ListReplicationBackfills" | "list_replication_backfills" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_replication_backfills::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ecr"))),
    }
}
