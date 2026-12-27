use super::support::*;
plans! { part_2 {
    ("ListStacks", OperationOverlay {
            fixed: fixed_strings(
                "StackStatusFilter",
                &[
                    "CREATE_IN_PROGRESS",
                    "CREATE_FAILED",
                    "CREATE_COMPLETE",
                    "ROLLBACK_IN_PROGRESS",
                    "ROLLBACK_FAILED",
                    "ROLLBACK_COMPLETE",
                    "DELETE_IN_PROGRESS",
                    "DELETE_FAILED",
                    "UPDATE_IN_PROGRESS",
                    "UPDATE_COMPLETE_CLEANUP_IN_PROGRESS",
                    "UPDATE_COMPLETE",
                    "UPDATE_FAILED",
                    "UPDATE_ROLLBACK_IN_PROGRESS",
                    "UPDATE_ROLLBACK_FAILED",
                    "UPDATE_ROLLBACK_COMPLETE_CLEANUP_IN_PROGRESS",
                    "UPDATE_ROLLBACK_COMPLETE",
                    "REVIEW_IN_PROGRESS",
                    "IMPORT_IN_PROGRESS",
                    "IMPORT_COMPLETE",
                    "IMPORT_ROLLBACK_IN_PROGRESS",
                    "IMPORT_ROLLBACK_FAILED",
                    "IMPORT_ROLLBACK_COMPLETE",
                ],
            )?,
            queryable: vec![path("StackId")?],
            ..read(
                "StackSummaries",
                Identity::Arn(path("StackId")?),
                Scope::Region,
                same_token("NextToken")?,
            )?
        }),
    ("ListTypeVersions", project!(
            read("TypeVersionSummaries", arn("Arn")?, Scope::Region, same_token("NextToken")?)?, ["Arn"],
            expand: from_binding("Arn", "ListTypes", "TypeArn")?)),
    ("ListTypes", OperationOverlay {
            fixed: fixed_string("Visibility", "PRIVATE")?,
            queryable: vec![path("TypeArn")?],
            ..read(
                "TypeSummaries",
                Identity::Arn(path("TypeArn")?),
                Scope::Region,
                same_token("NextToken")?,
            )?
        }),
}}

reviewed_deferrals! {
    "ListTypeRegistrations" => Output("not an inventory record", "Returns a list of registration tokens for the specified extension(s)."),
    "PublishType" => Output("PublicTypeArn", "Publishes the specified extension to the CloudFormation registry as a public extension in this Region. Public extensions are available for use by all CloudFormation users. For more information about publishing extensions, see…"),
    "RecordHandlerProgress" => Requires(&["BearerToken", "OperationStatus"], "Reports progress of a resource handler to CloudFormation. Reserved for use by the CloudFormation CLI . Don't use this API in your code."),
    "RegisterPublisher" => Output("PublisherId", "Registers your account as a publisher of public extensions in the CloudFormation registry. Public extensions are available for use by all CloudFormation users. This publisher ID applies to your account in all Amazon Web Services…"),
    "RollbackStack" => Requires(&["StackName"], "When specifying RollbackStack , you preserve the state of previously provisioned resources when an operation fails. You can check the status of the stack through the DescribeStacks operation. Rolls back the specified stack to the…"),
    "SetTypeDefaultVersion" => Output("not an inventory record", "Specify the default version of an extension. The default version of an extension will be used in CloudFormation operations."),
    "StartResourceScan" => Output("ResourceScanId", "Starts a scan of the resources in this account in this Region. You can the status of a scan using the ListResourceScans API action."),
    "TestType" => Output("TypeVersionArn", "Tests a registered extension to make sure it meets all necessary requirements for being published in the CloudFormation registry. For resource types, this includes passing all contracts tests defined for the type. For modules,…"),
    "ValidateTemplate" => Output("Parameters, Description, Capabilities, CapabilitiesReason, DeclaredTransforms", "Validates a specified template. CloudFormation first checks if the template is valid JSON. If it isn't, CloudFormation checks if the template is valid YAML. If both these checks fail, CloudFormation returns a template validation…"),
}
