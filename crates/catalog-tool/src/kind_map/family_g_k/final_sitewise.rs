use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::operation;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::IoTSiteWise::Project"),
    CfnMapping::canonical("AWS::IoTSiteWise::Dashboard"),
    CfnMapping::canonical("AWS::IoTSiteWise::AccessPolicy"),
    CfnMapping::canonical("AWS::IoTSiteWise::Workspace"),
    CfnMapping::canonical("AWS::IoTSiteWise::Application"),
    CfnMapping::canonical("AWS::IoTSiteWise::Dataset"),
    CfnMapping::canonical("AWS::IoTSiteWise::Pipeline"),
    CfnMapping::canonical("AWS::IoTSiteWise::Task"),
    CfnMapping::canonical("AWS::IoTTwinMaker::Scene"),
    CfnMapping::canonical("AWS::IoTTwinMaker::SyncJob"),
];

pub(super) const API: &[ApiOnlyMapping<'static>] = &[ApiOnlyMapping {
    kind: "AWS::ApiOnly::IoTSiteWiseTimeSeries",
    reason: "Pinned CFN registry has no time-series definition type. ListTimeSeries enumerates metadata by its own timeSeriesArn even when no asset/property is attached; it never reads sample values.",
}];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = &[
    operation("iotsitewise", "ListProjects", "AWS::IoTSiteWise::Project"),
    operation(
        "iotsitewise",
        "ListDashboards",
        "AWS::IoTSiteWise::Dashboard",
    ),
    operation(
        "iotsitewise",
        "ListAccessPolicies",
        "AWS::IoTSiteWise::AccessPolicy",
    ),
    operation(
        "iotsitewise",
        "ListWorkspaces",
        "AWS::IoTSiteWise::Workspace",
    ),
    operation(
        "iotsitewise",
        "ListApplications",
        "AWS::IoTSiteWise::Application",
    ),
    operation("iotsitewise", "ListDatasets", "AWS::IoTSiteWise::Dataset"),
    operation("iotsitewise", "ListPipelines", "AWS::IoTSiteWise::Pipeline"),
    operation("iotsitewise", "ListTasks", "AWS::IoTSiteWise::Task"),
    operation(
        "iotsitewise",
        "ListTimeSeries",
        "AWS::ApiOnly::IoTSiteWiseTimeSeries",
    ),
    operation("iottwinmaker", "ListScenes", "AWS::IoTTwinMaker::Scene"),
    operation("iottwinmaker", "ListSyncJobs", "AWS::IoTTwinMaker::SyncJob"),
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
