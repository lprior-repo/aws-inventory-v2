use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("omics", "ListRunCaches", "AWS::Omics::RunCache"),
    operation(
        "omics",
        "ListConfigurations",
        "AWS::ApiOnly::OmicsConfiguration",
    ),
    operation(
        "opensearch",
        "ListDomainNames",
        "AWS::OpenSearchService::Domain",
    ),
    operation(
        "opensearch",
        "ListApplications",
        "AWS::OpenSearchService::Application",
    ),
    operation(
        "opensearch",
        "ListVpcEndpoints",
        "AWS::ApiOnly::OpenSearchDomainVpcEndpoint",
    ),
    operation(
        "opensearch",
        "ListDirectQueryDataSources",
        "AWS::ApiOnly::OpenSearchDirectQueryDataSource",
    ),
    operation(
        "opensearchserverless",
        "ListCollections",
        "AWS::OpenSearchServerless::Collection",
    ),
    operation(
        "opensearchserverless",
        "ListCollectionGroups",
        "AWS::OpenSearchServerless::CollectionGroup",
    ),
    operation(
        "opensearchserverless",
        "ListVpcEndpoints",
        "AWS::OpenSearchServerless::VpcEndpoint",
    ),
    operation("osis", "ListPipelines", "AWS::OSIS::Pipeline"),
    operation(
        "osis",
        "ListPipelineEndpoints",
        "AWS::OSIS::PipelineEndpoint",
    ),
    operation("outposts", "ListOutposts", "AWS::Outposts::Outpost"),
    operation("outposts", "ListSites", "AWS::Outposts::Site"),
    operation(
        "payment-cryptography",
        "ListKeys",
        "AWS::PaymentCryptography::Key",
    ),
    operation(
        "payment-cryptography",
        "ListAliases",
        "AWS::PaymentCryptography::Alias",
    ),
    operation(
        "pca-connector-ad",
        "ListConnectors",
        "AWS::PCAConnectorAD::Connector",
    ),
    operation(
        "pca-connector-ad",
        "ListDirectoryRegistrations",
        "AWS::PCAConnectorAD::DirectoryRegistration",
    ),
    operation(
        "pca-connector-scep",
        "ListConnectors",
        "AWS::PCAConnectorSCEP::Connector",
    ),
    operation(
        "pca-connector-scep",
        "ListChallengeMetadata",
        "AWS::PCAConnectorSCEP::Challenge",
    ),
    operation("pcs", "ListClusters", "AWS::PCS::Cluster"),
    operation("pcs", "ListComputeNodeGroups", "AWS::PCS::ComputeNodeGroup"),
];
