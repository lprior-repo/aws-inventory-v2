#![allow(
    clippy::panic_in_result_fn,
    reason = "test assertions in fallible tests, as in the other command tests"
)]

use super::*;
use inventory_assessment::query::library::{InventoryLibrary, inventory_snapshot_schema};
use proptest::prelude::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn with_directory(check: impl FnOnce(&Directory<'_>) -> TestResult) -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let bundled = local.query_catalog();
    let directory = Directory::new(
        bundled
            .definitions()
            .iter()
            .chain(library.packs().iter().flat_map(|pack| pack.definitions())),
    );
    check(&directory)
}

fn id(value: u32) -> Result<q07::QueryId, q07::QueryIdError> {
    q07::QueryId::new(value)
}

#[test]
fn every_one_of_the_102_ids_and_names_resolves_to_exactly_itself() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    with_directory(|directory| {
        assert_eq!(directory.len(), 102);
        for definition in local.query_catalog().definitions() {
            let bundled = Target::Bundled(definition.id());
            for surface in [Surface::Cli, Surface::Mcp] {
                assert_eq!(
                    resolve(surface, &definition.id().to_string(), directory),
                    Ok(bundled)
                );
            }
            assert_eq!(
                resolve(Surface::Cli, definition.name(), directory),
                Ok(bundled)
            );
            assert_eq!(
                resolve(Surface::Mcp, definition.name(), directory),
                Err(Reason::InvalidId)
            );
        }
        for pack in library.packs() {
            for (definition, question) in pack.definitions().iter().zip(Question::ALL) {
                let expected = Target::Library(pack.subject(), question);
                assert_eq!(definition.id().get(), question.id_value(pack.subject()));
                for surface in [Surface::Cli, Surface::Mcp] {
                    assert_eq!(
                        resolve(surface, &definition.id().to_string(), directory),
                        Ok(expected)
                    );
                }
                assert_eq!(
                    resolve(Surface::Cli, definition.name(), directory),
                    Ok(expected)
                );
                assert_eq!(
                    resolve(Surface::Mcp, definition.name(), directory),
                    Err(Reason::InvalidId)
                );
            }
        }
        Ok(())
    })
}

#[test]
fn unknown_non_canonical_and_unnamed_selectors_refuse_without_fallback() -> TestResult {
    with_directory(|directory| {
        for surface in [Surface::Cli, Surface::Mcp] {
            for unknown in ["Q3", "Q9", "Q10", "Q16", "Q206", "Q215", "Q4294967295"] {
                assert_eq!(resolve(surface, unknown, directory), Err(Reason::UnknownId));
            }
            for invalid in ["Q0", "Q011", "Q01", "Q", "Q-1", "Q1 ", "Q99999999999"] {
                assert_eq!(resolve(surface, invalid, directory), Err(Reason::InvalidId));
            }
        }
        for name in ["not-a-query", "ailib01.identifier", "sample", ""] {
            assert_eq!(
                resolve(Surface::Cli, name, directory),
                Err(Reason::UnknownName)
            );
            assert_eq!(
                resolve(Surface::Mcp, name, directory),
                Err(Reason::InvalidId)
            );
        }
        Ok(())
    })
}

#[test]
fn selection_messages_keep_the_bundled_catalog_wording() {
    assert_eq!(
        selection_message(Reason::UnknownId, "Q9"),
        "query refused: unknown_id: unknown local query Q9"
    );
    assert!(selection_message(Reason::UnknownName, "x").contains("unknown local query name"));
    assert!(selection_message(Reason::InvalidId, "Q01").contains("invalid syntax"));
    assert!(selection_message(Reason::InvalidId, "Q1").contains("invalid syntax"));
    assert_eq!(
        selection_message(Reason::NotSwept, "Q11"),
        "query refused: not_swept: not_swept"
    );
}

#[test]
fn library_targets_are_exactly_the_hundred_pack_questions() -> TestResult {
    let mut found: usize = 0;
    for value in 0..=300 {
        match library_target(value) {
            Some((subject, question)) => {
                assert_eq!(question.id_value(subject), value);
                found = found.saturating_add(1);
            }
            None => assert!(Subject::ALL.into_iter().all(|subject| {
                Question::ALL
                    .into_iter()
                    .all(|question| question.id_value(subject) != value)
            })),
        }
    }
    assert_eq!(found, 100);
    assert_eq!(target(id(1)?), Target::Bundled(id(1)?));
    assert_eq!(
        target(id(205)?),
        Target::Library(Subject::Stacks, Question::MissingDetails)
    );
    Ok(())
}

#[test]
fn request_checks_come_in_model_order_before_any_database_access() -> TestResult {
    let check = |database, account, region| {
        check_request(
            Subject::Instances,
            Question::Identifiers,
            database,
            account,
            region,
        )
    };
    assert_eq!(
        check(false, Some("bad"), None),
        Err(Reason::DatabaseRequired)
    );
    for (account, region) in [
        (Some(""), None),
        (None, Some("")),
        (Some("12345"), None),
        (Some("1234567890123"), None),
        (None, Some("Not A Region")),
        (Some("111111111111"), Some("")),
    ] {
        assert_eq!(check(true, account, region), Err(Reason::InvalidFilter));
    }
    let request = check(true, None, None)?;
    assert_eq!((request.account, request.region), (None, None));
    let resolved_request = check(true, Some("111111111111"), Some("global"))?;
    assert_eq!(
        resolved_request.account,
        Some(AccountId::parse("111111111111")?)
    );
    assert_eq!(resolved_request.region, Some(Region::Global));
    assert_eq!(resolved_request.subject, Subject::Instances);
    assert_eq!(resolved_request.question, Question::Identifiers);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn any_selector_resolves_to_itself_or_refuses(selector in "(Q[0-9]{0,4}|ailib[0-9]{2}\\.[a-z_]{0,16}|sample_[a-z_]{0,20}|.{0,8})") {
        let local = q08::LocalQueryCatalog::bundled().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let schema = inventory_snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let library = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let bundled = local.query_catalog();
        let definitions = bundled
            .definitions()
            .iter()
            .chain(library.packs().iter().flat_map(|pack| pack.definitions()))
            .collect::<Vec<_>>();
        let directory = Directory::new(definitions.iter().copied());
        for surface in [Surface::Cli, Surface::Mcp] {
            if let Ok(found) = resolve(surface, &selector, &directory) {
                let id = match found {
                    Target::Bundled(id) => id.get(),
                    Target::Library(subject, question) => question.id_value(subject),
                };
                let definition = definitions.iter().find(|definition| definition.id().get() == id);
                let exact = definition.is_some_and(|inner_definition| {
                    inner_definition.id().to_string() == selector
                        || (surface == Surface::Cli && inner_definition.name() == selector)
                });
                prop_assert!(exact);
            }
        }
    }
}
