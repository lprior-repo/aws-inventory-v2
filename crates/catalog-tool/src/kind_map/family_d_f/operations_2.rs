use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "devops-guru" => {
        "ListNotificationChannels" => "AWS::DevOpsGuru::NotificationChannel",
    },
    "direct-connect" => {
        "DescribeConnections" => "AWS::DirectConnect::Connection",
        "DescribeDirectConnectGateways" => "AWS::DirectConnect::DirectConnectGateway",
        "DescribeInterconnects" => "AWS::ApiOnly::DirectConnectInterconnect",
        "DescribeLags" => "AWS::DirectConnect::Lag",
        "ListResiliencyGroups" => "AWS::ApiOnly::DirectConnectResiliencyGroup",
    },
    "directory-service" => {
        "DescribeSnapshots" => "AWS::ApiOnly::DirectoryServiceSnapshot",
        "DescribeTrusts" => "AWS::ApiOnly::DirectoryServiceTrust",
        "ListADAssessments" => "AWS::ApiOnly::DirectoryServiceAssessment",
        "ListLogSubscriptions" => "AWS::ApiOnly::DirectoryServiceLogSubscription",
    },
    "dlm" => {
        "GetLifecyclePolicies" => "AWS::DLM::LifecyclePolicy",
    },
    "docdb-elastic" => {
        "ListClusters" => "AWS::DocDBElastic::Cluster",
        "ListClusterSnapshots" => "AWS::ApiOnly::DocDBElasticClusterSnapshot",
        "ListPendingMaintenanceActions" => "AWS::ApiOnly::DocDBElasticPendingMaintenanceAction",
    },
    "docdb" => {
        "DescribeDBClusterParameterGroups" => "AWS::DocDB::DBClusterParameterGroup",
        "DescribeDBClusterParameters" => "AWS::ApiOnly::DocDBClusterParameter",
        "DescribeDBClusterSnapshots" => "AWS::ApiOnly::DocDBDBClusterSnapshot",
        "DescribeDBClusters" => "AWS::DocDB::DBCluster",
        "DescribeDBInstances" => "AWS::ApiOnly::DocDBDBInstance",
        "DescribeDBSubnetGroups" => "AWS::DocDB::DBSubnetGroup",
        "DescribeEventSubscriptions" => "AWS::DocDB::EventSubscription",
        "DescribeGlobalClusters" => "AWS::DocDB::GlobalCluster",
        "DescribePendingMaintenanceActions" => "AWS::ApiOnly::DocDBPendingMaintenanceAction",
    },
    "drs" => {
        "DescribeJobs" => "AWS::ApiOnly::DRSJob",
    },
];
