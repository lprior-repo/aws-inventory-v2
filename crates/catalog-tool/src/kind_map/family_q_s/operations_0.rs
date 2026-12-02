use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "qbusiness" => {
        "ListApplications" => "AWS::QBusiness::Application",
        "ListRetrievers" => "AWS::QBusiness::Retriever",
    },
    "qconnect" => {
        "ListAssistants" => "AWS::Wisdom::Assistant",
        "ListKnowledgeBases" => "AWS::Wisdom::KnowledgeBase",
        "ListAssistantAssociations" => "AWS::Wisdom::AssistantAssociation",
    },
    "quicksight" => {
        "ListAnalyses" => "AWS::QuickSight::Analysis",
        "ListDashboards" => "AWS::QuickSight::Dashboard",
        "ListDataSets" => "AWS::QuickSight::DataSet",
        "ListDataSources" => "AWS::QuickSight::DataSource",
        "ListFolders" => "AWS::QuickSight::Folder",
        "ListThemes" => "AWS::QuickSight::Theme",
        "ListNamespaces" => "AWS::ApiOnly::QuickSightNamespace",
        "ListVPCConnections" => "AWS::QuickSight::VPCConnection",
        "ListCustomPermissions" => "AWS::QuickSight::CustomPermissions",
        "ListApprovalPolicies" => "AWS::QuickSight::ApprovalPolicy",
    },
    "ram" => {
        "GetResourceShares" => "AWS::RAM::ResourceShare",
        "GetResourceShareInvitations" => "AWS::ApiOnly::RAMResourceShareInvitation",
        "ListPermissionAssociations" => "AWS::ApiOnly::RAMPermissionAssociation",
        "ListSourceAssociations" => "AWS::ApiOnly::RAMSourceAssociation",
        "ListReplacePermissionAssociationsWork" => "AWS::ApiOnly::RAMPermissionReplacement",
    },
];
