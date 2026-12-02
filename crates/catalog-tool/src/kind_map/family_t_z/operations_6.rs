use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "waf" => {
        "GetXssMatchSet" => "AWS::WAF::XssMatchSet",
    },
    "waf-regional" => {
        "GetByteMatchSet" => "AWS::WAFRegional::ByteMatchSet",
        "GetGeoMatchSet" => "AWS::WAFRegional::GeoMatchSet",
        "GetIPSet" => "AWS::WAFRegional::IPSet",
        "GetRateBasedRule" => "AWS::WAFRegional::RateBasedRule",
        "GetRegexMatchSet" => "AWS::ApiOnly::WAFRegionalRegexMatchSet",
        "GetRegexPatternSet" => "AWS::WAFRegional::RegexPatternSet",
        "GetRuleGroup" => "AWS::ApiOnly::WAFRegionalRuleGroup",
        "GetRule" => "AWS::WAFRegional::Rule",
        "GetSizeConstraintSet" => "AWS::WAFRegional::SizeConstraintSet",
        "GetSqlInjectionMatchSet" => "AWS::WAFRegional::SqlInjectionMatchSet",
        "GetWebACL" => "AWS::WAFRegional::WebACL",
        "GetXssMatchSet" => "AWS::WAFRegional::XssMatchSet",
    },
    "vpc-lattice" => {
        "GetDomainVerification" => "AWS::VpcLattice::DomainVerification",
        "GetResourceConfiguration" => "AWS::VpcLattice::ResourceConfiguration",
        "GetResourceGateway" => "AWS::VpcLattice::ResourceGateway",
        "GetServiceNetworkResourceAssociation" => "AWS::VpcLattice::ServiceNetworkResourceAssociation",
        "GetServiceNetwork" => "AWS::VpcLattice::ServiceNetwork",
        "GetService" => "AWS::VpcLattice::Service",
        "GetTargetGroup" => "AWS::VpcLattice::TargetGroup",
    },
];
