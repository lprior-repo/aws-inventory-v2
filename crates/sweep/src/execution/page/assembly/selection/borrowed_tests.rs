use super::*;
use inventory_core::{
    catalog::runtime::ItemPlan,
    inventory::ResourceId,
    record::{FieldId, Key, Record, Value},
};
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct Measurement {
    buffers: usize,
    bytes: usize,
    retained: Vec<(usize, ResourceId, Record)>,
}

impl Measurement {
    fn count_buffer(&mut self, bytes: &[u8]) {
        self.buffers = self.buffers.saturating_add(1);
        self.bytes = self.bytes.saturating_add(bytes.len());
    }
}

// Count independent row buffers at selection and on conversion to persistent
// records. This deliberately excludes allocator activity for IDs and batches.
fn measure<'a>(
    page: &Record,
    mut selected: impl Iterator<Item = Result<RecordView<'a>, SweepError>>,
) -> TestResult<Measurement> {
    let owner = FieldId::new(1)?;
    let id = FieldId::new(2)?;
    let policy = ItemPlan::Nested {
        parents: Box::new([owner]),
        items: id,
        owner,
    };
    let account = AccountId::parse("123456789012")?;
    let identity = IdentityPlan::Key(Box::new([Box::new([id])]));
    let response = page.as_bytes().as_ptr_range();
    let mut offset = 0;
    let mut result = Measurement::default();
    loop {
        let chunk = filter_chunk(&mut selected, offset, |row| {
            if !response.contains(&row.as_bytes().as_ptr()) {
                result.count_buffer(row.as_bytes());
            }
            let foreign = record::nested_foreign_owned(&row, &policy, &account)?;
            Ok((!foreign).then_some(row))
        })?;
        if chunk.raw_count == 0 {
            break;
        }
        assert!(chunk.raw_count <= ROWS_PER_CHECKPOINT);
        offset = add_ordinal(offset, chunk.raw_count)?;
        for (row, ordinal) in chunk.items.into_iter().zip(chunk.ordinals) {
            let key = record::resource_id(&row, &identity, None)?;
            let before = row.as_bytes().as_ptr();
            let owned = row.into_record();
            if before != owned.as_bytes().as_ptr() {
                result.count_buffer(owned.as_bytes());
            }
            result.retained.push((ordinal, key, owned));
        }
    }
    assert_eq!(offset, MAX_PAGE_ROWS);
    Ok(result)
}

#[test]
fn large_page_row_buffer_allocations_and_ordinals_match_retention() -> TestResult {
    let owner = FieldId::new(1)?;
    let id = FieldId::new(2)?;
    let rows = (0..MAX_PAGE_ROWS)
        .map(|ordinal| {
            let account = if ordinal.is_multiple_of(10) {
                "123456789012"
            } else {
                "999999999999"
            };
            Value::Map(BTreeMap::from([
                (Key::Field(owner), Value::Text(account.into())),
                (
                    Key::Field(id),
                    Value::Text(format!("resource-{ordinal:06}")),
                ),
            ]))
        })
        .collect();
    let page = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(owner),
        Value::List(rows),
    )])))?;
    let plan = ItemPlan::Path(Box::new([owner]));
    let (_, owned) = record::item_selection(&page, &plan)?;
    let baseline = measure(&page, owned.map(|item| item.map(RecordView::from)))?;
    let (_, borrowed) = record::item_views(&page, &plan)?;
    let actual = measure(&page, borrowed)?;
    assert_eq!(actual.retained, baseline.retained);
    assert!(
        actual
            .retained
            .iter()
            .map(|(ordinal, _, _)| *ordinal)
            .eq((0..MAX_PAGE_ROWS).step_by(10))
    );
    assert_eq!(baseline.buffers, MAX_PAGE_ROWS);
    assert_eq!(actual.buffers, MAX_PAGE_ROWS / 10);
    assert_eq!(actual.bytes.checked_mul(10), Some(baseline.bytes));
    eprintln!(
        "owned row buffers={} bytes={}, borrowed row buffers={} bytes={}",
        baseline.buffers, baseline.bytes, actual.buffers, actual.bytes
    );
    Ok(())
}

#[test]
fn projected_borrowed_row_matches_owned_digest_and_keeps_source_intact() -> TestResult {
    let sensitive = FieldId::new(1)?;
    let projection = inventory_core::catalog::runtime::ResourceProjectionPlan::SensitiveDigest {
        path: Box::new([sensitive]),
    };
    let page = Record::from_bytes(vec![0xa1, 1, 0x81, 0xa1, 1, 0x63, b'a', b'b', b'c'])?;
    let plan = ItemPlan::Path(Box::new([sensitive]));
    let (_, mut borrowed) = record::item_views(&page, &plan)?;
    let view = borrowed.next().ok_or("missing row")??;
    let baseline = Record::from_bytes(view.as_bytes().to_vec())?;
    let projected = resource_projection::project_with(&projection, &view)?;
    assert_eq!(
        projected,
        resource_projection::project_with(&projection, &baseline)?
    );
    assert_eq!(baseline.as_bytes(), view.as_bytes());
    assert!(matches!(
        projected.root().get_field(sensitive)?,
        Some(ValueRef::Text(
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        ))
    ));
    Ok(())
}
