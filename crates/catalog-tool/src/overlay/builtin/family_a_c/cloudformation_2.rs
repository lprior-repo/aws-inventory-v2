use super::support::*;
pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListStacks",
            OperationOverlay {
                fixed: [(
                    path("StackStatusFilter")?,
                    FixedValue::Strings(vec![
                        "CREATE_IN_PROGRESS".to_owned(),
                        "CREATE_FAILED".to_owned(),
                        "CREATE_COMPLETE".to_owned(),
                        "ROLLBACK_IN_PROGRESS".to_owned(),
                        "ROLLBACK_FAILED".to_owned(),
                        "ROLLBACK_COMPLETE".to_owned(),
                        "DELETE_IN_PROGRESS".to_owned(),
                        "DELETE_FAILED".to_owned(),
                        "UPDATE_IN_PROGRESS".to_owned(),
                        "UPDATE_COMPLETE_CLEANUP_IN_PROGRESS".to_owned(),
                        "UPDATE_COMPLETE".to_owned(),
                        "UPDATE_FAILED".to_owned(),
                        "UPDATE_ROLLBACK_IN_PROGRESS".to_owned(),
                        "UPDATE_ROLLBACK_FAILED".to_owned(),
                        "UPDATE_ROLLBACK_COMPLETE_CLEANUP_IN_PROGRESS".to_owned(),
                        "UPDATE_ROLLBACK_COMPLETE".to_owned(),
                        "REVIEW_IN_PROGRESS".to_owned(),
                        "IMPORT_IN_PROGRESS".to_owned(),
                        "IMPORT_COMPLETE".to_owned(),
                        "IMPORT_ROLLBACK_IN_PROGRESS".to_owned(),
                        "IMPORT_ROLLBACK_FAILED".to_owned(),
                        "IMPORT_ROLLBACK_COMPLETE".to_owned(),
                    ]),
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("StackId")?],
                ..read(
                    "StackSummaries",
                    Identity::Arn(path("StackId")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTypeVersions",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("Arn", "ListTypes", "TypeArn")?,
                queryable: vec![path("Arn")?],
                ..read(
                    "TypeVersionSummaries",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTypes",
            OperationOverlay {
                fixed: [(
                    path("Visibility")?,
                    FixedValue::String("PRIVATE".to_owned()),
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("TypeArn")?],
                ..read(
                    "TypeSummaries",
                    Identity::Arn(path("TypeArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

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
