use super::super::copy::{self, Field};
use super::arrays::{self, Array};
use super::resources::{Prepared, State};
use crate::inventory::{SchemaRegistry, StoreError};
use inventory_core::inventory::{Column, KindSchema, Observation, ResourceKey, ScalarType};
use inventory_core::record::ValueRef;
use sqlx::{AssertSqlSafe, Postgres, QueryBuilder, Transaction};
use std::collections::BTreeMap;

const MAX_BIND_PARAMETERS: usize = 65_535;
const KIND_BIND_BASE: usize = 7;

type KindRows<'a> = (&'a KindSchema, Vec<&'a Prepared>);

pub(in crate::inventory::postgres) async fn persist(
    tx: &mut Transaction<'_, Postgres>,
    registry: &SchemaRegistry,
    states: &BTreeMap<&ResourceKey, State<'_>>,
    copy_min_rows: Option<usize>,
) -> Result<(), StoreError> {
    persist_groups(tx, groups(registry, states)?, copy_min_rows).await
}

async fn persist_groups(
    tx: &mut Transaction<'_, Postgres>,
    groups: Vec<KindRows<'_>>,
    copy_min_rows: Option<usize>,
) -> Result<(), StoreError> {
    let mut statements = Vec::new();
    let mut bind_count = 0usize;
    for (schema, rows) in groups {
        let kind_bind_count = schema.columns().len().saturating_add(KIND_BIND_BASE);
        let enough_rows = copy_min_rows.is_some_and(|minimum| {
            rows.iter()
                .filter(|row| row.content_changed)
                .take(minimum)
                .count()
                == minimum
        });
        if kind_bind_count > MAX_BIND_PARAMETERS || enough_rows {
            staged(tx, schema, &rows, &statements).await?;
            statements.clear();
            bind_count = 0;
            continue;
        }
        if bind_count.saturating_add(kind_bind_count) > MAX_BIND_PARAMETERS {
            flush(tx, &mut statements).await?;
            bind_count = 0;
        }
        bind_count = bind_count.saturating_add(kind_bind_count);
        statements.push((schema, rows));
    }
    flush(tx, &mut statements).await
}

pub(super) async fn direct(
    tx: &mut Transaction<'_, Postgres>,
    registry: &SchemaRegistry,
    states: &BTreeMap<&ResourceKey, State<'_>>,
) -> Result<(), StoreError> {
    for (schema, rows) in groups(registry, states)? {
        let statement = direct_copy_statement(schema);
        copy::load_direct(tx, &statement, &rows, |buffer, row| {
            encode(buffer, schema, row)
        })
        .await?;
    }
    Ok(())
}

fn direct_copy_statement(schema: &KindSchema) -> String {
    let mut statement = format!(
        "COPY inventory.\"{}\"(account,region,id,content_hash,first_seen,last_changed,record",
        schema.table().as_str()
    );
    schema.columns().iter().for_each(|column| {
        statement.push_str(",\"");
        statement.push_str(column.name());
        statement.push('"');
    });
    statement.push_str(") FROM STDIN (FORMAT binary)");
    statement
}

fn groups<'a>(
    registry: &'a SchemaRegistry,
    states: &'a BTreeMap<&ResourceKey, State<'_>>,
) -> Result<Vec<KindRows<'a>>, StoreError> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for state in states.values().filter(|state| state.facet_changed) {
        let row = state
            .prepared
            .as_ref()
            .ok_or(StoreError::Invalid("resource was not prepared"))?;
        groups.entry(&state.key.kind).or_default().push(row);
    }
    let schemas = registry.schemas();
    let search_depth = match usize::try_from(schemas.len().ilog2().saturating_add(1)) {
        Ok(depth) => depth,
        Err(_) => usize::MAX,
    };
    let scan = groups.len().saturating_mul(search_depth) >= schemas.len();
    let mut ordered = schemas.iter();
    groups
        .into_iter()
        .map(|(kind, rows)| {
            let schema = if scan {
                ordered
                    .find(|schema| schema.kind() == kind)
                    .map(AsRef::as_ref)
            } else {
                registry.schema(kind.as_str())
            }
            .ok_or(StoreError::Invalid("observation kind has no schema"))?;
            Ok((schema, rows))
        })
        .collect()
}

async fn staged(
    tx: &mut Transaction<'_, Postgres>,
    schema: &KindSchema,
    rows: &[&Prepared],
    preceding: &[KindRows<'_>],
) -> Result<(), StoreError> {
    let stage = copy::kind_stage(schema.table())?;
    let table = schema.table().as_str();
    let create = format!(
        "CREATE TEMPORARY TABLE IF NOT EXISTS \"{stage}\" (LIKE inventory.\"{table}\") ON COMMIT DROP"
    );
    let copy = format!("COPY pg_temp.\"{stage}\" FROM STDIN (FORMAT binary)");
    copy::load(tx, AssertSqlSafe(create), &copy, rows, |buffer, row| {
        encode(buffer, schema, row)
    })
    .await?;
    let mut query = statement(preceding)?;
    if !preceding.is_empty() {
        query.push(",");
    }
    query.push("input AS (DELETE FROM pg_temp.\"");
    query.push(&stage).push("\" RETURNING *) ");
    insert_header(&mut query, schema);
    schema.columns().iter().for_each(|column| {
        query.push(",u.\"").push(column.name()).push("\"");
    });
    query.push(" FROM input u");
    depend_on_previous(&mut query, preceding.len());
    query.push(" WHERE true");
    conflict(&mut query, schema);
    query.build().execute(&mut **tx).await?;
    Ok(())
}

fn encode(buffer: &mut Vec<u8>, schema: &KindSchema, row: &Prepared) -> Result<(), StoreError> {
    let observation = &row.aggregate.observation;
    let key = observation.key();
    let count = schema
        .columns()
        .len()
        .checked_add(7)
        .ok_or(StoreError::Invalid("too many PostgreSQL COPY columns"))?;
    copy::row(buffer, count)?;
    [
        Field::Text(key.account.as_str()),
        Field::Text(key.region.as_str()),
        Field::Text(key.id.as_str()),
        Field::Bytes(&row.hash),
        Field::Bigint(row.first_seen),
        Field::Bigint(row.last_changed),
        Field::Bytes(observation.record().as_bytes()),
    ]
    .into_iter()
    .try_for_each(|field| copy::field(buffer, field))?;
    schema
        .columns()
        .iter()
        .try_for_each(|column| copy::field(buffer, scalar(observation, column)?))
}

fn scalar<'a>(observation: &'a Observation, column: &Column) -> Result<Field<'a>, StoreError> {
    match (arrays::value(observation, column)?, column.scalar()) {
        (None | Some(ValueRef::Null), _) => Ok(Field::Null),
        (Some(ValueRef::Bool(value)), ScalarType::Bool) => Ok(Field::Boolean(value)),
        (Some(ValueRef::Int(value)), ScalarType::Integer) => Ok(Field::Bigint(value)),
        (Some(ValueRef::Float(value)), ScalarType::Real) => Ok(Field::Double(value.to_f64())),
        (Some(ValueRef::Text(value)), ScalarType::Text) if value.contains('\0') => {
            Err(arrays::nul_text())
        }
        (Some(ValueRef::Text(value)), ScalarType::Text) => Ok(Field::Text(value)),
        (Some(ValueRef::Bytes(value)), ScalarType::Blob) => Ok(Field::Bytes(value)),
        (Some(ValueRef::Time(value)), ScalarType::Timestamp) => Ok(Field::Timestamp(value)),
        (Some(ValueRef::Bool(_)), _) => Err(arrays::mismatch()),
        (Some(ValueRef::Int(_)), _) => Err(arrays::mismatch()),
        (Some(ValueRef::Float(_)), _) => Err(arrays::mismatch()),
        (Some(ValueRef::Text(_)), _) => Err(arrays::mismatch()),
        (Some(ValueRef::Bytes(_)), _) => Err(arrays::mismatch()),
        (Some(ValueRef::Time(_)), _) => Err(arrays::mismatch()),
        (Some(ValueRef::List(_)), _) => Err(arrays::mismatch()),
        (Some(ValueRef::Map(_)), _) => Err(arrays::mismatch()),
    }
}

fn statement(groups: &[KindRows<'_>]) -> Result<QueryBuilder<Postgres>, StoreError> {
    let mut query = QueryBuilder::new("WITH ");
    for (index, (schema, rows)) in groups.iter().enumerate() {
        if index > 0 {
            query.push(",");
        }
        query.push("kind_rows_").push(index).push(" AS (");
        insert_header(&mut query, schema);
        projection(&mut query, schema);
        query.push(" FROM UNNEST(");
        identity(&mut query, rows);
        payload(&mut query, rows);
        for column in schema.columns() {
            query.push(",");
            Array::new(rows, column)?.bind(&mut query);
        }
        query.push(") u(account,region,id,content_hash,first_seen,last_changed,record");
        for (column_index, _) in schema.columns().iter().enumerate() {
            query.push(",c").push(column_index);
        }
        query.push(")");
        depend_on_previous(&mut query, index);
        conflict(&mut query, schema);
        query.push(" RETURNING 1)");
    }
    Ok(query)
}

fn depend_on_previous(query: &mut QueryBuilder<Postgres>, index: usize) {
    if let Some(previous) = index.checked_sub(1) {
        query
            .push(" CROSS JOIN (SELECT count(*) FROM kind_rows_")
            .push(previous)
            .push(") prior");
    }
}

async fn flush(
    tx: &mut Transaction<'_, Postgres>,
    groups: &mut Vec<KindRows<'_>>,
) -> Result<(), StoreError> {
    if groups.is_empty() {
        return Ok(());
    }
    statement(groups)?
        .push(" SELECT 1")
        .build()
        .execute(&mut **tx)
        .await?;
    groups.clear();
    Ok(())
}

fn insert_header(query: &mut QueryBuilder<Postgres>, schema: &KindSchema) {
    query
        .push("INSERT INTO inventory.\"")
        .push(schema.table().as_str())
        .push("\"(account,region,id,content_hash,first_seen,last_changed,record");
    for column in schema.columns() {
        query.push(",\"").push(column.name()).push("\"");
    }
    query.push(
        ") SELECT u.account,u.region,u.id,u.content_hash,u.first_seen,u.last_changed,u.record",
    );
}

fn projection(query: &mut QueryBuilder<Postgres>, schema: &KindSchema) {
    for (index, column) in schema.columns().iter().enumerate() {
        query.push(",");
        if column.scalar() == ScalarType::Timestamp {
            query
                .push("timestamptz '2000-01-01 00:00:00+00' + u.c")
                .push(index);
        } else {
            query.push("u.c").push(index);
        }
    }
}

fn identity(query: &mut QueryBuilder<Postgres>, rows: &[&Prepared]) {
    let keys = rows.iter().map(|row| row.aggregate.observation.key());
    let mut values = Vec::with_capacity(rows.len());
    values.extend(keys.clone().map(|key| key.account.as_str()));
    query.push_bind(values.as_slice()).push("::text[],");
    values.clear();
    values.extend(keys.clone().map(|key| key.region.as_str()));
    query.push_bind(values.as_slice()).push("::text[],");
    values.clear();
    values.extend(keys.map(|key| key.id.as_str()));
    query.push_bind(values.as_slice()).push("::text[],");
}

fn payload(query: &mut QueryBuilder<Postgres>, rows: &[&Prepared]) {
    let mut bytes = Vec::with_capacity(rows.len());
    bytes.extend(rows.iter().map(|row| row.hash.as_slice()));
    query.push_bind(bytes.as_slice()).push("::bytea[],");
    bytes.clear();
    {
        let mut times = Vec::with_capacity(rows.len());
        times.extend(rows.iter().map(|row| row.first_seen));
        query.push_bind(times.as_slice()).push("::bigint[],");
        times.clear();
        times.extend(rows.iter().map(|row| row.last_changed));
        query.push_bind(times.as_slice()).push("::bigint[],");
    }
    bytes.extend(
        rows.iter()
            .map(|row| row.aggregate.observation.record().as_bytes()),
    );
    query.push_bind(bytes.as_slice()).push("::bytea[]");
}

fn conflict(query: &mut QueryBuilder<Postgres>, schema: &KindSchema) {
    query.push(" ON CONFLICT(account,region,id) DO UPDATE SET content_hash=EXCLUDED.content_hash,last_changed=EXCLUDED.last_changed,record=EXCLUDED.record");
    for column in schema.columns() {
        query
            .push(",\"")
            .push(column.name())
            .push("\"=EXCLUDED.\"")
            .push(column.name())
            .push("\"");
    }
    query
        .push(" WHERE \"")
        .push(schema.table().as_str())
        .push("\".content_hash IS DISTINCT FROM EXCLUDED.content_hash OR \"");
    query
        .push(schema.table().as_str())
        .push("\".record IS DISTINCT FROM EXCLUDED.record");
}

#[cfg(test)]
mod probe;

#[cfg(test)]
mod text_tests {
    use super::{Column, Observation, ResourceKey, ScalarType, scalar};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
    use std::collections::BTreeMap;

    #[test]
    fn text_scalar_with_nul_is_rejected_before_postgres() -> Result<(), Box<dyn std::error::Error>>
    {
        let key = ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::Test::Resource")?,
            id: ResourceId::parse("one")?,
        };
        let field = FieldId::new(1)?;
        let record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(field),
            Value::Text("a\0b".to_owned()),
        )])))?;
        let observation = Observation::new(key, record, &Exclusions::none(), None)?;
        let column = Column::new(vec![field], ScalarType::Text)?;
        assert!(scalar(&observation, &column).is_err());
        Ok(())
    }
}
