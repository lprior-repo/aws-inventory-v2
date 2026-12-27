use super::support::{entries, kkey, op, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elasticsearch-service",
        entries(&[
            op(
                "ListDomainNames",
                "DomainNames",
                kkey(&["DomainName"]),
                page(),
            )
            .query(&["DomainName", "EngineType"])
            .string("EngineType", "Elasticsearch"),
            op(
                "ListVpcEndpoints",
                "VpcEndpointSummaryList",
                kkey(&["VpcEndpointId"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["VpcEndpointId", "Status"]),
            op(
                "DescribeInboundCrossClusterSearchConnections",
                "CrossClusterSearchConnections",
                kkey(&["CrossClusterSearchConnectionId"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["CrossClusterSearchConnectionId"]),
            op(
                "DescribeOutboundCrossClusterSearchConnections",
                "CrossClusterSearchConnections",
                kkey(&["CrossClusterSearchConnectionId"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["CrossClusterSearchConnectionId"]),
            op(
                "DescribePackages",
                "PackageDetailsList",
                kkey(&["PackageID"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["PackageID", "PackageName", "PackageType", "PackageStatus"]),
            op(
                "DescribeReservedElasticsearchInstances",
                "ReservedElasticsearchInstances",
                kkey(&["ReservedElasticsearchInstanceId"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "ReservedElasticsearchInstanceId",
                "ReservationName",
                "State",
            ]),
        ])?,
        &[super::s_elasticsearch_service_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AcceptInboundCrossClusterSearchConnection",
    "AddTags",
    "AssociatePackage",
    "AuthorizeVpcEndpointAccess",
    "CancelDomainConfigChange",
    "CancelElasticsearchServiceSoftwareUpdate",
    "CreateElasticsearchDomain",
    "CreateOutboundCrossClusterSearchConnection",
    "CreatePackage",
    "CreateVpcEndpoint",
    "DeleteElasticsearchDomain",
    "DeleteInboundCrossClusterSearchConnection",
    "DeleteOutboundCrossClusterSearchConnection",
    "DeletePackage",
    "DeleteVpcEndpoint",
    "DescribeDomainAutoTunes",
    "DescribeDomainChangeProgress",
    "DescribeElasticsearchDomain",
    "DescribeElasticsearchDomainConfig",
    "DescribeElasticsearchDomains",
    "DescribeElasticsearchInstanceTypeLimits",
    "DescribeVpcEndpoints",
    "DissociatePackage",
    "GetPackageVersionHistory",
    "GetUpgradeHistory",
    "GetUpgradeStatus",
    "ListDomainsForPackage",
    "ListElasticsearchInstanceTypes",
    "ListPackagesForDomain",
    "ListTags",
    "ListVpcEndpointAccess",
    "ListVpcEndpointsForDomain",
    "PurchaseReservedElasticsearchInstanceOffering",
    "RejectInboundCrossClusterSearchConnection",
    "RemoveTags",
    "RevokeVpcEndpointAccess",
    "StartElasticsearchServiceSoftwareUpdate",
    "UpdateClone",
    "UpdateElasticsearchDomainConfig",
    "UpdatePackage",
    "UpdateVpcEndpoint",
    "UpgradeElasticsearchDomain",
];
