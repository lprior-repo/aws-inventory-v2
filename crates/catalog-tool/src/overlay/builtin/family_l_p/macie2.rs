use super::super::{exclude_members, name};
use super::policy::{Group, Id, Input, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AcceptInvitation",
            "BatchGetCustomDataIdentifiers",
            "BatchUpdateAutomatedDiscoveryAccounts",
            "CreateAllowList",
            "CreateClassificationJob",
            "CreateCustomDataIdentifier",
            "CreateFindingsFilter",
            "CreateInvitations",
            "CreateMember",
            "CreateSampleFindings",
            "DeclineInvitations",
            "DeleteAllowList",
            "DeleteCustomDataIdentifier",
            "DeleteFindingsFilter",
            "DeleteInvitations",
            "DeleteMember",
            "DisableMacie",
            "DisableOrganizationAdminAccount",
            "DisassociateFromAdministratorAccount",
            "DisassociateFromMasterAccount",
            "DisassociateMember",
            "EnableMacie",
            "EnableOrganizationAdminAccount",
            "PutClassificationExportConfiguration",
            "PutFindingsPublicationConfiguration",
            "TagResource",
            "UntagResource",
            "UpdateAllowList",
            "UpdateAutomatedDiscoveryConfiguration",
            "UpdateClassificationJob",
            "UpdateClassificationScope",
            "UpdateFindingsFilter",
            "UpdateMacieSession",
            "UpdateMemberSession",
            "UpdateOrganizationConfiguration",
            "UpdateResourceProfile",
            "UpdateResourceProfileDetections",
            "UpdateRevealConfiguration",
            "UpdateSensitivityInspectionTemplate",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "DescribeBuckets",
            "DescribeOrganizationConfiguration",
            "GetAdministratorAccount",
            "GetAutomatedDiscoveryConfiguration",
            "GetBucketStatistics",
            "GetClassificationExportConfiguration",
            "GetFindingsPublicationConfiguration",
            "GetInvitationsCount",
            "GetMacieSession",
            "GetMasterAccount",
            "GetRevealConfiguration",
            "GetUsageStatistics",
            "GetUsageTotals",
            "ListAutomatedDiscoveryAccounts",
            "ListFindings",
            "ListInvitations",
            "ListManagedDataIdentifiers",
            "ListOrganizationAdminAccounts",
            "SearchResources",
        ],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["DescribeClassificationJob"],
        "Expansion requires request context (jobId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetAllowList",
            "GetClassificationScope",
            "GetCustomDataIdentifier",
            "GetFindingsFilter",
            "GetMember",
            "GetSensitivityInspectionTemplate",
        ],
        "Expansion requires request context (id); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetFindingStatistics"],
        "Expansion requires request context (groupBy); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(
        &["GetFindings", "GetSensitiveDataOccurrences"],
        DenyReason::Content,
    ),
    Group::defer(
        &[
            "GetResourceProfile",
            "ListResourceProfileArtifacts",
            "ListResourceProfileDetections",
            "ListTagsForResource",
        ],
        "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetSensitiveDataOccurrencesAvailability"],
        "Expansion requires request context (findingId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["TestCustomDataIdentifier"],
        "Expansion requires request context (regex, sampleText); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const LIST_ALLOW_LISTS: &str = "ListAllowLists";

const RESOURCES: &[Resource] = &[
    Resource {
        operation: LIST_ALLOW_LISTS,
        items: "allowLists",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "id", "name"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListClassificationJobs",
        items: "items",
        id: Id::Key(&["jobId"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["jobId", "jobStatus", "jobType", "name"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListCustomDataIdentifiers",
        items: "items",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "id", "name"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListFindingsFilters",
        items: "findingsFilterListItems",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "id", "name"],
        tags: Some("tags"),
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListMembers",
        items: "members",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "accountId", "relationshipStatus"],
        tags: Some("tags"),
        bindings: &[],
        fixed: &[Input::String("onlyAssociated", "false")],
    },
    Resource {
        operation: "ListClassificationScopes",
        items: "classificationScopes",
        id: Id::Key(&["id"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["id", "name"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListSensitivityInspectionTemplates",
        items: "sensitivityInspectionTemplates",
        id: Id::Key(&["id"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["id", "name"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = compile("macie2", GROUPS, RESOURCES)?;
    service
        .operations
        .get_mut(&name(LIST_ALLOW_LISTS)?)
        .ok_or_else(|| NameError {
            value: LIST_ALLOW_LISTS.to_owned(),
        })?
        .page_size = Some(10);
    exclude_members(&mut service, "ListMembers", &["members.email"])?;
    Ok(service)
}
