use inventory_core::{
    catalog::{MAX_CATALOG_BYTES, runtime::RuntimeCatalog},
    record::{FieldId, Key, MapRef, Value, ValueRef},
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, error::Error, fs::File, io::Read};

type Failure = Box<dyn Error>;
type Fields = BTreeMap<Key, Value>;

fn main() -> Result<(), Failure> {
    let arguments = std::env::args().skip(1).take(3).collect::<Vec<_>>();
    if arguments.len() != 2 {
        return Err("usage: catalog_quota_compare OLD_V6 NEW_V7".into());
    }
    let old = read(arguments.first().ok_or("old path missing")?)?;
    let new = read(arguments.get(1).ok_or("new path missing")?)?;
    let old_catalog = RuntimeCatalog::from_bytes(&old)?;
    let new_catalog = RuntimeCatalog::from_bytes(&new)?;
    let groups = compare(&old, &new)?;
    if old_catalog.plans().len() != new_catalog.plans().len() {
        return Err("callable plan counts changed".into());
    }
    println!("old_sha256\t{}", sha256(&old));
    println!("new_sha256\t{}", sha256(&new));
    println!("old_bytes\t{}", old.len());
    println!("new_bytes\t{}", new.len());
    println!("plans\t{}", new_catalog.plans().len());
    println!("quota_overrides\t{}", groups.len());
    for (ordinal, group) in groups {
        let plan = new_catalog
            .plans()
            .get(ordinal)
            .ok_or("override plan missing")?;
        if group != plan.quota_group() {
            return Err("decoded quota group differs from serialized metadata".into());
        }
        println!(
            "quota\t{}\t{}\t{group}",
            plan.service_name(),
            plan.operation_name()
        );
    }
    println!("models_identities_schemas_bindings_pages_coverage_relations\tunchanged");
    println!(
        "allowed_differences\truntime_version,plan_quota_group,embedded_source_hash,reviewed_input_hash"
    );
    Ok(())
}

fn read(path: &str) -> Result<Vec<u8>, Failure> {
    let maximum = u64::try_from(MAX_CATALOG_BYTES)?
        .checked_add(1)
        .ok_or("catalog bound overflow")?;
    let mut bytes = Vec::new();
    File::open(path)?.take(maximum).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_CATALOG_BYTES {
        return Err("catalog exceeds byte bound".into());
    }
    Ok(bytes)
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn compare(old: &[u8], new: &[u8]) -> Result<Vec<(usize, String)>, Failure> {
    let mut old_root = decode(old)?;
    let mut new_root = decode(new)?;
    let mut old_extension = fields(take(&mut old_root, 60_000)?)?;
    let mut new_extension = fields(take(&mut new_root, 60_000)?)?;
    equal(&old_root, &new_root, "base catalog changed")?;
    if take(&mut old_extension, 1)? != Value::Int(6)
        || take(&mut new_extension, 1)? != Value::Int(7)
    {
        return Err("comparison requires runtime metadata versions 6 and 7".into());
    }
    let groups = plans(take(&mut old_extension, 2)?, take(&mut new_extension, 2)?)?;
    receipt(take(&mut old_extension, 7)?, take(&mut new_extension, 7)?)?;
    equal(
        &old_extension,
        &new_extension,
        "schema, relation, coverage or review metadata changed",
    )?;
    Ok(groups)
}

fn plans(old: Value, new: Value) -> Result<Vec<(usize, String)>, Failure> {
    let (Value::List(list_old), Value::List(list_new)) = (old, new) else {
        return Err("plan list missing".into());
    };
    if list_old.len() != list_new.len() {
        return Err("serialized plan counts changed".into());
    }
    let mut groups = Vec::new();
    groups.try_reserve_exact(list_new.len())?;
    for (ordinal, (current_old, current_new)) in list_old.into_iter().zip(list_new).enumerate() {
        let resolved_old = fields(current_old)?;
        let mut resolved_new = fields(current_new)?;
        if let Some(group) = resolved_new.remove(&key(27)?) {
            let Value::Text(text_group) = group else {
                return Err("quota group is not text".into());
            };
            groups.push((ordinal, text_group));
        }
        if resolved_old != resolved_new {
            return Err(format!("plan {ordinal} changed outside quota metadata").into());
        }
    }
    Ok(groups)
}

fn receipt(old: Value, new: Value) -> Result<(), Failure> {
    let mut resolved_old = fields(old)?;
    let mut resolved_new = fields(new)?;
    for field in [6, 7] {
        for receipt in [&mut resolved_old, &mut resolved_new] {
            if !matches!(take(receipt, field)?, Value::Bytes(bytes) if bytes.len() == 32) {
                return Err("receipt hash malformed".into());
            }
        }
    }
    equal(
        &resolved_old,
        &resolved_new,
        "model, kind registry or CloudFormation provenance changed",
    )
}

fn decode(bytes: &[u8]) -> Result<Fields, Failure> {
    fields(ValueRef::Map(MapRef::from_container_bytes(bytes, MAX_CATALOG_BYTES)?).to_value()?)
}

fn fields(value: Value) -> Result<Fields, Failure> {
    match value {
        Value::Map(fields) => Ok(fields),
        Value::Null
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Text(_)
        | Value::Bytes(_)
        | Value::Time(_)
        | Value::List(_) => Err("expected metadata map".into()),
    }
}

fn key(field: u32) -> Result<Key, Failure> {
    Ok(Key::Field(FieldId::new(field)?))
}

fn take(fields: &mut Fields, field: u32) -> Result<Value, Failure> {
    fields
        .remove(&key(field)?)
        .ok_or_else(|| "metadata field missing".into())
}

fn equal(left: &Fields, right: &Fields, error: &'static str) -> Result<(), Failure> {
    if left == right {
        Ok(())
    } else {
        Err(error.into())
    }
}
