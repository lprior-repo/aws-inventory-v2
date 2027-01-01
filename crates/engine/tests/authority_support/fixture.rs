use inventory_core::catalog::{
    CATALOG_VERSION, CatalogKey,
    runtime::{RUNTIME_METADATA_VERSION, compiled_inputs_sha256},
};
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Observation, OperationId, ReferenceTarget, Region, Relation,
    ResourceId, ResourceKey, ScalarType, ScopeKey, ServiceId, UnresolvedReference,
};
use inventory_core::record::{Exclusions, FieldId, Key, ListRef, Record, Value, encode_list};

use inventory_engine::inventory::PageCommit;
use sha2::Digest;
use std::collections::BTreeMap;

pub(super) type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(super) fn scope(region: &str) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse(region)?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings")?,
        None,
    )?)
}

pub(super) fn resource(id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Example::Thing")?,
        id: ResourceId::parse(id)?,
    })
}

pub(super) fn observation(id: &str, value: &str) -> TestResult<Observation> {
    let field = FieldId::new(1)?;
    let fields = BTreeMap::from([(Key::Field(field), Value::Text(value.to_owned()))]);
    let record = Record::encode(&Value::Map(fields))?;
    Ok(Observation::new(
        resource(id)?,
        record,
        &Exclusions::none(),
        None,
    )?)
}

pub(super) fn unresolved(from: &str, target: &str) -> TestResult<UnresolvedReference> {
    Ok(UnresolvedReference {
        from: resource(from)?,
        relation: Relation::parse("references")?,
        source: EdgeSource::ReviewedRule,
        target: ReferenceTarget::new(
            AccountId::parse("123456789012")?,
            Region::parse("us-east-1")?,
            Kind::parse("AWS::Example::Thing")?,
            vec![FieldId::new(1)?],
            ResourceId::parse(target)?,
        )?,
    })
}

pub(super) fn page(
    lease: inventory_engine::inventory::WorkLease,
    observations: Vec<Observation>,
    done: bool,
    next_token: Option<Vec<u8>>,
    at: i64,
) -> PageCommit {
    let continuation_digest = next_token
        .as_ref()
        .map(|token| <[u8; 32]>::from(sha2::Sha256::digest(token.as_slice())));
    PageCommit {
        lease,
        observations,
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token,
        continuation_digest,
        children: Vec::new(),
        done,
        observed_at_ms: at,
    }
}

pub(super) fn catalog_bytes() -> TestResult<Vec<u8>> {
    modeled_catalog(None, false)
}

pub(super) fn branch_catalog_bytes(base_discovery: bool) -> TestResult<Vec<u8>> {
    let fixed = |value: &str| {
        wire_map([
            (1, Value::List(vec![Value::Int(2)])),
            (2, Value::Int(2)),
            (3, Value::Text(value.to_owned())),
        ])
    };
    let branch = |name: &str, emission, value: &str| {
        wire_map([
            (1, Value::Text(name.to_owned())),
            (2, Value::List(vec![fixed(value)?])),
            (3, Value::Int(0)),
            (5, Value::Int(emission)),
        ])
    };
    let Value::Map(mut plan) = callable_plan(false)? else {
        return Err("synthetic callable plan is not a map".into());
    };
    plan.insert(
        Key::Field(FieldId::new(7)?),
        Value::List(vec![fixed("base-name")?]),
    );
    plan.insert(
        Key::Field(FieldId::new(16)?),
        Value::List(vec![
            branch("DISCOVER", 1, "discovery-name")?,
            branch("EMIT", 0, "emitting-name")?,
        ]),
    );
    plan.insert(
        Key::Field(FieldId::new(19)?),
        Value::Int(i64::from(base_discovery)),
    );
    if base_discovery {
        plan.insert(
            Key::Field(FieldId::new(6)?),
            wire_map([(1, Value::Int(2)), (2, Value::List(Vec::new()))])?,
        );
    }
    catalog_with_plan(Value::Map(plan))
}

fn catalog_with_plan(plan: Value) -> TestResult<Vec<u8>> {
    let record = Record::from_bytes(catalog_bytes()?)?;
    let mut root = inventory_core::record::ValueRef::Map(record.root()).to_value()?;
    let Value::Map(fields) = &mut root else {
        return Err("catalog root is not a map".into());
    };
    let Some(Value::Map(extension)) = fields.get_mut(&Key::Field(FieldId::new(60_000)?)) else {
        return Err("runtime extension missing".into());
    };
    extension.insert(Key::Field(FieldId::new(2)?), Value::List(vec![plan]));
    seal_catalog(&mut root)?;
    Ok(Record::encode(&root)?.into_bytes())
}

pub(super) fn typed_relationship_catalog(relations: Vec<Value>, dual: bool) -> TestResult<Vec<u8>> {
    let record = Record::from_bytes(modeled_catalog(None, dual)?)?;
    let mut root = inventory_core::record::ValueRef::Map(record.root()).to_value()?;
    let Value::Map(fields) = &mut root else {
        return Err("catalog root is not a map".into());
    };
    let Some(Value::Map(extension)) = fields.get_mut(&Key::Field(FieldId::new(60_000)?)) else {
        return Err("runtime extension missing".into());
    };
    extension.insert(Key::Field(FieldId::new(4)?), Value::List(relations));
    seal_catalog(&mut root)?;
    Ok(Record::encode(&root)?.into_bytes())
}

pub(super) fn model_relation_catalog(bytes: Vec<u8>) -> TestResult<Vec<u8>> {
    let record = Record::from_bytes(bytes)?;
    let mut root = inventory_core::record::ValueRef::Map(record.root()).to_value()?;
    let Value::Map(fields) = &mut root else {
        return Err("catalog root is not a map".into());
    };
    let Some(Value::Map(extension)) = fields.get_mut(&Key::Field(FieldId::new(60_000)?)) else {
        return Err("runtime extension missing".into());
    };
    let Some(Value::List(relations)) = extension.get_mut(&Key::Field(FieldId::new(4)?)) else {
        return Err("relationships missing".into());
    };
    let mut relation = relations.first().ok_or("relationship missing")?.clone();
    let Value::Map(map_fields) = &mut relation else {
        return Err("relationship is not a map".into());
    };
    map_fields.insert(Key::Field(FieldId::new(7)?), Value::Int(0));
    relations.push(relation);
    seal_catalog(&mut root)?;
    Ok(Record::encode(&root)?.into_bytes())
}

fn modeled_catalog(scalar: Option<ScalarType>, dual: bool) -> TestResult<Vec<u8>> {
    let member = |id| {
        catalog_map([
            (CatalogKey::MemberId, Value::Int(id)),
            (CatalogKey::MemberTarget, Value::Int(-3)),
            (CatalogKey::MemberRequired, Value::Bool(false)),
        ])
    };
    let input = catalog_map([
        (CatalogKey::Name, Value::Text("Input".into())),
        (CatalogKey::Kind, Value::Int(14)),
        (
            CatalogKey::Members,
            Value::List(vec![member(2)?, member(3)?]),
        ),
    ])?;
    let output = catalog_map([
        (CatalogKey::Name, Value::Text("Thing".into())),
        (CatalogKey::Kind, Value::Int(14)),
        (
            CatalogKey::Members,
            Value::List(if dual {
                vec![member(1)?, member(4)?, member(5)?]
            } else {
                vec![member(1)?]
            }),
        ),
    ])?;
    let shapes = vec![input, output];
    let shape_bytes = encode_list(&shapes)?;
    let shape_offsets = ListRef::from_bytes(&shape_bytes)?
        .encoded_item_offsets()?
        .iter()
        .flat_map(|offset| offset.to_be_bytes())
        .collect();
    let next_output = match scalar {
        None => 1,
        Some(ScalarType::Bool) => -2,
        Some(ScalarType::Integer) => -7,
        Some(ScalarType::Text) => -3,
        Some(_) => return Err("unsupported fixture scalar".into()),
    };
    let operation = catalog_map([
        (CatalogKey::Name, Value::Text("ListThings".into())),
        (CatalogKey::Flags, Value::Int(31)),
        (CatalogKey::Input, Value::Int(0)),
        (CatalogKey::Output, Value::Int(next_output)),
    ])?;
    let service = catalog_map([
        (CatalogKey::Name, Value::Text("example".into())),
        (CatalogKey::ApiVersion, Value::Text("1".into())),
        (CatalogKey::ServiceShape, Value::Text("n#example".into())),
        (
            CatalogKey::Protocols,
            Value::List(vec![Value::Text("aws.protocols#restJson1".into())]),
        ),
        (CatalogKey::Operations, Value::List(vec![operation])),
        (CatalogKey::Shapes, Value::List(shapes)),
        (CatalogKey::ShapeOffsets, Value::Bytes(shape_offsets)),
        (CatalogKey::Resources, Value::List(vec![])),
    ])?;
    let (names, offsets) = field_registry_values();
    let mut root = catalog_map([
        (CatalogKey::Format, Value::Int(CATALOG_VERSION)),
        (
            CatalogKey::ModelsCommit,
            Value::Text("synthetic-example-fixture".into()),
        ),
        (CatalogKey::FieldNames, names),
        (CatalogKey::FieldNameOffsets, offsets),
        (
            CatalogKey::Services,
            Value::List(vec![Value::Bytes(Record::encode(&service)?.into_bytes())]),
        ),
    ])?;
    let Value::Map(fields) = &mut root else {
        return Err("catalog root is not a map".into());
    };
    fields.insert(
        Key::Field(FieldId::new(60_000)?),
        runtime_metadata(scalar, dual)?,
    );
    seal_catalog(&mut root)?;
    Ok(Record::encode(&root)?.into_bytes())
}

fn seal_catalog(root: &mut Value) -> TestResult {
    let Value::Map(fields) = root else {
        return Err("catalog root is not a map".into());
    };
    let mut base = fields.clone();
    base.remove(&Key::Field(FieldId::new(60_000)?));
    let model_hash = sha2::Sha256::digest(Record::encode(&Value::Map(base))?.as_bytes());
    let extension = fields
        .get_mut(&Key::Field(FieldId::new(60_000)?))
        .ok_or("runtime extension missing")?;
    let encoded = Record::encode(extension)?;
    let reviewed = compiled_inputs_sha256(encoded.root())?;
    let source_hash = sha2::Sha256::digest(include_bytes!("fixture.rs"));
    let Value::Map(map_extension) = extension else {
        return Err("runtime extension is not a map".into());
    };
    map_extension.insert(
        Key::Field(FieldId::new(7)?),
        wire_map([
            (1, Value::Int(1)),
            (
                2,
                wire_map([(1, Value::Int(1)), (2, Value::Bytes(model_hash.to_vec()))])?,
            ),
            (3, Value::Int(1)),
            (4, Value::Bytes(source_hash.to_vec())),
            (5, Value::Null),
            (6, Value::Bytes(source_hash.to_vec())),
            (7, Value::Bytes(reviewed.to_vec())),
        ])?,
    );
    Ok(())
}

fn runtime_metadata(scalar: Option<ScalarType>, dual: bool) -> TestResult<Value> {
    let path = if scalar.is_some() {
        Vec::new()
    } else {
        vec![Value::Int(1)]
    };
    let scalar_id = match scalar {
        Some(ScalarType::Bool) => 0,
        Some(ScalarType::Integer) => 1,
        None | Some(ScalarType::Text) => 3,
        Some(_) => return Err("unsupported fixture scalar".into()),
    };
    let column = wire_map([(1, Value::List(path.clone())), (2, Value::Int(scalar_id))])?;
    let columns = if dual {
        vec![
            column,
            wire_map([(1, Value::List(vec![Value::Int(4)])), (2, Value::Int(3))])?,
        ]
    } else {
        vec![column]
    };
    let schema = wire_map([
        (1, Value::Text("AWS::Example::Thing".into())),
        (2, Value::Text("thing_table".into())),
        (3, Value::List(columns)),
        (4, Value::Null),
    ])?;
    let coverage = wire_map([
        (1, Value::Null),
        (2, Value::Text("AWS::Example::Thing".into())),
        (3, Value::Bool(true)),
        (4, Value::Null),
        (5, Value::Bool(true)),
    ])?;
    let plan = callable_plan(scalar.is_some())?;
    let relations = if scalar.is_none() || scalar == Some(ScalarType::Text) {
        let rules = [
            (2, "references", path.clone()),
            (3, "depends-on", path.clone()),
        ];
        rules
            .into_iter()
            .chain(dual.then_some((3, "depends-on", vec![Value::Int(4)])))
            .map(|(source, relation, target_path)| {
                wire_map([
                    (1, Value::Text("AWS::Example::Thing".into())),
                    (2, Value::List(vec![Value::Int(source)])),
                    (3, Value::Text("AWS::Example::Thing".into())),
                    (4, Value::List(target_path)),
                    (5, Value::Text(relation.into())),
                    (6, Value::Int(0)),
                    (7, Value::Int(1)),
                    (10, Value::Int(1)),
                ])
            })
            .collect::<TestResult<Vec<_>>>()?
    } else {
        Vec::new()
    };
    let decision = wire_map([
        (1, Value::Text("example".into())),
        (2, Value::Text("ListThings".into())),
        (3, Value::Int(0)),
    ])?;
    wire_map([
        (1, Value::Int(RUNTIME_METADATA_VERSION)),
        (2, Value::List(vec![plan])),
        (3, Value::List(vec![schema])),
        (4, Value::List(relations)),
        (5, Value::List(vec![coverage])),
        (6, Value::List(vec![decision])),
    ])
}

fn callable_plan(scalar: bool) -> TestResult<Value> {
    wire_map([
        (1, Value::Text("example".into())),
        (2, Value::Text("ListThings".into())),
        (3, Value::Text("AWS::Example::Thing".into())),
        (4, Value::Int(0)),
        (5, wire_map([(1, Value::Int(0))])?),
        (
            6,
            if scalar {
                wire_map([
                    (1, Value::Int(2)),
                    (2, Value::List(vec![Value::List(vec![])])),
                ])?
            } else {
                wire_map([(1, Value::Int(0)), (2, Value::List(vec![Value::Int(1)]))])?
            },
        ),
        (7, Value::List(vec![])),
        (
            8,
            wire_map([
                (1, wire_map([(1, Value::Int(0))])?),
                (2, Value::List(vec![])),
            ])?,
        ),
        (9, Value::List(vec![])),
        (
            10,
            wire_map([
                (1, Value::Text("https://example.invalid".into())),
                (2, Value::Text("us-east-1".into())),
                (3, Value::Text("example".into())),
                (4, Value::Int(0)),
                (5, Value::Int(0)),
                (7, Value::Int(0)),
                (8, Value::Int(0)),
            ])?,
        ),
        (
            11,
            wire_map([
                (1, Value::Text("test catalog".into())),
                (2, Value::Text("reviewer".into())),
                (3, Value::Text("2026-01-01".into())),
                (4, Value::Text("fixture".into())),
                (5, Value::Int(0)),
                (6, Value::Int(0)),
                (7, Value::Int(0)),
                (8, Value::Int(0)),
            ])?,
        ),
        (12, wire_map([(1, Value::Int(0))])?),
        (13, Value::Int(5)),
    ])
}

pub(super) fn wire_map(fields: impl IntoIterator<Item = (u32, Value)>) -> TestResult<Value> {
    let pairs = fields
        .into_iter()
        .map(|(id, value)| Ok((Key::Field(FieldId::new(id)?), value)))
        .collect::<Result<BTreeMap<_, _>, inventory_core::record::RecordError>>()?;
    Ok(Value::Map(pairs))
}

fn catalog_map(fields: impl IntoIterator<Item = (CatalogKey, Value)>) -> TestResult<Value> {
    let pairs = fields
        .into_iter()
        .map(|(key, value)| Ok((Key::Field(key.field()?), value)))
        .collect::<Result<BTreeMap<_, _>, inventory_core::record::RecordError>>()?;
    Ok(Value::Map(pairs))
}

fn field_registry_values() -> (Value, Value) {
    (
        Value::Bytes(b"NameReferenceValueDependencyValueAliasRevision".to_vec()),
        Value::Bytes(
            [0_u32, 4, 4, 18, 18, 33, 33, 38, 38, 46]
                .into_iter()
                .flat_map(u32::to_be_bytes)
                .collect(),
        ),
    )
}
