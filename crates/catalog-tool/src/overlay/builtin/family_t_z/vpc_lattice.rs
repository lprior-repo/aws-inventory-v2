use super::rows::{BindingSpec, NEXT_LOWER, Row};

const ROWS: &[Row] = plans! {
    GetDomainVerification => "$", Arn("arn"), &["id", "arn", "domainName", "status"], tags: Some("tags"),
        bindings: &[BindingSpec::From("domainVerificationIdentifier", "ListDomainVerifications", "id")];
    GetResourceConfiguration => "$", Arn("arn"),
        &[
            "id", "name", "arn", "resourceGatewayId", "resourceConfigurationGroupId", "type",
            "allowAssociationToShareableServiceNetwork", "protocol", "customDomainName", "status",
            "amazonManaged", "failureReason", "domainVerificationId", "domainVerificationArn",
            "domainVerificationStatus", "groupDomain",
        ],
        bindings: &[BindingSpec::From("resourceConfigurationIdentifier", "ListResourceConfigurations", "id")];
    GetResourceGateway => "$", Arn("arn"),
        &[
            "name", "id", "arn", "status", "vpcId", "serviceManaged", "managedBy", "ipAddressType",
            "ipv4AddressesPerEni", "resourceConfigDnsResolution",
        ], bindings: &[BindingSpec::From("resourceGatewayIdentifier", "ListResourceGateways", "id")];
    GetService => "$", Arn("arn"),
        &[
            "id", "name", "arn", "customDomainName", "certificateArn", "status", "authType",
            "idleTimeoutSeconds", "failureCode", "failureMessage",
        ], bindings: &[BindingSpec::From("serviceIdentifier", "ListServices", "id")];
    GetServiceNetwork => "$", Arn("arn"),
        &["id", "name", "arn", "authType", "numberOfAssociatedVPCs", "numberOfAssociatedServices"],
        bindings: &[BindingSpec::From("serviceNetworkIdentifier", "ListServiceNetworks", "id")];
    GetServiceNetworkResourceAssociation => "$", Arn("arn"),
        &[
            "id", "arn", "status", "createdBy", "resourceConfigurationId", "resourceConfigurationArn",
            "resourceConfigurationName", "serviceNetworkId", "serviceNetworkArn", "serviceNetworkName",
            "failureReason", "failureCode", "privateDnsEnabled", "isManagedAssociation",
            "domainVerificationStatus",
        ],
        bindings: &[BindingSpec::From("serviceNetworkResourceAssociationIdentifier", "ListServiceNetworkResourceAssociations", "id")];
    GetServiceNetworkServiceAssociation => "$", Arn("arn"),
        &[
            "id", "status", "arn", "createdBy", "serviceId", "serviceName", "serviceArn",
            "serviceNetworkId", "serviceNetworkName", "serviceNetworkArn", "customDomainName",
            "failureMessage", "failureCode",
        ],
        bindings: &[BindingSpec::From("serviceNetworkServiceAssociationIdentifier", "ListServiceNetworkServiceAssociations", "id")];
    GetServiceNetworkVpcAssociation => "$", Arn("arn"),
        &[
            "id", "status", "arn", "createdBy", "serviceNetworkId", "serviceNetworkName",
            "serviceNetworkArn", "vpcId", "privateDnsEnabled", "failureMessage", "failureCode",
        ],
        bindings: &[BindingSpec::From("serviceNetworkVpcAssociationIdentifier", "ListServiceNetworkVpcAssociations", "id")];
    GetTargetGroup => "$", Arn("arn"),
        &["id", "arn", "name", "type", "status", "failureMessage", "failureCode"],
        bindings: &[BindingSpec::From("targetGroupIdentifier", "ListTargetGroups", "id")];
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

reviewed_service! {
    "vpc-lattice", ROWS;
    Mutating => "BatchUpdateRule CreateAccessLogSubscription CreateListener CreateResourceConfiguration CreateResourceGateway CreateRule CreateService CreateServiceNetwork CreateServiceNetworkResourceAssociation CreateServiceNetworkServiceAssociation CreateServiceNetworkVpcAssociation CreateTargetGroup DeleteAccessLogSubscription DeleteAuthPolicy DeleteDomainVerification DeleteListener DeleteResourceConfiguration DeleteResourceEndpointAssociation DeleteResourceGateway DeleteResourcePolicy DeleteRule DeleteService DeleteServiceNetwork DeleteServiceNetworkResourceAssociation DeleteServiceNetworkServiceAssociation DeleteServiceNetworkVpcAssociation DeleteTargetGroup DeregisterTargets PutAuthPolicy PutResourcePolicy RegisterTargets StartDomainVerification TagResource UntagResource UpdateAccessLogSubscription UpdateListener UpdateResourceConfiguration UpdateResourceGateway UpdateRule UpdateService UpdateServiceNetwork UpdateServiceNetworkVpcAssociation UpdateTargetGroup";
    Missing("accessLogSubscriptionIdentifier") => "GetAccessLogSubscription";
    Missing("resourceIdentifier") => "GetAuthPolicy ListAccessLogSubscriptions";
    Missing("serviceIdentifier, listenerIdentifier") => "GetListener ListRules";
    Missing("resourceArn") => "GetResourcePolicy";
    Missing("serviceIdentifier, listenerIdentifier, ruleIdentifier") => "GetRule";
    TagOnly => "ListTagsForResource";
    Missing("targetGroupIdentifier") => "ListTargets";
}
