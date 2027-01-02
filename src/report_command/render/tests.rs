#![allow(
    clippy::panic_in_result_fn,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test assertions and fixture arithmetic in fallible tests, as in the other command tests"
)]

use super::*;
use inventory_assessment::query::library::run::LibraryAnswer;
use crate::report_command::{
    args::QueryTarget,
    decision::{Disposition, Withheld},
};
use aws_inventory::cost_command::fold::{CandidateCounts, Sum};
use inventory_assessment::{
    evidence::estate::EstateReason,
    query::{
        library::{Question, Subject},
        q03::{ColumnSchema, EvalRow, QueryProvenance, Scalar, ScalarType},
    },
    report::json::decode,
};
use inventory_core::inventory::{
    Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Boxed<T> = Result<T, Box<dyn std::error::Error>>;

const A: &str = "111111111111";
const SNAPSHOT: Identity = Identity::Snapshot {
    sha256: [7; 32],
    finished_at_ms: 1_735_689_600_000,
};
const DIGEST: [u8; 32] = [9; 32];
static EMPTY_WASTE: crate::report_command::waste::Waste<'static> =
    crate::report_command::waste::Waste::EMPTY;

fn keys(count: usize) -> Boxed<Vec<ResourceKey>> {
    (0..count)
        .map(|index| {
            Ok(ResourceKey {
                account: AccountId::parse(A)?,
                region: Region::parse("us-east-1")?,
                kind: Kind::parse("AWS::EC2::Instance")?,
                id: ResourceId::parse(&format!("i-{index:05}"))?,
            })
        })
        .collect()
}

fn scopes(outcomes: &[ScopeOutcome]) -> Boxed<Vec<SectionScope>> {
    outcomes
        .iter()
        .enumerate()
        .map(|(index, outcome)| {
            Ok(SectionScope {
                key: ScopeKey::new(
                    AccountId::parse(A)?,
                    Region::parse("us-east-1")?,
                    ServiceId::parse("ec2")?,
                    OperationId::parse(&format!("Describe{index}"))?,
                    None,
                )?,
                outcome: *outcome,
            })
        })
        .collect()
}

fn selected<'a>(keys: &'a [ResourceKey], dispositions: &[Disposition]) -> Vec<Selected<'a>> {
    keys.iter()
        .zip(dispositions.iter().cycle())
        .map(|(key, disposition)| Selected {
            key,
            disposition: *disposition,
            reason: EstateReason::NoDeploymentRule,
            exclusion: None,
        })
        .collect()
}

fn report<'a>(
    selected: &'a [Selected<'a>],
    scopes: &'a [SectionScope],
    cost: Option<&'a cost::Report>,
    queries: Option<&'a [QueryEntry]>,
) -> Boxed<Report<'a>> {
    Ok(Report {
        identity: &SNAPSHOT,
        catalog_digest: &DIGEST,
        account: None,
        selected,
        counts: decision::count(selected.iter().map(|item| item.disposition)).ok_or("overflow")?,
        scopes,
        waste: &EMPTY_WASTE,
        cost,
        queries,
    })
}

fn cost_report() -> cost::Report {
    let sum = |units, lines| Sum { units, lines };
    let totals = cost::CurrencyReport {
        total: sum(35_000_000_000, 2),
        rounded_lines: 1,
        accounts: BTreeMap::from([(A.to_owned(), sum(35_000_000_000, 2))]),
        regions: BTreeMap::from([("us-east-1".to_owned(), sum(35_000_000_000, 2))]),
        categories: BTreeMap::from([("usage", sum(35_000_000_000, 2))]),
    };
    cost::Report {
        period: "2026-11".to_owned(),
        parts: 1,
        lines: 2,
        currencies: BTreeMap::from([("USD".to_owned(), totals)]),
        candidate: Some(CandidateCounts {
            matched: 1,
            unmatched: 1,
        }),
    }
}

fn answer(rows: Vec<Vec<Scalar>>) -> Boxed<LibraryAnswer> {
    Ok(LibraryAnswer {
        columns: vec![
            ColumnSchema::new("account_id", ScalarType::Text, false),
            ColumnSchema::new("resource_count", ScalarType::Integer, false),
        ],
        rows: rows.into_iter().map(EvalRow).collect(),
        provenance: QueryProvenance {
            revision_id: "r".to_owned(),
            revision_time_ms: 1,
            catalog_digest: DIGEST,
        },
        scopes: vec![(AccountId::parse(A)?, Region::parse("us-east-1")?)],
        truncated: false,
    })
}

fn entries() -> Boxed<Vec<QueryEntry>> {
    Ok(vec![
        QueryEntry {
            target: QueryTarget {
                id: 12,
                subject: Subject::Instances,
                question: Question::CountByAccount,
            },
            name: "ailib01.count_by_account".to_owned(),
            outcome: Outcome::Answered(answer(vec![vec![
                Scalar::Text(Arc::from(A)),
                Scalar::Integer(3),
            ]])?),
        },
        QueryEntry {
            target: QueryTarget {
                id: 21,
                subject: Subject::Volumes,
                question: Question::Identifiers,
            },
            name: "ailib02.identifiers".to_owned(),
            outcome: Outcome::Withheld(Withheld::NotSwept),
        },
    ])
}

fn refused_reason<T>(result: Rendered<T>) -> Option<Reason> {
    match result {
        Ok(Err(refusal)) => Some(refusal.reason),
        _ => None,
    }
}

#[test]
fn source_links_are_one_byte_per_kind_of_source() {
    assert_eq!(source_link(&SNAPSHOT), b"s");
    let database = Identity::Database {
        name: "n".repeat(128),
        oid: u32::MAX,
        observed_at_ms: 0,
    };
    assert_eq!(source_link(&database), b"d");
    for field in [
        "json_number_tokens",
        "json_number_bytes",
        "json_number_paths",
    ] {
        assert!(decoder_budget(field));
    }
    assert!(!decoder_budget("json_depth") && !decoder_budget("schema_version"));
}

#[test]
fn json_is_written_only_within_the_decoders_budget() -> TestResult {
    let keys = keys(4_096)?;
    let selected = selected(&keys, &[Disposition::Deployed, Disposition::Unknown]);
    let fits = scopes(&vec![ScopeOutcome::Unobserved; 2_000])?;
    let report_fits = report(&selected, &fits, None, None)?;
    let view = build_view(&report_fits, source_link(report_fits.identity))?;
    let bytes = render_json(&view, &report_fits)?.map_err(|refusal| refusal.to_string())?;
    decode(std::str::from_utf8(&bytes)?)?;
    let full = scopes(&vec![ScopeOutcome::Unobserved; 4_096])?;
    let report_full = report(&selected, &full, None, None)?;
    let resolved_view = build_view(&report_full, source_link(report_full.identity))?;
    assert_eq!(
        refused_reason(render_json(&resolved_view, &report_full)),
        Some(Reason::OutputTooLarge)
    );
    assert!(matches!(
        render_csv(&resolved_view, &report_full),
        Ok(Ok(_))
    ));
    Ok(())
}

#[test]
fn denominators_are_known_only_when_everything_is_classified() {
    let classified = Counts {
        deployed: 2,
        excluded: 1,
        ..Counts::default()
    };
    assert_eq!(
        denominators(classified),
        Some((
            ResourceDenominator::Known {
                eligible: 2,
                observed: 2
            },
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1
            }
        ))
    );
    assert_eq!(
        denominators(Counts {
            unreadable: 1,
            ..classified
        }),
        Some((ResourceDenominator::Unknown, ResourceDenominator::Unknown))
    );
}

fn section_green(sections: &[serde_json::Value], id: &str) -> Option<bool> {
    sections
        .iter()
        .find(|section| section["id"] == id)
        .and_then(|section| section["is_green"].as_bool())
}

#[test]
fn json_carries_the_view_and_one_client_report_extension() -> TestResult {
    let keys = keys(3)?;
    let selected = selected(&keys, &[Disposition::Deployed, Disposition::Excluded]);
    let scopes = scopes(&[ScopeOutcome::Complete])?;
    let cost = cost_report();
    let entries = entries()?;
    let report = report(&selected, &scopes, Some(&cost), Some(&entries))?;
    let link = source_link(report.identity);
    let view = build_view(&report, link)?;
    let bytes = render_json(&view, &report)?.map_err(|refusal| refusal.to_string())?;
    let text = String::from_utf8(bytes)?;
    let decoded = decode(&text)?;
    assert_eq!(section_green(decoded.sections(), "inventory"), Some(true));
    assert_eq!(section_green(decoded.sections(), "waste"), Some(false));
    assert!(!decoded.is_green(), "waste evidence is incomplete");
    let client = decoded
        .extensions()
        .get("client_report")
        .ok_or("no extension")?;
    assert_eq!(client.pointer("/estate/deployed"), Some(&json!(2)));
    assert_eq!(client.pointer("/estate/excluded"), Some(&json!(1)));
    assert_eq!(client.pointer("/estate/resources"), Some(&json!(3)));
    assert_eq!(client.pointer("/cost"), Some(&cost::report_value(&cost)));
    assert_eq!(client.pointer("/cost_scope"), Some(&json!("all accounts")));
    assert_eq!(
        client.pointer("/queries/0/status"),
        Some(&json!("answered"))
    );
    assert_eq!(client.pointer("/queries/0/rows/0/1"), Some(&json!(3)));
    assert_eq!(
        client.pointer("/queries/1/reason"),
        Some(&json!("not_swept"))
    );
    assert_eq!(client.pointer("/source/kind"), Some(&json!("snapshot")));
    assert_eq!(
        client.pointer("/source/sha256"),
        Some(&json!("07".repeat(32)))
    );
    assert_eq!(
        client.pointer("/source/finished_at_ms"),
        Some(&json!(1_735_689_600_000_i64))
    );
    assert_eq!(
        client.pointer("/source/catalog_digest"),
        Some(&json!("09".repeat(32)))
    );
    assert_eq!(
        decoded
            .sections()
            .first()
            .and_then(|section| section.get("observed_at_ms")),
        Some(&json!(1_735_689_600_000_i64))
    );
    let again = render_json(&build_view(&report, link)?, &report)?
        .map_err(|refusal| refusal.to_string())?;
    assert_eq!(again, text.into_bytes());
    Ok(())
}

#[test]
fn csv_bundle_holds_every_file_in_order() -> TestResult {
    let keys = keys(2)?;
    let selected = selected(&keys, &[Disposition::Unknown, Disposition::Deployed]);
    let scopes = scopes(&[ScopeOutcome::Complete, ScopeOutcome::Unobserved])?;
    let cost = cost_report();
    let entries = entries()?;
    let report = report(&selected, &scopes, Some(&cost), Some(&entries))?;
    let link = source_link(report.identity);
    let view = build_view(&report, link)?;
    let files = render_csv(&view, &report)?.map_err(|refusal| refusal.to_string())?;
    let names = files.iter().map(|(name, _)| *name).collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "report.csv",
            "inventory.csv",
            "estate.csv",
            "scopes.csv",
            "cost.csv",
            "queries.csv",
            "waste.csv"
        ]
    );
    let text = |index: usize| -> Boxed<String> {
        Ok(String::from_utf8(
            files.get(index).ok_or("missing")?.1.clone(),
        )?)
    };
    assert!(text(0)?.contains("status,partial\n"));
    assert!(text(1)?.starts_with("account,resource_type,resource_id,region"));
    assert_eq!(
        text(2)?,
        format!(
            "account,region,resource_type,resource_id,disposition,reason,exclusion\n{A},us-east-1,AWS::EC2::Instance,i-00000,unknown,no_deployment_rule,\n{A},us-east-1,AWS::EC2::Instance,i-00001,deployed,no_deployment_rule,\n"
        )
    );
    assert!(text(3)?.contains("Describe1,unobserved,\"no complete stored root outcome"));
    assert_eq!(text(4)?, cost::render_csv(&cost)?);
    assert_eq!(
        text(5)?,
        format!(
            "{QUERIES_HEADER}\nQ12,ailib01.count_by_account,answered,,{A},,,,3,\nQ21,ailib02.identifiers,withheld,not_swept,,,,,,\n"
        )
    );
    let without = report_of_nothing_optional(&selected, &scopes)?;
    let owned_files = render_csv(&view, &without)?.map_err(|refusal| refusal.to_string())?;
    assert_eq!(
        owned_files
            .iter()
            .map(|(name, _)| *name)
            .collect::<Vec<_>>(),
        [
            "report.csv",
            "inventory.csv",
            "estate.csv",
            "scopes.csv",
            "waste.csv"
        ]
    );
    Ok(())
}

fn report_of_nothing_optional<'a>(
    selected: &'a [Selected<'a>],
    scopes: &'a [SectionScope],
) -> Boxed<Report<'a>> {
    report(selected, scopes, None, None)
}

#[test]
fn query_columns_land_in_their_csv_fields() {
    assert_eq!(
        [
            "account_id",
            "region",
            "resource_id",
            "state",
            "resource_count",
            "other"
        ]
        .map(query_column),
        [4, 5, 6, 7, 8, 9]
    );
}

#[test]
fn pdf_has_its_appendix_and_refuses_where_json_still_fits() -> TestResult {
    let keys = keys(4_096)?;
    let few = selected(&keys[..3], &[Disposition::Deployed]);
    let scopes = scopes(&[
        ScopeOutcome::Complete,
        ScopeOutcome::Unobserved,
        ScopeOutcome::Complete,
    ])?;
    let cost = cost_report();
    let entries = entries()?;
    let small = report(&few, &scopes, Some(&cost), Some(&entries))?;
    let link = source_link(small.identity);
    let view = build_view(&small, link)?;
    let bytes = render_pdf(&view, &small)?.map_err(|refusal| refusal.to_string())?;
    assert!(bytes.starts_with(b"%PDF-1.4"));
    let text = String::from_utf8_lossy(&bytes);
    for needle in [
        "Estate",
        "Deployed: 3",
        "Scopes",
        "2 of 3 root scopes complete.",
        r"unobserved \(1\): no complete stored root outcome",
        "Cost",
        "Scope: all accounts. Period 2026-11, 1 parts, 2 lines.",
        r"USD: total 3.5 over 2 lines \(1 rounded\)",
        r"account 111111111111: 3.5 \(2 lines\)",
        r"category usage: 3.5 \(2 lines\)",
        "1 matched, 1 unmatched.",
        "Queries",
        "withheld: not_swept",
    ] {
        assert!(text.contains(needle), "{needle} missing");
    }
    let all = selected(&keys, &[Disposition::Deployed]);
    let large = report(&all, &scopes, None, None)?;
    let resolved_view = build_view(&large, link)?;
    assert_eq!(
        refused_reason(render_pdf(&resolved_view, &large)),
        Some(Reason::OutputTooLarge)
    );
    assert!(matches!(render_json(&resolved_view, &large), Ok(Ok(_))));
    assert!(matches!(render_csv(&resolved_view, &large), Ok(Ok(_))));
    Ok(())
}

#[test]
fn json_over_its_cap_is_refused_not_cut() -> TestResult {
    let keys = keys(1)?;
    let selected = selected(&keys, &[Disposition::Deployed]);
    let scopes = scopes(&[ScopeOutcome::Complete])?;
    let wide: Arc<str> = Arc::from("x".repeat(2_048));
    let rows = (0..9_000)
        .map(|_| vec![Scalar::Text(Arc::clone(&wide)), Scalar::Integer(1)])
        .collect();
    let mut entries = entries()?;
    if let Some(first) = entries.first_mut() {
        first.outcome = Outcome::Answered(answer(rows)?);
    }
    let report = report(&selected, &scopes, None, Some(&entries))?;
    let link = source_link(report.identity);
    let view = build_view(&report, link)?;
    assert_eq!(
        refused_reason(render_json(&view, &report)),
        Some(Reason::OutputTooLarge)
    );
    Ok(())
}

#[test]
fn caps_are_the_documented_sizes() {
    assert_eq!(MAX_CSV_BYTES, 67_108_864);
}

#[test]
fn status_counts_every_complete_scope() -> TestResult {
    let keys = keys(1)?;
    let selected = selected(&keys, &[Disposition::Deployed]);
    let two = scopes(&[ScopeOutcome::Complete, ScopeOutcome::Complete])?;
    let report = report(&selected, &two, None, None)?;
    assert_eq!(complete_scopes(&two), 2);
    assert_eq!(status(report.counts, &two), SectionStatus::Complete);
    let mixed = scopes(&[ScopeOutcome::Complete, ScopeOutcome::Failed])?;
    assert_eq!(complete_scopes(&mixed), 1);
    assert_eq!(status(report.counts, &mixed), SectionStatus::Partial);
    Ok(())
}

#[test]
fn prepare_refuses_any_file_or_bundle_over_its_cap() -> TestResult {
    assert!(
        prepare(&[b"abcde"], 5, "CSV")?.is_ok(),
        "a file exactly at the cap"
    );
    assert!(prepare(&[b"abc", b"de"], 5, "CSV")?.is_ok());
    assert_eq!(
        refused_reason(prepare(&[b"abcdef"], 5, "CSV")),
        Some(Reason::OutputTooLarge)
    );
    assert_eq!(
        refused_reason(prepare(&[b"abc", b"def"], 5, "CSV")),
        Some(Reason::OutputTooLarge)
    );
    Ok(())
}

fn disposition() -> impl Strategy<Value = Disposition> {
    prop_oneof![
        Just(Disposition::Deployed),
        Just(Disposition::Excluded),
        Just(Disposition::Unknown),
        Just(Disposition::Unreadable),
    ]
}

fn outcome() -> impl Strategy<Value = ScopeOutcome> {
    prop_oneof![
        Just(ScopeOutcome::Complete),
        Just(ScopeOutcome::Partial),
        Just(ScopeOutcome::Inaccessible),
        Just(ScopeOutcome::Unsupported),
        Just(ScopeOutcome::Failed),
        Just(ScopeOutcome::Unobserved),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn every_built_section_is_admitted_and_honest(
        dispositions in proptest::collection::vec(disposition(), 0..40),
        outcomes in proptest::collection::vec(outcome(), 0..8),
    ) {
        let fail = |error: Box<dyn std::error::Error>| TestCaseError::fail(error.to_string());
        let keys = keys(dispositions.len()).map_err(fail)?;
        let selected = keys.iter().zip(&dispositions).map(|(key, disposition)| Selected {
            key,
            disposition: *disposition,
            reason: EstateReason::OwnerCreated,
            exclusion: None,
        }).collect::<Vec<_>>();
        let scopes = scopes(&outcomes).map_err(fail)?;
        let report = report(&selected, &scopes, None, None).map_err(fail)?;
        let link = source_link(report.identity);
        let view = build_view(&report, link).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let complete = dispositions.iter().all(|item| matches!(item, Disposition::Deployed | Disposition::Excluded))
            && !outcomes.is_empty()
            && outcomes.iter().all(|outcome| *outcome == ScopeOutcome::Complete);
        prop_assert_eq!(status(report.counts, &scopes) == SectionStatus::Complete, complete);
        let bytes = render_json(&view, &report)
            .map_err(|error| TestCaseError::fail(error.to_string()))?
            .map_err(|refusal| TestCaseError::fail(refusal.to_string()))?;
        let text = String::from_utf8(bytes.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let decoded = decode(&text).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(section_green(decoded.sections(), "inventory"), Some(complete));
        prop_assert_eq!(section_green(decoded.sections(), "waste"), Some(false));
        prop_assert!(!decoded.is_green());
        let estate = decoded.extensions().get("client_report").and_then(|value| value.get("estate")).cloned().unwrap_or_default();
        let sum = ["deployed", "excluded", "unknown", "unreadable"].iter().filter_map(|key| estate.get(*key).and_then(serde_json::Value::as_u64)).sum::<u64>();
        prop_assert_eq!(sum, u64::try_from(dispositions.len()).unwrap_or(u64::MAX));
        let again = render_json(&view, &report)
            .map_err(|error| TestCaseError::fail(error.to_string()))?
            .map_err(|refusal| TestCaseError::fail(refusal.to_string()))?;
        prop_assert_eq!(again, bytes);
    }
}

#[test]
fn an_answered_query_without_rows_still_has_its_csv_row() -> TestResult {
    let mut entries = entries()?;
    if let Some(first) = entries.first_mut() {
        first.outcome = Outcome::Answered(answer(Vec::new())?);
    }
    assert_eq!(
        csv_text(QUERIES_HEADER, query_rows(&entries))?,
        format!(
            "{QUERIES_HEADER}\nQ12,ailib01.count_by_account,answered,,,,,,,no_rows\nQ21,ailib02.identifiers,withheld,not_swept,,,,,,\n"
        )
    );
    Ok(())
}

#[test]
fn no_csv_field_of_the_bundle_is_a_formula() -> TestResult {
    let mut keys = keys(1)?;
    if let Some(key) = keys.first_mut() {
        key.id = ResourceId::parse("=1+2")?;
    }
    let selected = selected(&keys, &[Disposition::Deployed]);
    let scopes = scopes(&[ScopeOutcome::Complete])?;
    let mut entries = entries()?;
    if let Some(first) = entries.first_mut() {
        first.outcome = Outcome::Answered(answer(vec![vec![
            Scalar::Text(Arc::from("@SUM(A1)")),
            Scalar::Integer(1),
        ]])?);
    }
    let report = report(&selected, &scopes, None, Some(&entries))?;
    let view = build_view(&report, source_link(report.identity))?;
    let files = render_csv(&view, &report)?.map_err(|refusal| refusal.to_string())?;
    for (name, bytes) in files {
        let text = String::from_utf8(bytes)?;
        assert!(
            !text.contains(",=1+2") && !text.contains(",@SUM(A1)"),
            "{name} holds a formula:\n{text}"
        );
        if matches!(name, "inventory.csv" | "estate.csv") {
            assert!(text.contains(",'=1+2,"), "{name} lost the id:\n{text}");
        }
    }
    Ok(())
}

#[test]
fn pdf_names_every_incomplete_scope_and_every_resource() -> TestResult {
    let mut keys = keys(2)?;
    if let Some(key) = keys.last_mut() {
        key.region = Region::parse("eu-west-1")?;
        key.id = ResourceId::parse("i-00000")?;
    }
    let selected = selected(&keys, &[Disposition::Deployed, Disposition::Unknown]);
    let mut scopes = scopes(&[ScopeOutcome::Complete])?;
    scopes.push(SectionScope {
        key: ScopeKey::new(
            AccountId::parse(A)?,
            Region::parse("eu-west-1")?,
            ServiceId::parse("ec2")?,
            OperationId::parse("Describe0")?,
            None,
        )?,
        outcome: ScopeOutcome::Failed,
    });
    let report = report(&selected, &scopes, None, None)?;
    let view = build_view(&report, source_link(report.identity))?;
    let bytes = render_pdf(&view, &report)?.map_err(|refusal| refusal.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    for needle in [
        "111111111111 eu-west-1 ec2 Describe0: failed",
        r"111111111111 us-east-1 AWS::EC2::Instance i-00000: deployed \(no_deployment_rule\)",
        r"111111111111 eu-west-1 AWS::EC2::Instance i-00000: unknown \(no_deployment_rule\)",
    ] {
        assert!(text.contains(needle), "{needle} missing");
    }
    Ok(())
}

#[test]
fn pdf_values_mark_every_space_the_wrapping_would_drop() {
    for (value, expected) in [
        ("a b", "a b"),
        ("a  b", r"a \u{0020}b"),
        (" a", r"\u{0020}a"),
        ("a ", r"a\u{0020}"),
        (" ", r"\u{0020}"),
        ("", ""),
    ] {
        assert_eq!(pdf_value(value), expected, "{value:?}");
    }
}

#[test]
fn pdf_state_values_distinguish_literal_space_marker_from_spaces() -> TestResult {
    let states = [" A", r"\u{0020}A", "a  b", r"a \u{0020}b", "a b"];
    let mut answer = answer(
        states
            .into_iter()
            .map(|state| {
                vec![
                    Scalar::Text(Arc::from(A)),
                    Scalar::Text(Arc::from("us-east-1")),
                    Scalar::Text(Arc::from(state)),
                    Scalar::Integer(1),
                ]
            })
            .collect(),
    )?;
    answer.columns = vec![
        ColumnSchema::new("account_id", ScalarType::Text, false),
        ColumnSchema::new("region", ScalarType::Text, false),
        ColumnSchema::new("state", ScalarType::Text, true),
        ColumnSchema::new("resource_count", ScalarType::Integer, false),
    ];
    let entries = [QueryEntry {
        target: QueryTarget {
            id: 13,
            subject: Subject::Instances,
            question: Question::ByState,
        },
        name: "ailib01.by_state".to_owned(),
        outcome: Outcome::Answered(answer),
    }];
    let lines = query_lines(&entries);
    assert_eq!(
        lines.get(1..),
        Some(
            [
                r"  111111111111, us-east-1, \u{0020}A, 1".to_owned(),
                r"  111111111111, us-east-1, \u{005C}u{0020}A, 1".to_owned(),
                r"  111111111111, us-east-1, a \u{0020}b, 1".to_owned(),
                r"  111111111111, us-east-1, a \u{005C}u{0020}b, 1".to_owned(),
                "  111111111111, us-east-1, a b, 1".to_owned(),
            ]
            .as_slice()
        )
    );
    Ok(())
}

#[test]
fn a_csv_field_over_its_bound_refuses_the_bundle() -> TestResult {
    let keys = keys(1)?;
    let selected = selected(&keys, &[Disposition::Deployed]);
    let scopes = scopes(&[ScopeOutcome::Complete])?;
    let mut entries = entries()?;
    for (length, refused) in [(65_536, None), (65_537, Some(Reason::OutputTooLarge))] {
        if let Some(first) = entries.first_mut() {
            first.outcome = Outcome::Answered(answer(vec![vec![
                Scalar::Text(Arc::from("x".repeat(length))),
                Scalar::Integer(1),
            ]])?);
        }
        let report = report(&selected, &scopes, None, Some(&entries))?;
        let view = build_view(&report, source_link(report.identity))?;
        assert_eq!(refused_reason(render_csv(&view, &report)), refused);
    }
    Ok(())
}

#[test]
fn pdf_keeps_repeated_spaces_of_an_id() -> TestResult {
    let mut keys = keys(1)?;
    if let Some(key) = keys.first_mut() {
        key.id = ResourceId::parse("a  b")?;
    }
    let selected = selected(&keys, &[Disposition::Deployed]);
    let scopes = scopes(&[ScopeOutcome::Complete])?;
    let report = report(&selected, &scopes, None, None)?;
    let view = build_view(&report, source_link(report.identity))?;
    let bytes = render_pdf(&view, &report)?.map_err(|refusal| refusal.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains(r"a \\\\u{0020}b"), "the id lost a space");
    assert_ne!(pdf_value("a  b"), pdf_value(r"a \u{0020}b"));
    Ok(())
}
