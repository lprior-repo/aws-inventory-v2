use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "resiliencehub" => {
        "ListApps" => "AWS::ResilienceHub::App",
        "ListResiliencyPolicies" => "AWS::ResilienceHub::ResiliencyPolicy",
        "ListAppAssessments" => "AWS::ApiOnly::ResilienceHubAppAssessment",
        "ListRecommendationTemplates" => "AWS::ApiOnly::ResilienceHubRecommendationTemplate",
    },
    "resiliencehubv2" => {
        "ListSystems" => "AWS::ApiOnly::ResilienceHubSystem",
        "ListServices" => "AWS::ApiOnly::ResilienceHubService",
        "ListPolicies" => "AWS::ApiOnly::ResilienceHubPolicy",
        "ListDependencies" => "AWS::ApiOnly::ResilienceHubDependency",
    },
    "resource-explorer-2" => {
        "ListViews" => "AWS::ResourceExplorer2::View",
        "GetIndex" => "AWS::ResourceExplorer2::Index",
        "ListStreamingAccessForServices" => "AWS::ApiOnly::ResourceExplorerStreamingAccess",
    },
    "resource-groups" => {
        "ListGroups" => "AWS::ResourceGroups::Group",
        "ListTagSyncTasks" => "AWS::ApiOnly::ResourceGroupTagSyncTask",
    },
    "rolesanywhere" => {
        "ListCrls" => "AWS::RolesAnywhere::CRL",
        "ListProfiles" => "AWS::RolesAnywhere::Profile",
        "ListTrustAnchors" => "AWS::RolesAnywhere::TrustAnchor",
        "ListSubjects" => "AWS::ApiOnly::RolesAnywhereSubject",
    },
    "route53-recovery-control-config" => {
        "ListClusters" => "AWS::Route53RecoveryControl::Cluster",
        "ListControlPanels" => "AWS::Route53RecoveryControl::ControlPanel",
        "ListRoutingControls" => "AWS::Route53RecoveryControl::RoutingControl",
    },
];
