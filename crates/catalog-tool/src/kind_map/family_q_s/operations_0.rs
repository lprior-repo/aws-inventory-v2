use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "qbusiness",
        "ListApplications",
        "AWS::QBusiness::Application",
    ),
    operation("qbusiness", "ListRetrievers", "AWS::QBusiness::Retriever"),
    operation("qconnect", "ListAssistants", "AWS::Wisdom::Assistant"),
    operation(
        "qconnect",
        "ListKnowledgeBases",
        "AWS::Wisdom::KnowledgeBase",
    ),
    operation(
        "qconnect",
        "ListAssistantAssociations",
        "AWS::Wisdom::AssistantAssociation",
    ),
    operation("quicksight", "ListAnalyses", "AWS::QuickSight::Analysis"),
    operation("quicksight", "ListDashboards", "AWS::QuickSight::Dashboard"),
    operation("quicksight", "ListDataSets", "AWS::QuickSight::DataSet"),
    operation(
        "quicksight",
        "ListDataSources",
        "AWS::QuickSight::DataSource",
    ),
    operation("quicksight", "ListFolders", "AWS::QuickSight::Folder"),
    operation("quicksight", "ListThemes", "AWS::QuickSight::Theme"),
    operation(
        "quicksight",
        "ListNamespaces",
        "AWS::ApiOnly::QuickSightNamespace",
    ),
    operation(
        "quicksight",
        "ListVPCConnections",
        "AWS::QuickSight::VPCConnection",
    ),
    operation(
        "quicksight",
        "ListCustomPermissions",
        "AWS::QuickSight::CustomPermissions",
    ),
    operation(
        "quicksight",
        "ListApprovalPolicies",
        "AWS::QuickSight::ApprovalPolicy",
    ),
    operation("ram", "GetResourceShares", "AWS::RAM::ResourceShare"),
    operation(
        "ram",
        "GetResourceShareInvitations",
        "AWS::ApiOnly::RAMResourceShareInvitation",
    ),
    operation(
        "ram",
        "ListPermissionAssociations",
        "AWS::ApiOnly::RAMPermissionAssociation",
    ),
    operation(
        "ram",
        "ListSourceAssociations",
        "AWS::ApiOnly::RAMSourceAssociation",
    ),
    operation(
        "ram",
        "ListReplacePermissionAssociationsWork",
        "AWS::ApiOnly::RAMPermissionReplacement",
    ),
];
