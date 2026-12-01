use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetCertificateAssociation",
            "Required selectors gatewayId, acmCertificateArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, acmCertificateArn, status, associatedAt, updatedAt. Pinned purpose: Retrieves the details of a certificate association with a responder gateway.",
        ),
        (
            "GetInboundExternalLink",
            "Required selectors gatewayId, linkId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, linkId, status, domainName, flowModules, pendingFlowModules, attributes, createdAt, updatedAt, tags, logSettings, connectivityType. Pinned purpose: Retrieves information about an inbound external link.",
        ),
        (
            "GetLink",
            "Required selectors gatewayId, linkId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, peerGatewayId, status, createdAt, updatedAt, direction, flowModules, pendingFlowModules, attributes, logSettings, connectivityType, linkId, tags, httpResponderAllowed, timeoutInMillis. Pinned purpose: Retrieves information about a link between gateways. Returns detailed information about the link configuration, status, and associated gateways.",
        ),
        (
            "GetLinkRoutingRule",
            "Required selectors gatewayId, linkId, ruleId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, linkId, ruleId, priority, conditions, status, createdAt, updatedAt, tags. Pinned purpose: Retrieves the details of a routing rule for a link.",
        ),
        (
            "GetOutboundExternalLink",
            "Required selectors gatewayId, linkId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members gatewayId, linkId, status, publicEndpoint, flowModules, pendingFlowModules, attributes, createdAt, updatedAt, tags, logSettings, connectivityType. Pinned purpose: Retrieves information about an outbound external link.",
        ),
        (
            "GetRequesterGateway",
            "Required selectors gatewayId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members status, domainName, description, createdAt, updatedAt, vpcId, subnetIds, securityGroupIds, gatewayId, tags, activeLinksCount, totalLinksCount. Pinned purpose: Retrieves information about a requester gateway.",
        ),
        (
            "GetResponderGateway",
            "Required selectors gatewayId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members vpcId, subnetIds, securityGroupIds, status, description, createdAt, updatedAt, domainName, port, protocol, listenerConfig, trustStoreConfiguration, managedEndpointConfiguration, gatewayId, tags, activeLinksCount, totalLinksCount, linksRequestedCount, gatewayType, externalInboundEndpoint, clientRoutingPolicy. Pinned purpose: Retrieves information about a responder gateway.",
        ),
        (
            "ListCertificateAssociations",
            "Required selectors gatewayId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members certificateAssociations, nextToken. Pinned purpose: Lists the certificate associations for a responder gateway.",
        ),
        (
            "ListLinkRoutingRules",
            "Required selectors gatewayId, linkId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members rules, nextToken. Pinned purpose: Lists the routing rules for a link.",
        ),
        (
            "ListLinks",
            "Required selectors gatewayId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members links, nextToken. Pinned purpose: Lists links associated with gateways. Returns a list of all links for the specified gateways, including their status and configuration details.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists tags for a resource.",
        ),
        (
            "GetAvailableModule",
            "Requires a module identifier; no reviewed account-wide module identity or inventory binding is available.",
        ),
        (
            "GetAvailableModuleVersion",
            "Requires module and version identifiers; no reviewed module-version inventory binding is available.",
        ),
        (
            "GetUpdate",
            "Requires gateway and update identifiers; no reviewed inventory enumeration provides the complete request binding.",
        ),
        (
            "ListAvailableModuleVersions",
            "Requires a module identifier; no reviewed module inventory binding is available.",
        ),
        (
            "ListAvailableModules",
            "Returns module reference data without a resource identity; no inventory policy is approved.",
        ),
        (
            "ListUpdates",
            "Requires a gateway identifier and returns update history; no reviewed gateway inventory binding is available.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AcceptLink",
            "AssociateCertificate",
            "CreateInboundExternalLink",
            "CreateLink",
            "CreateLinkRoutingRule",
            "CreateOutboundExternalLink",
            "CreateRequesterGateway",
            "CreateResponderGateway",
            "DeleteInboundExternalLink",
            "DeleteLink",
            "DeleteLinkRoutingRule",
            "DeleteOutboundExternalLink",
            "DeleteRequesterGateway",
            "DeleteResponderGateway",
            "DisassociateCertificate",
            "RejectLink",
            "TagResource",
            "UntagResource",
            "UpdateLink",
            "UpdateLinkModuleFlow",
            "UpdateLinkRoutingRule",
            "UpdateRequesterGateway",
            "UpdateResponderGateway",
            "PutLinkFlows",
        ],
    )],
};
