use super::*;
use crate::suite::check;
use inventory_core::{
    inventory::{AccountId, Kind, Region, ResourceId, ResourceKey},
    record::ContentHash,
};

fn shape() -> Shape {
    Shape {
        rows: 2,
        pages: 1,
        scopes: 2,
    }
}

fn fixture_header(index: usize) -> SuiteResult<ResourceHeader> {
    let expected = expected(shape(), Filter::All, index)?;
    Ok(ResourceHeader {
        key: ResourceKey {
            account: AccountId::parse(&expected.account)?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::DynamoDB::Table")?,
            id: ResourceId::parse(&expected.id)?,
        },
        name: Some(expected.name),
        content_hash: expected.record.content_hash(&Exclusions::none())?,
        first_seen_ms: 1_000,
        last_changed_ms: 1_000,
    })
}

#[test]
fn header_oracle_rejects_corrupt_content_duplicates_and_wrong_keyset_order() -> SuiteResult {
    let rows = (0..4)
        .map(fixture_header)
        .collect::<SuiteResult<Vec<_>>>()?;
    headers(&rows, shape(), Filter::All, 0)?;
    let mut reversed = rows.clone();
    reversed.reverse();
    check(
        headers(&reversed, shape(), Filter::All, 0).is_err(),
        "oracle accepted reversed rows",
    )?;
    let duplicate = vec![fixture_header(0)?, fixture_header(0)?];
    check(
        headers(&duplicate, shape(), Filter::All, 0).is_err(),
        "oracle accepted duplicate rows",
    )?;
    let mut corrupted = fixture_header(0)?;
    corrupted.content_hash = ContentHash::from_bytes([0; 32]);
    check(
        headers(&[corrupted], shape(), Filter::All, 0).is_err(),
        "oracle accepted corrupt hash",
    )?;
    Ok(())
}

#[test]
fn export_oracle_rejects_tampered_record_and_tag_contents() -> SuiteResult {
    let case = ExportCase {
        shape: shape(),
        page_rows: 2,
        state: State::Loaded,
        records: true,
        live: false,
    };
    let record = expected(shape(), Filter::All, 0)?.record;
    let mut value = serde_json::to_value(fixture_header(0)?)?;
    let fields = value
        .as_object_mut()
        .ok_or("header must serialize as object")?;
    fields.insert(
        "record_cbor_hex".into(),
        base16ct::lower::encode_string(record.as_bytes()).into(),
    );
    fields.insert("tags_truncated".into(), false.into());
    fields.insert(
        "tags".into(),
        serde_json::json!([["environment", "bench"], ["owner", "inventory"]]),
    );
    row(&value, &case, 0)?;
    let mut wrong_record = value.clone();
    wrong_record
        .as_object_mut()
        .ok_or("row object missing")?
        .insert("record_cbor_hex".into(), "00".into());
    check(
        row(&wrong_record, &case, 0).is_err(),
        "oracle accepted tampered record",
    )?;
    value.as_object_mut().ok_or("row object missing")?.insert(
        "tags".into(),
        serde_json::json!([["environment", "bench"], ["owner", "wrong"]]),
    );
    check(
        row(&value, &case, 0).is_err(),
        "oracle accepted tampered tag",
    )?;
    Ok(())
}
