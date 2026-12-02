use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "omics" => {
        "ListRunCaches" => "AWS::Omics::RunCache",
        "ListConfigurations" => "AWS::ApiOnly::OmicsConfiguration",
    },
    "opensearch" => {
        "ListDomainNames" => "AWS::OpenSearchService::Domain",
        "ListApplications" => "AWS::OpenSearchService::Application",
        "ListVpcEndpoints" => "AWS::ApiOnly::OpenSearchDomainVpcEndpoint",
        "ListDirectQueryDataSources" => "AWS::ApiOnly::OpenSearchDirectQueryDataSource",
    },
    "opensearchserverless" => {
        "ListCollections" => "AWS::OpenSearchServerless::Collection",
        "ListCollectionGroups" => "AWS::OpenSearchServerless::CollectionGroup",
        "ListVpcEndpoints" => "AWS::OpenSearchServerless::VpcEndpoint",
    },
    "osis" => {
        "ListPipelines" => "AWS::OSIS::Pipeline",
        "ListPipelineEndpoints" => "AWS::OSIS::PipelineEndpoint",
    },
    "outposts" => {
        "ListOutposts" => "AWS::Outposts::Outpost",
        "ListSites" => "AWS::Outposts::Site",
    },
    "payment-cryptography" => {
        "ListKeys" => "AWS::PaymentCryptography::Key",
        "ListAliases" => "AWS::PaymentCryptography::Alias",
    },
    "pca-connector-ad" => {
        "ListConnectors" => "AWS::PCAConnectorAD::Connector",
        "ListDirectoryRegistrations" => "AWS::PCAConnectorAD::DirectoryRegistration",
    },
    "pca-connector-scep" => {
        "ListConnectors" => "AWS::PCAConnectorSCEP::Connector",
        "ListChallengeMetadata" => "AWS::PCAConnectorSCEP::Challenge",
    },
    "pcs" => {
        "ListClusters" => "AWS::PCS::Cluster",
        "ListComputeNodeGroups" => "AWS::PCS::ComputeNodeGroup",
    },
];
