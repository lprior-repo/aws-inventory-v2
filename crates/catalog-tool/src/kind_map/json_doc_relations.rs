use crate::kind_map::MappingSource;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const SOURCE: MappingSource<'static> = MappingSource::only_relations(
    relation_rows![
        selected_json_doc_arn_region => "AWS::SQS::Queue" => "Attributes.RedrivePolicy" => "AWS::SQS::Queue" => "QueueArn" => "USES_DLQ" => 0,
        selected_json_doc_arn_region => "AWS::SNS::Subscription" => "Attributes.RedrivePolicy" => "AWS::SQS::Queue" => "QueueArn" => "USES_DLQ" => 0,
        selected_json_doc_arn_region => "AWS::StepFunctions::StateMachine" => "Definition" => "AWS::Lambda::Function" => "FunctionArn" => "USES_FUNCTION" => 1,
        selected_json_doc_arn_region => "AWS::StepFunctions::StateMachine" => "Definition" => "AWS::SQS::Queue" => "QueueArn" => "USES_QUEUE" => 1,
        selected_json_doc_arn_region => "AWS::StepFunctions::StateMachine" => "Definition" => "AWS::SNS::Topic" => "TopicArn" => "USES_TOPIC" => 1,
        selected_json_doc_arn_region => "AWS::StepFunctions::StateMachine" => "Definition" => "AWS::DynamoDB::Table" => "TableArn" => "USES_TABLE" => 1,
        selected_json_doc_arn_region => "AWS::StepFunctions::StateMachine" => "Definition" => "AWS::StepFunctions::StateMachine" => "StateMachineArn" => "USES_STATE_MACHINE" => 1,
    ],
);
