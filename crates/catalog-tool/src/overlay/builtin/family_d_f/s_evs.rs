use super::support::{Review, corr, corr_int, inventory_rows, karn, next};

service_policy! {
    "evs", inventory_rows! {
        "ListEnvironments" => listed("environmentSummaries", karn("environmentArn"), next(),
            &["environmentArn", "environmentId", "environmentName", "environmentStatus", "environmentState"]),
        "ListEnvironmentHosts" => bound("environmentHosts", corr(&["environmentId"], &["hostName"]),
            next(), &[("environmentId", "ListEnvironments", "environmentId")],
            &["hostName", "ec2InstanceId", "dedicatedHostId", "hostState"]),
        "ListEnvironmentConnectors" => bound("connectors", corr(&["environmentId"], &["connectorId"]),
            next(), &[("environmentId", "ListEnvironments", "environmentId")],
            &["environmentId", "connectorId", "applianceFqdn", "secretArn", "state", "status"]),
        "ListEnvironmentVlans" => bound("environmentVlans", corr_int("environmentId", "vlanId"),
            next(), &[("environmentId", "ListEnvironments", "environmentId")],
            &["vlanId", "cidr", "subnetId", "vlanState", "networkAclId"]),
        "ListVmEntitlements" => bound("entitlements",
            corr(&["environmentId", "connectorId", "entitlementType"], &["vmId"]), next(),
            &[("environmentId", "ListEnvironments", "environmentId"), ("connectorId", "ListEnvironmentConnectors", "connectorId")],
            &["environmentId", "connectorId", "vmId", "vmName", "type", "status", "lastSyncedAt", "startedAt", "stoppedAt"])
            .string("entitlementType", "WINDOWS_SERVER"),
    }?;
    defer {
        GetAccountSettings => Review::Summary("Returns the configured EVS settings for your Amazon Web Services account in the specified Amazon Web Services Region."),
        GetVersions => Review::Summary("Returns information about VCF versions, ESX versions and EC2 instance types provided by Amazon EVS."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    AssociateEipToVlan, CreateEntitlement, CreateEnvironment, CreateEnvironmentConnector,
    CreateEnvironmentHost, DeleteEntitlement, DeleteEnvironment, DeleteEnvironmentConnector,
    DeleteEnvironmentHost, DisassociateEipFromVlan, GetDepotUrl, GetEnvironment,
    ListTagsForResource, PutAccountSettings, TagResource, UntagResource, UpdateEnvironmentConnector,
}
