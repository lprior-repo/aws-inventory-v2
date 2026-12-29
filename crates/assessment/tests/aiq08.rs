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

use inventory_assessment::query::{q03, q07, q08};
use sha2::{Digest, Sha256};
use std::error::Error;
use tokio_util::sync::CancellationToken;

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[test]
fn parsed_local_query_ids_are_canonical_and_bounded() -> TestResult {
    for (text, expected) in [("Q1", 1), ("Q42", 42), ("Q4294967295", u32::MAX)] {
        check_eq!(q08::parse_query_id(text)?.get(), expected);
    }
    for text in [
        "",
        "1",
        "q1",
        "Q0",
        "Q01",
        "Q+1",
        "Q4294967296",
        "Q12345678901",
    ] {
        check!(q08::parse_query_id(text).is_err());
    }
    Ok(())
}
#[test]
fn selector_dispatch_resolves_names_first_then_canonical_ids() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let by_name = local.resolve_selector("sample_resource_locations")?;
    check_eq!(by_name.id(), q07::QueryId::new(2)?);
    let by_id = local.resolve_selector("Q2")?;
    check_eq!(by_id.name(), "sample_resource_locations");

    let unknown_name = local.resolve_selector("no_such_query");
    check!(matches!(
        unknown_name,
        Err(q08::CatalogLookupError::UnknownName)
    ));
    let unknown_id = local.resolve_selector("Q9");
    check!(matches!(
        unknown_id,
        Err(q08::CatalogLookupError::UnknownId(id)) if id.get() == 9
    ));
    let recovered = local.resolve_selector("Q2")?;
    check_eq!(recovered.id(), q07::QueryId::new(2)?);
    check_eq!(recovered.name(), "sample_resource_locations");
    let noncanonical = local.resolve_selector("Q01");
    check!(matches!(
        noncanonical,
        Err(q08::CatalogLookupError::InvalidQueryId(
            q08::QueryIdParseError::NonCanonical
        ))
    ));

    let known_before_unknown = local.resolve(q07::QueryId::new(2)?)?;
    let unknown = local.resolve(q07::QueryId::new(9)?);
    check!(matches!(
        unknown,
        Err(q08::CatalogLookupError::UnknownId(id)) if id.get() == 9
    ));
    let known_after_unknown = local.resolve(q07::QueryId::new(2)?)?;
    check_eq!(known_before_unknown.id(), known_after_unknown.id());
    check_eq!(known_after_unknown.name(), "sample_resource_locations");

    check_eq!(
        q08::classify_selector("sample_resources", true),
        q08::SelectorDisposition::ResolvedByName
    );
    check_eq!(
        q08::classify_selector("Q1", false),
        q08::SelectorDisposition::ResolvedById(q07::QueryId::new(1)?)
    );
    check_eq!(
        q08::classify_selector("other_name", false),
        q08::SelectorDisposition::UnknownName
    );
    check_eq!(
        q08::classify_selector("Q", false),
        q08::SelectorDisposition::InvalidId(q08::QueryIdParseError::Format)
    );
    check_eq!(
        q08::classify_selector("Qx", false),
        q08::SelectorDisposition::InvalidId(q08::QueryIdParseError::Number)
    );
    Ok(())
}

#[test]
fn every_bundled_runtime_id_resolves_its_own_named_query() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    for query in local.list()? {
        let resolved = local.resolve(query.id())?;
        check_eq!(resolved.id(), query.id());
        check_eq!(resolved.name(), query.name());
    }
    Ok(())
}

#[tokio::test]
async fn local_catalog_resolves_and_executes_by_exact_name() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let query = local.resolve_name("sample_resources")?;
    let locations = local.resolve_name("sample_resource_locations")?;
    check_eq!(locations.id(), q07::QueryId::new(2)?);
    check_eq!(locations.name(), "sample_resource_locations");
    check_eq!(query.id(), q07::QueryId::new(1)?);
    check_eq!(query.name(), "sample_resources");

    let unknown = local.resolve_name("missing_sample");
    check!(matches!(unknown, Err(q08::CatalogLookupError::UnknownName)));

    let outcome = local
        .execute_name(
            "sample_resources",
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    let unknown_execution = local
        .execute_name(
            "missing_sample",
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    check!(matches!(
        unknown_execution,
        Err(q08::NamedQueryExecuteError::Lookup(
            q08::CatalogLookupError::UnknownName
        ))
    ));
    match outcome {
        q03::QueryOutcome::Complete {
            rows, provenance, ..
        } => {
            let ids: Vec<Option<&str>> = rows
                .iter()
                .map(|row| match row.0.as_slice() {
                    [q03::Scalar::Text(id)] => Some(id.as_ref()),
                    _ => None,
                })
                .collect();
            check_eq!(ids, [Some("i-1"), Some("i-2")]);
            check_eq!(provenance.revision_id, "sample-revision-1");
        }
        other => return Err(format!("unexpected name-based sample result: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn local_catalog_lists_shows_executes_and_rejects_unknown_after_valid_use() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let listed = local.list()?;
    check_eq!(listed.len(), 2);
    let first = listed.first().ok_or("first local query missing")?;
    let second = listed.get(1).ok_or("second local query missing")?;
    check_eq!(first.id(), q07::QueryId::new(1)?);
    check_eq!(first.name(), "sample_resources");
    check_eq!(second.id(), q07::QueryId::new(2)?);
    check_eq!(second.name(), "sample_resource_locations");
    check_eq!(first.required_relations().len(), 1);
    check_eq!(
        first
            .required_relations()
            .first()
            .ok_or("required relation missing")?
            .as_str(),
        "resources"
    );

    let shown = local.resolve(q07::QueryId::new(1)?)?;
    check!(shown.plan_hash() != [0; 32]);
    let locations = local.resolve(q07::QueryId::new(2)?)?;
    check_eq!(locations.name(), "sample_resource_locations");
    check_eq!(
        locations
            .required_relations()
            .first()
            .ok_or("required relation missing")?
            .as_str(),
        "resources"
    );

    let outcome = local
        .execute(
            q07::QueryId::new(1)?,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match outcome {
        q03::QueryOutcome::Complete {
            rows, provenance, ..
        } => {
            let actual: Vec<Option<&str>> = rows
                .iter()
                .map(|row| match row.0.as_slice() {
                    [q03::Scalar::Text(id)] => Some(id.as_ref()),
                    _ => None,
                })
                .collect();
            check_eq!(actual, [Some("i-1"), Some("i-2")]);
            check_eq!(provenance.revision_id, "sample-revision-1");
            check_eq!(provenance.revision_time_ms, 1);
            check_eq!(
                provenance.catalog_digest,
                <[u8; 32]>::from(Sha256::digest(
                    b"aws-inventory-q08/sample-v1\0i-1\0us-east-1\0i-2\0us-east-1",
                ))
            );
        }
        other => return Err(format!("unexpected local sample result: {other:?}").into()),
    }

    let rejected_execution = local
        .execute(
            q07::QueryId::new(9)?,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    check!(matches!(
        rejected_execution,
        Err(q07::NamedQueryRunError::UnknownId(id)) if id.get() == 9
    ));
    let recovered = local
        .execute(
            q07::QueryId::new(1)?,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match recovered {
        q03::QueryOutcome::Complete {
            rows, provenance, ..
        } => {
            let ids: Vec<Option<&str>> = rows
                .iter()
                .map(|row| match row.0.as_slice() {
                    [q03::Scalar::Text(id)] => Some(id.as_ref()),
                    _ => None,
                })
                .collect();
            check_eq!(ids, [Some("i-1"), Some("i-2")]);
            check_eq!(provenance.revision_id, "sample-revision-1");
            check_eq!(provenance.revision_time_ms, 1);
            check_eq!(
                provenance.catalog_digest,
                <[u8; 32]>::from(Sha256::digest(
                    b"aws-inventory-q08/sample-v1\0i-1\0us-east-1\0i-2\0us-east-1",
                ))
            );
        }
        other => return Err(format!("unexpected recovered local sample result: {other:?}").into()),
    }
    Ok(())
}
