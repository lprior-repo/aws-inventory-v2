use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "vpc-lattice" => {
        "ListDomainVerifications" => "AWS::VpcLattice::DomainVerification",
        "ListResourceConfigurations" => "AWS::VpcLattice::ResourceConfiguration",
        "ListResourceGateways" => "AWS::VpcLattice::ResourceGateway",
        "ListServiceNetworkResourceAssociations" => "AWS::VpcLattice::ServiceNetworkResourceAssociation",
        "ListServiceNetworks" => "AWS::VpcLattice::ServiceNetwork",
        "ListServices" => "AWS::VpcLattice::Service",
        "ListTargetGroups" => "AWS::VpcLattice::TargetGroup",
    },
    "waf" => {
        "ListByteMatchSets" => "AWS::WAF::ByteMatchSet",
        "ListGeoMatchSets" => "AWS::ApiOnly::WAFGeoMatchSet",
        "ListIPSets" => "AWS::WAF::IPSet",
        "ListRateBasedRules" => "AWS::ApiOnly::WAFRateBasedRule",
        "ListRegexMatchSets" => "AWS::ApiOnly::WAFRegexMatchSet",
        "ListRegexPatternSets" => "AWS::ApiOnly::WAFRegexPatternSet",
        "ListRuleGroups" => "AWS::ApiOnly::WAFRuleGroup",
        "ListRules" => "AWS::WAF::Rule",
        "ListSizeConstraintSets" => "AWS::WAF::SizeConstraintSet",
        "ListSqlInjectionMatchSets" => "AWS::WAF::SqlInjectionMatchSet",
        "ListWebACLs" => "AWS::WAF::WebACL",
        "ListXssMatchSets" => "AWS::WAF::XssMatchSet",
    },
    "waf-regional" => {
        "ListByteMatchSets" => "AWS::WAFRegional::ByteMatchSet",
    },
];
