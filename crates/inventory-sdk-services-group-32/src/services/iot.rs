use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iot/op_describe_authorizer.rs"]
mod op_describe_authorizer;
#[path = "iot/op_describe_billing_group.rs"]
mod op_describe_billing_group;
#[path = "iot/op_describe_certificate_provider.rs"]
mod op_describe_certificate_provider;
#[path = "iot/op_describe_custom_metric.rs"]
mod op_describe_custom_metric;
#[path = "iot/op_describe_default_authorizer.rs"]
mod op_describe_default_authorizer;
#[path = "iot/op_describe_dimension.rs"]
mod op_describe_dimension;
#[path = "iot/op_describe_domain_configuration.rs"]
mod op_describe_domain_configuration;
#[path = "iot/op_describe_fleet_metric.rs"]
mod op_describe_fleet_metric;
#[path = "iot/op_describe_mitigation_action.rs"]
mod op_describe_mitigation_action;
#[path = "iot/op_describe_role_alias.rs"]
mod op_describe_role_alias;
#[path = "iot/op_describe_scheduled_audit.rs"]
mod op_describe_scheduled_audit;
#[path = "iot/op_describe_security_profile.rs"]
mod op_describe_security_profile;
#[path = "iot/op_describe_thing_group.rs"]
mod op_describe_thing_group;
#[path = "iot/op_list_attached_policies.rs"]
mod op_list_attached_policies;
#[path = "iot/op_list_audit_suppressions.rs"]
mod op_list_audit_suppressions;
#[path = "iot/op_list_authorizers.rs"]
mod op_list_authorizers;
#[path = "iot/op_list_billing_groups.rs"]
mod op_list_billing_groups;
#[path = "iot/op_list_ca_certificates.rs"]
mod op_list_ca_certificates;
#[path = "iot/op_list_certificate_providers.rs"]
mod op_list_certificate_providers;
#[path = "iot/op_list_certificates.rs"]
mod op_list_certificates;
#[path = "iot/op_list_certificates_by_ca.rs"]
mod op_list_certificates_by_ca;
#[path = "iot/op_list_commands.rs"]
mod op_list_commands;
#[path = "iot/op_list_custom_metrics.rs"]
mod op_list_custom_metrics;
#[path = "iot/op_list_dimensions.rs"]
mod op_list_dimensions;
#[path = "iot/op_list_domain_configurations.rs"]
mod op_list_domain_configurations;
#[path = "iot/op_list_fleet_metrics.rs"]
mod op_list_fleet_metrics;
#[path = "iot/op_list_job_templates.rs"]
mod op_list_job_templates;
#[path = "iot/op_list_jobs.rs"]
mod op_list_jobs;
#[path = "iot/op_list_mitigation_actions.rs"]
mod op_list_mitigation_actions;
#[path = "iot/op_list_ota_updates.rs"]
mod op_list_ota_updates;
#[path = "iot/op_list_outgoing_certificates.rs"]
mod op_list_outgoing_certificates;
#[path = "iot/op_list_package_versions.rs"]
mod op_list_package_versions;
#[path = "iot/op_list_packages.rs"]
mod op_list_packages;
#[path = "iot/op_list_policies.rs"]
mod op_list_policies;
#[path = "iot/op_list_policy_versions.rs"]
mod op_list_policy_versions;
#[path = "iot/op_list_provisioning_template_versions.rs"]
mod op_list_provisioning_template_versions;
#[path = "iot/op_list_provisioning_templates.rs"]
mod op_list_provisioning_templates;
#[path = "iot/op_list_role_aliases.rs"]
mod op_list_role_aliases;
#[path = "iot/op_list_scheduled_audits.rs"]
mod op_list_scheduled_audits;
#[path = "iot/op_list_security_profiles.rs"]
mod op_list_security_profiles;
#[path = "iot/op_list_streams.rs"]
mod op_list_streams;
#[path = "iot/op_list_thing_groups.rs"]
mod op_list_thing_groups;
#[path = "iot/op_list_thing_types.rs"]
mod op_list_thing_types;
#[path = "iot/op_list_topic_rules.rs"]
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
    match operation {
        "DescribeAuthorizer" | "describe_authorizer" => true,
        "DescribeBillingGroup" | "describe_billing_group" => true,
        "DescribeCertificateProvider" | "describe_certificate_provider" => true,
        "DescribeCustomMetric" | "describe_custom_metric" => true,
        "DescribeDefaultAuthorizer" | "describe_default_authorizer" => true,
        "DescribeDimension" | "describe_dimension" => true,
        "DescribeDomainConfiguration" | "describe_domain_configuration" => true,
        "DescribeFleetMetric" | "describe_fleet_metric" => true,
        "DescribeMitigationAction" | "describe_mitigation_action" => true,
        "DescribeRoleAlias" | "describe_role_alias" => true,
        "DescribeScheduledAudit" | "describe_scheduled_audit" => true,
        "DescribeSecurityProfile" | "describe_security_profile" => true,
        "DescribeThingGroup" | "describe_thing_group" => true,
        "ListAttachedPolicies" | "list_attached_policies" => true,
        "ListAuditSuppressions" | "list_audit_suppressions" => true,
        "ListAuthorizers" | "list_authorizers" => true,
        "ListBillingGroups" | "list_billing_groups" => true,
        "ListCACertificates" | "list_ca_certificates" => true,
        "ListCertificateProviders" | "list_certificate_providers" => true,
        "ListCertificates" | "list_certificates" => true,
        "ListCertificatesByCA" | "list_certificates_by_ca" => true,
        "ListCommands" | "list_commands" => true,
        "ListCustomMetrics" | "list_custom_metrics" => true,
        "ListDimensions" | "list_dimensions" => true,
        "ListDomainConfigurations" | "list_domain_configurations" => true,
        "ListFleetMetrics" | "list_fleet_metrics" => true,
        "ListJobTemplates" | "list_job_templates" => true,
        "ListJobs" | "list_jobs" => true,
        "ListMitigationActions" | "list_mitigation_actions" => true,
        "ListOTAUpdates" | "list_ota_updates" => true,
        "ListOutgoingCertificates" | "list_outgoing_certificates" => true,
        "ListPackageVersions" | "list_package_versions" => true,
        "ListPackages" | "list_packages" => true,
        "ListPolicies" | "list_policies" => true,
        "ListPolicyVersions" | "list_policy_versions" => true,
        "ListProvisioningTemplateVersions" | "list_provisioning_template_versions" => true,
        "ListProvisioningTemplates" | "list_provisioning_templates" => true,
        "ListRoleAliases" | "list_role_aliases" => true,
        "ListScheduledAudits" | "list_scheduled_audits" => true,
        "ListSecurityProfiles" | "list_security_profiles" => true,
        "ListStreams" | "list_streams" => true,
        "ListThingGroups" | "list_thing_groups" => true,
        "ListThingTypes" | "list_thing_types" => true,
        "ListTopicRules" | "list_topic_rules" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAuthorizer" | "describe_authorizer" => op_describe_authorizer::invoke(context, input).await,
        "DescribeBillingGroup" | "describe_billing_group" => op_describe_billing_group::invoke(context, input).await,
        "DescribeCertificateProvider" | "describe_certificate_provider" => op_describe_certificate_provider::invoke(context, input).await,
        "DescribeCustomMetric" | "describe_custom_metric" => op_describe_custom_metric::invoke(context, input).await,
        "DescribeDefaultAuthorizer" | "describe_default_authorizer" => op_describe_default_authorizer::invoke(context, input).await,
        "DescribeDimension" | "describe_dimension" => op_describe_dimension::invoke(context, input).await,
        "DescribeDomainConfiguration" | "describe_domain_configuration" => op_describe_domain_configuration::invoke(context, input).await,
        "DescribeFleetMetric" | "describe_fleet_metric" => op_describe_fleet_metric::invoke(context, input).await,
        "DescribeMitigationAction" | "describe_mitigation_action" => op_describe_mitigation_action::invoke(context, input).await,
        "DescribeRoleAlias" | "describe_role_alias" => op_describe_role_alias::invoke(context, input).await,
        "DescribeScheduledAudit" | "describe_scheduled_audit" => op_describe_scheduled_audit::invoke(context, input).await,
        "DescribeSecurityProfile" | "describe_security_profile" => op_describe_security_profile::invoke(context, input).await,
        "DescribeThingGroup" | "describe_thing_group" => op_describe_thing_group::invoke(context, input).await,
        "ListAttachedPolicies" | "list_attached_policies" => op_list_attached_policies::invoke(context, input).await,
        "ListAuditSuppressions" | "list_audit_suppressions" => op_list_audit_suppressions::invoke(context, input).await,
        "ListAuthorizers" | "list_authorizers" => op_list_authorizers::invoke(context, input).await,
        "ListBillingGroups" | "list_billing_groups" => op_list_billing_groups::invoke(context, input).await,
        "ListCACertificates" | "list_ca_certificates" => op_list_ca_certificates::invoke(context, input).await,
        "ListCertificateProviders" | "list_certificate_providers" => op_list_certificate_providers::invoke(context, input).await,
        "ListCertificates" | "list_certificates" => op_list_certificates::invoke(context, input).await,
        "ListCertificatesByCA" | "list_certificates_by_ca" => op_list_certificates_by_ca::invoke(context, input).await,
        "ListCommands" | "list_commands" => op_list_commands::invoke(context, input).await,
        "ListCustomMetrics" | "list_custom_metrics" => op_list_custom_metrics::invoke(context, input).await,
        "ListDimensions" | "list_dimensions" => op_list_dimensions::invoke(context, input).await,
        "ListDomainConfigurations" | "list_domain_configurations" => op_list_domain_configurations::invoke(context, input).await,
        "ListFleetMetrics" | "list_fleet_metrics" => op_list_fleet_metrics::invoke(context, input).await,
        "ListJobTemplates" | "list_job_templates" => op_list_job_templates::invoke(context, input).await,
        "ListJobs" | "list_jobs" => op_list_jobs::invoke(context, input).await,
        "ListMitigationActions" | "list_mitigation_actions" => op_list_mitigation_actions::invoke(context, input).await,
        "ListOTAUpdates" | "list_ota_updates" => op_list_ota_updates::invoke(context, input).await,
        "ListOutgoingCertificates" | "list_outgoing_certificates" => op_list_outgoing_certificates::invoke(context, input).await,
        "ListPackageVersions" | "list_package_versions" => op_list_package_versions::invoke(context, input).await,
        "ListPackages" | "list_packages" => op_list_packages::invoke(context, input).await,
        "ListPolicies" | "list_policies" => op_list_policies::invoke(context, input).await,
        "ListPolicyVersions" | "list_policy_versions" => op_list_policy_versions::invoke(context, input).await,
        "ListProvisioningTemplateVersions" | "list_provisioning_template_versions" => op_list_provisioning_template_versions::invoke(context, input).await,
        "ListProvisioningTemplates" | "list_provisioning_templates" => op_list_provisioning_templates::invoke(context, input).await,
        "ListRoleAliases" | "list_role_aliases" => op_list_role_aliases::invoke(context, input).await,
        "ListScheduledAudits" | "list_scheduled_audits" => op_list_scheduled_audits::invoke(context, input).await,
        "ListSecurityProfiles" | "list_security_profiles" => op_list_security_profiles::invoke(context, input).await,
        "ListStreams" | "list_streams" => op_list_streams::invoke(context, input).await,
        "ListThingGroups" | "list_thing_groups" => op_list_thing_groups::invoke(context, input).await,
        "ListThingTypes" | "list_thing_types" => op_list_thing_types::invoke(context, input).await,
        "ListTopicRules" | "list_topic_rules" => op_list_topic_rules::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot"))),
    }
}
