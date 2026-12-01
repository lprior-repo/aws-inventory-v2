use super::policy;
use crate::overlay::{
    Identity, IdentityField, MemberPath, NameError, OperationName, Paginator, RequestRouting,
    Scope, ServiceOverlay, TagEndpoint, TagEndpointParent, TagEndpointRequest, TagEndpointSelector,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut approved = Vec::new();
    approved.extend(accelerator_rows()?);
    approved.extend(detail_rows()?);
    approved.extend(tag_byoip_rows()?);
    set_routing(&mut approved);
    policy::finish(
        "global-accelerator",
        approved,
        DEFERRED,
        "Cross-account resource listings describe other accounts' resources and remain deferred. ListCustomRoutingPortMappingsByDestination requires EndpointId and DestinationAddress; callable endpoint-group parents expose endpoint IDs but no destination-address value to bind. Account-scoped accelerator/listener/endpoint-group configuration remains approved through exact parent bindings.",
        &[(policy::DenyReason::Mutating, MUTATING)],
    )
}

fn accelerator_rows() -> Result<Vec<(&'static str, crate::overlay::OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListAccelerators",
            policy::query(
                policy::scope(
                    policy::enumerate(
                        "Accelerators",
                        policy::arn("AcceleratorArn")?,
                        Some(("NextToken", "NextToken")),
                    )?,
                    crate::overlay::Scope::Account,
                ),
                &["AcceleratorArn"],
            )?,
        ),
        (
            "ListCrossAccountAttachments",
            policy::query(
                policy::scope(
                    policy::enumerate(
                        "CrossAccountAttachments",
                        policy::arn("AttachmentArn")?,
                        Some(("NextToken", "NextToken")),
                    )?,
                    crate::overlay::Scope::Account,
                ),
                &["AttachmentArn"],
            )?,
        ),
        (
            "ListCustomRoutingAccelerators",
            policy::query(
                policy::scope(
                    policy::enumerate(
                        "Accelerators",
                        policy::arn("AcceleratorArn")?,
                        Some(("NextToken", "NextToken")),
                    )?,
                    crate::overlay::Scope::Account,
                ),
                &["AcceleratorArn"],
            )?,
        ),
    ])
}

fn detail_rows() -> Result<Vec<(&'static str, crate::overlay::OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeAccelerator",
            policy::query(
                policy::scope(
                    policy::bind(
                        policy::enumerate("Accelerator", policy::arn("AcceleratorArn")?, None)?,
                        "AcceleratorArn",
                        "ListAccelerators",
                        "AcceleratorArn",
                    )?,
                    crate::overlay::Scope::Account,
                ),
                &["AcceleratorArn"],
            )?,
        ),
        (
            "ListListeners",
            child(
                "Listeners",
                "ListenerArn",
                "AcceleratorArn",
                "ListAccelerators",
            )?,
        ),
        (
            "ListEndpointGroups",
            child(
                "EndpointGroups",
                "EndpointGroupArn",
                "ListenerArn",
                "ListListeners",
            )?,
        ),
        (
            "ListCustomRoutingListeners",
            child(
                "Listeners",
                "ListenerArn",
                "AcceleratorArn",
                "ListCustomRoutingAccelerators",
            )?,
        ),
        (
            "ListCustomRoutingEndpointGroups",
            child(
                "EndpointGroups",
                "EndpointGroupArn",
                "ListenerArn",
                "ListCustomRoutingListeners",
            )?,
        ),
        (
            "ListCustomRoutingPortMappings",
            policy::query(
                policy::scope(
                    policy::bind(
                        policy::enumerate(
                            "PortMappings",
                            port_mapping_identity()?,
                            Some(("NextToken", "NextToken")),
                        )?,
                        "AcceleratorArn",
                        "ListCustomRoutingAccelerators",
                        "AcceleratorArn",
                    )?,
                    Scope::Account,
                ),
                &[
                    "AcceleratorPort",
                    "EndpointGroupArn",
                    "EndpointId",
                    "DestinationSocketAddress.IpAddress",
                    "DestinationSocketAddress.Port",
                    "Protocols",
                    "DestinationTrafficState",
                ],
            )?,
        ),
    ])
}

fn tag_byoip_rows() -> Result<Vec<(&'static str, crate::overlay::OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListTagsForResource",
            TagEndpoint {
                parents: ["ListAccelerators", "ListCustomRoutingAccelerators"]
                    .into_iter()
                    .map(|operation| {
                        Ok(TagEndpointParent {
                            operation: OperationName::new(operation)?,
                            request: TagEndpointRequest::Member {
                                input: MemberPath::new("ResourceArn")?,
                                parent: MemberPath::new("AcceleratorArn")?,
                            },
                        })
                    })
                    .collect::<Result<_, NameError>>()?,
                selector: TagEndpointSelector::List {
                    path: MemberPath::new("Tags")?,
                    key: MemberPath::new("Key")?,
                    value: MemberPath::new("Value")?,
                },
            }
            .operation(Scope::Account, Paginator::None)?,
        ),
        (
            "ListByoipCidrs",
            policy::query(
                policy::scope(
                    policy::enumerate(
                        "ByoipCidrs",
                        policy::key("Cidr")?,
                        Some(("NextToken", "NextToken")),
                    )?,
                    crate::overlay::Scope::Account,
                ),
                &["Cidr"],
            )?,
        ),
    ])
}

fn set_routing(approved: &mut Vec<(&'static str, crate::overlay::OperationOverlay)>) {
    for (_, operation) in approved.iter_mut() {
        operation.routing = RequestRouting::FixedRegion {
            region: "us-west-2".to_owned(),
        };
    }
}

fn child(
    items: &str,
    identity: &str,
    input: &str,
    parent: &str,
) -> Result<crate::overlay::OperationOverlay, NameError> {
    policy::query(
        policy::scope(
            policy::bind(
                policy::enumerate(
                    items,
                    policy::arn(identity)?,
                    Some(("NextToken", "NextToken")),
                )?,
                input,
                parent,
                input,
            )?,
            Scope::Account,
        ),
        &[identity],
    )
}
fn port_mapping_identity() -> Result<Identity, NameError> {
    Ok(Identity::CorrelatedKey(vec![
        IdentityField::Request(MemberPath::new("AcceleratorArn")?),
        IdentityField::Selected(MemberPath::new("EndpointId")?),
        IdentityField::Selected(MemberPath::new("DestinationSocketAddress.Port")?),
    ]))
}

const DEFERRED: &[&str] = &[
    "DescribeAcceleratorAttributes",
    "DescribeCrossAccountAttachment",
    "DescribeCustomRoutingAccelerator",
    "DescribeCustomRoutingAcceleratorAttributes",
    "DescribeCustomRoutingEndpointGroup",
    "DescribeCustomRoutingListener",
    "DescribeEndpointGroup",
    "DescribeListener",
    "ListCrossAccountResourceAccounts",
    "ListCrossAccountResources",
    "ListCustomRoutingPortMappingsByDestination",
];

const MUTATING: &[&str] = &[
    "AddCustomRoutingEndpoints",
    "AddEndpoints",
    "AdvertiseByoipCidr",
    "AllowCustomRoutingTraffic",
    "CreateAccelerator",
    "CreateCrossAccountAttachment",
    "CreateCustomRoutingAccelerator",
    "CreateCustomRoutingEndpointGroup",
    "CreateCustomRoutingListener",
    "CreateEndpointGroup",
    "CreateListener",
    "DeleteAccelerator",
    "DeleteCrossAccountAttachment",
    "DeleteCustomRoutingAccelerator",
    "DeleteCustomRoutingEndpointGroup",
    "DeleteCustomRoutingListener",
    "DeleteEndpointGroup",
    "DeleteListener",
    "DenyCustomRoutingTraffic",
    "DeprovisionByoipCidr",
    "ProvisionByoipCidr",
    "RemoveCustomRoutingEndpoints",
    "RemoveEndpoints",
    "TagResource",
    "UntagResource",
    "UpdateAccelerator",
    "UpdateAcceleratorAttributes",
    "UpdateCrossAccountAttachment",
    "UpdateCustomRoutingAccelerator",
    "UpdateCustomRoutingAcceleratorAttributes",
    "UpdateCustomRoutingListener",
    "UpdateEndpointGroup",
    "UpdateListener",
    "WithdrawByoipCidr",
];
