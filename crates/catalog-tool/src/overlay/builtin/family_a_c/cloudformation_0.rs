use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ActivateOrganizationsAccess",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Activate trusted access with Organizations. With trusted access between StackSets and Organizations activated, the management account has permissions to create and manage StackSets for your organization.",
            ),
        ),
        (
            "ActivateType",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Arn; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Activates a public third-party extension, such as a resource or module, to make it available for use in stack templates in your current account and Region. It can also create CloudFormation Hooks, which allow you to evaluate…",
            ),
        ),
        (
            "DeactivateOrganizationsAccess",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Deactivates trusted access with Organizations. If trusted access is deactivated, the management account does not have permissions to create and manage service-managed StackSets for your organization.",
            ),
        ),
        (
            "DeactivateType",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Deactivates a public third-party extension, such as a resource or module, or a CloudFormation Hook when you no longer use it. Deactivating an extension deletes the configuration details that are associated with it. To temporarily…",
            ),
        ),
        (
            "DeleteStackSet",
            deferred_missing_binding(
                &["StackSetName"],
                "Deletes a StackSet. Before you can delete a StackSet, all its member stack instances must be deleted. For more information about how to complete this, see DeleteStackInstances .",
            ),
        ),
        (
            "DeregisterType",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Marks an extension or extension version as DEPRECATED in the CloudFormation registry, removing it from active use. Deprecated extensions or extension versions cannot be used in CloudFormation operations. To deregister an entire…",
            ),
        ),
        (
            "DescribeAccountLimits",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AccountLimits; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves your account's CloudFormation limits, such as the maximum number of stacks that you can create in your account. For more information about account limits, see Understand CloudFormation quotas in the CloudFormation User…",
            ),
        ),
        (
            "DescribeChangeSet",
            deferred_missing_binding(
                &["ChangeSetName"],
                "Returns the inputs for the change set and a list of changes that CloudFormation will make if you execute the change set. For more information, see Update CloudFormation stacks using change sets in the CloudFormation User Guide .",
            ),
        ),
        (
            "DescribeEvents",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is OperationEvents; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns CloudFormation events based on flexible query criteria. Groups events by operation ID, enabling you to focus on individual stack operations during deployment. An operation is any action performed on a stack, including…",
            ),
        ),
        (
            "DescribeOrganizationsAccess",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Status; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves information about the account's OrganizationAccess status. This API can be called either by the management account or the delegated administrator by using the CallAs parameter. This API can also be called without the…",
            ),
        ),
        (
            "DescribePublisher",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is PublisherId, PublisherStatus, IdentityProvider, PublisherProfile; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns information about a CloudFormation extension publisher. If you don't supply a PublisherId , and you have registered as an extension publisher, DescribePublisher returns information about your own publisher account. For…",
            ),
        ),
        (
            "DescribeStackDriftDetectionStatus",
            deferred_missing_binding(
                &["StackDriftDetectionId"],
                "Returns information about a stack drift detection operation. A stack drift detection operation detects whether a stack's actual configuration differs, or has drifted , from its expected configuration, as defined in the stack…",
            ),
        ),
        (
            "DescribeStackEvents",
            deferred_missing_binding(
                &["StackName"],
                "Returns all stack related events for a specified stack in reverse chronological order. For more information about a stack's event history, see Understand CloudFormation stack creation events in the CloudFormation User Guide . You…",
            ),
        ),
        (
            "DescribeStackResources",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is StackResources; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns Amazon Web Services resource descriptions for running and deleted stacks. If StackName is specified, all the associated resources that are part of the stack are returned. If PhysicalResourceId is specified, the associated…",
            ),
        ),
        (
            "DescribeStacks",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Stacks; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the description for the specified stack; if no stack name was specified, then it returns the description for all the stacks created. For more information about a stack's event history, see Understand CloudFormation stack…",
            ),
        ),
        (
            "DescribeType",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Arn, Type, TypeName, DefaultVersionId, IsDefaultVersion, TypeTestsStatus, TypeTestsStatusDescription, Description, Schema, ProvisioningType, DeprecatedStatus, LoggingConfig, RequiredActivatedTypes, ExecutionRoleArn, Visibility, SourceUrl, DocumentationUrl, LastUpdated, TimeCreated, ConfigurationSchema, PublisherId, OriginalTypeName, OriginalTypeArn, PublicVersionNumber, LatestPublicVersion, IsActivated, AutoUpdate; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns detailed information about an extension from the CloudFormation registry in your current account and Region. If you specify a VersionId , DescribeType returns information about that specific extension version. Otherwise,…",
            ),
        ),
        (
            "DescribeTypeRegistration",
            deferred_missing_binding(
                &["RegistrationToken"],
                "Returns information about an extension's registration, including its current status and type and version identifiers. When you initiate a registration request using RegisterType , you can then use DescribeTypeRegistration to…",
            ),
        ),
        (
            "DetectStackDrift",
            deferred_missing_binding(
                &["StackName"],
                "Detects whether a stack's actual configuration differs, or has drifted , from its expected configuration, as defined in the stack template and any values specified as template parameters. For each resource in the stack that…",
            ),
        ),
        (
            "DetectStackResourceDrift",
            deferred_missing_binding(
                &["StackName", "LogicalResourceId"],
                "Returns information about whether a resource's actual configuration differs, or has drifted , from its expected configuration, as defined in the stack template and any values specified as template parameters. This information…",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchDescribeTypeConfigurations",
    "CancelUpdateStack",
    "ContinueUpdateRollback",
    "CreateChangeSet",
    "CreateGeneratedTemplate",
    "CreateStack",
    "CreateStackInstances",
    "CreateStackRefactor",
    "CreateStackSet",
    "DeleteChangeSet",
    "DeleteGeneratedTemplate",
    "DeleteStack",
    "DeleteStackInstances",
    "DescribeChangeSetHooks",
    "DescribeGeneratedTemplate",
    "DescribeResourceScan",
    "DescribeStackInstance",
    "DescribeStackRefactor",
    "DescribeStackResource",
    "DescribeStackResourceDrifts",
    "DescribeStackSet",
    "DescribeStackSetOperation",
    "DetectStackSetDrift",
    "ExecuteChangeSet",
    "ExecuteStackRefactor",
    "GetGeneratedTemplate",
    "GetStackPolicy",
    "ImportStacksToStackSet",
    "ListChangeSets",
    "ListImports",
    "ListResourceScanRelatedResources",
    "ListResourceScanResources",
    "ListStackInstanceResourceDrifts",
    "ListStackInstances",
    "ListStackRefactorActions",
    "ListStackResources",
    "ListStackSetAutoDeploymentTargets",
    "ListStackSetOperationResults",
    "ListStackSetOperations",
    "RegisterType",
    "RemoveAlias",
    "SetAlias",
    "SetStackPolicy",
    "SetTypeConfiguration",
    "SignalResource",
    "StopStackSetOperation",
    "UpdateGeneratedTemplate",
    "UpdateStack",
    "UpdateStackInstances",
    "UpdateStackSet",
    "UpdateTerminationProtection",
];
