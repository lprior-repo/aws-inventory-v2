use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "migration-hub", &[
    inventory!(HomeRegion "ListProgressUpdateStreams", "ProgressUpdateStreamSummaryList", Id::Key(&["ProgressUpdateStreamName"]), Next,
        &["ProgressUpdateStreamName"]),
    inventory!(HomeRegion "ListApplicationStates", "ApplicationStateList", Id::Key(&["ApplicationId"]), Next,
        &["ApplicationId", "ApplicationStatus"]),
];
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
}
