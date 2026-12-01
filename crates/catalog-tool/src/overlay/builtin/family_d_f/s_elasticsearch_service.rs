use super::support::{inventory, key, queried, reviewed_with_model_deferrals, token};
use crate::overlay::{FixedValue, NameError, Paginator, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut domains = queried(
        inventory(
            "ListDomainNames",
            "DomainNames",
            key(&["DomainName"])?,
            Paginator::None,
        )?,
        &["DomainName", "EngineType"],
    )?;
    domains.1.fixed.insert(
        super::super::path("EngineType")?,
        FixedValue::String("Elasticsearch".to_owned()),
    );
    reviewed_with_model_deferrals(
        "elasticsearch-service",
        vec![
            domains,
            queried(
                inventory(
                    "ListVpcEndpoints",
                    "VpcEndpointSummaryList",
                    key(&["VpcEndpointId"])?,
                    token("NextToken", "NextToken")?,
                )?,
                &["VpcEndpointId", "Status"],
            )?,
            queried(
                inventory(
                    "DescribeInboundCrossClusterSearchConnections",
                    "CrossClusterSearchConnections",
                    key(&["CrossClusterSearchConnectionId"])?,
                    token("NextToken", "NextToken")?,
                )?,
                &["CrossClusterSearchConnectionId"],
            )?,
            queried(
                inventory(
                    "DescribeOutboundCrossClusterSearchConnections",
                    "CrossClusterSearchConnections",
                    key(&["CrossClusterSearchConnectionId"])?,
                    token("NextToken", "NextToken")?,
                )?,
                &["CrossClusterSearchConnectionId"],
            )?,
            queried(
                inventory(
                    "DescribePackages",
                    "PackageDetailsList",
                    key(&["PackageID"])?,
                    token("NextToken", "NextToken")?,
                )?,
                &["PackageID", "PackageName", "PackageType", "PackageStatus"],
            )?,
            queried(
                inventory(
                    "DescribeReservedElasticsearchInstances",
                    "ReservedElasticsearchInstances",
                    key(&["ReservedElasticsearchInstanceId"])?,
                    token("NextToken", "NextToken")?,
                )?,
                &[
                    "ReservedElasticsearchInstanceId",
                    "ReservationName",
                    "State",
                ],
            )?,
        ],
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
