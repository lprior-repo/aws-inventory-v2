use super::policy::{Group, Id, Input, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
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
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &["GetAwsOpportunitySummary"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Catalog, RelatedOpportunityIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &[
            "GetEngagement",
            "GetEngagementInvitation",
            "GetOpportunity",
            "ListEngagementMembers",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Catalog, Identifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetProspectingFromEngagementTask"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Catalog, TaskIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetResourceSnapshot"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Catalog, EngagementIdentifier, ResourceType, ResourceIdentifier, ResourceSnapshotTemplateIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetResourceSnapshotJob"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Catalog, ResourceSnapshotJobIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &[
            "GetSellingSystemSettings",
            "ListEngagementByAcceptingInvitationTasks",
            "ListEngagementFromOpportunityTasks",
            "ListEngagementResourceAssociations",
            "ListOpportunities",
            "ListOpportunityFromEngagementTasks",
            "ListProspectingFromEngagementTasks",
            "ListResourceSnapshotJobs",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Catalog); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListEngagementInvitations"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Catalog, ParticipantType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListResourceSnapshots"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Catalog, EngagementIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &[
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
        class: OverlayClass::Defer,
        reason: Some(
            "Customer-account or bulk-job data has no reviewed inventory identity and may contain sensitive partner information.",
        ),
    },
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
