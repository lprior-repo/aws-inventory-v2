use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("lightsail", "GetInstances", "AWS::Lightsail::Instance"),
    operation("lightsail", "GetDisks", "AWS::Lightsail::Disk"),
    operation(
        "lightsail",
        "GetDiskSnapshots",
        "AWS::Lightsail::DiskSnapshot",
    ),
    operation(
        "lightsail",
        "GetInstanceSnapshots",
        "AWS::Lightsail::InstanceSnapshot",
    ),
    operation(
        "lightsail",
        "GetLoadBalancers",
        "AWS::Lightsail::LoadBalancer",
    ),
    operation(
        "lightsail",
        "GetRelationalDatabaseSnapshots",
        "AWS::Lightsail::DatabaseSnapshot",
    ),
    operation("lightsail", "GetStaticIps", "AWS::Lightsail::StaticIp"),
    operation("lightsail", "GetDomains", "AWS::Lightsail::Domain"),
    operation(
        "lightsail",
        "GetDistributions",
        "AWS::Lightsail::Distribution",
    ),
    operation("lightsail", "GetBuckets", "AWS::Lightsail::Bucket"),
    operation(
        "lightsail",
        "GetCertificates",
        "AWS::Lightsail::Certificate",
    ),
    operation("lightsail", "GetAlarms", "AWS::Lightsail::Alarm"),
    operation(
        "location",
        "ListGeofenceCollections",
        "AWS::Location::GeofenceCollection",
    ),
    operation("location", "ListMaps", "AWS::Location::Map"),
    operation("location", "ListPlaceIndexes", "AWS::Location::PlaceIndex"),
    operation(
        "location",
        "ListRouteCalculators",
        "AWS::Location::RouteCalculator",
    ),
    operation("location", "ListTrackers", "AWS::Location::Tracker"),
    operation(
        "lookoutequipment",
        "ListDatasets",
        "AWS::ApiOnly::LookoutEquipmentDataset",
    ),
    operation(
        "lookoutequipment",
        "ListInferenceSchedulers",
        "AWS::LookoutEquipment::InferenceScheduler",
    ),
    operation(
        "lookoutequipment",
        "ListModels",
        "AWS::ApiOnly::LookoutEquipmentModel",
    ),
];
