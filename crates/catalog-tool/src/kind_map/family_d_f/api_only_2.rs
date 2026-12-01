use crate::kind_map::ApiOnlyMapping;

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventBridgeV2EventSource",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventBridgeEventBus",
        reason: "Distinct API-managed EventBridgeEventBus resource identified by @Arn in events DescribeEventBus EventBus. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventBridgeEventSource",
        reason: "Distinct API-managed EventBridgeEventSource resource identified by @Arn in events DescribeEventSource EventSource. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventBridgeEventRule",
        reason: "Distinct API-managed EventBridgeEventRule resource identified by @Arn in events DescribeRule Rule. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventBridgeEndpoint",
        reason: "Distinct API-managed EventBridgeEndpoint resource identified by @Arn in events DescribeEndpoint Endpoint. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventBridgeV2Subscriber",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventsEventSource",
        reason: "EventBridge partner event-source metadata keyed by Arn is a source registration rather than an EventBus; no exact pinned CFN event-source type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventsReplay",
        reason: "Retained EventBridge archive replay execution metadata keyed by ReplayName is not an archive or event bus definition; no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::FISExperiment",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastDatasetImportJob",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastExplainability",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastExplainabilityExport",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastForecast",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastForecastExportJob",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastMonitor",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastPredictor",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastPredictorBacktestExportJob",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastWhatIfAnalysis",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastWhatIfForecast",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ForecastWhatIfForecastExport",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::FraudDetectorModel",
        reason: "Trainable Fraud Detector model definition is not a SageMaker model or imported external endpoint; no pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::FSxBackup",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::FSxClusterPeer",
        reason: "FSx for ONTAP cluster peers have distinct peering identifiers and are not FSx file systems.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::FSxSnapmirrorPolicy",
        reason: "FSx SnapMirror policies are file-system configuration resources with no exact pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::FSxSnapmirrorRelationship",
        reason: "FSx SnapMirror relationships are replication configuration resources, distinct from their source and destination volumes.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::FSxSnapshotPolicy",
        reason: "FSx snapshot policies are ONTAP configuration resources with no exact pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::FSxStorageVirtualMachinePeer",
        reason: "FSx storage virtual machine peers are distinct peering resources, not the storage virtual machine itself.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventBridgeV2ResourcePolicy",
        reason: "An EventBridge V2 event-bus resource policy summary is an account-owned security configuration distinct from its event bus; the pinned CFN registry has no policy resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EVSVmEntitlement",
        reason: "An EVS VM entitlement is an account-owned license assignment distinct from its environment and connector; the pinned CFN registry has no entitlement resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::Ec2Ipv6PoolCidrAssociation",
        reason: "An EC2 IPv6 pool CIDR association is an account-owned address allocation of a CIDR within an IPv6 pool; the pinned CFN registry has no standalone pool-association resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::Ec2CapacityReservationGroupAssociation",
        reason: "An EC2 capacity reservation group association is an account-owned membership of a capacity reservation in a capacity reservation group; the pinned CFN registry has no standalone group-association resource type.",
    },
];
