use super::support::*;
use crate::overlay::IdentityField;
pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        key_listing(
            "ListGeneratedTemplates",
            "Summaries",
            "GeneratedTemplateId",
            "NextToken",
        )?,
        key_listing(
            "ListResourceScans",
            "ResourceScanSummaries",
            "ResourceScanId",
            "NextToken",
        )?,
        (
            "ListStackResources",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("StackName", "ListStacks", "StackName")?,
                exclude_response_members: vec![path(
                    "StackResourceSummaries.ResourceStatusReason",
                )?],
                queryable: vec![
                    path("LogicalResourceId")?,
                    path("PhysicalResourceId")?,
                    path("ResourceType")?,
                ],
                ..read(
                    "StackResourceSummaries",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("StackName")?),
                        IdentityField::Selected(path("LogicalResourceId")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        key_listing("ListStackSets", "Summaries", "StackSetId", "NextToken")?,
    ])
}

reviewed_deferrals! {
    "EstimateTemplateCost" => Output("Url", "Returns the estimated monthly cost of a template. The return value is an Amazon Web Services Simple Monthly Calculator URL with a query string that describes the resources required to run the template."),
    "GetHookResult" => Output("HookResultId, InvocationPoint, FailureMode, TypeName, OriginalTypeName, TypeVersionId, TypeConfigurationVersionId, TypeArn, Status, HookStatusReason, InvokedAt, Target, Annotations", "Retrieves detailed information and remediation guidance for a Hook invocation result. If the Hook uses a KMS key to encrypt annotations, callers of the GetHookResult operation must have kms:Decrypt permissions. For more…"),
    "GetTemplate" => Output("TemplateBody, StagesAvailable", "Returns the template body for a specified stack. You can get the template for running or deleted stacks. For deleted stacks, GetTemplate returns the template for up to 90 days after the stack has been deleted. If the template…"),
    "GetTemplateSummary" => Output("Parameters, Description, Capabilities, CapabilitiesReason, ResourceTypes, Version, Metadata, DeclaredTransforms, ResourceIdentifierSummaries, Warnings", "Returns information about a new or existing template. The GetTemplateSummary action is useful for viewing parameter information, such as default parameter values and parameter types, before you create or update a stack or…"),
    "ListExports" => Output("Exports", "Lists all exported output values in the account and Region in which you call this action. Use this action to see the exported output values that you can import into other stacks. To import values, use the Fn::ImportValue…"),
    "ListHookResults" => Output("TargetType, TargetId, HookResults", "Returns summaries of invoked Hooks. For more information, see View invocation summaries for CloudFormation Hooks in the CloudFormation Hooks User Guide . This operation supports the following parameter combinations: No…"),
    "ListStackRefactors" => Output("StackRefactorSummaries", "Lists all account stack refactor operations and their statuses."),
}
