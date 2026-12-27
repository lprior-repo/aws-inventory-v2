use super::policy;
use crate::overlay::{Identity, IdentityField, KindClassification, MemberPath};

reviewed_service! {
    "kafka", {
        let mut clusters = listing!(
            "ClusterInfoList", policy::arn("ClusterArn")?, policy::NEXT,
            &["ClusterArn", "ClusterType"], tags: "Tags",
        )?;
        clusters.classification = Some(KindClassification {
            field: crate::overlay::MemberPath::new("ClusterType")?,
            variants: [
                ("PROVISIONED".to_owned(), "AWS::MSK::Cluster".to_owned()),
                (
                    "SERVERLESS".to_owned(),
                    "AWS::MSK::ServerlessCluster".to_owned(),
                ),
            ]
            .into_iter()
            .collect(),
        });
        let approved = vec![
            ("ListClustersV2", clusters),
            regional!(ListConfigurations => "Configurations", arn("Arn"), policy::NEXT)?,
            regional!(ListReplicators => "Replicators", arn("ReplicatorArn"), policy::NEXT)?,
            regional!(ListVpcConnections => "VpcConnections", arn(
                "VpcConnectionArn", "TargetClusterArn"
            ), policy::NEXT)?,
            (
                "ListClientVpcConnections",
                listing!(
                    "ClientVpcConnections", policy::arn("VpcConnectionArn")?, policy::NEXT,
                    &["VpcConnectionArn", "Owner", "State"],
                    bind: ("ClusterArn", "ListClustersV2", "ClusterArn"),
                )?,
            ),
            (
                "ListClusterOperationsV2",
                listing!(
                    "ClusterOperationInfoList", policy::arn("OperationArn")?, policy::NEXT,
                    &["OperationArn", "ClusterArn", "OperationType", "OperationState"],
                    bind: ("ClusterArn", "ListClustersV2", "ClusterArn"),
                )?,
            ),
            (
                "ListTopics",
                listing!(
                    "Topics", policy::arn("TopicArn")?, policy::NEXT,
                    &["TopicArn", "TopicName"],
                    bind: ("ClusterArn", "ListClustersV2", "ClusterArn"),
                )?,
            ),
            (
                "ListChannels",
                listing!(
                    "Channels", policy::arn("ChannelArn")?, policy::NEXT,
                    &["ChannelArn", "ChannelName"],
                    bind: ("ClusterArn", "ListClustersV2", "ClusterArn"),
                )?,
            ),
            (
                "ListConfigurationRevisions",
                listing!(
                    "Revisions", Identity::CorrelatedKey(vec![
                        IdentityField::Request(MemberPath::new("Arn")?),
                        IdentityField::Selected(MemberPath::new("Revision")?),
                    ]), policy::NEXT,
                    &["Revision"],
                    bind: ("Arn", "ListConfigurations", "Arn"),
                )?,
            ),
        ];
        approved
    };
    defer "Cluster, configuration, replicator, VPC connection, topic and channel summaries are metadata. Configuration revisions contain only revision/date/description and retain configuration-qualified identity. ClusterType dispatches provisioned/serverless kinds; unknown types fail closed. Explicit channel tokens are modeled without a paginator trait. Configuration bodies remain content-denied; client VPC ownership is not inferred." => [
        DescribeChannel DescribeCluster DescribeClusterOperation DescribeAssessment
        DescribeClusterOperationV2 DescribeClusterV2 DescribeConfiguration DescribeReplicator
        DescribeTopic DescribeTopicPartitions DescribeTopicReassignment DescribeVpcConnection
        GetBootstrapBrokers GetClusterPolicy GetCompatibleKafkaVersions ListAssessments
        ListTopicReassignments ListClusterOperations ListClusters ListKafkaVersions ListNodes
        ListScramSecrets ListTagsForResource
    ];
    Mutating => [
        BatchAssociateScramSecret BatchDisassociateScramSecret CreateChannel CreateCluster
        CreateClusterV2 CreateConfiguration CreateReplicator CreateTopic CreateVpcConnection
        DeleteChannel CreateAssessment DeleteCluster DeleteClusterPolicy DeleteConfiguration
        DeleteAssessment DeleteReplicator DeleteTopic DeleteVpcConnection PutClusterPolicy RebootBroker
        RejectClientVpcConnection TagResource StartTopicReassignment StopTopicReassignment UntagResource
        UpdateBrokerCount UpdateBrokerStorage UpdateBrokerType UpdateChannel UpdateClusterConfiguration
        UpdateClusterKafkaVersion UpdateConfiguration UpdateConnectivity UpdateMonitoring
        UpdateRebalancing UpdateReplicationInfo UpdateSecurity UpdateStorage UpdateTopic
    ];
    Content => [DescribeConfigurationRevision ListAssessmentFindings];
}
