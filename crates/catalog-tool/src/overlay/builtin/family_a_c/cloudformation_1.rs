use super::support::*;
use crate::overlay::IdentityField;
pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "EstimateTemplateCost",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Url; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the estimated monthly cost of a template. The return value is an Amazon Web Services Simple Monthly Calculator URL with a query string that describes the resources required to run the template.",
            ),
        ),
        (
            "GetHookResult",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is HookResultId, InvocationPoint, FailureMode, TypeName, OriginalTypeName, TypeVersionId, TypeConfigurationVersionId, TypeArn, Status, HookStatusReason, InvokedAt, Target, Annotations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves detailed information and remediation guidance for a Hook invocation result. If the Hook uses a KMS key to encrypt annotations, callers of the GetHookResult operation must have kms:Decrypt permissions. For more…",
            ),
        ),
        (
            "GetTemplate",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is TemplateBody, StagesAvailable; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the template body for a specified stack. You can get the template for running or deleted stacks. For deleted stacks, GetTemplate returns the template for up to 90 days after the stack has been deleted. If the template…",
            ),
        ),
        (
            "GetTemplateSummary",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Parameters, Description, Capabilities, CapabilitiesReason, ResourceTypes, Version, Metadata, DeclaredTransforms, ResourceIdentifierSummaries, Warnings; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns information about a new or existing template. The GetTemplateSummary action is useful for viewing parameter information, such as default parameter values and parameter types, before you create or update a stack or…",
            ),
        ),
        (
            "ListExports",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Exports; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all exported output values in the account and Region in which you call this action. Use this action to see the exported output values that you can import into other stacks. To import values, use the Fn::ImportValue…",
            ),
        ),
        (
            "ListGeneratedTemplates",
            OperationOverlay {
                queryable: vec![path("GeneratedTemplateId")?],
                ..read(
                    "Summaries",
                    Identity::Key(vec![path("GeneratedTemplateId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListHookResults",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is TargetType, TargetId, HookResults; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns summaries of invoked Hooks. For more information, see View invocation summaries for CloudFormation Hooks in the CloudFormation Hooks User Guide . This operation supports the following parameter combinations: No…",
            ),
        ),
        (
            "ListResourceScans",
            OperationOverlay {
                queryable: vec![path("ResourceScanId")?],
                ..read(
                    "ResourceScanSummaries",
                    Identity::Key(vec![path("ResourceScanId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListStackRefactors",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is StackRefactorSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all account stack refactor operations and their statuses.",
            ),
        ),
        (
            "ListStackResources",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("StackName")?,
                    Binding::From {
                        operation: name("ListStacks")?,
                        path: path("StackName")?,
                    },
                )]
                .into_iter()
                .collect(),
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
        (
            "ListStackSets",
            OperationOverlay {
                queryable: vec![path("StackSetId")?],
                ..read(
                    "Summaries",
                    Identity::Key(vec![path("StackSetId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}
