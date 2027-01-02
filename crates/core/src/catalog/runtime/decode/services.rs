use super::RuntimeCatalogError;
use crate::catalog::{Catalog, CatalogError, Operation, Service};

struct Entry<'a> {
    name: &'a str,
    service: Service<'a>,
    operations: Vec<(&'a str, Operation<'a>)>,
}

pub(super) struct Services<'a>(Vec<Entry<'a>>);

impl<'a> Services<'a> {
    pub(super) fn open(
        catalog_input: impl std::borrow::Borrow<Catalog<'a>>,
    ) -> Result<Self, RuntimeCatalogError> {
        let catalog = catalog_input.borrow();
        let count = catalog.services.count().map_err(CatalogError::from)?;
        let mut entries = if (64..=4096).contains(&count) {
            let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(16));
            parallel_entries(catalog, workers)?
        } else {
            serial_entries(catalog)?
        };
        entries.sort_unstable_by_key(|entry| entry.name);
        Ok(Self(entries))
    }

    pub(super) fn into_views(self) -> std::sync::Arc<[(&'a str, Service<'a>)]> {
        self.0
            .into_iter()
            .map(|entry| (entry.name, entry.service))
            .collect()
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

fn serial_entries<'a>(
    catalog_input: impl std::borrow::Borrow<Catalog<'a>>,
) -> Result<Vec<Entry<'a>>, CatalogError> {
    let catalog = catalog_input.borrow();
    catalog.map_services(fused_entry)?.collect()
}

fn parallel_entries<'a>(
    catalog_input: impl std::borrow::Borrow<Catalog<'a>>,
    workers: usize,
) -> Result<Vec<Entry<'a>>, CatalogError> {
    use std::sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    };
    let catalog = catalog_input.borrow();
    if workers <= 1 {
        return serial_entries(catalog);
    }
    let jobs = catalog
        .map_services(|bytes, _, _| Ok((bytes, OnceLock::new())))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut order = Vec::new();
    order
        .try_reserve_exact(jobs.len())
        .map_err(|_| CatalogError::Reference)?;
    order.extend(0..jobs.len());
    order.sort_unstable_by(|left, right| {
        let left_len = jobs.get(*left).map_or(0, |(bytes, _)| bytes.len());
        let right_len = jobs.get(*right).map_or(0, |(bytes, _)| bytes.len());
        right_len.cmp(&left_len)
    });
    let next = AtomicUsize::new(0);
    let run = || {
        while let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            let Some((bytes, slot)) = jobs.get(index) else {
                break;
            };
            let result =
                slot.get_or_init(|| fused_entry(bytes, catalog.field_names, catalog.field_offsets));
            if result.is_err() {
                break;
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..workers {
            if std::thread::Builder::new()
                .spawn_scoped(scope, run)
                .is_err()
            {
                break;
            }
        }
        run();
    });
    jobs.into_iter()
        .map(|(_, slot)| slot.into_inner().ok_or(CatalogError::Reference)?)
        .collect()
}

const INDEX_BEFORE_VALIDATION_LIMIT: usize = 4096;

const _: () = assert!(INDEX_BEFORE_VALIDATION_LIMIT > 0);
const _: () = assert!(INDEX_BEFORE_VALIDATION_LIMIT <= super::metadata::MAX_ITEMS);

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
    operations.sort_unstable_by_key(|(item_name, _)| *item_name);
    Ok(Entry {
        name,
        service,
        operations,
    })
}

fn entry<'a>(
    service_input: impl std::borrow::Borrow<Service<'a>>,
) -> Result<Entry<'a>, CatalogError> {
    let service = service_input.borrow();
    let mut operations = service
        .operations()?
        .map(|operation| {
            let resolved_operation = operation?;
            Ok((resolved_operation.name()?, resolved_operation))
        })
        .collect::<Result<Vec<_>, CatalogError>>()?;
    operations.sort_unstable_by_key(|(name, _)| *name);
    Ok(Entry {
        name: service.name()?,
        service: *service,
        operations,
    })
}

fn equal_run<'s, T>(sorted: &'s [T], key_of: impl Fn(&T) -> &str, key: &str) -> &'s [T] {
    let start = sorted.partition_point(|item| key_of(item) < key);
    let end = sorted.partition_point(|item| key_of(item) <= key);
    let Some(run) = sorted.get(start..end) else {
        return &[];
    };
    run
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

    fn many_services(models: Vec<Value>) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let fixture = Record::from_bytes(root(service()?, CATALOG_VERSION)?)?;
        let mut value = crate::record::ValueRef::Map(fixture.root()).to_value()?;
        let inner_models = models
            .iter()
            .map(|item| Record::encode(item).map(|record| Value::Bytes(record.into_bytes())))
            .collect::<Result<Vec<_>, _>>()?;
        change(&mut value, CatalogKey::Services, Value::List(inner_models))?;
        Ok(Record::encode(&value)?.into_bytes())
    }

    #[test]
    fn parallel_validation_keeps_all_services_and_operation_names_in_source_order() -> TestResult {
        for count in [63, 64, 65] {
            let mut models = Vec::new();
            for ordinal in (0..count).rev() {
                let mut model = service()?;
                change(
                    &mut model,
                    CatalogKey::Name,
                    Value::Text(format!("Example{ordinal}")),
                )?;
                models.push(model);
            }
            let bytes = many_services(models)?;
            let catalog = Catalog::borrow(&bytes)?;
            let expected = serial_entries(catalog)?;
            if expected.len() != count || Services::open(catalog)?.0.len() != count {
                return Err("service count changed at parallel threshold".into());
            }
            for workers in [1, 2, 8] {
                let actual = parallel_entries(catalog, workers)?;
                if actual.len() != count {
                    return Err(format!(
                        "{workers} workers returned {} of {count} services",
                        actual.len()
                    )
                    .into());
                }
                for (a, b) in actual.iter().zip(&expected) {
                    if a.name != b.name || !matches!(a.operations.as_slice(), [("ListThings", _)]) {
                        return Err(format!("{workers} workers changed service {}", b.name).into());
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn parallel_validation_reports_first_invalid_service_in_source_order() -> TestResult {
        let mut first = service()?;
        let mut second = service()?;
        change(&mut first, CatalogKey::Name, Value::Int(1))?;
        change(&mut second, CatalogKey::Operations, Value::Int(1))?;
        let mut models = vec![service()?; 64];
        models.extend([first, second]);
        let bytes = many_services(models)?;
        let catalog = Catalog::borrow(&bytes)?;
        for workers in [1, 2, 8] {
            if !matches!(
                parallel_entries(catalog, workers),
                Err(CatalogError::Field(CatalogKey::Name))
            ) {
                return Err(
                    format!("{workers} workers failed to report the first invalid name").into(),
                );
            }
        }
        Ok(())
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
