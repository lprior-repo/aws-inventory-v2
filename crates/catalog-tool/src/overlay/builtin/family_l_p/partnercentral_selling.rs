use super::policy::{Group, Id, Input, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptEngagementInvitation, AssignOpportunity, AssociateOpportunity, CreateCustomerAccount,
        CreateEngagement, CreateEngagementContext, CreateEngagementInvitation, CreateOpportunity,
        CreateResourceSnapshot, CreateResourceSnapshotJob, DeleteCustomerAccount,
        DeleteResourceSnapshotJob, DisassociateOpportunity, PutSellingSystemSettings,
        RejectEngagementInvitation, StartEngagementByAcceptingInvitationTask,
        StartEngagementFromOpportunityTask, StartOpportunityFromEngagementTask,
        StartProspectingFromEngagementTask, StartCustomerAccountBulkJob, StartOpportunityBulkJob,
        StartResourceSnapshotJob, StopResourceSnapshotJob, SubmitOpportunity, TagResource,
        UntagResource, UpdateEngagementContext, UpdateCustomerAccount, UpdateOpportunity,
    ],
    context("Catalog, RelatedOpportunityIdentifier") => [GetAwsOpportunitySummary],
    context("Catalog, Identifier") => [
        GetEngagement, GetEngagementInvitation, GetOpportunity, ListEngagementMembers,
    ],
    context("Catalog, TaskIdentifier") => [GetProspectingFromEngagementTask],
    context("Catalog, EngagementIdentifier, ResourceType, ResourceIdentifier, ResourceSnapshotTemplateIdentifier") => [
        GetResourceSnapshot,
    ],
    context("Catalog, ResourceSnapshotJobIdentifier") => [GetResourceSnapshotJob],
    context("Catalog") => [
        GetSellingSystemSettings, ListEngagementByAcceptingInvitationTasks,
        ListEngagementFromOpportunityTasks, ListEngagementResourceAssociations, ListOpportunities,
        ListOpportunityFromEngagementTasks, ListProspectingFromEngagementTasks,
        ListResourceSnapshotJobs,
    ],
    context("Catalog, ParticipantType") => [ListEngagementInvitations],
    context("Catalog, EngagementIdentifier") => [ListResourceSnapshots],
    context("ResourceArn") => [ListTagsForResource],
    defer("Customer-account or bulk-job data has no reviewed inventory identity and may contain sensitive partner information.") => [
        GetCustomerAccount, GetCustomerAccountBulkJob, GetCustomerAccountBulkJobReportUrl,
        GetCustomerAccountStatistics, GetOpportunityBulkJobReportUrl,
        ListCustomerAccountBulkJobResults, ListCustomerAccountBulkJobs, ListEngagementGroups,
        ListOpportunityBulkJobResults, ListOpportunityBulkJobs, SearchCustomerAccounts,
        SearchEngagements, SearchOpportunities,
    ],
};

const RESOURCES: &[Resource] = &[
    Resource {
        fixed: &[Input::String("Catalog", "AWS")],
        ..inventory!(Account "ListSolutions", "SolutionSummaries", Id::Arn("Arn"), Next,
            &["Arn", "Id", "Name", "Status", "AwsMarketplaceSolutionArn"])
    },
    Resource {
        fixed: &[Input::String("Catalog", "AWS")],
        ..inventory!(Account "ListEngagements", "EngagementSummaryList", Id::Arn("Arn"), Next,
            &["Arn", "Id"])
    },
];

define_overlay!("partnercentral-selling", GROUPS, RESOURCES);
