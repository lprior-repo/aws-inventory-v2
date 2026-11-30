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
                ..read(
                    "Gateway",
                    Identity::Arn(path("GatewayArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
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
                ..read(
                    "Hypervisor",
                    Identity::Arn(path("HypervisorArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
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
                ..read(
                    "VirtualMachine",
                    Identity::Arn(path("ResourceArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListGateways",
            OperationOverlay {
                queryable: vec![path("GatewayArn")?],
                ..read(
                    "Gateways",
                    Identity::Arn(path("GatewayArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListHypervisors",
            OperationOverlay {
                queryable: vec![path("HypervisorArn")?],
                ..read(
                    "Hypervisors",
                    Identity::Arn(path("HypervisorArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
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
            ..read(
                "VirtualMachines",
                Identity::Arn(path("ResourceArn")?),
                Scope::Region,
                token("NextToken", "NextToken")?,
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
