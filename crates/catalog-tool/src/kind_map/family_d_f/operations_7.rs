use crate::kind_map::OperationMapping;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    OperationMapping {
        service: "firehose",
        operation: "ListDeliveryStreams",
        kind: "AWS::KinesisFirehose::DeliveryStream",
    },
    OperationMapping {
        service: "forecast",
        operation: "ListWhatIfForecasts",
        kind: "AWS::ApiOnly::ForecastWhatIfForecast",
    },
    OperationMapping {
        service: "frauddetector",
        operation: "GetDetectors",
        kind: "AWS::FraudDetector::Detector",
    },
    OperationMapping {
        service: "frauddetector",
        operation: "GetEntityTypes",
        kind: "AWS::FraudDetector::EntityType",
    },
    OperationMapping {
        service: "frauddetector",
        operation: "GetEventTypes",
        kind: "AWS::FraudDetector::EventType",
    },
    OperationMapping {
        service: "frauddetector",
        operation: "GetLabels",
        kind: "AWS::FraudDetector::Label",
    },
    OperationMapping {
        service: "frauddetector",
        operation: "GetModels",
        kind: "AWS::ApiOnly::FraudDetectorModel",
    },
    OperationMapping {
        service: "frauddetector",
        operation: "GetOutcomes",
        kind: "AWS::FraudDetector::Outcome",
    },
    OperationMapping {
        service: "frauddetector",
        operation: "GetListsMetadata",
        kind: "AWS::FraudDetector::List",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeBackups",
        kind: "AWS::ApiOnly::FSxBackup",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeDataRepositoryAssociations",
        kind: "AWS::FSx::DataRepositoryAssociation",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeFileCaches",
        kind: "AWS::FSx::FileCache",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeFileSystems",
        kind: "AWS::FSx::FileSystem",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeS3AccessPointAttachments",
        kind: "AWS::FSx::S3AccessPointAttachment",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeSnapshots",
        kind: "AWS::FSx::Snapshot",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeStorageVirtualMachines",
        kind: "AWS::FSx::StorageVirtualMachine",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeVolumes",
        kind: "AWS::FSx::Volume",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeClusterPeers",
        kind: "AWS::ApiOnly::FSxClusterPeer",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeSnapmirrorPolicies",
        kind: "AWS::ApiOnly::FSxSnapmirrorPolicy",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeSnapmirrorRelationships",
        kind: "AWS::ApiOnly::FSxSnapmirrorRelationship",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeSnapshotPolicies",
        kind: "AWS::ApiOnly::FSxSnapshotPolicy",
    },
    OperationMapping {
        service: "fsx",
        operation: "DescribeStorageVirtualMachinePeers",
        kind: "AWS::ApiOnly::FSxStorageVirtualMachinePeer",
    },
    OperationMapping {
        service: "ec2",
        operation: "GetAssociatedIpv6PoolCidrs",
        kind: "AWS::ApiOnly::Ec2Ipv6PoolCidrAssociation",
    },
    OperationMapping {
        service: "ec2",
        operation: "GetGroupsForCapacityReservation",
        kind: "AWS::ApiOnly::Ec2CapacityReservationGroupAssociation",
    },
    OperationMapping {
        service: "ec2",
        operation: "GetTransitGatewayAttachmentPropagations",
        kind: "AWS::EC2::TransitGatewayRouteTablePropagation",
    },
    OperationMapping {
        service: "ec2",
        operation: "GetTransitGatewayRouteTableAssociations",
        kind: "AWS::EC2::TransitGatewayRouteTableAssociation",
    },
];
