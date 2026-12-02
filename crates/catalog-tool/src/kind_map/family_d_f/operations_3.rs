use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "drs" => {
        "DescribeLaunchConfigurationTemplates" => "AWS::DRS::LaunchConfigurationTemplate",
        "DescribeRecoveryInstances" => "AWS::ApiOnly::DRSRecoveryInstance",
        "DescribeReplicationConfigurationTemplates" => "AWS::DRS::ReplicationConfigurationTemplate",
        "DescribeSourceNetworks" => "AWS::ApiOnly::DRSSourceNetwork",
        "DescribeSourceServers" => "AWS::ApiOnly::DRSSourceServer",
        "ListRecoveryPlans" => "AWS::ApiOnly::DRSRecoveryPlan",
        "ListRecoveryPlanExecutions" => "AWS::ApiOnly::DRSRecoveryPlanExecution",
    },
    "dsql" => {
        "ListClusters" => "AWS::DSQL::Cluster",
    },
    "dynamodb-streams" => {
        "ListStreams" => "AWS::ApiOnly::DynamoDBStream",
    },
    "ecr-public" => {
        "DescribeRegistries" => "AWS::ApiOnly::ECRPublicRegistry",
        "DescribeRepositories" => "AWS::ECR::PublicRepository",
    },
    "ecr" => {
        "DescribeRepositories" => "AWS::ECR::Repository",
        "DescribePullThroughCacheRules" => "AWS::ECR::PullThroughCacheRule",
        "DescribeRepositoryCreationTemplates" => "AWS::ECR::RepositoryCreationTemplate",
    },
    "drs" => {
        "DescribeRecoverySnapshots" => "AWS::ApiOnly::DRSRecoverySnapshot",
    },
    "ecr" => {
        "DescribeReplicationBackfillResults" => "AWS::ApiOnly::ECRReplicationBackfillResult",
        "ListImages" => "AWS::ApiOnly::ECRImage",
        "ListReplicationBackfills" => "AWS::ApiOnly::ECRReplicationBackfill",
    },
    "ecr-public" => {
        "DescribeImageTags" => "AWS::ApiOnly::ECRPublicImageTag",
    },
    "efs" => {
        "DescribeFileSystems" => "AWS::EFS::FileSystem",
        "DescribeAccessPoints" => "AWS::EFS::AccessPoint",
        "DescribeReplicationConfigurations" => "AWS::ApiOnly::EFSReplicationConfiguration",
        "DescribeMountTargets" => "AWS::EFS::MountTarget",
    },
    "elastic-beanstalk" => {
        "DescribeApplications" => "AWS::ElasticBeanstalk::Application",
    },
];
