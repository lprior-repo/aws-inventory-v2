use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "lightsail" => {
        "GetInstances" => "AWS::Lightsail::Instance",
        "GetDisks" => "AWS::Lightsail::Disk",
        "GetDiskSnapshots" => "AWS::Lightsail::DiskSnapshot",
        "GetInstanceSnapshots" => "AWS::Lightsail::InstanceSnapshot",
        "GetLoadBalancers" => "AWS::Lightsail::LoadBalancer",
        "GetRelationalDatabaseSnapshots" => "AWS::Lightsail::DatabaseSnapshot",
        "GetStaticIps" => "AWS::Lightsail::StaticIp",
        "GetDomains" => "AWS::Lightsail::Domain",
        "GetDistributions" => "AWS::Lightsail::Distribution",
        "GetBuckets" => "AWS::Lightsail::Bucket",
        "GetCertificates" => "AWS::Lightsail::Certificate",
        "GetAlarms" => "AWS::Lightsail::Alarm",
    },
    "location" => {
        "ListGeofenceCollections" => "AWS::Location::GeofenceCollection",
        "ListMaps" => "AWS::Location::Map",
        "ListPlaceIndexes" => "AWS::Location::PlaceIndex",
        "ListRouteCalculators" => "AWS::Location::RouteCalculator",
        "ListTrackers" => "AWS::Location::Tracker",
    },
    "lookoutequipment" => {
        "ListDatasets" => "AWS::ApiOnly::LookoutEquipmentDataset",
        "ListInferenceSchedulers" => "AWS::LookoutEquipment::InferenceScheduler",
        "ListModels" => "AWS::ApiOnly::LookoutEquipmentModel",
    },
];
