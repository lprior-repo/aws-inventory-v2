use super::support::{inventory_rows, karn, next_token, page, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elastic-beanstalk",
        inventory_rows! {
            "DescribeApplications" => listed("Applications", karn("ApplicationArn"), page(),
                &["ApplicationArn", "ApplicationName"]),
            "DescribeApplicationVersions" => listed("ApplicationVersions", karn("ApplicationVersionArn"),
                next_token(), &["ApplicationVersionArn", "ApplicationName", "Status"]),
            "DescribeEnvironments" => listed("Environments", karn("EnvironmentArn"),
                next_token(),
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
