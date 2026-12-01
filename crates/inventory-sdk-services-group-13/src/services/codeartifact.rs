use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "codeartifact/op_describe_domain.rs"]
mod op_describe_domain;
#[path = "codeartifact/op_describe_repository.rs"]
mod op_describe_repository;
#[path = "codeartifact/op_list_domains.rs"]
mod op_list_domains;
#[path = "codeartifact/op_list_package_groups.rs"]
mod op_list_package_groups;
#[path = "codeartifact/op_list_repositories.rs"]
mod op_list_repositories;

fn client(context: &Context) -> Result<aws_sdk_codeartifact::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codeartifact::Client>("aws_sdk_codeartifact", context.max_body_bytes(), || {
        let config = aws_sdk_codeartifact::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codeartifact::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeDomain" | "describe_domain" => true,
        "DescribeRepository" | "describe_repository" => true,
        "ListDomains" | "list_domains" => true,
        "ListPackageGroups" | "list_package_groups" => true,
        "ListRepositories" | "list_repositories" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDomain" | "describe_domain" => op_describe_domain::invoke(context, input).await,
        "DescribeRepository" | "describe_repository" => op_describe_repository::invoke(context, input).await,
        "ListDomains" | "list_domains" => op_list_domains::invoke(context, input).await,
        "ListPackageGroups" | "list_package_groups" => op_list_package_groups::invoke(context, input).await,
        "ListRepositories" | "list_repositories" => op_list_repositories::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codeartifact"))),
    }
}
