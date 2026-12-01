use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "license_manager/op_get_license.rs"]
mod op_get_license;
#[path = "license_manager/op_get_license_asset_group.rs"]
mod op_get_license_asset_group;
#[path = "license_manager/op_get_license_configuration.rs"]
mod op_get_license_configuration;
#[path = "license_manager/op_get_license_manager_report_generator.rs"]
mod op_get_license_manager_report_generator;
#[path = "license_manager/op_list_license_asset_groups.rs"]
mod op_list_license_asset_groups;
#[path = "license_manager/op_list_license_configurations.rs"]
mod op_list_license_configurations;
#[path = "license_manager/op_list_license_manager_report_generators.rs"]
mod op_list_license_manager_report_generators;
#[path = "license_manager/op_list_licenses.rs"]
mod op_list_licenses;
#[path = "license_manager/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_licensemanager::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_licensemanager::Client>("aws_sdk_licensemanager", context.max_body_bytes(), || {
        let config = aws_sdk_licensemanager::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_licensemanager::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetLicense" | "get_license" | "GetLicenseAssetGroup" | "get_license_asset_group" | "GetLicenseConfiguration" | "get_license_configuration" | "GetLicenseManagerReportGenerator" | "get_license_manager_report_generator" | "ListLicenseAssetGroups" | "list_license_asset_groups" | "ListLicenseConfigurations" | "list_license_configurations" | "ListLicenseManagerReportGenerators" | "list_license_manager_report_generators" | "ListLicenses" | "list_licenses" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetLicense" | "get_license" => op_get_license::invoke(context, input).await,
        "GetLicenseAssetGroup" | "get_license_asset_group" => op_get_license_asset_group::invoke(context, input).await,
        "GetLicenseConfiguration" | "get_license_configuration" => op_get_license_configuration::invoke(context, input).await,
        "GetLicenseManagerReportGenerator" | "get_license_manager_report_generator" => op_get_license_manager_report_generator::invoke(context, input).await,
        "ListLicenseAssetGroups" | "list_license_asset_groups" => op_list_license_asset_groups::invoke(context, input).await,
        "ListLicenseConfigurations" | "list_license_configurations" => op_list_license_configurations::invoke(context, input).await,
        "ListLicenseManagerReportGenerators" | "list_license_manager_report_generators" => op_list_license_manager_report_generators::invoke(context, input).await,
        "ListLicenses" | "list_licenses" => op_list_licenses::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "license-manager"))),
    }
}
