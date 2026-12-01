use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteConfigurationProfile",
            deferred_missing_binding(
                &["ApplicationId", "ConfigurationProfileId"],
                "Deletes a configuration profile. To prevent users from unintentionally deleting actively-used configuration profiles, enable deletion protection .",
            ),
        ),
        (
            "DeleteEnvironment",
            deferred_missing_binding(
                &["EnvironmentId", "ApplicationId"],
                "Deletes an environment. To prevent users from unintentionally deleting actively-used environments, enable deletion protection .",
            ),
        ),
        (
            "GetAccountSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is DeletionProtection, VendedMetrics; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns information about the status of the DeletionProtection parameter.",
            ),
        ),
        (
            "GetApplication",
            OperationOverlay {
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
                bind: [(
                    path("DeploymentStrategyId")?,
                    Binding::From {
                        operation: name("ListDeploymentStrategies")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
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
                bind: [(
                    path("ExtensionAssociationId")?,
                    Binding::From {
                        operation: name("ListExtensionAssociations")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Id")?, path("Arn")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("Id")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListApplications",
            OperationOverlay {
                queryable: vec![path("Id")?],
                ..read(
                    "Items",
                    Identity::Key(vec![path("Id")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListConfigurationProfiles",
            OperationOverlay {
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
            },
        ),
        (
            "ListDeploymentStrategies",
            OperationOverlay {
                queryable: vec![path("Id")?],
                ..read(
                    "Items",
                    Identity::Key(vec![path("Id")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEnvironments",
            OperationOverlay {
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
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListExperimentDefinitions",
            OperationOverlay {
                queryable: vec![path("Id")?],
                ..read(
                    "Items",
                    Identity::Key(vec![path("Id")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListExtensionAssociations",
            OperationOverlay {
                queryable: vec![path("Id")?],
                ..read(
                    "Items",
                    Identity::Key(vec![path("Id")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListExtensions",
            deferred(
                "Includes AWS-authored reference extensions without an account-owner request filter; the mixed collection is not customer-owned inventory.",
            ),
        ),
        (
            "StopDeployment",
            deferred_missing_binding(
                &["ApplicationId", "EnvironmentId", "DeploymentNumber"],
                "Stops a deployment. This API action works only on deployments that have a status of DEPLOYING , unless an AllowRevert parameter is supplied. If the AllowRevert parameter is supplied, the status of an in-progress deployment will…",
            ),
        ),
        (
            "UpdateAccountSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is DeletionProtection, VendedMetrics; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates the value of the DeletionProtection parameter.",
            ),
        ),
        (
            "UpdateExtension",
            deferred_missing_binding(
                &["ExtensionIdentifier"],
                "Updates an AppConfig extension. For more information about extensions, see Extending workflows in the AppConfig User Guide .",
            ),
        ),
        (
            "UpdateExtensionAssociation",
            deferred_missing_binding(
                &["ExtensionAssociationId"],
                "Updates an association. For more information about extensions and associations, see Extending workflows in the AppConfig User Guide .",
            ),
        ),
    ])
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
