use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AddLFTagsToResource",
            "AttachRLSPolicy",
            "BatchGrantPermissions",
            "BatchRevokePermissions",
            "CancelTransaction",
            "CommitTransaction",
            "CreateDataCellsFilter",
            "CreateLFTag",
            "CreateLFTagExpression",
            "CreateLakeFormationIdentityCenterConfiguration",
            "CreateLakeFormationOptIn",
            "CreateRLSPolicy",
            "DeleteDataCellsFilter",
            "DeleteLFTag",
            "DeleteLFTagExpression",
            "DeleteLakeFormationIdentityCenterConfiguration",
            "DeleteLakeFormationOptIn",
            "DeleteObjectsOnCancel",
            "DeleteRLSPolicy",
            "DeregisterResource",
            "DetachRLSPolicy",
            "ExtendTransaction",
            "GrantPermissions",
            "PutDataLakeSettings",
            "RegisterResource",
            "RemoveLFTagsFromResource",
            "RevokePermissions",
            "StartQueryPlanning",
            "StartTransaction",
            "UpdateDataCellsFilter",
            "UpdateLFTag",
            "UpdateLFTagExpression",
            "UpdateLakeFormationIdentityCenterConfiguration",
            "UpdateRLSPolicy",
            "UpdateResource",
            "UpdateTableObjects",
            "UpdateTableStorageOptimizer",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        &[
            "AssumeDecoratedRoleWithSAML",
            "GetGlueFunctionSessionContext",
            "GetTemporaryDataLocationCredentials",
            "GetTemporaryGlueFunctionCredentials",
            "GetTemporaryGluePartitionCredentials",
            "GetTemporaryGlueTableCredentials",
        ],
        DenyReason::Secret,
    ),
    Group::summary(&[
        "DescribeLakeFormationIdentityCenterConfiguration",
        "GetDataLakePrincipal",
        "GetDataLakeSettings",
        "ListDataCellsFilter",
        "ListLakeFormationOptIns",
        "ListPermissions",
        "ListRLSPolicies",
        "ListRLSPolicyAttachments",
        "ListTransactions",
    ]),
    Group::context(&["GetEffectivePermissionsForPath"], "ResourceArn"),
    Group::context(&["DescribeTransaction"], "TransactionId"),
    Group::context(
        &["GetDataCellsFilter"],
        "TableCatalogId, DatabaseName, TableName, Name",
    ),
    Group::context(&["GetLFTag"], "TagKey"),
    Group::context(&["GetLFTagExpression", "GetRLSPolicy"], "Name"),
    Group::context(&["GetQueryState", "GetQueryStatistics"], "QueryId"),
    Group::context(&["GetResourceLFTags"], "Resource"),
    Group::deny(
        &["GetTableObjects", "GetWorkUnitResults", "GetWorkUnits"],
        DenyReason::Content,
    ),
    Group::context(&["ListTableStorageOptimizers"], "DatabaseName, TableName"),
    Group::context(
        &["SearchDatabasesByLFTags", "SearchTablesByLFTags"],
        "Expression",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListResources",
        "ResourceInfoList",
        Id::Arn("ResourceArn"),
        Some(("NextToken", "NextToken")),
        &["ResourceArn", "RoleArn", "VerificationStatus"],
        None,
    ),
    Resource::regional_inventory(
        "ListLFTags",
        "LFTags",
        Id::Key(&["CatalogId", "TagKey"]),
        Some(("NextToken", "NextToken")),
        &["CatalogId", "TagKey"],
        None,
    ),
    Resource::regional_inventory(
        "ListLFTagExpressions",
        "LFTagExpressions",
        Id::Key(&["CatalogId", "Name"]),
        Some(("NextToken", "NextToken")),
        &["CatalogId", "Name"],
        None,
    ),
    Resource {
        bindings: &[("ResourceArn", "ListResources", "ResourceArn")],
        ..Resource::regional_inventory(
            "DescribeResource",
            "ResourceInfo",
            Id::Arn("ResourceArn"),
            None,
            &["ResourceArn", "RoleArn", "VerificationStatus"],
            None,
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lakeformation", GROUPS, RESOURCES)
}
