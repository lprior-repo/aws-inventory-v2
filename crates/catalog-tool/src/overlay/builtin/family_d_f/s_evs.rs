use super::support::{corr, corr_int, entries, karn, op, reviewed_with_model_deferrals, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "evs",
        entries(&[
            op(
                "ListEnvironments",
                "environmentSummaries",
                karn("environmentArn"),
                tok("nextToken"),
            )
            .query(&[
                "environmentArn",
                "environmentId",
                "environmentName",
                "environmentStatus",
                "environmentState",
            ]),
            op(
                "ListEnvironmentHosts",
                "environmentHosts",
                corr(&["environmentId"], &["hostName"]),
                tok("nextToken"),
            )
            .bind(&[("environmentId", "ListEnvironments", "environmentId")])
            .query(&["hostName", "ec2InstanceId", "dedicatedHostId", "hostState"]),
            op(
                "ListEnvironmentConnectors",
                "connectors",
                corr(&["environmentId"], &["connectorId"]),
                tok("nextToken"),
            )
            .bind(&[("environmentId", "ListEnvironments", "environmentId")])
            .query(&[
                "environmentId",
                "connectorId",
                "applianceFqdn",
                "secretArn",
                "state",
                "status",
            ]),
            op(
                "ListEnvironmentVlans",
                "environmentVlans",
                corr_int("environmentId", "vlanId"),
                tok("nextToken"),
            )
            .bind(&[("environmentId", "ListEnvironments", "environmentId")])
            .query(&["vlanId", "cidr", "subnetId", "vlanState", "networkAclId"]),
            op(
                "ListVmEntitlements",
                "entitlements",
                corr(
                    &["environmentId", "connectorId", "entitlementType"],
                    &["vmId"],
                ),
                tok("nextToken"),
            )
            .bind(&[
                ("environmentId", "ListEnvironments", "environmentId"),
                ("connectorId", "ListEnvironmentConnectors", "connectorId"),
            ])
            .string("entitlementType", "WINDOWS_SERVER")
            .query(&[
                "environmentId",
                "connectorId",
                "vmId",
                "vmName",
                "type",
                "status",
                "lastSyncedAt",
                "startedAt",
                "stoppedAt",
            ]),
        ])?,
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
