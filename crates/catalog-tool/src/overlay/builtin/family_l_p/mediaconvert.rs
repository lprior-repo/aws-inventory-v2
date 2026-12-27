use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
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
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListQueues", "Queues", Id::Arn("Arn"), Next,
        &["Arn", "Name", "Status", "Type"]),
    Resource {
        bindings: &[("Name", "ListQueues", "Name")],
        ..inventory!(Region "GetQueue", "Queue", Id::Arn("Arn"), None,
            &["Arn", "Name", "Status", "Type"])
    },
];

define_overlay!("mediaconvert", GROUPS, RESOURCES);
