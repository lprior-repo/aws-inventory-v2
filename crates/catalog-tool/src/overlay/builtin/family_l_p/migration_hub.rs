use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AssociateCreatedArtifact",
            "AssociateDiscoveredResource",
            "AssociateSourceResource",
            "CreateProgressUpdateStream",
            "DeleteProgressUpdateStream",
            "DisassociateCreatedArtifact",
            "DisassociateDiscoveredResource",
            "DisassociateSourceResource",
            "ImportMigrationTask",
            "NotifyApplicationState",
            "NotifyMigrationTaskState",
            "PutResourceAttributes",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "DescribeApplicationState",
            "DescribeMigrationTask",
            "ListCreatedArtifacts",
            "ListDiscoveredResources",
            "ListMigrationTaskUpdates",
            "ListMigrationTasks",
            "ListSourceResources",
        ],
        "Remaining migration-task detail requires progress-stream/task context; inventory emits stream and application-state summaries only.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::home_region_inventory(
        "ListProgressUpdateStreams",
        "ProgressUpdateStreamSummaryList",
        Id::Key(&["ProgressUpdateStreamName"]),
        Some(("NextToken", "NextToken")),
        &["ProgressUpdateStreamName"],
        None,
    ),
    Resource::home_region_inventory(
        "ListApplicationStates",
        "ApplicationStateList",
        Id::Key(&["ApplicationId"]),
        Some(("NextToken", "NextToken")),
        &["ApplicationId", "ApplicationStatus"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("migration-hub", GROUPS, RESOURCES)
}
