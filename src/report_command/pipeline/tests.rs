use super::*;
use inventory_assessment::query::library::run::LibraryAnswer;
use crate::report_command::{
    decision::Withheld,
    render::{Identity, Outcome},
    scopes::ScopeRow,
};
use aws_inventory::cost_command::{
    Export, Part,
    projection::OwnedRow,
    refusal::{Reason as CostReason, refuse as cost_refuse},
};
use inventory_assessment::{
    query::{
        library::{Question, Subject},
        q03::{ColumnSchema, EvalRow, QueryProvenance, Scalar, ScalarType},
    },
    report::{delivery::bounds::BoundsError, json::decode},
};
use inventory_core::{
    inventory::{Kind, OperationId, Region, ResourceId, ResourceKey, ScopeOutcome, ServiceId},
    record::{Record, RecordBuilder},
};
use serde_json::json;
use std::sync::Arc;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const ACCOUNT_A: &str = "111111111111";
const ACCOUNT_B: &str = "222222222222";
const CATALOG_DIGEST: [u8; 32] = [0x11; 32];
const OBSERVED_AT_MS: i64 = 1_735_689_600_000;

fn check(condition: bool, message: impl Into<String>) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into().into())
    }
}

fn check_eq<T: PartialEq + std::fmt::Debug>(actual: T, expected: T) -> TestResult {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {actual:?}").into())
    }
}

fn empty_record() -> TestResult<Record> {
    let mut builder = RecordBuilder::new(4_096, 16, 4)?;
    builder.begin_map(None)?;
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource_key(account: &str, region: &str, kind: &str, id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn sample_args(format: ReportFormat, output: &str) -> ReportArgs {
    ReportArgs {
        format,
        output: PathBuf::from(output),
        catalog: PathBuf::from("catalog/aws-api.catalog"),
        database_env: Some("REPORT_DB_URL".to_owned()),
        history_dir: None,
        as_of_local_ms: None,
        account: None,
        cur_dir: None,
        period: None,
        queries: Vec::new(),
        partition: "aws".to_owned(),
    }
}

fn sample_source(plans: &Plans, row_accounts: &[&str]) -> TestResult<Source> {
    let instance_kind = Kind::parse("AWS::EC2::Instance")?;
    let root_ops = plans
        .roots
        .get(&instance_kind)
        .ok_or("missing EC2 instance root operations")?;
    let mut rows = Vec::new();
    for account in row_accounts {
        for (service, operation) in root_ops {
            rows.push(ScopeRow {
                account: AccountId::parse(account)?,
                region: Region::parse("us-east-1")?,
                service: service.clone(),
                operation: operation.clone(),
                outcome: ScopeOutcome::Complete,
            });
        }
    }
    Ok(Source {
        identity: Identity::Snapshot {
            sha256: [0x22; 32],
            finished_at_ms: OBSERVED_AT_MS,
        },
        catalog_digest: CATALOG_DIGEST,
        records: vec![
            (
                resource_key(ACCOUNT_A, "us-east-1", "AWS::EC2::Instance", "i-00001")?,
                empty_record()?,
            ),
            (
                resource_key(ACCOUNT_B, "us-east-1", "AWS::EC2::Instance", "i-00002")?,
                empty_record()?,
            ),
        ],
        rows,
        stored: Vec::new(),
        contract: None,
    })
}

fn sample_cost_export() -> Export {
    let make_row = |row_number: usize, account: &str, resource_id: &str, amount: &str| OwnedRow {
        row_number,
        cost_rounded: false,
        line_item_type: Some("Usage".to_owned()),
        reservation_arn: None,
        period_start: Some("2026-01-01T00:00:00Z".to_owned()),
        payer_account: Some(ACCOUNT_A.to_owned()),
        usage_account: Some(account.to_owned()),
        region: Some("us-east-1".to_owned()),
        service: Some("AmazonEC2".to_owned()),
        usage: Some("BoxUsage:m7i.large".to_owned()),
        usage_start: Some("2026-01-05T12:00:00Z".to_owned()),
        usage_end: Some("2026-01-05T13:00:00Z".to_owned()),
        usage_amount: Some("1".to_owned()),
        amount: Some(amount.to_owned()),
        currency: Some("USD".to_owned()),
        resource_id: Some(resource_id.to_owned()),
    };
    Export {
        parts: vec![Part {
            file_id: "data/BILLING_PERIOD=2026-01/part-000.parquet".to_owned(),
            rows: vec![
                make_row(1, ACCOUNT_A, "i-00001", "10.00"),
                make_row(2, ACCOUNT_B, "i-00002", "5.00"),
                make_row(3, ACCOUNT_A, "i-missing", "2.50"),
            ],
        }],
        claimed_rows: 3,
    }
}

fn sample_queries() -> TestResult<Vec<QueryEntry>> {
    Ok(vec![
        QueryEntry {
            target: QueryTarget {
                id: 12,
                subject: Subject::Instances,
                question: Question::CountByAccount,
            },
            name: "ailib01.count_by_account".to_owned(),
            outcome: Outcome::Answered(LibraryAnswer {
                columns: vec![
                    ColumnSchema::new("account_id", ScalarType::Text, false),
                    ColumnSchema::new("resource_count", ScalarType::Integer, false),
                ],
                rows: vec![EvalRow(vec![
                    Scalar::Text(Arc::from(ACCOUNT_A)),
                    Scalar::Integer(1),
                ])],
                provenance: QueryProvenance {
                    revision_id: "rev-1".to_owned(),
                    revision_time_ms: OBSERVED_AT_MS,
                    catalog_digest: CATALOG_DIGEST,
                },
                scopes: vec![(AccountId::parse(ACCOUNT_A)?, Region::parse("us-east-1")?)],
                truncated: false,
            }),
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

#[test]
fn parse_request_validates_sources_formats_and_queries() -> TestResult {
    let mut json_args = sample_args(ReportFormat::Json, "out/report.json");
    json_args.account = Some(ACCOUNT_A.to_owned());
    json_args.queries = vec!["Q12".to_owned(), "Q11".to_owned(), "Q12".to_owned()];
    let parsed =
        parse_request(&json_args)?.map_err(|refusal| format!("unexpected refusal: {refusal}"))?;
    check_eq(parsed.format, Format::Json)?;
    check_eq(parsed.source, SourceArg::Database("REPORT_DB_URL"))?;
    check_eq(parsed.target, PathBuf::from("out/report.json"))?;
    check_eq(
        parsed
            .request
            .account
            .as_ref()
            .map(|account| account.as_str().to_owned()),
        Some(ACCOUNT_A.to_owned()),
    )?;
    let query_ids = parsed
        .request
        .queries
        .iter()
        .map(|target| target.id)
        .collect::<Vec<_>>();
    check_eq(query_ids, vec![12, 11])?;

    let mut csv_args = sample_args(ReportFormat::Csv, "out/bundle");
    csv_args.database_env = None;
    csv_args.history_dir = Some(PathBuf::from("history"));
    csv_args.as_of_local_ms = Some(OBSERVED_AT_MS);
    let parsed_csv =
        parse_request(&csv_args)?.map_err(|refusal| format!("unexpected refusal: {refusal}"))?;
    check_eq(parsed_csv.format, Format::Csv)?;
    check_eq(
        parsed_csv.source,
        SourceArg::History(Path::new("history"), OBSERVED_AT_MS),
    )?;
    check_eq(parsed_csv.target, PathBuf::from("out/bundle"))?;

    let pdf_args = sample_args(ReportFormat::Pdf, "report.pdf");
    let parsed_pdf =
        parse_request(&pdf_args)?.map_err(|refusal| format!("unexpected refusal: {refusal}"))?;
    check_eq(parsed_pdf.format, Format::Pdf)?;
    check_eq(parsed_pdf.target, PathBuf::from("./report.pdf"))?;

    let mut missing_source = sample_args(ReportFormat::Json, "out/report.json");
    missing_source.database_env = None;
    check(
        parse_request(&missing_source).is_err(),
        "missing source must be a usage error",
    )?;

    let mut both_sources = sample_args(ReportFormat::Json, "out/report.json");
    both_sources.history_dir = Some(PathBuf::from("history"));
    both_sources.as_of_local_ms = Some(0);
    check(
        parse_request(&both_sources).is_err(),
        "conflicting sources must be a usage error",
    )?;

    let mut history_with_query = csv_args;
    history_with_query.queries = vec!["Q11".to_owned()];
    let refused = parse_request(&history_with_query)?;
    check_eq(
        refused.err().map(|refusal| refusal.reason),
        Some(Reason::QueryNeedsDatabase),
    )?;

    let mut invalid_query = sample_args(ReportFormat::Json, "out/report.json");
    invalid_query.queries = vec!["Q15".to_owned()];
    let parsed_refused = parse_request(&invalid_query)?;
    check_eq(
        parsed_refused.err().map(|refusal| refusal.reason),
        Some(Reason::InvalidQuery),
    )?;

    let wrong_extension = sample_args(ReportFormat::Json, "out/report.pdf");
    check(
        parse_request(&wrong_extension).is_err(),
        "wrong extension must be a usage error",
    )?;
    Ok(())
}

#[test]
fn prepare_catalog_plans_and_preconditions_validate_inputs() -> TestResult {
    let catalog_bytes = aws_inventory::catalog::embedded();
    let target = args::query_target("Q11")?;
    let runtime = prepare_catalog(catalog_bytes, &[target])?
        .map_err(|refusal| format!("unexpected refusal: {refusal}"))?;
    let plans = prepare_scope_plans(&runtime)?;
    check(!plans.roots.is_empty(), "catalog plans should have roots")?;

    check(
        prepare_catalog(b"not a valid catalog", &[]).is_err(),
        "corrupt catalog bytes must fail",
    )?;

    let exists = check_output_target(Path::new("out/report.json"), true, Path::new("out"), false)?;
    check_eq(
        exists.err().map(|refusal| refusal.reason),
        Some(Reason::OutputExists),
    )?;
    check(
        check_output_target(Path::new("out/report.json"), false, Path::new("out"), false).is_err(),
        "missing parent directory must be an error",
    )?;
    let ok_target =
        check_output_target(Path::new("out/report.json"), false, Path::new("out"), true)?;
    check(ok_target.is_ok(), "absent target in existing dir must pass")?;

    check_eq(
        require_database_url("DB_ENV", None)
            .err()
            .map(|refusal| refusal.reason),
        Some(Reason::DbUnavailable),
    )?;
    check_eq(
        require_database_url("DB_ENV", Some(String::new()))
            .err()
            .map(|refusal| refusal.reason),
        Some(Reason::DbUnavailable),
    )?;
    check_eq(
        require_database_url("DB_ENV", Some("postgres://localhost/inv".to_owned()))?,
        "postgres://localhost/inv".to_owned(),
    )?;
    Ok(())
}

#[test]
fn assemble_report_end_to_end_json_csv_and_pdf_without_io() -> TestResult {
    let catalog_bytes = aws_inventory::catalog::embedded();
    let runtime = prepare_catalog(catalog_bytes, &[])?
        .map_err(|refusal| format!("unexpected refusal: {refusal}"))?;
    let plans = prepare_scope_plans(&runtime)?;
    let source = sample_source(&plans, &[ACCOUNT_A])?;
    let account = AccountId::parse(ACCOUNT_A)?;
    let export = sample_cost_export();
    validate_cost_export(&export)?;
    let queries = sample_queries()?;

    let selection = select_estate(&source, catalog_bytes, &plans, Some(&account))?;
    check_eq(selection.selected.len(), 1)?;
    check_eq(selection.counts.unclassified(), Some(1))?;
    check(!selection.scopes.is_empty(), "selection scopes present")?;

    let json_output = assemble_report(&AssemblyInputs {
        format: Format::Json,
        runtime: &runtime,
        source: &source,
        selection: &selection,
        account: Some(&account),
        export: Some((&export, "2026-01")),
        queries: Some(&queries),
    })?
    .map_err(|refusal| format!("unexpected JSON refusal: {refusal}"))?;
    match json_output {
        RenderedOutput::Json { prepared, limits } => {
            check_eq(prepared.plan().file_count(), 1)?;
            check_eq(limits.max_files(), 1)?;
            let bytes = prepared.file(0).ok_or("missing JSON file bytes")?;
            let decoded = decode(std::str::from_utf8(bytes)?)?;
            let client = decoded
                .extensions()
                .get("client_report")
                .ok_or("missing client_report extension")?;
            check_eq(client.pointer("/estate/resources"), Some(&json!(1)))?;
            check_eq(
                client.pointer("/cost/candidate_match/matched"),
                Some(&json!(2)),
            )?;
            check_eq(
                client.pointer("/cost/candidate_match/unmatched"),
                Some(&json!(1)),
            )?;
            check_eq(
                client.pointer("/queries/0/status"),
                Some(&json!("answered")),
            )?;
            check_eq(
                client.pointer("/queries/1/reason"),
                Some(&json!("not_swept")),
            )?;
        }
        other => return Err(format!("expected Json output, got {other:?}").into()),
    }

    let csv_output = assemble_report(&AssemblyInputs {
        format: Format::Csv,
        runtime: &runtime,
        source: &source,
        selection: &selection,
        account: Some(&account),
        export: Some((&export, "2026-01")),
        queries: Some(&queries),
    })?
    .map_err(|refusal| format!("unexpected CSV refusal: {refusal}"))?;
    match csv_output {
        RenderedOutput::Csv {
            prepared,
            limits,
            names,
        } => {
            check_eq(
                names,
                vec![
                    "report.csv",
                    "inventory.csv",
                    "estate.csv",
                    "scopes.csv",
                    "cost.csv",
                    "queries.csv",
                    "waste.csv",
                ],
            )?;
            check_eq(prepared.plan().file_count(), 7)?;
            check_eq(limits.max_files(), 7)?;
            let estate_csv = std::str::from_utf8(prepared.file(2).ok_or("missing estate.csv")?)?;
            check(
                estate_csv.contains("i-00001"),
                "estate.csv includes ACCOUNT_A",
            )?;
            check(
                !estate_csv.contains("i-00002"),
                "estate.csv excludes ACCOUNT_B",
            )?;
            let cost_csv = std::str::from_utf8(prepared.file(4).ok_or("missing cost.csv")?)?;
            check(cost_csv.contains("2026-01"), "cost.csv includes period")?;
            let queries_csv = std::str::from_utf8(prepared.file(5).ok_or("missing queries.csv")?)?;
            check(
                queries_csv.contains("Q12,ailib01.count_by_account,answered"),
                "queries.csv includes answered query",
            )?;
        }
        other => return Err(format!("expected Csv output, got {other:?}").into()),
    }

    let pdf_output = assemble_report(&AssemblyInputs {
        format: Format::Pdf,
        runtime: &runtime,
        source: &source,
        selection: &selection,
        account: Some(&account),
        export: Some((&export, "2026-01")),
        queries: Some(&queries),
    })?
    .map_err(|refusal| format!("unexpected PDF refusal: {refusal}"))?;
    match pdf_output {
        RenderedOutput::Pdf { bytes } => {
            check(bytes.starts_with(b"%PDF-1.4"), "PDF header present")?;
            let text = String::from_utf8_lossy(&bytes);
            check(text.contains("Estate"), "PDF includes Estate section")?;
            check(text.contains("Cost"), "PDF includes Cost section")?;
            check(text.contains("Queries"), "PDF includes Queries section")?;
            check(
                text.contains("2 matched, 1 unmatched."),
                "PDF cost uses full stored keys",
            )?;
        }
        other => return Err(format!("expected Pdf output, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn select_estate_refuses_empty_selection_and_section_too_large() -> TestResult {
    let catalog_bytes = aws_inventory::catalog::embedded();
    let runtime = prepare_catalog(catalog_bytes, &[])?
        .map_err(|refusal| format!("unexpected refusal: {refusal}"))?;
    let plans = prepare_scope_plans(&runtime)?;

    let empty_source = Source {
        identity: Identity::Snapshot {
            sha256: [0; 32],
            finished_at_ms: OBSERVED_AT_MS,
        },
        catalog_digest: CATALOG_DIGEST,
        records: Vec::new(),
        rows: Vec::new(),
        stored: Vec::new(),
        contract: None,
    };
    check_eq(
        select_estate(&empty_source, catalog_bytes, &plans, None)
            .err()
            .map(|refusal| refusal.reason),
        Some(Reason::EmptySelection),
    )?;

    let populated = sample_source(&plans, &[])?;
    let missing_account = AccountId::parse("333333333333")?;
    check_eq(
        select_estate(&populated, catalog_bytes, &plans, Some(&missing_account))
            .err()
            .map(|refusal| refusal.reason),
        Some(Reason::EmptySelection),
    )?;

    let mut oversized_records = Vec::new();
    for index in 0..=decision::MAX_SECTION_RESOURCES {
        oversized_records.push((
            resource_key(
                ACCOUNT_A,
                "us-east-1",
                "AWS::EC2::Instance",
                &format!("i-{index:05}"),
            )?,
            empty_record()?,
        ));
    }
    let oversized_source = Source {
        identity: Identity::Snapshot {
            sha256: [0x33; 32],
            finished_at_ms: OBSERVED_AT_MS,
        },
        catalog_digest: CATALOG_DIGEST,
        records: oversized_records,
        rows: vec![ScopeRow {
            account: AccountId::parse(ACCOUNT_A)?,
            region: Region::parse("us-east-1")?,
            service: ServiceId::parse("ec2")?,
            operation: OperationId::parse("DescribeInstances")?,
            outcome: ScopeOutcome::Complete,
        }],
        stored: Vec::new(),
        contract: None,
    };
    check_eq(
        select_estate(&oversized_source, catalog_bytes, &plans, None)
            .err()
            .map(|refusal| refusal.reason),
        Some(Reason::SectionTooLarge),
    )?;
    Ok(())
}

#[test]
fn cost_refusal_and_invalid_export_map_to_cost_refused() -> TestResult {
    let mapped = cost_refusal(cost_refuse(
        CostReason::RowCountMismatch,
        "manifest claimed 9 rows",
    ));
    check_eq(mapped.reason, Reason::CostRefused)?;
    check_eq(
        mapped.detail,
        "row_count_mismatch: manifest claimed 9 rows".to_owned(),
    )?;

    let mut mismatched = sample_cost_export();
    mismatched.claimed_rows = 99;
    let export_err = validate_cost_export(&mismatched)
        .err()
        .ok_or("mismatched export must be refused")?;
    check_eq(export_err.reason, Reason::CostRefused)?;
    check(
        export_err.detail.starts_with("row_count_mismatch:"),
        "detail carries cost reason code",
    )?;

    let catalog_bytes = aws_inventory::catalog::embedded();
    let runtime = prepare_catalog(catalog_bytes, &[])?
        .map_err(|refusal| format!("unexpected refusal: {refusal}"))?;
    let plans = prepare_scope_plans(&runtime)?;
    let source = sample_source(&plans, &[ACCOUNT_A])?;
    let selection = select_estate(&source, catalog_bytes, &plans, None)?;
    let assembled = assemble_report(&AssemblyInputs {
        format: Format::Json,
        runtime: &runtime,
        source: &source,
        selection: &selection,
        account: None,
        export: Some((&mismatched, "2026-01")),
        queries: None,
    })?;
    check_eq(
        assembled.err().map(|refusal| refusal.reason),
        Some(Reason::CostRefused),
    )?;
    Ok(())
}

#[test]
fn publication_refusal_pdf_delivery_and_exit_helpers_map_every_case() -> TestResult {
    let target = Path::new("/tmp/out/report.json");
    check_eq(
        format_published(target),
        "published /tmp/out/report.json\n".to_owned(),
    )?;

    let refusal = refuse(Reason::EmptySelection, "no rows");
    let (stdout, stderr, code) = refused_exit(&refusal);
    check_eq(stdout, String::new())?;
    check_eq(
        stderr,
        "aws-inventory: report refused: empty_selection: no rows".to_owned(),
    )?;
    check_eq(code, ExitCode::from(REFUSED))?;

    for exists_error in [
        DeliveryError::TargetExists,
        DeliveryError::Path(PathError::NonFileTarget),
        DeliveryError::Path(PathError::SymlinkComponent),
    ] {
        let mapped = publication_refusal(exists_error, target)?;
        check_eq(
            mapped.err().map(|item| item.reason),
            Some(Reason::OutputExists),
        )?;
    }

    let bounds = DeliveryError::Bounds(BoundsError::ByteLimitExceeded {
        actual: 2048,
        limit: 1024,
    });
    check_eq(
        publication_refusal(bounds, target)?
            .err()
            .map(|item| item.reason),
        Some(Reason::OutputTooLarge),
    )?;

    let io_error = DeliveryError::Io(std::io::Error::other("disk full"));
    check_eq(
        publication_refusal(io_error, target)?
            .err()
            .map(|item| item.reason),
        Some(Reason::IoFailed),
    )?;

    let indeterminate =
        DeliveryError::PublicationIndeterminate(std::io::Error::other("sync failed"));
    check(
        publication_refusal(indeterminate, target).is_err(),
        "indeterminate publication must be an error",
    )?;

    let pdf_err = pdf_delivery(PdfError::InvalidDocument);
    check_eq(
        publication_refusal(pdf_err, Path::new("r.pdf"))?
            .err()
            .map(|item| item.reason),
        Some(Reason::IoFailed),
    )?;

    let pdf_bounds = pdf_publication_error(PdfPublicationError::Bounds(
        BoundsError::ByteLimitExceeded {
            actual: 10,
            limit: 5,
        },
    ));
    check_eq(
        publication_refusal(pdf_bounds, Path::new("r.pdf"))?
            .err()
            .map(|item| item.reason),
        Some(Reason::OutputTooLarge),
    )?;

    let pdf_exists =
        pdf_publication_error(PdfPublicationError::Delivery(DeliveryError::TargetExists));
    check_eq(
        publication_refusal(pdf_exists, Path::new("r.pdf"))?
            .err()
            .map(|item| item.reason),
        Some(Reason::OutputExists),
    )?;

    let pdf_invalid = pdf_publication_error(PdfPublicationError::Pdf(PdfError::TooManyBytes));
    check_eq(
        publication_refusal(pdf_invalid, Path::new("r.pdf"))?
            .err()
            .map(|item| item.reason),
        Some(Reason::IoFailed),
    )?;
    Ok(())
}
