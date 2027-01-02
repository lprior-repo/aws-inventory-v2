use crate::kind_map::MappingSource;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const SOURCE: MappingSource<'static> = MappingSource::only_relations(
    relation_rows![
        selected_arn_region => "AWS::StepFunctions::StateMachine" => "roleArn" => "AWS::IAM::Role" => "Arn" => "ASSUMES_ROLE",
        selected_arn_region => "AWS::Lambda::EventSourceMapping" => "FunctionArn" => "AWS::Lambda::Function" => "FunctionArn" => "USES_FUNCTION",
        selected_arn_region => "AWS::Lambda::EventSourceMapping" => "EventSourceArn" => "AWS::SQS::Queue" => "QueueArn" => "USES_QUEUE",
        selected_arn_region => "AWS::Lambda::Function" => "DeadLetterConfig.TargetArn" => "AWS::SQS::Queue" => "QueueArn" => "USES_DLQ",
        selected_arn_region => "AWS::Lambda::Function" => "KmsKeyArn" => "AWS::KMS::Key" => "KeyArn" => "ENCRYPTED_BY",
        selected_account_region => "AWS::SNS::Subscription" => "TopicArn" => "AWS::SNS::Topic" => "TopicArn" => "USES_TOPIC",
        selected_arn_region => "AWS::SNS::Subscription" => "Endpoint" => "AWS::SQS::Queue" => "QueueArn" => "USES_QUEUE",
        selected_arn_region => "AWS::SNS::Subscription" => "Endpoint" => "AWS::Lambda::Function" => "FunctionArn" => "USES_FUNCTION",
        selected_arn_region => "AWS::SQS::Queue" => "Attributes.KmsMasterKeyId" => "AWS::KMS::Key" => "KeyArn" => "ENCRYPTED_BY",
        selected_arn_region => "AWS::DynamoDB::Table" => "SSEDescription.KMSMasterKeyArn" => "AWS::KMS::Key" => "KeyArn" => "ENCRYPTED_BY",
        selected_arn_region => "AWS::Events::Target" => "Arn" => "AWS::Lambda::Function" => "FunctionArn" => "USES_FUNCTION",
        selected_arn_region => "AWS::Events::Target" => "Arn" => "AWS::SQS::Queue" => "QueueArn" => "USES_QUEUE",
        selected_arn_region => "AWS::Events::Target" => "Arn" => "AWS::SNS::Topic" => "TopicArn" => "USES_TOPIC",
        selected_arn_region => "AWS::Events::Target" => "DeadLetterConfig.Arn" => "AWS::SQS::Queue" => "QueueArn" => "USES_DLQ",
    ],
);
