use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetAccessSource",
            "Required selectors accessSourceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members arn, cidr, createdAt, id, ipAddressType, name, dnsViewId, protocol, status, updatedAt. Pinned purpose: Retrieves information about an access source. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwise work with Route ",
        ),
        (
            "GetAccessToken",
            "Required selectors accessTokenId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members id, arn, clientToken, createdAt, dnsViewId, expiresAt, globalResolverId, name, status, updatedAt, value. Pinned purpose: Retrieves information about an access token. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwise work with Route 5",
        ),
        (
            "GetDNSView",
            "Required selectors dnsViewId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members id, arn, clientToken, dnssecValidation, ednsClientSubnet, firewallRulesFailOpen, name, description, globalResolverId, createdAt, updatedAt, status. Pinned purpose: Retrieves information about a DNS view. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwise work with Route 53 Glo",
        ),
        (
            "GetFirewallDomainList",
            "Required selectors firewallDomainListId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members arn, globalResolverId, clientToken, createdAt, description, domainCount, id, name, status, statusMessage, updatedAt. Pinned purpose: Retrieves information about a firewall domain list. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwise work with ",
        ),
        (
            "GetFirewallRule",
            "Required selectors firewallRuleId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members action, blockOverrideDnsType, blockOverrideDomain, blockOverrideTtl, blockResponse, confidenceThreshold, createdAt, description, dnsAdvancedProtection, firewallDomainListId, id, name, priority, dnsViewId, queryType, status, updatedAt. Pinned purpose: Retrieves information about a DNS firewall rule. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwise work with Rou",
        ),
        (
            "GetGlobalResolver",
            "Required selectors globalResolverId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members id, arn, clientToken, dnsName, observabilityRegion, name, description, regions, createdAt, updatedAt, status, ipv4Addresses, ipv6Addresses, ipAddressType. Pinned purpose: Retrieves information about a Route 53 Global Resolver instance. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwi",
        ),
        (
            "GetHostedZoneAssociation",
            "Required selectors hostedZoneAssociationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members id, resourceArn, hostedZoneId, hostedZoneName, name, createdAt, updatedAt, status. Pinned purpose: Retrieves information about a hosted zone association. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwise work wi",
        ),
        (
            "GetManagedFirewallDomainList",
            "Required selectors managedFirewallDomainListId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members description, id, name, managedListType. Pinned purpose: Retrieves information about an Amazon Web Services-managed firewall domain list. Managed domain lists contain domains associated with malicious activity, content categories, or specific threats. Route 53 Global Resolver is a global service that suppo",
        ),
        (
            "ListAccessTokens",
            "Required selectors dnsViewId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, accessTokens. Pinned purpose: Lists all access tokens for a DNS view with pagination support. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwis",
        ),
        (
            "ListFirewallDomains",
            "Required selectors firewallDomainListId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, domains. Pinned purpose: Lists all the domains in DNS Firewall domain list you have created. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or othe",
        ),
        (
            "ListManagedFirewallDomainLists",
            "Required selectors managedFirewallDomainListType are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, managedFirewallDomainLists. Pinned purpose: Returns a paginated list of the Amazon Web Services Managed DNS Lists and the categories for DNS Firewall. The categories are either THREAT or CONTENT . Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Servi",
        ),
        (
            "ListSharedDNSViews",
            "Shared DNS views are owned by another account and require fixed us-east-2 routing. Cannot relabel each foreign DNS view as a caller-owned regional resource.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags associated with a Route 53 Global Resolver resource. Route 53 Global Resolver is a global service that supports resolvers in multiple Amazon Web Services Regions but you must specify the US East (Ohio) Region to create, update, or otherwise work with Route 53 Global Resolver resources",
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
