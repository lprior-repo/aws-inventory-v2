use super::policy::{Group, Id, Input, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AbortMultipartReadSetUpload,
            AcceptShare,
            BatchDeleteReadSet,
            CancelAnnotationImportJob,
            CancelRun,
            CancelRunBatch,
            CancelVariantImportJob,
            CompleteMultipartReadSetUpload,
            CreateAnnotationStore,
            CreateAnnotationStoreVersion,
            CreateConfiguration,
            CreateMultipartReadSetUpload,
            CreateReferenceStore,
            CreateRunCache,
            CreateRunGroup,
            CreateSequenceStore,
            CreateShare,
            CreateVariantStore,
            CreateWorkflow,
            CreateWorkflowVersion,
            DeleteAnnotationStore,
            DeleteAnnotationStoreVersions,
            DeleteBatch,
            DeleteConfiguration,
            DeleteReference,
            DeleteReferenceStore,
            DeleteRun,
            DeleteRunBatch,
            DeleteRunCache,
            DeleteRunGroup,
            DeleteS3AccessPolicy,
            DeleteSequenceStore,
            DeleteShare,
            DeleteVariantStore,
            DeleteWorkflow,
            DeleteWorkflowVersion,
            PutS3AccessPolicy,
            StartAnnotationImportJob,
            StartReadSetActivationJob,
            StartReadSetExportJob,
            StartReadSetImportJob,
            StartReferenceImportJob,
            StartRun,
            StartRunBatch,
            StartVariantImportJob,
            TagResource,
            UntagResource,
            UpdateAnnotationStore,
            UpdateAnnotationStoreVersion,
            UpdateRunCache,
            UpdateRunGroup,
            UpdateSequenceStore,
            UpdateVariantStore,
            UpdateWorkflow,
            UpdateWorkflowVersion,
            UploadReadSetPart
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetAnnotationImportJob, GetVariantImportJob], "jobId"),
    Group::context(
        ops![GetAnnotationStore, GetConfiguration, GetVariantStore],
        "name",
    ),
    Group::context(ops![GetAnnotationStoreVersion], "name, versionName"),
    Group::context(ops![GetBatch, ListRunsInBatch], "batchId"),
    Group::deny(
        ops![
            GetReadSet,
            GetReference,
            GetRunTask,
            GetWorkflow,
            GetWorkflowVersion
        ],
        DenyReason::Content,
    ),
    Group::context(
        ops![
            GetReadSetActivationJob,
            GetReadSetImportJob,
            GetReadSetMetadata
        ],
        "id, sequenceStoreId",
    ),
    Group::context(ops![GetReadSetExportJob], "sequenceStoreId, id"),
    Group::context(
        ops![GetReferenceImportJob, GetReferenceMetadata],
        "id, referenceStoreId",
    ),
    Group::context(
        ops![
            GetReferenceStore,
            GetRun,
            GetRunCache,
            GetRunGroup,
            GetSequenceStore,
            ListRunTasks
        ],
        "id",
    ),
    Group::context(ops![GetS3AccessPolicy], "s3AccessPointArn"),
    Group::context(ops![GetShare], "shareId"),
    Group::context(
        ops![
            ListMultipartReadSetUploads,
            ListReadSetActivationJobs,
            ListReadSetExportJobs,
            ListReadSetImportJobs
        ],
        "sequenceStoreId",
    ),
    Group::context(
        ops![ListReadSetUploadParts],
        "sequenceStoreId, uploadId, partSource",
    ),
    Group::context(ops![ListReferenceImportJobs], "referenceStoreId"),
    Group::context(ops![ListShares], "resourceOwner"),
    Group::context(ops![ListTagsForResource], "resourceArn"),
    Group::deny(ops![ListReadSets], DenyReason::Content),
    Group::defer(
        ops![ListRuns],
        "Workflow runs are execution records, not durable infrastructure configuration.",
    ),
    Group::defer(
        ops![ListBatch],
        "Run batches are execution records, not durable infrastructure configuration.",
    ),
    Group::defer(
        ops![ListAnnotationImportJobs],
        "Annotation import jobs are transient job records, not durable infrastructure configuration.",
    ),
    Group::defer(
        ops![ListVariantImportJobs],
        "Variant import jobs are transient job records, not durable infrastructure configuration.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListAnnotationStores",
        "annotationStores",
        Id::Arn("storeArn"),
        Some(("nextToken", "nextToken")),
        &["storeArn", "id", "status", "name"],
        None,
    ),
    Resource::regional_inventory(
        "ListReferenceStores",
        "referenceStores",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name"],
        None,
    ),
    Resource::regional_inventory(
        "ListSequenceStores",
        "sequenceStores",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name", "status"],
        None,
    ),
    Resource::regional_inventory(
        "ListVariantStores",
        "variantStores",
        Id::Arn("storeArn"),
        Some(("nextToken", "nextToken")),
        &["storeArn", "id", "status", "name"],
        None,
    ),
    Resource {
        fixed: &[Input::String("type", "PRIVATE")],
        ..Resource::regional_inventory(
            "ListWorkflows",
            "items",
            Id::Arn("arn"),
            Some(("startingToken", "nextToken")),
            &["arn", "id", "name", "status", "type"],
            None,
        )
    },
    Resource::regional_inventory(
        "ListRunGroups",
        "items",
        Id::Arn("arn"),
        Some(("startingToken", "nextToken")),
        &["arn", "id", "name"],
        None,
    ),
    Resource::regional_inventory(
        "ListRunCaches",
        "items",
        Id::Arn("arn"),
        Some(("startingToken", "nextToken")),
        &["arn", "id", "name", "status"],
        None,
    ),
    Resource {
        bindings: &[("name", "ListAnnotationStores", "name")],
        ..Resource::regional_inventory(
            "ListAnnotationStoreVersions",
            "annotationStoreVersions",
            Id::Arn("versionArn"),
            Some(("nextToken", "nextToken")),
            &["versionArn", "id", "name", "versionName", "status"],
            None,
        )
    },
    Resource {
        bindings: &[("referenceStoreId", "ListReferenceStores", "id")],
        ..Resource::regional_inventory(
            "ListReferences",
            "references",
            Id::Arn("arn"),
            Some(("nextToken", "nextToken")),
            &["arn", "id", "referenceStoreId", "status"],
            None,
        )
    },
    Resource {
        bindings: &[("workflowId", "ListWorkflows", "id")],
        fixed: &[Input::String("type", "PRIVATE")],
        ..Resource::regional_inventory(
            "ListWorkflowVersions",
            "items",
            Id::Arn("arn"),
            Some(("startingToken", "nextToken")),
            &["arn", "workflowId", "versionName", "status"],
            None,
        )
    },
    Resource::regional_inventory(
        "ListConfigurations",
        "items",
        Id::Arn("arn"),
        Some(("startingToken", "nextToken")),
        &["arn", "name", "status"],
        None,
    ),
];

define_overlay!("omics", GROUPS, RESOURCES);
