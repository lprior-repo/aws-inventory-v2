use super::policy;
use crate::overlay::{Identity, IdentityField, KindClassification, MemberPath};

reviewed_service! {
    "kafka", {
        let mut clusters = policy::tagged_listing_for(
            "ClusterInfoList",
            policy::arn("ClusterArn")?,
            policy::NEXT,
            "Tags",
            &["ClusterArn", "ClusterType"],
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
                policy::bound_listing(
                    "ClientVpcConnections",
                    policy::arn("VpcConnectionArn")?,
                    policy::NEXT,
                    "ClusterArn",
                    "ListClustersV2",
                    "ClusterArn",
                    &["VpcConnectionArn", "Owner", "State"],
                )?,
            ),
            (
                "ListClusterOperationsV2",
                policy::bound_listing(
                    "ClusterOperationInfoList",
                    policy::arn("OperationArn")?,
                    policy::NEXT,
                    "ClusterArn",
                    "ListClustersV2",
                    "ClusterArn",
                    &[
                        "OperationArn",
                        "ClusterArn",
                        "OperationType",
                        "OperationState",
                    ],
                )?,
            ),
            (
                "ListTopics",
                policy::bound_listing(
                    "Topics",
                    policy::arn("TopicArn")?,
                    policy::NEXT,
                    "ClusterArn",
                    "ListClustersV2",
                    "ClusterArn",
                    &["TopicArn", "TopicName"],
                )?,
            ),
            (
                "ListChannels",
                policy::bound_listing(
                    "Channels",
                    policy::arn("ChannelArn")?,
                    policy::NEXT,
                    "ClusterArn",
                    "ListClustersV2",
                    "ClusterArn",
                    &["ChannelArn", "ChannelName"],
                )?,
            ),
            (
                "ListConfigurationRevisions",
                policy::bound_listing(
                    "Revisions",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(MemberPath::new("Arn")?),
                        IdentityField::Selected(MemberPath::new("Revision")?),
                    ]),
                    policy::NEXT,
                    "Arn",
                    "ListConfigurations",
                    "Arn",
                    &["Revision"],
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
