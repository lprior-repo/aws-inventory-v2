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

#[path = "postgres_support/catalog_store.rs"]
mod catalog_store;
mod postgres_support;

#[allow(
    dead_code,
    reason = "shared via #[path]; each test target uses a subset of the helpers"
)]
#[path = "authority_support/projection_reads.rs"]
mod projection_reads;
#[allow(
    dead_code,
    reason = "shared via #[path]; each test target uses a subset of the helpers"
)]
mod support {
    include!("authority_support/fixture.rs");

    pub(super) fn list_catalog(source: i64, mode: i64) -> TestResult<Vec<u8>> {
        let record = Record::from_bytes(catalog_bytes()?)?;
        let Value::Map(mut root) =
            inventory_core::record::ValueRef::Map(record.root()).to_value()?
        else {
            return Err("catalog root is not a map".into());
        };
        let Some(Value::List(services)) = root.get_mut(&Key::Field(CatalogKey::Services.field()?))
        else {
            return Err("catalog services missing".into());
        };
        let Some(Value::Bytes(bytes)) = services.first_mut() else {
            return Err("service missing".into());
        };
        let record_copy = Record::from_bytes(bytes.clone())?;
        let Value::Map(mut service) =
            inventory_core::record::ValueRef::Map(record_copy.root()).to_value()?
        else {
            return Err("service is not a map".into());
        };
        let Some(Value::List(shapes)) = service.get_mut(&Key::Field(CatalogKey::Shapes.field()?))
        else {
            return Err("service shapes missing".into());
        };
        let shape_index = if source == 0 { 1 } else { 0 };
        let Some(Value::Map(shape)) = shapes.get_mut(shape_index) else {
            return Err("source shape missing".into());
        };
        let Some(Value::List(members)) = shape.get_mut(&Key::Field(CatalogKey::Members.field()?))
        else {
            return Err("source members missing".into());
        };
        let member_id = Key::Field(CatalogKey::MemberId.field()?);
        let replacement = catalog_map([
            (CatalogKey::MemberId, Value::Int(2)),
            (CatalogKey::MemberTarget, Value::Int(2)),
            (CatalogKey::MemberRequired, Value::Bool(false)),
        ])?;
        if let Some(member) = members.iter_mut().find(|member|
            matches!(member, Value::Map(fields) if fields.get(&member_id) == Some(&Value::Int(2)))) {
            *member = replacement;
        } else {
            members.push(replacement);
        }
        shapes.push(catalog_map([
            (CatalogKey::Name, Value::Text("References".into())),
            (CatalogKey::Kind, Value::Int(16)),
            (CatalogKey::Element, Value::Int(-3)),
        ])?);
        let offsets = ListRef::from_bytes(&encode_list(shapes)?)?
            .encoded_item_offsets()?
            .into_iter()
            .flat_map(u32::to_be_bytes)
            .collect();
        service.insert(
            Key::Field(CatalogKey::ShapeOffsets.field()?),
            Value::Bytes(offsets),
        );
        *bytes = Record::encode(&Value::Map(service))?.into_bytes();
        let Some(Value::Map(extension)) = root.get_mut(&Key::Field(FieldId::new(60_000)?)) else {
            return Err("runtime extension missing".into());
        };
        let target_path = if mode == 4 {
            Vec::new()
        } else {
            vec![Value::Int(1)]
        };
        extension.insert(
            Key::Field(FieldId::new(4)?),
            Value::List(vec![wire_map([
                (1, Value::Text("AWS::Example::Thing".into())),
                (2, Value::List(vec![Value::Int(2)])),
                (3, Value::Text("AWS::Example::Thing".into())),
                (4, Value::List(target_path)),
                (5, Value::Text("references".into())),
                (6, Value::Int(0)),
                (7, Value::Int(1)),
                (10, Value::Int(source)),
                (11, Value::Int(0)),
                (12, Value::Int(mode)),
            ])?]),
        );
        let mut map_root = Value::Map(root);
        seal_catalog(&mut map_root)?;
        Ok(Record::encode(&map_root)?.into_bytes())
    }

    pub(super) fn scalar_term_catalog(component: bool) -> TestResult<Vec<u8>> {
        let mut fields = vec![
            (1, Value::Text("AWS::Example::Thing".into())),
            (2, Value::List(vec![Value::Int(2)])),
            (3, Value::Text("AWS::Example::Thing".into())),
            (4, Value::List(vec![])),
            (5, Value::Text("references".into())),
            (6, Value::Int(0)),
            (7, Value::Int(1)),
            (10, Value::Int(1)),
            (11, Value::Int(0)),
            (12, Value::Int(4)),
        ];
        if component {
            fields.push((
                14,
                Value::List(vec![wire_map([
                    (1, Value::Int(1)),
                    (2, Value::List(vec![Value::Int(3)])),
                    (3, Value::Int(0)),
                    (4, Value::List(vec![Value::Int(1)])),
                    (5, Value::Int(0)),
                ])?]),
            ));
        } else {
            fields.push((
                13,
                wire_map([
                    (1, Value::Int(1)),
                    (2, Value::Int(0)),
                    (3, Value::List(vec![Value::Int(3)])),
                    (4, Value::Text("target-name".into())),
                ])?,
            ));
        }
        typed_relationship_catalog(vec![wire_map(fields)?], false)
    }
}
#[path = "authority_support/snapshot.rs"]
mod snapshot;

use inventory_core::{
    catalog::runtime::{RelationTargetMode, RuntimeCatalog},
    inventory::{
        Edge, EdgeSource, Observation, ReferenceTarget, ReferenceTargetInput, Relation, ResourceId,
        UnresolvedReference,
    },
    record::{Exclusions, FieldId, Key, Record, Value},
};
use inventory_engine::inventory::PageAdmissionError;
use inventory_engine::inventory::PermissionError;
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, ProjectionEdgeHeader, SchemaRegistry,
    StoreError, SweepId, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::PgPool;
use std::collections::BTreeMap;
use support::*;

fn record(fields: impl IntoIterator<Item = (u32, Value)>) -> TestResult<Record> {
    let inner_fields = fields
        .into_iter()
        .map(|(id, value)| Ok((Key::Field(FieldId::new(id)?), value)))
        .collect::<Result<BTreeMap<_, _>, inventory_core::record::RecordError>>()?;
    Ok(Record::encode(&Value::Map(inner_fields))?)
}

fn source_observation(value: Value) -> TestResult<Observation> {
    Ok(Observation::new(
        resource("source")?,
        record([(1, Value::Text("source-name".into())), (2, value)])?,
        &Exclusions::none(),
        None,
    )?)
}

fn reference(value: &str, mode: RelationTargetMode) -> TestResult<UnresolvedReference> {
    let key = resource("target")?;
    let path = if mode == RelationTargetMode::CanonicalId {
        vec![]
    } else {
        vec![FieldId::new(1)?]
    };
    Ok(UnresolvedReference {
        from: resource("source")?,
        relation: Relation::parse("references")?,
        source: EdgeSource::ReviewedRule,
        target: ReferenceTarget::typed(ReferenceTargetInput {
            account: key.account,
            region: key.region,
            kind: key.kind,
            path,
            value: ResourceId::parse(value)?,
            mode,
        })?,
    })
}

async fn with_list_store(
    catalog: &[u8],
    check: impl AsyncFnOnce(&PgStore, &PgPool, &str) -> TestResult,
) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let pool = PgPool::connect(database.url()).await?;
    let runtime = RuntimeCatalog::from_bytes(catalog)?;
    let registry = SchemaRegistry::new(catalog, runtime.schemas().to_vec())?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    let result = check(&store, &pool, database.url()).await;
    store.close().await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn list_page(store: &PgStore, source: i64, values: Value) -> TestResult<PageCommit> {
    let bindings = if source == 1 {
        record([(2, values.clone())])?
    } else {
        record([])?
    };
    store
        .seed_works(&[WorkSpec::new(
            SweepId::new("membership".into())?,
            scope("us-east-1")?,
            None,
            bindings.into_bytes(),
        )?])
        .await?;
    let lease = store
        .claim(&SweepId::new("membership".into())?, 100, 20)
        .await?
        .ok_or("lease missing")?;
    let observations = vec![
        source_observation(if source == 0 { values } else { Value::Null })?,
        observation("target", "target-name")?,
        observation("other", "other-name")?,
    ];
    Ok(page(lease, observations, true, None, 101))
}

async fn assert_edges(store: &PgStore, expected: &[(&str, EdgeSource)]) -> TestResult {
    let actual =
        projection_reads::projection_edges_for(store, &resource("source")?, None, 10).await?;
    let edges = expected
        .iter()
        .map(|(id, source)| {
            Ok(ProjectionEdgeHeader {
                from: resource("source")?,
                to: resource(id)?,
                relation: Relation::parse("references")?,
                source: source.as_str().to_owned(),
            })
        })
        .collect::<TestResult<Vec<_>>>()?;
    assert_eq!(actual.edges, edges);
    assert_eq!(actual.next, None);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_reviewed_text_list_when_exact_members_commit_then_both_edges_survive_reopen()
-> TestResult {
    for source in [0, 1] {
        for (mode, wire_mode, members) in [
            (
                RelationTargetMode::SelectedFields,
                0,
                ["target-name", "other-name"],
            ),
            (RelationTargetMode::CanonicalId, 4, ["target", "other"]),
        ] {
            with_list_store(&list_catalog(source, wire_mode)?, async |store, _, url| {
                let values = Value::List(
                    std::iter::once(Value::Null)
                        .chain(std::iter::once(Value::Text(String::new())))
                        .chain(members.iter().map(|member| Value::Text((*member).into())))
                        .collect(),
                );
                let mut page = list_page(store, source, values).await?;
                page.unresolved = members
                    .iter()
                    .map(|value| reference(value, mode))
                    .collect::<TestResult<Vec<_>>>()?;
                store.commit_page(page).await?;
                let reopened = crate::list_reference_authority::catalog_store::open_store(
                    url,
                    PgWriteConfig::default(),
                )
                .await?;
                assert_edges(
                    &reopened,
                    &[
                        ("other", EdgeSource::ReviewedRule),
                        ("target", EdgeSource::ReviewedRule),
                    ],
                )
                .await?;
                reopened.close().await;
                Ok(())
            })
            .await?;
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_reviewed_text_list_when_direct_edge_names_a_member_then_its_exact_pin_survives_reopen()
-> TestResult {
    for source in [0, 1] {
        for (wire_mode, value) in [(0, "target-name"), (4, "target")] {
            with_list_store(&list_catalog(source, wire_mode)?, async |store, _, url| {
                let mut page = list_page(
                    store,
                    source,
                    Value::List(vec![
                        Value::Text("unrelated".into()),
                        Value::Text(value.into()),
                    ]),
                )
                .await?;
                page.edges.push(Edge {
                    from: resource("source")?,
                    to: resource("target")?,
                    relation: Relation::parse("references")?,
                    source: EdgeSource::ReviewedRule,
                });
                store.commit_page(page).await?;
                let reopened = crate::list_reference_authority::catalog_store::open_store(
                    url,
                    PgWriteConfig::default(),
                )
                .await?;
                assert_edges(&reopened, &[("target", EdgeSource::ReviewedRule)]).await?;
                reopened.close().await;
                Ok(())
            })
            .await?;
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_reviewed_list_when_member_is_absent_or_a_later_element_is_malformed_then_whole_page_is_unchanged()
-> TestResult {
    for source in [0, 1] {
        for direct in [false, true] {
            for (values, expected) in [
                (
                    vec![],
                    "relationship evidence is not permitted by the checked catalog",
                ),
                (
                    vec![Value::Text("target-name-suffix".into())],
                    "relationship evidence is not permitted by the checked catalog",
                ),
                (
                    vec![Value::Text("target-name".into()), Value::Bool(true)],
                    "relationship source list element is not modeled text",
                ),
                (
                    vec![Value::Text("target-name".into()), Value::Int(7)],
                    "relationship source list element is not modeled text",
                ),
            ] {
                with_list_store(&list_catalog(source, 0)?, async |store, pool, _| {
                    let mut page = list_page(store, source, Value::List(values)).await?;
                    if direct {
                        page.edges.push(Edge {
                            from: resource("source")?,
                            to: resource("target")?,
                            relation: Relation::parse("references")?,
                            source: EdgeSource::ReviewedRule,
                        });
                    } else {
                        page.unresolved.push(reference(
                            "target-name",
                            RelationTargetMode::SelectedFields,
                        )?);
                    }
                    let before = snapshot::read_durable_state(pool).await?;
                    let result = store.commit_page(page).await;
                    assert!(matches!(
                        result,
                        Err(StoreError::PageAdmission(PageAdmissionError::Permissions(
                            PermissionError::Invalid(message)
                        ))) if message == expected
                    ));
                    assert_eq!(snapshot::read_durable_state(pool).await?, before);
                    Ok(())
                })
                .await?;
            }
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_scalar_guard_or_component_when_only_a_list_contains_its_value_then_no_authority_is_minted()
-> TestResult {
    for component in [false, true] {
        for direct in [false, true] {
            with_list_store(&scalar_term_catalog(component)?, async |store, pool, _| {
                let bindings = record([
                    (2, Value::Text("target".into())),
                    (3, Value::List(vec![Value::Text("target-name".into())])),
                ])?;
                store
                    .seed_works(&[WorkSpec::new(
                        SweepId::new("scalar-only".into())?,
                        scope("us-east-1")?,
                        None,
                        bindings.into_bytes(),
                    )?])
                    .await?;
                let lease = store
                    .claim(&SweepId::new("scalar-only".into())?, 100, 20)
                    .await?
                    .ok_or("lease missing")?;
                let mut page = page(
                    lease,
                    vec![
                        observation("source", "source-name")?,
                        observation("target", "target-name")?,
                    ],
                    true,
                    None,
                    101,
                );
                if direct {
                    page.edges.push(Edge {
                        from: resource("source")?,
                        to: resource("target")?,
                        relation: Relation::parse("references")?,
                        source: EdgeSource::ReviewedRule,
                    });
                } else {
                    let mut reference = reference("target", RelationTargetMode::CanonicalId)?;
                    if component {
                        reference.target = reference.target.with_components(vec![
                            inventory_core::inventory::ReferenceComponent {
                                mode: RelationTargetMode::SelectedFields,
                                path: vec![FieldId::new(1)?].into_boxed_slice(),
                                value: ResourceId::parse("target-name")?,
                            },
                        ])?;
                    }
                    page.unresolved.push(reference);
                }
                let before = snapshot::read_durable_state(pool).await?;
                let result = store.commit_page(page).await;
                assert!(matches!(
                    result,
                    Err(StoreError::PageAdmission(PageAdmissionError::Permissions(
                        PermissionError::Invalid(
                            "relationship evidence is not permitted by the checked catalog"
                        )
                    )))
                ));
                assert_eq!(snapshot::read_durable_state(pool).await?, before);
                Ok(())
            })
            .await?;
        }
    }
    Ok(())
}
