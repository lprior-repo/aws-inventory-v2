use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "lakeformation", &[
    inventory!(Region "ListResources", "ResourceInfoList", Id::Arn("ResourceArn"), Next,
        &["ResourceArn", "RoleArn", "VerificationStatus"]),
    inventory!(Region "ListLFTags", "LFTags", Id::Key(&["CatalogId", "TagKey"]), Next,
        &["CatalogId", "TagKey"]),
    inventory!(Region "ListLFTagExpressions", "LFTagExpressions", Id::Key(&["CatalogId", "Name"]), Next,
        &["CatalogId", "Name"]),
    Resource {
        bindings: &[("ResourceArn", "ListResources", "ResourceArn")],
        ..inventory!(Region "DescribeResource", "ResourceInfo", Id::Arn("ResourceArn"), None,
            &["ResourceArn", "RoleArn", "VerificationStatus"])
    },
];
    deny(DenyReason::Mutating) => [
        AddLFTagsToResource, AttachRLSPolicy, BatchGrantPermissions, BatchRevokePermissions,
        CancelTransaction, CommitTransaction, CreateDataCellsFilter, CreateLFTag,
        CreateLFTagExpression, CreateLakeFormationIdentityCenterConfiguration,
        CreateLakeFormationOptIn, CreateRLSPolicy, DeleteDataCellsFilter, DeleteLFTag,
        DeleteLFTagExpression, DeleteLakeFormationIdentityCenterConfiguration,
        DeleteLakeFormationOptIn, DeleteObjectsOnCancel, DeleteRLSPolicy, DeregisterResource,
        DetachRLSPolicy, ExtendTransaction, GrantPermissions, PutDataLakeSettings, RegisterResource,
        RemoveLFTagsFromResource, RevokePermissions, StartQueryPlanning, StartTransaction,
        UpdateDataCellsFilter, UpdateLFTag, UpdateLFTagExpression,
        UpdateLakeFormationIdentityCenterConfiguration, UpdateRLSPolicy, UpdateResource,
        UpdateTableObjects, UpdateTableStorageOptimizer,
    ],
    deny(DenyReason::Secret) => [
        AssumeDecoratedRoleWithSAML, GetGlueFunctionSessionContext,
        GetTemporaryDataLocationCredentials, GetTemporaryGlueFunctionCredentials,
        GetTemporaryGluePartitionCredentials, GetTemporaryGlueTableCredentials,
    ],
    summary => [
        DescribeLakeFormationIdentityCenterConfiguration, GetDataLakePrincipal, GetDataLakeSettings,
        ListDataCellsFilter, ListLakeFormationOptIns, ListPermissions, ListRLSPolicies,
        ListRLSPolicyAttachments, ListTransactions,
    ],
    context("ResourceArn") => [GetEffectivePermissionsForPath],
    context("TransactionId") => [DescribeTransaction],
    context("TableCatalogId, DatabaseName, TableName, Name") => [GetDataCellsFilter],
    context("TagKey") => [GetLFTag],
    context("Name") => [GetLFTagExpression, GetRLSPolicy],
    context("QueryId") => [GetQueryState, GetQueryStatistics],
    context("Resource") => [GetResourceLFTags],
    deny(DenyReason::Content) => [GetTableObjects, GetWorkUnitResults, GetWorkUnits],
    context("DatabaseName, TableName") => [ListTableStorageOptimizers],
    context("Expression") => [SearchDatabasesByLFTags, SearchTablesByLFTags],
}
