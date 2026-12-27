use crate::kind_map::RelationMapping;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const ENTRIES: &[RelationMapping<'static>] = relation_rows![
    selected_account_region => "AWS::DMS::MigrationProject" => "InstanceProfileArn" => "AWS::DMS::InstanceProfile" => "InstanceProfileArn" => "USES_INSTANCE_PROFILE",
    selected_account => "AWS::DataBrew::Job" => "RoleArn" => "AWS::IAM::Role" => "Arn" => "USES_ROLE",
    selected_account_region => "AWS::DataBrew::Job" => "EncryptionKeyArn" => "AWS::KMS::Key" => "KeyArn" => "ENCRYPTED_BY",
    selected_account => "AWS::DataBrew::Project" => "RoleArn" => "AWS::IAM::Role" => "Arn" => "USES_ROLE",
    selected_account => "AWS::DAX::Cluster" => "IamRoleArn" => "AWS::IAM::Role" => "Arn" => "USES_ROLE",
    selected_account_region => "AWS::Deadline::Farm" => "kmsKeyArn" => "AWS::KMS::Key" => "KeyArn" => "ENCRYPTED_BY",
    selected_account => "AWS::Deadline::Monitor" => "roleArn" => "AWS::IAM::Role" => "Arn" => "USES_ROLE",
    selected_account_region => "AWS::DRS::ReplicationConfigurationTemplate" => "ebsEncryptionKeyArn" => "AWS::KMS::Key" => "KeyArn" => "ENCRYPTED_BY",
    selected_account_region => "AWS::EC2::EIP" => "NetworkInterfaceId" => "AWS::EC2::NetworkInterface" => "NetworkInterfaceId" => "USES_NETWORK_INTERFACE",
    selected_account_region => "AWS::ECR::PullThroughCacheRule" => "credentialArn" => "AWS::SecretsManager::Secret" => "ARN" => "USES_SECRET",
    selected_account => "AWS::ECR::PullThroughCacheRule" => "customRoleArn" => "AWS::IAM::Role" => "Arn" => "USES_ROLE",
    selected_account => "AWS::ECR::RepositoryCreationTemplate" => "customRoleArn" => "AWS::IAM::Role" => "Arn" => "USES_ROLE",
    selected_account_region => "AWS::ApiOnly::EFSReplicationConfiguration" => "SourceFileSystemArn" => "AWS::EFS::FileSystem" => "FileSystemArn" => "REPLICATES_FROM",
    selected_account => "AWS::ElasticBeanstalk::Environment" => "OperationsRole" => "AWS::IAM::Role" => "Arn" => "USES_ROLE",
    selected_account_region => "AWS::Events::ApiDestination" => "ConnectionArn" => "AWS::Events::Connection" => "ConnectionArn" => "USES_CONNECTION",
    selected_account_region => "AWS::Events::Archive" => "EventSourceArn" => "AWS::Events::EventBus" => "Arn" => "ON_EVENT_BUS",
    selected_account => "AWS::Events::Rule" => "RoleArn" => "AWS::IAM::Role" => "Arn" => "USES_ROLE",
    selected_account_region => "AWS::ApiOnly::EventBridgeV2EventSource" => "EventBusArn" => "AWS::ApiOnly::EventBridgeV2EventBus" => "EventBusArn" => "ON_EVENT_BUS",
    selected_account_region => "AWS::ApiOnly::EventBridgeV2Subscriber" => "EventBusArn" => "AWS::ApiOnly::EventBridgeV2EventBus" => "EventBusArn" => "ON_EVENT_BUS",
    selected_account_region => "AWS::ApiOnly::ForecastForecast" => "PredictorArn" => "AWS::ApiOnly::ForecastPredictor" => "PredictorArn" => "USES_PREDICTOR",
];
