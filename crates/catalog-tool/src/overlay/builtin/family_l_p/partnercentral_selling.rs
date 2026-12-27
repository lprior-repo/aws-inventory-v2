use super::policy::{Group, Id, Input, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AcceptEngagementInvitation",
            "AssignOpportunity",
            "AssociateOpportunity",
            "CreateCustomerAccount",
            "CreateEngagement",
            "CreateEngagementContext",
            "CreateEngagementInvitation",
            "CreateOpportunity",
            "CreateResourceSnapshot",
            "CreateResourceSnapshotJob",
            "DeleteCustomerAccount",
            "DeleteResourceSnapshotJob",
            "DisassociateOpportunity",
            "PutSellingSystemSettings",
            "RejectEngagementInvitation",
            "StartEngagementByAcceptingInvitationTask",
            "StartEngagementFromOpportunityTask",
            "StartOpportunityFromEngagementTask",
            "StartProspectingFromEngagementTask",
            "StartCustomerAccountBulkJob",
            "StartOpportunityBulkJob",
            "StartResourceSnapshotJob",
            "StopResourceSnapshotJob",
            "SubmitOpportunity",
            "TagResource",
            "UntagResource",
            "UpdateEngagementContext",
            "UpdateCustomerAccount",
            "UpdateOpportunity",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["GetAwsOpportunitySummary"],
        "Catalog, RelatedOpportunityIdentifier",
    ),
    Group::context(
        &[
            "GetEngagement",
            "GetEngagementInvitation",
            "GetOpportunity",
            "ListEngagementMembers",
        ],
        "Catalog, Identifier",
    ),
    Group::context(
        &["GetProspectingFromEngagementTask"],
        "Catalog, TaskIdentifier",
    ),
    Group::context(
        &["GetResourceSnapshot"],
        "Catalog, EngagementIdentifier, ResourceType, ResourceIdentifier, ResourceSnapshotTemplateIdentifier",
    ),
    Group::context(
        &["GetResourceSnapshotJob"],
        "Catalog, ResourceSnapshotJobIdentifier",
    ),
    Group::context(
        &[
            "GetSellingSystemSettings",
            "ListEngagementByAcceptingInvitationTasks",
            "ListEngagementFromOpportunityTasks",
            "ListEngagementResourceAssociations",
            "ListOpportunities",
            "ListOpportunityFromEngagementTasks",
            "ListProspectingFromEngagementTasks",
            "ListResourceSnapshotJobs",
        ],
        "Catalog",
    ),
    Group::context(&["ListEngagementInvitations"], "Catalog, ParticipantType"),
    Group::context(&["ListResourceSnapshots"], "Catalog, EngagementIdentifier"),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
    Group::defer(
        &[
            "GetCustomerAccount",
            "GetCustomerAccountBulkJob",
            "GetCustomerAccountBulkJobReportUrl",
            "GetCustomerAccountStatistics",
            "GetOpportunityBulkJobReportUrl",
            "ListCustomerAccountBulkJobResults",
            "ListCustomerAccountBulkJobs",
            "ListEngagementGroups",
            "ListOpportunityBulkJobResults",
            "ListOpportunityBulkJobs",
            "SearchCustomerAccounts",
            "SearchEngagements",
            "SearchOpportunities",
        ],
        "Customer-account or bulk-job data has no reviewed inventory identity and may contain sensitive partner information.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        fixed: &[Input::String("Catalog", "AWS")],
        ..Resource::account_inventory(
            "ListSolutions",
            "SolutionSummaries",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &["Arn", "Id", "Name", "Status", "AwsMarketplaceSolutionArn"],
            None,
        )
    },
    Resource {
        fixed: &[Input::String("Catalog", "AWS")],
        ..Resource::account_inventory(
            "ListEngagements",
            "EngagementSummaryList",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &["Arn", "Id"],
            None,
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("partnercentral-selling", GROUPS, RESOURCES)
}
