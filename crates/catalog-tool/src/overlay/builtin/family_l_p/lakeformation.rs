use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AddLFTagsToResource,
            AttachRLSPolicy,
            BatchGrantPermissions,
            BatchRevokePermissions,
            CancelTransaction,
            CommitTransaction,
            CreateDataCellsFilter,
            CreateLFTag,
            CreateLFTagExpression,
            CreateLakeFormationIdentityCenterConfiguration,
            CreateLakeFormationOptIn,
            CreateRLSPolicy,
            DeleteDataCellsFilter,
            DeleteLFTag,
            DeleteLFTagExpression,
            DeleteLakeFormationIdentityCenterConfiguration,
            DeleteLakeFormationOptIn,
            DeleteObjectsOnCancel,
            DeleteRLSPolicy,
            DeregisterResource,
            DetachRLSPolicy,
            ExtendTransaction,
            GrantPermissions,
            PutDataLakeSettings,
            RegisterResource,
            RemoveLFTagsFromResource,
            RevokePermissions,
            StartQueryPlanning,
            StartTransaction,
            UpdateDataCellsFilter,
            UpdateLFTag,
            UpdateLFTagExpression,
            UpdateLakeFormationIdentityCenterConfiguration,
            UpdateRLSPolicy,
            UpdateResource,
            UpdateTableObjects,
            UpdateTableStorageOptimizer
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        ops![
            AssumeDecoratedRoleWithSAML,
            GetGlueFunctionSessionContext,
            GetTemporaryDataLocationCredentials,
            GetTemporaryGlueFunctionCredentials,
            GetTemporaryGluePartitionCredentials,
            GetTemporaryGlueTableCredentials
        ],
        DenyReason::Secret,
    ),
    Group::summary(ops![
        DescribeLakeFormationIdentityCenterConfiguration,
        GetDataLakePrincipal,
        GetDataLakeSettings,
        ListDataCellsFilter,
        ListLakeFormationOptIns,
        ListPermissions,
        ListRLSPolicies,
        ListRLSPolicyAttachments,
        ListTransactions
    ]),
    Group::context(ops![GetEffectivePermissionsForPath], "ResourceArn"),
    Group::context(ops![DescribeTransaction], "TransactionId"),
    Group::context(
        ops![GetDataCellsFilter],
        "TableCatalogId, DatabaseName, TableName, Name",
    ),
    Group::context(ops![GetLFTag], "TagKey"),
    Group::context(ops![GetLFTagExpression, GetRLSPolicy], "Name"),
    Group::context(ops![GetQueryState, GetQueryStatistics], "QueryId"),
    Group::context(ops![GetResourceLFTags], "Resource"),
    Group::deny(
        ops![GetTableObjects, GetWorkUnitResults, GetWorkUnits],
        DenyReason::Content,
    ),
    Group::context(ops![ListTableStorageOptimizers], "DatabaseName, TableName"),
    Group::context(
        ops![SearchDatabasesByLFTags, SearchTablesByLFTags],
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

define_overlay!("lakeformation", GROUPS, RESOURCES);
