use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "vpc-lattice",
        "ListDomainVerifications",
        "AWS::VpcLattice::DomainVerification",
    ),
    operation(
        "vpc-lattice",
        "ListResourceConfigurations",
        "AWS::VpcLattice::ResourceConfiguration",
    ),
    operation(
        "vpc-lattice",
        "ListResourceGateways",
        "AWS::VpcLattice::ResourceGateway",
    ),
    operation(
        "vpc-lattice",
        "ListServiceNetworkResourceAssociations",
        "AWS::VpcLattice::ServiceNetworkResourceAssociation",
    ),
    operation(
        "vpc-lattice",
        "ListServiceNetworks",
        "AWS::VpcLattice::ServiceNetwork",
    ),
    operation("vpc-lattice", "ListServices", "AWS::VpcLattice::Service"),
    operation(
        "vpc-lattice",
        "ListTargetGroups",
        "AWS::VpcLattice::TargetGroup",
    ),
    operation("waf", "ListByteMatchSets", "AWS::WAF::ByteMatchSet"),
    operation("waf", "ListGeoMatchSets", "AWS::ApiOnly::WAFGeoMatchSet"),
    operation("waf", "ListIPSets", "AWS::WAF::IPSet"),
    operation(
        "waf",
        "ListRateBasedRules",
        "AWS::ApiOnly::WAFRateBasedRule",
    ),
    operation(
        "waf",
        "ListRegexMatchSets",
        "AWS::ApiOnly::WAFRegexMatchSet",
    ),
    operation(
        "waf",
        "ListRegexPatternSets",
        "AWS::ApiOnly::WAFRegexPatternSet",
    ),
    operation("waf", "ListRuleGroups", "AWS::ApiOnly::WAFRuleGroup"),
    operation("waf", "ListRules", "AWS::WAF::Rule"),
    operation(
        "waf",
        "ListSizeConstraintSets",
        "AWS::WAF::SizeConstraintSet",
    ),
    operation(
        "waf",
        "ListSqlInjectionMatchSets",
        "AWS::WAF::SqlInjectionMatchSet",
    ),
    operation("waf", "ListWebACLs", "AWS::WAF::WebACL"),
    operation("waf", "ListXssMatchSets", "AWS::WAF::XssMatchSet"),
    operation(
        "waf-regional",
        "ListByteMatchSets",
        "AWS::WAFRegional::ByteMatchSet",
    ),
];
