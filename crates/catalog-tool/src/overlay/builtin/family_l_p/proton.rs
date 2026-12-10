use super::super::{name, path};
use super::policy::{Group, Id, Resource, compile};
use crate::overlay::{Binding, ContextSource, Emission, ExecutionBranch, FixedValue, Scope};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AcceptEnvironmentAccountConnection",
            "CancelComponentDeployment",
            "CancelEnvironmentDeployment",
            "CancelServiceInstanceDeployment",
            "CancelServicePipelineDeployment",
            "CreateComponent",
            "CreateEnvironment",
            "CreateEnvironmentAccountConnection",
            "CreateEnvironmentTemplate",
            "CreateEnvironmentTemplateVersion",
            "CreateRepository",
            "CreateService",
            "CreateServiceInstance",
            "CreateServiceSyncConfig",
            "CreateServiceTemplate",
            "CreateServiceTemplateVersion",
            "CreateTemplateSyncConfig",
            "DeleteComponent",
            "DeleteDeployment",
            "DeleteEnvironment",
            "DeleteEnvironmentAccountConnection",
            "DeleteEnvironmentTemplate",
            "DeleteEnvironmentTemplateVersion",
            "DeleteRepository",
            "DeleteService",
            "DeleteServiceSyncConfig",
            "DeleteServiceTemplate",
            "DeleteServiceTemplateVersion",
            "DeleteTemplateSyncConfig",
            "NotifyResourceDeploymentStatusChange",
            "RejectEnvironmentAccountConnection",
            "TagResource",
            "UntagResource",
            "UpdateAccountSettings",
            "UpdateComponent",
            "UpdateEnvironment",
            "UpdateEnvironmentAccountConnection",
            "UpdateEnvironmentTemplate",
            "UpdateEnvironmentTemplateVersion",
            "UpdateService",
            "UpdateServiceInstance",
            "UpdateServicePipeline",
            "UpdateServiceSyncBlocker",
            "UpdateServiceSyncConfig",
            "UpdateServiceTemplate",
            "UpdateServiceTemplateVersion",
            "UpdateTemplateSyncConfig",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "GetAccountSettings",
            "GetResourcesSummary",
            "ListDeployments",
        ],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &[
            "GetComponent",
            "GetEnvironment",
            "GetEnvironmentTemplate",
            "GetService",
            "GetServiceTemplate",
        ],
        "Expansion requires request context (name); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetDeployment", "GetEnvironmentAccountConnection"],
        "Expansion requires request context (id); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetEnvironmentTemplateVersion", "GetServiceTemplateVersion"],
        "Expansion requires request context (templateName, majorVersion, minorVersion); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetRepository"],
        "Expansion requires request context (provider, name); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetRepositorySyncStatus"],
        "Expansion requires request context (repositoryName, repositoryProvider, branch, syncType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetServiceInstance"],
        "Expansion requires request context (name, serviceName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetServiceInstanceSyncStatus",
            "ListServiceInstanceProvisionedResources",
        ],
        "Expansion requires request context (serviceName, serviceInstanceName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetServiceSyncBlockerSummary",
            "GetServiceSyncConfig",
            "ListServicePipelineOutputs",
            "ListServicePipelineProvisionedResources",
        ],
        "Expansion requires request context (serviceName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetTemplateSyncConfig"],
        "Expansion requires request context (templateName, templateType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetTemplateSyncStatus"],
        "Expansion requires request context (templateName, templateType, templateVersion); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListComponentOutputs", "ListComponentProvisionedResources"],
        "Expansion requires request context (componentName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "ListEnvironmentOutputs",
            "ListEnvironmentProvisionedResources",
        ],
        "Expansion requires request context (environmentName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListRepositorySyncDefinitions"],
        "Expansion requires request context (repositoryName, repositoryProvider, syncType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListServiceInstanceOutputs"],
        "Expansion requires request context (serviceInstanceName, serviceName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    proton_list(
        "ListComponents",
        "components",
        &[
            "arn",
            "name",
            "environmentName",
            "serviceName",
            "serviceInstanceName",
            "deploymentStatus",
            "lastAttemptedDeploymentId",
            "lastSucceededDeploymentId",
        ],
    ),
    proton_list(
        "ListEnvironmentTemplates",
        "templates",
        &["arn", "name", "displayName"],
    ),
    proton_list(
        "ListEnvironments",
        "environments",
        &[
            "arn",
            "name",
            "templateName",
            "deploymentStatus",
            "protonServiceRoleArn",
            "environmentAccountConnectionId",
            "environmentAccountId",
            "componentRoleArn",
            "lastAttemptedDeploymentId",
            "lastSucceededDeploymentId",
        ],
    ),
    proton_list(
        "ListRepositories",
        "repositories",
        &["arn", "name", "connectionArn"],
    ),
    proton_list(
        "ListServiceInstances",
        "serviceInstances",
        &[
            "arn",
            "name",
            "serviceName",
            "environmentName",
            "templateName",
            "deploymentStatus",
            "lastAttemptedDeploymentId",
            "lastSucceededDeploymentId",
        ],
    ),
    proton_list(
        "ListServiceTemplates",
        "templates",
        &["arn", "name", "displayName"],
    ),
    proton_list(
        "ListServices",
        "services",
        &["arn", "name", "templateName", "status"],
    ),
    proton_list(
        "ListEnvironmentAccountConnections",
        "environmentAccountConnections",
        &[
            "arn",
            "id",
            "managementAccountId",
            "environmentAccountId",
            "environmentName",
            "status",
        ],
    ),
    template_versions(
        "ListEnvironmentTemplateVersions",
        &[("templateName", "ListEnvironmentTemplates", "name")],
    ),
    template_versions(
        "ListServiceTemplateVersions",
        &[("templateName", "ListServiceTemplates", "name")],
    ),
];

const fn proton_list(
    operation: &'static str,
    items: &'static str,
    query: &'static [&'static str],
) -> Resource {
    Resource::regional_inventory(
        operation,
        items,
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        query,
        None,
    )
}

const TEMPLATE_VERSION_FIELDS: &[&str] = &[
    "arn",
    "templateName",
    "majorVersion",
    "minorVersion",
    "status",
];

const fn template_versions(
    operation: &'static str,
    bindings: &'static [(&'static str, &'static str, &'static str)],
) -> Resource {
    Resource {
        bindings,
        ..proton_list(operation, "templateVersions", TEMPLATE_VERSION_FIELDS)
    }
}

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = compile("proton", GROUPS, RESOURCES)?;
    setup_account_connections(&mut service)?;
    setup_template_version(
        &mut service,
        "ListEnvironmentTemplateVersions",
        "ListEnvironmentTemplates",
    )?;
    setup_template_version(
        &mut service,
        "ListServiceTemplateVersions",
        "ListServiceTemplates",
    )?;
    Ok(service)
}

fn setup_account_connections(service: &mut ServiceOverlay) -> Result<(), NameError> {
    if let Some(plan) = service
        .operations
        .get_mut(&name("ListEnvironmentAccountConnections")?)
    {
        plan.branches = ["MANAGEMENT_ACCOUNT", "ENVIRONMENT_ACCOUNT"]
            .into_iter()
            .map(|role| {
                Ok(ExecutionBranch {
                    discriminator: role.to_owned(),
                    fixed: [(path("requestedBy")?, FixedValue::String(role.to_owned()))]
                        .into_iter()
                        .collect(),
                    bind: Default::default(),
                    emission: None,
                    row_policy: None,
                    scope: Scope::Region,
                    request_region: None,
                })
            })
            .collect::<Result<_, NameError>>()?;
    }
    Ok(())
}

fn setup_template_version(
    service: &mut ServiceOverlay,
    operation: &str,
    templates: &str,
) -> Result<(), NameError> {
    if let Some(plan) = service.operations.get_mut(&name(operation)?) {
        plan.bind.clear();
        plan.branches = vec![
            ExecutionBranch {
                discriminator: "majors".to_owned(),
                fixed: Default::default(),
                bind: [(
                    path("templateName")?,
                    Binding::From {
                        operation: name(templates)?,
                        path: path("name")?,
                    },
                )]
                .into_iter()
                .collect(),
                emission: Some(Emission::DiscoveryOnly),
                row_policy: None,
                scope: Scope::Region,
                request_region: None,
            },
            ExecutionBranch {
                discriminator: "minors".to_owned(),
                fixed: Default::default(),
                bind: [
                    (
                        path("templateName")?,
                        Binding::ContextFromBranch {
                            operation: name(operation)?,
                            branch: "majors".to_owned(),
                            source: ContextSource::Request,
                            path: path("templateName")?,
                        },
                    ),
                    (
                        path("majorVersion")?,
                        Binding::FromBranch {
                            operation: name(operation)?,
                            branch: "majors".to_owned(),
                            path: path("majorVersion")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                emission: None,
                row_policy: None,
                scope: Scope::Region,
                request_region: None,
            },
        ];
    }
    Ok(())
}
