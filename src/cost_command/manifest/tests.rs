use super::*;
use proptest::prelude::*;

const PERIOD: &str = "2026-01";

fn uri(name: &str) -> String {
    format!("s3://bucket/exports/cur/data/BILLING_PERIOD={PERIOD}/{name}")
}

fn manifest(files: &[String], rows: &str) -> Vec<u8> {
    format!(
        r#"{{"executionId":"e","exportArn":"arn","columns":[{{"name":"x","type":"string"}}],"dataFiles":{},"additionalOutputFiles":[],"additionalInfo":{{"rowCount":{rows},"extra":1}},"futureField":true}}"#,
        serde_json::to_string(files).unwrap_or_default()
    )
    .into_bytes()
}

fn reason(result: Result<ManifestPlan, Refusal>) -> Option<Reason> {
    result.err().map(|refusal| refusal.reason)
}

#[cfg(unix)]
#[test]
fn native_names_are_selected_before_any_lossy_display_conversion() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let first = OsStr::from_bytes(b"\xff-Manifest.json");
    let second = OsStr::from_bytes(b"\xfe-Manifest.json");
    let unrelated = OsStr::from_bytes(b"\xff-unrelated");
    assert_eq!(first.to_string_lossy(), second.to_string_lossy());
    assert_ne!(first, second);
    let only = [first, unrelated]
        .into_iter()
        .filter(|name| is_manifest_name(name));
    assert_eq!(select_candidates(only, PERIOD).ok(), Some(first));
    let both = [first, second]
        .into_iter()
        .filter(|name| is_manifest_name(name));
    assert_eq!(
        select_candidates(both, PERIOD).err().map(|r| r.reason),
        Some(Reason::AmbiguousManifest)
    );
}

#[test]
fn an_aws_manifest_lists_parts_in_order_with_their_local_paths() {
    let files = [
        uri("cur-00002.snappy.parquet"),
        uri("cur-00001.snappy.parquet"),
    ];
    let plan = plan_manifest(&manifest(&files, "7"), PERIOD);
    assert_eq!(
        plan,
        Ok(ManifestPlan {
            parts: vec![
                "data/BILLING_PERIOD=2026-01/cur-00002.snappy.parquet".to_owned(),
                "data/BILLING_PERIOD=2026-01/cur-00001.snappy.parquet".to_owned(),
            ],
            row_count: 7,
        })
    );
}

#[test]
fn create_new_mode_subdirectories_are_kept() {
    let files = [uri("20260201T000000Z-abc/cur-00001.snappy.parquet")];
    let plan = plan_manifest(&manifest(&files, "1"), PERIOD).map(|plan| plan.parts);
    assert_eq!(
        plan,
        Ok(vec![
            "data/BILLING_PERIOD=2026-01/20260201T000000Z-abc/cur-00001.snappy.parquet".to_owned()
        ])
    );
}

#[test]
fn an_empty_part_list_is_a_valid_manifest() {
    assert_eq!(
        plan_manifest(&manifest(&[], "0"), PERIOD),
        Ok(ManifestPlan {
            parts: Vec::new(),
            row_count: 0
        })
    );
}

#[test]
fn malformed_manifests_are_bad_manifest() {
    for bytes in [
        b"".as_slice(),
        b"{".as_slice(),
        b"[]".as_slice(),
        br#"{"additionalInfo":{"rowCount":1}}"#.as_slice(),
        br#"{"dataFiles":"x","additionalInfo":{"rowCount":1}}"#.as_slice(),
        br#"{"dataFiles":[]}"#.as_slice(),
        br#"{"dataFiles":[],"additionalInfo":{}}"#.as_slice(),
        br#"{"dataFiles":[],"additionalInfo":{"rowCount":-1}}"#.as_slice(),
        br#"{"dataFiles":[],"additionalInfo":{"rowCount":1.5}}"#.as_slice(),
        br#"{"dataFiles":[],"additionalInfo":{"rowCount":"1"}}"#.as_slice(),
        br#"{"dataFiles":[1],"additionalInfo":{"rowCount":1}}"#.as_slice(),
        br#"[[],{"rowCount":0}]"#.as_slice(),
        br#"{"dataFiles":[],"additionalInfo":[0]}"#.as_slice(),
        br#"{"dataFiles":[],"additionalInfo":{"rowCount":0}} {}"#.as_slice(),
        br#"{"dataFiles":["lost.parquet"],"dataFiles":[],"additionalInfo":{"rowCount":0}}"#
            .as_slice(),
        br#"{"dataFiles":[],"additionalInfo":{"rowCount":5},"additionalInfo":{"rowCount":0}}"#
            .as_slice(),
        br#"{"dataFiles":[],"additionalInfo":{"rowCount":5,"row\u0043ount":0}}"#.as_slice(),
    ] {
        assert_eq!(
            reason(plan_manifest(bytes, PERIOD)),
            Some(Reason::BadManifest),
            "{}",
            String::from_utf8_lossy(bytes)
        );
    }
}

#[test]
fn a_gzip_csv_export_is_refused_as_unsupported_format() {
    let refusal = plan_manifest(&manifest(&[uri("cur-00001.csv.gz")], "1"), PERIOD);
    assert_eq!(reason(refusal.clone()), Some(Reason::UnsupportedFormat));
    let detail = refusal
        .err()
        .map(|refusal| refusal.to_string())
        .unwrap_or_default();
    assert!(detail.contains("unsupported_format"), "{detail}");
    assert!(detail.contains("gzip CSV"), "{detail}");
    for name in ["cur-00001.parquet.gz", "cur-00001.PARQUET", "cur-00001"] {
        assert_eq!(
            reason(plan_manifest(&manifest(&[uri(name)], "1"), PERIOD)),
            Some(Reason::UnsupportedFormat),
            "{name}"
        );
    }
}

#[test]
fn files_outside_the_partition_are_bad_data_files() {
    for file in [
        "s3://bucket/cur/data/BILLING_PERIOD=2026-02/cur-00001.snappy.parquet".to_owned(),
        "s3://bucket/cur/metadata/BILLING_PERIOD=2026-01/cur-00001.snappy.parquet".to_owned(),
        "s3://bucket/cur/cur-00001.snappy.parquet".to_owned(),
        "data/BILLING_PERIOD=2026-01/cur-00001.snappy.parquet".to_owned(),
        uri("../cur-00001.snappy.parquet"),
        uri("./cur-00001.snappy.parquet"),
        uri("a//cur-00001.snappy.parquet"),
        uri("/cur-00001.snappy.parquet"),
        uri("a\\..\\cur-00001.snappy.parquet"),
        uri("a\u{1}/cur-00001.snappy.parquet"),
        format!("s3://b/data/BILLING_PERIOD=2026-01/x/data/BILLING_PERIOD={PERIOD}/c.parquet"),
        "s3://b/data/BILLING_PERIOD=2026-01".to_owned() + ".parquet",
        "s3://b/data/BILLING_PERIOD=2026-011/c.parquet".to_owned(),
    ] {
        assert_eq!(
            reason(plan_manifest(
                &manifest(std::slice::from_ref(&file), "1"),
                PERIOD
            )),
            Some(Reason::BadDataFile),
            "{file}"
        );
    }
}

#[test]
fn a_part_listed_twice_is_a_duplicate() {
    let files = [
        uri("a.snappy.parquet"),
        uri("b.snappy.parquet"),
        uri("a.snappy.parquet"),
    ];
    assert_eq!(
        reason(plan_manifest(&manifest(&files, "1"), PERIOD)),
        Some(Reason::DuplicatePart)
    );
    let files = [
        uri("a.snappy.parquet"),
        format!("s3://other/x/data/BILLING_PERIOD={PERIOD}/a.snappy.parquet"),
    ];
    assert_eq!(
        reason(plan_manifest(&manifest(&files, "1"), PERIOD)),
        Some(Reason::DuplicatePart)
    );
}

#[test]
fn part_and_row_bounds_are_enforced_without_truncation() {
    let files: Vec<String> = (0..MAX_BILL_FILES)
        .map(|index| uri(&format!("cur-{index:05}.snappy.parquet")))
        .collect();
    assert!(plan_manifest(&manifest(&files, "1"), PERIOD).is_ok());
    let mut over = files;
    over.push(uri("one-more.snappy.parquet"));
    assert_eq!(
        reason(plan_manifest(&manifest(&over, "1"), PERIOD)),
        Some(Reason::TooManyParts)
    );
    let limit = MAX_BILL_LINES.to_string();
    assert_eq!(
        plan_manifest(&manifest(&[], &limit), PERIOD).map(|plan| plan.row_count),
        Ok(MAX_BILL_LINES)
    );
    let above = (MAX_BILL_LINES + 1).to_string();
    assert_eq!(
        reason(plan_manifest(&manifest(&[], &above), PERIOD)),
        Some(Reason::TooManyRows)
    );
    assert_eq!(
        reason(plan_manifest(
            &manifest(&[], "18446744073709551615"),
            PERIOD
        )),
        Some(Reason::TooManyRows)
    );
}

#[test]
fn manifest_faults_come_before_the_bounds() {
    let mut files: Vec<String> = (0..=MAX_BILL_FILES)
        .map(|index| uri(&format!("cur-{index:05}.snappy.parquet")))
        .collect();
    files.push(uri("cur.csv.gz"));
    assert_eq!(
        reason(plan_manifest(&manifest(&files, "200000"), PERIOD)),
        Some(Reason::UnsupportedFormat)
    );
}

#[test]
fn exactly_one_manifest_must_sit_directly_in_the_metadata_directory() {
    let names = |list: &[&str]| {
        list.iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    };
    let one = names(&["cur-Manifest.json", "notes.txt"]);
    assert_eq!(select_manifest(&one, PERIOD), Ok("cur-Manifest.json"));
    let latest = names(&["Manifest.json"]);
    assert_eq!(select_manifest(&latest, PERIOD), Ok("Manifest.json"));
    let none = names(&["notes.txt", "Manifest.json.bak"]);
    assert_eq!(
        select_manifest(&none, PERIOD).map_err(|refusal| refusal.reason),
        Err(Reason::NoManifest)
    );
    let two = names(&["a-Manifest.json", "Manifest.json"]);
    assert_eq!(
        select_manifest(&two, PERIOD).map_err(|refusal| refusal.reason),
        Err(Reason::AmbiguousManifest)
    );
    assert_eq!(
        metadata_dir(PERIOD),
        Ok("metadata/BILLING_PERIOD=2026-01".to_owned())
    );
}

#[test]
fn metadata_dir_rejects_periods_that_escape_the_export_root() {
    for period in ["../2026-01", "2026-01/../2026-02", "2026-13", "2026/01", ""] {
        assert_eq!(
            metadata_dir(period).map_err(|refusal| refusal.reason),
            Err(Reason::InvalidLine),
            "period {period:?} must not join onto the export root"
        );
    }
    assert_eq!(
        select_manifest(&["Manifest.json".to_owned()], "../2026-01")
            .map_err(|refusal| refusal.reason),
        Err(Reason::InvalidLine)
    );
}

proptest! {
    #[test]
    fn valid_manifests_preserve_claimed_row_count(
        rows in 1usize..=MAX_BILL_LINES,
        part_count in 1usize..8,
    ) {
        let files: Vec<String> = (0..part_count)
            .map(|index| uri(&format!("cur-{index:05}.snappy.parquet")))
            .collect();
        prop_assert_eq!(
            plan_manifest(&manifest(&files, &rows.to_string()), PERIOD)
                .map(|plan| plan.row_count),
            Ok(rows)
        );
    }

    #[test]
    fn accepted_plans_only_hold_unique_parquet_parts_of_the_period(
        names in proptest::collection::vec("[a-z0-9./-]{1,12}", 0..8),
        rows in 0u64..200_000,
    ) {
        let files: Vec<String> = names.iter().map(|name| uri(name)).collect();
        if let Ok(plan) = plan_manifest(&manifest(&files, &rows.to_string()), PERIOD) {
            let unique: BTreeSet<&String> = plan.parts.iter().collect();
            prop_assert_eq!(unique.len(), plan.parts.len());
            prop_assert_eq!(plan.parts.len(), files.len());
            prop_assert!(plan.row_count <= MAX_BILL_LINES);
            for part in &plan.parts {
                prop_assert!(part.starts_with("data/BILLING_PERIOD=2026-01/"));
                prop_assert!(part.ends_with(".parquet"));
                prop_assert!(!part.split('/').any(|c| c.is_empty() || c == "." || c == ".."));
            }
        }
    }
}

#[test]
fn the_manifest_size_bound_is_sixteen_mebibytes() {
    assert_eq!(MAX_MANIFEST_BYTES, 16_777_216);
}
