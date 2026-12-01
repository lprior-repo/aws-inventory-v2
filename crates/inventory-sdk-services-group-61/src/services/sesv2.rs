use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "sesv2/op_get_dedicated_ips.rs"]
mod op_get_dedicated_ips;
#[path = "sesv2/op_list_configuration_sets.rs"]
mod op_list_configuration_sets;
#[path = "sesv2/op_list_contact_lists.rs"]
mod op_list_contact_lists;
#[path = "sesv2/op_list_custom_verification_email_templates.rs"]
mod op_list_custom_verification_email_templates;
#[path = "sesv2/op_list_dedicated_ip_pools.rs"]
mod op_list_dedicated_ip_pools;
#[path = "sesv2/op_list_deliverability_test_reports.rs"]
mod op_list_deliverability_test_reports;
#[path = "sesv2/op_list_email_identities.rs"]
mod op_list_email_identities;
#[path = "sesv2/op_list_email_identity_certificates.rs"]
mod op_list_email_identity_certificates;
#[path = "sesv2/op_list_email_templates.rs"]
mod op_list_email_templates;
#[path = "sesv2/op_list_export_jobs.rs"]
mod op_list_export_jobs;
#[path = "sesv2/op_list_import_jobs.rs"]
mod op_list_import_jobs;
#[path = "sesv2/op_list_multi_region_endpoints.rs"]
mod op_list_multi_region_endpoints;
#[path = "sesv2/op_list_recommendations.rs"]
mod op_list_recommendations;
#[path = "sesv2/op_list_reputation_entities.rs"]
mod op_list_reputation_entities;
#[path = "sesv2/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "sesv2/op_list_tenants.rs"]
mod op_list_tenants;

fn client(context: &Context) -> Result<aws_sdk_sesv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_sesv2::Client>("aws_sdk_sesv2", context.max_body_bytes(), || {
        let config = aws_sdk_sesv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_sesv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetDedicatedIps" | "get_dedicated_ips" => true,
        "ListConfigurationSets" | "list_configuration_sets" => true,
        "ListContactLists" | "list_contact_lists" => true,
        "ListCustomVerificationEmailTemplates" | "list_custom_verification_email_templates" => true,
        "ListDedicatedIpPools" | "list_dedicated_ip_pools" => true,
        "ListDeliverabilityTestReports" | "list_deliverability_test_reports" => true,
        "ListEmailIdentities" | "list_email_identities" => true,
        "ListEmailIdentityCertificates" | "list_email_identity_certificates" => true,
        "ListEmailTemplates" | "list_email_templates" => true,
        "ListExportJobs" | "list_export_jobs" => true,
        "ListImportJobs" | "list_import_jobs" => true,
        "ListMultiRegionEndpoints" | "list_multi_region_endpoints" => true,
        "ListRecommendations" | "list_recommendations" => true,
        "ListReputationEntities" | "list_reputation_entities" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTenants" | "list_tenants" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDedicatedIps" | "get_dedicated_ips" => op_get_dedicated_ips::invoke(context, input).await,
        "ListConfigurationSets" | "list_configuration_sets" => op_list_configuration_sets::invoke(context, input).await,
        "ListContactLists" | "list_contact_lists" => op_list_contact_lists::invoke(context, input).await,
        "ListCustomVerificationEmailTemplates" | "list_custom_verification_email_templates" => op_list_custom_verification_email_templates::invoke(context, input).await,
        "ListDedicatedIpPools" | "list_dedicated_ip_pools" => op_list_dedicated_ip_pools::invoke(context, input).await,
        "ListDeliverabilityTestReports" | "list_deliverability_test_reports" => op_list_deliverability_test_reports::invoke(context, input).await,
        "ListEmailIdentities" | "list_email_identities" => op_list_email_identities::invoke(context, input).await,
        "ListEmailIdentityCertificates" | "list_email_identity_certificates" => op_list_email_identity_certificates::invoke(context, input).await,
        "ListEmailTemplates" | "list_email_templates" => op_list_email_templates::invoke(context, input).await,
        "ListExportJobs" | "list_export_jobs" => op_list_export_jobs::invoke(context, input).await,
        "ListImportJobs" | "list_import_jobs" => op_list_import_jobs::invoke(context, input).await,
        "ListMultiRegionEndpoints" | "list_multi_region_endpoints" => op_list_multi_region_endpoints::invoke(context, input).await,
        "ListRecommendations" | "list_recommendations" => op_list_recommendations::invoke(context, input).await,
        "ListReputationEntities" | "list_reputation_entities" => op_list_reputation_entities::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTenants" | "list_tenants" => op_list_tenants::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sesv2"))),
    }
}
