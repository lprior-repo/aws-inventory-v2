use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AddTagsToOnPremisesInstances",
            deferred_missing_binding(
                &["tags", "instanceNames"],
                "Adds tags to on-premises instances.",
            ),
        ),
        (
            "BatchGetApplicationRevisions",
            deferred_missing_binding(
                &["applicationName", "revisions"],
                "Gets information about one or more application revisions. The maximum number of application revisions that can be returned is 25.",
            ),
        ),
        (
            "BatchGetApplications",
            deferred_missing_binding(
                &["applicationNames"],
                "Gets information about one or more applications. The maximum number of applications that can be returned is 100.",
            ),
        ),
        (
            "BatchGetDeploymentGroups",
            deferred_missing_binding(
                &["applicationName", "deploymentGroupNames"],
                "Gets information about one or more deployment groups.",
            ),
        ),
        (
            "BatchGetDeploymentInstances",
            deferred_missing_binding(
                &["deploymentId", "instanceIds"],
                "This method works, but is deprecated. Use BatchGetDeploymentTargets instead. Returns an array of one or more instances associated with a deployment. This method works with EC2/On-premises and Lambda compute platforms. The newer…",
            ),
        ),
        (
            "BatchGetDeploymentTargets",
            deferred_missing_binding(
                &["deploymentId", "targetIds"],
                "Returns an array of one or more targets associated with a deployment. This method works with all compute types and should be used instead of the deprecated BatchGetDeploymentInstances . The maximum number of targets that can be…",
            ),
        ),
        (
            "BatchGetDeployments",
            deferred_missing_binding(
                &["deploymentIds"],
                "Gets information about one or more deployments. The maximum number of deployments that can be returned is 25.",
            ),
        ),
        (
            "BatchGetOnPremisesInstances",
            deferred_missing_binding(
                &["instanceNames"],
                "Gets information about one or more on-premises instances. The maximum number of on-premises instances that can be returned is 25.",
            ),
        ),
        (
            "ContinueDeployment",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: For a blue/green deployment, starts the process of rerouting traffic from instances in the original environment to instances in the replacement environment without waiting for a specified wait time to elapse. (Traffic rerouting,…",
            ),
        ),
        (
            "CreateApplication",
            deferred_missing_binding(&["applicationName"], "Creates an application."),
        ),
        (
            "CreateDeployment",
            deferred_missing_binding(
                &["applicationName"],
                "Deploys an application revision through the specified deployment group.",
            ),
        ),
        (
            "CreateDeploymentConfig",
            deferred_missing_binding(
                &["deploymentConfigName"],
                "Creates a deployment configuration.",
            ),
        ),
        (
            "CreateDeploymentGroup",
            deferred_missing_binding(
                &["applicationName", "deploymentGroupName", "serviceRoleArn"],
                "Creates a deployment group to which application revisions are deployed.",
            ),
        ),
        (
            "DeleteApplication",
            deferred_missing_binding(&["applicationName"], "Deletes an application."),
        ),
        (
            "DeleteDeploymentConfig",
            deferred_missing_binding(
                &["deploymentConfigName"],
                "Deletes a deployment configuration. A deployment configuration cannot be deleted if it is currently in use. Predefined configurations cannot be deleted.",
            ),
        ),
        (
            "DeleteDeploymentGroup",
            deferred_missing_binding(
                &["applicationName", "deploymentGroupName"],
                "Deletes a deployment group.",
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
            "DeregisterOnPremisesInstance",
            deferred_missing_binding(&["instanceName"], "Deregisters an on-premises instance."),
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
            "GetApplicationRevision",
            deferred_missing_binding(
                &["applicationName", "revision"],
                "Gets information about an application revision.",
            ),
        ),
        (
            "GetDeployment",
            deferred_missing_binding(
                &["deploymentId"],
                "Gets information about a deployment. The content property of the appSpecContent object in the returned revision is always null. Use GetApplicationRevision and the sha256 property of the returned appSpecContent object to get the…",
            ),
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
        (
            "GetDeploymentGroup",
            deferred_missing_binding(
                &["applicationName", "deploymentGroupName"],
                "Gets information about a deployment group.",
            ),
        ),
        (
            "GetDeploymentInstance",
            deferred_missing_binding(
                &["deploymentId", "instanceId"],
                "Gets information about an instance as part of a deployment.",
            ),
        ),
        (
            "GetDeploymentTarget",
            deferred_missing_binding(
                &["deploymentId", "targetId"],
                "Returns information about a deployment target.",
            ),
        ),
        (
            "GetOnPremisesInstance",
            deferred_missing_binding(
                &["instanceName"],
                "Gets information about an on-premises instance.",
            ),
        ),
        (
            "ListApplicationRevisions",
            deferred_missing_binding(
                &["applicationName"],
                "Lists information about revisions for an application.",
            ),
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
            "ListDeploymentInstances",
            deferred_missing_binding(
                &["deploymentId"],
                "The newer BatchGetDeploymentTargets should be used instead because it works with all compute types. ListDeploymentInstances throws an exception if it is used with a compute platform other than EC2/On-premises or Lambda. Lists the…",
            ),
        ),
        (
            "ListDeploymentTargets",
            deferred_missing_binding(
                &["deploymentId"],
                "Returns an array of target IDs that are associated a deployment.",
            ),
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
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "Returns a list of tags for the resource identified by a specified Amazon Resource Name (ARN). Tags are used to organize and categorize your CodeDeploy resources.",
            ),
        ),
        (
            "PutLifecycleEventHookExecutionStatus",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is lifecycleEventHookExecutionId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Sets the result of a Lambda validation function. The function validates lifecycle hooks during a deployment that uses the Lambda or Amazon ECS compute platform. For Lambda deployments, the available lifecycle hooks are…",
            ),
        ),
        (
            "RegisterApplicationRevision",
            deferred_missing_binding(
                &["applicationName", "revision"],
                "Registers with CodeDeploy a revision for the specified application.",
            ),
        ),
        (
            "RegisterOnPremisesInstance",
            deferred_missing_binding(
                &["instanceName"],
                "Registers an on-premises instance. Only one IAM ARN (an IAM session ARN or IAM user ARN) is supported in the request. You cannot use both.",
            ),
        ),
        (
            "RemoveTagsFromOnPremisesInstances",
            deferred_missing_binding(
                &["tags", "instanceNames"],
                "Removes one or more tags from one or more on-premises instances.",
            ),
        ),
        (
            "SkipWaitTimeForInstanceTermination",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: In a blue/green deployment, overrides any specified wait time and starts terminating instances immediately after the traffic routing is complete.",
            ),
        ),
        (
            "StopDeployment",
            deferred_missing_binding(&["deploymentId"], "Attempts to stop an ongoing deployment."),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Associates the list of tags in the input Tags parameter with the resource identified by the ResourceArn input parameter.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "Disassociates a resource from a list of tags. The resource is identified by the ResourceArn input parameter. The tags are identified by the list of keys in the TagKeys input parameter.",
            ),
        ),
        (
            "UpdateApplication",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Changes the name of an application.",
            ),
        ),
        (
            "UpdateDeploymentGroup",
            deferred_missing_binding(
                &["applicationName", "currentDeploymentGroupName"],
                "Changes information about a deployment group.",
            ),
        ),
    ])
}
