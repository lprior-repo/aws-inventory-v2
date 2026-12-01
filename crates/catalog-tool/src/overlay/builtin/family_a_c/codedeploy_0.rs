use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchGetDeploymentTargets",
            deferred_missing_binding(
                &["deploymentId", "targetIds"],
                "Returns an array of one or more targets associated with a deployment. This method works with all compute types and should be used instead of the deprecated BatchGetDeploymentInstances . The maximum number of targets that can be…",
            ),
        ),
        (
            "ContinueDeployment",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: For a blue/green deployment, starts the process of rerouting traffic from instances in the original environment to instances in the replacement environment without waiting for a specified wait time to elapse. (Traffic rerouting,…",
            ),
        ),
        (
            "DeleteGitHubAccountToken",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Deletes a GitHub account connection.",
            ),
        ),
        (
            "DeleteResourcesByExternalId",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Deletes resources linked to an external ID. This action only applies if you have configured blue/green deployments through CloudFormation. It is not necessary to call this action directly. CloudFormation calls it on your behalf…",
            ),
        ),
        (
            "GetApplication",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("applicationName")?,
                    Binding::From {
                        operation: name("ListApplications")?,
                        path: path("$")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("applicationName")?],
                ..read(
                    "application",
                    Identity::Key(vec![path("applicationName")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetDeploymentConfig",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("deploymentConfigName")?,
                    Binding::From {
                        operation: name("ListDeploymentConfigs")?,
                        path: path("$")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("deploymentConfigName")?],
                ..read(
                    "deploymentConfigInfo",
                    Identity::Key(vec![path("deploymentConfigName")?]),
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
            "ListApplications",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "applications",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListDeploymentConfigs",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "deploymentConfigsList",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListDeploymentGroups",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("applicationName")?,
                    Binding::From {
                        operation: name("ListApplications")?,
                        path: path("$")?,
                    },
                )]
                .into_iter()
                .collect(),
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
            },
        ),
        (
            "ListDeployments",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "deployments",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListGitHubAccountTokenNames",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the names of stored connections to GitHub accounts.",
            ),
        ),
        (
            "ListOnPremisesInstances",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "instanceNames",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "PutLifecycleEventHookExecutionStatus",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is lifecycleEventHookExecutionId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Sets the result of a Lambda validation function. The function validates lifecycle hooks during a deployment that uses the Lambda or Amazon ECS compute platform. For Lambda deployments, the available lifecycle hooks are…",
            ),
        ),
        (
            "SkipWaitTimeForInstanceTermination",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: In a blue/green deployment, overrides any specified wait time and starts terminating instances immediately after the traffic routing is complete.",
            ),
        ),
        (
            "UpdateApplication",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Changes the name of an application.",
            ),
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddTagsToOnPremisesInstances",
    "BatchGetApplicationRevisions",
    "BatchGetApplications",
    "BatchGetDeploymentGroups",
    "BatchGetDeploymentInstances",
    "BatchGetDeployments",
    "BatchGetOnPremisesInstances",
    "CreateApplication",
    "CreateDeployment",
    "CreateDeploymentConfig",
    "CreateDeploymentGroup",
    "DeleteApplication",
    "DeleteDeploymentConfig",
    "DeleteDeploymentGroup",
    "DeregisterOnPremisesInstance",
    "GetApplicationRevision",
    "GetDeployment",
    "GetDeploymentGroup",
    "GetDeploymentInstance",
    "GetDeploymentTarget",
    "GetOnPremisesInstance",
    "ListApplicationRevisions",
    "ListDeploymentInstances",
    "ListDeploymentTargets",
    "ListTagsForResource",
    "RegisterApplicationRevision",
    "RegisterOnPremisesInstance",
    "RemoveTagsFromOnPremisesInstances",
    "StopDeployment",
    "TagResource",
    "UntagResource",
    "UpdateDeploymentGroup",
];
