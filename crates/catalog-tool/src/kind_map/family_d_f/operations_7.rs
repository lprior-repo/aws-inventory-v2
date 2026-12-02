use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "firehose" => {
        "ListDeliveryStreams" => "AWS::KinesisFirehose::DeliveryStream",
    },
    "forecast" => {
        "ListWhatIfForecasts" => "AWS::ApiOnly::ForecastWhatIfForecast",
    },
    "frauddetector" => {
        "GetDetectors" => "AWS::FraudDetector::Detector",
        "GetEntityTypes" => "AWS::FraudDetector::EntityType",
        "GetEventTypes" => "AWS::FraudDetector::EventType",
        "GetLabels" => "AWS::FraudDetector::Label",
        "GetModels" => "AWS::ApiOnly::FraudDetectorModel",
        "GetOutcomes" => "AWS::FraudDetector::Outcome",
        "GetListsMetadata" => "AWS::FraudDetector::List",
    },
    "fsx" => {
        "DescribeBackups" => "AWS::ApiOnly::FSxBackup",
        "DescribeDataRepositoryAssociations" => "AWS::FSx::DataRepositoryAssociation",
        "DescribeFileCaches" => "AWS::FSx::FileCache",
        "DescribeFileSystems" => "AWS::FSx::FileSystem",
        "DescribeS3AccessPointAttachments" => "AWS::FSx::S3AccessPointAttachment",
        "DescribeSnapshots" => "AWS::FSx::Snapshot",
        "DescribeStorageVirtualMachines" => "AWS::FSx::StorageVirtualMachine",
        "DescribeVolumes" => "AWS::FSx::Volume",
        "DescribeClusterPeers" => "AWS::ApiOnly::FSxClusterPeer",
        "DescribeSnapmirrorPolicies" => "AWS::ApiOnly::FSxSnapmirrorPolicy",
        "DescribeSnapmirrorRelationships" => "AWS::ApiOnly::FSxSnapmirrorRelationship",
        "DescribeSnapshotPolicies" => "AWS::ApiOnly::FSxSnapshotPolicy",
        "DescribeStorageVirtualMachinePeers" => "AWS::ApiOnly::FSxStorageVirtualMachinePeer",
    },
    "ec2" => {
        "GetAssociatedIpv6PoolCidrs" => "AWS::ApiOnly::Ec2Ipv6PoolCidrAssociation",
        "GetGroupsForCapacityReservation" => "AWS::ApiOnly::Ec2CapacityReservationGroupAssociation",
        "GetTransitGatewayAttachmentPropagations" => "AWS::EC2::TransitGatewayRouteTablePropagation",
        "GetTransitGatewayRouteTableAssociations" => "AWS::EC2::TransitGatewayRouteTableAssociation",
    },
];
