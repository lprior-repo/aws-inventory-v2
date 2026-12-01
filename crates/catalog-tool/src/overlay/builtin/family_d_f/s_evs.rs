use super::support::{
    arn, bound, correlated, fixed_value, inventory, queried, reviewed_with_model_deferrals, token,
};
use crate::overlay::{FixedValue, Identity, IdentityField, MemberPath, NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "evs",
        vec![
            queried(
                inventory(
                    "ListEnvironments",
                    "environmentSummaries",
                    arn("environmentArn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &[
                    "environmentArn",
                    "environmentId",
                    "environmentName",
                    "environmentStatus",
                    "environmentState",
                ],
            )?,
            queried(
                bound(
                    inventory(
                        "ListEnvironmentHosts",
                        "environmentHosts",
                        correlated(&["environmentId"], &["hostName"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("environmentId", "ListEnvironments", "environmentId")],
                )?,
                &["hostName", "ec2InstanceId", "dedicatedHostId", "hostState"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListEnvironmentConnectors",
                        "connectors",
                        correlated(&["environmentId"], &["connectorId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("environmentId", "ListEnvironments", "environmentId")],
                )?,
                &[
                    "environmentId",
                    "connectorId",
                    "applianceFqdn",
                    "secretArn",
                    "state",
                    "status",
                ],
            )?,
            queried(
                bound(
                    inventory(
                        "ListEnvironmentVlans",
                        "environmentVlans",
                        Identity::CorrelatedKey(vec![
                            IdentityField::Request(MemberPath::new("environmentId")?),
                            IdentityField::SelectedInteger {
                                path: MemberPath::new("vlanId")?,
                                minimum: i64::from(i32::MIN),
                                maximum: i64::from(i32::MAX),
                            },
                        ]),
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("environmentId", "ListEnvironments", "environmentId")],
                )?,
                &["vlanId", "cidr", "subnetId", "vlanState", "networkAclId"],
            )?,
            fixed_value(
                queried(
                    bound(
                        inventory(
                            "ListVmEntitlements",
                            "entitlements",
                            correlated(
                                &["environmentId", "connectorId", "entitlementType"],
                                &["vmId"],
                            )?,
                            token("nextToken", "nextToken")?,
                        )?,
                        &[
                            ("environmentId", "ListEnvironments", "environmentId"),
                            ("connectorId", "ListEnvironmentConnectors", "connectorId"),
                        ],
                    )?,
                    &[
                        "environmentId",
                        "connectorId",
                        "vmId",
                        "vmName",
                        "type",
                        "status",
                        "lastSyncedAt",
                        "startedAt",
                        "stoppedAt",
                    ],
                )?,
                "entitlementType",
                FixedValue::String("WINDOWS_SERVER".to_owned()),
            )?,
        ],
        &[super::s_evs_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateEipToVlan",
    "CreateEntitlement",
    "CreateEnvironment",
    "CreateEnvironmentConnector",
    "CreateEnvironmentHost",
    "DeleteEntitlement",
    "DeleteEnvironment",
    "DeleteEnvironmentConnector",
    "DeleteEnvironmentHost",
    "DisassociateEipFromVlan",
    "GetDepotUrl",
    "GetEnvironment",
    "ListTagsForResource",
    "PutAccountSettings",
    "TagResource",
    "UntagResource",
    "UpdateEnvironmentConnector",
];
