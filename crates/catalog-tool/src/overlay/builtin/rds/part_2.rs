use super::super::{empty, lowering::denied, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteDBClusterParameterGroup",
            denied(DenyReason::Mutating),
        ),
        ("DeleteDBClusterSnapshot", denied(DenyReason::Mutating)),
        ("DeleteDBInstance", denied(DenyReason::Mutating)),
        (
            "DeleteDBInstanceAutomatedBackup",
            denied(DenyReason::Mutating),
        ),
        ("DeleteDBParameterGroup", denied(DenyReason::Mutating)),
        ("DeleteDBProxy", denied(DenyReason::Mutating)),
        ("DeleteDBProxyEndpoint", denied(DenyReason::Mutating)),
        ("DeleteDBSecurityGroup", denied(DenyReason::Mutating)),
        ("DeleteDBShardGroup", denied(DenyReason::Mutating)),
        ("DeleteDBSnapshot", denied(DenyReason::Mutating)),
        ("DeleteDBSubnetGroup", denied(DenyReason::Mutating)),
        ("DeleteEventSubscription", denied(DenyReason::Mutating)),
        ("DeleteGlobalCluster", denied(DenyReason::Mutating)),
        ("DeleteIntegration", denied(DenyReason::Mutating)),
        ("DeleteOptionGroup", denied(DenyReason::Mutating)),
        ("DeleteTenantDatabase", denied(DenyReason::Mutating)),
        ("DeregisterDBProxyTargets", denied(DenyReason::Mutating)),
        (
            "DescribeAccountAttributes",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Region),
                items: Some(ItemSelector::parse("AccountQuotas")?),
                paginator: Some(Paginator::None),
                identity: Some(Identity::Key(vec![path("AccountQuotaName")?])),
                ..empty()
            },
        ),
        (
            "DescribeBlueGreenDeployments",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Region),
                items: Some(ItemSelector::parse("BlueGreenDeployments")?),
                page_size: Some(100),
                tags: Some(path("TagList")?),
                paginator: Some(Paginator::Token(TokenPair {
                    input: path("Marker")?,
                    output: path("Marker")?,
                    optional: false,
                })),
                identity: Some(Identity::Key(vec![path("BlueGreenDeploymentIdentifier")?])),
                ..empty()
            },
        ),
        ("DescribeCertificates", denied(DenyReason::ReferenceData)),
    ])
}
