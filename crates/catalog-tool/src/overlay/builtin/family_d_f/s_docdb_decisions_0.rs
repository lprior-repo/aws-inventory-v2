use super::support::{Review, decisions};
decisions! {
    "DescribeCertificates" => Review::custom("Returns Amazon DocumentDB-provided CA certificates from an AWS-managed certificate catalog, not account-owned inventory.", "Returns a list of certificate authority (CA) certificates provided by Amazon DocumentDB for this Amazon Web Services account."),
    "DescribeDBEngineVersions" => Review::custom("Returns available DocDB engine versions, an AWS-managed compatibility catalog rather than account-owned inventory.", "Returns a list of the available engines."),
    "DescribeEventCategories" => Review::summary("Displays a list of categories for all event source types, or, if specified, for a specified source type."),
    "DescribeEvents" => Review::custom("Returns a 14-day event history for database resources; event records are excluded from owned-resource inventory.", "Returns events related to instances, security groups, snapshots, and DB parameter groups for the past 14 days."),
    "DescribeServerlessV2PlatformVersions" => Review::custom("Returns AWS-managed DocumentDB Serverless platform-version metadata, a reference catalog rather than account-owned inventory.", "Describes the properties of specific platform versions for Amazon DocumentDB Serverless v2."),
    "FailoverDBCluster" => Review::summary("Forces a failover for a cluster."),
}
