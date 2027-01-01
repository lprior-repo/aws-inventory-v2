#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "support/bindings.rs"]
mod fixture;

use catalog_tool::overlay;
use fixture::TestResult;
use inventory_core::{
    catalog::runtime::{
        RUNTIME_METADATA_VERSION, RuntimeCatalog, RuntimeCatalogError, compiled_inputs_sha256,
    },
    record::{FieldId, Key, MapRef, Record, Value, ValueRef},
};
use std::collections::BTreeMap;

#[test]
fn reviewed_quota_groups_survive_compilation_without_merging_unrelated_operations() -> TestResult {
    let bytes = fixture::compiled_with_parents(
        2,
        |parent| parent.quota_group = Some("parent_reads".into()),
        |child| child.quota_group = Some("detail-reads".into()),
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    for plan in catalog.plans() {
        let expected = if plan.operation_name() == "ListChildren" {
            "detail-reads"
        } else {
            "parent_reads"
        };
        assert_eq!(plan.quota_group(), expected);
    }
    let root = MapRef::from_container_bytes(&bytes, inventory_core::catalog::MAX_CATALOG_BYTES)?;
    let Some(ValueRef::Map(extension)) = root.get_field(FieldId::new(60_000)?)? else {
        return Err("extension missing".into());
    };
    assert!(
        matches!(extension.get_field(FieldId::new(1)?)?, Some(ValueRef::Int(version))
        if version == RUNTIME_METADATA_VERSION)
    );
    Ok(())
}

#[test]
fn supported_versions_default_to_the_original_service_group() -> TestResult {
    let bytes = fixture::compiled(1, |_| {})?;
    for version in [8, RUNTIME_METADATA_VERSION] {
        let rewritten = rewrite(&bytes, version, None, true)?;
        let catalog = RuntimeCatalog::from_bytes(&rewritten)?;
        for plan in catalog.plans() {
            assert_eq!(plan.quota_group(), plan.service().name()?);
        }
    }
    Ok(())
}

#[test]
fn quota_extensions_cannot_be_smuggled_into_legacy_versions() -> TestResult {
    let bytes = fixture::compiled(1, |_| {})?;
    for version in [4, 5, 6, 7] {
        for group in [None, Some(Value::Text("read".into()))] {
            let rewritten = rewrite(&bytes, version, group, true)?;
            assert!(matches!(
                RuntimeCatalog::from_bytes(&rewritten),
                Err(RuntimeCatalogError::ExtensionVersion(found)) if found == version
            ));
        }
    }
    Ok(())
}

#[test]
fn invalid_quota_metadata_is_rejected_after_a_valid_provenance_reseal() -> TestResult {
    let bytes = fixture::compiled(1, |_| {})?;
    for group in [
        Value::Null,
        Value::Int(1),
        Value::Text(String::new()),
        Value::Text("MixedCase".into()),
        Value::Text("scope/read".into()),
        Value::Text("r".repeat(33)),
    ] {
        for version in [8, RUNTIME_METADATA_VERSION] {
            let rewritten = rewrite(&bytes, version, Some(group.clone()), true)?;
            assert!(matches!(
                RuntimeCatalog::from_bytes(&rewritten),
                Err(RuntimeCatalogError::Capability)
            ));
        }
    }
    for version in [8, RUNTIME_METADATA_VERSION] {
        let accepted = rewrite(&bytes, version, Some(Value::Text("a".repeat(32))), true)?;
        let catalog = RuntimeCatalog::from_bytes(&accepted)?;
        for plan in catalog.plans() {
            assert_eq!(plan.quota_group(), "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        }
    }
    Ok(())
}

#[test]
fn changing_an_admission_group_invalidates_the_reviewed_input_receipt() -> TestResult {
    let bytes = fixture::compiled(1, |_| {})?;
    for version in [8, RUNTIME_METADATA_VERSION] {
        let baseline = rewrite(&bytes, version, None, true)?;
        RuntimeCatalog::from_bytes(&baseline)?;
        let changed = rewrite(
            &baseline,
            version,
            Some(Value::Text("changed".into())),
            false,
        )?;
        assert!(matches!(
            RuntimeCatalog::from_bytes(&changed),
            Err(RuntimeCatalogError::Capability)
        ));
    }
    Ok(())
}

#[test]
fn hand_overlay_accepts_quota_group_and_keeps_validation() -> TestResult {
    let text = r#"format = 1
reviewed = "2026-11-28"
reviewer = "quota-fixture"
[operation.ListThings]
class = "enumerate"
scope = "region"
items = "Items"
quota_group = "shared_reads"
identity = { key = ["Id"] }
paginator = { kind = "none" }
"#;
    let policy = overlay::ServiceOverlay::parse("quota-fixture", text, overlay::Origin::Hand)?;
    let name = overlay::OperationName::new("ListThings")?;
    assert_eq!(
        policy
            .operations()
            .get(&name)
            .and_then(|plan| plan.quota_group.as_deref()),
        Some("shared_reads")
    );
    assert!(
        overlay::ServiceOverlay::parse(
            "quota-fixture",
            &text.replace("shared_reads", "bad/group"),
            overlay::Origin::Hand
        )
        .is_err()
    );
    assert!(
        overlay::ServiceOverlay::parse(
            "quota-fixture",
            &text.replace("quota_group", "quota_typo"),
            overlay::Origin::Hand
        )
        .is_err()
    );
    Ok(())
}

fn rewrite(bytes: &[u8], version: i64, group: Option<Value>, reseal: bool) -> TestResult<Vec<u8>> {
    let limit = inventory_core::catalog::MAX_CATALOG_BYTES;
    let mut root = ValueRef::Map(MapRef::from_container_bytes(bytes, limit)?).to_value()?;
    let extension = fields(
        fields(&mut root)?
            .get_mut(&key(60_000)?)
            .ok_or("extension missing")?,
    )?;
    extension.insert(key(1)?, Value::Int(version));
    let Some(Value::List(plans)) = extension.get_mut(&key(2)?) else {
        return Err("plans missing".into());
    };
    for plan in plans {
        let plan_fields = fields(plan)?;
        if version <= 8 {
            let endpoint = plan_fields.get_mut(&key(10)?).ok_or("endpoint missing")?;
            let endpoint_fields = fields(endpoint)?;
            endpoint_fields.remove(&key(7)?);
            endpoint_fields.remove(&key(8)?);
            endpoint_fields.insert(key(5)?, Value::Int(0));
        }
        match &group {
            Some(present_group) => {
                plan_fields.insert(key(27)?, present_group.clone());
            }
            None => {
                plan_fields.remove(&key(27)?);
            }
        }
    }
    if reseal {
        let encoded = Record::encode(&Value::Map(extension.clone()))?;
        let digest = compiled_inputs_sha256(encoded.root())?;
        fields(extension.get_mut(&key(7)?).ok_or("receipt missing")?)?
            .insert(key(7)?, Value::Bytes(digest.to_vec()));
    }
    Ok(inventory_core::record::encode_container(&root, limit)?)
}

fn key(value: u32) -> TestResult<Key> {
    Ok(Key::Field(FieldId::new(value)?))
}

fn fields(value: &mut Value) -> TestResult<&mut BTreeMap<Key, Value>> {
    match value {
        Value::Map(fields) => Ok(fields),
        _ => Err("fixture expected a map".into()),
    }
}
