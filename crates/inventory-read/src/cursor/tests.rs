use super::*;
use crate::QuerySpec;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn key() -> Result<ResourceKey, ReadError> {
    Key {
        account: "111111111111".into(),
        region: "global".into(),
        kind: "AWS::Example::Thing".into(),
        id: "thing:雪/one".into(),
    }
    .typed()
}

#[test]
fn cursor_round_trips_unicode_and_rejects_each_contract_dimension() -> TestResult {
    let query = Query::new(QuerySpec::default())?;
    let contract = "a".repeat(64);
    let token = Cursor::new(&query, &contract, None, &key()?)?;
    let parsed = Cursor::parse(token.as_str())?;
    assert_eq!(parsed.after(&query, &contract, None)?, key()?);
    assert!(matches!(
        parsed.after(&query, &"b".repeat(64), None),
        Err(ReadError::CursorContract)
    ));
    let filtered = Query::new(QuerySpec {
        account: Some("111111111111".into()),
        ..QuerySpec::default()
    })?;
    assert!(matches!(
        parsed.after(&filtered, &contract, None),
        Err(ReadError::CursorContract)
    ));
    let nonce = uuid::Uuid::new_v4().to_string();
    assert!(matches!(
        parsed.after(&query, &contract, Some(&nonce)),
        Err(ReadError::CursorContract)
    ));
    let snapshot = Cursor::new(&query, &contract, Some(&nonce), &key()?)?;
    assert_eq!(snapshot.after(&query, &contract, Some(&nonce))?, key()?);
    assert!(matches!(
        snapshot.after(&query, &contract, Some(&uuid::Uuid::new_v4().to_string())),
        Err(ReadError::CursorContract)
    ));
    assert!(matches!(
        snapshot.after(&query, &contract, None),
        Err(ReadError::CursorContract)
    ));
    Ok(())
}

#[test]
fn malformed_oversized_truncated_and_corrupted_tokens_fail_closed() -> TestResult {
    let query = Query::new(QuerySpec::default())?;
    let token = Cursor::new(&query, &"a".repeat(64), None, &key()?)?;
    for value in [
        String::new(),
        "ir0.a.b".into(),
        "ir1.zz.aa".into(),
        "x".repeat(MAX_TOKEN_BYTES.saturating_add(1)),
        format!("{}.extra", token.as_str()),
        token.as_str().trim_end_matches(|_: char| true).to_owned(),
        format!("{}0", token.as_str()),
    ] {
        assert!(Cursor::parse(&value).is_err());
    }
    let mut value = token.as_str().to_owned();
    value.pop();
    value.push('x');
    assert!(Cursor::parse(&value).is_err());
    Ok(())
}

fn encoded(payload: &serde_json::Value) -> Result<String, serde_json::Error> {
    let bytes = serde_json::to_vec(payload)?;
    Ok(format!(
        "ir1.{}.{}",
        base16ct::lower::encode_string(&bytes),
        checksum(&bytes)
    ))
}

#[test]
fn recomputed_checksum_does_not_bypass_schema_or_typed_identity_validation() -> TestResult {
    let query = Query::new(QuerySpec::default())?;
    let payload = Payload {
        version: 1,
        query: query.fingerprint().into(),
        contract: "a".repeat(64),
        snapshot: None,
        after: Key::from(&key()?),
    };
    let original = serde_json::to_value(payload)?;
    for (field, value) in [
        ("version", serde_json::json!(2)),
        ("extra", serde_json::json!(true)),
        ("snapshot", serde_json::json!("not-a-snapshot")),
        ("query", serde_json::json!("bad")),
    ] {
        let mut changed = original.clone();
        changed
            .as_object_mut()
            .ok_or("object")?
            .insert(field.into(), value);
        assert!(Cursor::parse(&encoded(&changed)?).is_err());
    }
    let mut changed = original;
    changed
        .get_mut("after")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("key")?
        .insert("account".into(), serde_json::json!("bad account"));
    assert!(Cursor::parse(&encoded(&changed)?).is_err());
    Ok(())
}

#[test]
fn maximum_identity_fits_bounded_token() -> TestResult {
    let query = Query::new(QuerySpec::default())?;
    let mut key = key()?;
    key.id = inventory_core::inventory::ResourceId::parse(&"\\".repeat(4096))?;
    let token = Cursor::new(
        &query,
        &"a".repeat(64),
        Some(&uuid::Uuid::new_v4().to_string()),
        &key,
    )?;
    assert!(token.as_str().len() <= MAX_TOKEN_BYTES);
    assert!(Cursor::parse(token.as_str()).is_ok());
    Ok(())
}

#[test]
fn database_contract_includes_endpoint_catalog_oid_locale_and_runtime_version() {
    let base = NativeReadContract {
        endpoint_host: "127.0.0.1".into(),
        endpoint_port: 5432,
        database_name: "inventory".into(),
        database_oid: 42,
        catalog_digest: [1; 32],
        collation: "C".into(),
        collation_version: None,
        collation_provider: "c".into(),
        locale: None,
        actual_collation_version: None,
    };
    let mut variants = Vec::new();
    let mut changed = base.clone();
    changed.endpoint_port = 5433;
    variants.push(changed);
    let mut changed_copy = base.clone();
    changed_copy.endpoint_host = "elsewhere".into();
    variants.push(changed_copy);
    let mut variant_delta = base.clone();
    variant_delta.database_oid = 43;
    variants.push(variant_delta);
    let mut mutated_base = base.clone();
    mutated_base.database_name = "other".into();
    variants.push(mutated_base);
    let mut mutated_clone = base.clone();
    mutated_clone.catalog_digest = [2; 32];
    variants.push(mutated_clone);
    let mut mutated_variant = base.clone();
    mutated_variant.collation = "en_US.utf8".into();
    variants.push(mutated_variant);
    let mut amended_clone = base.clone();
    amended_clone.collation_provider = "i".into();
    variants.push(amended_clone);
    let mut working_copy = base.clone();
    working_copy.locale = Some("und".into());
    variants.push(working_copy);
    let mut adjusted_copy = base.clone();
    adjusted_copy.actual_collation_version = Some("2.42".into());
    variants.push(adjusted_copy);
    let mut variant_draft = base.clone();
    variant_draft.collation_version = Some("2.41".into());
    variants.push(variant_draft);
    for variant in variants {
        assert_ne!(contract(&base), contract(&variant));
    }
}
