use super::support::{entries, karn, op, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elastic-beanstalk",
        entries(&[
            op(
                "DescribeApplications",
                "Applications",
                karn("ApplicationArn"),
                page(),
            )
            .query(&["ApplicationArn", "ApplicationName"]),
            op(
                "DescribeApplicationVersions",
                "ApplicationVersions",
                karn("ApplicationVersionArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["ApplicationVersionArn", "ApplicationName", "Status"]),
            op(
                "DescribeEnvironments",
                "Environments",
                karn("EnvironmentArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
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
            ]),
        ])?,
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
