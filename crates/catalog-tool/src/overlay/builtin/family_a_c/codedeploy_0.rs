service_policy! { "codedeploy";
    calls plans [
        ("GetApplication", key_query_cursor("application", &["applicationName"], Paginator::None, &["applicationName"], &key_query_options(None, &Some(("applicationName", "ListApplications", "$"))))?),
        ("GetDeploymentConfig", key_query_cursor("deploymentConfigInfo", &["deploymentConfigName"], Paginator::None, &["deploymentConfigName"], &key_query_options(None, &Some(("deploymentConfigName", "ListDeploymentConfigs", "$"))))?),
        ("ListApplications", list_string_items("applications")?),
        ("ListDeploymentConfigs", list_string_items("deploymentConfigsList")?),
        ("ListDeploymentGroups", project!(
                read("deploymentGroups", correlated(&["applicationName"], &["$"])?, Scope::Region, same_token("nextToken")?)?, ["$"],
                expand: from_binding("applicationName", "ListApplications", "$")?)),
        ("ListDeployments", list_string_items("deployments")?),
        ("ListOnPremisesInstances", list_string_items("instanceNames")?),
    ]
    review {
        "BatchGetDeploymentTargets" => Requires(&["deploymentId", "targetIds"], "Returns an array of one or more targets associated with a deployment. This method works with all compute types and should be used instead of the deprecated BatchGetDeploymentInstances . The maximum number of targets that can be…"),
        "ContinueDeployment" => Output("not an inventory record", "For a blue/green deployment, starts the process of rerouting traffic from instances in the original environment to instances in the replacement environment without waiting for a specified wait time to elapse. (Traffic rerouting,…"),
        "DeleteGitHubAccountToken" => Output("not an inventory record", "Deletes a GitHub account connection."),
        "DeleteResourcesByExternalId" => Output("not an inventory record", "Deletes resources linked to an external ID. This action only applies if you have configured blue/green deployments through CloudFormation. It is not necessary to call this action directly. CloudFormation calls it on your behalf…"),
        "ListGitHubAccountTokenNames" => Output("not an inventory record", "Lists the names of stored connections to GitHub accounts."),
        "PutLifecycleEventHookExecutionStatus" => Output("lifecycleEventHookExecutionId", "Sets the result of a Lambda validation function. The function validates lifecycle hooks during a deployment that uses the Lambda or Amazon ECS compute platform. For Lambda deployments, the available lifecycle hooks are…"),
        "SkipWaitTimeForInstanceTermination" => Output("not an inventory record", "In a blue/green deployment, overrides any specified wait time and starts terminating instances immediately after the traffic routing is complete."),
        "UpdateApplication" => Output("not an inventory record", "Changes the name of an application."),
    }
    model [
        AddTagsToOnPremisesInstances, BatchGetApplicationRevisions, BatchGetApplications,
        BatchGetDeploymentGroups, BatchGetDeploymentInstances, BatchGetDeployments,
        BatchGetOnPremisesInstances, CreateApplication, CreateDeployment, CreateDeploymentConfig,
        CreateDeploymentGroup, DeleteApplication, DeleteDeploymentConfig, DeleteDeploymentGroup,
        DeregisterOnPremisesInstance, GetApplicationRevision, GetDeployment, GetDeploymentGroup,
        GetDeploymentInstance, GetDeploymentTarget, GetOnPremisesInstance, ListApplicationRevisions,
        ListDeploymentInstances, ListDeploymentTargets, ListTagsForResource,
        RegisterApplicationRevision, RegisterOnPremisesInstance, RemoveTagsFromOnPremisesInstances,
        StopDeployment, TagResource, UntagResource, UpdateDeploymentGroup,
    ]
}

fn list_string_items(items: &str) -> Result<OperationOverlay, NameError> {
    Ok(project!(
        read(
            items,
            Identity::Key(vec![path("$")?]),
            Scope::Region,
            same_token("nextToken")?
        )?,
        ["$"]
    ))
}
