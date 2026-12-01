use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "timestream-influxdb",
        "GetDbCluster",
        "AWS::Timestream::InfluxDBCluster",
    ),
    operation(
        "timestream-influxdb",
        "GetDbInstance",
        "AWS::Timestream::InfluxDBInstance",
    ),
    operation(
        "timestream-influxdb",
        "GetDbParameterGroup",
        "AWS::ApiOnly::TimestreamInfluxDBParameterGroup",
    ),
    operation(
        "transfer",
        "DescribeCertificate",
        "AWS::Transfer::Certificate",
    ),
    operation("transfer", "DescribeConnector", "AWS::Transfer::Connector"),
    operation("transfer", "DescribeProfile", "AWS::Transfer::Profile"),
    operation("transfer", "DescribeServer", "AWS::Transfer::Server"),
    operation("transfer", "DescribeWebApp", "AWS::Transfer::WebApp"),
    operation("transfer", "DescribeWorkflow", "AWS::Transfer::Workflow"),
    operation("waf", "GetByteMatchSet", "AWS::WAF::ByteMatchSet"),
    operation("waf", "GetGeoMatchSet", "AWS::ApiOnly::WAFGeoMatchSet"),
    operation("waf", "GetIPSet", "AWS::WAF::IPSet"),
    operation("waf", "GetRateBasedRule", "AWS::ApiOnly::WAFRateBasedRule"),
    operation("waf", "GetRegexMatchSet", "AWS::ApiOnly::WAFRegexMatchSet"),
    operation(
        "waf",
        "GetRegexPatternSet",
        "AWS::ApiOnly::WAFRegexPatternSet",
    ),
    operation("waf", "GetRuleGroup", "AWS::ApiOnly::WAFRuleGroup"),
    operation("waf", "GetRule", "AWS::WAF::Rule"),
    operation("waf", "GetSizeConstraintSet", "AWS::WAF::SizeConstraintSet"),
    operation(
        "waf",
        "GetSqlInjectionMatchSet",
        "AWS::WAF::SqlInjectionMatchSet",
    ),
    operation("waf", "GetWebACL", "AWS::WAF::WebACL"),
];
