use super::support::*;

plans! { part_0 {
    ("DescribeStacks", OperationOverlay {
            exclude_response_members: vec![
                path("Stacks.Parameters.ParameterValue")?,
                path("Stacks.Outputs.OutputValue")?,
            ],
            ..read(
                "Stacks",
                Identity::Key(vec![path("StackId")?]),
                Scope::Region,
                token("NextToken", "NextToken")?,
            )?
        }),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    BatchDescribeTypeConfigurations, CancelUpdateStack, ContinueUpdateRollback, CreateChangeSet,
    CreateGeneratedTemplate, CreateStack, CreateStackInstances, CreateStackRefactor, CreateStackSet,
    DeleteChangeSet, DeleteGeneratedTemplate, DeleteStack, DeleteStackInstances,
    DescribeChangeSetHooks, DescribeGeneratedTemplate, DescribeResourceScan, DescribeStackInstance,
    DescribeStackRefactor, DescribeStackResource, DescribeStackResourceDrifts, DescribeStackSet,
    DescribeStackSetOperation, DetectStackSetDrift, ExecuteChangeSet, ExecuteStackRefactor,
    GetGeneratedTemplate, GetStackPolicy, ImportStacksToStackSet, ListChangeSets, ListImports,
    ListResourceScanRelatedResources, ListResourceScanResources, ListStackInstanceResourceDrifts,
    ListStackInstances, ListStackRefactorActions, ListStackSetAutoDeploymentTargets,
    ListStackSetOperationResults, ListStackSetOperations, RegisterType, RemoveAlias, SetAlias,
    SetStackPolicy, SetTypeConfiguration, SignalResource, StopStackSetOperation,
    UpdateGeneratedTemplate, UpdateStack, UpdateStackInstances, UpdateStackSet,
    UpdateTerminationProtection,
}

reviewed_deferrals! {
    "ActivateOrganizationsAccess" => Output("not an inventory record", "Activate trusted access with Organizations. With trusted access between StackSets and Organizations activated, the management account has permissions to create and manage StackSets for your organization."),
    "ActivateType" => Output("Arn", "Activates a public third-party extension, such as a resource or module, to make it available for use in stack templates in your current account and Region. It can also create CloudFormation Hooks, which allow you to evaluate…"),
    "DeactivateOrganizationsAccess" => Output("not an inventory record", "Deactivates trusted access with Organizations. If trusted access is deactivated, the management account does not have permissions to create and manage service-managed StackSets for your organization."),
    "DeactivateType" => Output("not an inventory record", "Deactivates a public third-party extension, such as a resource or module, or a CloudFormation Hook when you no longer use it. Deactivating an extension deletes the configuration details that are associated with it. To temporarily…"),
    "DeleteStackSet" => Requires(&["StackSetName"], "Deletes a StackSet. Before you can delete a StackSet, all its member stack instances must be deleted. For more information about how to complete this, see DeleteStackInstances ."),
    "DeregisterType" => Output("not an inventory record", "Marks an extension or extension version as DEPRECATED in the CloudFormation registry, removing it from active use. Deprecated extensions or extension versions cannot be used in CloudFormation operations. To deregister an entire…"),
    "DescribeAccountLimits" => Output("AccountLimits", "Retrieves your account's CloudFormation limits, such as the maximum number of stacks that you can create in your account. For more information about account limits, see Understand CloudFormation quotas in the CloudFormation User…"),
    "DescribeChangeSet" => Requires(&["ChangeSetName"], "Returns the inputs for the change set and a list of changes that CloudFormation will make if you execute the change set. For more information, see Update CloudFormation stacks using change sets in the CloudFormation User Guide ."),
    "DescribeEvents" => Output("OperationEvents", "Returns CloudFormation events based on flexible query criteria. Groups events by operation ID, enabling you to focus on individual stack operations during deployment. An operation is any action performed on a stack, including…"),
    "DescribeOrganizationsAccess" => Output("Status", "Retrieves information about the account's OrganizationAccess status. This API can be called either by the management account or the delegated administrator by using the CallAs parameter. This API can also be called without the…"),
    "DescribePublisher" => Output("PublisherId, PublisherStatus, IdentityProvider, PublisherProfile", "Returns information about a CloudFormation extension publisher. If you don't supply a PublisherId , and you have registered as an extension publisher, DescribePublisher returns information about your own publisher account. For…"),
    "DescribeStackDriftDetectionStatus" => Requires(&["StackDriftDetectionId"], "Returns information about a stack drift detection operation. A stack drift detection operation detects whether a stack's actual configuration differs, or has drifted , from its expected configuration, as defined in the stack…"),
    "DescribeStackEvents" => Requires(&["StackName"], "Returns all stack related events for a specified stack in reverse chronological order. For more information about a stack's event history, see Understand CloudFormation stack creation events in the CloudFormation User Guide . You…"),
    "DescribeStackResources" => Output("StackResources", "Returns Amazon Web Services resource descriptions for running and deleted stacks. If StackName is specified, all the associated resources that are part of the stack are returned. If PhysicalResourceId is specified, the associated…"),
    "DescribeType" => Output("Arn, Type, TypeName, DefaultVersionId, IsDefaultVersion, TypeTestsStatus, TypeTestsStatusDescription, Description, Schema, ProvisioningType, DeprecatedStatus, LoggingConfig, RequiredActivatedTypes, ExecutionRoleArn, Visibility, SourceUrl, DocumentationUrl, LastUpdated, TimeCreated, ConfigurationSchema, PublisherId, OriginalTypeName, OriginalTypeArn, PublicVersionNumber, LatestPublicVersion, IsActivated, AutoUpdate", "Returns detailed information about an extension from the CloudFormation registry in your current account and Region. If you specify a VersionId , DescribeType returns information about that specific extension version. Otherwise,…"),
    "DescribeTypeRegistration" => Requires(&["RegistrationToken"], "Returns information about an extension's registration, including its current status and type and version identifiers. When you initiate a registration request using RegisterType , you can then use DescribeTypeRegistration to…"),
    "DetectStackDrift" => Requires(&["StackName"], "Detects whether a stack's actual configuration differs, or has drifted , from its expected configuration, as defined in the stack template and any values specified as template parameters. For each resource in the stack that…"),
    "DetectStackResourceDrift" => Requires(&["StackName", "LogicalResourceId"], "Returns information about whether a resource's actual configuration differs, or has drifted , from its expected configuration, as defined in the stack template and any values specified as template parameters. This information…"),
}
