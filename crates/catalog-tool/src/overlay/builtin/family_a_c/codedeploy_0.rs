use super::support::*;
use crate::overlay::IdentityField;

plans! { part_0 {
    ("GetApplication", project!(
            read("application", keys(&["applicationName"])?, Scope::Region, Paginator::None)?, ["applicationName"],
            expand: from_binding("applicationName", "ListApplications", "$")?)),
    ("GetDeploymentConfig", project!(
            read("deploymentConfigInfo", keys(&["deploymentConfigName"])?, Scope::Region, Paginator::None)?, ["deploymentConfigName"],
            expand: from_binding("deploymentConfigName", "ListDeploymentConfigs", "$")?)),
}}

plans! { part_1 {
    ("ListApplications", list_string_items("applications")?),
    ("ListDeploymentConfigs", list_string_items("deploymentConfigsList")?),
    ("ListDeploymentGroups", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("applicationName", "ListApplications", "$")?,
            queryable: vec![path("$")?],
            ..read(
                "deploymentGroups",
                Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("applicationName")?),
                    IdentityField::Selected(path("$")?),
                ]),
                Scope::Region,
                token("nextToken", "nextToken")?,
            )?
        }),
    ("ListDeployments", list_string_items("deployments")?),
    ("ListOnPremisesInstances", list_string_items("instanceNames")?),
}}

fn list_string_items(items: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path("$")?],
        ..read(
            items,
            Identity::Key(vec![path("$")?]),
            Scope::Region,
            token("nextToken", "nextToken")?,
        )?
    })
}

model_deferrals! { pub(super),
    AddTagsToOnPremisesInstances, BatchGetApplicationRevisions, BatchGetApplications,
    BatchGetDeploymentGroups, BatchGetDeploymentInstances, BatchGetDeployments,
    BatchGetOnPremisesInstances, CreateApplication, CreateDeployment, CreateDeploymentConfig,
    CreateDeploymentGroup, DeleteApplication, DeleteDeploymentConfig, DeleteDeploymentGroup,
    DeregisterOnPremisesInstance, GetApplicationRevision, GetDeployment, GetDeploymentGroup,
    GetDeploymentInstance, GetDeploymentTarget, GetOnPremisesInstance, ListApplicationRevisions,
    ListDeploymentInstances, ListDeploymentTargets, ListTagsForResource,
    RegisterApplicationRevision, RegisterOnPremisesInstance, RemoveTagsFromOnPremisesInstances,
    StopDeployment, TagResource, UntagResource, UpdateDeploymentGroup,
}

reviewed_deferrals! {
    "BatchGetDeploymentTargets" => Requires(&["deploymentId", "targetIds"], "Returns an array of one or more targets associated with a deployment. This method works with all compute types and should be used instead of the deprecated BatchGetDeploymentInstances . The maximum number of targets that can be…"),
    "ContinueDeployment" => Output("not an inventory record", "For a blue/green deployment, starts the process of rerouting traffic from instances in the original environment to instances in the replacement environment without waiting for a specified wait time to elapse. (Traffic rerouting,…"),
    "DeleteGitHubAccountToken" => Output("not an inventory record", "Deletes a GitHub account connection."),
    "DeleteResourcesByExternalId" => Output("not an inventory record", "Deletes resources linked to an external ID. This action only applies if you have configured blue/green deployments through CloudFormation. It is not necessary to call this action directly. CloudFormation calls it on your behalf…"),
    "ListGitHubAccountTokenNames" => Output("not an inventory record", "Lists the names of stored connections to GitHub accounts."),
    "PutLifecycleEventHookExecutionStatus" => Output("lifecycleEventHookExecutionId", "Sets the result of a Lambda validation function. The function validates lifecycle hooks during a deployment that uses the Lambda or Amazon ECS compute platform. For Lambda deployments, the available lifecycle hooks are…"),
    "SkipWaitTimeForInstanceTermination" => Output("not an inventory record", "In a blue/green deployment, overrides any specified wait time and starts terminating instances immediately after the traffic routing is complete."),
    "UpdateApplication" => Output("not an inventory record", "Changes the name of an application."),
}
