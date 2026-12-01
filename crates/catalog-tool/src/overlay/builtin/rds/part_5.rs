use super::super::{empty, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
("DescribeReservedDBInstancesOfferings", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    }),
("DescribeServerlessV2PlatformVersions", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    }),
("DescribeSourceRegions", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    }),
("DescribeTenantDatabases", OperationOverlay {
    class: Some(OverlayClass::Enumerate),
    scope: Some(Scope::Region),
    items: Some(ItemSelector::parse("TenantDatabases")?),
    identity: Some(Identity::Arn(path("TenantDatabaseARN")?)),
    exclude_response_members: vec![path("TenantDatabases.PendingModifiedValues.MasterUserPassword")?],
    paginator: Some(Paginator::Token(TokenPair { input: path("Marker")?, output: path("Marker")?, optional: false })),
    ..empty()
}),
("DescribeValidDBInstanceModifications", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    }),
("DisableHttpEndpoint", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("DownloadDBLogFilePortion", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Content)),
        ..empty()
    }),
("EnableHttpEndpoint", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("FailoverDBCluster", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("FailoverGlobalCluster", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ListTagsForResource", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("ResourceName requires the union of all supported resource ARN sources, then a parent tag merge. Binding::From accepts one source only and identity cannot retain bound parent ARN for TagList items. Choosing one parent would silently drop tags on other RDS resource kinds.".to_owned()),
        ..empty()
    }),
("ModifyActivityStream", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ModifyCertificates", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ModifyCurrentDBClusterCapacity", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ModifyCustomDBEngineVersion", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ModifyDBCapacityReservation", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ModifyDBCluster", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ModifyDBClusterEndpoint", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ModifyDBClusterParameterGroup", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("ModifyDBClusterSnapshotAttribute", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    })
    ])
}
