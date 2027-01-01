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

use super::*;
use crate::execution::page::child;
use crate::fixture_catalog::overlay::{OperationName, ServiceOverlay, SkipEvidence};
use inventory_core::inventory::{
    AccountId, DiscoveryContext, OperationId, Region, RegionId, ScopeKey, ServiceId,
};
use inventory_core::record::{Key, Record, Value};
use inventory_engine::inventory::{SchemaRegistry, SweepId};
use std::collections::BTreeMap;

fn compile(skip: bool) -> TestResult<fixture::Compiled> {
    let sources = [(
        "accessanalyzer",
        "2019-11-01",
        ["ListAnalyzers", "GetAnalyzer"].as_slice(),
    )];
    let ordinary = fixture::compile_many(&sources)?;
    if !skip {
        return Ok(ordinary);
    }
    let runtime = RuntimeCatalog::from_bytes(&ordinary.bytes)?;
    let fingerprint =
        SkipEvidence::fingerprint(&runtime, "accessanalyzer", "ListAnalyzers", "GetAnalyzer")?;
    fixture::compile_many_with(&sources, |service, policy| {
        let entries = policy
            .operations()
            .iter()
            .map(|(name, plan)| {
                let mut plan_copy = plan.clone();
                if name.as_str() == "ListAnalyzers" {
                    let child = OperationName::new("GetAnalyzer")?;
                    plan_copy.skip.push(child.clone());
                    plan_copy.skip_evidence.insert(
                        child,
                        SkipEvidence::new(
                            service,
                            "ListAnalyzers",
                            "GetAnalyzer",
                            &fingerprint,
                            "test seeded analyzer selected members and raw values",
                            1,
                            "2026-11-24T00:00:00Z",
                        )?,
                    );
                }
                Ok((name.as_str(), plan_copy))
            })
            .collect::<TestResult<Vec<_>>>()?;
        Ok(ServiceOverlay::new(service, entries)?)
    })
}

fn children(
    catalog: &RuntimeCatalog<'_>,
    fields: &catalog_tool::smithy::Registry,
) -> TestResult<usize> {
    let parent = catalog
        .lookup("accessanalyzer", "ListAnalyzers")
        .ok_or("parent missing")?;
    let index = crate::execution::page::consumer_index::ConsumerIndex::build(catalog)?;
    let account = AccountId::parse("123456789012")?;
    let region = RegionId::parse("us-east-1")?;
    let sweep = SweepId::new("skip-test".into())?;
    let scope = ScopeKey::new(
        account.clone(),
        Region::Regional(region.clone()),
        ServiceId::parse("accessanalyzer")?,
        OperationId::parse("ListAnalyzers")?,
        None,
    )?;
    let context = child::Context::new(parent, &sweep, &account, &region, &index);
    let field = |name: &str| {
        fields
            .id(name)
            .map(Key::Field)
            .ok_or_else(|| std::io::Error::other(format!("fixture field {name} absent")))
    };
    let response = Record::encode(&Value::Map(BTreeMap::from([(
        field("analyzers")?,
        Value::List(vec![Value::Map(BTreeMap::from([
            (
                field("arn")?,
                Value::Text(
                    "arn:aws:access-analyzer:us-east-1:123456789012:analyzer/example".to_owned(),
                ),
            ),
            (field("name")?, Value::Text("example".to_owned())),
            (field("type")?, Value::Text("ACCOUNT".to_owned())),
            (field("status")?, Value::Text("ACTIVE".to_owned())),
        ]))]),
    )])))?;
    let request = Record::encode(&Value::Map(Default::default()))?;
    let (_, work) = child::policy_dfgk_tests::project_children(
        catalog,
        &context,
        &scope,
        &request,
        &response,
        &DiscoveryContext::empty(),
    )?;
    Ok(work.len())
}

#[test]
fn hand_skip_compiles_and_produces_no_child_work() -> TestResult {
    let ordinary = compile(false)?;
    let ordinary_catalog = RuntimeCatalog::from_bytes(&ordinary.bytes)?;
    assert_eq!(children(&ordinary_catalog, &ordinary.fields)?, 1);
    let skipped = compile(true)?;
    let catalog = RuntimeCatalog::from_bytes(&skipped.bytes)?;
    let parent = catalog
        .lookup("accessanalyzer", "ListAnalyzers")
        .ok_or("parent missing")?;
    assert_eq!(parent.skips(), &[Box::<str>::from("GetAnalyzer")]);
    assert_eq!(children(&catalog, &skipped.fields)?, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn skipped_child_kind_keeps_its_postgres_table() -> TestResult {
    let compiled = compile(true)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let child = catalog
        .lookup("accessanalyzer", "GetAnalyzer")
        .ok_or("child missing")?;
    let parent = catalog
        .lookup("accessanalyzer", "ListAnalyzers")
        .ok_or("parent missing")?;
    assert_eq!(parent.kind(), child.kind());
    let schema = catalog
        .schemas()
        .iter()
        .find(|schema| schema.kind() == child.kind())
        .ok_or("schema missing")?;
    let registry = SchemaRegistry::new(&compiled.bytes, catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let pool = crate::test_store::reader(&database).await?;
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables
         WHERE table_schema = 'inventory' AND table_name = $1 AND table_type = 'BASE TABLE'",
    )
    .bind(schema.table().as_str())
    .fetch_one(&pool)
    .await?;
    assert_eq!(count, 1);
    pool.close().await;
    store.close().await;
    Ok(database.finish().await?)
}

fn compile_pair(child: &str, operations: &[&str]) -> TestResult<fixture::Compiled> {
    fixture::compile_many_with(
        &[("accessanalyzer", "2019-11-01", operations)],
        |service, policy| {
            let entries = policy
                .operations()
                .iter()
                .map(|(name, plan)| {
                    let mut plan_copy = plan.clone();
                    if name.as_str() == "ListAnalyzers" {
                        let resolved_child = OperationName::new(child)?;
                        plan_copy.skip.push(resolved_child.clone());
                        plan_copy.skip_evidence.insert(
                            resolved_child.clone(),
                            SkipEvidence::new(
                                service,
                                "ListAnalyzers",
                                resolved_child.as_str(),
                                &"a".repeat(64),
                                "seeded comparison",
                                1,
                                "2026-11-24",
                            )?,
                        );
                    }
                    Ok((name.as_str(), plan_copy))
                })
                .collect::<TestResult<Vec<_>>>()?;
            Ok(ServiceOverlay::new(service, entries)?)
        },
    )
}

#[test]
fn given_different_child_kind_when_skip_compiles_then_missing_parent_emission_is_refused()
-> TestResult {
    let error = compile_pair("ListArchiveRules", &["ListAnalyzers", "ListArchiveRules"])
        .err()
        .ok_or("different child kind silently skipped")?;
    assert!(
        error
            .to_string()
            .contains("skip parent does not emit child kind"),
        "{error}"
    );
    Ok(())
}

#[test]
fn given_parent_child_dependent_chain_when_child_is_skipped_then_consumer_is_refused() -> TestResult
{
    let error = compile_pair(
        "ListArchiveRules",
        &["ListAnalyzers", "ListArchiveRules", "GetArchiveRule"],
    )
    .err()
    .ok_or("skipped child's dependent silently dropped")?;
    assert!(
        error.to_string().contains("skip child has consumers"),
        "{error}"
    );
    Ok(())
}
