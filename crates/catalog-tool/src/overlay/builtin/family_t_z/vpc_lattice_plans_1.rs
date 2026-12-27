use super::rows::{BindingSpec, Row};

pub(super) const ROWS: &[Row] = plans! {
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
};
