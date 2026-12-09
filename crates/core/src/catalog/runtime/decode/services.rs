use super::RuntimeCatalogError;
use crate::catalog::{Catalog, CatalogError, Operation, Service};

struct Entry<'a> {
    name: &'a str,
    service: Service<'a>,
    operations: Vec<(&'a str, Operation<'a>)>,
}

pub(super) struct Services<'a>(Vec<Entry<'a>>);

impl<'a> Services<'a> {
    pub(super) fn open(catalog: Catalog<'a>) -> Result<Self, RuntimeCatalogError> {
        let mut entries = catalog
            .map_services(fused_entry)?
            .collect::<Result<Vec<_>, _>>()?;
        entries.sort_unstable_by_key(|entry| entry.name);
        Ok(Self(entries))
    }

    pub(super) fn operation(
        &self,
        service_name: &str,
        operation_name: &str,
    ) -> Result<(Service<'a>, Operation<'a>), RuntimeCatalogError> {
        let entry = match equal_run(&self.0, |entry| entry.name, service_name) {
            [entry] => entry,
            [] => return Err(RuntimeCatalogError::Capability),
            _ => return Err(CatalogError::Reference.into()),
        };
        match equal_run(&entry.operations, |(name, _)| *name, operation_name) {
            [(_, operation)] => Ok((entry.service, *operation)),
            _ => Err(RuntimeCatalogError::Capability),
        }
    }
}

// Bound cache growth before successful validation; unusually large services
// still validate and index with the same two-pass behavior as before.
const INDEX_BEFORE_VALIDATION_LIMIT: usize = 4096;

fn fused_entry<'a>(
    bytes: &'a [u8],
    field_names: &'a [u8],
    field_offsets: &'a [u8],
) -> Result<Entry<'a>, CatalogError> {
    let mut operations = Vec::new();
    let mut overflow = false;
    let (service, name) =
        Service::open_visiting(bytes, field_names, field_offsets, |name, operation| {
            if operations.len() < INDEX_BEFORE_VALIDATION_LIMIT {
                operations.push((name, operation));
            } else {
                overflow = true;
            }
        })?;
    if overflow {
        drop(operations);
        return entry(service);
    }
    operations.sort_unstable_by_key(|(name, _)| *name);
    Ok(Entry {
        name,
        service,
        operations,
    })
}

fn entry(service: Service<'_>) -> Result<Entry<'_>, CatalogError> {
    let mut operations = service
        .operations()?
        .map(|operation| {
            let operation = operation?;
            Ok((operation.name()?, operation))
        })
        .collect::<Result<Vec<_>, CatalogError>>()?;
    operations.sort_unstable_by_key(|(name, _)| *name);
    Ok(Entry {
        name: service.name()?,
        service,
        operations,
    })
}

fn equal_run<'s, T>(sorted: &'s [T], key_of: impl Fn(&T) -> &str, key: &str) -> &'s [T] {
    let start = sorted.partition_point(|item| key_of(item) < key);
    let rest = sorted.get(start..).unwrap_or_default();
    rest.get(..rest.partition_point(|item| key_of(item) == key))
        .unwrap_or_default()
}

#[cfg(test)]
mod index_fusion {
    use super::*;
    use crate::catalog::{
        CATALOG_VERSION, CatalogKey,
        tests::{root, service},
    };
    use crate::record::{Key, Record, Value};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn change(v: &mut Value, key: CatalogKey, to: Value) -> TestResult {
        let Value::Map(fields) = v else {
            return Err("fixture map".into());
        };
        fields.insert(Key::Field(key.field()?), to);
        Ok(())
    }

    fn paired_error(value: Value) -> Result<(String, String), Box<dyn std::error::Error>> {
        let model = Record::encode(&value)?;
        let bytes = root(value.clone(), CATALOG_VERSION)?;
        let catalog = Catalog::borrow(&bytes)?;
        let old = catalog
            .services()?
            .next()
            .ok_or("fixture absent")?
            .and_then(entry)
            .err()
            .ok_or("expected old decoder to fail")?;
        let new = fused_entry(model.as_bytes(), catalog.field_names, catalog.field_offsets)
            .err()
            .ok_or("expected fused decoder to fail")?;
        Ok((format!("{old:?}"), format!("{new:?}")))
    }

    #[test]
    fn fused_index_preserves_validation_order() -> TestResult {
        let mut model = service()?;
        change(&mut model, CatalogKey::Name, Value::Int(1))?;
        change(&mut model, CatalogKey::Operations, Value::Int(1))?;
        let expected = ("Field(Name)".to_owned(), "Field(Name)".to_owned());
        assert_eq!(paired_error(model.clone())?, expected);
        change(
            &mut model,
            CatalogKey::ShapeOffsets,
            Value::Bytes(Vec::new()),
        )?;
        assert_eq!(
            paired_error(model)?,
            ("Reference".into(), "Reference".into())
        );
        let mut good = service()?;
        let mut operation = crate::catalog::tests::operation()?;
        change(&mut operation, CatalogKey::Flags, Value::Int(32))?;
        change(&mut operation, CatalogKey::Name, Value::Int(0))?;
        change(
            &mut good,
            CatalogKey::Operations,
            Value::List(vec![operation]),
        )?;
        assert_eq!(paired_error(good)?, expected);
        Ok(())
    }

    #[test]
    fn fused_index_keeps_duplicates_for_exact_lookup() -> TestResult {
        let mut model = service()?;
        let operation = crate::catalog::tests::operation()?;
        let mut before = operation.clone();
        change(&mut before, CatalogKey::Name, Value::Text("Earlier".into()))?;
        change(
            &mut model,
            CatalogKey::Operations,
            Value::List(vec![operation.clone(), before, operation]),
        )?;
        let encoded = Record::encode(&model)?;
        let bytes = root(model, CATALOG_VERSION)?;
        let catalog = Catalog::borrow(&bytes)?;
        let old = entry(
            catalog
                .services()?
                .next()
                .ok_or("missing fixture service")??,
        )?;
        let new = fused_entry(
            encoded.as_bytes(),
            catalog.field_names,
            catalog.field_offsets,
        )?;
        let names = |entry: &Entry<'_>| {
            entry
                .operations
                .iter()
                .map(|(name, _)| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&old), ["Earlier", "ListThings", "ListThings"]);
        assert_eq!(names(&old), names(&new));
        for store in [Services(vec![old]), Services(vec![new])] {
            assert!(store.operation("Example", "Earlier").is_ok());
            assert!(matches!(
                store.operation("Example", "ListThings"),
                Err(RuntimeCatalogError::Capability)
            ));
            assert!(matches!(
                store.operation("Example", "Unknown"),
                Err(RuntimeCatalogError::Capability)
            ));
        }
        Ok(())
    }

    #[test]
    fn fused_index_falls_back_without_dropping_operations_above_cache_limit() -> TestResult {
        let mut model = service()?;
        let op = crate::catalog::tests::operation()?;
        let mut last = op.clone();
        change(
            &mut last,
            CatalogKey::Name,
            Value::Text("Untruncated".into()),
        )?;
        let mut values = vec![op; INDEX_BEFORE_VALIDATION_LIMIT];
        values.push(last);
        change(&mut model, CatalogKey::Operations, Value::List(values))?;
        let encoded = Record::encode(&model)?;
        let bytes = root(model, CATALOG_VERSION)?;
        let catalog = Catalog::borrow(&bytes)?;
        let indexed = fused_entry(
            encoded.as_bytes(),
            catalog.field_names,
            catalog.field_offsets,
        )?;
        assert_eq!(indexed.operations.len(), 4097);
        assert!(
            Services(vec![indexed])
                .operation("Example", "Untruncated")
                .is_ok()
        );
        Ok(())
    }
}
