use super::super::{exclude_members, name};
use super::policy::{Group, Id, Input, Resource, compile};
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
    Group::summary(&[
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
    ]),
    Group::context(&["DescribeClassificationJob"], "jobId"),
    Group::context(
        &[
            "GetAllowList",
            "GetClassificationScope",
            "GetCustomDataIdentifier",
            "GetFindingsFilter",
            "GetMember",
            "GetSensitivityInspectionTemplate",
        ],
        "id",
    ),
    Group::context(&["GetFindingStatistics"], "groupBy"),
    Group::deny(
        &["GetFindings", "GetSensitiveDataOccurrences"],
        DenyReason::Content,
    ),
    Group::context(
        &[
            "GetResourceProfile",
            "ListResourceProfileArtifacts",
            "ListResourceProfileDetections",
            "ListTagsForResource",
        ],
        "resourceArn",
    ),
    Group::context(&["GetSensitiveDataOccurrencesAvailability"], "findingId"),
    Group::context(&["TestCustomDataIdentifier"], "regex, sampleText"),
];

const LIST_ALLOW_LISTS: &str = "ListAllowLists";

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        LIST_ALLOW_LISTS,
        "allowLists",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name"],
        None,
    ),
    Resource::regional_inventory(
        "ListClassificationJobs",
        "items",
        Id::Key(&["jobId"]),
        Some(("nextToken", "nextToken")),
        &["jobId", "jobStatus", "jobType", "name"],
        None,
    ),
    Resource::regional_inventory(
        "ListCustomDataIdentifiers",
        "items",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name"],
        None,
    ),
    Resource::regional_inventory(
        "ListFindingsFilters",
        "findingsFilterListItems",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name"],
        Some("tags"),
    ),
    Resource {
        fixed: &[Input::String("onlyAssociated", "false")],
        ..Resource::regional_inventory(
            "ListMembers",
            "members",
            Id::Arn("arn"),
            Some(("nextToken", "nextToken")),
            &["arn", "accountId", "relationshipStatus"],
            Some("tags"),
        )
    },
    Resource::regional_inventory(
        "ListClassificationScopes",
        "classificationScopes",
        Id::Key(&["id"]),
        Some(("nextToken", "nextToken")),
        &["id", "name"],
        None,
    ),
    Resource::regional_inventory(
        "ListSensitivityInspectionTemplates",
        "sensitivityInspectionTemplates",
        Id::Key(&["id"]),
        Some(("nextToken", "nextToken")),
        &["id", "name"],
        None,
    ),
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
