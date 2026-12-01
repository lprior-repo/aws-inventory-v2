use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateImageBuilder",
            deferred_missing_binding(
                &["Name", "InstanceType"],
                "Creates an image builder. An image builder is a virtual machine that is used to create an image. The initial state of the builder is PENDING . When it is ready, the state is RUNNING .",
            ),
        ),
        (
            "CreateUsageReportSubscription",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is S3BucketName, Schedule; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates a usage report subscription. Usage reports are generated daily.",
            ),
        ),
        (
            "DeleteUsageReportSubscription",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Disables usage report generation.",
            ),
        ),
        (
            "DescribeAppBlockBuilderAppBlockAssociations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AppBlockBuilderAppBlockAssociations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves a list that describes one or more app block builder associations.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeAppBlockBuilders",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "AppBlockBuilders",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeAppBlocks",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "AppBlocks",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeApplicationFleetAssociations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ApplicationFleetAssociations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves a list that describes one or more application fleet associations. Either ApplicationArn or FleetName must be specified.",
            ),
        ),
        (
            "DescribeApplications",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "Applications",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeDirectoryConfigs",
            OperationOverlay {
                exclude_response_members: vec![
                    path("DirectoryConfigs.ServiceAccountCredentials.AccountName")?,
                    path("DirectoryConfigs.ServiceAccountCredentials.AccountPassword")?,
                ],
                ..read(
                    "DirectoryConfigs",
                    Identity::Key(vec![path("DirectoryName")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeEntitlements",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("StackName")?,
                    Binding::From {
                        operation: name("DescribeStacks")?,
                        path: path("Name")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("StackName")?, path("Name")?],
                ..read(
                    "Entitlements",
                    Identity::Key(vec![path("StackName")?, path("Name")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeFleets",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "Fleets",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeImageBuilders",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "ImageBuilders",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeImages",
            OperationOverlay {
                fixed: [(path("Type")?, FixedValue::String("PRIVATE".to_owned()))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "Images",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeStacks",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "Stacks",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeUsageReportSubscriptions",
            OperationOverlay {
                queryable: vec![path("S3BucketName")?],
                ..read(
                    "UsageReportSubscriptions",
                    Identity::Key(vec![path("S3BucketName")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeUserStackAssociations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is UserStackAssociations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves a list that describes the UserStackAssociation objects. You must specify either or both of the following: The stack name The user name (email address of the user associated with the stack) and the authentication type…",
            ),
        ),
        (
            "GetExportImageTask",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ExportImageTask; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves information about an export image task, including its current state, progress, and any error details.",
            ),
        ),
        (
            "ListExportImageTasks",
            OperationOverlay {
                queryable: vec![path("TaskId")?],
                ..read(
                    "ExportImageTasks",
                    Identity::Key(vec![path("TaskId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "Disassociates one or more specified tags from the specified WorkSpaces Applications resource. To list the current tags for your resources, use ListTagsForResource . For more information about tags, see Tagging Your Resources in…",
            ),
        ),
        (
            "UpdateFleet",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Fleet; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates the specified fleet. If the fleet is in the STOPPED state, you can update any attribute except the fleet name. If the fleet is in the RUNNING state, you can update the following based on the fleet type: Always-On and…",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateAppBlockBuilderAppBlock",
    "AssociateApplicationFleet",
    "AssociateApplicationToEntitlement",
    "AssociateFleet",
    "AssociateSoftwareToImageBuilder",
    "BatchAssociateUserStack",
    "BatchDisassociateUserStack",
    "CopyImage",
    "CreateAppBlock",
    "CreateAppBlockBuilder",
    "CreateAppBlockBuilderStreamingURL",
    "CreateApplication",
    "CreateDirectoryConfig",
    "CreateEntitlement",
    "CreateExportImageTask",
    "CreateFleet",
    "CreateImageBuilderStreamingURL",
    "CreateImportedImage",
    "CreateStack",
    "CreateStreamingURL",
    "CreateThemeForStack",
    "CreateUpdatedImage",
    "CreateUser",
    "DeleteAppBlock",
    "DeleteAppBlockBuilder",
    "DeleteApplication",
    "DeleteDirectoryConfig",
    "DeleteEntitlement",
    "DeleteFleet",
    "DeleteImage",
    "DeleteImageBuilder",
    "DeleteImagePermissions",
    "DeleteStack",
    "DeleteThemeForStack",
    "DeleteUser",
    "DescribeAppLicenseUsage",
    "DescribeImagePermissions",
    "DescribeSessions",
    "DescribeSoftwareAssociations",
    "DescribeThemeForStack",
    "DescribeUsers",
    "DisableUser",
    "DisassociateAppBlockBuilderAppBlock",
    "DisassociateApplicationFleet",
    "DisassociateApplicationFromEntitlement",
    "DisassociateFleet",
    "DisassociateSoftwareFromImageBuilder",
    "DrainSessionInstance",
    "EnableUser",
    "ExpireSession",
    "ListAssociatedFleets",
    "ListAssociatedStacks",
    "ListEntitledApplications",
    "ListTagsForResource",
    "StartAppBlockBuilder",
    "StartFleet",
    "StartImageBuilder",
    "StartSoftwareDeploymentToImageBuilder",
    "StopAppBlockBuilder",
    "StopFleet",
    "StopImageBuilder",
    "TagResource",
    "UpdateAppBlockBuilder",
    "UpdateApplication",
    "UpdateDirectoryConfig",
    "UpdateEntitlement",
    "UpdateImageBuilder",
    "UpdateImagePermissions",
    "UpdateStack",
    "UpdateThemeForStack",
];
