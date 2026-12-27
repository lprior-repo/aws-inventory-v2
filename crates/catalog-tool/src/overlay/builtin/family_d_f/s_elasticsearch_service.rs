use super::support::{inventory_rows, kkey, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elasticsearch-service",
        inventory_rows! {
            "ListDomainNames" => listed("DomainNames", kkey(&["DomainName"]), page(),
                &["DomainName", "EngineType"]).string("EngineType", "Elasticsearch"),
            "ListVpcEndpoints" => listed("VpcEndpointSummaryList", kkey(&["VpcEndpointId"]),
                tok2("NextToken", "NextToken"), &["VpcEndpointId", "Status"]),
            "DescribeInboundCrossClusterSearchConnections" => listed("CrossClusterSearchConnections",
                kkey(&["CrossClusterSearchConnectionId"]), tok2("NextToken", "NextToken"),
                &["CrossClusterSearchConnectionId"]),
            "DescribeOutboundCrossClusterSearchConnections" => listed("CrossClusterSearchConnections",
                kkey(&["CrossClusterSearchConnectionId"]), tok2("NextToken", "NextToken"),
                &["CrossClusterSearchConnectionId"]),
            "DescribePackages" => listed("PackageDetailsList", kkey(&["PackageID"]),
                tok2("NextToken", "NextToken"), &["PackageID", "PackageName", "PackageType", "PackageStatus"]),
            "DescribeReservedElasticsearchInstances" => listed("ReservedElasticsearchInstances",
                kkey(&["ReservedElasticsearchInstanceId"]), tok2("NextToken", "NextToken"),
                &["ReservedElasticsearchInstanceId", "ReservationName", "State"]),
        }?,
        &[super::s_elasticsearch_service_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    AcceptInboundCrossClusterSearchConnection, AddTags, AssociatePackage,
    AuthorizeVpcEndpointAccess, CancelDomainConfigChange, CancelElasticsearchServiceSoftwareUpdate,
    CreateElasticsearchDomain, CreateOutboundCrossClusterSearchConnection, CreatePackage,
    CreateVpcEndpoint, DeleteElasticsearchDomain, DeleteInboundCrossClusterSearchConnection,
    DeleteOutboundCrossClusterSearchConnection, DeletePackage, DeleteVpcEndpoint,
    DescribeDomainAutoTunes, DescribeDomainChangeProgress, DescribeElasticsearchDomain,
    DescribeElasticsearchDomainConfig, DescribeElasticsearchDomains,
    DescribeElasticsearchInstanceTypeLimits, DescribeVpcEndpoints, DissociatePackage,
    GetPackageVersionHistory, GetUpgradeHistory, GetUpgradeStatus, ListDomainsForPackage,
    ListElasticsearchInstanceTypes, ListPackagesForDomain, ListTags, ListVpcEndpointAccess,
    ListVpcEndpointsForDomain, PurchaseReservedElasticsearchInstanceOffering,
    RejectInboundCrossClusterSearchConnection, RemoveTags, RevokeVpcEndpointAccess,
    StartElasticsearchServiceSoftwareUpdate, UpdateClone, UpdateElasticsearchDomainConfig,
    UpdatePackage, UpdateVpcEndpoint, UpgradeElasticsearchDomain,
}
