use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "redshift" => {
        "DescribeTableRestoreStatus" => "AWS::ApiOnly::RedshiftTableRestore",
        "DescribeClusterDbRevisions" => "AWS::Redshift::Cluster",
        "ListRecommendations" => "AWS::ApiOnly::RedshiftRecommendation",
    },
    "redshift-serverless" => {
        "ListNamespaces" => "AWS::RedshiftServerless::Namespace",
        "ListWorkgroups" => "AWS::RedshiftServerless::Workgroup",
        "ListSnapshots" => "AWS::RedshiftServerless::Snapshot",
        "ListEndpointAccess" => "AWS::ApiOnly::RedshiftServerlessEndpointAccess",
        "ListScheduledActions" => "AWS::ApiOnly::RedshiftServerlessScheduledAction",
        "ListUsageLimits" => "AWS::ApiOnly::RedshiftServerlessUsageLimit",
        "ListReservations" => "AWS::ApiOnly::RedshiftServerlessReservation",
        "ListCustomDomainAssociations" => "AWS::ApiOnly::RedshiftServerlessCustomDomainAssociation",
        "ListManagedWorkgroups" => "AWS::ApiOnly::RedshiftServerlessManagedWorkgroup",
        "ListRecoveryPoints" => "AWS::ApiOnly::RedshiftServerlessRecoveryPoint",
        "ListSnapshotCopyConfigurations" => "AWS::ApiOnly::RedshiftServerlessSnapshotCopyConfiguration",
        "ListTableRestoreStatus" => "AWS::ApiOnly::RedshiftServerlessTableRestore",
    },
    "rekognition" => {
        "ListCollections" => "AWS::Rekognition::Collection",
        "DescribeProjects" => "AWS::Rekognition::Project",
        "ListStreamProcessors" => "AWS::Rekognition::StreamProcessor",
        "ListMediaAnalysisJobs" => "AWS::ApiOnly::RekognitionMediaAnalysisJob",
    },
    "repostspace" => {
        "ListSpaces" => "AWS::ApiOnly::RePostSpace",
    },
];
