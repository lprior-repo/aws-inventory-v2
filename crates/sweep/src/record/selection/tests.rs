use super::*;
use inventory_core::record::{FieldId, Key, Record, Value};
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn map(owner: Option<&str>) -> TestResult<Record> {
    let owner_id = FieldId::new(1)?;
    let value_id = FieldId::new(2)?;
    let mut fields = BTreeMap::from([(Key::Field(value_id), Value::Text("member".to_owned()))]);
    if let Some(present_owner) = owner {
        fields.insert(Key::Field(owner_id), Value::Text(present_owner.to_owned()));
    }
    Ok(Record::encode(&Value::Map(fields))?)
}

#[test]
fn nested_item_adds_missing_owner_without_changing_canonical_field_order() -> TestResult {
    let source = map(None)?;
    let owner_id = FieldId::new(1)?;
    let actual = nested_item(&ValueRef::Map(source.root()), owner_id, "123456789012")?;
    let expected = map(Some("123456789012"))?;
    assert_eq!(actual.as_bytes(), expected.as_bytes());
    Ok(())
}

#[test]
fn nested_item_keeps_a_matching_owner_and_rejects_a_conflict() -> TestResult {
    let matching = map(Some("123456789012"))?;
    let actual = nested_item(
        &ValueRef::Map(matching.root()),
        FieldId::new(1)?,
        "123456789012",
    )?;
    assert_eq!(actual.as_bytes(), matching.as_bytes());
    assert_eq!(actual.as_bytes().as_ptr(), matching.as_bytes().as_ptr());

    let conflicting = map(Some("210987654321"))?;
    assert!(matches!(
        nested_item(
            &ValueRef::Map(conflicting.root()),
            FieldId::new(1)?,
            "123456789012"
        ),
        Err(SweepError::Operation(
            "nested item owner conflicts with parent"
        ))
    ));
    Ok(())
}

#[test]
fn canonical_selectors_borrow_only_the_selected_map() -> TestResult {
    let field = FieldId::new(1)?;
    let scalar = map(None)?;
    let row = ValueRef::Map(scalar.root()).to_value()?;
    for (kind, value) in [
        (None, row.clone()),
        (Some(SelectionKind::Structure), row.clone()),
        (Some(SelectionKind::List), Value::List(vec![row.clone()])),
        (
            Some(SelectionKind::MapValues),
            Value::Map(BTreeMap::from([(Key::Name("key".into()), row.clone())])),
        ),
    ] {
        let page = Record::encode(&Value::Map(BTreeMap::from([
            (Key::Field(field), value),
            (
                Key::Field(FieldId::new(2)?),
                Value::Text("trailing sibling".into()),
            ),
        ])))?;
        let plan = match kind {
            Some(present_kind) => ItemPlan::Select {
                path: Box::new([field]),
                kind: present_kind,
            },
            None => ItemPlan::Path(Box::new([field])),
        };
        let (count, mut selected) = items(&page, &plan)?;
        assert_eq!(count, 1);
        let view = selected.next().ok_or("missing row")??;
        assert_eq!(view.as_bytes(), scalar.as_bytes());
        assert!(
            page.as_bytes()
                .as_ptr_range()
                .contains(&view.as_bytes().as_ptr())
        );
        assert!(selected.next().is_none());
        let (_, mut root) = items(&page, &ItemPlan::Root)?;
        let resolved_root = root.next().ok_or("missing root")??;
        assert_eq!(resolved_root.as_bytes().as_ptr(), page.as_bytes().as_ptr());
        assert_eq!(resolved_root.as_bytes(), page.as_bytes());
    }
    Ok(())
}

#[test]
fn selected_maps_preserve_canonicalization_and_reject_invalid_unread_fields() -> TestResult {
    let plan = ItemPlan::Path(Box::new([FieldId::new(1)?]));
    let wide = Record::from_bytes(vec![0xa1, 1, 0x81, 0xa1, 1, 0x18, 1])?;
    let (_, mut selected) = items(&wide, &plan)?;
    assert_eq!(
        selected.next().ok_or("missing row")??.as_bytes(),
        &[0xa1, 1, 1]
    );
    for tail in [vec![0xd8, 99, 0], vec![0xfa, 0, 0, 0, 0]] {
        let mut page = vec![0xa1, 1, 0x81, 0xa2, 1, 0xf4, 2];
        page.extend(tail);
        let resolved_page = Record::from_bytes(page)?;
        let (_, mut resolved_selected) = items(&resolved_page, &plan)?;
        assert!(resolved_selected.next().ok_or("missing bad row")?.is_err());
    }
    Ok(())
}
