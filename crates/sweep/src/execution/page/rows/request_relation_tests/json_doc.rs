use super::*;
#[test]
fn given_state_machine_definition_when_appended_then_extractor_target_kind_and_relation_are_used()
-> TestResult {
    use inventory_core::{
        catalog::runtime::{JsonDocKind, JsonDocPlan, RelationPathMode, RelationScope},
        inventory::{Kind, Relation},
        record::Value,
    };
    let mut rule = typed_rule()?;
    rule.source_path_mode = RelationPathMode::JsonDoc;
    rule.json_doc = Some(JsonDocPlan {
        kind: JsonDocKind::StateMachineDefinition,
        target_kind: Kind::parse("AWS::Lambda::Function")?,
        target_path: vec![inventory_core::record::FieldId::new(1)?].into_boxed_slice(),
        relation: Relation::parse("USES_FUNCTION")?,
        scope: RelationScope::ArnRegion,
    });
    let observation = typed_observation(&rule)?;
    let row = typed_record([(
        1,
        Value::Text(
            r#"{"StartAt":"T","States":{"T":{"Type":"Task","Resource":"arn:aws:lambda:us-east-1:123456789012:function:fn","End":true}}}"#.into(),
        ),
    )])?;
    let home = RegionId::parse("us-east-1")?;
    let request = typed_record([])?;
    let mut output = Vec::new();
    super::relations::Context {
        row: &row,
        request: &request,
        observation: &observation,
        home: &home,
        parent: None,
    }
    .append(&rule, &mut output, 10)?;
    assert_eq!(output.len(), 1);
    let reference = output.first().ok_or("json_doc reference absent")?;
    assert_eq!(reference.target.kind().as_str(), "AWS::Lambda::Function");
    assert_eq!(reference.relation.as_str(), "USES_FUNCTION");
    Ok(())
}
