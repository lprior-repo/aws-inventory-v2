use super::rows::{BindingSpec, NEXT_LOWER, Row};

pub(super) const ROWS: &[Row] = plans! {
    ListDomainVerifications => "items", Arn("arn"), &["id", "arn", "domainName", "status"],
        tokens: NEXT_LOWER, page_size: Some(100), tags: Some("tags");
    ListListeners => "items", Arn("arn"), &["arn", "id", "name", "protocol", "port"], tokens: NEXT_LOWER,
        page_size: Some(100), bindings: &[BindingSpec::From("serviceIdentifier", "ListServices", "id")];
    ListResourceConfigurations => "items", Arn("arn"),
        &[
            "id", "name", "arn", "resourceGatewayId", "resourceConfigurationGroupId", "type", "status",
            "amazonManaged", "customDomainName", "domainVerificationId", "groupDomain",
        ], tokens: NEXT_LOWER, page_size: Some(100);
    ListResourceEndpointAssociations => "items", Arn("arn"),
        &[
            "id", "arn", "resourceConfigurationId", "resourceConfigurationArn",
            "resourceConfigurationName", "vpcEndpointId", "vpcEndpointOwner", "createdBy",
        ], tokens: NEXT_LOWER, page_size: Some(100),
        bindings: &[BindingSpec::From("resourceConfigurationIdentifier", "ListResourceConfigurations", "id")];
    ListResourceGateways => "items", Arn("arn"),
        &[
            "name", "id", "arn", "status", "vpcIdentifier", "ipAddressType", "ipv4AddressesPerEni",
            "resourceConfigDnsResolution",
        ], tokens: NEXT_LOWER, page_size: Some(100);
    ListServiceNetworkResourceAssociations => "items", Arn("arn"),
        &[
            "id", "arn", "status", "createdBy", "resourceConfigurationId", "resourceConfigurationArn",
            "resourceConfigurationName", "serviceNetworkId", "serviceNetworkArn", "serviceNetworkName",
            "isManagedAssociation", "failureCode", "privateDnsEnabled",
        ], tokens: NEXT_LOWER, page_size: Some(100);
    ListServiceNetworks => "items", Arn("arn"),
        &[
            "id", "name", "arn", "numberOfAssociatedVPCs", "numberOfAssociatedServices",
            "numberOfAssociatedResourceConfigurations",
        ], tokens: NEXT_LOWER, page_size: Some(100);
    ListServiceNetworkServiceAssociations => "items", Arn("arn"),
        &[
            "id", "status", "arn", "createdBy", "serviceId", "serviceName", "serviceArn",
            "serviceNetworkId", "serviceNetworkName", "serviceNetworkArn", "customDomainName",
        ], tokens: NEXT_LOWER, page_size: Some(100),
        bindings: &[BindingSpec::From("serviceNetworkIdentifier", "ListServiceNetworks", "id")];
    ListServiceNetworkVpcAssociations => "items", Arn("arn"),
        &[
            "id", "arn", "status", "createdBy", "serviceNetworkId", "serviceNetworkName",
            "serviceNetworkArn", "privateDnsEnabled", "vpcId",
        ], tokens: NEXT_LOWER, page_size: Some(100),
        bindings: &[BindingSpec::From("serviceNetworkIdentifier", "ListServiceNetworks", "id")];
    ListServiceNetworkVpcEndpointAssociations => "items", Key(&["serviceNetworkArn", "id"]),
        &["vpcEndpointId", "vpcId", "vpcEndpointOwnerId", "id", "state", "serviceNetworkArn"],
        tokens: NEXT_LOWER, page_size: Some(100),
        bindings: &[BindingSpec::From("serviceNetworkIdentifier", "ListServiceNetworks", "id")];
    ListServices => "items", Arn("arn"), &["id", "name", "arn", "customDomainName", "status"],
        tokens: NEXT_LOWER, page_size: Some(100);
    ListTargetGroups => "items", Arn("arn"),
        &[
            "id", "arn", "name", "type", "port", "protocol", "ipAddressType", "vpcIdentifier", "status",
            "lambdaEventStructureVersion",
        ], tokens: NEXT_LOWER, page_size: Some(100);
};
