use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetAccessGrant" | "get_access_grant" | "GetAccessGrantsInstance" | "get_access_grants_instance" | "GetAccessGrantsLocation" | "get_access_grants_location" | "GetStorageLensGroup" | "get_storage_lens_group" | "ListAccessGrants" | "list_access_grants" | "ListAccessGrantsInstances" | "list_access_grants_instances" | "ListAccessGrantsLocations" | "list_access_grants_locations" | "ListAccessPoints" | "list_access_points" | "ListAccessPointsForDirectoryBuckets" | "list_access_points_for_directory_buckets" | "ListAccessPointsForObjectLambda" | "list_access_points_for_object_lambda" | "ListJobs" | "list_jobs" | "ListMultiRegionAccessPoints" | "list_multi_region_access_points" | "ListRegionalBuckets" | "list_regional_buckets" | "ListStorageLensConfigurations" | "list_storage_lens_configurations" | "ListStorageLensGroups" | "list_storage_lens_groups" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAccessGrant" | "get_access_grant" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_access_grant::invoke(context, input)); future.await }
        "GetAccessGrantsInstance" | "get_access_grants_instance" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_access_grants_instance::invoke(context, input)); future.await }
        "GetAccessGrantsLocation" | "get_access_grants_location" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_access_grants_location::invoke(context, input)); future.await }
        "GetStorageLensGroup" | "get_storage_lens_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_storage_lens_group::invoke(context, input)); future.await }
        "ListAccessGrants" | "list_access_grants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_grants::invoke(context, input)); future.await }
        "ListAccessGrantsInstances" | "list_access_grants_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_grants_instances::invoke(context, input)); future.await }
        "ListAccessGrantsLocations" | "list_access_grants_locations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_grants_locations::invoke(context, input)); future.await }
        "ListAccessPoints" | "list_access_points" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_points::invoke(context, input)); future.await }
        "ListAccessPointsForDirectoryBuckets" | "list_access_points_for_directory_buckets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_points_for_directory_buckets::invoke(context, input)); future.await }
        "ListAccessPointsForObjectLambda" | "list_access_points_for_object_lambda" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_points_for_object_lambda::invoke(context, input)); future.await }
        "ListJobs" | "list_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_jobs::invoke(context, input)); future.await }
        "ListMultiRegionAccessPoints" | "list_multi_region_access_points" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_multi_region_access_points::invoke(context, input)); future.await }
        "ListRegionalBuckets" | "list_regional_buckets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_regional_buckets::invoke(context, input)); future.await }
        "ListStorageLensConfigurations" | "list_storage_lens_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_storage_lens_configurations::invoke(context, input)); future.await }
        "ListStorageLensGroups" | "list_storage_lens_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_storage_lens_groups::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3-control"))),
    }
}
