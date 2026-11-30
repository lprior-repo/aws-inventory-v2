use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "firehose",
        "ListDeliveryStreams",
        "AWS::KinesisFirehose::DeliveryStream",
    ),
    operation(
        "forecast",
        "ListWhatIfForecasts",
        "AWS::ApiOnly::ForecastWhatIfForecast",
    ),
    operation(
        "frauddetector",
        "GetDetectors",
        "AWS::FraudDetector::Detector",
    ),
    operation(
        "frauddetector",
        "GetEntityTypes",
        "AWS::FraudDetector::EntityType",
    ),
    operation(
        "frauddetector",
        "GetEventTypes",
        "AWS::FraudDetector::EventType",
    ),
    operation("frauddetector", "GetLabels", "AWS::FraudDetector::Label"),
    operation(
        "frauddetector",
        "GetModels",
        "AWS::ApiOnly::FraudDetectorModel",
    ),
    operation(
        "frauddetector",
        "GetOutcomes",
        "AWS::FraudDetector::Outcome",
    ),
    operation(
        "frauddetector",
        "GetListsMetadata",
        "AWS::FraudDetector::List",
    ),
    operation("fsx", "DescribeBackups", "AWS::ApiOnly::FSxBackup"),
    operation(
        "fsx",
        "DescribeDataRepositoryAssociations",
        "AWS::FSx::DataRepositoryAssociation",
    ),
    operation("fsx", "DescribeFileCaches", "AWS::FSx::FileCache"),
    operation("fsx", "DescribeFileSystems", "AWS::FSx::FileSystem"),
    operation(
        "fsx",
        "DescribeS3AccessPointAttachments",
        "AWS::FSx::S3AccessPointAttachment",
    ),
    operation("fsx", "DescribeSnapshots", "AWS::FSx::Snapshot"),
    operation(
        "fsx",
        "DescribeStorageVirtualMachines",
        "AWS::FSx::StorageVirtualMachine",
    ),
    operation("fsx", "DescribeVolumes", "AWS::FSx::Volume"),
];
