use super::support::{arn, inventory, queried, reviewed_with_model_deferrals, token};
use crate::overlay::{NameError, Paginator, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elastic-beanstalk",
        vec![
            queried(
                inventory(
                    "DescribeApplications",
                    "Applications",
                    arn("ApplicationArn")?,
                    Paginator::None,
                )?,
                &["ApplicationArn", "ApplicationName"],
            )?,
            queried(
                inventory(
                    "DescribeApplicationVersions",
                    "ApplicationVersions",
                    arn("ApplicationVersionArn")?,
                    token("NextToken", "NextToken")?,
                )?,
                &["ApplicationVersionArn", "ApplicationName", "Status"],
            )?,
            queried(
                inventory(
                    "DescribeEnvironments",
                    "Environments",
                    arn("EnvironmentArn")?,
                    token("NextToken", "NextToken")?,
                )?,
                &[
                    "EnvironmentArn",
                    "OperationsRole",
                    "EnvironmentName",
                    "EnvironmentId",
                    "ApplicationName",
                    "SolutionStackName",
                    "TemplateName",
                    "CNAME",
                    "Status",
                    "HealthStatus",
                ],
            )?,
        ],
        &[
            super::s_elastic_beanstalk_decisions_0::ENTRIES,
            super::s_elastic_beanstalk_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "ApplyEnvironmentManagedAction",
    "AssociateEnvironmentOperationsRole",
    "CheckDNSAvailability",
    "CreateApplication",
    "CreateApplicationVersion",
    "CreateConfigurationTemplate",
    "CreateEnvironment",
    "CreatePlatformVersion",
    "DeleteApplication",
    "DeleteApplicationVersion",
    "DeleteConfigurationTemplate",
    "DeleteEnvironmentConfiguration",
    "DescribeConfigurationSettings",
    "DisassociateEnvironmentOperationsRole",
    "ListTagsForResource",
    "RequestEnvironmentInfo",
    "RetrieveEnvironmentInfo",
    "UpdateApplication",
    "UpdateApplicationResourceLifecycle",
    "UpdateApplicationVersion",
    "UpdateConfigurationTemplate",
    "UpdateTagsForResource",
    "ValidateConfigurationSettings",
];
