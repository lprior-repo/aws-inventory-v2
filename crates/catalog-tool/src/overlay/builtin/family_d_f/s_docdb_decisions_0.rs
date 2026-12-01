pub(super) const ENTRIES: &[(&str, &str)] = &[
    (
        "DescribeCertificates",
        "Returns Amazon DocumentDB-provided CA certificates from an AWS-managed certificate catalog, not account-owned inventory. Pinned operation: Returns a list of certificate authority (CA) certificates provided by Amazon DocumentDB for this Amazon Web Services account.",
    ),
    (
        "DescribeDBEngineVersions",
        "Returns available DocDB engine versions, an AWS-managed compatibility catalog rather than account-owned inventory. Pinned operation: Returns a list of the available engines.",
    ),
    (
        "DescribeEventCategories",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Displays a list of categories for all event source types, or, if specified, for a specified source type.",
    ),
    (
        "DescribeEvents",
        "Returns a 14-day event history for database resources; event records are excluded from owned-resource inventory. Pinned operation: Returns events related to instances, security groups, snapshots, and DB parameter groups for the past 14 days.",
    ),
    (
        "DescribeServerlessV2PlatformVersions",
        "Returns AWS-managed DocumentDB Serverless platform-version metadata, a reference catalog rather than account-owned inventory. Pinned operation: Describes the properties of specific platform versions for Amazon DocumentDB Serverless v2.",
    ),
    (
        "FailoverDBCluster",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Forces a failover for a cluster.",
    ),
];
