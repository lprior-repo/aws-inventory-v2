use crate::kind_map::MappingSource;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const SOURCE: MappingSource<'static> = MappingSource::only_relations(
    relation_rows![
        selected_json_doc_arn_region => "AWS::StepFunctions::StateMachine" => "definition" => "AWS::Lambda::Function" => "FunctionArn" => "USES_FUNCTION" => 1,
    ],
);
