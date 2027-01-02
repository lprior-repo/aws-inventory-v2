use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "ecr" => { ApiOnly::ECRImage => [ListImages] },
    "elastic-load-balancing-v2" => {
        ElasticLoadBalancingV2::ListenerCertificate => [DescribeListenerCertificates],
        ElasticLoadBalancingV2::TrustStoreRevocation => [DescribeTrustStoreRevocations],
    },
    "emr" => { EC2::Instance => [ListInstances] },
    "eventbridge" => {
        Events::ApiDestination => [ListApiDestinations],
        Events::Archive => [ListArchives],
        Events::Connection => [ListConnections],
        Events::EventBus => [ListEventBuses],
        ApiOnly::EventsEventSource => [ListEventSources],
        ApiOnly::EventsReplay => [ListReplays],
        Events::Rule => [ListRules],
        Events::Target => [ListTargetsByRule],
    },
    "firehose" => { KinesisFirehose::DeliveryStream => [ListDeliveryStreams] },
];
