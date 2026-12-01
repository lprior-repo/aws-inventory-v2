use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateAppBlockBuilderAppBlock",
            deferred_missing_binding(
                &["AppBlockArn", "AppBlockBuilderName"],
                "Associates the specified app block builder with the specified app block.",
            ),
        ),
        (
            "AssociateApplicationFleet",
            deferred_missing_binding(
                &["FleetName", "ApplicationArn"],
                "Associates the specified application with the specified fleet. This is only supported for Elastic fleets.",
            ),
        ),
        (
            "AssociateApplicationToEntitlement",
            deferred_missing_binding(
                &["StackName", "EntitlementName", "ApplicationIdentifier"],
                "Associates an application to entitle.",
            ),
        ),
        (
            "AssociateFleet",
            deferred_missing_binding(
                &["FleetName", "StackName"],
                "Associates the specified fleet with the specified stack.",
            ),
        ),
        (
            "AssociateSoftwareToImageBuilder",
            deferred_missing_binding(
                &["ImageBuilderName", "SoftwareNames"],
                "Associates license included application(s) with an existing image builder instance.",
            ),
        ),
        (
            "BatchAssociateUserStack",
            deferred_missing_binding(
                &["UserStackAssociations"],
                "Associates the specified users with the specified stacks. Users in a user pool cannot be assigned to stacks with fleets that are joined to an Active Directory domain.",
            ),
        ),
        (
            "BatchDisassociateUserStack",
            deferred_missing_binding(
                &["UserStackAssociations"],
                "Disassociates the specified users from the specified stacks.",
            ),
        ),
        (
            "CopyImage",
            deferred_missing_binding(
                &[
                    "SourceImageName",
                    "DestinationImageName",
                    "DestinationRegion",
                ],
                "Copies the image within the same region or to a new region within the same AWS account. Note that any tags you added to the image will not be copied.",
            ),
        ),
        (
            "CreateAppBlock",
            deferred_missing_binding(
                &["Name", "SourceS3Location"],
                "Creates an app block. App blocks are a WorkSpaces Applications resource that stores the details about the virtual hard disk in an S3 bucket. It also stores the setup script with details about how to mount the virtual hard disk.…",
            ),
        ),
        (
            "CreateAppBlockBuilder",
            deferred_missing_binding(
                &["Name", "Platform", "InstanceType", "VpcConfig"],
                "Creates an app block builder.",
            ),
        ),
        (
            "CreateAppBlockBuilderStreamingURL",
            deferred_missing_binding(
                &["AppBlockBuilderName"],
                "Creates a URL to start a create app block builder streaming session.",
            ),
        ),
        (
            "CreateApplication",
            deferred_missing_binding(
                &[
                    "Name",
                    "IconS3Location",
                    "LaunchPath",
                    "Platforms",
                    "InstanceFamilies",
                    "AppBlockArn",
                ],
                "Creates an application. Applications are a WorkSpaces Applications resource that stores the details about how to launch applications on Elastic fleet streaming instances. An application consists of the launch details, icon, and…",
            ),
        ),
        (
            "CreateDirectoryConfig",
            deferred_missing_binding(
                &["DirectoryName", "OrganizationalUnitDistinguishedNames"],
                "Creates a Directory Config object in WorkSpaces Applications. This object includes the configuration information required to join fleets and image builders to Microsoft Active Directory domains.",
            ),
        ),
        (
            "CreateEntitlement",
            deferred_missing_binding(
                &["Name", "StackName", "AppVisibility", "Attributes"],
                "Creates a new entitlement. Entitlements control access to specific applications within a stack, based on user attributes. Entitlements apply to SAML 2.0 federated user identities. WorkSpaces Applications user pool and streaming…",
            ),
        ),
        (
            "CreateExportImageTask",
            deferred_missing_binding(
                &["ImageName", "AmiName", "IamRoleArn"],
                "Creates a task to export a WorkSpaces Applications image to an EC2 AMI. This allows you to use your customized WorkSpaces Applications images with other AWS services or for backup purposes.",
            ),
        ),
        (
            "CreateFleet",
            deferred_missing_binding(
                &["Name", "InstanceType"],
                "Creates a fleet. A fleet consists of streaming instances that your users access for their applications and desktops.",
            ),
        ),
        (
            "CreateImageBuilder",
            deferred_missing_binding(
                &["Name", "InstanceType"],
                "Creates an image builder. An image builder is a virtual machine that is used to create an image. The initial state of the builder is PENDING . When it is ready, the state is RUNNING .",
            ),
        ),
        (
            "CreateImageBuilderStreamingURL",
            deferred_missing_binding(
                &["Name"],
                "Creates a URL to start an image builder streaming session.",
            ),
        ),
        (
            "CreateImportedImage",
            deferred_missing_binding(
                &["Name"],
                "Creates a custom WorkSpaces Applications image by importing an EC2 AMI. This allows you to use your own customized AMI to create WorkSpaces Applications images that support additional instance types beyond the standard stream.*…",
            ),
        ),
        (
            "CreateStack",
            deferred_missing_binding(
                &["Name"],
                "Creates a stack to start streaming applications to users. A stack consists of an associated fleet, user access policies, and storage configurations.",
            ),
        ),
        (
            "CreateStreamingURL",
            deferred_missing_binding(
                &["StackName", "FleetName", "UserId"],
                "Creates a temporary URL to start an WorkSpaces Applications streaming session for the specified user. A streaming URL enables application streaming to be tested without user setup.",
            ),
        ),
        (
            "CreateThemeForStack",
            deferred_missing_binding(
                &[
                    "StackName",
                    "TitleText",
                    "ThemeStyling",
                    "OrganizationLogoS3Location",
                    "FaviconS3Location",
                ],
                "Creates custom branding that customizes the appearance of the streaming application catalog page.",
            ),
        ),
        (
            "CreateUpdatedImage",
            deferred_missing_binding(
                &["existingImageName", "newImageName"],
                "Creates a new image with the latest Windows operating system updates, driver updates, and WorkSpaces Applications agent software. For more information, see the \"Update an Image by Using Managed WorkSpaces Applications Image…",
            ),
        ),
        (
            "CreateUsageReportSubscription",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is S3BucketName, Schedule; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates a usage report subscription. Usage reports are generated daily.",
            ),
        ),
        (
            "CreateUser",
            deferred_missing_binding(
                &["UserName", "AuthenticationType"],
                "Creates a new user in the user pool.",
            ),
        ),
        (
            "DeleteAppBlock",
            deferred_missing_binding(&["Name"], "Deletes an app block."),
        ),
        (
            "DeleteAppBlockBuilder",
            deferred_missing_binding(
                &["Name"],
                "Deletes an app block builder. An app block builder can only be deleted when it has no association with an app block.",
            ),
        ),
        (
            "DeleteApplication",
            deferred_missing_binding(&["Name"], "Deletes an application."),
        ),
        (
            "DeleteDirectoryConfig",
            deferred_missing_binding(
                &["DirectoryName"],
                "Deletes the specified Directory Config object from WorkSpaces Applications. This object includes the information required to join streaming instances to an Active Directory domain.",
            ),
        ),
        (
            "DeleteEntitlement",
            deferred_missing_binding(&["Name", "StackName"], "Deletes the specified entitlement."),
        ),
        (
            "DeleteFleet",
            deferred_missing_binding(&["Name"], "Deletes the specified fleet."),
        ),
        (
            "DeleteImage",
            deferred_missing_binding(
                &["Name"],
                "Deletes the specified image. You cannot delete an image when it is in use. After you delete an image, you cannot provision new capacity using the image.",
            ),
        ),
        (
            "DeleteImageBuilder",
            deferred_missing_binding(
                &["Name"],
                "Deletes the specified image builder and releases the capacity.",
            ),
        ),
        (
            "DeleteImagePermissions",
            deferred_missing_binding(
                &["Name", "SharedAccountId"],
                "Deletes permissions for the specified private image. After you delete permissions for an image, AWS accounts to which you previously granted these permissions can no longer use the image.",
            ),
        ),
        (
            "DeleteStack",
            deferred_missing_binding(
                &["Name"],
                "Deletes the specified stack. After the stack is deleted, the application streaming environment provided by the stack is no longer available to users. Also, any reservations made for application streaming sessions for the stack…",
            ),
        ),
        (
            "DeleteThemeForStack",
            deferred_missing_binding(
                &["StackName"],
                "Deletes custom branding that customizes the appearance of the streaming application catalog page.",
            ),
        ),
        (
            "DeleteUsageReportSubscription",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Disables usage report generation.",
            ),
        ),
        (
            "DeleteUser",
            deferred_missing_binding(
                &["UserName", "AuthenticationType"],
                "Deletes a user from the user pool.",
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
            "DescribeAppLicenseUsage",
            deferred_missing_binding(
                &["BillingPeriod"],
                "Retrieves license included application usage information.",
            ),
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
        (
            "DescribeImagePermissions",
            deferred_missing_binding(
                &["Name"],
                "Retrieves a list that describes the permissions for shared AWS account IDs on a private image that you own.",
            ),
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
            "DescribeSessions",
            deferred_missing_binding(
                &["StackName", "FleetName"],
                "Retrieves a list that describes the streaming sessions for a specified stack and fleet. If a UserId is provided for the stack and fleet, only streaming sessions for that user are described. If an authentication type is not…",
            ),
        ),
        (
            "DescribeSoftwareAssociations",
            deferred_missing_binding(
                &["AssociatedResource"],
                "Retrieves license included application associations for a specified resource.",
            ),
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
            "DescribeThemeForStack",
            deferred_missing_binding(
                &["StackName"],
                "Retrieves a list that describes the theme for a specified stack. A theme is custom branding that customizes the appearance of the streaming application catalog page.",
            ),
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
            "DescribeUsers",
            deferred_missing_binding(
                &["AuthenticationType"],
                "Retrieves a list that describes one or more specified users in the user pool.",
            ),
        ),
        (
            "DisableUser",
            deferred_missing_binding(
                &["UserName", "AuthenticationType"],
                "Disables the specified user in the user pool. Users can't sign in to WorkSpaces Applications until they are re-enabled. This action does not delete the user.",
            ),
        ),
        (
            "DisassociateAppBlockBuilderAppBlock",
            deferred_missing_binding(
                &["AppBlockArn", "AppBlockBuilderName"],
                "Disassociates a specified app block builder from a specified app block.",
            ),
        ),
        (
            "DisassociateApplicationFleet",
            deferred_missing_binding(
                &["FleetName", "ApplicationArn"],
                "Disassociates the specified application from the fleet.",
            ),
        ),
        (
            "DisassociateApplicationFromEntitlement",
            deferred_missing_binding(
                &["StackName", "EntitlementName", "ApplicationIdentifier"],
                "Deletes the specified application from the specified entitlement.",
            ),
        ),
        (
            "DisassociateFleet",
            deferred_missing_binding(
                &["FleetName", "StackName"],
                "Disassociates the specified fleet from the specified stack.",
            ),
        ),
        (
            "DisassociateSoftwareFromImageBuilder",
            deferred_missing_binding(
                &["ImageBuilderName", "SoftwareNames"],
                "Removes license included application(s) association(s) from an image builder instance.",
            ),
        ),
        (
            "DrainSessionInstance",
            deferred_missing_binding(
                &["SessionId"],
                "Drains the instance hosting the specified streaming session. The instance stops accepting new sessions while existing sessions continue uninterrupted. Once all sessions end, the instance is reclaimed and replaced. This only…",
            ),
        ),
        (
            "EnableUser",
            deferred_missing_binding(
                &["UserName", "AuthenticationType"],
                "Enables a user in the user pool. After being enabled, users can sign in to WorkSpaces Applications and open applications from the stacks to which they are assigned.",
            ),
        ),
        (
            "ExpireSession",
            deferred_missing_binding(
                &["SessionId"],
                "Immediately stops the specified streaming session.",
            ),
        ),
        (
            "GetExportImageTask",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ExportImageTask; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves information about an export image task, including its current state, progress, and any error details.",
            ),
        ),
        (
            "ListAssociatedFleets",
            deferred_missing_binding(
                &["StackName"],
                "Retrieves the name of the fleet that is associated with the specified stack.",
            ),
        ),
        (
            "ListAssociatedStacks",
            deferred_missing_binding(
                &["FleetName"],
                "Retrieves the name of the stack with which the specified fleet is associated.",
            ),
        ),
        (
            "ListEntitledApplications",
            deferred_missing_binding(
                &["StackName", "EntitlementName"],
                "Retrieves a list of entitled applications.",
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
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "Retrieves a list of all tags for the specified WorkSpaces Applications resource. You can tag WorkSpaces Applications image builders, images, fleets, and stacks. For more information about tags, see Tagging Your Resources in the…",
            ),
        ),
        (
            "StartAppBlockBuilder",
            deferred_missing_binding(
                &["Name"],
                "Starts an app block builder. An app block builder can only be started when it's associated with an app block. Starting an app block builder starts a new instance, which is equivalent to an elastic fleet instance with application…",
            ),
        ),
        (
            "StartFleet",
            deferred_missing_binding(&["Name"], "Starts the specified fleet."),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "StartImageBuilder",
            deferred_missing_binding(&["Name"], "Starts the specified image builder."),
        ),
        (
            "StartSoftwareDeploymentToImageBuilder",
            deferred_missing_binding(
                &["ImageBuilderName"],
                "Initiates license included applications deployment to an image builder instance.",
            ),
        ),
        (
            "StopAppBlockBuilder",
            deferred_missing_binding(
                &["Name"],
                "Stops an app block builder. Stopping an app block builder terminates the instance, and the instance state is not persisted.",
            ),
        ),
        (
            "StopFleet",
            deferred_missing_binding(&["Name"], "Stops the specified fleet."),
        ),
        (
            "StopImageBuilder",
            deferred_missing_binding(&["Name"], "Stops the specified image builder."),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Adds or overwrites one or more tags for the specified WorkSpaces Applications resource. You can tag WorkSpaces Applications image builders, images, fleets, and stacks. Each tag consists of a key and an optional value. If a…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "Disassociates one or more specified tags from the specified WorkSpaces Applications resource. To list the current tags for your resources, use ListTagsForResource . For more information about tags, see Tagging Your Resources in…",
            ),
        ),
        (
            "UpdateAppBlockBuilder",
            deferred_missing_binding(
                &["Name"],
                "Updates an app block builder. If the app block builder is in the STARTING or STOPPING state, you can't update it. If the app block builder is in the RUNNING state, you can only update the DisplayName and Description. If the app…",
            ),
        ),
        (
            "UpdateApplication",
            deferred_missing_binding(&["Name"], "Updates the specified application."),
        ),
        (
            "UpdateDirectoryConfig",
            deferred_missing_binding(
                &["DirectoryName"],
                "Updates the specified Directory Config object in WorkSpaces Applications. This object includes the configuration information required to join fleets and image builders to Microsoft Active Directory domains.",
            ),
        ),
        (
            "UpdateEntitlement",
            deferred_missing_binding(&["Name", "StackName"], "Updates the specified entitlement."),
        ),
        (
            "UpdateFleet",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Fleet; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates the specified fleet. If the fleet is in the STOPPED state, you can update any attribute except the fleet name. If the fleet is in the RUNNING state, you can update the following based on the fleet type: Always-On and…",
            ),
        ),
        (
            "UpdateImageBuilder",
            deferred_missing_binding(
                &["Name"],
                "Updates the specified fields for the specified image builder. The image builder must be in the STOPPED state.",
            ),
        ),
        (
            "UpdateImagePermissions",
            deferred_missing_binding(
                &["Name", "SharedAccountId", "ImagePermissions"],
                "Adds or updates permissions for the specified private image.",
            ),
        ),
        (
            "UpdateStack",
            deferred_missing_binding(
                &["Name"],
                "Updates the specified fields for the specified stack.",
            ),
        ),
        (
            "UpdateThemeForStack",
            deferred_missing_binding(
                &["StackName"],
                "Updates custom branding that customizes the appearance of the streaming application catalog page.",
            ),
        ),
    ])
}
