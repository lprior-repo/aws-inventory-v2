use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "waf-regional",
        "ListGeoMatchSets",
        "AWS::WAFRegional::GeoMatchSet",
    ),
    operation("waf-regional", "ListIPSets", "AWS::WAFRegional::IPSet"),
    operation(
        "waf-regional",
        "ListRateBasedRules",
        "AWS::WAFRegional::RateBasedRule",
    ),
    operation(
        "waf-regional",
        "ListRegexMatchSets",
        "AWS::ApiOnly::WAFRegionalRegexMatchSet",
    ),
    operation(
        "waf-regional",
        "ListRegexPatternSets",
        "AWS::WAFRegional::RegexPatternSet",
    ),
    operation(
        "waf-regional",
        "ListRuleGroups",
        "AWS::ApiOnly::WAFRegionalRuleGroup",
    ),
    operation("waf-regional", "ListRules", "AWS::WAFRegional::Rule"),
    operation(
        "waf-regional",
        "ListSizeConstraintSets",
        "AWS::WAFRegional::SizeConstraintSet",
    ),
    operation(
        "waf-regional",
        "ListSqlInjectionMatchSets",
        "AWS::WAFRegional::SqlInjectionMatchSet",
    ),
    operation("waf-regional", "ListWebACLs", "AWS::WAFRegional::WebACL"),
    operation(
        "waf-regional",
        "ListXssMatchSets",
        "AWS::WAFRegional::XssMatchSet",
    ),
    operation(
        "wellarchitected",
        "ListProfiles",
        "AWS::WellArchitected::Profile",
    ),
    operation(
        "wellarchitected",
        "ListReviewTemplates",
        "AWS::WellArchitected::ReviewTemplate",
    ),
    operation(
        "wellarchitected",
        "ListWorkloads",
        "AWS::WellArchitected::Workload",
    ),
    operation("wickr", "ListNetworks", "AWS::Wickr::Network"),
    operation("wisdom", "ListAssistants", "AWS::Wisdom::Assistant"),
    operation("wisdom", "ListKnowledgeBases", "AWS::Wisdom::KnowledgeBase"),
    operation(
        "workmail",
        "ListOrganizations",
        "AWS::ApiOnly::WorkMailOrganization",
    ),
    operation(
        "workspaces-instances",
        "ListWorkspaceInstances",
        "AWS::WorkspacesInstances::WorkspaceInstance",
    ),
    operation(
        "workspaces-thin-client",
        "ListDevices",
        "AWS::ApiOnly::WorkSpacesThinClientDevice",
    ),
    operation(
        "workspaces-thin-client",
        "ListEnvironments",
        "AWS::ApiOnly::WorkSpacesThinClientEnvironment",
    ),
];
