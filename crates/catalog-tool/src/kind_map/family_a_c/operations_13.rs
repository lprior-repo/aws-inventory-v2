use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "cloudtrail" => {
        "ListEventDataStores" => "AWS::CloudTrail::EventDataStore",
        "ListImports" => "AWS::ApiOnly::CloudTrailImport",
    },
    "cloudwatch-events" => {
        "DescribeApiDestination" => "AWS::Events::ApiDestination",
        "DescribeArchive" => "AWS::Events::Archive",
        "DescribeEventBus" => "AWS::Events::EventBus",
        "ListApiDestinations" => "AWS::Events::ApiDestination",
        "ListArchives" => "AWS::Events::Archive",
        "ListConnections" => "AWS::Events::Connection",
        "ListEventBuses" => "AWS::Events::EventBus",
        "ListEventSources" => "AWS::ApiOnly::EventsEventSource",
        "ListReplays" => "AWS::ApiOnly::EventsReplay",
        "ListRules" => "AWS::Events::Rule",
    },
    "cloudwatch-logs" => {
        "DescribeDeliveries" => "AWS::Logs::Delivery",
        "DescribeDeliveryDestinations" => "AWS::Logs::DeliveryDestination",
        "DescribeDeliverySources" => "AWS::Logs::DeliverySource",
        "DescribeDestinations" => "AWS::Logs::Destination",
        "DescribeExportTasks" => "AWS::ApiOnly::LogsExportTask",
        "DescribeImportTasks" => "AWS::ApiOnly::LogsImportTask",
        "DescribeLogGroups" => "AWS::Logs::LogGroup",
        "DescribeLogStreams" => "AWS::Logs::LogStream",
    },
];
