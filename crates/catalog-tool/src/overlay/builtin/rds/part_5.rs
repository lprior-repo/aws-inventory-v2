use super::super::{empty, lowering::denied, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
("DescribeReservedDBInstancesOfferings", denied(DenyReason::ReferenceData)),
("DescribeServerlessV2PlatformVersions", denied(DenyReason::ReferenceData)),
("DescribeSourceRegions", denied(DenyReason::ReferenceData)),
("DescribeTenantDatabases", OperationOverlay {
    class: Some(OverlayClass::Enumerate),
    scope: Some(Scope::Region),
    items: Some(ItemSelector::parse("TenantDatabases")?),
    identity: Some(Identity::Arn(path("TenantDatabaseARN")?)),
    exclude_response_members: vec![path("TenantDatabases.PendingModifiedValues.MasterUserPassword")?],
    paginator: Some(Paginator::Token(TokenPair { input: path("Marker")?, output: path("Marker")?, optional: false })),
    ..empty()
}),
("DescribeValidDBInstanceModifications", denied(DenyReason::ReferenceData)),
("DisableHttpEndpoint", denied(DenyReason::Mutating)),
("DownloadDBLogFilePortion", denied(DenyReason::Content)),
("EnableHttpEndpoint", denied(DenyReason::Mutating)),
("FailoverDBCluster", denied(DenyReason::Mutating)),
("FailoverGlobalCluster", denied(DenyReason::Mutating)),
("ListTagsForResource", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("ResourceName requires the union of all supported resource ARN sources, then a parent tag merge. Binding::From accepts one source only and identity cannot retain bound parent ARN for TagList items. Choosing one parent would silently drop tags on other RDS resource kinds.".to_owned()),
        ..empty()
    }),
("ModifyActivityStream", denied(DenyReason::Mutating)),
("ModifyCertificates", denied(DenyReason::Mutating)),
("ModifyCurrentDBClusterCapacity", denied(DenyReason::Mutating)),
("ModifyCustomDBEngineVersion", denied(DenyReason::Mutating)),
("ModifyDBCapacityReservation", denied(DenyReason::Mutating)),
("ModifyDBCluster", denied(DenyReason::Mutating)),
("ModifyDBClusterEndpoint", denied(DenyReason::Mutating)),
("ModifyDBClusterParameterGroup", denied(DenyReason::Mutating)),
("ModifyDBClusterSnapshotAttribute", denied(DenyReason::Mutating)),
    ])
}
