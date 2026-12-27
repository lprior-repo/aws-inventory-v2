use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = crate::kind_map::source::canonical_rows![
    IoTSiteWise => [Project, Dashboard, AccessPolicy, Workspace, Application, Dataset, Pipeline,
        Task],
    IoTTwinMaker => [Scene, SyncJob],
];

pub(super) const API: &[ApiOnlyMapping<'static>] = &[ApiOnlyMapping {
    kind: "AWS::ApiOnly::IoTSiteWiseTimeSeries",
    reason: "Pinned CFN registry has no time-series definition type. ListTimeSeries enumerates metadata by its own timeSeriesArn even when no asset/property is attached; it never reads sample values.",
}];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "iotsitewise" => {
        IoTSiteWise::Project => [ListProjects],
        IoTSiteWise::Dashboard => [ListDashboards],
        IoTSiteWise::AccessPolicy => [ListAccessPolicies],
        IoTSiteWise::Workspace => [ListWorkspaces],
        IoTSiteWise::Application => [ListApplications],
        IoTSiteWise::Dataset => [ListDatasets],
        IoTSiteWise::Pipeline => [ListPipelines],
        IoTSiteWise::Task => [ListTasks],
        ApiOnly::IoTSiteWiseTimeSeries => [ListTimeSeries],
    },
    "iottwinmaker" => {
        IoTTwinMaker::Scene => [ListScenes],
        IoTTwinMaker::SyncJob => [ListSyncJobs],
    },
];

pub(super) const RELATIONS: &[RelationMapping<'static>] = relation_rows![
    selected_account_region => "AWS::IoTSiteWise::Application" => "workspaceName" => "AWS::IoTSiteWise::Workspace" => "name" => "IN_WORKSPACE",
    selected_account_region => "AWS::ApiOnly::IoTSiteWiseTimeSeries" => "assetId" => "AWS::IoTSiteWise::Asset" => "id" => "IN_ASSET",
    selected_account_region => "AWS::IoTSiteWise::AccessPolicy" => "resource.portal.id" => "AWS::IoTSiteWise::Portal" => "id" => "IN_PORTAL",
    selected_account_region => "AWS::IoTSiteWise::AccessPolicy" => "resource.project.id" => "AWS::IoTSiteWise::Project" => "id" => "IN_PROJECT",
];

pub(super) const REQUEST_RELATIONS: &[RelationMapping<'static>] = relation_rows![
    request_account_region => "AWS::IoTSiteWise::Project" => "portalId" => "AWS::IoTSiteWise::Portal" => "id" => "IN_PORTAL",
    request_account_region => "AWS::IoTSiteWise::Dashboard" => "projectId" => "AWS::IoTSiteWise::Project" => "id" => "IN_PROJECT",
    request_account_region => "AWS::IoTSiteWise::Pipeline" => "workspaceName" => "AWS::IoTSiteWise::Workspace" => "name" => "IN_WORKSPACE",
    request_account_region => "AWS::IoTSiteWise::Task" => "workspaceName" => "AWS::IoTSiteWise::Workspace" => "name" => "IN_WORKSPACE",
    request_account_region => "AWS::IoTTwinMaker::Scene" => "workspaceId" => "AWS::IoTTwinMaker::Workspace" => "workspaceId" => "IN_WORKSPACE",
    request_account_region => "AWS::IoTTwinMaker::SyncJob" => "workspaceId" => "AWS::IoTTwinMaker::Workspace" => "workspaceId" => "IN_WORKSPACE",
];
