use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateApplication",
            deferred_missing_binding(
                &["Name"],
                "Creates an application. In AppConfig, an application is simply an organizational construct like a folder. This organizational construct has a relationship with some unit of executable code. For example, you could create an…",
            ),
        ),
        (
            "CreateConfigurationProfile",
            deferred_missing_binding(
                &["ApplicationId", "Name", "LocationUri"],
                "Creates a configuration profile, which is information that enables AppConfig to access the configuration source. Valid configuration sources include the following: Configuration data in YAML, JSON, and other formats stored in the…",
            ),
        ),
        (
            "CreateDeploymentStrategy",
            deferred_missing_binding(
                &["Name", "DeploymentDurationInMinutes", "GrowthFactor"],
                "Creates a deployment strategy that defines important criteria for rolling out your configuration to the designated targets. A deployment strategy includes the overall duration required, a percentage of targets to receive the…",
            ),
        ),
        (
            "CreateEnvironment",
            deferred_missing_binding(
                &["ApplicationId", "Name"],
                "Creates an environment. For each application, you define one or more environments. An environment is a deployment group of AppConfig targets, such as applications in a Beta or Production environment. You can also define…",
            ),
        ),
        (
            "CreateExperimentDefinition",
            deferred_missing_binding(
                &[
                    "ApplicationIdentifier",
                    "Name",
                    "ConfigurationProfileIdentifier",
                    "EnvironmentIdentifier",
                    "FlagKey",
                    "Treatments",
                    "Control",
                    "AudienceRule",
                ],
                "Creates an experiment definition in AppConfig. An experiment definition describes the purpose, scope, and operational configuration of an experiment, including the target audience, feature flag, and treatment configurations.",
            ),
        ),
        (
            "CreateExtension",
            deferred_missing_binding(
                &["Name", "Actions"],
                "Creates an AppConfig extension. An extension augments your ability to inject logic or behavior at different points during the AppConfig workflow of creating or deploying a configuration. You can create your own extensions or use…",
            ),
        ),
        (
            "CreateExtensionAssociation",
            deferred_missing_binding(
                &["ExtensionIdentifier", "ResourceIdentifier"],
                "When you create an extension or configure an Amazon Web Services authored extension, you associate the extension with an AppConfig application, environment, or configuration profile. For example, you can choose to run the…",
            ),
        ),
        (
            "CreateHostedConfigurationVersion",
            deferred_missing_binding(
                &[
                    "ApplicationId",
                    "ConfigurationProfileId",
                    "Content",
                    "ContentType",
                ],
                "Creates a new configuration in the AppConfig hosted configuration store. If you're creating a feature flag, we recommend you familiarize yourself with the JSON schema for feature flag data. For more information, see Type…",
            ),
        ),
        (
            "DeleteApplication",
            deferred_missing_binding(&["ApplicationId"], "Deletes an application."),
        ),
        (
            "DeleteConfigurationProfile",
            deferred_missing_binding(
                &["ApplicationId", "ConfigurationProfileId"],
                "Deletes a configuration profile. To prevent users from unintentionally deleting actively-used configuration profiles, enable deletion protection .",
            ),
        ),
        (
            "DeleteDeploymentStrategy",
            deferred_missing_binding(&["DeploymentStrategyId"], "Deletes a deployment strategy."),
        ),
        (
            "DeleteEnvironment",
            deferred_missing_binding(
                &["EnvironmentId", "ApplicationId"],
                "Deletes an environment. To prevent users from unintentionally deleting actively-used environments, enable deletion protection .",
            ),
        ),
        (
            "DeleteExperimentDefinition",
            deferred_missing_binding(
                &["ApplicationIdentifier", "ExperimentDefinitionIdentifier"],
                "Deletes an experiment definition. You can archive the definition to hide it from the active list while preserving it for future reference, or permanently delete it along with all associated run history.",
            ),
        ),
        (
            "DeleteExtension",
            deferred_missing_binding(
                &["ExtensionIdentifier"],
                "Deletes an AppConfig extension. You must delete all associations to an extension before you delete the extension.",
            ),
        ),
        (
            "DeleteExtensionAssociation",
            deferred_missing_binding(
                &["ExtensionAssociationId"],
                "Deletes an extension association. This action doesn't delete extensions defined in the association.",
            ),
        ),
        (
            "DeleteHostedConfigurationVersion",
            deferred_missing_binding(
                &["ApplicationId", "ConfigurationProfileId", "VersionNumber"],
                "Deletes a version of a configuration from the AppConfig hosted configuration store.",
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
            "GetConfiguration",
            deferred_missing_binding(
                &["Application", "Environment", "Configuration", "ClientId"],
                "(Deprecated) Retrieves the latest deployed configuration. Note the following important information. This API action is deprecated. Calls to receive configuration data should use the StartConfigurationSession and…",
            ),
        ),
        (
            "GetConfigurationProfile",
            deferred_missing_binding(
                &["ApplicationId", "ConfigurationProfileId"],
                "Retrieves information about a configuration profile.",
            ),
        ),
        (
            "GetDeployment",
            deferred_missing_binding(
                &["ApplicationId", "EnvironmentId", "DeploymentNumber"],
                "Retrieves information about a configuration deployment.",
            ),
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
        (
            "GetEnvironment",
            deferred_missing_binding(
                &["ApplicationId", "EnvironmentId"],
                "Retrieves information about an environment. An environment is a deployment group of AppConfig applications, such as applications in a Production environment or in an EU_Region environment. Each configuration deployment targets an…",
            ),
        ),
        (
            "GetExperimentDefinition",
            deferred_missing_binding(
                &["ApplicationIdentifier", "ExperimentDefinitionIdentifier"],
                "Retrieves information about an experiment definition.",
            ),
        ),
        (
            "GetExperimentRun",
            deferred_missing_binding(
                &[
                    "ApplicationIdentifier",
                    "ExperimentDefinitionIdentifier",
                    "Run",
                ],
                "Retrieves information about an experiment run, including its status, start time, and exposure settings.",
            ),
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
            "GetHostedConfigurationVersion",
            deferred_missing_binding(
                &["ApplicationId", "ConfigurationProfileId", "VersionNumber"],
                "Retrieves information about a specific configuration version.",
            ),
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
            "ListDeployments",
            deferred_missing_binding(
                &["ApplicationId", "EnvironmentId"],
                "Lists the deployments for an environment in descending deployment number order.",
            ),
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
            "ListExperimentRunEvents",
            deferred_missing_binding(
                &[
                    "ApplicationIdentifier",
                    "ExperimentDefinitionIdentifier",
                    "Run",
                ],
                "Lists the events for a specified experiment run. Events provide a timeline of actions and state changes that occurred during the run.",
            ),
        ),
        (
            "ListExperimentRuns",
            deferred_missing_binding(
                &["ApplicationIdentifier", "ExperimentDefinitionIdentifier"],
                "Lists the experiment runs for a specified experiment definition. You can filter by status.",
            ),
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
            OperationOverlay {
                queryable: vec![path("Arn")?, path("Name")?],
                ..read(
                    "Items",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListHostedConfigurationVersions",
            deferred(
                "Returns historical hosted-configuration version summaries without content bodies; version history is not current configuration-resource inventory.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "Retrieves the list of key-value tags assigned to the resource.",
            ),
        ),
        (
            "StartDeployment",
            deferred_missing_binding(
                &[
                    "ApplicationId",
                    "EnvironmentId",
                    "DeploymentStrategyId",
                    "ConfigurationProfileId",
                    "ConfigurationVersion",
                ],
                "Starts a deployment. AppConfig Agent supports deploying feature flag or free-form configuration data to specific segments or individual users during a gradual rollout. Entity-based gradual deployments ensure that once a user or…",
            ),
        ),
        (
            "StartExperimentRun",
            deferred_missing_binding(
                &["ApplicationIdentifier", "ExperimentDefinitionIdentifier"],
                "Starts an experiment run for the specified experiment definition. An experiment run delivers treatments to the target audience and collects metrics. You can start multiple experiment runs from the same experiment definition.…",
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
            "StopExperimentRun",
            deferred_missing_binding(
                &[
                    "ApplicationIdentifier",
                    "ExperimentDefinitionIdentifier",
                    "Run",
                ],
                "Stops a running experiment. Stopping an experiment run ends audience exposure and returns users to the currently deployed feature flag configuration.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Assigns metadata to an AppConfig resource. Tags help organize and categorize your AppConfig resources. Each tag consists of a key and an optional value, both of which you define. You can specify a maximum of 50 tags for a…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "Deletes a tag key and value from an AppConfig resource.",
            ),
        ),
        (
            "UpdateAccountSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is DeletionProtection, VendedMetrics; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates the value of the DeletionProtection parameter.",
            ),
        ),
        (
            "UpdateApplication",
            deferred_missing_binding(&["ApplicationId"], "Updates an application."),
        ),
        (
            "UpdateConfigurationProfile",
            deferred_missing_binding(
                &["ApplicationId", "ConfigurationProfileId"],
                "Updates a configuration profile.",
            ),
        ),
        (
            "UpdateDeploymentStrategy",
            deferred_missing_binding(&["DeploymentStrategyId"], "Updates a deployment strategy."),
        ),
        (
            "UpdateEnvironment",
            deferred_missing_binding(
                &["ApplicationId", "EnvironmentId"],
                "Updates an environment.",
            ),
        ),
        (
            "UpdateExperimentDefinition",
            deferred_missing_binding(
                &["ApplicationIdentifier", "ExperimentDefinitionIdentifier"],
                "Updates an experiment definition. You can update treatments, the control, audience rules, and other properties. You cannot update an experiment definition while an experiment run is active.",
            ),
        ),
        (
            "UpdateExperimentRun",
            deferred_missing_binding(
                &[
                    "ApplicationIdentifier",
                    "ExperimentDefinitionIdentifier",
                    "Run",
                ],
                "Updates a running experiment. Use this operation to increase audience exposure, modify treatment assignment overrides, or update the description of an active experiment run. Audience exposure can only be increased, not decreased.",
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
        (
            "ValidateConfiguration",
            deferred_missing_binding(
                &[
                    "ApplicationId",
                    "ConfigurationProfileId",
                    "ConfigurationVersion",
                ],
                "Uses the validators in a configuration profile to validate a configuration.",
            ),
        ),
    ])
}
