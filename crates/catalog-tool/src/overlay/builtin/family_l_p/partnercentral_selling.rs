use super::policy::{Group, Id, Input, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AcceptEngagementInvitation,
            AssignOpportunity,
            AssociateOpportunity,
            CreateCustomerAccount,
            CreateEngagement,
            CreateEngagementContext,
            CreateEngagementInvitation,
            CreateOpportunity,
            CreateResourceSnapshot,
            CreateResourceSnapshotJob,
            DeleteCustomerAccount,
            DeleteResourceSnapshotJob,
            DisassociateOpportunity,
            PutSellingSystemSettings,
            RejectEngagementInvitation,
            StartEngagementByAcceptingInvitationTask,
            StartEngagementFromOpportunityTask,
            StartOpportunityFromEngagementTask,
            StartProspectingFromEngagementTask,
            StartCustomerAccountBulkJob,
            StartOpportunityBulkJob,
            StartResourceSnapshotJob,
            StopResourceSnapshotJob,
            SubmitOpportunity,
            TagResource,
            UntagResource,
            UpdateEngagementContext,
            UpdateCustomerAccount,
            UpdateOpportunity
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![GetAwsOpportunitySummary],
        "Catalog, RelatedOpportunityIdentifier",
    ),
    Group::context(
        ops![
            GetEngagement,
            GetEngagementInvitation,
            GetOpportunity,
            ListEngagementMembers
        ],
        "Catalog, Identifier",
    ),
    Group::context(
        ops![GetProspectingFromEngagementTask],
        "Catalog, TaskIdentifier",
    ),
    Group::context(
        ops![GetResourceSnapshot],
        "Catalog, EngagementIdentifier, ResourceType, ResourceIdentifier, ResourceSnapshotTemplateIdentifier",
    ),
    Group::context(
        ops![GetResourceSnapshotJob],
        "Catalog, ResourceSnapshotJobIdentifier",
    ),
    Group::context(
        ops![
            GetSellingSystemSettings,
            ListEngagementByAcceptingInvitationTasks,
            ListEngagementFromOpportunityTasks,
            ListEngagementResourceAssociations,
            ListOpportunities,
            ListOpportunityFromEngagementTasks,
            ListProspectingFromEngagementTasks,
            ListResourceSnapshotJobs
        ],
        "Catalog",
    ),
    Group::context(ops![ListEngagementInvitations], "Catalog, ParticipantType"),
    Group::context(ops![ListResourceSnapshots], "Catalog, EngagementIdentifier"),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
    Group::defer(
        ops![
            GetCustomerAccount,
            GetCustomerAccountBulkJob,
            GetCustomerAccountBulkJobReportUrl,
            GetCustomerAccountStatistics,
            GetOpportunityBulkJobReportUrl,
            ListCustomerAccountBulkJobResults,
            ListCustomerAccountBulkJobs,
            ListEngagementGroups,
            ListOpportunityBulkJobResults,
            ListOpportunityBulkJobs,
            SearchCustomerAccounts,
            SearchEngagements,
            SearchOpportunities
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

define_overlay!("partnercentral-selling", GROUPS, RESOURCES);
