use super::support::{Review, decisions};
decisions! {
    "DeleteElasticsearchServiceRole" => Review::summary("Deletes the service-linked role that Elasticsearch Service uses to manage and maintain VPC domains."),
    "DescribeReservedElasticsearchInstanceOfferings" => Review::summary("Lists available reserved Elasticsearch instance offerings."),
    "GetCompatibleElasticsearchVersions" => Review::summary("Returns a list of upgrade compatible Elastisearch versions."),
    "ListElasticsearchVersions" => Review::summary("List all supported Elasticsearch versions"),
}
