use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AssociateCertificate,
            CancelJob,
            CreateJob,
            CreateJobTemplate,
            CreatePreset,
            CreateQueue,
            CreateResourceShare,
            DeleteJobTemplate,
            DeletePolicy,
            DeletePreset,
            DeleteQueue,
            DisassociateCertificate,
            PutPolicy,
            StartJobsQuery,
            TagResource,
            UntagResource,
            UpdateJobTemplate,
            UpdatePreset,
            UpdateQueue
        ],
        DenyReason::Mutating,
    ),
    Group::summary(ops![
        DescribeEndpoints,
        GetPolicy,
        ListVersions,
        Probe,
        SearchJobs
    ]),
    Group::deny(
        ops![
            GetJob,
            GetJobTemplate,
            GetPreset,
            ListJobTemplates,
            ListJobs,
            ListPresets
        ],
        DenyReason::Secret,
    ),
    Group::context(ops![GetJobsQueryResults], "Id"),
    Group::context(ops![ListTagsForResource], "Arn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListQueues",
        "Queues",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Name", "Status", "Type"],
        None,
    ),
    Resource {
        bindings: &[("Name", "ListQueues", "Name")],
        ..Resource::regional_inventory(
            "GetQueue",
            "Queue",
            Id::Arn("Arn"),
            None,
            &["Arn", "Name", "Status", "Type"],
            None,
        )
    },
];

define_overlay!("mediaconvert", GROUPS, RESOURCES);
