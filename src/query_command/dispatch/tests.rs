use super::*;
use inventory_assessment::query::library::inventory_snapshot_schema;
use inventory_core::inventory::{AccountId, Region};
use serde_json::Value;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn check(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn check_eq<T: PartialEq + std::fmt::Debug>(actual: T, expected: T) -> TestResult {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {actual:?}").into())
    }
}

#[test]
fn build_directory_combines_bundled_and_library_definitions() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let bundled = local.query_catalog();
    let directory = build_directory(&bundled, &library);
    check_eq(directory.len(), 102)?;
    let first_bundled = bundled
        .definitions()
        .first()
        .ok_or("missing bundled query")?;
    check_eq(
        resolve_cli_selector(&first_bundled.id().to_string(), &directory)?,
        Target::Bundled(first_bundled.id()),
    )?;
    check_eq(
        resolve_cli_selector(first_bundled.name(), &directory)?,
        Target::Bundled(first_bundled.id()),
    )?;
    check_eq(
        resolve_cli_selector("Q11", &directory)?,
        Target::Library(Subject::Instances, Question::Identifiers),
    )?;
    check_eq(
        resolve_cli_selector("ailib01.identifiers", &directory)?,
        Target::Library(Subject::Instances, Question::Identifiers),
    )?;
    check_eq(
        resolve_cli_selector("Q205", &directory)?,
        Target::Library(Subject::Stacks, Question::MissingDetails),
    )?;
    let unknown_id = resolve_cli_selector("Q999", &directory)
        .err()
        .ok_or("expected unknown_id error")?;
    check(
        unknown_id.to_string().contains("unknown_id"),
        "expected unknown_id in error",
    )?;
    let unknown_name = resolve_cli_selector("no-such-query", &directory)
        .err()
        .ok_or("expected unknown_name error")?;
    check(
        unknown_name.to_string().contains("unknown_name"),
        "expected unknown_name in error",
    )?;
    let invalid_id = resolve_cli_selector("Q01", &directory)
        .err()
        .ok_or("expected invalid_id error")?;
    check(
        invalid_id.to_string().contains("invalid_id"),
        "expected invalid_id in error",
    )?;
    Ok(())
}

#[test]
fn library_query_validates_every_subject_and_question() -> TestResult {
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    for subject in Subject::ALL {
        for question in Question::ALL {
            let query = library_query(&library, &schema, subject, question)?;
            check_eq(query.id().get(), query_id_value(subject, question))?;
        }
    }
    Ok(())
}

#[test]
fn render_show_handles_bundled_library_and_unknown_selectors() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let bundled = local.query_catalog();
    let directory = build_directory(&bundled, &library);

    let (bundled_out, bundled_code) = render_show("Q1", &local, &library, &schema, &directory)?;
    check_eq(bundled_code, ExitCode::SUCCESS)?;
    let bundled_json: Value = serde_json::from_str(&bundled_out)?;
    check_eq(bundled_json.get("id").and_then(Value::as_str), Some("Q1"))?;
    check(
        bundled_json.get("library").is_none(),
        "bundled show must omit library metadata",
    )?;

    let (lib_out, lib_code) = render_show(
        "ailib01.missing_details",
        &local,
        &library,
        &schema,
        &directory,
    )?;
    check_eq(lib_code, ExitCode::SUCCESS)?;
    let lib_json: Value = serde_json::from_str(&lib_out)?;
    check_eq(lib_json.get("id").and_then(Value::as_str), Some("Q15"))?;
    check(
        lib_json
            .pointer("/library/note")
            .and_then(Value::as_str)
            .is_some_and(|note| note.contains("not_captured")),
        "missing_details show must include not_captured note",
    )?;

    let missing = render_show("Q999", &local, &library, &schema, &directory)
        .err()
        .ok_or("expected unknown selector error")?;
    check(
        missing.to_string().contains("unknown_id"),
        "unknown selector error must contain unknown_id",
    )?;
    Ok(())
}

#[test]
fn prepare_library_cli_request_enforces_url_and_filter_rules() -> TestResult {
    check_eq(
        prepare_library_cli_request(Subject::Instances, Question::Identifiers, None, None, None),
        Err(Reason::DatabaseRequired),
    )?;
    check_eq(
        prepare_library_cli_request(
            Subject::Instances,
            Question::Identifiers,
            Some(String::new()),
            Some("bad"),
            None,
        ),
        Err(Reason::DatabaseRequired),
    )?;
    let url = "postgres://localhost/inventory".to_owned();
    check_eq(
        prepare_library_cli_request(
            Subject::Instances,
            Question::Identifiers,
            Some(url.clone()),
            Some("bad"),
            None,
        ),
        Err(Reason::InvalidFilter),
    )?;
    check_eq(
        prepare_library_cli_request(
            Subject::Instances,
            Question::Identifiers,
            Some(url.clone()),
            None,
            Some(""),
        ),
        Err(Reason::InvalidFilter),
    )?;
    let (plain_request, plain_url) = prepare_library_cli_request(
        Subject::Instances,
        Question::Identifiers,
        Some(url.clone()),
        None,
        None,
    )?;
    check_eq(plain_url, url.clone())?;
    check_eq(plain_request.account, None)?;
    check_eq(plain_request.region, None)?;

    let (filtered_request, filtered_url) = prepare_library_cli_request(
        Subject::Buckets,
        Question::ByState,
        Some(url.clone()),
        Some("111111111111"),
        Some("global"),
    )?;
    check_eq(filtered_url, url)?;
    check_eq(filtered_request.subject, Subject::Buckets)?;
    check_eq(filtered_request.question, Question::ByState)?;
    check_eq(
        filtered_request.account,
        Some(AccountId::parse("111111111111")?),
    )?;
    check_eq(filtered_request.region, Some(Region::Global))?;
    Ok(())
}

#[test]
fn prepare_library_execution_plans_every_subject_against_embedded_catalog() -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
    for subject in Subject::ALL {
        let plan = match prepare_library_execution(&catalog, subject)? {
            Ok(plan) => plan,
            Err(reason) => {
                return Err(format!("unexpected refusal {reason} for {subject:?}").into());
            }
        };
        check_eq(plan.kind.as_str(), subject.catalog_kind())?;
        check_eq(plan.operations.is_none(), plan.planned.is_empty())?;
    }
    let instances = match prepare_library_execution(&catalog, Subject::Instances)? {
        Ok(plan) => plan,
        Err(reason) => return Err(format!("unexpected refusal {reason}").into()),
    };
    check(
        !instances.planned.is_empty(),
        "instances must have planned roots",
    )?;
    check(
        instances.operations.is_some(),
        "instances must have root operations",
    )?;
    let certificates = match prepare_library_execution(&catalog, Subject::Certificates)? {
        Ok(plan) => plan,
        Err(reason) => return Err(format!("unexpected refusal {reason}").into()),
    };
    check(
        certificates.planned.is_empty(),
        "certificates should have no planned roots",
    )?;
    check(
        certificates.operations.is_none(),
        "certificates should have no root operations",
    )?;
    Ok(())
}

#[test]
fn offline_budget_sets_row_limit() {
    let budget = offline_budget();
    assert_eq!(budget.max_rows, OFFLINE_ROW_LIMIT);
    assert_eq!(OFFLINE_ROW_LIMIT, 1_000);
}

#[test]
fn classify_read_error_separates_refusals_from_fatal_errors() -> TestResult {
    check_eq(
        classify_read_error::<()>(NativeReadError::SnapshotExpired)?,
        Err(Reason::SnapshotExpired),
    )?;
    check_eq(
        classify_read_error::<()>(NativeReadError::ResourceBudget)?,
        Err(Reason::TooLarge),
    )?;
    check(
        classify_read_error::<()>(NativeReadError::Contract).is_err(),
        "contract error must propagate as Err",
    )?;
    check(
        classify_read_error::<()>(NativeReadError::PageBudget).is_err(),
        "page budget error must propagate as Err",
    )?;
    Ok(())
}
