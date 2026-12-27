use super::support::{inventory_rows, karn, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elastic-beanstalk",
        inventory_rows! {
            "DescribeApplications" => listed("Applications", karn("ApplicationArn"), page(),
                &["ApplicationArn", "ApplicationName"]),
            "DescribeApplicationVersions" => listed("ApplicationVersions", karn("ApplicationVersionArn"),
                tok2("NextToken", "NextToken"), &["ApplicationVersionArn", "ApplicationName", "Status"]),
            "DescribeEnvironments" => listed("Environments", karn("EnvironmentArn"),
                tok2("NextToken", "NextToken"),
                &["EnvironmentArn", "OperationsRole", "EnvironmentName", "EnvironmentId", "ApplicationName", "SolutionStackName", "TemplateName", "CNAME", "Status", "HealthStatus"]),
        }?,
        &[
            super::s_elastic_beanstalk_decisions_0::ENTRIES,
            super::s_elastic_beanstalk_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    ApplyEnvironmentManagedAction, AssociateEnvironmentOperationsRole, CheckDNSAvailability,
    CreateApplication, CreateApplicationVersion, CreateConfigurationTemplate, CreateEnvironment,
    CreatePlatformVersion, DeleteApplication, DeleteApplicationVersion, DeleteConfigurationTemplate,
    DeleteEnvironmentConfiguration, DescribeConfigurationSettings,
    DisassociateEnvironmentOperationsRole, ListTagsForResource, RequestEnvironmentInfo,
    RetrieveEnvironmentInfo, UpdateApplication, UpdateApplicationResourceLifecycle,
    UpdateApplicationVersion, UpdateConfigurationTemplate, UpdateTagsForResource,
    ValidateConfigurationSettings,
}
