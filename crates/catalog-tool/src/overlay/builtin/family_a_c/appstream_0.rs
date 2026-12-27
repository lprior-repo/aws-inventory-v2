use super::support::*;

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "DescribeAppBlockBuilders",
            "AppBlockBuilders",
            "Arn",
            "NextToken",
        )?,
        arn_listing("DescribeAppBlocks", "AppBlocks", "Arn", "NextToken")?,
        arn_listing("DescribeApplications", "Applications", "Arn", "NextToken")?,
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
                bind: from_binding("StackName", "DescribeStacks", "Name")?,
                queryable: vec![path("StackName")?, path("Name")?],
                ..read(
                    "Entitlements",
                    Identity::Key(vec![path("StackName")?, path("Name")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        arn_listing("DescribeFleets", "Fleets", "Arn", "NextToken")?,
        arn_listing("DescribeImageBuilders", "ImageBuilders", "Arn", "NextToken")?,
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
                ..super::regional_arn("Images", "Arn", Some(("NextToken", "NextToken")))?
            },
        ),
        arn_listing("DescribeStacks", "Stacks", "Arn", "NextToken")?,
        key_listing(
            "DescribeUsageReportSubscriptions",
            "UsageReportSubscriptions",
            "S3BucketName",
            "NextToken",
        )?,
        key_listing(
            "ListExportImageTasks",
            "ExportImageTasks",
            "TaskId",
            "NextToken",
        )?,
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

reviewed_deferrals! {
    "CreateImageBuilder" => Requires(&["Name", "InstanceType"], "Creates an image builder. An image builder is a virtual machine that is used to create an image. The initial state of the builder is PENDING . When it is ready, the state is RUNNING ."),
    "CreateUsageReportSubscription" => Output("S3BucketName, Schedule", "Creates a usage report subscription. Usage reports are generated daily."),
    "DeleteUsageReportSubscription" => Output("not an inventory record", "Disables usage report generation."),
    "DescribeAppBlockBuilderAppBlockAssociations" => Output("AppBlockBuilderAppBlockAssociations", "Retrieves a list that describes one or more app block builder associations."),
    "DescribeApplicationFleetAssociations" => Output("ApplicationFleetAssociations", "Retrieves a list that describes one or more application fleet associations. Either ApplicationArn or FleetName must be specified."),
    "DescribeUserStackAssociations" => Output("UserStackAssociations", "Retrieves a list that describes the UserStackAssociation objects. You must specify either or both of the following: The stack name The user name (email address of the user associated with the stack) and the authentication type…"),
    "GetExportImageTask" => Output("ExportImageTask", "Retrieves information about an export image task, including its current state, progress, and any error details."),
    "UntagResource" => Requires(&["ResourceArn", "TagKeys"], "Disassociates one or more specified tags from the specified WorkSpaces Applications resource. To list the current tags for your resources, use ListTagsForResource . For more information about tags, see Tagging Your Resources in…"),
    "UpdateFleet" => Output("Fleet", "Updates the specified fleet. If the fleet is in the STOPPED state, you can update any attribute except the fleet name. If the fleet is in the RUNNING state, you can update the following based on the fleet type: Always-On and…"),
}
