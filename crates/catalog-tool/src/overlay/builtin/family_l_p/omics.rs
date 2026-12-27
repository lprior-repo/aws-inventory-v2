use super::policy::{Group, Id, Input, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AbortMultipartReadSetUpload, AcceptShare, BatchDeleteReadSet, CancelAnnotationImportJob,
        CancelRun, CancelRunBatch, CancelVariantImportJob, CompleteMultipartReadSetUpload,
        CreateAnnotationStore, CreateAnnotationStoreVersion, CreateConfiguration,
        CreateMultipartReadSetUpload, CreateReferenceStore, CreateRunCache, CreateRunGroup,
        CreateSequenceStore, CreateShare, CreateVariantStore, CreateWorkflow, CreateWorkflowVersion,
        DeleteAnnotationStore, DeleteAnnotationStoreVersions, DeleteBatch, DeleteConfiguration,
        DeleteReference, DeleteReferenceStore, DeleteRun, DeleteRunBatch, DeleteRunCache,
        DeleteRunGroup, DeleteS3AccessPolicy, DeleteSequenceStore, DeleteShare, DeleteVariantStore,
        DeleteWorkflow, DeleteWorkflowVersion, PutS3AccessPolicy, StartAnnotationImportJob,
        StartReadSetActivationJob, StartReadSetExportJob, StartReadSetImportJob,
        StartReferenceImportJob, StartRun, StartRunBatch, StartVariantImportJob, TagResource,
        UntagResource, UpdateAnnotationStore, UpdateAnnotationStoreVersion, UpdateRunCache,
        UpdateRunGroup, UpdateSequenceStore, UpdateVariantStore, UpdateWorkflow,
        UpdateWorkflowVersion, UploadReadSetPart,
    ],
    context("jobId") => [GetAnnotationImportJob, GetVariantImportJob],
    context("name") => [GetAnnotationStore, GetConfiguration, GetVariantStore],
    context("name, versionName") => [GetAnnotationStoreVersion],
    context("batchId") => [GetBatch, ListRunsInBatch],
    deny(DenyReason::Content) => [GetReadSet, GetReference, GetRunTask, GetWorkflow, GetWorkflowVersion],
    context("id, sequenceStoreId") => [GetReadSetActivationJob, GetReadSetImportJob, GetReadSetMetadata],
    context("sequenceStoreId, id") => [GetReadSetExportJob],
    context("id, referenceStoreId") => [GetReferenceImportJob, GetReferenceMetadata],
    context("id") => [
        GetReferenceStore, GetRun, GetRunCache, GetRunGroup, GetSequenceStore, ListRunTasks,
    ],
    context("s3AccessPointArn") => [GetS3AccessPolicy],
    context("shareId") => [GetShare],
    context("sequenceStoreId") => [
        ListMultipartReadSetUploads, ListReadSetActivationJobs, ListReadSetExportJobs,
        ListReadSetImportJobs,
    ],
    context("sequenceStoreId, uploadId, partSource") => [ListReadSetUploadParts],
    context("referenceStoreId") => [ListReferenceImportJobs],
    context("resourceOwner") => [ListShares],
    context("resourceArn") => [ListTagsForResource],
    deny(DenyReason::Content) => [ListReadSets],
    defer("Workflow runs are execution records, not durable infrastructure configuration.") => [
        ListRuns,
    ],
    defer("Run batches are execution records, not durable infrastructure configuration.") => [ListBatch],
    defer("Annotation import jobs are transient job records, not durable infrastructure configuration.") => [
        ListAnnotationImportJobs,
    ],
    defer("Variant import jobs are transient job records, not durable infrastructure configuration.") => [
        ListVariantImportJobs,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListAnnotationStores", "annotationStores", Id::Arn("storeArn"), LowerNext,
        &["storeArn", "id", "status", "name"]),
    inventory!(Region "ListReferenceStores", "referenceStores", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name"]),
    inventory!(Region "ListSequenceStores", "sequenceStores", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name", "status"]),
    inventory!(Region "ListVariantStores", "variantStores", Id::Arn("storeArn"), LowerNext,
        &["storeArn", "id", "status", "name"]),
    Resource {
        fixed: &[Input::String("type", "PRIVATE")],
        ..inventory!(Region "ListWorkflows", "items", Id::Arn("arn"), ("startingToken", "nextToken"),
            &["arn", "id", "name", "status", "type"])
    },
    inventory!(Region "ListRunGroups", "items", Id::Arn("arn"), ("startingToken", "nextToken"),
        &["arn", "id", "name"]),
    inventory!(Region "ListRunCaches", "items", Id::Arn("arn"), ("startingToken", "nextToken"),
        &["arn", "id", "name", "status"]),
    Resource {
        bindings: &[("name", "ListAnnotationStores", "name")],
        ..inventory!(Region "ListAnnotationStoreVersions", "annotationStoreVersions", Id::Arn("versionArn"), LowerNext,
            &["versionArn", "id", "name", "versionName", "status"])
    },
    Resource {
        bindings: &[("referenceStoreId", "ListReferenceStores", "id")],
        ..inventory!(Region "ListReferences", "references", Id::Arn("arn"), LowerNext,
            &["arn", "id", "referenceStoreId", "status"])
    },
    Resource {
        bindings: &[("workflowId", "ListWorkflows", "id")],
        fixed: &[Input::String("type", "PRIVATE")],
        ..inventory!(Region "ListWorkflowVersions", "items", Id::Arn("arn"), ("startingToken", "nextToken"),
            &["arn", "workflowId", "versionName", "status"])
    },
    inventory!(Region "ListConfigurations", "items", Id::Arn("arn"), ("startingToken", "nextToken"),
        &["arn", "name", "status"]),
];

define_overlay!("omics", GROUPS, RESOURCES);
