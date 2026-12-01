use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("waf", "GetXssMatchSet", "AWS::WAF::XssMatchSet"),
    operation(
        "waf-regional",
        "GetByteMatchSet",
        "AWS::WAFRegional::ByteMatchSet",
    ),
    operation(
        "waf-regional",
        "GetGeoMatchSet",
        "AWS::WAFRegional::GeoMatchSet",
    ),
    operation("waf-regional", "GetIPSet", "AWS::WAFRegional::IPSet"),
    operation(
        "waf-regional",
        "GetRateBasedRule",
        "AWS::WAFRegional::RateBasedRule",
    ),
    operation(
        "waf-regional",
        "GetRegexMatchSet",
        "AWS::ApiOnly::WAFRegionalRegexMatchSet",
    ),
    operation(
        "waf-regional",
        "GetRegexPatternSet",
        "AWS::WAFRegional::RegexPatternSet",
    ),
    operation(
        "waf-regional",
        "GetRuleGroup",
        "AWS::ApiOnly::WAFRegionalRuleGroup",
    ),
    operation("waf-regional", "GetRule", "AWS::WAFRegional::Rule"),
    operation(
        "waf-regional",
        "GetSizeConstraintSet",
        "AWS::WAFRegional::SizeConstraintSet",
    ),
    operation(
        "waf-regional",
        "GetSqlInjectionMatchSet",
        "AWS::WAFRegional::SqlInjectionMatchSet",
    ),
    operation("waf-regional", "GetWebACL", "AWS::WAFRegional::WebACL"),
    operation(
        "waf-regional",
        "GetXssMatchSet",
        "AWS::WAFRegional::XssMatchSet",
    ),
    operation(
        "vpc-lattice",
        "GetDomainVerification",
        "AWS::VpcLattice::DomainVerification",
    ),
    operation(
        "vpc-lattice",
        "GetResourceConfiguration",
        "AWS::VpcLattice::ResourceConfiguration",
    ),
    operation(
        "vpc-lattice",
        "GetResourceGateway",
        "AWS::VpcLattice::ResourceGateway",
    ),
    operation(
        "vpc-lattice",
        "GetServiceNetworkResourceAssociation",
        "AWS::VpcLattice::ServiceNetworkResourceAssociation",
    ),
    operation(
        "vpc-lattice",
        "GetServiceNetwork",
        "AWS::VpcLattice::ServiceNetwork",
    ),
    operation("vpc-lattice", "GetService", "AWS::VpcLattice::Service"),
    operation(
        "vpc-lattice",
        "GetTargetGroup",
        "AWS::VpcLattice::TargetGroup",
    ),
];
