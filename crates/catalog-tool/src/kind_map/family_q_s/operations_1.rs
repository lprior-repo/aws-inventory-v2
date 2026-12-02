use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "redshift" => {
        "DescribeClusterSnapshots" => "AWS::ApiOnly::RedshiftSnapshot",
        "DescribeClusterParameterGroups" => "AWS::Redshift::ClusterParameterGroup",
        "DescribeClusterSecurityGroups" => "AWS::Redshift::ClusterSecurityGroup",
        "DescribeClusterSubnetGroups" => "AWS::Redshift::ClusterSubnetGroup",
        "DescribeHsmClientCertificates" => "AWS::ApiOnly::RedshiftHsmClientCertificate",
        "DescribeHsmConfigurations" => "AWS::ApiOnly::RedshiftHsmConfiguration",
        "DescribeEventSubscriptions" => "AWS::Redshift::EventSubscription",
        "DescribeReservedNodes" => "AWS::ApiOnly::RedshiftReservedNode",
        "DescribeEndpointAccess" => "AWS::Redshift::EndpointAccess",
        "DescribeRedshiftIdcApplications" => "AWS::ApiOnly::RedshiftIdcApplication",
        "DescribeIntegrations" => "AWS::Redshift::Integration",
        "DescribeScheduledActions" => "AWS::Redshift::ScheduledAction",
        "DescribeSnapshotCopyGrants" => "AWS::Redshift::SnapshotCopyGrant",
        "DescribeSnapshotSchedules" => "AWS::ApiOnly::RedshiftSnapshotSchedule",
        "DescribeUsageLimits" => "AWS::ApiOnly::RedshiftUsageLimit",
        "DescribeInboundIntegrations" => "AWS::ApiOnly::RedshiftInboundIntegration",
        "DescribeQev2IdcApplications" => "AWS::ApiOnly::RedshiftQev2IdcApplication",
        "DescribeDataSharesForProducer" => "AWS::ApiOnly::RedshiftDataShare",
        "DescribeEndpointAuthorization" => "AWS::Redshift::EndpointAuthorization",
        "DescribeReservedNodeExchangeStatus" => "AWS::ApiOnly::RedshiftReservedNodeExchange",
    },
];
