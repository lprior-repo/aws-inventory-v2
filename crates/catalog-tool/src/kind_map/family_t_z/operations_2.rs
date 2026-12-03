use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "waf-regional" => {
        "ListGeoMatchSets" => "AWS::WAFRegional::GeoMatchSet",
        "ListIPSets" => "AWS::WAFRegional::IPSet",
        "ListRateBasedRules" => "AWS::WAFRegional::RateBasedRule",
        "ListRegexMatchSets" => "AWS::ApiOnly::WAFRegionalRegexMatchSet",
        "ListRegexPatternSets" => "AWS::WAFRegional::RegexPatternSet",
        "ListRuleGroups" => "AWS::ApiOnly::WAFRegionalRuleGroup",
        "ListRules" => "AWS::WAFRegional::Rule",
        "ListSizeConstraintSets" => "AWS::WAFRegional::SizeConstraintSet",
        "ListSqlInjectionMatchSets" => "AWS::WAFRegional::SqlInjectionMatchSet",
        "ListWebACLs" => "AWS::WAFRegional::WebACL",
        "ListXssMatchSets" => "AWS::WAFRegional::XssMatchSet",
    },
    "wellarchitected" => {
        "ListProfiles" => "AWS::WellArchitected::Profile",
        "ListReviewTemplates" => "AWS::WellArchitected::ReviewTemplate",
        "ListWorkloads" => "AWS::WellArchitected::Workload",
    },
    "wickr" => {
        "ListNetworks" => "AWS::Wickr::Network",
    },
    "wisdom" => {
        "ListAssistants" => "AWS::Wisdom::Assistant",
        "ListKnowledgeBases" => "AWS::Wisdom::KnowledgeBase",
    },
    "workmail" => {
        "ListOrganizations" => "AWS::ApiOnly::WorkMailOrganization",
    },
    "workspaces-instances" => {
        "ListWorkspaceInstances" => "AWS::WorkspacesInstances::WorkspaceInstance",
    },
    "workspaces-thin-client" => {
        "ListDevices" => "AWS::ApiOnly::WorkSpacesThinClientDevice",
        "ListEnvironments" => "AWS::ApiOnly::WorkSpacesThinClientEnvironment",
    },
];
