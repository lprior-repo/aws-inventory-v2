use super::{bind, inventory, path, paths, token};
use crate::overlay::{Identity, NameError, OperationOverlay, Scope};

enum ListIdentity {
    Arn,
    CompositeEndpoint,
}

type List = (
    &'static str,
    &'static [&'static str],
    ListIdentity,
    Option<(&'static str, &'static str)>,
    bool,
);

pub(super) fn operations()
-> impl Iterator<Item = Result<(&'static str, OperationOverlay), NameError>> {
    let plans: [List; 12] = [
        (
            "ListDomainVerifications",
            &["id", "arn", "domainName", "status"],
            ListIdentity::Arn,
            None,
            true,
        ),
        (
            "ListListeners",
            &["arn", "id", "name", "protocol", "port"],
            ListIdentity::Arn,
            Some(("serviceIdentifier", "ListServices")),
            false,
        ),
        (
            "ListResourceConfigurations",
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
            ListIdentity::Arn,
            None,
            false,
        ),
        (
            "ListResourceEndpointAssociations",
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
            ListIdentity::Arn,
            Some((
                "resourceConfigurationIdentifier",
                "ListResourceConfigurations",
            )),
            false,
        ),
        (
            "ListResourceGateways",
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
            ListIdentity::Arn,
            None,
            false,
        ),
        (
            "ListServiceNetworkResourceAssociations",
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
            ListIdentity::Arn,
            None,
            false,
        ),
        (
            "ListServiceNetworks",
            &[
                "id",
                "name",
                "arn",
                "numberOfAssociatedVPCs",
                "numberOfAssociatedServices",
                "numberOfAssociatedResourceConfigurations",
            ],
            ListIdentity::Arn,
            None,
            false,
        ),
        (
            "ListServiceNetworkServiceAssociations",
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
            ListIdentity::Arn,
            Some(("serviceNetworkIdentifier", "ListServiceNetworks")),
            false,
        ),
        (
            "ListServiceNetworkVpcAssociations",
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
            ListIdentity::Arn,
            Some(("serviceNetworkIdentifier", "ListServiceNetworks")),
            false,
        ),
        (
            "ListServiceNetworkVpcEndpointAssociations",
            &[
                "vpcEndpointId",
                "vpcId",
                "vpcEndpointOwnerId",
                "id",
                "state",
                "serviceNetworkArn",
            ],
            ListIdentity::CompositeEndpoint,
            Some(("serviceNetworkIdentifier", "ListServiceNetworks")),
            false,
        ),
        (
            "ListServices",
            &["id", "name", "arn", "customDomainName", "status"],
            ListIdentity::Arn,
            None,
            false,
        ),
        (
            "ListTargetGroups",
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
            ListIdentity::Arn,
            None,
            false,
        ),
    ];
    plans
        .into_iter()
        .map(|(name, fields, identity, binding, tags)| {
            let identity = match identity {
                ListIdentity::Arn => Identity::Arn(path("arn")?),
                ListIdentity::CompositeEndpoint => {
                    Identity::Key(paths(&["serviceNetworkArn", "id"])?)
                }
            };
            let mut operation = inventory(
                "items",
                identity,
                token("nextToken", "nextToken")?,
                Scope::Region,
            )?;
            operation.queryable = paths(fields)?;
            if tags {
                operation.tags = Some(path("tags")?);
            }
            operation.page_size = Some(100);
            if let Some((parameter, parent)) = binding {
                bind(&mut operation, parameter, parent, "id")?;
            }
            Ok((name, operation))
        })
}
