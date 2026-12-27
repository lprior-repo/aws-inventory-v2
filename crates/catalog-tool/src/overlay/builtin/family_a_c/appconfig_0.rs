use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetApplication",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("ApplicationId", "ListApplications", "Id")?,
                queryable: vec![path("Id")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("Id")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetDeploymentStrategy",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("DeploymentStrategyId", "ListDeploymentStrategies", "Id")?,
                queryable: vec![path("Id")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("Id")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetExtension",
            deferred(
                "ListExtensions includes AWS-authored reference extensions without an account-owner request filter; its child describe cannot run safely until an owned-only selector exists.",
            ),
        ),
        (
            "GetExtensionAssociation",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("ExtensionAssociationId", "ListExtensionAssociations", "Id")?,
                queryable: vec![path("Id")?, path("Arn")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("Id")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        ("ListApplications", list_items_by_id()?),
        ("ListConfigurationProfiles", list_application_items()?),
        ("ListDeploymentStrategies", list_items_by_id()?),
        ("ListEnvironments", list_application_items()?),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("ListExperimentDefinitions", list_items_by_id()?),
        ("ListExtensionAssociations", list_items_by_id()?),
        (
            "ListExtensions",
            deferred(
                "Includes AWS-authored reference extensions without an account-owner request filter; the mixed collection is not customer-owned inventory.",
            ),
        ),
    ])
}

fn list_items_by_id() -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path("Id")?],
        ..read(
            "Items",
            Identity::Key(vec![path("Id")?]),
            Scope::Region,
            token("NextToken", "NextToken")?,
        )?
    })
}

fn list_application_items() -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        class: Some(OverlayClass::Expand),
        bind: [(
            path("ApplicationId")?,
            Binding::From {
                operation: name("ListApplications")?,
                path: path("Id")?,
            },
        )]
        .into_iter()
        .collect(),
        queryable: vec![path("ApplicationId")?, path("Id")?],
        ..read(
            "Items",
            Identity::Key(vec![path("ApplicationId")?, path("Id")?]),
            Scope::Region,
            token("NextToken", "NextToken")?,
        )?
    })
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateApplication",
    "CreateConfigurationProfile",
    "CreateDeploymentStrategy",
    "CreateEnvironment",
    "CreateExperimentDefinition",
    "CreateExtension",
    "CreateExtensionAssociation",
    "CreateHostedConfigurationVersion",
    "DeleteApplication",
    "DeleteDeploymentStrategy",
    "DeleteExperimentDefinition",
    "DeleteExtension",
    "DeleteExtensionAssociation",
    "DeleteHostedConfigurationVersion",
    "GetConfiguration",
    "GetConfigurationProfile",
    "GetDeployment",
    "GetEnvironment",
    "GetExperimentDefinition",
    "GetExperimentRun",
    "GetHostedConfigurationVersion",
    "ListDeployments",
    "ListExperimentRunEvents",
    "ListExperimentRuns",
    "ListHostedConfigurationVersions",
    "ListTagsForResource",
    "StartDeployment",
    "StartExperimentRun",
    "StopExperimentRun",
    "TagResource",
    "UntagResource",
    "UpdateApplication",
    "UpdateConfigurationProfile",
    "UpdateDeploymentStrategy",
    "UpdateEnvironment",
    "UpdateExperimentDefinition",
    "UpdateExperimentRun",
    "ValidateConfiguration",
];

reviewed_deferrals! {
    "DeleteConfigurationProfile" => Requires(&["ApplicationId", "ConfigurationProfileId"], "Deletes a configuration profile. To prevent users from unintentionally deleting actively-used configuration profiles, enable deletion protection ."),
    "DeleteEnvironment" => Requires(&["EnvironmentId", "ApplicationId"], "Deletes an environment. To prevent users from unintentionally deleting actively-used environments, enable deletion protection ."),
    "GetAccountSettings" => Output("DeletionProtection, VendedMetrics", "Returns information about the status of the DeletionProtection parameter."),
    "StopDeployment" => Requires(&["ApplicationId", "EnvironmentId", "DeploymentNumber"], "Stops a deployment. This API action works only on deployments that have a status of DEPLOYING , unless an AllowRevert parameter is supplied. If the AllowRevert parameter is supplied, the status of an in-progress deployment will…"),
    "UpdateAccountSettings" => Output("DeletionProtection, VendedMetrics", "Updates the value of the DeletionProtection parameter."),
    "UpdateExtension" => Requires(&["ExtensionIdentifier"], "Updates an AppConfig extension. For more information about extensions, see Extending workflows in the AppConfig User Guide ."),
    "UpdateExtensionAssociation" => Requires(&["ExtensionAssociationId"], "Updates an association. For more information about extensions and associations, see Extending workflows in the AppConfig User Guide ."),
}
