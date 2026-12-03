use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_arn_query(
            "ListApplications",
            "ApplicationSummaries",
            "ApplicationARN",
            Some(("NextToken", "NextToken")),
        )?,
        policy::regional_arn_query(
            "ListSnapshots",
            "SnapshotInfoList",
            "SnapshotArn",
            Some(("NextToken", "NextToken")),
        )?,
    ];
    policy::finish(
        "kinesis-analytics-v2",
        approved,
        DEFERRED,
        "Application and enhanced snapshot summaries are metadata. Application detail/version and schema discovery can expose/evaluate application code/sample records and are denied. Per-application children and tags remain unapproved.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
        ],
    )
}

const DEFERRED: &[&str] = &[
    "DescribeApplicationOperation",
    "DescribeApplicationSnapshot",
    "DescribeSnapshot",
    "DescribeSnapshotOperation",
    "ListApplicationOperations",
    "ListApplicationSnapshots",
    "ListApplicationVersions",
    "ListSnapshotOperations",
    "ListTagsForResource",
];

const MUTATING: &[&str] = &[
    "AddApplicationCloudWatchLoggingOption",
    "AddApplicationInput",
    "AddApplicationInputProcessingConfiguration",
    "AddApplicationOutput",
    "AddApplicationReferenceDataSource",
    "AddApplicationVpcConfiguration",
    "CreateApplication",
    "CreateApplicationPresignedUrl",
    "CreateApplicationSnapshot",
    "CreateSnapshot",
    "DeleteApplication",
    "DeleteApplicationCloudWatchLoggingOption",
    "DeleteApplicationInputProcessingConfiguration",
    "DeleteApplicationOutput",
    "DeleteApplicationReferenceDataSource",
    "DeleteApplicationSnapshot",
    "DeleteApplicationVpcConfiguration",
    "DeleteSnapshot",
    "ExportSnapshot",
    "ImportSnapshot",
    "RollbackApplication",
    "StartApplication",
    "StopApplication",
    "TagResource",
    "UntagResource",
    "UpdateApplication",
    "UpdateApplicationMaintenanceConfiguration",
];

const CONTENT: &[&str] = &[
    "DescribeApplication",
    "DescribeApplicationVersion",
    "DiscoverInputSchema",
];
