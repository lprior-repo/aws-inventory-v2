use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "s3_control/op_get_access_grant.rs"]
mod op_get_access_grant;
#[path = "s3_control/op_get_access_grants_instance.rs"]
mod op_get_access_grants_instance;
#[path = "s3_control/op_get_access_grants_location.rs"]
mod op_get_access_grants_location;
#[path = "s3_control/op_get_storage_lens_group.rs"]
mod op_get_storage_lens_group;
#[path = "s3_control/op_list_access_grants.rs"]
mod op_list_access_grants;
#[path = "s3_control/op_list_access_grants_instances.rs"]
mod op_list_access_grants_instances;
#[path = "s3_control/op_list_access_grants_locations.rs"]
mod op_list_access_grants_locations;
#[path = "s3_control/op_list_access_points.rs"]
mod op_list_access_points;
#[path = "s3_control/op_list_access_points_for_directory_buckets.rs"]
mod op_list_access_points_for_directory_buckets;
#[path = "s3_control/op_list_access_points_for_object_lambda.rs"]
mod op_list_access_points_for_object_lambda;
#[path = "s3_control/op_list_jobs.rs"]
mod op_list_jobs;
#[path = "s3_control/op_list_multi_region_access_points.rs"]
mod op_list_multi_region_access_points;
#[path = "s3_control/op_list_regional_buckets.rs"]
mod op_list_regional_buckets;
#[path = "s3_control/op_list_storage_lens_configurations.rs"]
mod op_list_storage_lens_configurations;
#[path = "s3_control/op_list_storage_lens_groups.rs"]
mod op_list_storage_lens_groups;
#[path = "s3_control/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_s3control::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_s3control::Client>("aws_sdk_s3control", context.max_body_bytes(), || {
        let config = aws_sdk_s3control::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_s3control::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetAccessGrant" | "get_access_grant" => true,
        "GetAccessGrantsInstance" | "get_access_grants_instance" => true,
        "GetAccessGrantsLocation" | "get_access_grants_location" => true,
        "GetStorageLensGroup" | "get_storage_lens_group" => true,
        "ListAccessGrants" | "list_access_grants" => true,
        "ListAccessGrantsInstances" | "list_access_grants_instances" => true,
        "ListAccessGrantsLocations" | "list_access_grants_locations" => true,
        "ListAccessPoints" | "list_access_points" => true,
        "ListAccessPointsForDirectoryBuckets" | "list_access_points_for_directory_buckets" => true,
        "ListAccessPointsForObjectLambda" | "list_access_points_for_object_lambda" => true,
        "ListJobs" | "list_jobs" => true,
        "ListMultiRegionAccessPoints" | "list_multi_region_access_points" => true,
        "ListRegionalBuckets" | "list_regional_buckets" => true,
        "ListStorageLensConfigurations" | "list_storage_lens_configurations" => true,
        "ListStorageLensGroups" | "list_storage_lens_groups" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAccessGrant" | "get_access_grant" => op_get_access_grant::invoke(context, input).await,
        "GetAccessGrantsInstance" | "get_access_grants_instance" => op_get_access_grants_instance::invoke(context, input).await,
        "GetAccessGrantsLocation" | "get_access_grants_location" => op_get_access_grants_location::invoke(context, input).await,
        "GetStorageLensGroup" | "get_storage_lens_group" => op_get_storage_lens_group::invoke(context, input).await,
        "ListAccessGrants" | "list_access_grants" => op_list_access_grants::invoke(context, input).await,
        "ListAccessGrantsInstances" | "list_access_grants_instances" => op_list_access_grants_instances::invoke(context, input).await,
        "ListAccessGrantsLocations" | "list_access_grants_locations" => op_list_access_grants_locations::invoke(context, input).await,
        "ListAccessPoints" | "list_access_points" => op_list_access_points::invoke(context, input).await,
        "ListAccessPointsForDirectoryBuckets" | "list_access_points_for_directory_buckets" => op_list_access_points_for_directory_buckets::invoke(context, input).await,
        "ListAccessPointsForObjectLambda" | "list_access_points_for_object_lambda" => op_list_access_points_for_object_lambda::invoke(context, input).await,
        "ListJobs" | "list_jobs" => op_list_jobs::invoke(context, input).await,
        "ListMultiRegionAccessPoints" | "list_multi_region_access_points" => op_list_multi_region_access_points::invoke(context, input).await,
        "ListRegionalBuckets" | "list_regional_buckets" => op_list_regional_buckets::invoke(context, input).await,
        "ListStorageLensConfigurations" | "list_storage_lens_configurations" => op_list_storage_lens_configurations::invoke(context, input).await,
        "ListStorageLensGroups" | "list_storage_lens_groups" => op_list_storage_lens_groups::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3-control"))),
    }
}
