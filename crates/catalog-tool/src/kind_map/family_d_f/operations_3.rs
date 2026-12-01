use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "drs",
        "DescribeLaunchConfigurationTemplates",
        "AWS::DRS::LaunchConfigurationTemplate",
    ),
    operation(
        "drs",
        "DescribeRecoveryInstances",
        "AWS::ApiOnly::DRSRecoveryInstance",
    ),
    operation(
        "drs",
        "DescribeReplicationConfigurationTemplates",
        "AWS::DRS::ReplicationConfigurationTemplate",
    ),
    operation(
        "drs",
        "DescribeSourceNetworks",
        "AWS::ApiOnly::DRSSourceNetwork",
    ),
    operation(
        "drs",
        "DescribeSourceServers",
        "AWS::ApiOnly::DRSSourceServer",
    ),
    operation("drs", "ListRecoveryPlans", "AWS::ApiOnly::DRSRecoveryPlan"),
    operation(
        "drs",
        "ListRecoveryPlanExecutions",
        "AWS::ApiOnly::DRSRecoveryPlanExecution",
    ),
    operation("dsql", "ListClusters", "AWS::DSQL::Cluster"),
    operation(
        "dynamodb-streams",
        "ListStreams",
        "AWS::ApiOnly::DynamoDBStream",
    ),
    operation(
        "ecr-public",
        "DescribeRegistries",
        "AWS::ApiOnly::ECRPublicRegistry",
    ),
    operation(
        "ecr-public",
        "DescribeRepositories",
        "AWS::ECR::PublicRepository",
    ),
    operation("ecr", "DescribeRepositories", "AWS::ECR::Repository"),
    operation(
        "ecr",
        "DescribePullThroughCacheRules",
        "AWS::ECR::PullThroughCacheRule",
    ),
    operation(
        "ecr",
        "DescribeRepositoryCreationTemplates",
        "AWS::ECR::RepositoryCreationTemplate",
    ),
    operation(
        "drs",
        "DescribeRecoverySnapshots",
        "AWS::ApiOnly::DRSRecoverySnapshot",
    ),
    operation(
        "ecr",
        "DescribeReplicationBackfillResults",
        "AWS::ApiOnly::ECRReplicationBackfillResult",
    ),
    operation("ecr", "ListImages", "AWS::ApiOnly::ECRImage"),
    operation(
        "ecr",
        "ListReplicationBackfills",
        "AWS::ApiOnly::ECRReplicationBackfill",
    ),
    operation(
        "ecr-public",
        "DescribeImageTags",
        "AWS::ApiOnly::ECRPublicImageTag",
    ),
    operation("efs", "DescribeFileSystems", "AWS::EFS::FileSystem"),
    operation("efs", "DescribeAccessPoints", "AWS::EFS::AccessPoint"),
    operation(
        "efs",
        "DescribeReplicationConfigurations",
        "AWS::ApiOnly::EFSReplicationConfiguration",
    ),
    operation("efs", "DescribeMountTargets", "AWS::EFS::MountTarget"),
    operation(
        "elastic-beanstalk",
        "DescribeApplications",
        "AWS::ElasticBeanstalk::Application",
    ),
];
