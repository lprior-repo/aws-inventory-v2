use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AssociateCertificate",
            "CancelJob",
            "CreateJob",
            "CreateJobTemplate",
            "CreatePreset",
            "CreateQueue",
            "CreateResourceShare",
            "DeleteJobTemplate",
            "DeletePolicy",
            "DeletePreset",
            "DeleteQueue",
            "DisassociateCertificate",
            "PutPolicy",
            "StartJobsQuery",
            "TagResource",
            "UntagResource",
            "UpdateJobTemplate",
            "UpdatePreset",
            "UpdateQueue",
        ],
        DenyReason::Mutating,
    ),
    Group::summary(&[
        "DescribeEndpoints",
        "GetPolicy",
        "ListVersions",
        "Probe",
        "SearchJobs",
    ]),
    Group::deny(
        &[
            "GetJob",
            "GetJobTemplate",
            "GetPreset",
            "ListJobTemplates",
            "ListJobs",
            "ListPresets",
        ],
        DenyReason::Secret,
    ),
    Group::context(&["GetJobsQueryResults"], "Id"),
    Group::context(&["ListTagsForResource"], "Arn"),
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mediaconvert", GROUPS, RESOURCES)
}
