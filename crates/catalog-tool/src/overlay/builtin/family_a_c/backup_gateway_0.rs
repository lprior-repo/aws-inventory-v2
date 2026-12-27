use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetGateway",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("GatewayArn", "ListGateways", "GatewayArn")?,
                queryable: vec![path("GatewayArn")?],
                ..super::regional_arn("Gateway", "GatewayArn", None)?
            },
        ),
        (
            "GetHypervisor",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("HypervisorArn", "ListHypervisors", "HypervisorArn")?,
                queryable: vec![path("HypervisorArn")?],
                ..super::regional_arn("Hypervisor", "HypervisorArn", None)?
            },
        ),
        (
            "GetVirtualMachine",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("ResourceArn", "ListVirtualMachines", "ResourceArn")?,
                queryable: vec![path("ResourceArn")?],
                ..super::regional_arn("VirtualMachine", "ResourceArn", None)?
            },
        ),
        arn_listing("ListGateways", "Gateways", "GatewayArn", "NextToken")?,
        arn_listing(
            "ListHypervisors",
            "Hypervisors",
            "HypervisorArn",
            "NextToken",
        )?,
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![arn_listing(
        "ListVirtualMachines",
        "VirtualMachines",
        "ResourceArn",
        "NextToken",
    )?])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateGatewayToServer",
    "CreateGateway",
    "DeleteGateway",
    "DeleteHypervisor",
    "DisassociateGatewayFromServer",
    "GetBandwidthRateLimitSchedule",
    "GetHypervisorPropertyMappings",
    "ImportHypervisorConfiguration",
    "ListTagsForResource",
    "PutBandwidthRateLimitSchedule",
    "PutHypervisorPropertyMappings",
    "PutMaintenanceStartTime",
    "StartVirtualMachinesMetadataSync",
    "TagResource",
    "TestHypervisorConfiguration",
    "UntagResource",
    "UpdateGatewayInformation",
    "UpdateGatewaySoftwareNow",
    "UpdateHypervisor",
];
