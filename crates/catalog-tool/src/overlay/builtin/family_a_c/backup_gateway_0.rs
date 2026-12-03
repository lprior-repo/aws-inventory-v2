use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetGateway",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("GatewayArn")?,
                    Binding::From {
                        operation: name("ListGateways")?,
                        path: path("GatewayArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("GatewayArn")?],
                ..super::regional_arn("Gateway", "GatewayArn", None)?
            },
        ),
        (
            "GetHypervisor",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("HypervisorArn")?,
                    Binding::From {
                        operation: name("ListHypervisors")?,
                        path: path("HypervisorArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("HypervisorArn")?],
                ..super::regional_arn("Hypervisor", "HypervisorArn", None)?
            },
        ),
        (
            "GetVirtualMachine",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ResourceArn")?,
                    Binding::From {
                        operation: name("ListVirtualMachines")?,
                        path: path("ResourceArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ResourceArn")?],
                ..super::regional_arn("VirtualMachine", "ResourceArn", None)?
            },
        ),
        (
            "ListGateways",
            OperationOverlay {
                queryable: vec![path("GatewayArn")?],
                ..super::regional_arn("Gateways", "GatewayArn", Some(("NextToken", "NextToken")))?
            },
        ),
        (
            "ListHypervisors",
            OperationOverlay {
                queryable: vec![path("HypervisorArn")?],
                ..super::regional_arn(
                    "Hypervisors",
                    "HypervisorArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "ListVirtualMachines",
        OperationOverlay {
            queryable: vec![path("ResourceArn")?],
            ..super::regional_arn(
                "VirtualMachines",
                "ResourceArn",
                Some(("NextToken", "NextToken")),
            )?
        },
    )])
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
