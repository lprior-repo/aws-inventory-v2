use crate::{ExportMode, ExportOptions, PageBudget, Query, QuerySpec, ReadError, TagSpec};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn normalized_empty_search_has_one_query_fingerprint() -> TestResult {
    let empty = Query::new(QuerySpec::default())?;
    let text = Query::new(QuerySpec {
        text: Some(String::new()),
        ..QuerySpec::default()
    })?;
    assert_eq!(empty.fingerprint(), text.fingerprint());
    Ok(())
}

#[test]
fn typed_query_rejects_bad_identity_and_unbounded_filters() {
    for spec in [
        QuerySpec {
            account: Some("bad".into()),
            ..QuerySpec::default()
        },
        QuerySpec {
            region: Some("anywhere".into()),
            ..QuerySpec::default()
        },
        QuerySpec {
            kind: Some("bad kind".into()),
            ..QuerySpec::default()
        },
        QuerySpec {
            text: Some("x".repeat(257)),
            ..QuerySpec::default()
        },
        QuerySpec {
            text: Some("nul\0".into()),
            ..QuerySpec::default()
        },
        QuerySpec {
            tag: Some(TagSpec {
                key: String::new(),
                value: None,
            }),
            ..QuerySpec::default()
        },
        QuerySpec {
            changed_since_ms: Some(10),
            changed_before_ms: Some(9),
            ..QuerySpec::default()
        },
    ] {
        assert!(Query::new(spec).is_err());
    }
}

#[test]
fn budgets_are_explicit_and_snapshot_resume_is_rejected() {
    assert!(
        PageBudget {
            max_rows: 0,
            ..PageBudget::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        PageBudget {
            max_bytes: 16_777_217,
            ..PageBudget::default()
        }
        .validate()
        .is_err()
    );
    assert!(matches!(
        ExportOptions {
            resume: true,
            ..ExportOptions::default()
        }
        .validate(),
        Err(ReadError::ExportOptions(_))
    ));
    assert!(
        ExportOptions {
            resume: true,
            mode: ExportMode::Live,
            ..ExportOptions::default()
        }
        .validate()
        .is_ok()
    );
}

#[test]
fn queries_with_different_predicates_have_different_contracts() -> TestResult {
    let base = Query::new(QuerySpec::default())?;
    let account = Query::new(QuerySpec {
        account: Some("111111111111".into()),
        ..QuerySpec::default()
    })?;
    let time = Query::new(QuerySpec {
        changed_since_ms: Some(10),
        ..QuerySpec::default()
    })?;
    assert_ne!(base.fingerprint(), account.fingerprint());
    assert_ne!(account.fingerprint(), time.fingerprint());
    Ok(())
}
