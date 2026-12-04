use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetAccessSource",
            "Required selectors accessSourceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members arn, cidr, createdAt, id, ipAddressType, name, dnsViewId, protocol, status, updatedAt. Pinned purpose: Retrieves information about an access source. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwise work with Route ",
        ),
        (
            "GetGlobalResolver",
            "Required selectors globalResolverId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members id, arn, clientToken, dnsName, observabilityRegion, name, description, regions, createdAt, updatedAt, status, ipv4Addresses, ipv6Addresses, ipAddressType. Pinned purpose: Retrieves information about a Route 53 Global Resolver instance. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwi",
        ),
        (
            "ListSharedDNSViews",
            "Shared DNS views are owned by another account and require fixed us-east-2 routing. Cannot relabel each foreign DNS view as a caller-owned regional resource.",
        ),
        (
            "GetCoreNetworkEndpoint",
            "Requires a core-network endpoint identifier not produced by a reviewed global resolver inventory root.",
        ),
        (
            "ListCoreNetworkEndpoints",
            "Requires a reviewed global network identity and complete endpoint-enumeration contract; none is available.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AssociateHostedZone",
            "BatchCreateFirewallRule",
            "BatchDeleteFirewallRule",
            "BatchUpdateFirewallRule",
            "CreateAccessSource",
            "CreateAccessToken",
            "CreateDNSView",
            "CreateFirewallDomainList",
            "CreateFirewallRule",
            "CreateGlobalResolver",
            "DeleteAccessSource",
            "DeleteAccessToken",
            "DeleteDNSView",
            "DeleteFirewallDomainList",
            "DeleteFirewallRule",
            "DeleteGlobalResolver",
            "DisableDNSView",
            "DisassociateHostedZone",
            "EnableDNSView",
            "ImportFirewallDomains",
            "TagResource",
            "UntagResource",
            "UpdateAccessSource",
            "UpdateAccessToken",
            "UpdateDNSView",
            "UpdateFirewallDomains",
            "UpdateFirewallRule",
            "UpdateGlobalResolver",
            "UpdateHostedZoneAssociation",
            "CreateCoreNetworkEndpoint",
            "DeleteCoreNetworkEndpoint",
            "UpdateCoreNetworkEndpoint",
        ],
    )],
};
