use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_authorizer;
mod op_describe_billing_group;
mod op_describe_certificate_provider;
mod op_describe_custom_metric;
mod op_describe_default_authorizer;
mod op_describe_dimension;
mod op_describe_domain_configuration;
mod op_describe_fleet_metric;
mod op_describe_mitigation_action;
mod op_describe_role_alias;
mod op_describe_scheduled_audit;
mod op_describe_security_profile;
mod op_describe_thing_group;
mod op_list_attached_policies;
mod op_list_audit_suppressions;
mod op_list_authorizers;
mod op_list_billing_groups;
mod op_list_ca_certificates;
mod op_list_certificate_providers;
mod op_list_certificates;
mod op_list_certificates_by_ca;
mod op_list_commands;
mod op_list_custom_metrics;
mod op_list_dimensions;
mod op_list_domain_configurations;
mod op_list_fleet_metrics;
mod op_list_job_templates;
mod op_list_jobs;
mod op_list_mitigation_actions;
mod op_list_ota_updates;
mod op_list_outgoing_certificates;
mod op_list_package_versions;
mod op_list_packages;
mod op_list_policies;
mod op_list_policy_versions;
mod op_list_provisioning_template_versions;
mod op_list_provisioning_templates;
mod op_list_role_aliases;
mod op_list_scheduled_audits;
mod op_list_security_profiles;
mod op_list_streams;
mod op_list_thing_groups;
mod op_list_thing_types;
mod op_list_topic_rules;

fn client(context: &Context) -> Result<aws_sdk_iot::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iot::Client>("aws_sdk_iot", context.max_body_bytes(), || {
        let config = aws_sdk_iot::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iot::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAuthorizer" | "describe_authorizer" | "DescribeBillingGroup" | "describe_billing_group" | "DescribeCertificateProvider" | "describe_certificate_provider" | "DescribeCustomMetric" | "describe_custom_metric" | "DescribeDefaultAuthorizer" | "describe_default_authorizer" | "DescribeDimension" | "describe_dimension" | "DescribeDomainConfiguration" | "describe_domain_configuration" | "DescribeFleetMetric" | "describe_fleet_metric" | "DescribeMitigationAction" | "describe_mitigation_action" | "DescribeRoleAlias" | "describe_role_alias" | "DescribeScheduledAudit" | "describe_scheduled_audit" | "DescribeSecurityProfile" | "describe_security_profile" | "DescribeThingGroup" | "describe_thing_group" | "ListAttachedPolicies" | "list_attached_policies" | "ListAuditSuppressions" | "list_audit_suppressions" | "ListAuthorizers" | "list_authorizers" | "ListBillingGroups" | "list_billing_groups" | "ListCACertificates" | "list_ca_certificates" | "ListCertificateProviders" | "list_certificate_providers" | "ListCertificates" | "list_certificates" | "ListCertificatesByCA" | "list_certificates_by_ca" | "ListCommands" | "list_commands" | "ListCustomMetrics" | "list_custom_metrics" | "ListDimensions" | "list_dimensions" | "ListDomainConfigurations" | "list_domain_configurations" | "ListFleetMetrics" | "list_fleet_metrics" | "ListJobTemplates" | "list_job_templates" | "ListJobs" | "list_jobs" | "ListMitigationActions" | "list_mitigation_actions" | "ListOTAUpdates" | "list_ota_updates" | "ListOutgoingCertificates" | "list_outgoing_certificates" | "ListPackageVersions" | "list_package_versions" | "ListPackages" | "list_packages" | "ListPolicies" | "list_policies" | "ListPolicyVersions" | "list_policy_versions" | "ListProvisioningTemplateVersions" | "list_provisioning_template_versions" | "ListProvisioningTemplates" | "list_provisioning_templates" | "ListRoleAliases" | "list_role_aliases" | "ListScheduledAudits" | "list_scheduled_audits" | "ListSecurityProfiles" | "list_security_profiles" | "ListStreams" | "list_streams" | "ListThingGroups" | "list_thing_groups" | "ListThingTypes" | "list_thing_types" | "ListTopicRules" | "list_topic_rules")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAuthorizer" | "describe_authorizer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_authorizer::invoke(context, input)); future.await }
        "DescribeBillingGroup" | "describe_billing_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_billing_group::invoke(context, input)); future.await }
        "DescribeCertificateProvider" | "describe_certificate_provider" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_certificate_provider::invoke(context, input)); future.await }
        "DescribeCustomMetric" | "describe_custom_metric" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_custom_metric::invoke(context, input)); future.await }
        "DescribeDefaultAuthorizer" | "describe_default_authorizer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_default_authorizer::invoke(context, input)); future.await }
        "DescribeDimension" | "describe_dimension" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_dimension::invoke(context, input)); future.await }
        "DescribeDomainConfiguration" | "describe_domain_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_domain_configuration::invoke(context, input)); future.await }
        "DescribeFleetMetric" | "describe_fleet_metric" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fleet_metric::invoke(context, input)); future.await }
        "DescribeMitigationAction" | "describe_mitigation_action" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_mitigation_action::invoke(context, input)); future.await }
        "DescribeRoleAlias" | "describe_role_alias" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_role_alias::invoke(context, input)); future.await }
        "DescribeScheduledAudit" | "describe_scheduled_audit" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_scheduled_audit::invoke(context, input)); future.await }
        "DescribeSecurityProfile" | "describe_security_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_security_profile::invoke(context, input)); future.await }
        "DescribeThingGroup" | "describe_thing_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_thing_group::invoke(context, input)); future.await }
        "ListAttachedPolicies" | "list_attached_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_attached_policies::invoke(context, input)); future.await }
        "ListAuditSuppressions" | "list_audit_suppressions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_audit_suppressions::invoke(context, input)); future.await }
        "ListAuthorizers" | "list_authorizers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_authorizers::invoke(context, input)); future.await }
        "ListBillingGroups" | "list_billing_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_billing_groups::invoke(context, input)); future.await }
        "ListCACertificates" | "list_ca_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ca_certificates::invoke(context, input)); future.await }
        "ListCertificateProviders" | "list_certificate_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_certificate_providers::invoke(context, input)); future.await }
        "ListCertificates" | "list_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_certificates::invoke(context, input)); future.await }
        "ListCertificatesByCA" | "list_certificates_by_ca" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_certificates_by_ca::invoke(context, input)); future.await }
        "ListCommands" | "list_commands" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_commands::invoke(context, input)); future.await }
        "ListCustomMetrics" | "list_custom_metrics" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_metrics::invoke(context, input)); future.await }
        "ListDimensions" | "list_dimensions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dimensions::invoke(context, input)); future.await }
        "ListDomainConfigurations" | "list_domain_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domain_configurations::invoke(context, input)); future.await }
        "ListFleetMetrics" | "list_fleet_metrics" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_fleet_metrics::invoke(context, input)); future.await }
        "ListJobTemplates" | "list_job_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_job_templates::invoke(context, input)); future.await }
        "ListJobs" | "list_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_jobs::invoke(context, input)); future.await }
        "ListMitigationActions" | "list_mitigation_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_mitigation_actions::invoke(context, input)); future.await }
        "ListOTAUpdates" | "list_ota_updates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ota_updates::invoke(context, input)); future.await }
        "ListOutgoingCertificates" | "list_outgoing_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_outgoing_certificates::invoke(context, input)); future.await }
        "ListPackageVersions" | "list_package_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_package_versions::invoke(context, input)); future.await }
        "ListPackages" | "list_packages" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_packages::invoke(context, input)); future.await }
        "ListPolicies" | "list_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policies::invoke(context, input)); future.await }
        "ListPolicyVersions" | "list_policy_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policy_versions::invoke(context, input)); future.await }
        "ListProvisioningTemplateVersions" | "list_provisioning_template_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_provisioning_template_versions::invoke(context, input)); future.await }
        "ListProvisioningTemplates" | "list_provisioning_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_provisioning_templates::invoke(context, input)); future.await }
        "ListRoleAliases" | "list_role_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_role_aliases::invoke(context, input)); future.await }
        "ListScheduledAudits" | "list_scheduled_audits" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scheduled_audits::invoke(context, input)); future.await }
        "ListSecurityProfiles" | "list_security_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_security_profiles::invoke(context, input)); future.await }
        "ListStreams" | "list_streams" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_streams::invoke(context, input)); future.await }
        "ListThingGroups" | "list_thing_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_thing_groups::invoke(context, input)); future.await }
        "ListThingTypes" | "list_thing_types" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_thing_types::invoke(context, input)); future.await }
        "ListTopicRules" | "list_topic_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_topic_rules::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot"))),
    }
}
