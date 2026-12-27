use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "mediaconvert", &[
    inventory!(Region "ListQueues", "Queues", Id::Arn("Arn"), Next,
        &["Arn", "Name", "Status", "Type"]),
    Resource {
        bindings: &[("Name", "ListQueues", "Name")],
        ..inventory!(Region "GetQueue", "Queue", Id::Arn("Arn"), None,
            &["Arn", "Name", "Status", "Type"])
    },
];
    deny(DenyReason::Mutating) => [
        AssociateCertificate, CancelJob, CreateJob, CreateJobTemplate, CreatePreset, CreateQueue,
        CreateResourceShare, DeleteJobTemplate, DeletePolicy, DeletePreset, DeleteQueue,
        DisassociateCertificate, PutPolicy, StartJobsQuery, TagResource, UntagResource,
        UpdateJobTemplate, UpdatePreset, UpdateQueue,
    ],
    summary => [DescribeEndpoints, GetPolicy, ListVersions, Probe, SearchJobs],
    deny(DenyReason::Secret) => [
        GetJob, GetJobTemplate, GetPreset, ListJobTemplates, ListJobs, ListPresets,
    ],
    context("Id") => [GetJobsQueryResults],
    context("Arn") => [ListTagsForResource],
}
