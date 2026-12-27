use super::super::{exclude_members, name};
use super::policy::{Group, Id, Input, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptInvitation, BatchGetCustomDataIdentifiers, BatchUpdateAutomatedDiscoveryAccounts,
        CreateAllowList, CreateClassificationJob, CreateCustomDataIdentifier, CreateFindingsFilter,
        CreateInvitations, CreateMember, CreateSampleFindings, DeclineInvitations, DeleteAllowList,
        DeleteCustomDataIdentifier, DeleteFindingsFilter, DeleteInvitations, DeleteMember,
        DisableMacie, DisableOrganizationAdminAccount, DisassociateFromAdministratorAccount,
        DisassociateFromMasterAccount, DisassociateMember, EnableMacie,
        EnableOrganizationAdminAccount, PutClassificationExportConfiguration,
        PutFindingsPublicationConfiguration, TagResource, UntagResource, UpdateAllowList,
        UpdateAutomatedDiscoveryConfiguration, UpdateClassificationJob, UpdateClassificationScope,
        UpdateFindingsFilter, UpdateMacieSession, UpdateMemberSession,
        UpdateOrganizationConfiguration, UpdateResourceProfile, UpdateResourceProfileDetections,
        UpdateRevealConfiguration, UpdateSensitivityInspectionTemplate,
    ],
    summary => [
        DescribeBuckets, DescribeOrganizationConfiguration, GetAdministratorAccount,
        GetAutomatedDiscoveryConfiguration, GetBucketStatistics,
        GetClassificationExportConfiguration, GetFindingsPublicationConfiguration,
        GetInvitationsCount, GetMacieSession, GetMasterAccount, GetRevealConfiguration,
        GetUsageStatistics, GetUsageTotals, ListAutomatedDiscoveryAccounts, ListFindings,
        ListInvitations, ListManagedDataIdentifiers, ListOrganizationAdminAccounts, SearchResources,
    ],
    context("jobId") => [DescribeClassificationJob],
    context("id") => [
        GetAllowList, GetClassificationScope, GetCustomDataIdentifier, GetFindingsFilter, GetMember,
        GetSensitivityInspectionTemplate,
    ],
    context("groupBy") => [GetFindingStatistics],
    deny(DenyReason::Content) => [GetFindings, GetSensitiveDataOccurrences],
    context("resourceArn") => [
        GetResourceProfile, ListResourceProfileArtifacts, ListResourceProfileDetections,
        ListTagsForResource,
    ],
    context("findingId") => [GetSensitiveDataOccurrencesAvailability],
    context("regex, sampleText") => [TestCustomDataIdentifier],
};

const LIST_ALLOW_LISTS: &str = "ListAllowLists";

const RESOURCES: &[Resource] = &[
    inventory!(Region LIST_ALLOW_LISTS, "allowLists", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name"]),
    inventory!(Region "ListClassificationJobs", "items", Id::Key(&["jobId"]), LowerNext,
        &["jobId", "jobStatus", "jobType", "name"]),
    inventory!(Region "ListCustomDataIdentifiers", "items", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name"]),
    inventory!(Region "ListFindingsFilters", "findingsFilterListItems", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name"], tags: "tags"),
    Resource {
        fixed: &[Input::String("onlyAssociated", "false")],
        ..inventory!(Region "ListMembers", "members", Id::Arn("arn"), LowerNext,
            &["arn", "accountId", "relationshipStatus"], tags: "tags")
    },
    inventory!(Region "ListClassificationScopes", "classificationScopes", Id::Key(&["id"]), LowerNext,
        &["id", "name"]),
    inventory!(Region "ListSensitivityInspectionTemplates", "sensitivityInspectionTemplates", Id::Key(&["id"]), LowerNext,
        &["id", "name"]),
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
