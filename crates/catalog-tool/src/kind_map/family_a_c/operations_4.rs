use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "applicationcostprofiler" => {
        "ListReportDefinitions" => "AWS::ApiOnly::ApplicationCostProfilerReportDefinition",
    },
    "apprunner" => {
        "DescribeAutoScalingConfiguration" => "AWS::AppRunner::AutoScalingConfiguration",
        "DescribeObservabilityConfiguration" => "AWS::AppRunner::ObservabilityConfiguration",
        "DescribeVpcConnector" => "AWS::AppRunner::VpcConnector",
        "DescribeVpcIngressConnection" => "AWS::AppRunner::VpcIngressConnection",
        "ListAutoScalingConfigurations" => "AWS::AppRunner::AutoScalingConfiguration",
        "ListConnections" => "AWS::ApiOnly::AppRunnerConnection",
        "ListObservabilityConfigurations" => "AWS::AppRunner::ObservabilityConfiguration",
        "ListServices" => "AWS::AppRunner::Service",
        "ListVpcConnectors" => "AWS::AppRunner::VpcConnector",
        "ListVpcIngressConnections" => "AWS::AppRunner::VpcIngressConnection",
    },
    "appstream" => {
        "DescribeAppBlockBuilders" => "AWS::AppStream::AppBlockBuilder",
        "DescribeAppBlocks" => "AWS::AppStream::AppBlock",
        "DescribeApplications" => "AWS::AppStream::Application",
        "DescribeEntitlements" => "AWS::AppStream::Entitlement",
        "DescribeFleets" => "AWS::AppStream::Fleet",
        "DescribeImageBuilders" => "AWS::AppStream::ImageBuilder",
        "DescribeImages" => "AWS::ApiOnly::AppStreamImage",
        "DescribeStacks" => "AWS::AppStream::Stack",
        "DescribeUsageReportSubscriptions" => "AWS::ApiOnly::AppStreamUsageReportSubscription",
    },
];
