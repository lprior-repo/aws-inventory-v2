use super::support::{corr, corr_int, inventory_rows, karn, reviewed_with_model_deferrals, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "evs",
        inventory_rows! {
            "ListEnvironments" => listed("environmentSummaries", karn("environmentArn"), tok("nextToken"),
                &["environmentArn", "environmentId", "environmentName", "environmentStatus", "environmentState"]),
            "ListEnvironmentHosts" => bound("environmentHosts", corr(&["environmentId"], &["hostName"]),
                tok("nextToken"), &[("environmentId", "ListEnvironments", "environmentId")],
                &["hostName", "ec2InstanceId", "dedicatedHostId", "hostState"]),
            "ListEnvironmentConnectors" => bound("connectors", corr(&["environmentId"], &["connectorId"]),
                tok("nextToken"), &[("environmentId", "ListEnvironments", "environmentId")],
                &["environmentId", "connectorId", "applianceFqdn", "secretArn", "state", "status"]),
            "ListEnvironmentVlans" => bound("environmentVlans", corr_int("environmentId", "vlanId"),
                tok("nextToken"), &[("environmentId", "ListEnvironments", "environmentId")],
                &["vlanId", "cidr", "subnetId", "vlanState", "networkAclId"]),
            "ListVmEntitlements" => bound("entitlements",
                corr(&["environmentId", "connectorId", "entitlementType"], &["vmId"]), tok("nextToken"),
                &[("environmentId", "ListEnvironments", "environmentId"), ("connectorId", "ListEnvironmentConnectors", "connectorId")],
                &["environmentId", "connectorId", "vmId", "vmName", "type", "status", "lastSyncedAt", "startedAt", "stoppedAt"])
                .string("entitlementType", "WINDOWS_SERVER"),
        }?,
        &[super::s_evs_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    AssociateEipToVlan, CreateEntitlement, CreateEnvironment, CreateEnvironmentConnector,
    CreateEnvironmentHost, DeleteEntitlement, DeleteEnvironment, DeleteEnvironmentConnector,
    DeleteEnvironmentHost, DisassociateEipFromVlan, GetDepotUrl, GetEnvironment,
    ListTagsForResource, PutAccountSettings, TagResource, UntagResource, UpdateEnvironmentConnector,
}
