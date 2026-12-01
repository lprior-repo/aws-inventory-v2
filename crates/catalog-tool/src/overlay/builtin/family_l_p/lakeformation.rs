use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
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
    Group::defer(
        &[
            "DescribeLakeFormationIdentityCenterConfiguration",
            "GetDataLakePrincipal",
            "GetDataLakeSettings",
            "ListDataCellsFilter",
            "ListLakeFormationOptIns",
            "ListPermissions",
            "ListRLSPolicies",
            "ListRLSPolicyAttachments",
            "ListTransactions",
        ],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["GetEffectivePermissionsForPath"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeTransaction"],
        "Expansion requires request context (TransactionId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetDataCellsFilter"],
        "Expansion requires request context (TableCatalogId, DatabaseName, TableName, Name); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetLFTag"],
        "Expansion requires request context (TagKey); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetLFTagExpression", "GetRLSPolicy"],
        "Expansion requires request context (Name); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetQueryState", "GetQueryStatistics"],
        "Expansion requires request context (QueryId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetResourceLFTags"],
        "Expansion requires request context (Resource); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(
        &["GetTableObjects", "GetWorkUnitResults", "GetWorkUnits"],
        DenyReason::Content,
    ),
    Group::defer(
        &["ListTableStorageOptimizers"],
        "Expansion requires request context (DatabaseName, TableName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["SearchDatabasesByLFTags", "SearchTablesByLFTags"],
        "Expansion requires request context (Expression); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        operation: "ListResources",
        items: "ResourceInfoList",
        id: Id::Arn("ResourceArn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["ResourceArn", "RoleArn", "VerificationStatus"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListLFTags",
        items: "LFTags",
        id: Id::Key(&["CatalogId", "TagKey"]),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["CatalogId", "TagKey"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListLFTagExpressions",
        items: "LFTagExpressions",
        id: Id::Key(&["CatalogId", "Name"]),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["CatalogId", "Name"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "DescribeResource",
        items: "ResourceInfo",
        id: Id::Arn("ResourceArn"),
        scope: Scope::Region,
        tokens: None,
        query: &["ResourceArn", "RoleArn", "VerificationStatus"],
        tags: None,
        bindings: &[("ResourceArn", "ListResources", "ResourceArn")],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lakeformation", GROUPS, RESOURCES)
}
