#![allow(
    clippy::panic_in_result_fn,
    reason = "test assertions in fallible tests, as in the other command tests"
)]

use super::*;
use super::super::capture::build_capture;
use super::super::{InventoryLibrary, Question, Subject};
use inventory_assessment::query::{
    library::subject_fields::subject_registration,
    q03::{QueryReject, Scalar, SnapshotSchema, TruncationReason},
    q07,
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{Kind, ResourceId, ResourceKey},
    record::{FieldId, KeyRef, Record, RecordBuilder, ValueRef},
};
use inventory_read::native::NativeReadContract;
use proptest::prelude::*;
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const A: &str = "111111111111";
const B: &str = "222222222222";

fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    Ok(RuntimeCatalog::from_bytes(
        include_bytes!("../../../../../../catalog/aws-api.catalog"),
    )?)
}

fn library_query(
    library: &InventoryLibrary<'_>,
    schema: &SnapshotSchema,
    subject: Subject,
    question: Question,
) -> Result<q07::ValidatedNamedQuery<'_>, Box<dyn std::error::Error>> {
    let pack = library
        .pack(subject)
        .ok_or_else(|| -> Box<dyn std::error::Error> { "library pack missing".into() })?;
    let id = super::super::query_id_value(subject, question);
    let definition = pack
        .definitions()
        .iter()
        .find(|definition| definition.id().get() == id)
        .ok_or_else(|| -> Box<dyn std::error::Error> { "library question missing".into() })?;
    Ok(q07::validate_named_query(
        definition,
        &q07::QueryCatalog::new(pack.definitions(), schema),
    )?)
}

fn contract(catalog: &RuntimeCatalog<'_>) -> NativeReadContract {
    NativeReadContract {
        endpoint_host: "fixture".to_owned(),
        endpoint_port: 5432,
        catalog_digest: *catalog.source_digest(),
        database_name: "inventory".to_owned(),
        database_oid: 1,
        collation: "C".to_owned(),
        collation_version: None,
        collation_provider: "libc".to_owned(),
        locale: Some("C".to_owned()),
        actual_collation_version: None,
    }
}

fn provenance() -> QueryProvenance {
    QueryProvenance::new("r", 1, [3; 32])
}

#[test]
fn only_a_complete_outcome_is_an_answer() {
    let complete = QueryOutcome::Complete {
        columns: Vec::new(),
        rows: vec![EvalRow(vec![Scalar::Integer(1)])],
        provenance: provenance(),
    };
    assert!(outcome_disposition(complete).is_ok());
    for (reason, expected) in [
        (TruncationReason::ElapsedTime, Reason::Timeout),
        (TruncationReason::RowLimit, Reason::ResultTooLarge),
        (TruncationReason::ByteLimit, Reason::ResultTooLarge),
        (TruncationReason::CellLimit, Reason::ResultTooLarge),
        (TruncationReason::WorkLimit, Reason::ResultTooLarge),
    ] {
        let truncated = QueryOutcome::Truncated {
            columns: Vec::new(),
            rows: vec![EvalRow(vec![Scalar::Integer(1)])],
            reason,
            provenance: provenance(),
        };
        assert_eq!(outcome_disposition(truncated), Err(expected));
    }
    assert_eq!(
        outcome_disposition(QueryOutcome::Cancelled),
        Err(Reason::Cancelled)
    );
    assert_eq!(
        outcome_disposition(QueryOutcome::Rejected(QueryReject::SqlBytesLimit)),
        Err(Reason::Rejected)
    );
    assert_eq!(
        outcome_disposition(QueryOutcome::Unavailable(
            q03::AsOfError::NoRevisionAtOrBefore
        )),
        Err(Reason::Unavailable)
    );
}

#[test]
fn projection_errors_map_to_refusals() {
    assert_eq!(
        projection_refusal(&ProjectionError::UnsupportedSchema),
        Reason::UnsupportedSchema
    );
    assert_eq!(
        projection_refusal(&ProjectionError::InvalidSubjectField),
        Reason::UnsupportedSchema
    );
    assert_eq!(
        projection_refusal(&ProjectionError::Limit),
        Reason::TooLarge
    );
    assert_eq!(
        projection_refusal(&ProjectionError::Allocation),
        Reason::TooLarge
    );
    assert_eq!(
        projection_refusal(&ProjectionError::MissingScope),
        Reason::CoverageIncomplete
    );
    assert_eq!(
        projection_refusal(&ProjectionError::MalformedRecord),
        Reason::InvalidStoredData
    );
    assert_eq!(
        projection_refusal(&ProjectionError::RecordFieldType),
        Reason::InvalidStoredData
    );
}

#[derive(Clone, Debug)]
struct Stored {
    account: &'static str,
    region: &'static str,
    id: String,
    state: Option<&'static str>,
}

fn instance(state: Option<&str>) -> TestResult<Record> {
    let mut builder = RecordBuilder::new(1024, 16, 4)?;
    builder.begin_map(None)?;
    builder.begin_map(Some(KeyRef::Field(FieldId::new(26_130)?)))?;
    if let Some(present_state) = state {
        builder.scalar(
            Some(KeyRef::Field(FieldId::new(17_136)?)),
            ValueRef::Text(present_state),
        )?;
    }
    builder.end()?;
    builder.end()?;
    Ok(builder.finish()?)
}

fn fixture(swept: &[(&str, &str)], stored: &[Stored]) -> TestResult<CapturedInventory> {
    let catalog = catalog()?;
    let kind = Kind::parse(Subject::Instances.catalog_kind())?;
    let registration =
        subject_registration(&catalog, Subject::Instances).map_err(|error| error.to_string())?;
    let observed =
        swept
            .iter()
            .map(|(account, region)| {
                Ok(inventory_assessment::query::library::projection::CapturedScope::new(
                AccountId::parse(account)?,
                Region::parse(region)?,
                kind.clone(),
                inventory_assessment::query::library::projection::CapturedCoverage::Complete,
            ))
            })
            .collect::<TestResult<Vec<_>>>()?;
    let resources = stored
        .iter()
        .map(|item_stored| {
            Ok((
                ResourceKey {
                    account: AccountId::parse(item_stored.account)?,
                    region: Region::parse(item_stored.region)?,
                    kind: kind.clone(),
                    id: ResourceId::parse(&item_stored.id)?,
                },
                instance(item_stored.state)?,
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    Ok(build_capture(
        contract(&catalog),
        &registration,
        &kind,
        observed,
        resources,
    )
    .map_err(Reason::as_str)?)
}

async fn run(
    capture: &CapturedInventory,
    question: Question,
    account: Option<&str>,
    region: Option<&str>,
    budget: QueryBudget,
) -> TestResult<Result<LibraryAnswer, Reason>> {
    let parsed_account = account.map(AccountId::parse).transpose()?;
    let parsed_region = region.map(Region::parse).transpose()?;
    Ok(run_library(
        capture,
        Subject::Instances,
        question,
        parsed_account.as_ref(),
        parsed_region.as_ref(),
        budget,
        &CancellationToken::new(),
    )
    .await)
}

fn texts(answer: &LibraryAnswer) -> Vec<Vec<String>> {
    answer
        .rows
        .iter()
        .map(|row| {
            row.0
                .iter()
                .map(|value| match value {
                    Scalar::Text(text) => text.to_string(),
                    Scalar::Integer(integer_value) => integer_value.to_string(),
                    Scalar::Null => "NULL".to_owned(),
                    other => format!("{other:?}"),
                })
                .collect()
        })
        .collect()
}

fn stored(
    account: &'static str,
    region: &'static str,
    id: &str,
    state: Option<&'static str>,
) -> Stored {
    Stored {
        account,
        region,
        id: id.to_owned(),
        state,
    }
}

#[tokio::test]
async fn answers_list_the_scopes_they_cover_and_refuse_an_orphan_scope() -> TestResult {
    let swept = [(A, "us-east-1"), (B, "us-west-2")];
    let rows = [
        stored(A, "us-east-1", "i-1", Some("running")),
        stored(A, "us-east-1", "i-2", None),
        stored(B, "us-west-2", "i-3", Some("stopped")),
    ];
    let capture = fixture(&swept, &rows)?;
    let all = run(
        &capture,
        Question::Identifiers,
        None,
        None,
        QueryBudget::default(),
    )
    .await??;
    assert_eq!(texts(&all).len(), 3);
    assert_eq!(
        all.scopes,
        vec![
            (AccountId::parse(A)?, Region::parse("us-east-1")?),
            (AccountId::parse(B)?, Region::parse("us-west-2")?)
        ]
    );
    let b = run(
        &capture,
        Question::CountByRegion,
        Some(B),
        None,
        QueryBudget::default(),
    )
    .await??;
    assert_eq!(texts(&b), [["us-west-2", "1"]]);
    assert_eq!(
        b.scopes,
        vec![(AccountId::parse(B)?, Region::parse("us-west-2")?)]
    );
    let states = run(
        &capture,
        Question::ByState,
        None,
        None,
        QueryBudget::default(),
    )
    .await??;
    assert_eq!(
        texts(&states),
        [
            [A, "us-east-1", "running", "1"],
            [B, "us-west-2", "stopped", "1"]
        ]
    );
    let missing = run(
        &capture,
        Question::MissingDetails,
        None,
        None,
        QueryBudget::default(),
    )
    .await??;
    assert_eq!(texts(&missing).len(), 3);
    assert!(
        texts(&missing)
            .iter()
            .all(|row| row.last().map(String::as_str) == Some("not_captured"))
    );

    let orphaned = fixture(
        &swept,
        &[rows.to_vec(), vec![stored(A, "eu-west-1", "i-9", None)]].concat(),
    )?;
    for (account, region) in [(None, None), (Some(A), None), (Some(A), Some("eu-west-1"))] {
        assert_eq!(
            run(
                &orphaned,
                Question::Identifiers,
                account,
                region,
                QueryBudget::default()
            )
            .await?,
            Err(Reason::CoverageIncomplete)
        );
    }
    assert!(
        run(
            &orphaned,
            Question::Identifiers,
            Some(B),
            None,
            QueryBudget::default()
        )
        .await?
        .is_ok()
    );
    Ok(())
}

#[tokio::test]
async fn a_result_over_the_budget_is_refused_never_a_prefix() -> TestResult {
    let rows = (0..5)
        .map(|index| stored(A, "us-east-1", &format!("i-{index}"), None))
        .collect::<Vec<_>>();
    let capture = fixture(&[(A, "us-east-1")], &rows)?;
    let budget = |max_rows| QueryBudget {
        max_rows,
        ..QueryBudget::default()
    };
    assert_eq!(
        run(&capture, Question::Identifiers, None, None, budget(4)).await?,
        Err(Reason::ResultTooLarge)
    );
    assert_eq!(
        run(&capture, Question::Identifiers, None, None, budget(5))
            .await??
            .rows
            .len(),
        5
    );
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert_eq!(
        run_library(
            &capture,
            Subject::Instances,
            Question::Identifiers,
            None,
            None,
            QueryBudget::default(),
            &cancelled
        )
        .await,
        Err(Reason::Cancelled)
    );
    Ok(())
}

#[tokio::test]
async fn answer_json_is_deterministic_and_names_filters_scopes_and_evidence() -> TestResult {
    let capture = fixture(
        &[(A, "us-east-1")],
        &[stored(A, "us-east-1", "i-1", Some("running"))],
    )?;
    let answer = run(
        &capture,
        Question::Identifiers,
        Some(A),
        None,
        QueryBudget::default(),
    )
    .await??;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let query = library_query(
        &library,
        &schema,
        Subject::Instances,
        Question::Identifiers,
    )?;
    let account = AccountId::parse(A)?;
    let value = answer_json(&query, &answer, Some(&account), None);
    assert_eq!(value, answer_json(&query, &answer, Some(&account), None));
    assert_eq!(value.pointer("/status"), Some(&json!("complete")));
    assert_eq!(value.pointer("/query/id"), Some(&json!("Q11")));
    assert_eq!(
        value.pointer("/query/name"),
        Some(&json!("ailib01.identifiers"))
    );
    assert_eq!(
        value.pointer("/filters"),
        Some(&json!({"account_id": A, "region": null}))
    );
    assert_eq!(
        value.pointer("/scopes"),
        Some(&json!([{"account_id": A, "region": "us-east-1"}]))
    );
    assert_eq!(
        value.pointer("/rows"),
        Some(&json!([[A, "us-east-1", "i-1"]]))
    );
    assert_eq!(value.pointer("/evidence_ids"), Some(&json!(["i-1"])));
    assert_eq!(
        value.pointer("/columns"),
        Some(&json!(["account_id", "region", "resource_id"]))
    );
    assert!(
        value
            .pointer("/provenance/catalog_digest")
            .and_then(Value::as_str)
            .is_some_and(|hex| hex.len() == 64)
    );
    let counts = run(
        &capture,
        Question::CountByAccount,
        None,
        None,
        QueryBudget::default(),
    )
    .await??;
    let counted = answer_json(&query, &counts, None, None);
    assert_eq!(counted.pointer("/evidence_ids"), Some(&json!([])));
    Ok(())
}

#[test]
fn show_notes_say_detail_is_not_stored() {
    for question in Question::ALL {
        let notes = library_notes(question);
        let note = notes.get("note").and_then(Value::as_str);
        match question {
            Question::MissingDetails => {
                assert!(note.is_some_and(|item_note| item_note.contains("not_captured")))
            }
            Question::ByState => {
                assert!(note.is_some_and(|matched_note| matched_note.contains("not observed")))
            }
            Question::Identifiers | Question::CountByAccount | Question::CountByRegion => {
                assert!(note.is_none())
            }
        }
        assert!(notes.get("inputs").is_some());
    }
}

#[test]
fn hex_is_lower_case() {
    assert_eq!(hex(&[0, 0xab, 0xff]), "00abff");
    assert_eq!(scalar_json(&Scalar::Null), Value::Null);
    assert_eq!(scalar_json(&Scalar::Boolean(true)), json!(true));
    assert_eq!(scalar_json(&Scalar::TimestampMillis(5)), json!(5));
}

fn arbitrary_inventory() -> impl Strategy<Value = Vec<Stored>> {
    let accounts = [A, B];
    let regions = ["us-east-1", "eu-west-1", "global"];
    let states = [None, Some("running"), Some("stopped"), Some("pending")];
    proptest::collection::vec((0_usize..2, 0_usize..3, 0_usize..4), 0..24).prop_map(move |rows| {
        rows.into_iter()
            .enumerate()
            .map(|(index, (account, region, state))| Stored {
                account: accounts.get(account).copied().unwrap_or(A),
                region: regions.get(region).copied().unwrap_or("global"),
                id: format!("i-{index:03}"),
                state: states.get(state).copied().flatten(),
            })
            .collect()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn every_question_equals_a_direct_evaluation(stored in arbitrary_inventory(), account in proptest::option::of(0_usize..2), region in proptest::option::of(0_usize..3)) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().map_err(|e| TestCaseError::fail(e.to_string()))?;
        let swept = [(A, "us-east-1"), (A, "eu-west-1"), (A, "global"), (B, "us-east-1"), (B, "eu-west-1"), (B, "global")];
        let capture = fixture(&swept, &stored).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let inner_account = account.and_then(|index| [A, B].get(index).copied());
        let inner_region = region.and_then(|index| ["us-east-1", "eu-west-1", "global"].get(index).copied());
        let selected = stored.iter().filter(|row| inner_account.is_none_or(|a| a == row.account) && inner_region.is_none_or(|r| r == row.region)).collect::<Vec<_>>();
        let mut identifiers = selected.iter().map(|row| vec![row.account.to_owned(), row.region.to_owned(), row.id.clone()]).collect::<Vec<_>>();
        identifiers.sort();
        let mut by_account = BTreeMap::<String, usize>::new();
        let mut by_region = BTreeMap::<String, usize>::new();
        let mut by_state = BTreeMap::<(String, String, String), usize>::new();
        for row in &selected {
            by_account.entry(row.account.to_owned()).and_modify(|n| *n = n.saturating_add(1)).or_insert(1);
            by_region.entry(row.region.to_owned()).and_modify(|n| *n = n.saturating_add(1)).or_insert(1);
            if let Some(state) = row.state {
                by_state.entry((row.account.to_owned(), row.region.to_owned(), state.to_owned())).and_modify(|n| *n = n.saturating_add(1)).or_insert(1);
            }
        }
        let expect = [
            (Question::Identifiers, identifiers.clone()),
            (Question::CountByAccount, by_account.into_iter().map(|(a, n)| vec![a, n.to_string()]).collect()),
            (Question::CountByRegion, by_region.into_iter().map(|(r, n)| vec![r, n.to_string()]).collect()),
            (Question::ByState, by_state.into_iter().map(|((a, r, s), n)| vec![a, r, s, n.to_string()]).collect()),
            (Question::MissingDetails, identifiers.into_iter().map(|mut row| { row.push("not_captured".to_owned()); row }).collect()),
        ];
        let scopes = swept.iter()
            .filter(|(a, r)| inner_account.is_none_or(|x| x == *a) && inner_region.is_none_or(|x| x == *r))
            .map(|(a, r)| Ok((AccountId::parse(a)?, Region::parse(r)?)))
            .collect::<TestResult<BTreeSet<_>>>().map_err(|e| TestCaseError::fail(e.to_string()))?
            .into_iter().collect::<Vec<_>>();
        for (question, rows) in expect {
            let answer = runtime.block_on(run(&capture, question, inner_account, inner_region, QueryBudget::default()))
                .map_err(|e| TestCaseError::fail(e.to_string()))?
                .map_err(|reason| TestCaseError::fail(reason.as_str()))?;
            prop_assert_eq!(texts(&answer), rows, "{:?}", question);
            prop_assert_eq!(&answer.scopes, &scopes);
        }
    }
}
