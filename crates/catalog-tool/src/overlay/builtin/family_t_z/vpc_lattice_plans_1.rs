use super::{bind, path, paths, regional_arn};
use crate::overlay::{NameError, OperationOverlay};

type Get = (
    &'static str,
    &'static [&'static str],
    (&'static str, &'static str),
    bool,
);

pub(super) fn operations()
-> impl Iterator<Item = Result<(&'static str, OperationOverlay), NameError>> {
    let plans: [Get; 9] = [
        (
            "GetDomainVerification",
            &["id", "arn", "domainName", "status"],
            ("domainVerificationIdentifier", "ListDomainVerifications"),
            true,
        ),
        (
            "GetResourceConfiguration",
            &[
                "id",
                "name",
                "arn",
                "resourceGatewayId",
                "resourceConfigurationGroupId",
                "type",
                "allowAssociationToShareableServiceNetwork",
                "protocol",
                "customDomainName",
                "status",
                "amazonManaged",
                "failureReason",
                "domainVerificationId",
                "domainVerificationArn",
                "domainVerificationStatus",
                "groupDomain",
            ],
            (
                "resourceConfigurationIdentifier",
                "ListResourceConfigurations",
            ),
            false,
        ),
        (
            "GetResourceGateway",
            &[
                "name",
                "id",
                "arn",
                "status",
                "vpcId",
                "serviceManaged",
                "managedBy",
                "ipAddressType",
                "ipv4AddressesPerEni",
                "resourceConfigDnsResolution",
            ],
            ("resourceGatewayIdentifier", "ListResourceGateways"),
            false,
        ),
        (
            "GetService",
            &[
                "id",
                "name",
                "arn",
                "customDomainName",
                "certificateArn",
                "status",
                "authType",
                "idleTimeoutSeconds",
                "failureCode",
                "failureMessage",
            ],
            ("serviceIdentifier", "ListServices"),
            false,
        ),
        (
            "GetServiceNetwork",
            &[
                "id",
                "name",
                "arn",
                "authType",
                "numberOfAssociatedVPCs",
                "numberOfAssociatedServices",
            ],
            ("serviceNetworkIdentifier", "ListServiceNetworks"),
            false,
        ),
        (
            "GetServiceNetworkResourceAssociation",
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
                "failureReason",
                "failureCode",
                "privateDnsEnabled",
                "isManagedAssociation",
                "domainVerificationStatus",
            ],
            (
                "serviceNetworkResourceAssociationIdentifier",
                "ListServiceNetworkResourceAssociations",
            ),
            false,
        ),
        (
            "GetServiceNetworkServiceAssociation",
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
                "failureMessage",
                "failureCode",
            ],
            (
                "serviceNetworkServiceAssociationIdentifier",
                "ListServiceNetworkServiceAssociations",
            ),
            false,
        ),
        (
            "GetServiceNetworkVpcAssociation",
            &[
                "id",
                "status",
                "arn",
                "createdBy",
                "serviceNetworkId",
                "serviceNetworkName",
                "serviceNetworkArn",
                "vpcId",
                "privateDnsEnabled",
                "failureMessage",
                "failureCode",
            ],
            (
                "serviceNetworkVpcAssociationIdentifier",
                "ListServiceNetworkVpcAssociations",
            ),
            false,
        ),
        (
            "GetTargetGroup",
            &[
                "id",
                "arn",
                "name",
                "type",
                "status",
                "failureMessage",
                "failureCode",
            ],
            ("targetGroupIdentifier", "ListTargetGroups"),
            false,
        ),
    ];
    plans
        .into_iter()
        .map(|(name, fields, (parameter, parent), tags)| {
            let mut operation = regional_arn("$", "arn")?;
            operation.queryable = paths(fields)?;
            if tags {
                operation.tags = Some(path("tags")?);
            }
            bind(&mut operation, parameter, parent, "id")?;
            Ok((name, operation))
        })
}
