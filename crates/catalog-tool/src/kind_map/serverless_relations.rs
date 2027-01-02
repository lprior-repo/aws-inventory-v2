use crate::kind_map::MappingSource;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const SOURCE: MappingSource<'static> = MappingSource::only_relations(
    relation_rows![
        selected_arn_region => "AWS::Lambda::EventSourceMapping" => "FunctionArn" => "AWS::Lambda::Function" => "FunctionArn" => "USES_FUNCTION",
        selected_canonical_arn_region => "AWS::Lambda::EventSourceMapping" => "EventSourceArn" => "AWS::SQS::Queue" => "USES_QUEUE",
        selected_canonical_arn_region => "AWS::Lambda::Function" => "DeadLetterConfig.TargetArn" => "AWS::SQS::Queue" => "USES_DLQ",
        selected_arn_region => "AWS::Lambda::Function" => "KMSKeyArn" => "AWS::KMS::Key" => "KeyArn" => "ENCRYPTED_BY",
        selected_arn_region => "AWS::DynamoDB::Table" => "SSEDescription.KMSMasterKeyArn" => "AWS::KMS::Key" => "KeyArn" => "ENCRYPTED_BY",
    ],
);
