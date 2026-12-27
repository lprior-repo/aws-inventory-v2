super::lowering::reviewed_service! {
    "ecs", "2026-11-15", "Automated Sol model review; no human approval";
    plans [part_0, part_1];
    deny {
        Content => [
            DescribeDaemonTaskDefinition, DescribeExpressGatewayService, DescribeTaskDefinition,
            DescribeTasks,
        ],
        Mutating => [
            AssociateGatewayWithCluster, ContinueServiceDeployment, CreateCapacityProvider,
            CreateCluster, CreateDaemon, CreateExpressGatewayService, CreateGateway, CreateService,
            CreateTaskSet, DeleteAccountSetting, DeleteAttributes, DeleteCapacityProvider,
            DeleteCluster, DeleteDaemon, DeleteDaemonTaskDefinition, DeleteExpressGatewayService,
            DeleteGateway, DeleteService, DeleteTaskDefinitions, DeleteTaskSet,
            DeregisterContainerInstance, DeregisterTaskDefinition, DisassociateGatewayFromCluster,
            ExecuteCommand, PutAccountSetting, PutAccountSettingDefault, PutAttributes,
            PutClusterCapacityProviders, RegisterContainerInstance, RegisterDaemonTaskDefinition,
            RegisterTaskDefinition, RunTask, StartTask, StopServiceDeployment, StopTask,
            SubmitAttachmentStateChanges, SubmitContainerStateChange, SubmitTaskStateChange,
            TagResource, UntagResource, UpdateCapacityProvider, UpdateCluster,
            UpdateClusterSettings, UpdateContainerAgent, UpdateContainerInstancesState,
            UpdateDaemon, UpdateExpressGatewayService, UpdateGateway, UpdateService,
            UpdateServicePrimaryTaskSet, UpdateTaskProtection, UpdateTaskSet,
        ],
        ReferenceData => [
            DiscoverPollEndpoint,
        ],
    }
    defer {
        "DescribeCapacityProviders" => "Paginated capacityProviders have capacityProviderArn/name identities and TAGS inclusion, but the unfiltered API mixes customer providers with built-in FARGATE/FARGATE_SPOT providers. No reviewed owned-provider filter exists; cluster binding alone does not prove that built-in providers are excluded. Do not invent ARNs or collect reference data as owned resources.",
        "DescribeClusters" => "clusters[].clusterArn is stable and include supports TAGS/SETTINGS/CONFIGURATIONS/ATTACHMENTS. ListClusters scalar discovery is callable, but required execution needs clusters as lists of at most 100, not scalar ARNs. Runtime child bindings copy selected values verbatim and do not serialize batch metadata; need target-aware singleton-list boxing or bounded batching before enabling. Omitting clusters silently describes only default.",
        "DescribeContainerInstances" => "containerInstances[].containerInstanceArn is stable, with ec2InstanceId references and TAGS inclusion. ListContainerInstances is callable, but detail requests need both containerInstances lists of at most 100 and that exact parent's cluster. Generic child bindings cannot correlate the scalar instance row with an ancestor cluster.",
        "DescribeDaemonDeployments" => "daemonDeployments[].daemonDeploymentArn is stable and ListDaemonDeployments is callable, but required daemonDeploymentArns needs a list, not the scalar parent ARN. Generic child execution copies the selected scalar verbatim and does not serialize batch metadata; needs target-aware singleton-list binding or enforced batches of at most 20.",
        "DescribeDaemonRevisions" => "daemonRevisions[].daemonRevisionArn is stable, but required daemonRevisionArns needs all current and historical revision references, including daemon.currentRevisions[].arn and deployment source/target revision ARNs, split into lists of at most 20. Generic nested-list extraction and bounded list splitting are not encoded by current runtime child bindings.",
        "DescribeGatewayResources" => "Required gateway can bind ListGateways.gatewayArn and nextToken/maxResults paginate, but resource groups live under gatewayResources.resources.hostSharedAlb, crossing a modeled union that member-path validation cannot traverse. Gateway-root identity would overwrite different infrastructure pages; need union-aware list selection keyed by loadBalancerArn, not a fabricated gateway resource row.",
        "DescribeServiceDeployments" => "serviceDeployments[].serviceDeploymentArn is stable, but required serviceDeploymentArns needs batches of at most 20 from ListServiceDeployments. That parent lacks complete callable service/cluster discovery; retain cluster and service references when enabling the chain.",
        "DescribeServiceRevisions" => "serviceRevisions[].serviceRevisionArn is stable, but required serviceRevisionArns needs batches of at most 20 from deployment revision references. No callable ListServiceDeployments/DescribeServiceDeployments source exists; service, cluster, task definition and network relationships require shared reviewed mappings.",
        "DescribeServices" => "services[].serviceArn is stable and include supports TAGS. ListServices is callable, but required services needs a list of at most 10 and the exact originating cluster; generic child bindings cannot correlate a scalar service row with an ancestor cluster. Existing subnet/security-group/task-definition/load-balancer relationships must survive generic mapping.",
        "DescribeTaskSets" => "taskSets[].taskSetArn is stable and include supports TAGS, but required cluster and service must bind the same discovered service. No callable DescribeServices parent exists; independent parent collections cannot substitute a correlated cluster/service pair.",
        "GetTaskProtection" => "protectedTasks[].taskArn is stable and cluster can bind ListClusters, but the pinned model does not specify whether omitting optional tasks enumerates every relevant task. Explicit tasks needs a complete RUNNING/STOPPED discovery source, same-cluster context and lists of at most 100. Use a distinct protection metadata kind rather than overwriting task configuration.",
        "ListServiceDeployments" => "Paginated serviceDeployments[].serviceDeploymentArn is stable, but required service and optional cluster must come from the same discovered service; omitted cluster defaults to default. No callable cluster-preserving ListServices/DescribeServices discovery chain exists.",
        "ListServicesByNamespace" => "Required namespace needs reviewed Cloud Map namespace discovery across services, but bindings name only same-service operations. Scalar serviceArns is now representable; namespace results can span clusters, and detail requests still need the matching cluster rather than a default or independent cluster collection.",
        "ListTagsForResource" => "Required resourceArn needs a reviewed heterogeneous resource source and output tags contains only key/value, without the resource ARN. Need parent-context identity/tag enrichment rather than treating tag keys as independent region-wide resources or overwriting the parent resource.",
        "ListTasks" => "Scalar taskArns is now representable, but complete discovery needs RUNNING/STOPPED desiredStatus fanout and retained cluster context. Current fixed inputs cannot express a status-product plan; PENDING is modeled but never a desired status. DescribeTasks remains content-denied because overrides returns plaintext environment/command content.",
    }
}
