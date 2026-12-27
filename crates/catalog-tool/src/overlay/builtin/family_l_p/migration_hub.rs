use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AssociateCreatedArtifact, AssociateDiscoveredResource, AssociateSourceResource,
        CreateProgressUpdateStream, DeleteProgressUpdateStream, DisassociateCreatedArtifact,
        DisassociateDiscoveredResource, DisassociateSourceResource, ImportMigrationTask,
        NotifyApplicationState, NotifyMigrationTaskState, PutResourceAttributes,
    ],
    defer("Remaining migration-task detail requires progress-stream/task context; inventory emits stream and application-state summaries only.") => [
        DescribeApplicationState, DescribeMigrationTask, ListCreatedArtifacts,
        ListDiscoveredResources, ListMigrationTaskUpdates, ListMigrationTasks, ListSourceResources,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(HomeRegion "ListProgressUpdateStreams", "ProgressUpdateStreamSummaryList", Id::Key(&["ProgressUpdateStreamName"]), Next,
        &["ProgressUpdateStreamName"]),
    inventory!(HomeRegion "ListApplicationStates", "ApplicationStateList", Id::Key(&["ApplicationId"]), Next,
        &["ApplicationId", "ApplicationStatus"]),
];

define_overlay!("migration-hub", GROUPS, RESOURCES);
