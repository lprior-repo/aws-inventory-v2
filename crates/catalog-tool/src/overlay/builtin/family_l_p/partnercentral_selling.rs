use super::policy::{Group, Id, Input, Resource, compile};
use crate::overlay::Scope;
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
    Group::defer(
        &["GetAwsOpportunitySummary"],
        "Expansion requires request context (Catalog, RelatedOpportunityIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetEngagement",
            "GetEngagementInvitation",
            "GetOpportunity",
            "ListEngagementMembers",
        ],
        "Expansion requires request context (Catalog, Identifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetProspectingFromEngagementTask"],
        "Expansion requires request context (Catalog, TaskIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetResourceSnapshot"],
        "Expansion requires request context (Catalog, EngagementIdentifier, ResourceType, ResourceIdentifier, ResourceSnapshotTemplateIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetResourceSnapshotJob"],
        "Expansion requires request context (Catalog, ResourceSnapshotJobIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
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
        "Expansion requires request context (Catalog); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListEngagementInvitations"],
        "Expansion requires request context (Catalog, ParticipantType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListResourceSnapshots"],
        "Expansion requires request context (Catalog, EngagementIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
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
        operation: "ListSolutions",
        items: "SolutionSummaries",
        id: Id::Arn("Arn"),
        scope: Scope::Account,
        tokens: Some(("NextToken", "NextToken")),
        query: &["Arn", "Id", "Name", "Status", "AwsMarketplaceSolutionArn"],
        tags: None,
        bindings: &[],
        fixed: &[Input::String("Catalog", "AWS")],
    },
    Resource {
        operation: "ListEngagements",
        items: "EngagementSummaryList",
        id: Id::Arn("Arn"),
        scope: Scope::Account,
        tokens: Some(("NextToken", "NextToken")),
        query: &["Arn", "Id"],
        tags: None,
        bindings: &[],
        fixed: &[Input::String("Catalog", "AWS")],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("partnercentral-selling", GROUPS, RESOURCES)
}
