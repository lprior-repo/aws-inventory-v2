use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "ivs-realtime",
        "ListEncoderConfigurations",
        "AWS::IVS::EncoderConfiguration",
    ),
    operation(
        "ivs-realtime",
        "ListStorageConfigurations",
        "AWS::IVS::StorageConfiguration",
    ),
    operation("ivschat", "ListRooms", "AWS::IVSChat::Room"),
    operation(
        "ivschat",
        "ListLoggingConfigurations",
        "AWS::IVSChat::LoggingConfiguration",
    ),
    operation("kafka", "ListClustersV2", "AWS::MSK::Cluster"),
    operation("kafka", "ListConfigurations", "AWS::MSK::Configuration"),
    operation("kafka", "ListReplicators", "AWS::MSK::Replicator"),
    operation("kafka", "ListVpcConnections", "AWS::MSK::VpcConnection"),
    operation(
        "kafka",
        "ListClientVpcConnections",
        "AWS::MSK::VpcConnection",
    ),
    operation(
        "kafka",
        "ListClusterOperationsV2",
        "AWS::ApiOnly::MSKClusterOperation",
    ),
    operation(
        "kafkaconnect",
        "ListConnectors",
        "AWS::KafkaConnect::Connector",
    ),
    operation(
        "kafkaconnect",
        "ListCustomPlugins",
        "AWS::KafkaConnect::CustomPlugin",
    ),
    operation(
        "kafkaconnect",
        "ListWorkerConfigurations",
        "AWS::KafkaConnect::WorkerConfiguration",
    ),
    operation(
        "kafkaconnect",
        "DescribeCustomPlugin",
        "AWS::KafkaConnect::CustomPlugin",
    ),
    operation("kendra", "ListIndices", "AWS::Kendra::Index"),
    operation(
        "kendra-ranking",
        "ListRescoreExecutionPlans",
        "AWS::KendraRanking::ExecutionPlan",
    ),
    operation("keyspaces", "ListKeyspaces", "AWS::Cassandra::Keyspace"),
    operation("keyspaces", "ListTables", "AWS::Cassandra::Table"),
    operation("keyspaces", "GetTable", "AWS::Cassandra::Table"),
    operation(
        "keyspacesstreams",
        "ListStreams",
        "AWS::ApiOnly::KeyspacesStream",
    ),
    operation("kinesis", "ListStreams", "AWS::Kinesis::Stream"),
    operation("kinesis", "ListChannels", "AWS::Kinesis::Channel"),
];
