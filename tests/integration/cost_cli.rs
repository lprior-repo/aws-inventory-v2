#[path = "cost_cli/fixture.rs"]
mod fixture;

use aws_inventory::cost_command::refusal::Reason;
use aws_inventory::cost_command::{Format, Request, read_export, run};
use fixture::*;
use serde_json::Value;

fn request(dir: &ExportDir, format: Format, database_env: Option<&str>) -> Request {
    Request {
        cur_dir: dir.path(),
        period: PERIOD.to_owned(),
        database_env: database_env.map(str::to_owned),
        format,
    }
}

fn rich_export() -> Result<ExportDir> {
    let dir = ExportDir::new()?;
    let mut tax = usage(ACCOUNT_B, -0.5);
    tax.kind = "Tax";
    tax.currency = "EUR";
    tax.region = Some("");
    let mut credit = usage(ACCOUNT_B, -0.000_000_000_17);
    credit.kind = "Credit";
    let mut negation = usage(ACCOUNT_A, -0.0);
    negation.kind = "SavingsPlanNegation";
    negation.usage_account = None;
    negation.region = Some("global");
    let mut fee = usage(ACCOUNT_A, 0.25);
    fee.kind = "Fee";
    fee.reservation = Some("arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123");
    let mut flat = usage(ACCOUNT_A, 0.35);
    flat.kind = "FlateRateSubscription";
    flat.currency = "EUR";
    let mut stored = usage(ACCOUNT_A, 2.0);
    stored.resource = Some("i-0123456789abcdef0".to_owned());
    let mut not_stored = usage(ACCOUNT_A, 1.0);
    not_stored.resource = Some("i-0fedcba9876543210".to_owned());
    write_part(
        &dir.data("cost-export-00001.snappy.parquet"),
        &[stored, tax, credit],
        Variant::Documented,
    )?;
    write_part(
        &dir.data("cost-export-00002.snappy.parquet"),
        &[negation, fee, flat, not_stored],
        Variant::Micros,
    )?;

    write_part(
        &dir.data("cost-export-00003.snappy.parquet"),
        &[usage(ACCOUNT_A, 1000.0)],
        Variant::Documented,
    )?;
    dir.manifest(
        &[
            ExportDir::uri("cost-export-00001.snappy.parquet"),
            ExportDir::uri("cost-export-00002.snappy.parquet"),
        ],
        7,
    )?;
    Ok(dir)
}

fn currency<'a>(report: &'a Value, code: &str) -> &'a Value {
    report["currencies"]
        .as_array()
        .and_then(|currencies| currencies.iter().find(|entry| entry["currency"] == code))
        .unwrap_or(&Value::Null)
}

fn bucket<'a>(entry: &'a Value, family: &str, key_name: &str, key: &str) -> &'a Value {
    entry[family]
        .as_array()
        .and_then(|buckets| buckets.iter().find(|bucket| bucket[key_name] == key))
        .unwrap_or(&Value::Null)
}

#[tokio::test]
async fn the_pipeline_totals_a_real_shaped_export() -> Result {
    let dir = rich_export()?;
    let text = run(&request(&dir, Format::Json, None)).await?;
    let report: Value = serde_json::from_str(&text)?;
    check_eq!(report["period"], "2026-01");
    check_eq!(report["parts"], 2);
    check_eq!(report["lines"], 7);
    check_eq!(report["candidate_match"], Value::Null);
    let usd = currency(&report, "USD");

    check_eq!(usd["total"], "3.2499999998");
    check_eq!(usd["lines"], 5);
    check_eq!(usd["rounded_lines"], 1);
    check_eq!(
        bucket(usd, "accounts", "account", "unallocated")["total"],
        "0"
    );
    check_eq!(bucket(usd, "regions", "region", "global")["lines"], 1);
    check_eq!(
        bucket(usd, "categories", "category", "commitment")["total"],
        "0.25"
    );
    check_eq!(
        bucket(usd, "categories", "category", "credit")["total"],
        "-0.0000000002"
    );
    let eur = currency(&report, "EUR");
    check_eq!(eur["total"], "-0.15");
    check_eq!(eur["rounded_lines"], 0);
    check_eq!(bucket(eur, "regions", "region", "unknown")["total"], "-0.5");
    check_eq!(
        bucket(eur, "categories", "category", "fee")["total"],
        "0.35"
    );
    check_eq!(
        bucket(eur, "categories", "category", "tax")["total"],
        "-0.5"
    );

    check!(!text.contains("1000"), "an unlisted part was read: {text}");
    let csv = run(&request(&dir, Format::Csv, None)).await?;
    check!(
        csv.starts_with(
            "section,currency,key,total,lines\nperiod,,2026-01,,\ncurrency,EUR,,-0.15,2\n"
        ),
        "{csv}"
    );
    check!(
        csv.contains("\ncurrency,USD,,3.2499999998,5\nrounded_lines,USD,,,1\n"),
        "{csv}"
    );
    check!(csv.ends_with("candidate_match,,absent,,\n"), "{csv}");

    check_eq!(run(&request(&dir, Format::Json, None)).await?, text);
    Ok(())
}

#[tokio::test]
async fn rows_are_numbered_across_parts_in_manifest_order() -> Result {
    let dir = rich_export()?;
    let export = read_export(&dir.path(), PERIOD).map_err(|refusal| refusal.to_string())?;
    let numbers: Vec<usize> = export
        .parts
        .iter()
        .flat_map(|part| &part.rows)
        .map(|row| row.row_number)
        .collect();
    check_eq!(numbers, (1..=7).collect::<Vec<_>>());
    check_eq!(
        export
            .parts
            .iter()
            .map(|part| part.file_id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "data/BILLING_PERIOD=2026-01/cost-export-00001.snappy.parquet",
            "data/BILLING_PERIOD=2026-01/cost-export-00002.snappy.parquet"
        ]
    );
    check_eq!(export.claimed_rows, 7);
    check_eq!(
        export.rounded_rows().into_iter().collect::<Vec<_>>(),
        vec![3]
    );
    let first = export
        .parts
        .first()
        .and_then(|part| part.rows.first())
        .cloned()
        .unwrap_or_default();
    check_eq!(first.period_start.as_deref(), Some("2026-01-01T00:00:00Z"));
    check_eq!(first.usage_start.as_deref(), Some("2026-01-05T00:00:00Z"));
    check_eq!(first.amount.as_deref(), Some("2"));
    Ok(())
}

async fn refusal(dir: &ExportDir) -> Option<Reason> {
    run(&request(dir, Format::Json, None))
        .await
        .err()
        .map(|refusal| refusal.reason)
}

#[tokio::test]
async fn every_export_fault_refuses_with_its_reason() -> Result {
    let part = "cost-export-00001.snappy.parquet";
    let listed = [ExportDir::uri(part)];

    let dir = ExportDir::new()?;
    check_eq!(refusal(&dir).await, Some(Reason::NoManifest));
    let missing_dir = ExportDir::new()?;
    std::fs::remove_dir_all(missing_dir.path().join("metadata"))?;
    check_eq!(refusal(&missing_dir).await, Some(Reason::NoManifest));

    let resolved_dir = ExportDir::new()?;
    resolved_dir.manifest(&listed, 1)?;
    resolved_dir.manifest_named("Manifest.json", &listed, 1)?;
    check_eq!(
        refusal(&resolved_dir).await,
        Some(Reason::AmbiguousManifest)
    );

    let export_directory = ExportDir::new()?;

    std::fs::create_dir_all(export_directory.path().join(format!(
        "metadata/BILLING_PERIOD={PERIOD}/run-1/x-Manifest.json"
    )))?;

    std::fs::create_dir_all(export_directory.path().join(format!(
        "metadata/BILLING_PERIOD={PERIOD}/run-2-Manifest.json"
    )))?;
    export_directory.manifest(&listed, 1)?;
    check_eq!(refusal(&export_directory).await, Some(Reason::PartMissing));

    let export_root = ExportDir::new()?;
    std::fs::write(
        export_root.path().join(format!(
            "metadata/BILLING_PERIOD={PERIOD}/cost-export-Manifest.json"
        )),
        b"{\"dataFiles\":",
    )?;
    check_eq!(refusal(&export_root).await, Some(Reason::BadManifest));

    let export_destination = ExportDir::new()?;
    let manifest = export_destination.path().join(format!(
        "metadata/BILLING_PERIOD={PERIOD}/cost-export-Manifest.json"
    ));
    let mut padded = br#"{"dataFiles":[],"additionalInfo":{"rowCount":0},"pad":""#.to_vec();
    padded.resize(16 * 1024 * 1024 - 2, b' ');
    padded.extend_from_slice(b"\"}");
    std::fs::write(&manifest, &padded)?;

    check_eq!(
        refusal(&export_destination).await,
        Some(Reason::EmptyPeriod)
    );
    padded.insert(padded.len() - 2, b' ');
    std::fs::write(&manifest, &padded)?;
    check_eq!(
        refusal(&export_destination).await,
        Some(Reason::BadManifest)
    );

    let output_directory = ExportDir::new()?;
    output_directory.manifest(&[ExportDir::uri("cost-export-00001.csv.gz")], 1)?;
    check_eq!(
        refusal(&output_directory).await,
        Some(Reason::UnsupportedFormat)
    );

    let export_location = ExportDir::new()?;
    export_location.manifest(
        &[format!("s3://b/cur/data/BILLING_PERIOD=2025-12/{part}")],
        1,
    )?;
    check_eq!(refusal(&export_location).await, Some(Reason::BadDataFile));

    let fixture_directory = ExportDir::new()?;
    fixture_directory.manifest(&[ExportDir::uri(part), ExportDir::uri(part)], 1)?;
    check_eq!(
        refusal(&fixture_directory).await,
        Some(Reason::DuplicatePart)
    );

    let fixture_export = ExportDir::new()?;
    let many: Vec<String> = (0..=4096)
        .map(|index| ExportDir::uri(&format!("p-{index}.parquet")))
        .collect();
    fixture_export.manifest(&many, 1)?;
    check_eq!(refusal(&fixture_export).await, Some(Reason::TooManyParts));

    let export_folder = ExportDir::new()?;
    export_folder.manifest(&listed, 100_001)?;
    check_eq!(refusal(&export_folder).await, Some(Reason::TooManyRows));

    let test_directory = ExportDir::new()?;
    std::fs::write(test_directory.data(part), b"PAR1 not really parquet PAR1")?;
    test_directory.manifest(&listed, 1)?;
    check_eq!(refusal(&test_directory).await, Some(Reason::UnreadablePart));

    let output_root = ExportDir::new()?;
    write_part(
        &output_root.data(part),
        &[usage(ACCOUNT_A, 1.0)],
        Variant::NoCost,
    )?;
    output_root.manifest(&listed, 1)?;
    check_eq!(refusal(&output_root).await, Some(Reason::MissingColumn));

    let destination_directory = ExportDir::new()?;
    write_part(
        &destination_directory.data(part),
        &[usage(ACCOUNT_A, 1.0)],
        Variant::StringCost,
    )?;
    destination_directory.manifest(&listed, 1)?;
    check_eq!(
        refusal(&destination_directory).await,
        Some(Reason::BadColumnType)
    );

    let export_workspace = ExportDir::new()?;
    let mut february = usage(ACCOUNT_A, 1.0);
    february.period_start = Some(JAN + 31 * 24 * HOUR);
    write_part(
        &export_workspace.data(part),
        &[usage(ACCOUNT_A, 1.0), february],
        Variant::Documented,
    )?;
    export_workspace.manifest(&listed, 2)?;
    check_eq!(refusal(&export_workspace).await, Some(Reason::WrongPeriod));

    for (cost, reason) in [
        (f64::NAN, Reason::Nonfinite),
        (f64::INFINITY, Reason::Nonfinite),
        (1e16, Reason::OutOfRange),
    ] {
        let destination_root = ExportDir::new()?;
        write_part(
            &destination_root.data(part),
            &[usage(ACCOUNT_A, cost)],
            Variant::Documented,
        )?;
        destination_root.manifest(&listed, 1)?;
        check_eq!(refusal(&destination_root).await, Some(reason));
    }

    for claimed in [0, 2] {
        let export_fixture = ExportDir::new()?;
        write_part(
            &export_fixture.data(part),
            &[usage(ACCOUNT_A, 1.0)],
            Variant::Documented,
        )?;
        export_fixture.manifest(&listed, claimed)?;
        check_eq!(
            refusal(&export_fixture).await,
            Some(Reason::RowCountMismatch)
        );
    }

    let export_base = ExportDir::new()?;
    write_part(&export_base.data(part), &[], Variant::Documented)?;
    export_base.manifest(&listed, 0)?;
    check_eq!(refusal(&export_base).await, Some(Reason::EmptyPeriod));
    let export_target = ExportDir::new()?;
    export_target.manifest(&[], 0)?;
    check_eq!(refusal(&export_target).await, Some(Reason::EmptyPeriod));

    let output_location = ExportDir::new()?;
    let mut no_cost = usage(ACCOUNT_A, 1.0);
    no_cost.cost = None;
    write_part(&output_location.data(part), &[no_cost], Variant::NoOptional)?;
    output_location.manifest(&listed, 1)?;
    check_eq!(refusal(&output_location).await, Some(Reason::InvalidLine));

    let export_dir = rich_export()?;
    let refused = run(&request(
        &export_dir,
        Format::Json,
        Some("COST_TEST_UNSET_DATABASE_URL"),
    ))
    .await;
    check_eq!(
        refused.err().map(|refusal| refusal.reason),
        Some(Reason::DbUnavailable)
    );
    Ok(())
}

#[tokio::test]
async fn a_part_the_parquet_reader_panics_on_is_unreadable() -> Result {
    let dir = ExportDir::new()?;
    std::fs::write(
        dir.data("bad.snappy.parquet"),
        include_bytes!("cost_cli/negative-chunk-offset.parquet"),
    )?;
    dir.manifest(&[ExportDir::uri("bad.snappy.parquet")], 1)?;
    check_eq!(refusal(&dir).await, Some(Reason::UnreadablePart));
    let output = binary(&dir, &[]).output()?;
    check_eq!(output.status.code(), Some(1));
    check!(output.stdout.is_empty(), "a refusal wrote to stdout");
    check!(
        String::from_utf8(output.stderr)?.contains("cost refused (unreadable_part)"),
        "unreadable_part refusal"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn manifest_selection_uses_exact_native_filenames() -> Result {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = ExportDir::new()?;
    let metadata = dir.path().join(format!("metadata/BILLING_PERIOD={PERIOD}"));
    dir.manifest(&[], 0)?;
    let (candidate, unrelated) = if cfg!(target_os = "macos") {
        (
            OsStr::new("費用-Manifest.json"),
            OsStr::new("費用-unrelated"),
        )
    } else {
        (
            OsStr::from_bytes(b"\xff-Manifest.json"),
            OsStr::from_bytes(b"\xfe-unrelated"),
        )
    };
    std::fs::rename(
        metadata.join("cost-export-Manifest.json"),
        metadata.join(candidate),
    )?;
    std::fs::write(metadata.join(unrelated), b"")?;
    check_eq!(read_export(&dir.path(), PERIOD)?.claimed_rows, 0);

    dir.manifest(&[], 0)?;
    check!(
        read_export(&dir.path(), PERIOD)
            .is_err_and(|error| error.reason == Reason::AmbiguousManifest),
        "both manifests must count"
    );
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn a_manifest_entry_that_cannot_be_inspected_still_counts() -> Result {
    let dir = ExportDir::new()?;
    dir.manifest(&[ExportDir::uri("cost-export-00001.snappy.parquet")], 1)?;
    std::os::unix::fs::symlink(
        dir.path().join("nowhere"),
        dir.path()
            .join(format!("metadata/BILLING_PERIOD={PERIOD}/Manifest.json")),
    )?;
    check_eq!(refusal(&dir).await, Some(Reason::AmbiguousManifest));
    let alone = ExportDir::new()?;
    std::os::unix::fs::symlink(
        alone.path().join("nowhere"),
        alone
            .path()
            .join(format!("metadata/BILLING_PERIOD={PERIOD}/Manifest.json")),
    )?;
    check_eq!(refusal(&alone).await, Some(Reason::BadManifest));
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn a_manifest_symlink_to_a_file_outside_the_export_is_not_followed() -> Result {
    let dir = ExportDir::new()?;
    dir.manifest(&[], 0)?;
    let inside = dir.path().join(format!(
        "metadata/BILLING_PERIOD={PERIOD}/cost-export-Manifest.json"
    ));
    let outside = tempfile::tempdir()?;
    let target = outside.path().join("elsewhere-Manifest.json");
    std::fs::copy(&inside, &target)?;
    std::fs::remove_file(&inside)?;
    std::os::unix::fs::symlink(&target, &inside)?;
    assert!(
        read_export(&dir.path(), PERIOD)
            .is_err_and(|refusal| refusal.reason == Reason::BadManifest),
        "a symlinked manifest must be refused, not read through the link"
    );
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn a_listed_part_that_is_not_a_plain_file_in_the_export_is_refused() -> Result {
    let dir = ExportDir::new()?;
    let outside = tempfile::tempdir()?;
    let target = outside.path().join("elsewhere.snappy.parquet");
    write_part(&target, &[usage(ACCOUNT_A, 1.0)], Variant::Documented)?;
    std::os::unix::fs::symlink(&target, dir.data("linked.snappy.parquet"))?;
    dir.manifest(&[ExportDir::uri("linked.snappy.parquet")], 1)?;
    check_eq!(refusal(&dir).await, Some(Reason::UnreadablePart));

    let made = std::process::Command::new("mkfifo")
        .arg(dir.data("pipe.snappy.parquet"))
        .status()?;
    assert!(made.success(), "mkfifo failed: {made}");
    dir.manifest(&[ExportDir::uri("pipe.snappy.parquet")], 1)?;
    check_eq!(refusal(&dir).await, Some(Reason::UnreadablePart));
    Ok(())
}

#[tokio::test]
async fn an_empty_listed_part_contributes_nothing() -> Result {
    let dir = ExportDir::new()?;
    write_part(&dir.data("a.snappy.parquet"), &[], Variant::Documented)?;
    write_part(
        &dir.data("b.snappy.parquet"),
        &[usage(ACCOUNT_A, 1.5)],
        Variant::NoOptional,
    )?;
    dir.manifest(
        &[
            ExportDir::uri("a.snappy.parquet"),
            ExportDir::uri("b.snappy.parquet"),
        ],
        1,
    )?;
    let report: Value = serde_json::from_str(&run(&request(&dir, Format::Json, None)).await?)?;
    check_eq!(report["parts"], 2);
    check_eq!(currency(&report, "USD")["total"], "1.5");
    Ok(())
}

#[tokio::test]
async fn more_rows_than_the_bound_are_refused_not_truncated() -> Result {
    let dir = ExportDir::new()?;
    let rows = vec![usage(ACCOUNT_A, 0.01); 100_001];
    write_part(&dir.data("big.snappy.parquet"), &rows, Variant::NoOptional)?;
    dir.manifest(&[ExportDir::uri("big.snappy.parquet")], 100_000)?;
    check_eq!(refusal(&dir).await, Some(Reason::TooManyRows));
    Ok(())
}

fn random_ascii(len: usize, seed: u32) -> String {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(0x9E37_79B9);
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        out.push(b' '.wrapping_add(u8::try_from(state % 95).unwrap_or(0)));
    }
    String::from_utf8(out).unwrap_or_default()
}

#[test]
fn projected_row_budget_spans_all_listed_parts() -> Result {
    let dir = ExportDir::new()?;
    let mut row = usage(ACCOUNT_A, 1.0);
    row.resource = Some("x".repeat(16 * 1024));
    let first = dir.data("first.parquet");
    write_part(&first, &vec![row; 704], Variant::Documented)?;
    std::fs::copy(&first, dir.data("second.parquet"))?;
    std::fs::copy(&first, dir.data("third.parquet"))?;

    let mut files = vec![
        ExportDir::uri("first.parquet"),
        ExportDir::uri("second.parquet"),
    ];
    dir.manifest(&files, 1408)?;
    check_eq!(read_export(&dir.path(), PERIOD)?.row_count(), 1408);

    files.push(ExportDir::uri("third.parquet"));
    dir.manifest(&files, 2112)?;
    let error = read_export(&dir.path(), PERIOD)
        .err()
        .ok_or("over-budget export accepted")?;
    check_eq!(error.reason, Reason::UnreadablePart);
    check!(error.detail.contains("third.parquet"), "{}", error.detail);
    Ok(())
}

#[tokio::test]
async fn an_oversized_resource_string_is_refused_not_retained() -> Result {
    let dir = ExportDir::new()?;
    let mut row = usage(ACCOUNT_A, 1.0);

    row.resource = Some(random_ascii(48 * 1024 * 1024, 0x0C0F_EE5));
    write_part(
        &dir.data("wide.snappy.parquet"),
        &[row],
        Variant::Documented,
    )?;
    dir.manifest(&[ExportDir::uri("wide.snappy.parquet")], 1)?;
    check_eq!(refusal(&dir).await, Some(Reason::UnreadablePart));
    Ok(())
}

#[tokio::test]
async fn an_oversized_decoded_page_is_refused_before_reading_rows() -> Result {
    let dir = ExportDir::new()?;

    let mut rows = Vec::with_capacity(4_000);
    for index in 0..4_000_u32 {
        let mut row = usage(ACCOUNT_A, 1.0);
        row.resource = Some(random_ascii(25 * 1024, index + 1));
        rows.push(row);
    }
    write_part(&dir.data("tall.snappy.parquet"), &rows, Variant::Documented)?;
    dir.manifest(&[ExportDir::uri("tall.snappy.parquet")], 4_000)?;
    check_eq!(refusal(&dir).await, Some(Reason::UnreadablePart));
    Ok(())
}

fn binary(dir: &ExportDir, extra: &[&str]) -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"));
    command
        .args(["cost", "--cur-dir"])
        .arg(dir.path())
        .args(["--period", PERIOD])
        .args(extra)
        .env("RUST_LOG", "off");
    command
}

#[tokio::test]
async fn the_binary_writes_the_report_once_and_refusals_write_nothing() -> Result {
    let dir = rich_export()?;
    let json = binary(&dir, &[]).output()?;
    check_eq!(json.status.code(), Some(0));
    check_eq!(
        String::from_utf8(json.stdout)?,
        run(&request(&dir, Format::Json, None)).await?
    );
    check!(
        json.stderr.is_empty(),
        "stderr: {}",
        String::from_utf8_lossy(&json.stderr)
    );
    let csv = binary(&dir, &["--format", "csv"]).output()?;
    check_eq!(csv.status.code(), Some(0));
    check_eq!(
        String::from_utf8(csv.stdout)?,
        run(&request(&dir, Format::Csv, None)).await?
    );

    let bad = ExportDir::new()?;
    bad.manifest(&[ExportDir::uri("x.csv.gz")], 1)?;
    let refused = binary(&bad, &[]).output()?;
    check_eq!(refused.status.code(), Some(1));
    check!(refused.stdout.is_empty(), "a refusal wrote to stdout");
    let stderr = String::from_utf8(refused.stderr)?;
    check!(
        stderr.starts_with("aws-inventory: cost refused (unsupported_format): "),
        "{stderr}"
    );

    let unset = binary(&dir, &["--database-env", "COST_TEST_UNSET_DATABASE_URL"]).output()?;
    check_eq!(unset.status.code(), Some(1));
    check!(unset.stdout.is_empty(), "a refusal wrote to stdout");
    check!(
        String::from_utf8(unset.stderr)?.contains("(db_unavailable)"),
        "db refusal"
    );

    let unavailable = binary(&dir, &["--database-env", "COST_TEST_DATABASE_URL"])
        .env(
            "COST_TEST_DATABASE_URL",
            "postgres://sample@127.0.0.1:9/test?sslmode=invalid-option",
        )
        .output()?;
    check_eq!(unavailable.status.code(), Some(1));
    check!(unavailable.stdout.is_empty(), "a refusal wrote to stdout");
    let diagnostic = String::from_utf8(unavailable.stderr)?;
    check!(
        diagnostic.contains("PostgreSQL operation failed"),
        "database diagnostic"
    );
    check!(
        !diagnostic.contains("invalid-option"),
        "database parameter disclosed"
    );

    for period in ["2026-13", "2026-1", "202601", "26-01"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
            .args(["cost", "--cur-dir", ".", "--period", period])
            .output()?;
        check_eq!(output.status.code(), Some(2));
        check!(output.stdout.is_empty(), "argument error wrote to stdout");
    }
    Ok(())
}

async fn disposable_inventory(admin_url: &str) -> Result<(String, String)> {
    use sqlx::Executor;
    let name = format!("cost_e2e_{}", uuid::Uuid::new_v4().simple());
    let mut admin = <sqlx::PgConnection as sqlx::Connection>::connect(admin_url).await?;
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&mut admin)
        .await?;
    sqlx::Connection::close(admin).await?;
    let url = match admin_url.rsplit_once('/') {
        Some((base, _)) => format!("{base}/{name}"),
        None => return Err("INVENTORY_POSTGRES_URL has no database name".into()),
    };
    let pool = sqlx::PgPool::connect(&url).await?;
    pool.execute(
        "CREATE SCHEMA inventory;
         CREATE TABLE inventory.metadata(key text PRIMARY KEY,value bytea NOT NULL);
         CREATE TABLE inventory.resources(account text NOT NULL,region text NOT NULL,kind text NOT NULL,id text NOT NULL,name text,content_hash bytea NOT NULL,first_seen bigint NOT NULL,last_changed bigint NOT NULL,PRIMARY KEY(account,region,kind,id));
         INSERT INTO inventory.metadata VALUES ('schema_version', convert_to('14', 'UTF8'));
         INSERT INTO inventory.resources VALUES
           ('111111111111','us-east-1','AWS::EC2::Instance','i-0123456789abcdef0','web',decode(repeat('aa',32),'hex'),1,1),
           ('111111111111','eu-west-1','AWS::EC2::Instance','i-0fedcba9876543210','other region',decode(repeat('aa',32),'hex'),1,1);",
    )
    .await?;
    pool.close().await;
    Ok((name, url))
}

async fn drop_database(admin_url: &str, name: &str) -> Result {
    let mut admin = <sqlx::PgConnection as sqlx::Connection>::connect(admin_url).await?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {name} WITH (FORCE)"
    )))
    .execute(&mut admin)
    .await?;
    sqlx::Connection::close(admin).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn the_binary_matches_bill_lines_against_one_inventory_snapshot() -> Result {
    let admin_url = std::env::var("INVENTORY_POSTGRES_URL")?;
    let (name, url) = disposable_inventory(&admin_url).await?;
    let outcome = async {
        let dir = rich_export()?;
        let output = binary(&dir, &["--database-env", "COST_TEST_DATABASE_URL"])
            .env("COST_TEST_DATABASE_URL", &url)
            .output()?;
        check_eq!(
            output.status.code(),
            Some(0),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: Value = serde_json::from_slice(&output.stdout)?;

        check_eq!(report["candidate_match"]["matched"], 1);
        check_eq!(report["candidate_match"]["unmatched"], 6);
        let without: Value = serde_json::from_str(&run(&request(&dir, Format::Json, None)).await?)?;
        check_eq!(report["currencies"], without["currencies"]);
        let csv = binary(
            &dir,
            &[
                "--database-env",
                "COST_TEST_DATABASE_URL",
                "--format",
                "csv",
            ],
        )
        .env("COST_TEST_DATABASE_URL", &url)
        .output()?;
        let text = String::from_utf8(csv.stdout)?;
        check!(
            text.ends_with("candidate_match,,matched,,1\ncandidate_match,,unmatched,,6\n"),
            "{text}"
        );
        let refused = binary(&dir, &["--database-env", "COST_TEST_DATABASE_URL"])
            .env("COST_TEST_DATABASE_URL", format!("{url}_missing"))
            .output()?;
        check_eq!(refused.status.code(), Some(1));
        check!(refused.stdout.is_empty(), "a refusal wrote to stdout");
        Ok::<(), Box<dyn std::error::Error + Send + Sync>>(())
    }
    .await;
    drop_database(&admin_url, &name).await?;
    outcome
}

#[test]
#[ignore = "writes fuzz seeds when COST_FUZZ_SEED_DIR is set"]
fn write_fuzz_seeds() -> Result {
    let dir = std::path::PathBuf::from(std::env::var("COST_FUZZ_SEED_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let mut credit = usage(ACCOUNT_B, -0.000_000_000_17);
    credit.kind = "Credit";
    credit.region = None;
    let rows = [usage(ACCOUNT_A, 2.0), credit];
    write_part(&dir.join("documented.parquet"), &rows, Variant::Documented)?;
    write_part(&dir.join("micros.parquet"), &rows, Variant::Micros)?;
    write_part(
        &dir.join("no-optional.parquet"),
        &rows[..1],
        Variant::NoOptional,
    )?;
    write_part(
        &dir.join("string-cost.parquet"),
        &rows[..1],
        Variant::StringCost,
    )?;
    Ok(())
}
