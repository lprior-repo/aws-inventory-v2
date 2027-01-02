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
                plan.json_doc = Some(JsonDocPlan { kind: doc.kind, target_kind, target_path, relation: rel, scope });
                self.push(&plan, &value, output, limit)?;
            }
        }
        Ok(())
    }
}

fn extract(doc: &JsonDocPlan, root: &serde_json::Value) -> Result<Vec<(String, Kind, Box<[inventory_core::record::FieldId]>, Relation, RelationScope)>, SweepError> {
    match doc.kind {
        JsonDocKind::RedrivePolicy => redrive(root),
        JsonDocKind::StateMachineDefinition => states(root),
    }
}

fn redrive(root: &serde_json::Value) -> Result<Vec<(String, Kind, Box<[inventory_core::record::FieldId]>, Relation, RelationScope)>, SweepError> {
    let mut out = Vec::new();
    if let Some(obj) = root.as_object() {
        if let Some(arn) = obj.get("deadLetterTargetArn").and_then(|v| v.as_str()) {
            out.push((arn.to_owned(), Kind::parse("AWS::SQS::Queue")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_DLQ")?, RelationScope::ArnRegion));
        }
    }
    Ok(out)
}

fn states(root: &serde_json::Value) -> Result<Vec<(String, Kind, Box<[inventory_core::record::FieldId]>, Relation, RelationScope)>, SweepError> {
    let mut out = Vec::new();
    walk_states(root, 0, &mut out)?;
    Ok(out)
}

fn walk_states(node: &serde_json::Value, depth: usize, out: &mut Vec<(String, Kind, Box<[inventory_core::record::FieldId]>, Relation, RelationScope)>) -> Result<(), SweepError> {
    if depth > MAX_DEPTH || out.len() >= MAX_REFS { return Ok(()) }
    if let Some(states) = node.get("States").and_then(|v| v.as_object()) {
        for state in states.values() {
            walk_states(state, depth + 1, out)?;
        }
    }
    if let Some(states) = node.get("States").and_then(|v| v.as_array()) {
        for state in states { walk_states(state, depth + 1, out)?; }
    }
    if let Some(branches) = node.get("Branches").and_then(|v| v.as_array()) {
        for branch in branches { walk_states(branch, depth + 1, out)?; }
    }
    if let Some(processor) = node.get("ItemProcessor") { walk_states(processor, depth + 1, out)?; }
    if let Some(iterator) = node.get("Iterator") { walk_states(iterator, depth + 1, out)?; }
    if let Some(resource) = node.get("Resource").and_then(|v| v.as_str()) {
        if let Some((value, kind, target_path, rel)) = resource_kind(resource, node)? {
            out.push((value, kind, target_path, rel, RelationScope::ArnRegion));
        }
    }
    Ok(())
}

fn resource_kind(resource: &str, node: &serde_json::Value) -> Result<Option<(String, Kind, Box<[inventory_core::record::FieldId]>, Relation)>, SweepError> {
    if resource.starts_with("arn:aws:lambda:") || resource.starts_with("arn:aws:lambda") {
        return Ok(Some((resource.to_owned(), Kind::parse("AWS::Lambda::Function")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_FUNCTION")?));
    }
    if resource == "arn:aws:states:::lambda:invoke" {
        if let Some(name) = node.get("Parameters").and_then(|p| p.get("FunctionName")).and_then(|v| v.as_str()) {
            return Ok(Some((name.to_owned(), Kind::parse("AWS::Lambda::Function")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_FUNCTION")?));
        }
    }
    if resource.ends_with(":sqs:sendMessage") {
        if let Some(url) = node.get("Parameters").and_then(|p| p.get("QueueUrl")).and_then(|v| v.as_str()) {
            return Ok(Some((url.to_owned(), Kind::parse("AWS::SQS::Queue")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_QUEUE")?));
        }
    }
    if resource.ends_with(":sns:publish") {
        if let Some(arn) = node.get("Parameters").and_then(|p| p.get("TopicArn")).and_then(|v| v.as_str()) {
            return Ok(Some((arn.to_owned(), Kind::parse("AWS::SNS::Topic")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_TOPIC")?));
        }
    }
    if resource.starts_with("arn:aws:dynamodb:") {
        if let Some(table) = node.get("Parameters").and_then(|p| p.get("TableName")).and_then(|v| v.as_str()) {
            return Ok(Some((table.to_owned(), Kind::parse("AWS::DynamoDB::Table")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_TABLE")?));
        }
    }
    if resource == "arn:aws:states:::states:startExecution" {
        if let Some(arn) = node.get("Parameters").and_then(|p| p.get("StateMachineArn")).and_then(|v| v.as_str()) {
            return Ok(Some((arn.to_owned(), Kind::parse("AWS::StepFunctions::StateMachine")?, Box::new([inventory_core::record::FieldId::new(1)?]), Relation::parse("USES_STATE_MACHINE")?));
        }
    }
    Ok(None)
}
