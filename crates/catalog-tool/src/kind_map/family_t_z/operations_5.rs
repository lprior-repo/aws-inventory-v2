use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "timestream-influxdb" => {
        "GetDbCluster" => "AWS::Timestream::InfluxDBCluster",
        "GetDbInstance" => "AWS::Timestream::InfluxDBInstance",
        "GetDbParameterGroup" => "AWS::ApiOnly::TimestreamInfluxDBParameterGroup",
    },
    "transfer" => {
        "DescribeCertificate" => "AWS::Transfer::Certificate",
        "DescribeConnector" => "AWS::Transfer::Connector",
        "DescribeProfile" => "AWS::Transfer::Profile",
        "DescribeServer" => "AWS::Transfer::Server",
        "DescribeWebApp" => "AWS::Transfer::WebApp",
        "DescribeWorkflow" => "AWS::Transfer::Workflow",
    },
    "waf" => {
        "GetByteMatchSet" => "AWS::WAF::ByteMatchSet",
        "GetGeoMatchSet" => "AWS::ApiOnly::WAFGeoMatchSet",
        "GetIPSet" => "AWS::WAF::IPSet",
        "GetRateBasedRule" => "AWS::ApiOnly::WAFRateBasedRule",
        "GetRegexMatchSet" => "AWS::ApiOnly::WAFRegexMatchSet",
        "GetRegexPatternSet" => "AWS::ApiOnly::WAFRegexPatternSet",
        "GetRuleGroup" => "AWS::ApiOnly::WAFRuleGroup",
        "GetRule" => "AWS::WAF::Rule",
        "GetSizeConstraintSet" => "AWS::WAF::SizeConstraintSet",
        "GetSqlInjectionMatchSet" => "AWS::WAF::SqlInjectionMatchSet",
        "GetWebACL" => "AWS::WAF::WebACL",
    },
];
