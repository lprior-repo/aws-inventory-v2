use super::{Context, RelationshipPlan, SweepError, UnresolvedReference};
use inventory_core::catalog::runtime::{JsonDocKind, JsonDocPlan, RelationScope};
use inventory_core::inventory::{Kind, Relation, ResourceKey};
use inventory_core::record::ValueRef;
use std::collections::HashSet;

const MAX_BYTES: usize = 1_048_576;
const MAX_REFS: usize = 256;
const MAX_DEPTH: usize = 32;

impl<T: AsRef<ResourceKey>> Context<'_, T> {
    pub(super) fn append_json_doc(
        &self,
        relation: &RelationshipPlan,
        output: &mut Vec<UnresolvedReference>,
        limit: usize,
    ) -> Result<(), SweepError> {
        let Some(doc) = &relation.json_doc else { return Ok(()) };
        let Some(value) = self.value(relation.source, &relation.source_path)? else { return Ok(()) };
        let ValueRef::Text(text) = value else { return Ok(()) };
        if text.len() > MAX_BYTES { return Ok(()) }
        let Ok(root) = serde_json::from_str::<serde_json::Value>(text) else { return Ok(()) };
        let mut seen = HashSet::new();
        for (value, target_kind, target_path, rel, scope) in extract(doc, &root)? {
            if seen.insert((target_kind.clone(), value.clone())) {
                let mut plan = relation.clone();
                plan.scope = scope;
                plan.target_kind = target_kind.clone();
                plan.target_kinds = Box::new([target_kind.clone()]);
                plan.target_path = target_path.clone();
                plan.relation = rel.clone();
                plan.json_doc = Some(JsonDocPlan { kind: doc.kind, target_kind, target_path, relation: rel, scope });
                self.push(&plan, &value, output, limit)?;
            }
        }
        Ok(())
    }
}

type DocumentTarget = (String, Kind, Box<[inventory_core::record::FieldId]>, Relation, RelationScope);

fn extract(doc: &JsonDocPlan, root: &serde_json::Value) -> Result<Vec<DocumentTarget>, SweepError> {
    match doc.kind {
        JsonDocKind::RedrivePolicy => redrive(root),
        JsonDocKind::StateMachineDefinition => states(root),
    }
}

fn redrive(root: &serde_json::Value) -> Result<Vec<DocumentTarget>, SweepError> {
    let mut out: Vec<DocumentTarget> = Vec::new();
    if let Some(obj) = root.as_object()
        && let Some(arn) = obj.get("deadLetterTargetArn").and_then(|v| v.as_str()) {
            out.push((arn.to_owned(), Kind::parse("AWS::SQS::Queue")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_DLQ")?, RelationScope::ArnRegion));
        }
    Ok(out)
}

fn states(root: &serde_json::Value) -> Result<Vec<DocumentTarget>, SweepError> {
    let mut out = Vec::new();
    if walk_states(root, 0, &mut out).is_err() {
        return Ok(Vec::new());
    }
    Ok(out)
}

fn walk_states(node: &serde_json::Value, depth: usize, out: &mut Vec<DocumentTarget>) -> Result<(), SweepError> {
    if depth > MAX_DEPTH { return Err(SweepError::Operation("json_doc States depth exceeds bound")) }
    if out.len() >= MAX_REFS { return Err(SweepError::Operation("json_doc States reference count exceeds bound")) }
    if let Some(states) = node.get("States").and_then(|v| v.as_object()) {
        for state in states.values() {
            walk_states(state, depth.saturating_add(1), out)?;
        }
    }
    if let Some(states) = node.get("States").and_then(|v| v.as_array()) {
        for state in states { walk_states(state, depth.saturating_add(1), out)?; }
    }
    if let Some(branches) = node.get("Branches").and_then(|v| v.as_array()) {
        for branch in branches { walk_states(branch, depth.saturating_add(1), out)?; }
    }
    if let Some(processor) = node.get("ItemProcessor") { walk_states(processor, depth.saturating_add(1), out)?; }
    if let Some(iterator) = node.get("Iterator") { walk_states(iterator, depth.saturating_add(1), out)?; }
    if let Some(resource) = node.get("Resource").and_then(|v| v.as_str())
        && let Some((value, kind, target_path, rel, scope)) = resource_kind(resource, node)? {
            out.push((value, kind, target_path, rel, scope));
        }
    Ok(())
}

fn resource_kind(resource: &str, node: &serde_json::Value) -> Result<Option<DocumentTarget>, SweepError> {
    if resource.starts_with("arn:aws:lambda:") || resource.starts_with("arn:aws:lambda") {
        return Ok(Some((resource.to_owned(), Kind::parse("AWS::Lambda::Function")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_FUNCTION")?, RelationScope::ArnRegion)));
    }
    if resource == "arn:aws:states:::lambda:invoke"
        && let Some(name) = node.get("Parameters").and_then(|p| p.get("FunctionName")).and_then(|v| v.as_str()).or_else(|| node.get("Arguments").and_then(|p| p.get("FunctionName")).and_then(|v| v.as_str())) {
            return Ok(Some((name.to_owned(), Kind::parse("AWS::Lambda::Function")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_FUNCTION")?, RelationScope::AccountRegion)));
        }
    if resource.ends_with(":sqs:sendMessage")
        && let Some(url) = node.get("Parameters").and_then(|p| p.get("QueueUrl")).and_then(|v| v.as_str()) {
            return Ok(Some((url.to_owned(), Kind::parse("AWS::SQS::Queue")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_QUEUE")?, RelationScope::UrlRegion)));
        }
    if resource.ends_with(":sns:publish")
        && let Some(arn) = node.get("Parameters").and_then(|p| p.get("TopicArn")).and_then(|v| v.as_str()) {
            return Ok(Some((arn.to_owned(), Kind::parse("AWS::SNS::Topic")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_TOPIC")?, RelationScope::ArnRegion)));
        }
    if (resource.starts_with("arn:aws:dynamodb:") || resource.starts_with("arn:aws:states:::dynamodb:"))
        && let Some(table) = node.get("Parameters").and_then(|p| p.get("TableName")).and_then(|v| v.as_str()).or_else(|| node.get("Arguments").and_then(|p| p.get("TableName")).and_then(|v| v.as_str())) {
            return Ok(Some((table.to_owned(), Kind::parse("AWS::DynamoDB::Table")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_TABLE")?, RelationScope::AccountRegion)));
        }
    if resource == "arn:aws:states:::states:startExecution"
        && let Some(arn) = node.get("Parameters").and_then(|p| p.get("StateMachineArn")).and_then(|v| v.as_str()) {
            return Ok(Some((arn.to_owned(), Kind::parse("AWS::StepFunctions::StateMachine")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_STATE_MACHINE")?, RelationScope::ArnRegion)));
        }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn one_state(resource: &str) -> serde_json::Value {
        json!({"StartAt": "Task1", "States": {"Task1": {"Type": "Task", "Resource": resource, "Next": "End"}}})
    }

    #[test]
    fn task_state_lambda_arn_is_extracted() {
        let root = one_state("arn:aws:lambda:us-east-1:123456789012:function:fn:1");
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "arn:aws:lambda:us-east-1:123456789012:function:fn:1");
        assert_eq!(out[0].1.as_str(), "AWS::Lambda::Function");
    }

    #[test]
    fn parallel_branches_are_walked() {
        let root = json!({"StartAt": "P", "States": {"P": {"Type": "Parallel", "Branches": [
            {"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:lambda:us-east-1:123456789012:function:a", "End": true}}},
            {"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:lambda:us-east-1:123456789012:function:b", "End": true}}}
        ]}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn map_item_processor_is_walked() {
        let root = json!({"StartAt": "M", "States": {"M": {"Type": "Map", "ItemProcessor": {"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:lambda:us-east-1:123456789012:function:m", "End": true}}}}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn lambda_invoke_with_function_name_parameter_is_extracted() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:states:::lambda:invoke", "Parameters": {"FunctionName": "myFn"}, "End": true}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "myFn");
    }

    #[test]
    fn jsonpath_function_name_gives_no_link() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:states:::lambda:invoke", "Parameters": {"FunctionName.$": "$.fn"}, "End": true}}});
        let out = states(&root).unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn service_integration_arn_without_resource_is_not_a_link() {
        let root = one_state("arn:aws:states:::s3:getObject");
        let out = states(&root).unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn map_item_processor_each_state_gives_one_edge() {
        let root = json!({"StartAt": "M", "States": {"M": {"Type": "Map", "ItemProcessor": {"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:lambda:us-east-1:123456789012:function:m", "End": true}}}}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].4, RelationScope::ArnRegion);
    }

    #[test]
    fn lambda_name_uses_account_region_scope() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:states:::lambda:invoke", "Parameters": {"FunctionName": "myFn"}, "End": true}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].4, RelationScope::AccountRegion);
    }

    #[test]
    fn dynamodb_table_name_uses_account_region_scope() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:dynamodb:us-east-1:123456789012:table:Orders", "Parameters": {"TableName": "Orders"}, "End": true}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].4, RelationScope::AccountRegion);
    }

    #[test]
    fn sqs_queue_url_uses_url_region_scope() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:sqs:us-east-1:123456789012:sqs:sendMessage", "Parameters": {"QueueUrl": "https://sqs.us-east-1.amazonaws.com/123456789012/q"}, "End": true}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].4, RelationScope::UrlRegion);
    }

    #[test]
    fn depth_limit_is_typed_refusal_not_panic() {
        let mut root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:lambda:us-east-1:123456789012:function:fn", "End": true}}});
        for _ in 0..40 {
            root = json!({"StartAt": "M", "States": {"M": {"Type": "Map", "ItemProcessor": root}}});
        }
        assert!(states(&root).unwrap().is_empty());
    }

    #[test]
    fn states_dynamodb_getitem_parameters_table_name_is_extracted() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:states:::dynamodb:getItem", "Parameters": {"TableName": "Orders"}, "End": true}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "Orders");
        assert_eq!(out[0].1.as_str(), "AWS::DynamoDB::Table");
        assert_eq!(out[0].3.as_str(), "USES_TABLE");
    }

    #[test]
    fn states_dynamodb_getitem_sync_parameters_table_name_is_extracted() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:states:::dynamodb:getItem.sync", "Parameters": {"TableName": "Orders"}, "End": true}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(),  1);
        assert_eq!(out[0].0, "Orders");
    }

    #[test]
    fn states_dynamodb_getitem_waitfortasktoken_arguments_table_name_is_extracted() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:states:::dynamodb:getItem.waitForTaskToken", "Arguments": {"TableName": "Orders"}, "End": true}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "Orders");
    }

    #[test]
    fn states_dynamodb_jsonpath_table_name_gives_no_link_and_no_error() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:states:::dynamodb:getItem", "Parameters": {"TableName.$": "$.t"}, "End": true}}});
        let out = states(&root).unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn states_lambda_invoke_arguments_function_name_is_extracted() {
        let root = json!({"StartAt": "T", "States": {"T": {"Type": "Task", "Resource": "arn:aws:states:::lambda:invoke", "Arguments": {"FunctionName": "myFn"}, "End": true}}});
        let out = states(&root).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "myFn");
    }

    #[test]
    fn size_limit_is_typed_refusal_not_panic() {
        let mut states_map = serde_json::Map::new();
        for i in 0..300 {
            states_map.insert(format!("T{i}"), json!({"Type": "Task", "Resource": format!("arn:aws:lambda:us-east-1:123456789012:function:f{i}"), "End": true}));
        }
        let root = json!({"StartAt": "T0", "States": states_map});
        assert!(states(&root).unwrap().is_empty());
    }
}
