use super::support::{Review, inventory_rows, kkey, next_token, page};

service_policy! {
    "elasticsearch-service", inventory_rows! {
        "ListDomainNames" => listed("DomainNames", kkey(&["DomainName"]), page(),
            &["DomainName", "EngineType"]).string("EngineType", "Elasticsearch"),
        "ListVpcEndpoints" => listed("VpcEndpointSummaryList", kkey(&["VpcEndpointId"]),
            next_token(), &["VpcEndpointId", "Status"]),
        "DescribeInboundCrossClusterSearchConnections" => listed("CrossClusterSearchConnections",
            kkey(&["CrossClusterSearchConnectionId"]), next_token(),
            &["CrossClusterSearchConnectionId"]),
        "DescribeOutboundCrossClusterSearchConnections" => listed("CrossClusterSearchConnections",
            kkey(&["CrossClusterSearchConnectionId"]), next_token(),
            &["CrossClusterSearchConnectionId"]),
        "DescribePackages" => listed("PackageDetailsList", kkey(&["PackageID"]),
            next_token(), &["PackageID", "PackageName", "PackageType", "PackageStatus"]),
        "DescribeReservedElasticsearchInstances" => listed("ReservedElasticsearchInstances",
            kkey(&["ReservedElasticsearchInstanceId"]), next_token(),
            &["ReservedElasticsearchInstanceId", "ReservationName", "State"]),
    }?;
    defer {
        DeleteElasticsearchServiceRole => Review::Summary("Deletes the service-linked role that Elasticsearch Service uses to manage and maintain VPC domains."),
        DescribeReservedElasticsearchInstanceOfferings => Review::Summary("Lists available reserved Elasticsearch instance offerings."),
        GetCompatibleElasticsearchVersions => Review::Summary("Returns a list of upgrade compatible Elastisearch versions."),
        ListElasticsearchVersions => Review::Summary("List all supported Elasticsearch versions"),
    }
    model: MODEL_DEFERRALS;
}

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
