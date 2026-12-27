use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::arn(
        "ListDomainVerifications",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &["id", "arn", "domainName", "status"],
    )
    .page(100)
    .tags("tags"),
    Row::arn(
        "ListListeners",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name", "protocol", "port"],
    )
    .page(100)
    .bind(&[BindingSpec::From("serviceIdentifier", "ListServices", "id")]),
    Row::arn(
        "ListResourceConfigurations",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &[
            "id",
            "name",
            "arn",
            "resourceGatewayId",
            "resourceConfigurationGroupId",
            "type",
            "status",
            "amazonManaged",
            "customDomainName",
            "domainVerificationId",
            "groupDomain",
        ],
    )
    .page(100),
    Row::arn(
        "ListResourceEndpointAssociations",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &[
            "id",
            "arn",
            "resourceConfigurationId",
            "resourceConfigurationArn",
            "resourceConfigurationName",
            "vpcEndpointId",
            "vpcEndpointOwner",
            "createdBy",
        ],
    )
    .page(100)
    .bind(&[BindingSpec::From(
        "resourceConfigurationIdentifier",
        "ListResourceConfigurations",
        "id",
    )]),
    Row::arn(
        "ListResourceGateways",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &[
            "name",
            "id",
            "arn",
            "status",
            "vpcIdentifier",
            "ipAddressType",
            "ipv4AddressesPerEni",
            "resourceConfigDnsResolution",
        ],
    )
    .page(100),
    Row::arn(
        "ListServiceNetworkResourceAssociations",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &[
            "id",
            "arn",
            "status",
            "createdBy",
            "resourceConfigurationId",
            "resourceConfigurationArn",
            "resourceConfigurationName",
            "serviceNetworkId",
            "serviceNetworkArn",
            "serviceNetworkName",
            "isManagedAssociation",
            "failureCode",
            "privateDnsEnabled",
        ],
    )
    .page(100),
    Row::arn(
        "ListServiceNetworks",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &[
            "id",
            "name",
            "arn",
            "numberOfAssociatedVPCs",
            "numberOfAssociatedServices",
            "numberOfAssociatedResourceConfigurations",
        ],
    )
    .page(100),
    Row::arn(
        "ListServiceNetworkServiceAssociations",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &[
            "id",
            "status",
            "arn",
            "createdBy",
            "serviceId",
            "serviceName",
            "serviceArn",
            "serviceNetworkId",
            "serviceNetworkName",
            "serviceNetworkArn",
            "customDomainName",
        ],
    )
    .page(100)
    .bind(&[BindingSpec::From(
        "serviceNetworkIdentifier",
        "ListServiceNetworks",
        "id",
    )]),
    Row::arn(
        "ListServiceNetworkVpcAssociations",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &[
            "id",
            "arn",
            "status",
            "createdBy",
            "serviceNetworkId",
            "serviceNetworkName",
            "serviceNetworkArn",
            "privateDnsEnabled",
            "vpcId",
        ],
    )
    .page(100)
    .bind(&[BindingSpec::From(
        "serviceNetworkIdentifier",
        "ListServiceNetworks",
        "id",
    )]),
    Row::key(
        "ListServiceNetworkVpcEndpointAssociations",
        "items",
        &["serviceNetworkArn", "id"],
        Some(("nextToken", "nextToken")),
        &[
            "vpcEndpointId",
            "vpcId",
            "vpcEndpointOwnerId",
            "id",
            "state",
            "serviceNetworkArn",
        ],
    )
    .page(100)
    .bind(&[BindingSpec::From(
        "serviceNetworkIdentifier",
        "ListServiceNetworks",
        "id",
    )]),
    Row::arn(
        "ListServices",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &["id", "name", "arn", "customDomainName", "status"],
    )
    .page(100),
    Row::arn(
        "ListTargetGroups",
        "items",
        "arn",
        Some(("nextToken", "nextToken")),
        &[
            "id",
            "arn",
            "name",
            "type",
            "port",
            "protocol",
            "ipAddressType",
            "vpcIdentifier",
            "status",
            "lambdaEventStructureVersion",
        ],
    )
    .page(100),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
